//! Dictation into any app: the dictation shortcut notes the window in front,
//! records until the user stops talking (or presses the shortcut again),
//! transcribes on this PC, then types the text into that same window with
//! a one-time paste (the previous clipboard text is put back and clipboard
//! histories skip it), or Unicode key events when the clipboard holds files
//! or a picture. Never into password fields, Buzu's own windows or apps on
//! the Voice Assistant "Never look at" list, and never after the user
//! switched to another window. Nothing is saved.

/// Where the text goes: the window that was in front when dictation started.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub hwnd: isize,
    pub pid: u32,
    pub app: String,
}

/// The UTF-16 units to type: one line, no control characters, and a trailing
/// space so the next dictation doesn't run into this one.
pub(crate) fn prepare(text: &str) -> Vec<u16> {
    let line = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(4_000)
        .collect::<String>();
    if line.is_empty() {
        return vec![];
    }
    format!("{line} ").encode_utf16().collect()
}

#[cfg(windows)]
mod platform {
    use super::Target;
    use windows::Win32::{
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        },
        UI::Accessibility::{CUIAutomation8, IUIAutomation},
    };
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
                KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
            },
            WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId},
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
            std::path::Path::new(&String::from_utf16_lossy(&buffer[..size as usize]))
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        }
    }

    /// Unknown counts as a password field: Buzu only types where it can tell.
    fn password_focused() -> bool {
        unsafe {
            let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let answer =
                CoCreateInstance::<_, IUIAutomation>(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                    .ok()
                    .and_then(|ui| ui.GetFocusedElement().ok())
                    .map(|element| {
                        element
                            .CurrentIsPassword()
                            .map(|b| b.as_bool())
                            .unwrap_or(true)
                    })
                    .unwrap_or(false);
            if initialized {
                CoUninitialize();
            }
            answer
        }
    }

    pub(crate) fn target(deny: impl Fn(&str, &str) -> bool) -> Result<Target, String> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return Err("Click into the app you want to type in first".into());
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == 0 || pid == std::process::id() {
            return Err(
                "Click into the app you want to type in, then press the dictation shortcut".into(),
            );
        }
        let app = process_name(pid);
        let mut title = [0u16; 512];
        let n = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) };
        let title = String::from_utf16_lossy(&title[..n.max(0) as usize]);
        if deny(&app, &title) {
            return Err(
                "That app is on your “Never look at” list, so Buzu won't type into it".into(),
            );
        }
        if password_focused() {
            return Err("Buzu never types into password fields".into());
        }
        Ok(Target {
            hwnd: hwnd as isize,
            pid,
            app,
        })
    }

    pub(crate) fn type_into(target: &Target, units: &[u16]) -> Result<(), String> {
        // Wait (briefly) for the user to let go of Ctrl, Alt, Shift and Win, so
        // the typed letters can't turn into shortcuts.
        let held = || {
            [0x10, 0x11, 0x12, 0x5b, 0x5c]
                .iter()
                .any(|k| unsafe { GetAsyncKeyState(*k) } < 0)
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while held() {
            if std::time::Instant::now() > deadline {
                return Err("Let go of Ctrl, Alt, Shift and Win, then dictate again".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        let now = unsafe { GetForegroundWindow() } as isize;
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(now as _, &mut pid) };
        if now != target.hwnd || pid != target.pid {
            return Err("You switched windows, so Buzu didn't type it".into());
        }
        if password_focused() {
            return Err("Buzu never types into password fields".into());
        }
        let key = |unit: u16, up: bool| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let size = std::mem::size_of::<INPUT>() as i32;
        // Pasting is what works everywhere: Unicode key events get garbled by
        // keyboard tools such as AutoHotkey or PowerToys ("Hello ooooo…",
        // 10 December 2026). The clipboard is put back right after, and the
        // text is marked so clipboard histories skip it.
        if let Ok(true) = crate::clipboard::paste_transient(&String::from_utf16_lossy(units)) {
            return Ok(());
        }
        // Otherwise (a picture or files on the clipboard) type it, one
        // character at a time with a short pause: apps such as Notepad and
        // Chrome drop or repeat letters when dozens of Unicode key events
        // arrive in one SendInput batch ("Hello ooooo…" on 10 December 2026).
        for (i, &unit) in units.iter().enumerate() {
            if i % 16 == 0 && unsafe { GetForegroundWindow() } as isize != target.hwnd {
                return Err("You switched windows, so Buzu stopped typing".into());
            }
            let events = [key(unit, false), key(unit, true)];
            let sent = unsafe { SendInput(events.len() as u32, events.as_ptr(), size) };
            if sent as usize != events.len() {
                return Err("Windows didn't accept the typing (an app running as administrator ignores Buzu)".into());
            }
            // The two halves of a surrogate pair go together.
            if !(0xD800..0xDC00).contains(&unit) {
                std::thread::sleep(std::time::Duration::from_millis(4));
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
pub(crate) use platform::{target, type_into};

/// Developer check (`buzu-desktop.exe --buzu-dictation-check`): types the
/// text read from stdin into the window in front through the same checks and
/// typing as dictation, then presses Ctrl+S (to save a test file in Notepad).
pub(crate) const CHECK_FLAG: &str = "--buzu-dictation-check";
#[cfg(windows)]
pub(crate) fn check_main() -> i32 {
    let mut text = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut text);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let result = target(|_, _| false).and_then(|t| {
        type_into(&t, &prepare(&text))?;
        std::thread::sleep(std::time::Duration::from_millis(300));
        crate::windows_tools::press_keys(&[0x11, b'S' as u16])
    });
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
#[cfg(not(windows))]
pub(crate) fn check_main() -> i32 {
    1
}

#[cfg(not(windows))]
pub(crate) fn target(_: impl Fn(&str, &str) -> bool) -> Result<Target, String> {
    Err("Dictation is Windows-only".into())
}
#[cfg(not(windows))]
pub(crate) fn type_into(_: &Target, _: &[u16]) -> Result<(), String> {
    Err("Dictation is Windows-only".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dictated_text_is_one_clean_line() {
        let units = prepare("  Hello\n  world\tagain\u{7} ");
        assert_eq!(String::from_utf16(&units).unwrap(), "Hello world again ");
        assert!(prepare(" \n ").is_empty());
        let arabic = prepare("مرحبا يا بوزو");
        assert_eq!(String::from_utf16(&arabic).unwrap(), "مرحبا يا بوزو ");
        assert_eq!(prepare(&"a".repeat(5_000)).len(), 4_001);
    }
}
