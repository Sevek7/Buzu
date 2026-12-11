//! A session-bound dock with native window controls.
use crate::{
    desktop_policy::Rect,
    dock_file_drop, dock_genie,
    dock_icons::{self, IconCache, ShellIcons},
    dock_thumbnails::{self, Slot, Thumbnail},
    dock_windows_pins::{self, Pin, Shortcut},
    placement::Area,
    preferences::{TaskbarEdge, TaskbarPreferences},
    start_apps::{self, PackagedApp},
    taskbar_trial::Trial,
    windows_desktop::{AppBar, APPBAR_MESSAGE},
    windows_tools::{self, Window},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tauri::{
    webview::PageLoadEvent, AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
            Gdi::{
                CombineRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, HRGN, RGN_ERROR, RGN_OR,
            },
        },
        Storage::Packaging::Appx::GetApplicationUserModelId,
        System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        UI::{
            Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
            Input::KeyboardAndMouse::{
                IsWindowEnabled, RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL,
                MOD_NOREPEAT, MOD_SHIFT, VK_F11,
            },
            Shell::{
                DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass,
                ABN_FULLSCREENAPP, ABN_POSCHANGED,
            },
            WindowsAndMessaging::{
                GetAncestor, GetClassNameW, GetClientRect, GetCursorPos, GetDesktopWindow,
                GetForegroundWindow, GetLastActivePopup, GetShellWindow, GetWindow, GetWindowLongW,
                GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed,
                KillTimer, PostMessageW, RegisterWindowMessageW, SetForegroundWindow, SetTimer,
                SetWindowPos, ShowWindow, ShowWindowAsync, WindowFromPoint, GA_ROOTOWNER,
                GWL_EXSTYLE, GW_ENABLEDPOPUP, GW_OWNER, MA_ACTIVATE, MA_NOACTIVATE, SWP_NOACTIVATE,
                SWP_NOZORDER, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNOACTIVATE, WA_INACTIVE,
                WM_ACTIVATE, WM_APP, WM_CLOSE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_HOTKEY,
                WM_MOUSEACTIVATE, WM_NCDESTROY, WM_QUERYENDSESSION, WM_SHOWWINDOW, WM_TIMER,
                WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            },
        },
    },
};

const LABEL: &str = "taskbar-dock";
const LAYOUT: u32 = WM_APP + 0x71;
const SUBCLASS: usize = 0x4255444B;
const WIDTH: f64 = 752.0;
const BAR: f64 = 106.0;
const PANEL: f64 = 392.0;
const QUICK_SETTINGS_HEIGHT: f64 = 412.0;
const SIDE_PANEL: f64 = 492.0;
const SOUND_PANEL: f64 = 176.0;
const SIDE_SOUND_PANEL: f64 = 287.0;
const SOUND_DETAILS: f64 = 378.0;
const SIDE_SOUND_DETAILS: f64 = 327.0;
const SYSTEM_PANEL: f64 = SOUND_DETAILS;
const SIDE_SYSTEM_PANEL: f64 = SIDE_SOUND_DETAILS;
const WINDOW_LIST_TIMER: usize = 0x425744;
const RECOVERY_TIMER: usize = 0x425745;
const SMART_HIDE_TIMER: usize = 0x425746;
const SMART_HIDE_FADE_MS: u32 = 120;
const RESTORE_SHORTCUT: i32 = 0x4244;
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();
static WINDOW_EVENTS_TARGET: AtomicIsize = AtomicIsize::new(0);
static WINDOW_LIST_QUEUED: AtomicBool = AtomicBool::new(false);
static WINDOWS_ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Presentation {
    scale: u32,
    float_over_windows: bool,
    genie_minimize: bool,
    edge: TaskbarEdge,
    smart_hide: bool,
    smart_concealed: bool,
    smart_animated: bool,
}

#[derive(Clone, Copy)]
struct EdgeReveal {
    edge: Rect,
    keep_visible: Rect,
    revealed: bool,
}

impl EdgeReveal {
    fn under_pointer(self, x: i32, y: i32) -> bool {
        let area = if self.revealed {
            self.keep_visible
        } else {
            self.edge
        };
        area.contains(x, y, 0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AnchoredPanel {
    Sound,
    Wifi,
    Tray,
}

struct Surface {
    label: String,
    monitor: Mutex<String>,
    bar: Mutex<AppBar>,
    ready: AtomicBool,
    panel: AtomicBool,
    quick_settings: AtomicBool,
    rail_apps: AtomicU32,
    anchored_panel: Mutex<Option<AnchoredPanel>>,
    sound_details: AtomicBool,
    volume_feedback: Mutex<Option<VolumeFeedback>>,
    thumbnails: Mutex<BTreeMap<String, Thumbnail>>,
    queued: AtomicBool,
    published_presentation: Mutex<Option<Presentation>>,
    drop_revision: AtomicU32,
    dropped_file: Mutex<Option<DroppedFile>>,
    rail: Mutex<Option<(TaskbarEdge, Slot)>>,
    edge_reveal: Mutex<Option<EdgeReveal>>,
    smart_concealed: AtomicBool,
    /// Monitor scale of the last placement, in thousandths. A DPI change keeps
    /// the CSS size, so the WebView may not measure its hit areas again.
    scale: AtomicU32,
}

impl Surface {
    fn new(label: String, monitor: String) -> Self {
        Self {
            label,
            monitor: Mutex::new(monitor),
            bar: Mutex::new(AppBar::default()),
            ready: AtomicBool::default(),
            panel: AtomicBool::default(),
            quick_settings: AtomicBool::default(),
            rail_apps: AtomicU32::default(),
            anchored_panel: Mutex::default(),
            sound_details: AtomicBool::default(),
            volume_feedback: Mutex::default(),
            thumbnails: Mutex::default(),
            queued: AtomicBool::default(),
            published_presentation: Mutex::default(),
            drop_revision: AtomicU32::default(),
            dropped_file: Mutex::default(),
            rail: Mutex::default(),
            edge_reveal: Mutex::default(),
            smart_concealed: AtomicBool::default(),
            scale: AtomicU32::default(),
        }
    }

    fn primary(&self) -> bool {
        self.label == LABEL
    }
}

struct WindowData {
    app: AppHandle,
    surface: Arc<Surface>,
}

#[derive(Default)]
pub(crate) struct State {
    surfaces: Mutex<BTreeMap<String, Arc<Surface>>>,
    surface_command: tokio::sync::Mutex<()>,
    sync_queued: AtomicBool,
    trial: Mutex<Option<Trial>>,
    replacement: Mutex<Option<Trial>>,
    replacement_command: tokio::sync::Mutex<()>,
    replacement_generation: AtomicU64,
    catalog: Mutex<Option<Vec<Entry>>>,
    foreground: Mutex<Option<String>>,
    open: AtomicBool,
    window_events: AtomicIsize,
    controls_requested: AtomicBool,
    reserve: AtomicBool,
}

impl State {
    fn surface(&self, label: &str) -> Option<Arc<Surface>> {
        self.surfaces.lock().unwrap().get(label).cloned()
    }

    fn surfaces(&self) -> Vec<Arc<Surface>> {
        self.surfaces.lock().unwrap().values().cloned().collect()
    }
}

pub(crate) async fn open(app: AppHandle, controls: bool) -> Result<(), String> {
    let state = app.state::<State>();
    let _command = state.surface_command.lock().await;
    let was_open = state.open.swap(true, Ordering::SeqCst);
    if controls {
        state.controls_requested.store(true, Ordering::SeqCst);
    }
    observe_foreground(&app, unsafe { GetForegroundWindow() });
    if let Err(error) = sync_surfaces(&app).await {
        if !was_open {
            close_surfaces(&app)?;
        }
        return Err(error);
    }
    if controls
        && state
            .surface(LABEL)
            .is_some_and(|surface| surface.ready.load(Ordering::SeqCst))
        && state.controls_requested.swap(false, Ordering::SeqCst)
    {
        app.emit_to(LABEL, "dock-open-controls", ())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn target_displays(app: &AppHandle) -> Result<Vec<String>, String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let settings = crate::snapshot(app).settings;
    let display = settings.taskbar.display.as_str();
    let selected = match display {
        "all" | "follow" => settings.monitor.as_deref(),
        id => Some(id),
    };
    let primary = monitors
        .iter()
        .find(|monitor| selected == Some(crate::monitor_id(monitor).as_str()))
        .map(crate::monitor_id)
        .or_else(|| {
            app.primary_monitor()
                .ok()
                .flatten()
                .as_ref()
                .map(crate::monitor_id)
        })
        .or_else(|| monitors.first().map(crate::monitor_id))
        .ok_or("Windows did not report a display")?;
    let mut ids = vec![primary.clone()];
    if display == "all" {
        let mut others: Vec<_> = monitors
            .iter()
            .map(crate::monitor_id)
            .filter(|id| id != &primary)
            .collect();
        others.sort_unstable();
        ids.extend(others);
    }
    Ok(ids)
}

async fn sync_surfaces(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<State>();
    let labels: BTreeMap<_, _> = target_displays(app)?
        .into_iter()
        .enumerate()
        .map(|(index, monitor)| {
            let label = if index == 0 {
                LABEL.into()
            } else {
                format!("{LABEL}-{index}")
            };
            (label, monitor)
        })
        .collect();
    for surface in state.surfaces() {
        if !labels.contains_key(&surface.label) {
            if let Some(window) = app.get_webview_window(&surface.label) {
                on_main(&window, |w| w.destroy().map_err(|e| e.to_string())).await?;
            }
        }
    }
    for (label, monitor) in labels {
        if let Some(surface) = state.surface(&label) {
            *surface.monitor.lock().unwrap() = monitor;
        } else {
            create_surface(app, Arc::new(Surface::new(label, monitor))).await?;
        }
    }
    refresh(app);
    Ok(())
}

pub(crate) fn sync_displays(app: &AppHandle) {
    if !is_open(app)
        || app
            .state::<State>()
            .sync_queued
            .swap(true, Ordering::SeqCst)
    {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<State>();
        let _command = state.surface_command.lock().await;
        state.sync_queued.store(false, Ordering::SeqCst);
        if state.open.load(Ordering::SeqCst) {
            if let Err(error) = sync_surfaces(&app).await {
                let owner = app.clone();
                let _ = app.run_on_main_thread(move || restore_windows_taskbar(&owner));
                crate::report(&app, error);
            }
        }
    });
}

async fn create_surface(app: &AppHandle, surface: Arc<Surface>) -> Result<(), String> {
    let state = app.state::<State>();
    state
        .surfaces
        .lock()
        .unwrap()
        .insert(surface.label.clone(), surface.clone());
    let result = async {
        let title = if surface.primary() {
            "Buzu Taskbar Preview".into()
        } else {
            format!(
                "Buzu Taskbar Preview ({})",
                surface.label.trim_start_matches("taskbar-")
            )
        };
        let window =
            WebviewWindowBuilder::new(app, &surface.label, WebviewUrl::App("dock.html".into()))
                .title(title)
                .inner_size(WIDTH, BAR)
                .visible(false)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .focusable(false)
                .focused(false)
                .resizable(false)
                .drag_and_drop(false)
                .disable_drag_drop_handler()
                .build()
                .map_err(|e| e.to_string())?;
        let drop_surface = surface.clone();
        if let Err(error) = dock_file_drop::watch(&window, move |window, path, point| {
            receive_file_drop(window, &drop_surface, path, point);
        }) {
            let _ = window.destroy();
            return Err(error.to_string());
        }
        let view = surface.clone();
        let result = on_main(&window, move |window| {
            crate::windows_lifecycle::frameless(window)?;
            if let Ok(hwnd) = window.hwnd() {
                crate::dock_peek::exclude(hwnd.0 as HWND);
            }
            install(window, view.clone())?;
            if view.primary() {
                refresh_observer(window.app_handle());
            }
            layout(window, &view)
        })
        .await;
        if result.is_err() {
            let _ = window.destroy();
        }
        result
    }
    .await;
    if result.is_err() {
        state.surfaces.lock().unwrap().remove(&surface.label);
    }
    result
}

async fn on_main<T: Send + 'static>(
    window: &WebviewWindow,
    run: impl FnOnce(&WebviewWindow) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let owner = window.clone();
    let (send, receive) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            let _ = send.send(run(&owner));
        })
        .map_err(|e| e.to_string())?;
    receive.await.map_err(|_| "The preview window closed")?
}

