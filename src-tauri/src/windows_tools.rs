use crate::desktop_tools::{allowed, Operation, Request};
use std::{
    ffi::OsStr,
    fs::{self, OpenOptions},
    io::BufWriter,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use tauri::{AppHandle, Manager};
use tokio::sync::watch;
use windows_sys::core::BOOL;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, POINT},
    Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC,
        GetMonitorInfoW, MonitorFromPoint, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
        BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, MONITORINFO, MONITOR_DEFAULTTONEAREST, SRCCOPY,
    },
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD,
            KEYBDINPUT, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, VK_LWIN, VK_MEDIA_NEXT_TRACK,
            VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_SHIFT, VK_VOLUME_DOWN, VK_VOLUME_MUTE,
            VK_VOLUME_UP,
        },
        Shell::ShellExecuteW,
        WindowsAndMessaging::{
            EnumWindows, GetCursorPos, GetForegroundWindow, GetShellWindow, GetSystemMetrics,
            GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW,
            SetForegroundWindow, ShowWindowAsync, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
            SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE,
            SW_SHOWNORMAL, WM_CLOSE,
        },
    },
};

pub(super) fn run(
    app: &AppHandle,
    request: &Request,
    revision: u64,
    cancel: &watch::Receiver<bool>,
    arabic: bool,
) -> Result<String, String> {
    use Operation::*;
    let check = || {
        allowed(app, revision, cancel)
            .then_some(())
            .ok_or_else(|| "Desktop action was cancelled or disabled".to_owned())
    };
    let language = |ar: &str, en: &str| if arabic { ar.to_owned() } else { en.to_owned() };
    check()?;
    match request.operation {
        Screenshot | ScreenshotAll => {
            let path = screenshot(app, matches!(request.operation, ScreenshotAll), check)?;
            Ok(format!(
                "{}\n\n`{}`",
                language("حفظت لقطة الشاشة هنا.", "Screenshot saved here."),
                path.display()
            ))
        }
        CloseWindow | MinimizeWindow | MaximizeWindow | RestoreWindow | FocusWindow
        | ListWindows => work_with_windows(request, check, arabic),
        OpenDownloads | OpenDocuments | OpenScreenshots => {
            let folder = match request.operation {
                OpenDownloads => app.path().download_dir(),
                OpenDocuments => app.path().document_dir(),
                _ => app
                    .path()
                    .app_local_data_dir()
                    .map(|path| path.join("Screenshots")),
            }
            .map_err(|_| "Windows could not find that folder")?;
            if matches!(request.operation, OpenScreenshots) {
                fs::create_dir_all(&folder).map_err(|_| "Cannot create the screenshots folder")?;
            }
            check()?;
            open_folder(&folder)?;
            Ok(language("فتحت المجلد.", "I opened the folder."))
        }
        operation => {
            let (keys, ar, en): (&[u16], _, _) = match operation {
                SnipRegion => (
                    &[VK_LWIN, VK_SHIFT, b'S' as u16],
                    "فتحت تحديد منطقة التصوير.",
                    "I opened the screen snipping selector.",
                ),
                ShowDesktop => (
                    &[VK_LWIN, b'D' as u16],
                    "بدّلت عرض سطح المكتب.",
                    "I toggled the desktop view.",
                ),
                VolumeUp => (
                    &[VK_VOLUME_UP],
                    "عليت الصوت درجة.",
                    "I raised the volume one step.",
                ),
                VolumeDown => (
                    &[VK_VOLUME_DOWN],
                    "وطّيت الصوت درجة.",
                    "I lowered the volume one step.",
                ),
                MuteToggle => (
                    &[VK_VOLUME_MUTE],
                    "بدّلت كتم الصوت.",
                    "I toggled system mute.",
                ),
                MediaToggle => (
                    &[VK_MEDIA_PLAY_PAUSE],
                    "بعت أمر تشغيل أو إيقاف مؤقت.",
                    "I sent the play/pause command.",
                ),
                MediaNext => (
                    &[VK_MEDIA_NEXT_TRACK],
                    "بعت أمر المقطع التالي.",
                    "I sent the next-track command.",
                ),
                MediaPrevious => (
                    &[VK_MEDIA_PREV_TRACK],
                    "بعت أمر المقطع السابق.",
                    "I sent the previous-track command.",
                ),
                _ => return Err("Unsupported Windows action".into()),
            };
            check()?;
            press_keys(keys)?;
            Ok(language(ar, en))
        }
    }
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(Some(0)).collect()
}

