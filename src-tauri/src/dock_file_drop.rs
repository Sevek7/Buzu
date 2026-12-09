//! Use the same registered file handlers Windows exposes in Open with.
use crate::{
    computer::require_fixed_drive,
    start_apps::{is_packaged_id, Apartment},
    windows_dock::{executable_key, package_key},
};

use std::{
    fs,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
use tauri::{Manager, PhysicalPosition, WebviewWindow};
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2File, ICoreWebView2WebMessageReceivedEventArgs,
        ICoreWebView2WebMessageReceivedEventArgs2,
    },
    WebMessageReceivedEventHandler,
};
use windows::{
    core::{Interface, PCWSTR, PWSTR},
    Win32::{
        System::Com::{CoTaskMemFree, IDataObject},
        UI::Shell::{
            BHID_DataObject, IAssocHandler, IObjectWithAppUserModelID, IShellItem,
            SHAssocEnumHandlers, SHCreateItemFromParsingName, ASSOC_FILTER_RECOMMENDED,
        },
    },
};

fn supported(extension: &str) -> bool {
    matches!(
        extension,
        "txt"
            | "md"
            | "log"
            | "csv"
            | "pdf"
            | "rtf"
            | "docx"
            | "xlsx"
            | "pptx"
            | "odt"
            | "ods"
            | "odp"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "bmp"
            | "tif"
            | "tiff"
            | "ico"
            | "wav"
            | "mp3"
            | "m4a"
            | "flac"
            | "ogg"
            | "mp4"
            | "mkv"
            | "mov"
            | "webm"
    )
}

pub(crate) fn file_type(path: &Path) -> Option<String> {
    if !path.is_absolute() {
        return None;
    }
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    supported(&extension).then_some(extension)
}

fn shell_string(value: PWSTR) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let text = unsafe { value.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(value.0.cast())) };
    text
}

fn is_dock_document(url: &str) -> bool {
    matches!(
        url,
        "http://tauri.localhost/dock.html" | "https://tauri.localhost/dock.html"
    ) || cfg!(debug_assertions) && url == "http://127.0.0.1:5186/dock.html"
}

fn drop_message(args: &ICoreWebView2WebMessageReceivedEventArgs) -> Option<PhysicalPosition<i32>> {
    let mut message = PWSTR::null();
    unsafe { args.TryGetWebMessageAsString(&mut message) }.ok()?;
    let message = shell_string(message)?;
    let (x, y) = message.strip_prefix("buzu-dock-file:")?.split_once(',')?;
    let point = PhysicalPosition::new(x.parse().ok()?, y.parse().ok()?);
    let mut source = PWSTR::null();
    unsafe { args.Source(&mut source) }.ok()?;
    is_dock_document(&shell_string(source)?).then_some(point)
}

fn dropped_path(args: &ICoreWebView2WebMessageReceivedEventArgs) -> Option<PathBuf> {
    let args = args
        .cast::<ICoreWebView2WebMessageReceivedEventArgs2>()
        .ok()?;
    let files = unsafe { args.AdditionalObjects() }.ok()?;
    let mut count = 0;
    unsafe { files.Count(&mut count) }.ok()?;
    if count != 1 {
        return None;
    }
    let file = unsafe { files.GetValueAtIndex(0) }
        .ok()?
        .cast::<ICoreWebView2File>()
        .ok()?;
    let mut path = PWSTR::null();
    unsafe { file.Path(&mut path) }.ok()?;
    // Keep Windows path code units intact when the name is not valid UTF-16.
    let name = (!path.is_null()).then(|| unsafe { std::ffi::OsString::from_wide(path.as_wide()) });
    unsafe { CoTaskMemFree(Some(path.0.cast())) };
    name.map(PathBuf::from)
}

pub(crate) fn watch(
    window: &WebviewWindow,
    on_drop: impl Fn(&WebviewWindow, Option<PathBuf>, PhysicalPosition<i32>) + Send + 'static,
) -> tauri::Result<()> {
    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    window.with_webview(move |platform| {
        let callback = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                if let Some(point) = drop_message(&args) {
                    if let Some(window) = app.get_webview_window(&label) {
                        on_drop(&window, dropped_path(&args), point);
                    }
                }
            }
            Ok(())
        }));
        // The controller releases this handler when the dock WebView closes.
        let registration = unsafe {
            platform
                .controller()
                .CoreWebView2()
                .and_then(|view| view.add_WebMessageReceived(&callback, &mut 0))
        };
        if let Err(error) = registration {
            crate::problem_report::warn("taskbar", format!("file listener: {error}"));
        }
    })
}

