//! Native Save/Open dialogs for files the user exports from or restores into
//! Buzu Settings (settings backups, problem reports). The renderer never sends
//! a path: Windows' own dialog chooses it, one dialog at a time.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Manager, WebviewWindow};

/// Largest settings backup Buzu writes or reads (recipes and lists included).
pub(crate) const MAX_BACKUP_BYTES: usize = 512 * 1024;
const BACKUP_EXTENSION: &str = ".buzu-settings.json";

static DIALOG_OPEN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
pub(crate) enum Folder {
    Documents,
    Desktop,
}

pub(crate) struct Dialog {
    pub title: &'static str,
    /// Windows filter pairs, e.g. "Zip files (*.zip)\0*.zip\0".
    pub filter: &'static str,
    /// Extension without the dot that Windows appends when the user omits it.
    pub extension: &'static str,
    pub file_name: String,
    pub folder: Folder,
}

/// Only the Settings window can open these dialogs.
pub(crate) fn dashboard(window: &WebviewWindow) -> Result<(), String> {
    crate::settings_window(window)?;
    if window.label() != "dashboard" {
        return Err("Open Buzu Settings first".into());
    }
    Ok(())
}

/// A file name Windows accepts, from letters, digits, spaces and . _ - only.
pub(crate) fn safe_file_name(name: &str, fallback: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '_' | '-'))
        .take(96)
        .collect();
    let clean = clean.trim().trim_matches('.').trim();
    if clean.is_empty() {
        fallback.into()
    } else {
        clean.into()
    }
}

struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        DIALOG_OPEN.store(false, Ordering::Release);
    }
}

/// Shows the Save (or Open) dialog on the main thread and returns the chosen path.
pub(crate) async fn choose(
    window: &WebviewWindow,
    dialog: Dialog,
    save: bool,
) -> Result<Option<PathBuf>, String> {
    if DIALOG_OPEN.swap(true, Ordering::AcqRel) {
        return Err("A file dialog is already open".into());
    }
    let _guard = Guard;
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|_| "Buzu Settings is unavailable")?.0 as isize;
    #[cfg(not(windows))]
    let owner = 0isize;
    let (send, receive) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            let _ = send.send(show(owner, &dialog, save));
        })
        .map_err(|_| "Windows could not open the file dialog")?;
    receive
        .await
        .map_err(|_| "The file dialog was closed".to_string())?
}

#[cfg(windows)]
fn show(owner: isize, dialog: &Dialog, save: bool) -> Result<Option<PathBuf>, String> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let filter: Vec<u16> = format!("{}\0", dialog.filter).encode_utf16().collect();
    let title = wide(dialog.title);
    let extension = wide(dialog.extension);
    let folder = crate::start_apps::known_folder(match dialog.folder {
        Folder::Documents => &FOLDERID_Documents,
        Folder::Desktop => &FOLDERID_Desktop,
    })
    .map(|path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<u16>>()
    });
    let mut buffer = [0u16; 1024];
    if save {
        for (slot, ch) in buffer
            .iter_mut()
            .zip(dialog.file_name.encode_utf16().take(250))
        {
            *slot = ch;
        }
    }
    let mut settings = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrTitle: title.as_ptr(),
        lpstrDefExt: extension.as_ptr(),
        lpstrInitialDir: folder.as_ref().map_or(std::ptr::null(), |f| f.as_ptr()),
        Flags: OFN_PATHMUSTEXIST
            | OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT
            | OFN_NODEREFERENCELINKS
            | if save {
                OFN_OVERWRITEPROMPT | OFN_NOREADONLYRETURN
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let shown = unsafe {
        if save {
            GetSaveFileNameW(&mut settings)
        } else {
            GetOpenFileNameW(&mut settings)
        }
    };
    if shown == 0 {
        return if unsafe { CommDlgExtendedError() } == 0 {
            Ok(None)
        } else {
            Err("Windows could not open the file dialog".into())
        };
    }
    let length = buffer
        .iter()
        .position(|&ch| ch == 0)
        .unwrap_or(buffer.len());
    Ok(Some(PathBuf::from(std::ffi::OsString::from_wide(
        &buffer[..length],
    ))))
}
#[cfg(not(windows))]
fn show(_: isize, _: &Dialog, _: bool) -> Result<Option<PathBuf>, String> {
    Err("File dialogs are available on Windows".into())
}