fn install(window: &WebviewWindow, surface: Arc<Surface>) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE};
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
    TASKBAR_CREATED.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    let primary = surface.primary();
    let data = Box::into_raw(Box::new(WindowData {
        app: window.app_handle().clone(),
        surface,
    }));
    if unsafe { SetWindowSubclass(hwnd, Some(procedure), SUBCLASS, data as usize) } == 0 {
        unsafe { drop(Box::from_raw(data)) };
        return Err("Windows could not observe the taskbar preview".into());
    }
    if !primary {
        return Ok(());
    }
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_DESTROY,
            EVENT_OBJECT_HIDE,
            std::ptr::null_mut(),
            Some(window_list_event),
            0,
            0,
            2,
        )
    };
    if !hook.is_null() {
        WINDOW_EVENTS_TARGET.store(hwnd as isize, Ordering::SeqCst);
        window
            .app_handle()
            .state::<State>()
            .window_events
            .store(hook as isize, Ordering::SeqCst);
    }
    Ok(())
}

unsafe extern "system" fn window_list_event(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetTimer, EVENT_OBJECT_DESTROY, EVENT_OBJECT_SHOW, GWL_STYLE, WS_CHILD,
    };
    let target = WINDOW_EVENTS_TARGET.load(Ordering::SeqCst) as HWND;
    if target.is_null()
        || hwnd.is_null()
        || object != 0
        || child != 0
        || !observe_window_list(target)
        || GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CHILD != 0
    {
        return;
    }
    if event == EVENT_OBJECT_DESTROY || (event == EVENT_OBJECT_SHOW && IsIconic(hwnd) == 0) {
        dock_genie::forget(hwnd);
    }
    if !WINDOW_LIST_QUEUED.swap(true, Ordering::SeqCst)
        && SetTimer(target, WINDOW_LIST_TIMER, 180, None) == 0
    {
        WINDOW_LIST_QUEUED.store(false, Ordering::SeqCst);
    }
}

unsafe fn observe_window_list(target: HWND) -> bool {
    if IsWindowVisible(target) != 0 {
        return true;
    }
    // The primary dock owns the observer even when only a secondary dock is visible.
    let mut data = 0;
    if GetWindowSubclass(target, Some(procedure), SUBCLASS, &mut data) == 0 {
        return false;
    }
    let window = &*(data as *const WindowData);
    window.surface.smart_concealed.load(Ordering::SeqCst)
}

pub(crate) fn refresh(app: &AppHandle) {
    if let Some(state) = app.try_state::<State>() {
        for surface in state.surfaces() {
            if let Some(window) = app.get_webview_window(&surface.label) {
                if let Ok(handle) = window.hwnd() {
                    queue(&surface, handle.0 as HWND);
                }
            }
        }
    }
}

pub(crate) fn emit_docks<P: Serialize + Clone>(app: &AppHandle, event: &str, payload: P) {
    for surface in app.state::<State>().surfaces() {
        let _ = app.emit_to(surface.label.as_str(), event, payload.clone());
    }
}

pub(crate) fn is_open(app: &AppHandle) -> bool {
    app.try_state::<State>()
        .is_some_and(|state| state.open.load(Ordering::SeqCst))
}

pub(crate) fn wants_pointer(app: &AppHandle) -> bool {
    app.try_state::<State>().is_some_and(|state| {
        state
            .surfaces
            .lock()
            .unwrap()
            .values()
            .any(|surface| surface.edge_reveal.lock().unwrap().is_some())
    })
}

pub(crate) fn wants_panel_clicks(app: &AppHandle) -> bool {
    app.try_state::<State>().is_some_and(|state| {
        state.surfaces().iter().any(|surface| {
            surface.panel.load(Ordering::SeqCst)
                && app
                    .get_webview_window(&surface.label)
                    .and_then(|window| window.hwnd().ok())
                    .is_some_and(|handle| unsafe { IsWindowVisible(handle.0 as HWND) != 0 })
        })
    })
}

pub(crate) fn pointer_pressed(app: &AppHandle) {
    let mut point = POINT::default();
    if unsafe { GetCursorPos(&mut point) } == 0 {
        return;
    }
    let target = unsafe { WindowFromPoint(point) };
    for surface in app.state::<State>().surfaces() {
        if !surface.panel.load(Ordering::SeqCst) {
            continue;
        }
        if let Some(window) = app.get_webview_window(&surface.label) {
            if window
                .hwnd()
                .is_ok_and(|handle| !panel_owns(handle.0 as HWND, target))
            {
                let _ = window.emit_to(window.label(), "dock-outside-pointer", ());
            }
        }
    }
}

fn panel_owns(hwnd: HWND, target: HWND) -> bool {
    target == hwnd || (!target.is_null() && unsafe { GetAncestor(target, GA_ROOTOWNER) } == hwnd)
}

pub(crate) fn pointer(app: &AppHandle, x: i32, y: i32) {
    let state = app.state::<State>();
    for surface in state.surfaces.lock().unwrap().values() {
        let mut reveal = surface.edge_reveal.lock().unwrap();
        let Some(reveal) = reveal.as_mut() else {
            continue;
        };
        let inside = reveal.under_pointer(x, y);
        if inside != reveal.revealed {
            reveal.revealed = inside;
            if let Some(window) = app.get_webview_window(&surface.label) {
                if let Ok(handle) = window.hwnd() {
                    queue(surface, handle.0 as HWND);
                }
            }
        }
    }
}

fn refresh_observer(app: &AppHandle) {
    if let Some(companion) = app.get_webview_window("companion") {
        crate::windows_lifecycle::refresh_desktop(&companion);
        crate::windows_lifecycle::refresh_cursor(&companion);
    }
}

pub(crate) fn observe_foreground(app: &AppHandle, hwnd: HWND) {
    let hwnd = taskbar_foreground(hwnd);
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    // Opening the dock itself keeps the highlight on the last external window.
    if pid == std::process::id() {
        return;
    }
    if pid != 0 && unsafe { IsIconic(hwnd) == 0 } {
        dock_genie::forget(hwnd);
    }
    let eligible = pid != 0 && unsafe { hwnd != GetShellWindow() && hwnd != GetDesktopWindow() };
    let next = eligible.then(|| window_id(pid, hwnd));
    let Some(state) = app.try_state::<State>() else {
        return;
    };
    {
        let mut current = state.foreground.lock().unwrap();
        if *current == next {
            return;
        }
        *current = next.clone();
    }
    if state.open.load(Ordering::SeqCst) {
        emit_docks(app, "dock-windows-changed", next);
    }
}

fn queue(surface: &Surface, hwnd: HWND) {
    if !surface.queued.swap(true, Ordering::SeqCst)
        && unsafe { PostMessageW(hwnd, LAYOUT, 0, 0) } == 0
    {
        surface.queued.store(false, Ordering::SeqCst);
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    let data = data as *mut WindowData;
    let WindowData { app, surface, .. } = &*data;
    let state = app.state::<State>();
    match message {
        WM_TIMER if wparam == SMART_HIDE_TIMER => {
            KillTimer(hwnd, SMART_HIDE_TIMER);
            if surface.smart_concealed.load(Ordering::SeqCst) {
                ShowWindow(hwnd, SW_HIDE);
            }
            return 0;
        }
        WM_TIMER if wparam == WINDOW_LIST_TIMER => {
            KillTimer(hwnd, WINDOW_LIST_TIMER);
            WINDOW_LIST_QUEUED.store(false, Ordering::SeqCst);
            emit_docks(app, "dock-list-changed", ());
            return 0;
        }
        WM_TIMER if wparam == RECOVERY_TIMER => {
            let active = state
                .replacement
                .lock()
                .unwrap()
                .as_mut()
                .is_some_and(Trial::active);
            if !active {
                stop_replacement(app, hwnd);
                refresh(app);
            }
            return 0;
        }
        WM_HOTKEY if wparam == RESTORE_SHORTCUT as usize => {
            stop_replacement(app, hwnd);
            refresh(app);
            if let Err(error) = crate::remember_taskbar(app, false) {
                crate::report(app, error);
            }
            return 0;
        }
        WM_QUERYENDSESSION if surface.primary() => {
            stop_replacement(app, hwnd);
            refresh(app);
        }
        WM_MOUSEACTIVATE => {
            observe_foreground(app, GetForegroundWindow());
            // Deliver the click to WebView2 without activating the collapsed rail.
            return if surface.panel.load(Ordering::SeqCst) {
                MA_ACTIVATE
            } else {
                MA_NOACTIVATE
            } as LRESULT;
        }
        WM_ACTIVATE
            if wparam as u16 == WA_INACTIVE as u16
                && surface.panel.load(Ordering::SeqCst)
                && !panel_owns(hwnd, lparam as HWND) =>
        {
            let _ = app.emit_to(surface.label.as_str(), "dock-outside-pointer", ());
        }
        WM_SHOWWINDOW if surface.panel.load(Ordering::SeqCst) => {
            crate::refresh_cursor(app);
        }
        APPBAR_MESSAGE if wparam == ABN_POSCHANGED as usize => {
            if let Ok(mut bar) = surface.bar.try_lock() {
                bar.invalidate();
            }
            queue(surface, hwnd);
            return 0;
        }
        APPBAR_MESSAGE if wparam == ABN_FULLSCREENAPP as usize => {
            // Recheck the foreground even if layout removes this AppBar reservation.
            queue(surface, hwnd);
            return 0;
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            dock_genie::clear();
            queue(surface, hwnd);
        }
        LAYOUT => {
            surface.queued.store(false, Ordering::SeqCst);
            if let Some(window) = app.get_webview_window(&surface.label) {
                if let Err(error) = layout(&window, surface) {
                    if replacement_active(app) {
                        restore_windows_taskbar(app);
                    }
                    crate::problem_report::warn("taskbar", &error);
                }
            }
            return 0;
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(procedure), id);
            dock_genie::clear();
            surface.thumbnails.lock().unwrap().clear();
            release(app, hwnd, surface);
            drop(Box::from_raw(data));
        }
        message if message != 0 && TASKBAR_CREATED.get() == Some(&message) => {
            if surface.primary() {
                let same_shell = state
                    .replacement
                    .lock()
                    .unwrap()
                    .as_mut()
                    .is_some_and(|worker| {
                        worker.same_shell() && worker.hide_windows_taskbars().is_ok()
                    });
                if !same_shell {
                    stop_replacement(app, hwnd);
                    refresh(app);
                }
            }
            if let Ok(mut bar) = surface.bar.try_lock() {
                bar.remove(hwnd);
            }
            queue(surface, hwnd);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

pub(crate) fn replacement_active(app: &AppHandle) -> bool {
    app.state::<State>().replacement.lock().unwrap().is_some()
}

pub(crate) fn restore_windows_taskbar(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        if let Ok(hwnd) = window.hwnd() {
            let hwnd = hwnd.0 as HWND;
            stop_replacement(app, hwnd);
            refresh(app);
            return;
        }
    }
    tauri::async_runtime::spawn_blocking(crate::taskbar_trial::recover_if_orphaned);
}

fn stop_replacement(app: &AppHandle, hwnd: HWND) {
    let state = app.state::<State>();
    state.replacement_generation.fetch_add(1, Ordering::SeqCst);
    let worker = state.replacement.lock().unwrap().take();
    if let Some(worker) = worker {
        unsafe {
            KillTimer(hwnd, RECOVERY_TIMER);
            UnregisterHotKey(hwnd, RESTORE_SHORTCUT);
        }
        let _ = app.emit("dock-replacement-changed", false);
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if !worker.finish() {
                crate::taskbar_trial::recover_if_orphaned();
            }
            refresh(&app);
        });
    }
}

