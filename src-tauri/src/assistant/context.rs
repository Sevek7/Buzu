//! One on-demand look at what the user is working with, taken only when a
//! voice request starts ("Hey Buzu" or the voice shortcut). Nothing here runs
//! in the background or watches the screen.
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;

const MAX_SELECTED: usize = 200;
const MAX_TEXT: usize = 2_000;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MouseItem {
    pub name: String,
    pub kind: String,
    pub path: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScreenContext {
    /// Foreground app file name, e.g. "explorer.exe".
    pub app: String,
    pub window: String,
    /// File Explorer (or desktop) folder the user is looking at.
    pub folder: Option<PathBuf>,
    /// Selected files and folders in that Explorer window or on the desktop.
    pub selected: Vec<PathBuf>,
    pub under_mouse: Option<MouseItem>,
    pub selected_text: Option<String>,
    /// The foreground app is on the user's block list: nothing else was read.
    pub blocked: bool,
    /// Mouse pointer in physical screen pixels, for "explain this window".
    #[serde(skip)]
    pub pointer: Option<(i32, i32)>,
}

fn clip(text: &str, limit: usize) -> String {
    let text: String = text
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect();
    let text = text.trim();
    if text.chars().count() <= limit {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(limit).collect::<String>())
    }
}

impl ScreenContext {
    /// Compact reference data for the model: names, not a full file listing.
    pub fn prompt_value(&self) -> Value {
        if self.blocked {
            return json!({"note":"The app in front is on the user's privacy block list, so Buzu did not look at it."});
        }
        let name = |p: &PathBuf| {
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.to_string_lossy().into_owned())
        };
        let mut value = json!({"app": self.app, "window": clip(&self.window, 160)});
        if let Some(folder) = &self.folder {
            value["explorerFolder"] = json!(folder.to_string_lossy());
        }
        if !self.selected.is_empty() {
            value["selectedItems"] =
                json!(self.selected.iter().take(20).map(name).collect::<Vec<_>>());
            value["selectedCount"] = json!(self.selected.len());
        }
        if let Some(item) = &self.under_mouse {
            value["underMouse"] = json!({"name": clip(&item.name, 120), "type": item.kind, "isFile": item.path.is_some()});
        }
        if let Some(text) = &self.selected_text {
            value["selectedText"] = json!(text);
        }
        value
    }
    /// One line for the island, so the user sees what Buzu looked at.
    pub fn summary(&self) -> String {
        if self.blocked {
            return "Blocked app in front: Buzu did not look".into();
        }
        let mut parts = vec![];
        if !self.selected.is_empty() {
            parts.push(format!(
                "{} selected item{}",
                self.selected.len(),
                if self.selected.len() == 1 { "" } else { "s" }
            ));
        } else if let Some(folder) = &self.folder {
            parts.push(format!(
                "folder {}",
                folder
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ));
        }
        if self.selected_text.is_some() {
            parts.push("selected text".into());
        }
        if let Some(item) = &self.under_mouse {
            if !item.name.is_empty() {
                parts.push(format!("“{}” under the pointer", clip(&item.name, 40)));
            }
        }
        if parts.is_empty() {
            clip(&self.app, 40)
        } else {
            parts.join(" · ")
        }
    }
}

