//! Read and invoke notification-area buttons exposed by the Windows shell.
use crate::{
    dock_system::visible_dock,
    windows_dock::{anchored_panel_open, AnchoredPanel},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    ptr::{null, null_mut},
};
use tauri::{Manager, WebviewWindow};
use windows::{
    core::Interface,
    Win32::{
        Foundation::HWND,
        System::{
            Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
            Ole::{SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound},
            Variant::VARIANT,
        },
        UI::Accessibility::{
            CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationElement3,
            IUIAutomationInvokePattern, TreeScope_Descendants, UIA_AutomationIdPropertyId,
            UIA_InvokePatternId,
        },
    },
};
use windows_sys::{
    w,
    Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, GetShellWindow, GetWindowThreadProcessId,
    },
};

#[derive(Serialize)]
pub(crate) struct TrayItem {
    id: String,
    pub(super) name: String,
    pub(super) icon: Option<String>,
}

fn tray_panel(window: &WebviewWindow) -> Result<(), String> {
    visible_dock(window)?;
    if !anchored_panel_open(window, AnchoredPanel::Tray) {
        return Err("The tray panel is closed".into());
    }
    Ok(())
}

fn card_id(element: &IUIAutomationElement, pid: u32) -> Option<String> {
    unsafe {
        let array = element.GetRuntimeId().ok()?;
        if array.is_null() {
            return None;
        }
        let id = (|| {
            let first = SafeArrayGetLBound(array, 1).ok()?;
            let last = SafeArrayGetUBound(array, 1).ok()?;
            if !(0..32).contains(&last.checked_sub(first)?) {
                return None;
            }
            let mut digest = Sha256::new();
            digest.update(pid.to_le_bytes());
            for index in first..=last {
                let mut part = 0i32;
                SafeArrayGetElement(array, &index, (&mut part as *mut i32).cast()).ok()?;
                digest.update(part.to_le_bytes());
            }
            Some(format!("{:x}", digest.finalize()))
        })();
        let _ = SafeArrayDestroy(array);
        id
    }
}

fn tray_items() -> Result<Vec<(TrayItem, IUIAutomationElement)>, String> {
    let unavailable = "Windows couldn't read the system tray";
    let ui: IUIAutomation2 =
        unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }
            .map_err(|_| unavailable)?;
    unsafe {
        ui.SetConnectionTimeout(350).map_err(|_| unavailable)?;
        ui.SetTransactionTimeout(350).map_err(|_| unavailable)?;
        ui.SetAutoSetFocus(false).map_err(|_| unavailable)?;
    }
    let mut shell = 0;
    unsafe {
        GetWindowThreadProcessId(GetShellWindow(), &mut shell);
    }
    if shell == 0 {
        return Err(unavailable.into());
    }
    let buttons = unsafe {
        ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("NotifyItemIcon"))
    }
    .map_err(|_| unavailable)?;
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let mut available = false;
    for class in [
        w!("Shell_TrayWnd"),
        w!("TopLevelWindowForOverflowXamlIsland"),
    ] {
        // The XAML bridge exposes its children even while Buzu's replacement hides the taskbar.
        let root = unsafe { FindWindowW(class, null()) };
        let mut pid = 0;
        if root.is_null()
            || unsafe { GetWindowThreadProcessId(root, &mut pid) } == 0
            || pid != shell
        {
            continue;
        }
        let bridge = unsafe {
            FindWindowExW(
                root,
                null_mut(),
                w!("Windows.UI.Composition.DesktopWindowContentBridge"),
                null(),
            )
        };
        if bridge.is_null() {
            continue;
        }
        let elements = unsafe {
            ui.ElementFromHandle(HWND(bridge))
                .and_then(|root| root.FindAll(TreeScope_Descendants, &buttons))
        };
        let Ok(elements) = elements else { continue };
        available = true;
        for index in 0..unsafe { elements.Length() }.unwrap_or_default().min(128) {
            let Ok(element) = (unsafe { elements.GetElement(index) }) else {
                continue;
            };
            let Some(id) = card_id(&element, pid) else {
                continue;
            };
            let Ok(name) = (unsafe { element.CurrentName() }) else {
                continue;
            };
            let label = name.to_string();
            let name: String = label
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .chars()
                .filter(|ch| !ch.is_control())
                .take(96)
                .collect();
            if !name.is_empty() && seen.insert(id.clone()) {
                items.push((
                    TrayItem {
                        id,
                        name,
                        icon: None,
                    },
                    element,
                ));
            }
        }
    }
    if !available {
        return Err(unavailable.into());
    }
    Ok(items)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TrayAction {
    Open,
    Menu,
}

#[tauri::command]
pub(crate) async fn dock_tray(
    window: WebviewWindow,
    select: Option<String>,
    action: Option<TrayAction>,
) -> Result<Vec<TrayItem>, String> {
    tray_panel(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _apartment =
            crate::start_apps::Apartment::enter().ok_or("Windows tray is unavailable")?;
        tray_panel(&window)?;
        let items = tray_items()?;
        if let Some(id) = select {
            let (_, element) = items
                .iter()
                .find(|(item, _)| item.id == id)
                .ok_or("This tray item is no longer available")?;
            tray_panel(&window)?;
            match action.unwrap_or(TrayAction::Open) {
                TrayAction::Open => unsafe {
                    element
                        .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                        .and_then(|action| action.Invoke())
                }
                .map_err(|_| "Windows couldn't open this tray icon")?,
                TrayAction::Menu => unsafe {
                    element
                        .cast::<IUIAutomationElement3>()
                        .and_then(|element| element.ShowContextMenu())
                }
                .map_err(|_| "Windows couldn't open this icon’s context menu")?,
            }
            return Ok(Vec::new());
        }
        let mut items: Vec<_> = items.into_iter().map(|(item, _)| item).collect();
        crate::dock_tray_icons::assign(window.app_handle(), &mut items);
        let mut missing: Vec<_> = items
            .iter_mut()
            .filter(|item| item.icon.is_none())
            .collect();
        let names: Vec<_> = missing.iter().map(|item| item.name.as_str()).collect();
        let icons = crate::windows_dock::tray_app_icons(window.app_handle(), &names);
        for (item, icon) in missing.iter_mut().zip(icons) {
            item.icon = icon;
        }
        tray_panel(&window)?;
        Ok(items)
    })
    .await
    .map_err(|_| "Windows tray is unavailable")?
}