fn close_surfaces(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<State>();
    state.open.store(false, Ordering::SeqCst);
    state.controls_requested.store(false, Ordering::SeqCst);
    for surface in state.surfaces().into_iter().rev() {
        if let Some(window) = app.get_webview_window(&surface.label) {
            window.destroy().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn release(app: &AppHandle, hwnd: HWND, surface: &Arc<Surface>) {
    let state = app.state::<State>();
    surface.bar.lock().unwrap().remove(hwnd);
    {
        let mut surfaces = state.surfaces.lock().unwrap();
        if surfaces
            .get(&surface.label)
            .is_some_and(|registered| Arc::ptr_eq(registered, surface))
        {
            surfaces.remove(&surface.label);
        }
    }
    if !surface.primary() {
        if surface.panel.load(Ordering::SeqCst) {
            crate::refresh_cursor(app);
        }
        return;
    }
    WINDOW_EVENTS_TARGET.store(0, Ordering::SeqCst);
    WINDOW_LIST_QUEUED.store(false, Ordering::SeqCst);
    let hook = state.window_events.swap(0, Ordering::SeqCst) as HWINEVENTHOOK;
    if !hook.is_null() {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::KillTimer(hwnd, WINDOW_LIST_TIMER);
            UnhookWinEvent(hook);
        }
    }
    if state.open.swap(false, Ordering::SeqCst) {
        let _ = close_surfaces(app);
    }
    state.controls_requested.store(false, Ordering::SeqCst);
    state.reserve.store(false, Ordering::SeqCst);
    stop_replacement(app, hwnd);
    state.trial.lock().unwrap().take();
    state.catalog.lock().unwrap().take();
    refresh_observer(app);
}

pub(crate) fn shutdown(app: &AppHandle) {
    crate::dock_peek::end();
    dock_genie::clear();
    if let Some(state) = app.try_state::<State>() {
        state.replacement.lock().unwrap().take();
        state.trial.lock().unwrap().take();
        for surface in state.surfaces() {
            surface.bar.lock().unwrap().remove(std::ptr::null_mut());
        }
    }
}

fn foreground_bounds() -> Option<(Rect, bool)> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null()
            || hwnd == GetDesktopWindow()
            || hwnd == GetShellWindow()
            || IsIconic(hwnd) != 0
        {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let mut class = [0u16; 48];
        let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) as usize;
        if [
            "WorkerW",
            "Progman",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
        ]
        .iter()
        .any(|name| class[..len].iter().copied().eq(name.encode_utf16()))
        {
            return None;
        }
        let mut bounds = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut bounds as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        ) < 0
            && GetWindowRect(hwnd, &mut bounds) == 0
        {
            return None;
        }
        Some((
            Rect {
                x: bounds.left,
                y: bounds.top,
                w: (bounds.right - bounds.left).max(0) as u32,
                h: (bounds.bottom - bounds.top).max(0) as u32,
            },
            IsZoomed(hwnd) != 0 && crate::windows_desktop::has_window_frame(hwnd),
        ))
    }
}

fn reveal_area(
    rail: Rect,
    display: Area,
    work: RECT,
    position: TaskbarEdge,
    slop: i32,
) -> EdgeReveal {
    let right = display.x + display.width as i32;
    let bottom = display.y + display.height as i32;
    let (edge, keep_visible) = match position {
        TaskbarEdge::Bottom => {
            let start = (work.bottom - slop).max(display.y);
            (
                Rect {
                    y: start,
                    h: (bottom - start) as u32,
                    ..rail
                },
                Rect {
                    h: (bottom - rail.y) as u32,
                    ..rail
                },
            )
        }
        TaskbarEdge::Left => {
            let end = (work.left + slop).min(right);
            (
                Rect {
                    x: display.x,
                    w: (end - display.x) as u32,
                    ..rail
                },
                Rect {
                    x: display.x,
                    w: (rail.x - display.x) as u32 + rail.w,
                    ..rail
                },
            )
        }
        TaskbarEdge::Right => {
            let start = (work.right - slop).max(display.x);
            (
                Rect {
                    x: start,
                    w: (right - start) as u32,
                    ..rail
                },
                Rect {
                    w: (right - rail.x) as u32,
                    ..rail
                },
            )
        }
    };
    EdgeReveal {
        edge,
        keep_visible,
        revealed: false,
    }
}

#[cfg(test)]
mod viewport_tests {
    use super::*;