/// Reads the context. `deny` decides from (app file name, window title) whether
/// the foreground app is blocked; then nothing but that fact is kept.
#[cfg(windows)]
pub fn capture(deny: impl Fn(&str, &str) -> bool) -> ScreenContext {
    windows_impl::capture(deny)
}
#[cfg(not(windows))]
pub fn capture(_: impl Fn(&str, &str) -> bool) -> ScreenContext {
    ScreenContext::default()
}

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use windows::{
        core::{Interface, BSTR},
        Win32::{
            Foundation::{HWND, POINT},
            System::{
                Com::{
                    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                    IServiceProvider, CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
                },
                Variant::VARIANT,
            },
            UI::{
                Accessibility::{
                    CUIAutomation8, IUIAutomation, IUIAutomationTextPattern, UIA_TextPatternId,
                },
                Shell::{
                    IFolderView, IFolderView2, IShellBrowser, IShellItem, IShellWindows,
                    IWebBrowserApp, SID_STopLevelBrowser, ShellWindows, SIGDN_FILESYSPATH,
                    SWC_DESKTOP, SWFO_NEEDDISPATCH,
                },
                WindowsAndMessaging::{
                    GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowTextW,
                    GetWindowThreadProcessId, IsWindowVisible,
                },
            },
        },
    };
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
    };

    fn process_name(pid: u32) -> String {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return String::new();
            }
            let mut buffer = [0u16; 1024];
            let mut size = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut size) != 0;
            CloseHandle(handle);
            if !ok {
                return String::new();
            }
            let path = PathBuf::from(String::from_utf16_lossy(&buffer[..size as usize]));
            path.file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        }
    }
    fn class(hwnd: HWND) -> String {
        let mut buffer = [0u16; 128];
        let n = unsafe { GetClassNameW(hwnd, &mut buffer) };
        String::from_utf16_lossy(&buffer[..n.max(0) as usize])
    }
    fn title(hwnd: HWND) -> String {
        let mut buffer = [0u16; 512];
        let n = unsafe { GetWindowTextW(hwnd, &mut buffer) };
        String::from_utf16_lossy(&buffer[..n.max(0) as usize])
    }
    fn item_path(item: &IShellItem) -> Option<PathBuf> {
        unsafe {
            let raw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let text = raw.to_string().ok();
            CoTaskMemFree(Some(raw.0 as _));
            text.map(PathBuf::from)
        }
    }
    /// Folder and selection of one Explorer browser (a window tab or the desktop).
    fn browser_view(
        dispatch: &windows::Win32::System::Com::IDispatch,
    ) -> Option<(PathBuf, Vec<PathBuf>, bool)> {
        unsafe {
            let provider: IServiceProvider = dispatch.cast().ok()?;
            let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser).ok()?;
            let view = browser.QueryActiveShellView().ok()?;
            let visible = view
                .GetWindow()
                .map(|w| IsWindowVisible(w).as_bool())
                .unwrap_or(false);
            let folder_view: IFolderView = view.cast().ok()?;
            let folder: IShellItem = folder_view.GetFolder().ok()?;
            let path = item_path(&folder)?;
            let mut selected = vec![];
            if let Ok(view2) = folder_view.cast::<IFolderView2>() {
                if let Ok(items) = view2.GetSelection(false) {
                    let count = items.GetCount().unwrap_or(0).min(MAX_SELECTED as u32);
                    for i in 0..count {
                        if let Some(p) = items.GetItemAt(i).ok().and_then(|item| item_path(&item)) {
                            selected.push(p);
                        }
                    }
                }
            }
            Some((path, selected, visible))
        }
    }
    fn explorer(foreground: HWND, desktop: bool) -> Option<(PathBuf, Vec<PathBuf>)> {
        unsafe {
            let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
            if desktop {
                let location = VARIANT::from(0i32); // CSIDL_DESKTOP
                let mut hwnd = 0i32;
                let dispatch = windows
                    .FindWindowSW(
                        &location,
                        &VARIANT::default(),
                        SWC_DESKTOP,
                        &mut hwnd,
                        SWFO_NEEDDISPATCH,
                    )
                    .ok()?;
                return browser_view(&dispatch).map(|(p, s, _)| (p, s));
            }
            let count = windows.Count().ok()?;
            let mut fallback = None;
            for i in 0..count.min(64) {
                let Ok(dispatch) = windows.Item(&VARIANT::from(i)) else {
                    continue;
                };
                let Ok(app) = dispatch.cast::<IWebBrowserApp>() else {
                    continue;
                };
                if app.HWND().ok().map(|h| h.0) != Some(foreground.0 as isize) {
                    continue;
                }
                // Windows 11 tabs share one window: prefer the visible tab.
                if let Some((path, selected, visible)) = browser_view(&dispatch) {
                    if visible {
                        return Some((path, selected));
                    }
                    fallback.get_or_insert((path, selected));
                }
            }
            fallback
        }
    }
    fn selected_text(ui: &IUIAutomation) -> Option<String> {
        unsafe {
            let focused = ui.GetFocusedElement().ok()?;
            if focused
                .CurrentIsPassword()
                .map(|b| b.as_bool())
                .unwrap_or(true)
            {
                return None;
            }
            let pattern: IUIAutomationTextPattern =
                focused.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
            let ranges = pattern.GetSelection().ok()?;
            if ranges.Length().ok()? < 1 {
                return None;
            }
            let text: BSTR = ranges
                .GetElement(0)
                .ok()?
                .GetText(MAX_TEXT as i32 + 1)
                .ok()?;
            let text = clip(&text.to_string(), MAX_TEXT);
            (!text.is_empty()).then_some(text)
        }
    }
    fn under_mouse(
        ui: &IUIAutomation,
        point: POINT,
        folder: Option<&PathBuf>,
    ) -> Option<MouseItem> {
        unsafe {
            let element = ui.ElementFromPoint(point).ok()?;
            let name = element.CurrentName().ok()?.to_string();
            let kind = element
                .CurrentLocalizedControlType()
                .map(|t| t.to_string())
                .unwrap_or_default();
            if name.trim().is_empty() {
                return None;
            }
            // An item in the Explorer folder (or on the desktop) maps to its file,
            // whether or not Explorer hides the extension.
            let path = folder.and_then(|folder| {
                let entries = std::fs::read_dir(folder).ok()?;
                entries.take(5_000).flatten().map(|e| e.path()).find(|p| {
                    p.file_name().is_some_and(|n| n.to_string_lossy() == name)
                        || p.file_stem().is_some_and(|n| n.to_string_lossy() == name)
                })
            });
            Some(MouseItem {
                name: clip(&name, 200),
                kind: clip(&kind, 40),
                path,
            })
        }
    }
    pub fn capture(deny: impl Fn(&str, &str) -> bool) -> ScreenContext {
        let foreground = unsafe { GetForegroundWindow() };
        let mut point = POINT::default();
        let _ = unsafe { GetCursorPos(&mut point) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(foreground, Some(&mut pid)) };
        let app = process_name(pid);
        let window = title(foreground);
        if deny(&app, &window) {
            return ScreenContext {
                app,
                blocked: true,
                ..Default::default()
            };
        }
        let class = class(foreground);
        let mut context = ScreenContext {
            app: app.clone(),
            window,
            pointer: Some((point.x, point.y)),
            ..Default::default()
        };
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let ui: Option<IUIAutomation> =
            unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }.ok();
        // Read the focused selection first, before anything can move focus.
        if let Some(ui) = &ui {
            context.selected_text = selected_text(ui);
        }
        if app == "explorer.exe" {
            let desktop = matches!(class.as_str(), "Progman" | "WorkerW");
            if desktop || class == "CabinetWClass" {
                if let Some((folder, selected)) = explorer(foreground, desktop) {
                    context.folder = Some(folder);
                    context.selected = selected;
                }
            }
        }
        if let Some(ui) = &ui {
            context.under_mouse = under_mouse(ui, point, context.folder.as_ref());
        }
        drop(ui);
        if initialized {
            unsafe { CoUninitialize() };
        }
        context
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocked_apps_reveal_nothing_but_that_fact() {
        let context = ScreenContext {
            app: "1password.exe".into(),
            blocked: true,
            ..Default::default()
        };
        let value = context.prompt_value().to_string();
        assert!(!value.contains("1password"));
        assert!(value.contains("block list"));
        assert_eq!(context.summary(), "Blocked app in front: Buzu did not look");
    }
    #[test]
    fn prompt_lists_names_and_a_count_not_every_path() {
        let context = ScreenContext {
            app: "explorer.exe".into(),
            window: "Holiday".into(),
            folder: Some(PathBuf::from(r"C:\Users\me\Pictures\Holiday")),
            selected: (0..30)
                .map(|i| PathBuf::from(format!(r"C:\Users\me\Pictures\Holiday\IMG_{i}.jpg")))
                .collect(),
            under_mouse: Some(MouseItem {
                name: "IMG_3.jpg".into(),
                kind: "list item".into(),
                path: None,
            }),
            selected_text: None,
            blocked: false,
            pointer: None,
        };
        let value = context.prompt_value();
        assert_eq!(value["selectedCount"], 30);
        assert_eq!(value["selectedItems"].as_array().unwrap().len(), 20);
        assert_eq!(value["selectedItems"][0], "IMG_0.jpg");
        assert!(context.summary().starts_with("30 selected items"));
    }
    #[test]
    fn long_text_is_clipped() {
        assert_eq!(clip(&"a".repeat(10), 4), "aaaa…");
        assert_eq!(clip(" x\u{7}y ", 10), "xy");
    }
}