fn identity(handler: &IAssocHandler) -> Option<String> {
    let app_id = handler
        .cast::<IObjectWithAppUserModelID>()
        .ok()
        .and_then(|provider| unsafe { provider.GetAppID() }.ok())
        .and_then(shell_string);
    if let Some(id) = app_id.filter(|id| is_packaged_id(id)) {
        return Some(package_key(&id));
    }
    let name = shell_string(unsafe { handler.GetName() }.ok()?)?;
    if is_packaged_id(&name) {
        return Some(package_key(&name));
    }
    let path = Path::new(&name);
    if path.is_absolute()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        return Some(executable_key(path));
    }
    None
}

fn handlers(extension: &str) -> Vec<(String, IAssocHandler)> {
    let extension: Vec<_> = format!(".{extension}")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let Ok(items) =
        (unsafe { SHAssocEnumHandlers(PCWSTR(extension.as_ptr()), ASSOC_FILTER_RECOMMENDED) })
    else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for _ in 0..96 {
        let mut item = None;
        if unsafe { items.Next(std::slice::from_mut(&mut item), None) }.is_err() {
            break;
        }
        let Some(handler) = item else {
            break;
        };
        if let Some(key) = identity(&handler) {
            result.push((key, handler));
        }
    }
    result
}

pub(crate) fn compatible(extension: &str) -> Vec<String> {
    if !supported(extension) {
        return Vec::new();
    }
    let Some(_com) = Apartment::enter() else {
        return Vec::new();
    };
    let mut keys: Vec<_> = handlers(extension)
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

pub(crate) fn open(
    path: &Path,
    app_key: &str,
    allowed: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    require_fixed_drive(path)?;
    let extension = file_type(path).ok_or("This file type cannot be opened from the dock")?;
    let checked = fs::canonicalize(path).map_err(|_| "Windows couldn't find the dropped file")?;
    require_fixed_drive(&checked)?;
    if file_type(&checked).as_deref() != Some(extension.as_str()) || !checked.is_file() {
        return Err("Drag a single local document, image, or media file".into());
    }
    let _com = Apartment::enter().ok_or("Windows couldn't initialize its file launcher")?;
    let (_, handler) = handlers(&extension)
        .into_iter()
        .find(|(key, _)| key == app_key)
        .ok_or_else(|| format!("Windows hasn't registered this app to open .{extension} files"))?;
    // Shell parsing expects a DOS path, while canonicalize adds the verbatim prefix.
    let name: Vec<_> = checked.as_os_str().encode_wide().collect();
    let prefix = [b'\\' as u16, b'\\' as u16, b'?' as u16, b'\\' as u16];
    let name: Vec<_> = name
        .strip_prefix(&prefix)
        .unwrap_or(&name)
        .iter()
        .copied()
        .chain(Some(0))
        .collect();
    let selection: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None) }
        .map_err(|_| "Windows couldn't prepare the dropped file")?;
    let data: IDataObject = unsafe { selection.BindToHandler(None, &BHID_DataObject) }
        .map_err(|_| "Windows couldn't prepare the file selection")?;
    allowed()?;
    unsafe { handler.Invoke(&data) }
        .map_err(|_| "Windows couldn't open the dropped file in this app".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_messages_are_limited_to_the_dock_document() {
        assert!(is_dock_document("http://tauri.localhost/dock.html"));
        assert!(!is_dock_document("http://tauri.localhost/dashboard.html"));
        assert!(!is_dock_document("https://example.com/dock.html"));
        assert!(!is_dock_document(
            "http://tauri.localhost/dock.html?source=other"
        ));
    }

    #[test]
    fn file_drops_accept_data_files_on_absolute_paths() {
        for (path, extension) in [
            (r"C:\Test\Image.PNG", "png"),
            (r"C:\Test\Notes.txt", "txt"),
            (r"C:\Test\Report.pdf", "pdf"),
        ] {
            assert_eq!(file_type(Path::new(path)).as_deref(), Some(extension));
        }
        for path in [
            r"relative.png",
            r"C:\Test\Image.png.exe",
            r"C:\Test\launch.lnk",
            r"C:\Test\Folder",
        ] {
            assert_eq!(file_type(Path::new(path)), None);
        }
    }
}