    #[test]
    fn stale_hit_areas_are_refused() {
        // 992×69 CSS pixels measured at 125% on a 1240×86 window.
        let current = Viewport {
            width: 1240,
            height: 86,
        };
        assert!(current.matches(1240, 86));
        assert!(current.matches(1239, 87));
        // Measured at 100% before the window moved to the 125% screen.
        let old_scale = Viewport {
            width: 992,
            height: 69,
        };
        assert!(!old_scale.matches(1240, 86));
        // Measured before the window grew to its final width.
        let early = Viewport {
            width: 190,
            height: 86,
        };
        assert!(!early.matches(1240, 86));
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cover {
    Show,
    /// Hidden until the pointer reaches the screen edge.
    Conceal,
    Hide,
}

/// "Hide when covered" steps aside only for a true full-screen window on this
/// rail's own display (F11, full-screen video): normal and maximized windows,
/// which still have a frame, leave it visible. Other modes keep hiding outright
/// for full screen.
fn cover_decision(
    smart_hide: bool,
    fullscreen: bool,
    foreground: Option<(Rect, bool)>,
    area: Area,
) -> Cover {
    let covers = foreground
        .is_some_and(|(bounds, framed_maximized)| !framed_maximized && bounds.covers(area));
    match (smart_hide, covers) {
        (true, true) => Cover::Conceal,
        (true, false) => Cover::Show,
        (false, _) if covers || fullscreen => Cover::Hide,
        (false, _) => Cover::Show,
    }
}

#[cfg(test)]
mod cover_tests {
    use super::*;

    const SECOND: Area = Area {
        x: -2560,
        y: -121,
        width: 2560,
        height: 1440,
    };

    #[test]
    fn hide_when_covered_stays_visible_over_a_maximized_window() {
        // A maximized Chrome on a display without a Windows taskbar: its frame
        // bounds cover the whole display, yet it still has a frame.
        let maximized = Rect {
            x: -2560,
            y: -121,
            w: 2560,
            h: 1440,
        };
        assert_eq!(
            cover_decision(true, false, Some((maximized, true)), SECOND),
            Cover::Show
        );
        let normal = Rect {
            x: -2000,
            y: 100,
            w: 1200,
            h: 1300,
        };
        assert_eq!(
            cover_decision(true, false, Some((normal, false)), SECOND),
            Cover::Show
        );
    }

    #[test]
    fn hide_when_covered_conceals_for_full_screen_on_its_own_display_only() {
        let full = Rect {
            x: -2560,
            y: -121,
            w: 2560,
            h: 1440,
        };
        assert_eq!(
            cover_decision(true, true, Some((full, false)), SECOND),
            Cover::Conceal
        );
        let first = Area {
            x: 0,
            y: 0,
            width: 1920,
            height: 1200,
        };
        // Full screen on the second display leaves the first display's rail alone.
        assert_eq!(
            cover_decision(true, true, Some((full, false)), first),
            Cover::Show
        );
    }

    #[test]
    fn other_modes_still_hide_for_full_screen() {
        let full = Rect {
            x: -2560,
            y: -121,
            w: 2560,
            h: 1440,
        };
        assert_eq!(
            cover_decision(false, false, Some((full, false)), SECOND),
            Cover::Hide
        );
        assert_eq!(cover_decision(false, true, None, SECOND), Cover::Hide);
        assert_eq!(
            cover_decision(false, false, Some((full, true)), SECOND),
            Cover::Show
        );
    }
}

#[cfg(test)]
mod smart_hide_tests {
    use super::*;

    #[test]
    fn a_hidden_bottom_dock_reveals_from_its_edge_and_stays_open_across_the_gap() {
        let display = Area {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let rail = Rect {
            x: 760,
            y: 955,
            w: 400,
            h: 75,
        };
        let mut reveal = reveal_area(rail, display, work, TaskbarEdge::Bottom, 7);
        assert!(!reveal.under_pointer(960, 980));
        assert!(!reveal.under_pointer(500, 1079));
        assert!(reveal.under_pointer(960, 1039));
        assert!(reveal.under_pointer(960, 1079));
        reveal.revealed = true;
        assert!(reveal.under_pointer(960, 980));
        assert!(!reveal.under_pointer(960, 940));
    }

    #[test]
    fn a_side_dock_uses_its_own_display_edge_even_with_negative_coordinates() {
        let display = Area {
            x: -1280,
            y: 0,
            width: 1280,
            height: 1024,
        };
        let work = RECT {
            left: -1280,
            top: 0,
            right: 0,
            bottom: 984,
        };
        let rail = Rect {
            x: -78,
            y: 310,
            w: 70,
            h: 350,
        };
        let mut reveal = reveal_area(rail, display, work, TaskbarEdge::Right, 7);
        assert!(!reveal.under_pointer(0, 500));
        assert!(!reveal.under_pointer(-1, 200));
        assert!(reveal.under_pointer(-1, 500));
        reveal.revealed = true;
        assert!(reveal.under_pointer(-62, 500));
        assert!(!reveal.under_pointer(-90, 500));
    }
}

fn update_edge_reveal(
    app: &AppHandle,
    hwnd: HWND,
    surface: &Surface,
    next: Option<EdgeReveal>,
) -> bool {
    let mut reveal = surface.edge_reveal.lock().unwrap();
    let registration_changed = reveal.is_some() != next.is_some();
    *reveal = next.map(|mut next| {
        let mut cursor = POINT::default();
        // Keep the available rail stable while the user is already using it.
        next.revealed = reveal.is_some_and(|previous| previous.revealed)
            || (reveal.is_none() && unsafe { IsWindowVisible(hwnd) != 0 });
        next.revealed =
            unsafe { GetCursorPos(&mut cursor) != 0 } && next.under_pointer(cursor.x, cursor.y);
        next
    });
    let concealed = reveal.is_some_and(|reveal| !reveal.revealed);
    drop(reveal);
    if registration_changed {
        crate::refresh_cursor(app);
    }
    concealed
}

fn layout(window: &WebviewWindow, surface: &Surface) -> Result<(), String> {
    let app = window.app_handle();
    let state = app.state::<State>();
    let snapshot = crate::snapshot(app);
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
    let fullscreen = crate::host(app).desktop.lock().unwrap().fullscreen;
    let taskbar = &snapshot.settings.taskbar;
    let floats = taskbar.float_over_windows || taskbar.smart_hide;
    let ready = surface.ready.load(Ordering::SeqCst);
    let blocked = snapshot.suspended || snapshot.settings.companion.privacy;
    // Games and fullscreen windows only suspend the rail. The recovery worker
    // keeps Windows' taskbars concealed until replacement actually ends.
    if ready && blocked && surface.primary() && replacement_active(app) {
        stop_replacement(app, hwnd);
        refresh(app);
    }
    let replacing = replacement_active(app);
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let monitor_id = surface.monitor.lock().unwrap().clone();
    let monitor = monitors
        .iter()
        .find(|m| crate::monitor_id(m) == monitor_id)
        .cloned();
    // A dock can receive WM_DISPLAYCHANGE before the surface list has been synced.
    // The primary rail can move immediately to the surviving screen.
    let monitor = monitor.or_else(|| {
        surface
            .primary()
            .then(|| {
                app.primary_monitor()
                    .ok()
                    .flatten()
                    .or_else(|| monitors.into_iter().next())
            })
            .flatten()
    });
    let Some(monitor) = monitor else {
        update_edge_reveal(app, hwnd, surface, None);
        surface.smart_concealed.store(false, Ordering::SeqCst);
        unsafe { KillTimer(hwnd, SMART_HIDE_TIMER) };
        dock_genie::clear();
        surface.thumbnails.lock().unwrap().clear();
        surface.bar.lock().unwrap().remove(hwnd);
        unsafe { ShowWindow(hwnd, SW_HIDE) };
        if replacing && surface.primary() {
            stop_replacement(app, hwnd);
            refresh(app);
        }
        return Ok(());
    };
    let monitor_id = crate::monitor_id(&monitor);
    let scale = monitor.scale_factor();
    let pixels = |logical: f64| (logical * scale).round() as u32;
    let origin = monitor.position();
    let display = monitor.size();
    let area = Area {
        x: origin.x,
        y: origin.y,
        width: display.width,
        height: display.height,
    };
    let unavailable = !ready || blocked || snapshot.desktop.gaming;
    let active = (!unavailable).then(foreground_bounds).flatten();
    let cover = cover_decision(taskbar.smart_hide, fullscreen, active, area);
    let hide = unavailable || cover == Cover::Hide;
    if hide || !taskbar.genie_minimize || snapshot.settings.companion.reduced_motion {
        dock_genie::clear();
    }
    if hide {
        if unsafe { IsWindowVisible(hwnd) } != 0 {
            surface.drop_revision.fetch_add(1, Ordering::SeqCst);
            let _ = window.emit_to(window.label(), "dock-file-drag", FileDrag::Clear);
        }
        surface.dropped_file.lock().unwrap().take();
        surface.thumbnails.lock().unwrap().clear();
    }
    let percent = taskbar.scale;
    let factor = f64::from(percent) / 100.0;
    let thickness = BAR * factor;
    let reserve = !hide && !floats && (state.reserve.load(Ordering::SeqCst) || replacing);
    let (reserved, released, moved) = {
        let mut bar = surface.bar.lock().unwrap();
        let had_reservation = bar.rect.is_some();
        let moved = bar.use_taskbar_edge(taskbar.edge);
        if moved {
            dock_genie::clear();
            surface.thumbnails.lock().unwrap().clear();
        }
        (
            bar.configure(window, reserve, area, pixels(thickness), false)?,
            had_reservation && (moved || !reserve),
            moved,
        )
    };
    // The monitor snapshot was taken before ABM_REMOVE could free its work area.
    let refreshed = if released {
        app.available_monitors().ok().and_then(|list| {
            list.into_iter()
                .find(|m| crate::monitor_id(m) == monitor_id)
        })
    } else {
        None
    };
    let work = refreshed.as_ref().unwrap_or(&monitor).work_area();
    let edges = reserved.unwrap_or(RECT {
        left: work.position.x,
        top: work.position.y,
        right: work.position.x + work.size.width as i32,
        bottom: work.position.y + work.size.height as i32,
    });
    let expanded = surface.panel.load(Ordering::SeqCst);
    let panel = *surface.anchored_panel.lock().unwrap();
    let sound = panel == Some(AnchoredPanel::Sound);
    let sound_details = sound && surface.sound_details.load(Ordering::SeqCst);
    let rail_apps = f64::from(surface.rail_apps.load(Ordering::SeqCst));
    let rail_length = match taskbar.edge {
        TaskbarEdge::Bottom => 370.0 + 68.0 * rail_apps,
        TaskbarEdge::Left | TaskbarEdge::Right => 200.0 + 57.0 * rail_apps,
    };
    let length = WIDTH.max(rail_length) * factor;
    let inset = if replacing { pixels(3.0) as i32 } else { 0 };
    let (width, height, x, y) = match taskbar.edge {
        TaskbarEdge::Bottom => {
            let width = pixels(if expanded { length.max(520.0) } else { length })
                .min((edges.right - edges.left).max(1) as u32);
            let extra = if !sound && panel.is_some() {
                SYSTEM_PANEL
            } else if sound_details {
                SOUND_DETAILS
            } else if sound {
                SOUND_PANEL
            } else if expanded && surface.quick_settings.load(Ordering::SeqCst) {
                QUICK_SETTINGS_HEIGHT
            } else if expanded {
                PANEL - BAR
            } else {
                0.0
            };
            let height = pixels(thickness + extra)
                .min((edges.bottom - work.position.y - inset).max(1) as u32);
            (
                width,
                height,
                edges.left + (edges.right - edges.left - width as i32) / 2,
                edges.bottom - height as i32 - inset,
            )
        }
        TaskbarEdge::Left | TaskbarEdge::Right => {
            let left = taskbar.edge == TaskbarEdge::Left;
            let available = if left {
                work.position.x + work.size.width as i32 - edges.left
            } else {
                edges.right - work.position.x
            };
            let extra = if !sound && panel.is_some() {
                SIDE_SYSTEM_PANEL
            } else if sound_details {
                SIDE_SOUND_DETAILS
            } else if sound {
                SIDE_SOUND_PANEL
            } else if expanded {
                SIDE_PANEL
            } else {
                0.0
            };
            let width = pixels(thickness + extra).min((available - inset).max(1) as u32);
            let height = pixels(length).min((edges.bottom - edges.top).max(1) as u32);
            let x = if left {
                edges.left + inset
            } else {
                edges.right - inset - width as i32
            };
            (
                width,
                height,
                x,
                edges.top + (edges.bottom - edges.top - height as i32) / 2,
            )
        }
    };
    let size = PhysicalSize::new(width, height);
    let position = PhysicalPosition::new(x, y);
    let scale_key = (scale * 1000.0).round() as u32;
    let rescaled = surface.scale.swap(scale_key, Ordering::SeqCst) != scale_key;
    let resized = window.inner_size().ok() != Some(size);
    if (resized || window.outer_position().ok() != Some(position))
        && unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x,
                y,
                width as i32,
                height as i32,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
        } == 0
    {
        return Err("Windows could not move the Buzu taskbar".into());
    }
    // Keep the measured side regions across unrelated placement refreshes.
    // A resize or edge change gives the WebView room to measure its new layout.
    if resized || rescaled || moved || !ready {
        crate::windows_lifecycle::surface_region(
            window,
            f64::from(width) / scale,
            f64::from(height) / scale,
            19.,
            0.,
        )?;
    }
    let smart_reveal = active
        .filter(|_| cover == Cover::Conceal && !hide)
        .and_then(|(bounds, _)| {
            let mut rail = Rect {
                x,
                y,
                w: width,
                h: height,
            };
            if let Some((edge, slot)) = *surface.rail.lock().unwrap() {
                if edge == taskbar.edge && slot.inside(width as i32, height as i32) {
                    let slot = slot.rect();
                    rail = Rect {
                        x: x + slot.left,
                        y: y + slot.top,
                        w: (slot.right - slot.left) as u32,
                        h: (slot.bottom - slot.top) as u32,
                    };
                }
            }
            (bounds.overlap(rail) > 0)
                .then(|| reveal_area(rail, area, edges, taskbar.edge, pixels(7.0) as i32))
        });
    let smart_concealed = update_edge_reveal(app, hwnd, surface, smart_reveal) && !expanded;
    let was_concealed = surface
        .smart_concealed
        .swap(smart_concealed, Ordering::SeqCst);
    if smart_concealed && !was_concealed {
        surface.drop_revision.fetch_add(1, Ordering::SeqCst);
        let _ = window.emit_to(window.label(), "dock-file-drag", FileDrag::Clear);
        surface.dropped_file.lock().unwrap().take();
        surface.thumbnails.lock().unwrap().clear();
    }
    if blocked {
        if let Ok(mut trial) = state.trial.try_lock() {
            trial.take();
        }
    }
    if ready {
        let presentation = Presentation {
            scale: percent,
            float_over_windows: floats,
            genie_minimize: taskbar.genie_minimize,
            edge: taskbar.edge,
            smart_hide: taskbar.smart_hide,
            smart_concealed,
            smart_animated: taskbar.smart_hide && !snapshot.settings.companion.reduced_motion,
        };
        let previous = surface
            .published_presentation
            .lock()
            .unwrap()
            .replace(presentation);
        if previous != Some(presentation) {
            let _ = app.emit_to(window.label(), "dock-presentation-changed", presentation);
        }
    }
    unsafe {
        let shown = IsWindowVisible(hwnd) != 0;
        if hide || !smart_concealed {
            KillTimer(hwnd, SMART_HIDE_TIMER);
            if hide == shown {
                ShowWindow(hwnd, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
                if !hide {
                    let _ = app.emit_to(window.label(), "dock-list-changed", ());
                }
            }
        } else if shown
            && !was_concealed
            && (snapshot.settings.companion.reduced_motion
                || SetTimer(hwnd, SMART_HIDE_TIMER, SMART_HIDE_FADE_MS, None) == 0)
        {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
    Ok(())
}

pub(crate) fn allowed(window: &WebviewWindow) -> Result<(), String> {
    registered_surface(window)?;
    if crate::snapshot(window.app_handle())
        .settings
        .companion
        .privacy
    {
        return Err("Turn off Privacy Shield to use the taskbar preview".into());
    }
    if crate::snapshot(window.app_handle()).suspended {
        return Err("The taskbar preview is suspended".into());
    }
    Ok(())
}

fn registered_surface(window: &WebviewWindow) -> Result<Arc<Surface>, String> {
    window
        .app_handle()
        .state::<State>()
        .surface(window.label())
        .ok_or_else(|| "This command belongs to the taskbar preview".into())
}

pub(crate) fn anchored_panel_open(window: &WebviewWindow, panel: AnchoredPanel) -> bool {
    registered_surface(window)
        .is_ok_and(|surface| *surface.anchored_panel.lock().unwrap() == Some(panel))
}

pub(super) fn panel_open(window: &WebviewWindow) -> bool {
    registered_surface(window).is_ok_and(|surface| surface.panel.load(Ordering::SeqCst))
}

pub(crate) fn is_surface(window: &WebviewWindow) -> bool {
    registered_surface(window).is_ok()
}

pub(crate) fn activity_auto_allowed(window: &WebviewWindow) -> bool {
    let app = window.app_handle();
    let snapshot = crate::snapshot(app);
    if !window.is_visible().unwrap_or(false)
        || snapshot.desktop.gaming
        || crate::host(app).desktop.lock().unwrap().fullscreen
    {
        return false;
    }
    !foreground_bounds().is_some_and(|(bounds, framed_maximized)| {
        !framed_maximized
            && app.available_monitors().is_ok_and(|monitors| {
                monitors.iter().any(|monitor| {
                    bounds.covers(Area {
                        x: monitor.position().x,
                        y: monitor.position().y,
                        width: monitor.size().width,
                        height: monitor.size().height,
                    })
                })
            })
    })
}

fn visible_windows() -> Vec<Window> {
    windows_tools::window_list()
        .into_iter()
        .filter(is_taskbar_window)
        .collect()
}

fn taskbar_foreground(mut hwnd: HWND) -> HWND {
    while !hwnd.is_null() {
        let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 };
        let owner = unsafe { GetWindow(hwnd, GW_OWNER) };
        if style & WS_EX_APPWINDOW != 0 || owner.is_null() {
            break;
        }
        hwnd = owner;
    }
    hwnd
}

fn is_taskbar_window(window: &Window) -> bool {
    let hwnd = window.handle;
    unsafe {
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if style & WS_EX_TOOLWINDOW != 0
            || (style & WS_EX_APPWINDOW == 0
                && (style & WS_EX_NOACTIVATE != 0 || !GetWindow(hwnd, GW_OWNER).is_null()))
        {
            return false;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            std::mem::size_of_val(&cloaked) as u32,
        ) >= 0
            && cloaked != 0
        {
            return false;
        }
    }
    !window.path.as_deref().is_some_and(is_shell_host)
}

fn is_shell_host(path: &Path) -> bool {
    let Some(executable) = path.file_stem().and_then(|name| name.to_str()) else {
        return false;
    };
    match executable.to_ascii_lowercase().as_str() {
        "textinputhost"
        | "inputapp"
        | "searchhost"
        | "searchapp"
        | "startmenuexperiencehost"
        | "shellexperiencehost"
        | "shellhost"
        | "lockapp" => is_windows_host(path, &["SystemApps", "System32"]),
        "widgetboard" | "widgets" => path.ancestors().any(|dir| {
            let Some(name) = dir.file_name().and_then(|name| name.to_str()) else {
                return false;
            };
            let name = name.to_ascii_lowercase();
            name.starts_with("microsoftwindows.client.webexperience_")
                && name.ends_with("_cw5n1h2txyewy")
                && dir
                    .parent()
                    .and_then(Path::file_name)
                    .is_some_and(|name| name.eq_ignore_ascii_case("WindowsApps"))
        }),
        _ => false,
    }
}

fn is_windows_host(path: &Path, directories: &[&str]) -> bool {
    let Some(root) = WINDOWS_ROOT
        .get_or_init(|| std::env::var_os("SystemRoot").map(PathBuf::from))
        .as_ref()
    else {
        return false;
    };
    let mut parts = path.components();
    root.components().all(|expected| {
        parts
            .next()
            .is_some_and(|part| part.as_os_str().eq_ignore_ascii_case(expected.as_os_str()))
    }) && parts.next().is_some_and(|part| {
        directories
            .iter()
            .any(|name| part.as_os_str().eq_ignore_ascii_case(name))
    })
}

fn is_windows_permission_window(window: &Window) -> bool {
    window.path.as_deref().is_some_and(|path| {
        is_windows_host(path, &["System32", "SysWOW64"])
            && path.file_name().is_some_and(|name| {
                name.eq_ignore_ascii_case("consent.exe")
                    || name.eq_ignore_ascii_case("CredentialUIBroker.exe")
                    || name.eq_ignore_ascii_case("SystemSettingsAdminFlows.exe")
            })
    })
}

fn app_modal_window(window: &Window) -> Option<HWND> {
    unsafe {
        if IsWindowEnabled(window.handle) != 0 {
            return None;
        }
        for popup in [
            GetLastActivePopup(window.handle),
            GetWindow(window.handle, GW_ENABLEDPOPUP),
        ] {
            if popup.is_null() || popup == window.handle {
                continue;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(popup, &mut pid);
            if pid == window.pid && IsWindowVisible(popup) != 0 && IsWindowEnabled(popup) != 0 {
                return Some(popup);
            }
        }
        None
    }
}

fn token(window: &Window) -> String {
    window_id(window.pid, window.handle)
}

fn window_id(pid: u32, hwnd: HWND) -> String {
    format!("{pid}-{:x}", hwnd as usize)
}

fn packaged_window_id(shell: Option<&ShellIcons>, window: &Window) -> Option<String> {
    shell
        .and_then(|shell| shell.window_app_id(window.handle))
        .filter(|id| start_apps::is_packaged_id(id))
        .or_else(|| process_app_id(window.pid))
}

fn process_app_id(pid: u32) -> Option<String> {
    // Packaged desktop apps may leave the window property empty. Their process
    // still carries the same application ID that the Start menu uses.
    let mut buffer = [0u16; 512];
    let mut length = buffer.len() as u32;
    let status = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let status = GetApplicationUserModelId(process, &mut length, buffer.as_mut_ptr());
        CloseHandle(process);
        status
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let id = String::from_utf16(buffer.get(..length.checked_sub(1)? as usize)?).ok()?;
    start_apps::is_packaged_id(&id).then_some(id)
}

#[derive(Serialize)]
pub(crate) struct WindowItem {
    id: String,
    app_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    registered_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    executable_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    process_key: Option<String>,
    title: String,
    app: String,
    active: bool,
}

#[tauri::command]
pub(crate) async fn dock_windows(window: WebviewWindow) -> Result<Vec<WindowItem>, String> {
    allowed(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let foreground = window
            .app_handle()
            .state::<State>()
            .foreground
            .lock()
            .unwrap()
            .clone();
        let shell = ShellIcons::enter();
        let known_executables = window
            .app_handle()
            .state::<State>()
            .catalog
            .try_lock()
            .ok()
            .and_then(|catalog| {
                catalog.as_ref().map(|entries| {
                    entries
                        .iter()
                        .filter_map(|entry| match &entry.target {
                            Target::Executable(path) => Some(executable_key(path)),
                            Target::Package(_) | Target::Shortcut(_) => None,
                        })
                        .collect::<HashSet<_>>()
                })
            })
            .unwrap_or_default();
        let mut executables = HashMap::new();
        let windows = visible_windows()
            .into_iter()
            .map(|window| {
                let id = token(&window);
                let declared = shell
                    .as_ref()
                    .and_then(|shell| shell.window_app_id(window.handle));
                let packaged = declared
                    .as_deref()
                    .filter(|id| start_apps::is_packaged_id(id));
                let raw_key = window.path.as_deref().map(executable_key);
                let process = process_app_id(window.pid).as_deref().map(package_key);
                let app_key = packaged
                    .map(package_key)
                    .or_else(|| process.clone())
                    .or_else(|| raw_key.clone())
                    .unwrap_or_else(|| format!("window:{id}"));
                // A packaged app can label one window with a secondary ID,
                // such as Teams' work account; its process keeps the app's ID.
                let process_key = process.filter(|key| key != &app_key);
                let registered_key = declared
                    .as_deref()
                    .filter(|_| packaged.is_none())
                    .map(package_key)
                    .filter(|_| !app_key.starts_with("app:"));
                // A launcher and running process can report different paths
                // for the same file, such as a junction or short Windows path.
                let executable_key = window
                    .path
                    .as_deref()
                    .filter(|_| {
                        raw_key
                            .as_ref()
                            .is_some_and(|key| !known_executables.contains(key))
                    })
                    .and_then(|path| {
                        executables
                            .entry(path.to_owned())
                            .or_insert_with(|| {
                                crate::computer::exe(path)
                                    .ok()
                                    .as_deref()
                                    .map(executable_key)
                            })
                            .clone()
                    })
                    .or(raw_key)
                    .filter(|key| key != &app_key);
                WindowItem {
                    active: foreground.as_deref() == Some(id.as_str()),
                    id,
                    app_key,
                    registered_key,
                    executable_key,
                    process_key,
                    title: window.title,
                    app: window.executable,
                }
            })
            .collect();
        allowed(&window)?;
        Ok(windows)
    })
    .await
    .map_err(|_| "Windows could not list its open windows")?
}

/// Peeks at one open window while the pointer rests on its preview; `None` ends it.
#[tauri::command]
pub(crate) async fn dock_peek(window: WebviewWindow, id: Option<String>) -> Result<(), String> {
    registered_surface(&window)?;
    on_main(&window, move |w| {
        let Some(id) = id else {
            crate::dock_peek::end();
            return Ok(());
        };
        allowed(w)?;
        let target = visible_windows()
            .into_iter()
            .find(|row| token(row) == id)
            .ok_or("That window has closed.")?;
        let dock = w.hwnd().map_err(|e| e.to_string())?.0 as HWND;
        crate::dock_peek::start(target.handle, dock)
    })
    .await
}

/// Brings an open window up while a file is dragged over its taskbar icon.
#[tauri::command]
pub(crate) async fn dock_raise_for_drop(window: WebviewWindow, id: String) -> Result<(), String> {
    allowed(&window)?;
    on_main(&window, move |w| {
        allowed(w)?;
        let target = visible_windows()
            .into_iter()
            .find(|row| token(row) == id)
            .ok_or("That window has closed.")?;
        crate::dock_peek::raise_for_drop(target.handle);
        Ok(())
    })
    .await
}

#[tauri::command]
pub(crate) async fn dock_focus(
    window: WebviewWindow,
    id: String,
    activate_only: Option<bool>,
    icon_slot: Option<Slot>,
) -> Result<(), String> {
    allowed(&window)?;
    let active_id = id.clone();
    let animation = on_main(&window, move |w| {
        allowed(w)?;
        crate::dock_peek::end();
        dock_genie::cancel();
        let target = visible_windows()
            .into_iter()
            .find(|row| token(row) == id)
            .ok_or("That window has closed. Refresh open windows.")?;
        if let Some(dialog) = app_modal_window(&target) {
            if !windows_tools::focus_window_handle(dialog, target.pid) {
                return Err("This app is waiting for a dialog. Switch to it with Alt+Tab.".into());
            }
            observe_foreground(w.app_handle(), unsafe { GetForegroundWindow() });
            return Ok(None);
        }
        if unsafe { IsWindowEnabled(target.handle) } == 0 {
            // Windows hides owned popups when their owner is minimized.
            if unsafe {
                IsIconic(target.handle) != 0 && ShowWindowAsync(target.handle, SW_RESTORE) != 0
            } {
                return Ok(None);
            }
            return Err("This app is waiting for a dialog. Switch to it with Alt+Tab.".into());
        }
        // A permission prompt can appear as its own taskbar window under some
        // Windows configurations. Leave its response and lifetime to Windows.
        if is_windows_permission_window(&target) {
            if !windows_tools::focus_window(&target) {
                return Err("Use the Windows permission prompt to continue.".into());
            }
            observe_foreground(w.app_handle(), unsafe { GetForegroundWindow() });
            return Ok(None);
        }
        let dock = w.hwnd().map_err(|e| e.to_string())?.0 as HWND;
        let iconic = unsafe { IsIconic(target.handle) != 0 };
        let slot = icon_slot.filter(|_| genie_enabled(w.app_handle()));
        let edge = crate::snapshot(w.app_handle()).settings.taskbar.edge;
        if !activate_only.unwrap_or(false)
            && active_in_dock(w.app_handle(), target.handle, dock, &id)
            && !iconic
        {
            dock_genie::forget(target.handle);
            if let Some(slot) = slot {
                if let Some(request) = dock_genie::prepare(target.handle, dock, slot, edge) {
                    return Ok(Some(request));
                }
            }
            minimize(w.app_handle(), target.handle)?;
            return Ok(None);
        }
        if let Some(slot) = slot.filter(|_| iconic) {
            let app = w.app_handle().clone();
            let (handle, pid) = (target.handle, target.pid);
            if dock_genie::start_restore(handle, dock, slot, edge, move || {
                if windows_tools::focus_window_handle(handle, pid) {
                    observe_foreground(&app, unsafe { GetForegroundWindow() });
                }
            }) {
                return Ok(None);
            }
        }
        dock_genie::forget(target.handle);
        if !windows_tools::focus_window(&target) {
            return Err("Windows couldn't bring this window forward".into());
        }
        observe_foreground(w.app_handle(), unsafe { GetForegroundWindow() });
        Ok(None)
    })
    .await?;
    let Some(request) = animation else {
        return Ok(());
    };
    let pixels = dock_genie::capture(request).await;
    on_main(&window, move |w| {
        allowed(w)?;
        let Some(target) = request.target() else {
            return Ok(());
        };
        let dock = w.hwnd().map_err(|e| e.to_string())?.0 as HWND;
        if !active_in_dock(w.app_handle(), target, dock, &active_id)
            || unsafe { IsIconic(target) != 0 || IsWindowVisible(dock) == 0 }
        {
            return Ok(());
        }
        let animated = pixels.is_some_and(|pixels| {
            genie_enabled(w.app_handle())
                && request.edge() == crate::snapshot(w.app_handle()).settings.taskbar.edge
                && dock_genie::start_minimize(request, pixels)
        });
        let result = minimize(w.app_handle(), target);
        if animated && result.is_err() {
            dock_genie::cancel();
            dock_genie::forget(target);
        }
        result
    })
    .await
}

#[tauri::command]
pub(crate) async fn dock_close_windows(
    window: WebviewWindow,
    ids: Vec<String>,
) -> Result<(), String> {
    allowed(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let selected: HashSet<_> = ids.iter().map(String::as_str).collect();
        let targets = visible_windows();
        allowed(&window)?;
        let mut blocked = 0;
        for target in targets.iter().filter(|target| selected.contains(token(target).as_str())) {
            if is_windows_permission_window(target) {
                blocked += 1;
                continue;
            }
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(target.handle, &mut pid);
                if pid != target.pid {
                    continue;
                }
                // Let the app handle close normally, including any save prompts.
                if IsWindowEnabled(target.handle) == 0
                    || PostMessageW(target.handle, WM_CLOSE, 0, 0) == 0
                {
                    blocked += 1;
                }
            }
        }
        match blocked {
            0 => Ok(()),
            1 => Err("Windows couldn't close one window. Check for an open dialog or close it from the app.".into()),
            _ => Err(format!("Windows couldn't close {blocked} windows. Check for open dialogs or close them from the app.")),
        }
    })
    .await
    .map_err(|_| "Windows couldn't request that the windows close")?
}

fn active_in_dock(app: &AppHandle, target: HWND, dock: HWND, id: &str) -> bool {
    let foreground = unsafe { GetForegroundWindow() };
    // A focused panel keeps the last external window as its active item.
    taskbar_foreground(foreground) == target
        || (foreground == dock
            && app.state::<State>().foreground.lock().unwrap().as_deref() == Some(id))
}

fn genie_enabled(app: &AppHandle) -> bool {
    let settings = crate::snapshot(app).settings;
    settings.taskbar.genie_minimize
        && !settings.companion.reduced_motion
        && dock_genie::motion_enabled()
}

fn minimize(app: &AppHandle, target: HWND) -> Result<(), String> {
    if unsafe { ShowWindowAsync(target, SW_MINIMIZE) } == 0 {
        return Err("Windows couldn't minimize this window".into());
    }
    observe_foreground(app, std::ptr::null_mut());
    Ok(())
}

#[derive(Deserialize)]
pub(crate) struct ThumbnailRequest {
    id: String,
    slot: Slot,
}

#[tauri::command]
pub(crate) async fn dock_thumbnails(
    window: WebviewWindow,
    items: Vec<ThumbnailRequest>,
) -> Result<Vec<String>, String> {
    let surface = registered_surface(&window)?;
    if items.len() > 3 {
        return Err("The taskbar shows up to three live window previews".into());
    }
    on_main(&window, move |w| {
        let destination = w.hwnd().map_err(|e| e.to_string())?.0 as HWND;
        let mut active = surface.thumbnails.lock().unwrap();
        if items.is_empty()
            || allowed(w).is_err()
            || !surface.panel.load(Ordering::SeqCst)
            || unsafe { IsWindowVisible(destination) } == 0
        {
            active.clear();
            return Ok(Vec::new());
        }
        let mut bounds = RECT::default();
        if unsafe { GetClientRect(destination, &mut bounds) } == 0 {
            active.clear();
            return Ok(Vec::new());
        }
        let candidates = visible_windows();
        let slots = items.into_iter().filter_map(|item| {
            if !item.slot.inside(bounds.right, bounds.bottom) {
                return None;
            }
            let source = candidates.iter().find(|row| token(row) == item.id)?;
            Some((item.id, source.handle, item.slot))
        });
        Ok(dock_thumbnails::show(destination, &mut active, slots))
    })
    .await
}

#[derive(Clone)]
enum Target {
    Executable(PathBuf),
    Package(PackagedApp),
    Shortcut(Shortcut),
}

pub(crate) fn executable_key(path: &Path) -> String {
    let path = path.to_string_lossy();
    let normalized = path
        .strip_prefix(r"\\?\")
        .unwrap_or(&path)
        .replace('/', "\\");
    format!("exe:{:x}", Sha256::digest(normalized.to_lowercase()))
}

pub(crate) fn package_key(id: &str) -> String {
    format!("app:{:x}", Sha256::digest(id.to_lowercase()))
}

impl Target {
    fn key(&self) -> String {
        match self {
            Self::Executable(path) => executable_key(path),
            Self::Package(app) => package_key(&app.id),
            Self::Shortcut(link) if link.direct && link.executable.is_some() => {
                executable_key(link.executable.as_ref().unwrap())
            }
            Self::Shortcut(link) => {
                package_key(&format!("windows-pin:{}", link.file.to_string_lossy()))
            }
        }
    }

    fn icon(&self, shell: &ShellIcons, cache: &IconCache) -> Option<String> {
        match self {
            Self::Executable(path) => shell
                .executable(path, cache)
                .or_else(|| shell.executable_fallback(path)),
            Self::Package(app) => shell.package(&app.id, cache),
            Self::Shortcut(link) => shell.shortcut(&link.file, &self.key(), cache),
        }
    }
}

struct Entry {
    name: String,
    target: Target,
    registered_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "camelCase")]
pub(crate) enum IconRequest {
    Window(String),
    App(usize),
}

pub(super) fn recent_identity(
    app: &AppHandle,
    target: &IconRequest,
) -> Option<(Vec<String>, String)> {
    match target {
        IconRequest::App(index) => {
            let state = app.state::<State>();
            let (target, mut ids) = {
                let catalog = state.catalog.lock().unwrap();
                let entry = catalog.as_ref()?.get(*index)?;
                (entry.target.clone(), entry.registered_ids.clone())
            };
            match &target {
                Target::Package(package) => ids.push(package.id.clone()),
                Target::Executable(path) if ids.is_empty() => {
                    if let Some(shell) = ShellIcons::enter() {
                        ids.extend(
                            visible_windows()
                                .into_iter()
                                .filter(|row| row.path.as_deref() == Some(path))
                                .take(3)
                                .filter_map(|row| shell.window_app_id(row.handle)),
                        );
                    }
                }
                Target::Executable(_) | Target::Shortcut(_) => {}
            }
            Some((ids, target.key()))
        }
        IconRequest::Window(id) => {
            let row = visible_windows()
                .into_iter()
                .find(|row| token(row) == *id)?;
            let shell = ShellIcons::enter();
            let declared = shell
                .as_ref()
                .and_then(|shell| shell.window_app_id(row.handle));
            let package = declared
                .as_ref()
                .filter(|id| start_apps::is_packaged_id(id))
                .cloned()
                .or_else(|| process_app_id(row.pid));
            let key = package
                .as_deref()
                .map(package_key)
                .or_else(|| row.path.as_deref().map(executable_key))?;
            Some((declared.or(package).into_iter().collect(), key))
        }
    }
}

#[derive(Clone, Serialize)]
pub(crate) struct IconUpdate {
    index: usize,
    source: Option<String>,
}

#[tauri::command]
pub(crate) async fn dock_icons(
    window: WebviewWindow,
    items: Vec<IconRequest>,
    on_icon: tauri::ipc::Channel<IconUpdate>,
) -> Result<(), String> {
    allowed(&window)?;
    if items.len() > 16 {
        return Err("Too many icons in one request".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let rows = if items
            .iter()
            .any(|item| matches!(item, IconRequest::Window(_)))
        {
            visible_windows()
        } else {
            Vec::new()
        };
        let state = window.app_handle().state::<State>();
        let targets: Vec<_> = {
            let catalog = state.catalog.lock().unwrap();
            items
                .iter()
                .map(|item| match item {
                    IconRequest::Window(_) => None,
                    IconRequest::App(id) => catalog
                        .as_ref()
                        .and_then(|rows| rows.get(*id))
                        .map(|entry| entry.target.clone()),
                })
                .collect()
        };
        let shell = ShellIcons::enter();
        let cache = IconCache::for_dock(window.app_handle());
        let sources = items
            .into_iter()
            .zip(targets)
            .map(|(item, target)| match item {
                IconRequest::Window(id) => {
                    let row = rows.iter().find(|row| token(row) == id)?;
                    shell
                        .as_ref()
                        .and_then(|shell| {
                            shell.package(&packaged_window_id(Some(shell), row)?, &cache)
                        })
                        .or_else(|| shell.as_ref()?.executable(row.path.as_deref()?, &cache))
                        .or_else(|| dock_icons::window_icon(row.handle))
                        .or_else(|| shell.as_ref()?.executable_fallback(row.path.as_deref()?))
                }
                IconRequest::App(_) => target?.icon(shell.as_ref()?, &cache),
            });
        for (index, source) in sources.enumerate() {
            allowed(&window)?;
            on_icon
                .send(IconUpdate { index, source })
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    })
    .await
    .map_err(|_| "Windows could not read the app icons")?
}

#[derive(Serialize)]
pub(crate) struct AppItem {
    id: usize,
    pub(crate) name: String,
    pub(crate) key: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    registered_keys: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shell_executable_key: Option<String>,
}

pub(crate) fn app_catalog(app: &AppHandle) -> Vec<AppItem> {
    let state = app.state::<State>();
    let mut catalog = state.catalog.lock().unwrap();
    if catalog.is_none() {
        let mut by_key: BTreeMap<String, Entry> = BTreeMap::new();
        for (name, path, declared) in start_apps::dock_desktop_apps().into_iter().chain(
            crate::registered_apps::app_paths()
                .into_iter()
                .map(|(name, path)| (name, path, None)),
        ) {
            let entry = by_key
                .entry(executable_key(&path))
                .or_insert_with(|| Entry {
                    name,
                    target: Target::Executable(path),
                    registered_ids: Vec::new(),
                });
            if let Some(id) = declared {
                if !entry
                    .registered_ids
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(&id))
                {
                    entry.registered_ids.push(id);
                }
            }
        }
        for app in start_apps::packaged_apps() {
            by_key.entry(package_key(&app.id)).or_insert_with(|| Entry {
                name: app.name.clone(),
                target: Target::Package(app),
                registered_ids: Vec::new(),
            });
        }
        let mut entries: Vec<_> = by_key.into_values().collect();
        entries.sort_by_cached_key(|entry| entry.name.to_lowercase());
        *catalog = Some(entries);
    }
    catalog_items(catalog.as_deref().unwrap())
}

fn catalog_items(entries: &[Entry]) -> Vec<AppItem> {
    entries
        .iter()
        .enumerate()
        .map(|(id, entry)| AppItem {
            id,
            name: entry.name.clone(),
            key: entry.target.key(),
            registered_keys: entry
                .registered_ids
                .iter()
                .map(|id| package_key(id))
                .collect(),
            shell_executable_key: match &entry.target {
                Target::Shortcut(link) => link.shell_executable().as_deref().map(executable_key),
                _ => None,
            },
        })
        .collect()
}

pub(super) fn tray_app_icons(app: &AppHandle, names: &[&str]) -> Vec<Option<String>> {
    if names.is_empty() {
        return Vec::new();
    }
    let catalog = app_catalog(app);
    let state = app.state::<State>();
    let targets: Vec<_> = {
        let entries = state.catalog.lock().unwrap();
        names
            .iter()
            .map(|name| {
                let name = name.split_once(" - ").map_or(*name, |(label, _)| label);
                let mut candidates = catalog
                    .iter()
                    .filter(|app| app.name.eq_ignore_ascii_case(name));
                let first = candidates.next()?;
                if candidates.next().is_some() {
                    return None;
                }
                entries
                    .as_ref()?
                    .get(first.id)
                    .map(|entry| entry.target.clone())
            })
            .collect()
    };
    let shell = ShellIcons::enter();
    let cache = IconCache::for_dock(app);
    targets
        .into_iter()
        .map(|target| target?.icon(shell.as_ref()?, &cache))
        .collect()
}

#[tauri::command]
pub(crate) async fn dock_apps(window: WebviewWindow) -> Result<Vec<AppItem>, String> {
    allowed(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let catalog = app_catalog(window.app_handle());
        allowed(&window)?;
        Ok(catalog)
    })
    .await
    .map_err(|_| "Windows could not read the app catalog")?
}

#[derive(Serialize)]
pub(crate) struct WindowsPins {
    apps: Vec<AppItem>,
    keys: Vec<String>,
    #[serde(rename = "dividerKeys")]
    divider_keys: Vec<String>,
    skipped: usize,
}

#[tauri::command]
pub(crate) async fn dock_windows_pins(window: WebviewWindow) -> Result<WindowsPins, String> {
    allowed(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let pins = dock_windows_pins::read()?;
        let app = window.app_handle();
        app_catalog(app);
        allowed(&window)?;
        let state = app.state::<State>();
        let mut catalog = state.catalog.lock().unwrap();
        let entries = catalog.as_mut().ok_or("The app catalog is unavailable")?;
        let mut keys = Vec::new();
        let mut divider_keys = Vec::new();
        let mut skipped = 0;
        for pin in pins {
            let key = match pin {
                Some(Pin::App(id)) => {
                    let key = package_key(&id);
                    if !entries.iter().any(|entry| entry.target.key() == key) {
                        skipped += 1;
                        continue;
                    }
                    key
                }
                Some(Pin::Shortcut(link)) => {
                    let is_divider = link.is_divider();
                    let name = link.name.clone();
                    let registered_ids = link.app_id.clone().into_iter().collect();
                    let target = Target::Shortcut(link);
                    let key = target.key();
                    // Catalog IDs are slot indices already held by every visible dock.
                    if is_divider {
                        divider_keys.push(key.clone());
                    } else if !entries.iter().any(|entry| entry.target.key() == key) {
                        entries.push(Entry {
                            name,
                            target,
                            registered_ids,
                        });
                    }
                    key
                }
                None => {
                    skipped += 1;
                    continue;
                }
            };
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        Ok(WindowsPins {
            apps: catalog_items(entries),
            keys,
            divider_keys,
            skipped,
        })
    })
    .await
    .map_err(|_| "Windows couldn't read its pinned apps list")?
}

#[tauri::command]
pub(crate) async fn dock_launch(window: WebviewWindow, id: usize) -> Result<(), String> {
    allowed(&window)?;
    let target = window
        .app_handle()
        .state::<State>()
        .catalog
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|entries| entries.get(id))
        .map(|entry| entry.target.clone())
        .ok_or("This app is no longer in the catalog")?;
    tauri::async_runtime::spawn_blocking(move || {
        allowed(&window)?;
        match target {
            Target::Executable(path) => {
                let path = crate::computer::exe(&path)?;
                let _file = crate::computer::checked_file(&path)?;
                crate::computer::spawn_app(&path).map(|_| ())
            }
            Target::Package(app) => app.open(),
            Target::Shortcut(link) => link.open(),
        }
    })
    .await
    .map_err(|_| "Windows could not start the application")?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum DockSite {
    Github,
    Slack,
    DeviantArt,
    Behance,
}

#[tauri::command]
pub(crate) async fn dock_open_suggested_site(
    window: WebviewWindow,
    site: DockSite,
) -> Result<(), String> {
    allowed(&window)?;
    let url = match site {
        DockSite::Github => "https://github.com/",
        DockSite::Slack => "https://slack.com/",
        DockSite::DeviantArt => "https://www.deviantart.com/",
        DockSite::Behance => "https://www.behance.net/",
    };
    tauri::async_runtime::spawn_blocking(move || {
        allowed(&window)?;
        windows_tools::shell_open(std::ffi::OsStr::new(url))
            .then_some(())
            .ok_or_else(|| "Windows could not open the suggested website".into())
    })
    .await
    .map_err(|_| "Windows could not open the suggested website")?
}

struct DroppedFile {
    id: u32,
    path: PathBuf,
    point: PhysicalPosition<i32>,
    expires: Instant,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum FileDrag {
    Clear,
    Drop {
        id: u32,
        x: i32,
        y: i32,
        extension: String,
    },
    Unsupported {
        x: i32,
        y: i32,
    },
}

fn drop_allowed(window: &WebviewWindow) -> Result<(), String> {
    allowed(window)?;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
    if unsafe { IsWindowVisible(hwnd) } == 0 {
        return Err("The dock is hidden".into());
    }
    Ok(())
}

fn receive_file_drop(
    window: &WebviewWindow,
    surface: &Arc<Surface>,
    path: Option<PathBuf>,
    point: PhysicalPosition<i32>,
) {
    if drop_allowed(window).is_err() {
        return;
    }
    let id = surface
        .drop_revision
        .fetch_add(1, Ordering::SeqCst)
        .wrapping_add(1);
    surface.dropped_file.lock().unwrap().take();
    let send = |event| window.emit_to(window.label(), "dock-file-drag", event);
    let PhysicalPosition { x, y } = point;
    let extension = path.as_deref().and_then(dock_file_drop::file_type);
    let (Some(path), Some(extension)) = (path, extension) else {
        let _ = send(FileDrag::Unsupported { x, y });
        return;
    };
    let lifetime = Duration::from_secs(3);
    *surface.dropped_file.lock().unwrap() = Some(DroppedFile {
        id,
        path,
        point,
        expires: Instant::now() + lifetime,
    });
    let _ = send(FileDrag::Drop {
        id,
        x,
        y,
        extension,
    });
    let surface = surface.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(lifetime).await;
        let mut dropped = surface.dropped_file.lock().unwrap();
        if dropped.as_ref().is_some_and(|file| file.id == id) {
            dropped.take();
        }
    });
}

