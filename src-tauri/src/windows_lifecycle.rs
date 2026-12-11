//! Windows display, power and foreground observation on the UI thread.
use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{AppHandle, Manager, WebviewWindow};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn},
    System::RemoteDesktop::{
        WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    },
    UI::{
        Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey},
        Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            PostMessageW, WM_APP, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_EXITSIZEMOVE, WM_HOTKEY,
            WM_INPUT, WM_NCDESTROY, WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_TIMECHANGE, WM_TIMER,
            WM_WTSSESSION_CHANGE,
        },
    },
};
const SUBCLASS_ID: usize = 0x42555A55;
const REFRESH_DISPLAY: u32 = WM_APP + 0x42;
const REFRESH_CURSOR: u32 = WM_APP + 0x43;
const REFRESH_DESKTOP: u32 = WM_APP + 0x46;
const ANTIALIAS_PADDING: i32 = 2;
// Tao retains WS_CAPTION on undecorated top-level windows. A native move/menu
// can repaint that non-client frame. Keep these two owned overlay HWNDs truly
// frameless, including later style changes, without touching the dashboard.
pub fn frameless(window: &WebviewWindow) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
    unsafe {
        if SetWindowSubclass(hwnd, Some(frame_procedure), SUBCLASS_ID + 1, 0) == 0 {
            return Err("Cannot protect the overlay frame".into());
        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_STYLE,
            style & !((WS_CAPTION | WS_THICKFRAME | WS_SYSMENU) as isize),
        );
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    Ok(())
}
pub fn install_anchor(window: &WebviewWindow, companion: &WebviewWindow) -> Result<(), String> {
    frameless(window)?;
    unsafe {
        SetWindowSubclass(
            window.hwnd().map_err(|e| e.to_string())?.0 as HWND,
            Some(frame_procedure),
            SUBCLASS_ID + 1,
            companion.hwnd().map_err(|e| e.to_string())?.0 as usize,
        );
    }
    Ok(())
}
unsafe extern "system" fn frame_procedure(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    owner: usize,
) -> LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    match msg {
        WM_STYLECHANGING if w as i32 == GWL_STYLE => {
            let change = &mut *(l as *mut STYLESTRUCT);
            change.styleNew &= !(WS_CAPTION | WS_THICKFRAME | WS_SYSMENU);
        }
        WM_NCCALCSIZE | WM_NCPAINT => return 0,
        WM_NCACTIVATE => return 1,
        super::windows_desktop::APPBAR_MESSAGE if owner != 0 => {
            PostMessageW(owner as HWND, msg, w, l);
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE if owner != 0 => {
            PostMessageW(owner as HWND, REFRESH_DISPLAY, 0, 0);
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(frame_procedure), id);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, w, l)
}
struct Subscription {
    app: AppHandle,
    refresh_queued: AtomicBool,
    cursor_queued: AtomicBool,
    cursor: RefCell<super::windows_cursor::CursorSource>,
    desktop: RefCell<super::windows_desktop::Observer>,
}

