//! Event-driven foreground geometry and opt-in Windows AppBar. No screen,
//! titles, keyboard, clipboard or audio. Game mode also checks for missed
//! foreground events without repeating application lookups for unchanged windows.
use crate::desktop_policy::{ChromeAddressBar, Rect};
use std::{
    cell::Cell,
    path::Path,
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering},
        Mutex,
    },
};
use tauri::{AppHandle, WebviewWindow};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, RECT},
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{
        Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
        Shell::{
            SHAppBarMessage, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_QUERYPOS,
            ABM_REMOVE, ABM_SETPOS, APPBARDATA,
        },
        WindowsAndMessaging::{
            GetAncestor, GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetShellWindow,
            GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsZoomed, KillTimer,
            PostMessageW, SetTimer, EVENT_OBJECT_FOCUS, EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_STATECHANGE, EVENT_SYSTEM_FOREGROUND, GA_ROOT, GWL_STYLE, WM_APP,
            WS_CAPTION, WS_THICKFRAME,
        },
    },
};
pub const CONTEXT_MESSAGE: u32 = WM_APP + 0x44;
pub const APPBAR_MESSAGE: u32 = WM_APP + 0x45;
pub const CONTEXT_TIMER: usize = 0x4257;
pub const YIELD_TIMER: usize = 0x4258;
pub const GAME_CONTEXT_TIMER: usize = 0x4259;
static TARGET: AtomicIsize = AtomicIsize::new(0);
static QUEUED: AtomicBool = AtomicBool::new(false);
const DOCK_FOCUS: u8 = 1;
const DOCK_GEOMETRY: u8 = 2;
static DOCK_CHANGES: AtomicU8 = AtomicU8::new(0);
static CHROME_WINDOW: AtomicIsize = AtomicIsize::new(0);
static PROBING_CHROME: AtomicBool = AtomicBool::new(false);
static CHROME_CHANGED: AtomicBool = AtomicBool::new(false);
static CHROME_BAR: Mutex<Option<(isize, Rect, ChromeAddressBar)>> = Mutex::new(None);

fn clear_chrome() {
    CHROME_WINDOW.store(0, Ordering::SeqCst);
    *CHROME_BAR.lock().unwrap() = None;
}

unsafe extern "system" fn event(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    match event {
        EVENT_SYSTEM_FOREGROUND => {
            DOCK_CHANGES.fetch_or(DOCK_FOCUS, Ordering::SeqCst);
        }
        EVENT_OBJECT_FOCUS => {
            let chrome = CHROME_WINDOW.load(Ordering::SeqCst) as HWND;
            if chrome.is_null()
                || chrome != GetForegroundWindow()
                || GetAncestor(window, GA_ROOT) != chrome
            {
                return;
            }
        }
        _ if object != 0 || child != 0 || window != GetForegroundWindow() => return,
        _ => {
            DOCK_CHANGES.fetch_or(DOCK_GEOMETRY, Ordering::SeqCst);
        }
    }
    queue_context();
}