#[tauri::command]
pub(crate) async fn dock_file_offer(
    window: WebviewWindow,
    extension: String,
) -> Result<Vec<String>, String> {
    drop_allowed(&window)?;
    tauri::async_runtime::spawn_blocking(move || dock_file_drop::compatible(&extension))
        .await
        .map_err(|_| "Windows couldn't look up apps for this file type".into())
}

#[tauri::command]
pub(crate) async fn dock_open_drop(
    window: WebviewWindow,
    id: u32,
    app_id: usize,
    slot: Slot,
) -> Result<(), String> {
    drop_allowed(&window)?;
    let surface = registered_surface(&window)?;
    let target = window
        .app_handle()
        .state::<State>()
        .catalog
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|entries| entries.get(app_id))
        .map(|entry| entry.target.key())
        .ok_or("This app is no longer in the dock catalog")?;
    let path = {
        let mut pending = surface.dropped_file.lock().unwrap();
        let area = slot.rect();
        let valid = pending.as_ref().is_some_and(|file| {
            file.id == id
                && Instant::now() < file.expires
                && (area.left..area.right).contains(&file.point.x)
                && (area.top..area.bottom).contains(&file.point.y)
        });
        if !valid {
            return Err("Drop the file directly on an app icon to open it".into());
        }
        pending.take().unwrap().path
    };
    tauri::async_runtime::spawn_blocking(move || {
        dock_file_drop::open(&path, &target, || drop_allowed(&window))
    })
    .await
    .map_err(|_| "Windows couldn't open the dropped file")?
}