pub fn install(window: &WebviewWindow) -> Result<(), String> {
    frameless(window)?;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
    let data = Box::into_raw(Box::new(Subscription {
        app: window.app_handle().clone(),
        refresh_queued: AtomicBool::new(false),
        cursor_queued: AtomicBool::new(false),
        cursor: RefCell::new(super::windows_cursor::CursorSource::new(hwnd)),
        desktop: RefCell::new(Default::default()),
    }));
    // Installed on the owning UI thread during setup; the pointer remains owned
    // by this subclass until WM_NCDESTROY, or is reclaimed on installation failure.
    if unsafe { SetWindowSubclass(hwnd, Some(procedure), SUBCLASS_ID, data as usize) } == 0 {
        unsafe {
            drop(Box::from_raw(data));
        }
        return Err("Cannot attach Buzu display/power lifecycle".into());
    }
    unsafe {
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
    }
    Ok(())
}
pub fn refresh_desktop(window: &WebviewWindow) {
    if let Ok(hwnd) = window.hwnd() {
        unsafe {
            PostMessageW(hwnd.0 as HWND, REFRESH_DESKTOP, 0, 0);
        }
    }
}
pub fn refresh_cursor(window: &WebviewWindow) {
    // Coalesce lifecycle/layout bursts on the owning UI thread. Read the latest
    // enabled state when dispatched, rather than enqueueing stale enable flags.
    if let Ok(hwnd) = window.hwnd() {
        unsafe {
            let mut data = 0usize;
            if GetWindowSubclass(hwnd.0 as HWND, Some(procedure), SUBCLASS_ID, &mut data) != 0 {
                let subscription = &*(data as *const Subscription);
                if !subscription.cursor_queued.swap(true, Ordering::SeqCst)
                    && PostMessageW(hwnd.0 as HWND, REFRESH_CURSOR, 0, 0) == 0
                {
                    subscription.cursor_queued.store(false, Ordering::SeqCst);
                }
            }
        }
    }
}
pub fn register_shortcut(window: &WebviewWindow, id: u32, chord: &str) -> Result<(), String> {
    let (modifiers, key) = super::island::parse_shortcut(chord).ok_or("Invalid shortcut")?;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
    if unsafe { RegisterHotKey(hwnd, id as i32, modifiers, key) } == 0 {
        return Err(format!(
            "الاختصار {chord} مستخدم أو محجوز. اختار اختصارًا آخر."
        ));
    }
    Ok(())
}

/// A notched edge tab: the screen-facing half is square and flush, while the
/// exposed corners are rounded. Leave room for the webview's antialiased edge.
pub fn notch_region(window: &WebviewWindow, edge: &str) -> Result<(), String> {
    use windows_sys::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, RGN_OR};
    let size = window.inner_size().map_err(|e| e.to_string())?;
    let w = size.width as i32;
    let h = size.height as i32;
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
    let padding = ANTIALIAS_PADDING;
    let radius = (9.0 * scale).min(w.min(h) as f64 / 2.0);
    let diameter = (radius * 2.0).ceil() as i32 + padding * 2;
    let region = unsafe {
        CreateRoundRectRgn(
            -padding,
            -padding,
            w + padding + 1,
            h + padding + 1,
            diameter,
            diameter,
        )
    };
    if region.is_null() {
        return Err("Cannot create Peek region".into());
    }
    let flush = unsafe {
        if edge == "left" {
            CreateRectRgn(0, 0, w / 2 + 1, h + 1)
        } else {
            CreateRectRgn(w / 2, 0, w + 1, h + 1)
        }
    };
    if flush.is_null() {
        unsafe {
            DeleteObject(region);
        }
        return Err("Cannot create Peek edge".into());
    }
    let combined = unsafe { CombineRgn(region, region, flush, RGN_OR) };
    unsafe {
        DeleteObject(flush);
    }
    let success = combined != 0 && unsafe { SetWindowRgn(hwnd, region, 1) } != 0;
    if !success {
        unsafe {
            DeleteObject(region);
        }
        return Err("Cannot apply Peek edge".into());
    }
    Ok(())
}
/// A bare key (no modifiers) held only for a moment, such as Esc while Buzu
/// speaks. Returns false when another app already owns it.
pub fn register_bare_key(window: &WebviewWindow, id: u32, key: u32) -> bool {
    const MOD_NOREPEAT: u32 = 0x4000;
    window.hwnd().is_ok_and(|hwnd| unsafe {
        RegisterHotKey(hwnd.0 as HWND, id as i32, MOD_NOREPEAT, key) != 0
    })
}

pub fn unregister_shortcut(window: &WebviewWindow, id: u32) {
    if let Ok(hwnd) = window.hwnd() {
        unsafe {
            UnregisterHotKey(hwnd.0 as HWND, id as i32);
        }
    }
}

