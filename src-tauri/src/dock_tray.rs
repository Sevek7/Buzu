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
    thread,
    time::Duration,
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
    Win32::{
        Foundation::HWND as RawHwnd,
        UI::WindowsAndMessaging::{
            FindWindowExW, FindWindowW, GetShellWindow, GetWindowThreadProcessId, IsWindowVisible,
        },
    },
};

const TASKBAR: *const u16 = w!("Shell_TrayWnd");
const OVERFLOW: *const u16 = w!("TopLevelWindowForOverflowXamlIsland");
const TRAY_UNAVAILABLE: &str = "Windows couldn't read the system tray";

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

fn tray_automation() -> Result<(IUIAutomation2, u32), String> {
    let ui: IUIAutomation2 =
        unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }
            .map_err(|_| TRAY_UNAVAILABLE)?;
    unsafe {
        ui.SetConnectionTimeout(350).map_err(|_| TRAY_UNAVAILABLE)?;
        ui.SetTransactionTimeout(350)
            .map_err(|_| TRAY_UNAVAILABLE)?;
        ui.SetAutoSetFocus(false).map_err(|_| TRAY_UNAVAILABLE)?;
    }
    let mut shell = 0;
    unsafe {
        GetWindowThreadProcessId(GetShellWindow(), &mut shell);
    }
    if shell == 0 {
        return Err(TRAY_UNAVAILABLE.into());
    }
    Ok((ui, shell))
}

fn shell_window(class: *const u16, shell: u32) -> Option<RawHwnd> {
    let hwnd = unsafe { FindWindowW(class, null()) };
    let mut pid = 0;
    (!hwnd.is_null() && unsafe { GetWindowThreadProcessId(hwnd, &mut pid) } != 0 && pid == shell)
        .then_some(hwnd)
}

fn tray_bridge(ui: &IUIAutomation2, root: RawHwnd) -> windows::core::Result<IUIAutomationElement> {
    unsafe {
        let bridge = FindWindowExW(
            root,
            null_mut(),
            w!("Windows.UI.Composition.DesktopWindowContentBridge"),
            null(),
        );
        ui.ElementFromHandle(HWND(if bridge.is_null() { root } else { bridge }))
    }
}

fn open_hidden_icons(ui: &IUIAutomation2, shell: u32) -> Result<(), String> {
    let showing =
        || shell_window(OVERFLOW, shell).is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd) != 0 });
    if showing() {
        return Ok(());
    }

    let unavailable = "Windows couldn't open its hidden icons";
    let root = shell_window(TASKBAR, shell).ok_or(unavailable)?;
    let chevron = unsafe {
        let bridge = tray_bridge(ui, root).map_err(|_| unavailable)?;
        let button_id = ui
            .CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("SystemTrayIcon"))
            .map_err(|_| unavailable)?;
        let walker = ui.RawViewWalker().map_err(|_| unavailable)?;
        let buttons = bridge
            .FindAll(TreeScope_Descendants, &button_id)
            .map_err(|_| unavailable)?;
        (0..buttons.Length().unwrap_or_default().min(24))
            .filter_map(|index| buttons.GetElement(index).ok())
            .find(|button| {
                if !button
                    .CurrentClassName()
                    .is_ok_and(|class| class == "SystemTray.NormalButton")
                {
                    return false;
                }
                // Explorer exposes this language-independent glyph only in the raw UIA tree.
                let mut child = walker.GetFirstChildElement(button);
                for _ in 0..8 {
                    let Ok(element) = child else { break };
                    if element.CurrentName().is_ok_and(|name| name == "\u{e971}") {
                        return true;
                    }
                    child = walker.GetNextSiblingElement(&element);
                }
                false
            })
    }
    .ok_or("Windows didn't expose a hidden icons button")?;
    unsafe {
        chevron
            .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
            .and_then(|action| action.Invoke())
    }
    .map_err(|_| unavailable)?;
    for _ in 0..15 {
        if showing() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(30));
    }
    Err(unavailable.into())
}

fn tray_items(
    ui: &IUIAutomation2,
    shell: u32,
) -> Result<Vec<(TrayItem, IUIAutomationElement)>, String> {
    let buttons = unsafe {
        ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("NotifyItemIcon"))
    }
    .map_err(|_| TRAY_UNAVAILABLE)?;
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let mut available = false;
    for class in [TASKBAR, OVERFLOW] {
        let Some(root) = shell_window(class, shell) else {
            continue;
        };
        // The XAML bridge exposes its children even while Buzu's replacement hides the taskbar.
        let elements = unsafe {
            tray_bridge(ui, root).and_then(|root| root.FindAll(TreeScope_Descendants, &buttons))
        };
        let Ok(elements) = elements else { continue };
        available = true;
        for index in 0..unsafe { elements.Length() }.unwrap_or_default().min(128) {
            let Ok(element) = (unsafe { elements.GetElement(index) }) else {
                continue;
            };
            let Some(id) = card_id(&element, shell) else {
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
        return Err(TRAY_UNAVAILABLE.into());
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
    open_hidden: Option<bool>,
) -> Result<Vec<TrayItem>, String> {
    tray_panel(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _apartment =
            crate::start_apps::Apartment::enter().ok_or("Windows tray is unavailable")?;
        tray_panel(&window)?;
        let (ui, shell) = tray_automation()?;
        if open_hidden == Some(true) && select.is_none() {
            tray_panel(&window)?;
            open_hidden_icons(&ui, shell)?;
            return Ok(Vec::new());
        }
        let items = tray_items(&ui, shell)?;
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