fn queue_context() {
    let target = TARGET.load(Ordering::SeqCst) as HWND;
    if !target.is_null()
        && !QUEUED.swap(true, Ordering::SeqCst)
        && unsafe { PostMessageW(target, CONTEXT_MESSAGE, 0, 0) } == 0
    {
        QUEUED.store(false, Ordering::SeqCst);
    }
}
#[derive(Default)]
pub struct Observer {
    hooks: Vec<isize>,
    game_timer: bool,
    previous: Cell<Option<Foreground>>,
}
impl Observer {
    pub fn update(
        &mut self,
        window: &WebviewWindow,
        enabled: bool,
        watch_games: bool,
    ) -> Result<(), String> {
        let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
        if !enabled {
            self.stop();
            return Ok(());
        }
        if watch_games != self.game_timer {
            self.previous.set(None);
            unsafe {
                if watch_games {
                    self.game_timer = SetTimer(hwnd, GAME_CONTEXT_TIMER, 1000, None) != 0;
                } else {
                    KillTimer(hwnd, GAME_CONTEXT_TIMER);
                    self.game_timer = false;
                }
            }
        }
        if !self.hooks.is_empty() {
            return Ok(());
        }
        TARGET.store(hwnd as isize, Ordering::SeqCst);
        for id in [
            EVENT_SYSTEM_FOREGROUND,
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_STATECHANGE,
            EVENT_OBJECT_FOCUS,
        ] {
            let hook = unsafe { SetWinEventHook(id, id, null_mut(), Some(event), 0, 0, 2) };
            if hook.is_null() {
                self.stop();
                return Err("Windows foreground observation is unavailable".into());
            }
            self.hooks.push(hook as isize);
        }
        DOCK_CHANGES.store(DOCK_GEOMETRY, Ordering::SeqCst);
        unsafe {
            PostMessageW(hwnd, CONTEXT_MESSAGE, 0, 0);
        }
        Ok(())
    }
    pub fn stop(&mut self) {
        clear_chrome();
        let hwnd = TARGET.swap(0, Ordering::SeqCst) as HWND;
        if !hwnd.is_null() {
            unsafe {
                KillTimer(hwnd, CONTEXT_TIMER);
                KillTimer(hwnd, GAME_CONTEXT_TIMER);
            }
        }
        self.game_timer = false;
        self.previous.set(None);
        for h in self.hooks.drain(..) {
            unsafe {
                UnhookWinEvent(h as HWINEVENTHOOK);
            }
        }
        QUEUED.store(false, Ordering::SeqCst);
        DOCK_CHANGES.store(0, Ordering::SeqCst);
    }
    pub fn debounce(&self, app: &AppHandle, hwnd: HWND) {
        QUEUED.store(false, Ordering::SeqCst);
        if !self.hooks.is_empty() {
            // Foreground switches must not wait for Chrome's focus events or the
            // island's trailing geometry debounce. Resizes still coalesce.
            if DOCK_CHANGES.load(Ordering::SeqCst) & DOCK_FOCUS != 0 {
                DOCK_CHANGES.store(0, Ordering::SeqCst);
                update_dock(app, unsafe { GetForegroundWindow() });
            }
            unsafe {
                SetTimer(hwnd, CONTEXT_TIMER, 320, None);
            }
        }
    }
    pub fn active(&self) -> bool {
        !self.hooks.is_empty()
    }
    pub fn foreground(&self, from_event: bool) -> Option<Foreground> {
        if !self.active() || (!from_event && !self.game_timer) {
            return None;
        }
        let sample = unsafe {
            let hwnd = GetForegroundWindow();
            Foreground {
                hwnd,
                rect: window_rect(hwnd),
                maximized: IsZoomed(hwnd) != 0,
            }
        };
        let previous = self.previous.replace(Some(sample));
        (from_event || previous != Some(sample)).then_some(sample)
    }
}
impl Drop for Observer {
    fn drop(&mut self) {
        self.stop()
    }
}
#[derive(Clone, Copy, PartialEq)]
pub struct Foreground {
    hwnd: HWND,
    rect: Option<Rect>,
    maximized: bool,
}

fn update_dock(app: &AppHandle, hwnd: HWND) {
    if !crate::windows_dock::is_open(app) {
        return;
    }
    let state = crate::snapshot(app);
    if state.suspended || state.settings.companion.privacy {
        return;
    }
    crate::windows_dock::observe_foreground(app, hwnd);
    if state.settings.taskbar.smart_hide {
        crate::windows_dock::refresh(app);
    }
}

pub fn context(app: &AppHandle, foreground: Foreground, from_event: bool) {
    if !from_event || DOCK_CHANGES.swap(0, Ordering::SeqCst) != 0 {
        update_dock(app, foreground.hwnd);
    }
    let state = crate::snapshot(app);
    if !state.desktop.observing
        || state.settings.companion.privacy
        || (!state.visible && !state.desktop.game_mode)
        || state.suspended
    {
        return;
    }
    unsafe {
        let hwnd = foreground.hwnd;
        if hwnd.is_null() || hwnd == GetShellWindow() || hwnd == GetDesktopWindow() {
            clear_chrome();
            crate::windows_game::observe(app, 0, None, None, false);
            crate::desktop_context(app, None, None, 0, None, false);
            return;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() {
            if state.desktop.game_mode {
                crate::windows_game::observe(app, pid, None, None, false);
                crate::windows_game_hud::sync(app);
            }
            return;
        }
        let Some(rect) = foreground.rect else {
            return;
        };
        let maximized = foreground.maximized;
        let detect_chrome = state.desktop.placement == "smart"
            && !state.settings.desktop.reserve_top
            && maximized
            && has_window_frame(hwnd)
            && is_chromium_window(hwnd);
        let profiles = state.settings.desktop.profiles_enabled;
        let automatic = state.settings.desktop.auto_game_mode;
        let display = (automatic || profiles)
            .then(|| crate::windows_game::game_display(app, rect, maximized))
            .flatten();
        let process = if profiles || detect_chrome || (automatic && display.is_some()) {
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid)
        } else {
            null_mut()
        };
        let mut id = None;
        let mut steam = false;
        if !process.is_null() {
            let mut path = [0u16; 1024];
            let mut length = path.len() as u32;
            if QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length) != 0 {
                let name = String::from_utf16_lossy(&path[..length as usize]);
                id = name
                    .rsplit(['\\', '/'])
                    .next()
                    .and_then(crate::desktop_policy::app_id);
                if automatic && display.is_some() {
                    steam = id
                        .as_deref()
                        .is_some_and(|id| crate::windows_game::steam_game(Path::new(&name), id));
                }
            }
            CloseHandle(process);
        }
        crate::windows_game::observe(app, pid, id.as_deref(), display, steam);
        if detect_chrome && id.as_deref() == Some("chrome.exe") {
            CHROME_WINDOW.store(hwnd as isize, Ordering::SeqCst);
            probe_chrome(app, hwnd as isize, rect, pid, id.filter(|_| profiles));
        } else {
            clear_chrome();
            crate::desktop_context(
                app,
                id.filter(|_| profiles),
                Some(rect),
                pid,
                None,
                maximized && has_window_frame(hwnd),
            );
        }
    }
}