/// Keep the large transparent margins click-through while CSS is expanding.
/// ResizeObserver supplies geometry only when the shell changes, never on idle.
pub fn surface_region(
    window: &WebviewWindow,
    width: f64,
    height: f64,
    radius: f64,
    glow: f64,
) -> Result<(), String> {
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let size = window.inner_size().map_err(|e| e.to_string())?;
    let w = (width * scale).min(size.width as f64);
    let h = (height * scale).min(size.height as f64);
    let left = (size.width as f64 - w) / 2.0;
    // CSS proportionally reduces overlapping radii. Leave room outside that
    // silhouette for its antialiasing and fractional device-pixel alignment.
    // A GDI region clipped to the exact edge chops off these pixels.
    // The unseen-notification glow widens it beside and below the island only
    // while that glow is on; otherwise the margins stay click-through.
    let glow = (glow.clamp(0.0, crate::placement::GLOW_ROOM) * scale).round() as i32;
    let padding = ANTIALIAS_PADDING + glow;
    let radius = (radius * scale).min(w.min(h) / 2.0);
    let diameter = (radius * 2.0).ceil() as i32 + padding * 2;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as HWND;
    let region = unsafe {
        CreateRoundRectRgn(
            left.floor() as i32 - padding,
            -padding,
            (left + w).ceil() as i32 + padding + 1,
            h.ceil() as i32 + padding + 1,
            diameter,
            diameter,
        )
    };
    if region.is_null() {
        return Err("Cannot create island input region".into());
    }
    if unsafe { SetWindowRgn(hwnd, region, 1) } == 0 {
        unsafe {
            windows_sys::Win32::Graphics::Gdi::DeleteObject(region);
        }
        return Err("Cannot apply island input region".into());
    }
    Ok(())
}
unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        WTSUnRegisterSessionNotification(hwnd);
        (&*(data as *const Subscription)).cursor.borrow_mut().stop();
        (&*(data as *const Subscription))
            .desktop
            .borrow_mut()
            .stop();
        super::host(&(&*(data as *const Subscription)).app)
            .appbar
            .lock()
            .unwrap()
            .remove(hwnd);
        windows_sys::Win32::UI::WindowsAndMessaging::KillTimer(
            hwnd,
            super::windows_desktop::YIELD_TIMER,
        );
        UnregisterHotKey(hwnd, 1);
        UnregisterHotKey(hwnd, 2);
        RemoveWindowSubclass(hwnd, Some(procedure), id);
        drop(Box::from_raw(data as *mut Subscription));
        return DefSubclassProc(hwnd, msg, wparam, lparam);
    }
    let subscription = &*(data as *const Subscription);
    let app = &subscription.app;
    match msg {
        REFRESH_DESKTOP => {
            let s = super::snapshot(app);
            if !s.visible || s.paused || s.suspended || s.settings.companion.privacy {
                windows_sys::Win32::UI::WindowsAndMessaging::KillTimer(
                    hwnd,
                    super::windows_desktop::YIELD_TIMER,
                );
            }
            let dock = super::windows_dock::is_open(app);
            let enabled = (((s.visible || s.desktop.game_mode) && s.desktop.observing) || dock)
                && !s.suspended
                && !s.settings.companion.privacy;
            let desktop = &s.settings.desktop;
            let watch_games = dock
                || desktop.auto_game_mode
                || (desktop.profiles_enabled && desktop.profiles.iter().any(|p| p.game_mode));
            if let Err(e) = subscription.desktop.borrow_mut().update(
                &app.get_webview_window("companion").unwrap(),
                enabled,
                watch_games,
            ) {
                super::report(app, e)
            }
            super::host(app)
                .observer_active
                .store(subscription.desktop.borrow().active(), Ordering::SeqCst);
            return 0;
        }
        super::windows_desktop::CONTEXT_MESSAGE => {
            subscription.desktop.borrow().debounce(app, hwnd);
            return 0;
        }
        super::windows_desktop::APPBAR_MESSAGE => {
            if wparam == 1 {
                if let Ok(mut bar) = super::host(app).appbar.try_lock() {
                    bar.invalidate();
                    if !subscription.refresh_queued.swap(true, Ordering::SeqCst) {
                        PostMessageW(hwnd, REFRESH_DISPLAY, 0, 0);
                    }
                }
            }
            return 0;
        }
        WM_TIMER
            if [
                super::windows_desktop::CONTEXT_TIMER,
                super::windows_desktop::GAME_CONTEXT_TIMER,
            ]
            .contains(&wparam) =>
        {
            let from_event = wparam == super::windows_desktop::CONTEXT_TIMER;
            if from_event {
                windows_sys::Win32::UI::WindowsAndMessaging::KillTimer(hwnd, wparam);
            }
            let foreground = subscription.desktop.borrow().foreground(from_event);
            if let Some(foreground) = foreground {
                super::windows_desktop::context(app, foreground, from_event);
            }
            return 0;
        }
        WM_TIMER if wparam == super::windows_desktop::YIELD_TIMER => {
            windows_sys::Win32::UI::WindowsAndMessaging::KillTimer(hwnd, wparam);
            let mut p = windows_sys::Win32::Foundation::POINT::default();
            if windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) != 0 {
                super::desktop_pointer(app, p.x, p.y);
            }
            return 0;
        }
        REFRESH_CURSOR => {
            subscription.cursor_queued.store(false, Ordering::SeqCst);
            if let Err(error) = subscription.cursor.borrow_mut().update(
                app,
                super::cursor_active(app),
                super::windows_dock::wants_pointer(app),
                super::windows_dock::wants_panel_clicks(app),
            ) {
                super::report(app, error);
            }
            return 0;
        }
        WM_INPUT => {
            subscription.cursor.borrow_mut().input(app, lparam);
            // Foreground WM_INPUT still requires native cleanup.
        }
        WM_TIMER if wparam == super::windows_cursor::CURSOR_TIMER => {
            subscription.cursor.borrow_mut().timer(app);
            return 0;
        }
        WM_HOTKEY => {
            super::shortcut_pressed(app, wparam as u32);
            return 0;
        }
        WM_EXITSIZEMOVE => {
            super::native_drag_ended(app);
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
            if msg == WM_SETTINGCHANGE {
                super::context::wake_clock(app);
            }
            // Let WebView2/winit finish the DPI suggested-rectangle update,
            // then restore our selected-monitor bounds once per event burst.
            if !subscription.refresh_queued.swap(true, Ordering::SeqCst)
                && PostMessageW(hwnd, REFRESH_DISPLAY, 0, 0) == 0
            {
                subscription.refresh_queued.store(false, Ordering::SeqCst);
            }
        }
        REFRESH_DISPLAY => {
            subscription.refresh_queued.store(false, Ordering::SeqCst);
            super::display_changed(app);
            return 0;
        }
        WM_TIMECHANGE => {
            super::context::wake_clock(app);
        }
        WM_WTSSESSION_CHANGE => match wparam {
            2 | 4 | 6 | 7 => {
                super::activity::lock_changed(app, true);
                super::wake::lock_changed(app, true);
            }
            1 | 3 | 5 | 8 => {
                super::activity::lock_changed(app, false);
                super::wake::lock_changed(app, false);
                // WTS_SESSION_LOGON / WTS_SESSION_UNLOCK: offer a greeting.
                if matches!(wparam, 5 | 8) {
                    super::profile::session_started(app);
                }
            }
            _ => {}
        },
        WM_POWERBROADCAST => {
            // PBT_APMSUSPEND / PBT_APMRESUMESUSPEND / PBT_APMRESUMEAUTOMATIC.
            if wparam == 10 {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || super::battery_changed(&handle));
            } else if matches!(wparam, 4 | 7 | 18) {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || super::power_changed(&handle, wparam == 4));
            }
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}
