//! Temporary visibility changes to Explorer's taskbar windows.
use std::ptr::null;
use windows_sys::{
    w,
    Win32::{
        Foundation::{GetLastError, SetLastError, HWND},
        UI::WindowsAndMessaging::{
            FindWindowExW, GetLayeredWindowAttributes, GetPropW, GetWindowLongW,
            GetWindowThreadProcessId, IsWindowVisible, RemovePropW, SetLayeredWindowAttributes,
            SetPropW, SetWindowLongW, ShowWindowAsync, GWL_EXSTYLE, LWA_ALPHA, SW_HIDE, SW_SHOWNA,
            WS_EX_LAYERED, WS_EX_TRANSPARENT,
        },
    },
};

// Keep the existing property name so recovery can restore windows marked by
// an earlier Buzu build. Explorer clears it when the exact HWND is destroyed.
const MARKER: windows_sys::core::PCWSTR = w!("app.buzu.companion.hidden-secondary-taskbar");
// Older builds used this property on the primary bar with the value 1.
// The current value records exactly which styles to remove during recovery.
const OPACITY_MARKER: windows_sys::core::PCWSTR =
    w!("app.buzu.companion.transparent-primary-taskbar");
const CLICK_THROUGH_STYLES: u32 = WS_EX_LAYERED | WS_EX_TRANSPARENT;
const LEGACY_OPACITY_MARKER: usize = 1;

unsafe fn set_extended_style(window: HWND, style: u32) -> bool {
    SetLastError(0);
    SetWindowLongW(window, GWL_EXSTYLE, style as i32) != 0 || GetLastError() == 0
}

fn update_taskbar(window: HWND, hide: bool) -> bool {
    unsafe {
        let marker = GetPropW(window, OPACITY_MARKER) as usize;
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        if !hide {
            if !update_window(window, false) {
                return false;
            }
            if marker == 0 {
                return true;
            }
            let added = if marker == LEGACY_OPACITY_MARKER {
                WS_EX_LAYERED
            } else {
                marker as u32
            };
            return (style & added == 0 || set_extended_style(window, style & !added))
                && !RemovePropW(window, OPACITY_MARKER).is_null();
        }

        if marker == 0 || marker == LEGACY_OPACITY_MARKER {
            // Preserve any layered appearance already owned by Explorer.
            if marker == 0 && style & WS_EX_LAYERED != 0 {
                return update_window(window, true);
            }
            let mut added = CLICK_THROUGH_STYLES & !style;
            if marker == LEGACY_OPACITY_MARKER {
                added |= WS_EX_LAYERED;
            }
            if SetPropW(window, OPACITY_MARKER, added as usize as _) == 0 {
                return false;
            }
        }
        if style & CLICK_THROUGH_STYLES != CLICK_THROUGH_STYLES
            && !set_extended_style(window, style | CLICK_THROUGH_STYLES)
        {
            return false;
        }

        // Explorer can show an auto-hidden bar at any time. Keep it
        // transparent and pass mouse input through even when it is shown.
        has_zero_opacity(window)
            || (SetLayeredWindowAttributes(window, 0, 0, LWA_ALPHA) != 0
                && has_zero_opacity(window))
    }
}

fn has_zero_opacity(window: HWND) -> bool {
    unsafe {
        let mut alpha = u8::MAX;
        let mut flags = 0;
        GetLayeredWindowAttributes(window, std::ptr::null_mut(), &mut alpha, &mut flags) != 0
            && alpha == 0
            && flags & LWA_ALPHA != 0
    }
}

fn update_window(window: HWND, hide: bool) -> bool {
    unsafe {
        let marked = !GetPropW(window, MARKER).is_null();
        let visible = IsWindowVisible(window) != 0;
        if hide && visible {
            if !marked && SetPropW(window, MARKER, 1usize as _) == 0 {
                return false;
            }
            return ShowWindowAsync(window, SW_HIDE) != 0;
        }
        if !hide && marked {
            // Post the show even if the earlier queued hide is still pending.
            return ShowWindowAsync(window, SW_SHOWNA) != 0
                && visible
                && !RemovePropW(window, MARKER).is_null();
        }
        true
    }
}

pub(crate) fn update(primary: HWND, hide: bool) -> bool {
    let mut explorer = 0;
    unsafe { GetWindowThreadProcessId(primary, &mut explorer) };
    if explorer == 0 {
        return false;
    }

    let mut complete = update_taskbar(primary, hide);
    let mut window = std::ptr::null_mut();
    loop {
        unsafe {
            window = FindWindowExW(
                std::ptr::null_mut(),
                window,
                w!("Shell_SecondaryTrayWnd"),
                null(),
            );
            if window.is_null() {
                return complete;
            }
            let mut owner = 0;
            GetWindowThreadProcessId(window, &mut owner);
            if owner == explorer {
                complete &= update_taskbar(window, hide);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WS_EX_TOOLWINDOW, WS_POPUP,
    };

    #[test]
    fn repairs_opacity_and_restores_only_owned_styles() {
        let expected = WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW;
        // A hidden test window on this thread, independent of Explorer.
        unsafe {
            let window = CreateWindowExW(
                expected,
                w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                null(),
            );
            assert!(!window.is_null());
            let suppressed = update_taskbar(window, true) && has_zero_opacity(window);
            let opacity_reset = SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) != 0
                && !has_zero_opacity(window);
            let repaired = update_taskbar(window, true) && has_zero_opacity(window);
            let restored = update_taskbar(window, false)
                && GetPropW(window, OPACITY_MARKER).is_null()
                && GetWindowLongW(window, GWL_EXSTYLE) as u32 == expected;
            DestroyWindow(window);
            assert!(suppressed);
            assert!(opacity_reset);
            assert!(repaired);
            assert!(restored);
        }
    }
}