unsafe fn window_rect(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    (GetWindowRect(hwnd, &mut rect) != 0)
        .then(|| rect_bounds(rect.left, rect.top, rect.right, rect.bottom))
}

pub(crate) unsafe fn has_window_frame(hwnd: HWND) -> bool {
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    style & WS_THICKFRAME != 0 || style & WS_CAPTION == WS_CAPTION
}

fn rect_bounds(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
    Rect {
        x: left,
        y: top,
        w: right.saturating_sub(left).max(0) as u32,
        h: bottom.saturating_sub(top).max(0) as u32,
    }
}

unsafe fn is_chromium_window(hwnd: HWND) -> bool {
    let mut class = [0u16; 40];
    let length = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) as usize;
    class[..length]
        .iter()
        .copied()
        .eq("Chrome_WidgetWin_1".encode_utf16())
}

fn probe_chrome(app: &AppHandle, hwnd: isize, rect: Rect, pid: u32, id: Option<String>) {
    if PROBING_CHROME.swap(true, Ordering::SeqCst) {
        CHROME_CHANGED.store(true, Ordering::SeqCst);
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let is_current = move || {
            CHROME_WINDOW.load(Ordering::SeqCst) == hwnd
                && unsafe {
                    GetForegroundWindow() == hwnd as HWND
                        && IsZoomed(hwnd as HWND) != 0
                        && window_rect(hwnd as HWND) == Some(rect)
                }
        };
        let mut bar = address_bar(hwnd);
        // Chrome may rebuild the toolbar accessibility tree after maximizing.
        if bar.is_none() && is_current() && unsafe { has_window_frame(hwnd as HWND) } {
            std::thread::sleep(std::time::Duration::from_millis(120));
            if is_current() {
                bar = address_bar(hwnd);
            }
        }
        let owner = app.clone();
        let posted = app.run_on_main_thread(move || {
            PROBING_CHROME.store(false, Ordering::SeqCst);
            if is_current() {
                let framed_maximized = unsafe { has_window_frame(hwnd as HWND) };
                let bar = if framed_maximized {
                    // A missed accessibility sample should not move the shell.
                    let mut remembered = CHROME_BAR.lock().unwrap();
                    if let Some(bar) = bar {
                        *remembered = Some((hwnd, rect, bar));
                    }
                    remembered
                        .filter(|(window, bounds, _)| *window == hwnd && *bounds == rect)
                        .map(|(_, _, last)| last)
                } else {
                    clear_chrome();
                    None
                };
                crate::desktop_context(&owner, id, Some(rect), pid, bar, framed_maximized);
            }
            if CHROME_CHANGED.swap(false, Ordering::SeqCst) {
                queue_context();
            }
        });
        if posted.is_err() {
            PROBING_CHROME.store(false, Ordering::SeqCst);
        }
    });
}