fn open_folder(folder: &Path) -> Result<(), String> {
    shell_open(folder.as_os_str())
        .then_some(())
        .ok_or_else(|| "Windows could not open the folder".into())
}

pub(crate) fn shell_open(target: &OsStr) -> bool {
    let operation = wide(OsStr::new("open"));
    let target = wide(target);
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            operation.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

pub(crate) fn press_keys(keys: &[u16]) -> Result<(), String> {
    let input = |key, released| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                // The hardware scan code too: keyboard tools (remappers,
                // AutoHotkey) can mistake a shortcut without one for typing.
                wScan: unsafe { MapVirtualKeyW(key as u32, MAPVK_VK_TO_VSC) } as u16,
                dwFlags: if released { KEYEVENTF_KEYUP } else { 0 },
                ..Default::default()
            },
        },
    };
    let keys: Vec<_> = keys
        .iter()
        .copied()
        .filter(|key| unsafe { GetAsyncKeyState(*key as i32) } >= 0)
        .collect();
    if keys.is_empty() {
        return Err("The shortcut keys are already pressed".into());
    }
    let down = keys.iter().map(|&key| input(key, false));
    let up: Vec<_> = keys.iter().rev().map(|&key| input(key, true)).collect();
    let events: Vec<_> = down.chain(up.iter().copied()).collect();
    let size = std::mem::size_of::<INPUT>() as i32;
    let sent = unsafe { SendInput(events.len() as u32, events.as_ptr(), size) };
    if sent as usize != events.len() {
        if sent > 0 {
            unsafe { SendInput(up.len() as u32, up.as_ptr(), size) };
        }
        return Err("Windows did not accept the shortcut".into());
    }
    Ok(())
}

pub(crate) struct Window {
    pub(crate) handle: HWND,
    pub(crate) pid: u32,
    pub(crate) title: String,
    pub(crate) executable: String,
    pub(crate) path: Option<PathBuf>,
}

pub(crate) fn window_list() -> Vec<Window> {
    unsafe extern "system" fn visit(handle: HWND, address: LPARAM) -> BOOL {
        let windows = &mut *(address as *mut Vec<Window>);
        if IsWindowVisible(handle) == 0 || handle == GetShellWindow() {
            return 1;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(handle, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return 1;
        }
        let mut title = [0u16; 384];
        let length = GetWindowTextW(handle, title.as_mut_ptr(), title.len() as i32);
        if length <= 0 {
            return 1;
        }
        let title: String = String::from_utf16_lossy(&title[..length as usize])
            .chars()
            .filter(|ch| !ch.is_control())
            .collect();
        let mut executable = String::new();
        let mut executable_path = None;
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !process.is_null() {
            let mut path = [0u16; 1024];
            let mut length = path.len() as u32;
            if QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length) != 0 {
                let path = String::from_utf16_lossy(&path[..length as usize]);
                if let Some(name) = Path::new(&path).file_stem().and_then(OsStr::to_str) {
                    executable = name.to_owned();
                }
                executable_path = Some(PathBuf::from(path));
            }
            CloseHandle(process);
        }
        if !title.trim().is_empty() {
            windows.push(Window {
                handle,
                pid,
                title,
                executable,
                path: executable_path,
            });
        }
        (windows.len() < 128).into()
    }
    let mut windows: Vec<Window> = Vec::new();
    unsafe { EnumWindows(Some(visit), (&mut windows as *mut Vec<Window>) as LPARAM) };
    windows
}

pub(crate) fn focus_window(target: &Window) -> bool {
    focus_window_handle(target.handle, target.pid)
}