#[tauri::command]
pub(crate) async fn dock_reveal(
    window: WebviewWindow,
    rail_apps: Option<u32>,
) -> Result<bool, String> {
    let surface = registered_surface(&window)?;
    on_main(&window, move |w| {
        let state = w.app_handle().state::<State>();
        surface
            .rail_apps
            .store(rail_apps.unwrap_or(0).min(256), Ordering::SeqCst);
        surface.ready.store(true, Ordering::SeqCst);
        if state.open.load(Ordering::SeqCst) {
            layout(w, &surface)?;
        }
        let _ = w.app_handle().emit_to(
            w.label(),
            "dock-reservation-changed",
            state.reserve.load(Ordering::SeqCst),
        );
        Ok(surface.primary() && state.controls_requested.swap(false, Ordering::SeqCst))
    })
    .await
}

#[tauri::command]
pub(crate) async fn dock_panel(
    window: WebviewWindow,
    expanded: bool,
    activate: Option<bool>,
    anchor: Option<AnchoredPanel>,
    quick_settings: Option<bool>,
) -> Result<(), String> {
    let surface = registered_surface(&window)?;
    on_main(&window, move |w| {
        w.set_focusable(expanded).map_err(|e| e.to_string())?;
        if !expanded {
            crate::dock_peek::end();
            surface.thumbnails.lock().unwrap().clear();
        }
        let changed = surface.panel.swap(expanded, Ordering::SeqCst) != expanded;
        if changed {
            crate::refresh_cursor(w.app_handle());
        }
        surface.sound_details.store(false, Ordering::SeqCst);
        surface
            .quick_settings
            .store(expanded && quick_settings == Some(true), Ordering::SeqCst);
        *surface.anchored_panel.lock().unwrap() = if expanded { anchor } else { None };
        layout(w, &surface)?;
        if expanded && activate.unwrap_or(true) {
            let hwnd = w.hwnd().map_err(|e| e.to_string())?.0 as HWND;
            if unsafe { IsWindowVisible(hwnd) != 0 && SetForegroundWindow(hwnd) != 0 } {
                w.as_ref().set_focus().map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub(crate) async fn dock_volume_feedback(
    window: WebviewWindow,
    feedback: Option<VolumeFeedback>,
) -> Result<(), String> {
    let surface = registered_surface(&window)?;
    let app = window.app_handle();
    let label = format!("buzu-volume-{}", window.label());
    let existing = app.get_webview_window(&label);
    let Some(mut feedback) = feedback else {
        surface.volume_feedback.lock().unwrap().take();
        return existing.map_or(Ok(()), |hud| hud.hide().map_err(|error| error.to_string()));
    };
    allowed(&window)?;
    if !window.is_visible().unwrap_or(false) || surface.smart_concealed.load(Ordering::SeqCst) {
        return Ok(());
    }
    let monitor = window
        .current_monitor()
        .map_err(|error| error.to_string())?
        .ok_or("No screen is available for the volume indicator")?;
    let client = window.inner_size().map_err(|error| error.to_string())?;
    let origin = window.inner_position().map_err(|error| error.to_string())?;
    let edge = crate::snapshot(app).settings.taskbar.edge;
    let scale = monitor.scale_factor();
    let px = |value: f64| (value * scale).round() as i32;
    let work = monitor.work_area();
    let width = px(240.).min(work.size.width as i32);
    let height = px(110.).min(work.size.height as i32);
    let x = origin.x + feedback.x.clamp(0, client.width as i32);
    let y = origin.y + feedback.y.clamp(0, client.height as i32);
    let (left, top) = match edge {
        TaskbarEdge::Bottom => (x - width / 2, y - height),
        TaskbarEdge::Left => (x, y - height / 2),
        TaskbarEdge::Right => (x - width, y - height / 2),
    };
    let left = left.clamp(
        work.position.x,
        work.position.x + work.size.width as i32 - width,
    );
    let top = top.clamp(
        work.position.y,
        work.position.y + work.size.height as i32 - height,
    );
    feedback.volume = feedback.volume.min(100);
    crate::preferences::validate_surface_theme(&mut feedback.theme);
    *surface.volume_feedback.lock().unwrap() = Some(feedback);
    let hud = if let Some(hud) = existing {
        hud
    } else {
        let surface = surface.clone();
        let hud =
            WebviewWindowBuilder::new(app, label, WebviewUrl::App("dock.html?volume=1".into()))
                .title("Buzu Volume")
                .owner(&window)
                .map_err(|error| error.to_string())?
                .visible(false)
                .focused(false)
                .focusable(false)
                .decorations(false)
                .transparent(true)
                .background_color(tauri::window::Color(0, 0, 0, 0))
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .on_page_load(move |hud, event| {
                    if event.event() == PageLoadEvent::Finished {
                        let feedback = surface.volume_feedback.lock().unwrap().clone();
                        if let Some(feedback) = feedback {
                            let _ = hud.eval(feedback.script());
                        }
                    }
                })
                .build()
                .map_err(|error| error.to_string())?;
        if let Err(error) = hud.set_ignore_cursor_events(true) {
            let _ = hud.destroy();
            return Err(error.to_string());
        }
        hud
    };
    hud.set_position(PhysicalPosition::new(left, top))
        .map_err(|error| error.to_string())?;
    hud.set_size(PhysicalSize::new(width as u32, height as u32))
        .map_err(|error| error.to_string())?;
    let feedback = surface.volume_feedback.lock().unwrap().clone();
    if let Some(feedback) = feedback {
        hud.eval(feedback.script())
            .map_err(|error| error.to_string())?;
        if !hud.is_visible().unwrap_or(false) {
            hud.show().map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct VolumeFeedback {
    x: i32,
    y: i32,
    volume: u8,
    muted: bool,
    increasing: bool,
    theme: String,
}

impl VolumeFeedback {
    fn script(&self) -> String {
        let data = serde_json::json!(self);
        format!("window.buzuVolume = {data}; window.dispatchEvent(new Event('buzu-volume'));")
    }
}

#[tauri::command]
pub(crate) async fn dock_sound_details(window: WebviewWindow, show: bool) -> Result<(), String> {
    let surface = registered_surface(&window)?;
    on_main(&window, move |w| {
        allowed(w)?;
        if *surface.anchored_panel.lock().unwrap() != Some(AnchoredPanel::Sound) {
            return Err("The sound panel is closed".into());
        }
        surface.sound_details.store(show, Ordering::SeqCst);
        layout(w, &surface)
    })
    .await
}

#[tauri::command]
pub(crate) async fn dock_rail_apps(window: WebviewWindow, count: u32) -> Result<(), String> {
    allowed(&window)?;
    let surface = registered_surface(&window)?;
    on_main(&window, move |w| {
        allowed(w)?;
        let count = count.min(256);
        if surface.rail_apps.swap(count, Ordering::SeqCst) != count {
            surface.rail.lock().unwrap().take();
            layout(w, &surface)?;
        }
        Ok(())
    })
    .await
}

/// The page's size in physical pixels when it measured its hit areas.
#[derive(Clone, Copy, serde::Deserialize)]
pub(crate) struct Viewport {
    width: i32,
    height: i32,
}

impl Viewport {
    /// Rounding CSS pixels to device pixels can differ by a pixel or two.
    fn matches(self, width: i32, height: i32) -> bool {
        (self.width - width).abs() <= 2 && (self.height - height).abs() <= 2
    }
}

/// Applies the page's measured hit areas. Returns false when they were measured
/// for another window size or scale, so the page measures again instead of
/// leaving the bar clipped to a stale shape.
#[tauri::command]
pub(crate) async fn dock_side_regions(
    window: WebviewWindow,
    edge: TaskbarEdge,
    areas: Vec<Slot>,
    rail: Option<Slot>,
    anchor: Option<AnchoredPanel>,
    viewport: Viewport,
) -> Result<bool, String> {
    let surface = registered_surface(&window)?;
    if areas.len() > 3 || (areas.is_empty() && rail.is_none()) {
        return Ok(true);
    }
    on_main(&window, move |w| {
        allowed(w)?;
        let taskbar = crate::snapshot(w.app_handle()).settings.taskbar;
        let current_anchor = *surface.anchored_panel.lock().unwrap();
        if edge != taskbar.edge || anchor != current_anchor {
            return Ok(true);
        }
        let hwnd = w.hwnd().map_err(|e| e.to_string())?.0 as HWND;
        let mut client = RECT::default();
        unsafe {
            if GetClientRect(hwnd, &mut client) == 0 {
                return Ok(true);
            }
            if !viewport.matches(client.right, client.bottom) {
                return Ok(false);
            }
            if taskbar.smart_hide {
                if let Some(rail) = rail.filter(|slot| slot.inside(client.right, client.bottom)) {
                    let mut measured = surface.rail.lock().unwrap();
                    if *measured != Some((edge, rail)) {
                        *measured = Some((edge, rail));
                        queue(&surface, hwnd);
                    }
                }
            }
            if edge == TaskbarEdge::Bottom
                && !surface.panel.load(Ordering::SeqCst)
                && surface.rail_apps.load(Ordering::SeqCst) == 0
            {
                return Ok(true);
            }
            let mut merged: HRGN = std::ptr::null_mut();
            for area in areas {
                let area = area.rect();
                let left = area.left.max(0);
                let top = area.top.max(0);
                let right = area.right.min(client.right);
                let bottom = area.bottom.min(client.bottom);
                if left >= right || top >= bottom {
                    continue;
                }
                let region = CreateRoundRectRgn(left, top, right + 1, bottom + 1, 16, 16);
                if region.is_null() {
                    if !merged.is_null() {
                        DeleteObject(merged);
                    }
                    return Err("Windows could not create the dock hit area".into());
                }
                if merged.is_null() {
                    merged = region;
                } else {
                    let result = CombineRgn(merged, merged, region, RGN_OR);
                    DeleteObject(region);
                    if result == RGN_ERROR {
                        DeleteObject(merged);
                        return Err("Windows could not combine the dock hit areas".into());
                    }
                }
            }
            if merged.is_null() {
                return Ok(true);
            }
            if SetWindowRgn(hwnd, merged, 1) == 0 {
                DeleteObject(merged);
                return Err("Windows could not apply the dock hit area".into());
            }
        }
        Ok(true)
    })
    .await
}

#[tauri::command]
pub(crate) fn dock_quick_preference(
    window: WebviewWindow,
    change: QuickTaskbarChange,
) -> Result<TaskbarPreferences, String> {
    allowed(&window)?;
    let app = window.app_handle();
    let mut settings = crate::snapshot(app).settings;
    let before = settings.taskbar.clone();
    match change {
        QuickTaskbarChange::Scale(value) => settings.taskbar.scale = value.clamp(60, 120),
        QuickTaskbarChange::Edge(value) => settings.taskbar.edge = value,
        QuickTaskbarChange::GenieMinimize(value) => settings.taskbar.genie_minimize = value,
        QuickTaskbarChange::Behavior(behavior) => {
            settings.taskbar.smart_hide = matches!(behavior, QuickTaskbarBehavior::Hide);
            settings.taskbar.float_over_windows = matches!(behavior, QuickTaskbarBehavior::Float);
        }
    }
    let saved = if settings.taskbar == before {
        before
    } else {
        crate::apply_settings(app, settings)?.settings.taskbar
    };
    if let QuickTaskbarChange::Behavior(behavior) = change {
        app.state::<State>().reserve.store(
            matches!(behavior, QuickTaskbarBehavior::Reserve) && !replacement_active(app),
            Ordering::SeqCst,
        );
    }
    refresh(app);
    Ok(saved)
}

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub(crate) enum QuickTaskbarChange {
    Scale(u32),
    Edge(TaskbarEdge),
    Behavior(QuickTaskbarBehavior),
    GenieMinimize(bool),
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum QuickTaskbarBehavior {
    Float,
    Reserve,
    Hide,
}

#[tauri::command]
pub(crate) async fn dock_open_settings(window: WebviewWindow) -> Result<(), String> {
    allowed(&window)?;
    crate::open_dashboard(window.app_handle(), Some("taskbar")).await
}

#[tauri::command]
pub(crate) async fn dock_reserve(window: WebviewWindow, enabled: bool) -> Result<(), String> {
    allowed(&window)?;
    let surface = registered_surface(&window)?;
    on_main(&window, move |w| {
        let state = w.app_handle().state::<State>();
        state.reserve.store(enabled, Ordering::SeqCst);
        if let Err(error) = layout(w, &surface) {
            state.reserve.store(false, Ordering::SeqCst);
            emit_docks(w.app_handle(), "dock-reservation-changed", false);
            refresh(w.app_handle());
            return Err(error);
        }
        emit_docks(w.app_handle(), "dock-reservation-changed", enabled);
        refresh(w.app_handle());
        Ok(())
    })
    .await
}

#[tauri::command]
pub(crate) async fn dock_trial(window: WebviewWindow, enabled: bool) -> Result<bool, String> {
    registered_surface(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = window.app_handle().state::<State>();
        let mut trial = state.trial.lock().unwrap();
        if !enabled {
            trial.take();
            return Ok(false);
        }
        allowed(&window)?;
        if replacement_active(window.app_handle()) {
            return Err("Restore the Windows taskbar before starting a trial".into());
        }
        if trial.as_mut().is_some_and(Trial::active) {
            return Ok(true);
        }
        *trial = Trial::start(false)?;
        Ok(trial.is_some())
    })
    .await
    .map_err(|_| "The taskbar trial could not be completed")?
}

pub(crate) fn restore_saved(app: &AppHandle) {
    if !crate::snapshot(app).settings.taskbar.enabled {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Explorer and the previous session's recovery can still be starting at sign-in.
        for _ in 0..24 {
            let snapshot = crate::snapshot(&app);
            if !snapshot.settings.taskbar.enabled || snapshot.settings.companion.privacy {
                return;
            }
            let fullscreen = crate::host(&app).desktop.lock().unwrap().fullscreen;
            if crate::taskbar_trial::shell_ready()
                && !snapshot.suspended
                && !snapshot.desktop.gaming
                && !fullscreen
            {
                match replace(app.clone(), true, false).await {
                    Ok(_) => return,
                    Err(error)
                        if matches!(
                            error.as_str(),
                            "An earlier taskbar trial is still restoring Windows"
                                | "Make the Buzu taskbar visible before switching"
                        ) => {}
                    Err(error) => {
                        crate::report(&app, error);
                        return;
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    });
}

pub(crate) async fn replace(app: AppHandle, enabled: bool, remember: bool) -> Result<bool, String> {
    let state = app.state::<State>();
    let _command = state.replacement_command.lock().await;
    if !enabled {
        let window = app
            .get_webview_window("companion")
            .ok_or("Buzu is closing")?;
        return on_main(&window, move |w| {
            let app = w.app_handle();
            restore_windows_taskbar(app);
            if remember {
                crate::remember_taskbar(app, false)?;
            }
            Ok(false)
        })
        .await;
    }
    if !remember && !crate::snapshot(&app).settings.taskbar.enabled {
        return Ok(false);
    }
    if replacement_active(&app) {
        return Ok(true);
    }
    if app.get_webview_window(LABEL).is_none() {
        open(app.clone(), false).await?;
    }
    let window = app
        .get_webview_window(LABEL)
        .ok_or("The Buzu taskbar closed")?;
    let surface = registered_surface(&window)?;
    let generation = state.replacement_generation.load(Ordering::SeqCst);
    for _ in 0..100 {
        if surface.ready.load(Ordering::SeqCst) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let replacement_owner = |w: &WebviewWindow| {
        allowed(w)?;
        let surface = registered_surface(w)?;
        layout(w, &surface)?;
        let hwnd = w.hwnd().map_err(|e| e.to_string())?.0 as HWND;
        // A normally concealed dock can still be reached from its registered edge.
        // Layout clears that edge when the dock is unavailable or covered by fullscreen.
        if unsafe { IsWindowVisible(hwnd) } == 0 && surface.edge_reveal.lock().unwrap().is_none() {
            return Err("Make the Buzu taskbar visible before switching".into());
        }
        Ok(hwnd)
    };
    on_main(&window, move |w| replacement_owner(w).map(|_| ())).await?;
    let mut worker = tauri::async_runtime::spawn_blocking(|| Trial::start(true))
        .await
        .map_err(|_| "The Windows taskbar recovery process could not start")??
        .ok_or("Windows did not confirm the taskbar switch")?;
    on_main(&window, move |w| {
        let app = w.app_handle();
        let state = app.state::<State>();
        if state.replacement_generation.load(Ordering::SeqCst) != generation {
            return Err("The taskbar switch was cancelled".into());
        }
        if !worker.active() {
            return Err("Windows auto-hide changed before the switch completed".into());
        }
        let hwnd = replacement_owner(w)?;
        unsafe {
            if RegisterHotKey(
                hwnd,
                RESTORE_SHORTCUT,
                MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                VK_F11 as u32,
            ) == 0
            {
                return Err("Ctrl + Alt + Shift + F11 is already in use".into());
            }
            if SetTimer(hwnd, RECOVERY_TIMER, 1000, None) == 0 {
                UnregisterHotKey(hwnd, RESTORE_SHORTCUT);
                return Err("Windows could not monitor taskbar recovery".into());
            }
        }
        *state.replacement.lock().unwrap() = Some(worker);
        if let Err(error) = layout(w, &surface) {
            stop_replacement(app, hwnd);
            refresh(app);
            return Err(error);
        }
        let hidden = state
            .replacement
            .lock()
            .unwrap()
            .as_mut()
            .ok_or("The taskbar switch was cancelled")?
            .hide_windows_taskbars();
        if hidden.is_err() {
            stop_replacement(app, hwnd);
            refresh(app);
            return Err("The taskbar recovery process did not accept the switch".into());
        }
        if remember {
            if let Err(error) = crate::remember_taskbar(app, true) {
                stop_replacement(app, hwnd);
                refresh(app);
                return Err(error);
            }
        }
        refresh(app);
        let _ = app.emit("dock-replacement-changed", true);
        Ok(true)
    })
    .await
}

#[tauri::command]
pub(crate) async fn dock_restore_taskbar(window: WebviewWindow) -> Result<(), String> {
    registered_surface(&window)?;
    replace(window.app_handle().clone(), false, true)
        .await
        .map(|_| ())
}

#[tauri::command]
pub(crate) async fn dock_close(window: WebviewWindow) -> Result<(), String> {
    registered_surface(&window)?;
    replace(window.app_handle().clone(), false, true).await?;
    close(&window).await
}

pub(super) async fn close(window: &WebviewWindow) -> Result<(), String> {
    let state = window.app_handle().state::<State>();
    let _command = state.surface_command.lock().await;
    on_main(window, |w| close_surfaces(w.app_handle())).await
}