// The provider lives in Chrome's UI thread. Keep queries bounded and off
// Buzu's UI thread. Only geometry and focus are requested from this element.
fn address_bar(hwnd: isize) -> Option<ChromeAddressBar> {
    use windows::Win32::{
        Foundation::HWND,
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
                COINIT_MULTITHREADED,
            },
            Variant::VARIANT,
        },
        UI::Accessibility::{
            CUIAutomation8, IUIAutomation2, TreeScope_Descendants, UIA_ClassNamePropertyId,
        },
    };
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let result = (|| {
            let ui: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
            ui.SetConnectionTimeout(200).ok()?;
            ui.SetTransactionTimeout(200).ok()?;
            let root = ui.ElementFromHandle(HWND(hwnd as _)).ok()?;
            let field_class = ui
                .CreatePropertyCondition(
                    UIA_ClassNamePropertyId,
                    &VARIANT::from("OmniboxViewViews"),
                )
                .ok()?;
            let field = root.FindFirst(TreeScope_Descendants, &field_class).ok()?;
            if field.CurrentIsOffscreen().ok()?.as_bool() {
                return None;
            }
            let raw = field.CurrentBoundingRectangle().ok()?;
            let field_rect = rect_bounds(raw.left, raw.top, raw.right, raw.bottom);
            if field_rect.h == 0 || field_rect.w == 0 {
                return None;
            }
            Some(ChromeAddressBar {
                field: field_rect,
                editing: field.CurrentHasKeyboardFocus().ok()?.as_bool(),
            })
        })();
        CoUninitialize();
        result
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum AppBarEdge {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl AppBarEdge {
    fn windows_value(self) -> u32 {
        match self {
            Self::Top => ABE_TOP,
            Self::Bottom => ABE_BOTTOM,
            Self::Left => ABE_LEFT,
            Self::Right => ABE_RIGHT,
        }
    }

    fn fit(self, rect: &mut RECT, thickness: i32) {
        match self {
            Self::Top => rect.bottom = rect.top + thickness,
            Self::Bottom => rect.top = rect.bottom - thickness,
            Self::Left => rect.right = rect.left + thickness,
            Self::Right => rect.left = rect.right - thickness,
        }
    }
}

#[derive(Default)]
pub struct AppBar {
    pub rect: Option<RECT>,
    registered: bool,
    owner: isize,
    key: Option<(i32, i32, u32, u32, u32)>,
    edge: AppBarEdge,
}
impl AppBar {
    pub(crate) fn use_taskbar_edge(&mut self, edge: crate::preferences::TaskbarEdge) -> bool {
        use crate::preferences::TaskbarEdge;
        let next = match edge {
            TaskbarEdge::Left => AppBarEdge::Left,
            TaskbarEdge::Right => AppBarEdge::Right,
            TaskbarEdge::Bottom => AppBarEdge::Bottom,
        };
        if self.edge == next {
            return false;
        }
        self.remove(std::ptr::null_mut());
        self.edge = next;
        true
    }

    pub fn configure(
        &mut self,
        window: &WebviewWindow,
        enabled: bool,
        area: crate::placement::Area,
        thickness: u32,
        force: bool,
    ) -> Result<Option<RECT>, String> {
        let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
        if self.registered && self.owner != hwnd as isize {
            self.remove(hwnd);
        }
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uCallbackMessage: APPBAR_MESSAGE,
            uEdge: self.edge.windows_value(),
            ..Default::default()
        };
        if !enabled {
            self.remove(hwnd);
            return Ok(None);
        }
        let available = match self.edge {
            AppBarEdge::Top | AppBarEdge::Bottom => area.height,
            AppBarEdge::Left | AppBarEdge::Right => area.width,
        };
        if thickness >= available.saturating_sub(64) {
            return Err("This screen is too small to reserve workspace safely".into());
        }
        let key = (area.x, area.y, area.width, area.height, thickness);
        if self.registered && self.key == Some(key) && !force {
            return Ok(self.rect);
        }
        if !self.registered {
            if unsafe { SHAppBarMessage(ABM_NEW, &mut data) } == 0 {
                return Err("Windows could not reserve workspace for Buzu".into());
            }
            self.registered = true;
            self.owner = hwnd as isize;
        }
        data.rc = RECT {
            left: area.x,
            top: area.y,
            right: area.x + area.width as i32,
            bottom: area.y + area.height as i32,
        };
        self.edge.fit(&mut data.rc, thickness as i32);
        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, &mut data);
        }
        self.edge.fit(&mut data.rc, thickness as i32);
        let unchanged = self.rect.is_some_and(|r| {
            r.left == data.rc.left
                && r.top == data.rc.top
                && r.right == data.rc.right
                && r.bottom == data.rc.bottom
        });
        if !unchanged && unsafe { SHAppBarMessage(ABM_SETPOS, &mut data) } == 0 {
            self.remove(hwnd);
            return Err("Windows could not apply the reserved workspace".into());
        }
        self.key = Some(key);
        self.rect = Some(data.rc);
        Ok(self.rect)
    }
    pub fn remove(&mut self, _hwnd: HWND) {
        if self.registered {
            let mut data = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: self.owner as HWND,
                ..Default::default()
            };
            unsafe {
                SHAppBarMessage(ABM_REMOVE, &mut data);
            }
            self.registered = false;
            self.owner = 0;
            self.key = None;
            self.rect = None;
        }
    }
    pub fn invalidate(&mut self) {
        self.key = None;
    }
}
pub fn pointer(app: &AppHandle, x: i32, y: i32) {
    crate::desktop_pointer(app, x, y);
}