pub(crate) fn focus_window_handle(hwnd: HWND, expected_pid: u32) -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != expected_pid || pid == 0 {
            return false;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
        GetForegroundWindow() == hwnd || SetForegroundWindow(hwnd) != 0
    }
}

/// Closes (politely, as if the user clicked ×) or minimizes every open window
/// of the named apps. Returns the app names that had windows.
pub(crate) fn apps_windows(names: &[String], close: bool) -> Vec<String> {
    let mut touched: Vec<String> = vec![];
    for window in window_list() {
        let Some(name) = names.iter().find(|name| {
            let query = name.trim().trim_end_matches(".exe").to_lowercase();
            !query.is_empty() && match_window(&window, &query) > 0
        }) else {
            continue;
        };
        let done = unsafe {
            if close {
                PostMessageW(window.handle, WM_CLOSE, 0, 0) != 0
            } else {
                ShowWindowAsync(window.handle, SW_MINIMIZE) != 0
            }
        };
        if done && !touched.contains(name) {
            touched.push(name.clone());
        }
    }
    touched
}

fn match_window(window: &Window, query: &str) -> u8 {
    let title = window.title.trim().to_lowercase();
    if title == query {
        return 3;
    }
    if window.executable.eq_ignore_ascii_case(query) {
        return 2;
    }
    if [" - ", " — ", " – "].into_iter().any(|separator| {
        title
            .rsplit_once(separator)
            .is_some_and(|(_, application)| application.trim() == query)
    }) {
        return 1;
    }
    0
}

fn work_with_windows(
    request: &Request,
    check: impl Fn() -> Result<(), String>,
    arabic: bool,
) -> Result<String, String> {
    use Operation::*;
    let windows = window_list();
    check()?;
    if matches!(request.operation, ListWindows) {
        if windows.is_empty() {
            return Ok(if arabic {
                "ويندوز ما رجّعش نوافذ مفتوحة."
            } else {
                "Windows reported no open app windows."
            }
            .into());
        }
        let list = windows
            .iter()
            .take(40)
            .map(|window| format!("- {}", window.title))
            .collect::<Vec<_>>()
            .join("\n");
        return Ok(format!(
            "{}\n\n{list}",
            if arabic {
                "دي النوافذ المفتوحة."
            } else {
                "These windows are open."
            }
        ));
    }
    let text = request.target().to_lowercase();
    let query = text.strip_suffix(".exe").unwrap_or(&text);
    if query.is_empty() {
        return Err("Choose a window by name".into());
    }
    let mut ranked: Vec<_> = windows
        .iter()
        .map(|window| (match_window(window, query), window))
        .filter(|(score, _)| *score > 0)
        .collect();
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let &(score, target) = ranked.first().ok_or_else(|| {
        format!(
            "Windows did not find an open window named {}",
            request.target()
        )
    })?;
    if ranked.get(1).is_some_and(|(next, _)| *next == score) {
        return Err(
            "More than one window matches. Use its full title from the open windows list".into(),
        );
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(target.handle, &mut pid) };
    if pid != target.pid {
        return Err("The target window has already closed".into());
    }
    check()?;
    let (ok, ar, en) = unsafe {
        match request.operation {
            CloseWindow => (
                PostMessageW(target.handle, WM_CLOSE, 0, 0) != 0,
                "طلبت قفل",
                "I asked Windows to close",
            ),
            MinimizeWindow => (
                ShowWindowAsync(target.handle, SW_MINIMIZE) != 0,
                "صغّرت نافذة",
                "I minimized",
            ),
            MaximizeWindow => (
                ShowWindowAsync(target.handle, SW_MAXIMIZE) != 0,
                "كبّرت نافذة",
                "I maximized",
            ),
            RestoreWindow => (
                ShowWindowAsync(target.handle, SW_RESTORE) != 0,
                "رجّعت حجم نافذة",
                "I restored",
            ),
            FocusWindow => (focus_window(target), "قدّمت نافذة", "I brought forward"),
            _ => return Err("Unsupported window action".into()),
        }
    };
    if !ok {
        return Err("Windows did not accept the action for this window".into());
    }
    Ok(format!(
        "{} {}.",
        if arabic { ar } else { en },
        target.title
    ))
}