/// Writes through a temporary sibling, then replaces the chosen file.
pub(crate) fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path
        .file_name()
        .ok_or("Choose a file name")?
        .to_string_lossy()
        .into_owned();
    let temp = path.with_file_name(format!(".{name}.buzu-tmp"));
    let result = fs::write(&temp, bytes).and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|_| "Buzu couldn't save the file there. Choose another folder.".into())
}

pub(crate) fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn not_private(window: &WebviewWindow) -> Result<(), String> {
    if crate::snapshot(window.app_handle())
        .settings
        .companion
        .privacy
    {
        return Err("Turn Privacy Shield off to back up or restore settings".into());
    }
    Ok(())
}

/// A settings backup must be a Buzu settings package of bounded size.
fn check_backup(contents: &str) -> Result<(), String> {
    if contents.len() > MAX_BACKUP_BYTES {
        return Err("This settings file is larger than 512 KB".into());
    }
    let value: serde_json::Value =
        serde_json::from_str(contents).map_err(|_| "This file is not a Buzu settings backup")?;
    if value.get("format").and_then(|f| f.as_str()) != Some("buzu-settings") {
        return Err("This file is not a Buzu settings backup".into());
    }
    Ok(())
}

/// Saves the settings package the dashboard built; returns the file name.
#[tauri::command]
pub(crate) async fn settings_backup_save(
    window: WebviewWindow,
    contents: String,
    suggested: String,
) -> Result<Option<String>, String> {
    dashboard(&window)?;
    not_private(&window)?;
    check_backup(&contents)?;
    let mut file_name = safe_file_name(&suggested, "Buzu settings");
    if !file_name.to_ascii_lowercase().ends_with(BACKUP_EXTENSION) {
        file_name = format!("{}{BACKUP_EXTENSION}", file_name.trim_end_matches(".json"));
    }
    let dialog = Dialog {
        title: "Back up Buzu settings",
        filter: "Buzu settings (*.buzu-settings.json)\0*.buzu-settings.json\0",
        extension: "buzu-settings.json",
        file_name,
        folder: Folder::Documents,
    };
    let Some(path) = choose(&window, dialog, true).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        write_file(&path, contents.as_bytes()).map(|_| Some(display_name(&path)))
    })
    .await
    .map_err(|_| "Buzu couldn't save the file".to_string())?
}

/// Reads a settings package the user picks; the dashboard previews it before
/// anything is applied.
#[tauri::command]
pub(crate) async fn settings_backup_open(window: WebviewWindow) -> Result<Option<String>, String> {
    dashboard(&window)?;
    not_private(&window)?;
    let dialog = Dialog {
        title: "Restore Buzu settings",
        filter: "Buzu settings (*.buzu-settings.json;*.json)\0*.buzu-settings.json;*.json\0",
        extension: "json",
        file_name: String::new(),
        folder: Folder::Documents,
    };
    let Some(path) = choose(&window, dialog, false).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let size = fs::metadata(&path)
            .map_err(|_| "Buzu couldn't open that file".to_string())?
            .len();
        if size > MAX_BACKUP_BYTES as u64 {
            return Err("This settings file is larger than 512 KB".to_string());
        }
        let text =
            fs::read_to_string(&path).map_err(|_| "That file isn't readable text".to_string())?;
        check_backup(text.trim_start_matches('\u{feff}'))?;
        Ok(Some(text.trim_start_matches('\u{feff}').to_string()))
    })
    .await
    .map_err(|_| "Buzu couldn't open that file".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_names_are_reduced_to_safe_characters() {
        assert_eq!(
            safe_file_name("Buzu settings 2026-12-08", "x"),
            "Buzu settings 2026-12-08"
        );
        assert_eq!(safe_file_name("..\\..\\evil:name?", "x"), "evilname");
        assert_eq!(safe_file_name("...", "fallback"), "fallback");
    }
    #[test]
    fn only_bounded_buzu_packages_are_accepted() {
        assert!(check_backup(r#"{"format":"buzu-settings","version":2}"#).is_ok());
        assert!(check_backup(r#"{"format":"other"}"#).is_err());
        assert!(check_backup("not json").is_err());
        let big = format!(
            r#"{{"format":"buzu-settings","x":"{}"}}"#,
            "a".repeat(MAX_BACKUP_BYTES)
        );
        assert!(check_backup(&big).is_err());
    }
}
