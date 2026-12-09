//! Aero Peek for the taskbar's window previews: while the pointer rests on a
//! preview, Windows shows that window full size and turns the others into glass
//! outlines. Nothing about the windows changes; ending the peek restores the
//! screen exactly. Uses the same DWM entry point as the Windows taskbar
//! (dwmapi ordinal 113). If it is missing, peeking is simply unavailable.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    OnceLock,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::HWND,
        Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_EXCLUDED_FROM_PEEK},
        System::LibraryLoader::{GetProcAddress, LoadLibraryW},
        UI::WindowsAndMessaging::{
            GetWindowLongW, IsIconic, SetWindowPos, ShowWindowAsync, GWL_EXSTYLE, HWND_NOTOPMOST,
            HWND_TOP, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SW_SHOWNOACTIVATE, WS_EX_TOPMOST,
        },
    },
};

type LivePreview = unsafe extern "system" fn(i32, HWND, HWND, u32, usize) -> i32;
/// Peek type used by the taskbar for one window (3 is "show desktop").
const PEEK_WINDOW: u32 = 1;

static PEEKING: AtomicBool = AtomicBool::new(false);

fn live_preview() -> Option<LivePreview> {
    static ENTRY: OnceLock<Option<usize>> = OnceLock::new();
    let address = *ENTRY.get_or_init(|| unsafe {
        let module = LoadLibraryW(w!("dwmapi.dll"));
        if module.is_null() {
            return None;
        }
        GetProcAddress(module, 113usize as *const u8).map(|entry| entry as usize)
    });
    address.map(|entry| unsafe { std::mem::transmute::<usize, LivePreview>(entry) })
}

/// Keeps a window (Buzu's taskbar and its previews) visible during any peek,
/// like the Windows taskbar, so the next preview can be reached.
pub(crate) fn exclude(window: HWND) {
    let on: i32 = 1;
    unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_EXCLUDED_FROM_PEEK as u32,
            (&on as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Shows `target` full size, keeping `keep` (the taskbar) drawn above the glass.
pub(crate) fn start(target: HWND, keep: HWND) -> Result<(), String> {
    let entry = live_preview().ok_or("Window peek isn't available on this version of Windows")?;
    let result = unsafe { entry(1, target, keep, PEEK_WINDOW, 0) };
    if result < 0 {
        return Err("Windows didn't show the window preview".into());
    }
    PEEKING.store(true, Ordering::SeqCst);
    Ok(())
}

/// Ends any peek this app started. Safe to call at any time.
pub(crate) fn end() {
    if !PEEKING.swap(false, Ordering::SeqCst) {
        return;
    }
    if let Some(entry) = live_preview() {
        unsafe {
            entry(
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                PEEK_WINDOW,
                0,
            )
        };
    }
}

/// Brings a window to the top of the screen without activating it, so a file
/// being dragged can be dropped into it. Windows refuses to switch the active
/// window in the middle of someone else's drag, but stacking order is allowed,
/// and a window doesn't need to be active to accept a drop. Every call is
/// posted to the window's own thread, so a busy app can't stall the taskbar.
pub(crate) fn raise_for_drop(target: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe {
        if IsIconic(target) != 0 {
            ShowWindowAsync(target, SW_SHOWNOACTIVATE);
        }
        if GetWindowLongW(target, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 {
            SetWindowPos(target, HWND_TOP, 0, 0, 0, 0, flags);
        } else {
            // Lifting through the topmost band is the usual way to put a window
            // above the active one; dropping straight back keeps it ordinary.
            SetWindowPos(target, HWND_TOPMOST, 0, 0, 0, 0, flags);
            SetWindowPos(target, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ending_without_a_peek_does_nothing() {
        super::end();
        assert!(!super::PEEKING.load(std::sync::atomic::Ordering::SeqCst));
    }
}