fn capture_bounds(all: bool) -> Result<(i32, i32, i32, i32), String> {
    unsafe {
        if all {
            return Ok((
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            ));
        }
        let mut pointer = POINT::default();
        if GetCursorPos(&mut pointer) == 0 {
            return Err("Cannot locate the current display".into());
        }
        let monitor = MonitorFromPoint(pointer, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return Err("Cannot locate the current display".into());
        }
        let rect = info.rcMonitor;
        Ok((
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
        ))
    }
}

fn capture_pixels(x: i32, y: i32, width: i32, height: i32) -> Result<Vec<u8>, String> {
    let pixels = (width as usize).saturating_mul(height as usize);
    if width <= 0 || height <= 0 || pixels > 50_000_000 {
        return Err("Display size is outside the screenshot limit".into());
    }
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return Err("Windows denied screen capture".into());
        }
        let memory = CreateCompatibleDC(screen);
        if memory.is_null() {
            ReleaseDC(null_mut(), screen);
            return Err("Cannot allocate a capture surface".into());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bitmap_data = null_mut();
        let bitmap = CreateDIBSection(
            screen,
            &info,
            DIB_RGB_COLORS,
            &mut bitmap_data,
            null_mut(),
            0,
        );
        let mut output = Err("Windows could not read this display".into());
        if !bitmap.is_null() && !bitmap_data.is_null() {
            let previous = SelectObject(memory, bitmap);
            if !previous.is_null()
                && BitBlt(
                    memory,
                    0,
                    0,
                    width,
                    height,
                    screen,
                    x,
                    y,
                    SRCCOPY | CAPTUREBLT,
                ) != 0
                && GdiFlush() != 0
            {
                let bgra = std::slice::from_raw_parts(bitmap_data.cast::<u8>(), pixels * 4);
                let mut rgb = Vec::with_capacity(pixels * 3);
                for pixel in bgra.as_chunks::<4>().0 {
                    rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
                }
                output = Ok(rgb);
            }
            if !previous.is_null() {
                SelectObject(memory, previous);
            }
        }
        DeleteDC(memory);
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        ReleaseDC(null_mut(), screen);
        output
    }
}

fn screenshot(
    app: &AppHandle,
    all: bool,
    check: impl Fn() -> Result<(), String>,
) -> Result<PathBuf, String> {
    let (x, y, width, height) = capture_bounds(all)?;
    check()?;
    let pixels = capture_pixels(x, y, width, height)?;
    check()?;
    let folder = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "Cannot find Buzu's local screenshot folder")?
        .join("Screenshots");
    fs::create_dir_all(&folder).map_err(|_| "Cannot create the screenshots folder")?;
    let destination = folder.join(format!("Buzu-{}.png", crate::chat::time_ms()));
    let temporary = destination.with_extension("part");
    let file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary)
        .map_err(|_| "Cannot create the screenshot file")?;
    let result = (|| {
        let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut encoder = encoder
            .write_header()
            .map_err(|_| "Cannot encode the screenshot")?;
        encoder
            .write_image_data(&pixels)
            .map_err(|_| "Cannot encode the screenshot")?;
        encoder
            .finish()
            .map_err(|_| "Cannot finish the screenshot file")?;
        check()?;
        fs::rename(&temporary, &destination)
            .map_err(|_| "Cannot save the screenshot file".to_owned())?;
        Ok(destination)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_mention_does_not_identify_its_application_window() {
        let mut window = Window {
            handle: null_mut(),
            pid: 1,
            title: "Notes about Notepad - Google Chrome".into(),
            executable: "chrome".into(),
            path: None,
        };
        assert_eq!(match_window(&window, "notepad"), 0);
        assert_eq!(match_window(&window, "google chrome"), 1);
        window.title = "Unsaved note - Notepad".into();
        window.executable = "notepad".into();
        assert_eq!(match_window(&window, "notepad"), 2);
    }
}
