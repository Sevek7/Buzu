//! Owns Buzu's optional per-user Windows sign-in entry.
//!
//! The user's choice is remembered in a small marker file beside the taskbar
//! recovery journal, so a Run value removed by an uninstaller or left pointing
//! at a deleted build can be restored on the next launch.
use serde::Serialize;
use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, ERROR_UNSUPPORTED_TYPE},
        System::Registry::{
            RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY, HKEY_CURRENT_USER,
            HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_SZ,
        },
    },
};

const RUN: *const u16 = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: *const u16 = w!("app.buzu.companion");
const MAX_COMMAND: usize = 260;
const MAX_READ: usize = 2048;
const MARKER: &str = "start-with-windows";
/// The installer's uninstall entry (NSIS, per-user or per-machine).
const UNINSTALL: *const u16 = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Buzu");
const EXE: &str = "buzu-desktop.exe";

/// What the Settings page shows for the startup toggle.
#[derive(Serialize)]
pub(crate) struct Status {
    enabled: bool,
    /// The executable Windows starts at sign-in, when an entry exists.
    path: Option<String>,
    /// Whether that executable is this running copy of Buzu.
    current: bool,
    /// The installed Buzu, which sign-in starts (a test copy never takes over).
    installed: Option<String>,
}

/// Executable named by a Run value: the quoted path, or the first token.
fn command_path(value: &str) -> Option<&str> {
    let value = value.trim();
    let path = match value.strip_prefix('"') {
        Some(rest) => &rest[..rest.find('"')?],
        None => value.split_whitespace().next()?,
    };
    (!path.is_empty()).then_some(path)
}

/// The setting is on when Windows would actually start an existing Buzu.
fn is_enabled(target_exists: Option<bool>) -> bool {
    target_exists == Some(true)
}

/// Repair only restores an entry the user asked for that no longer works.
fn needs_repair(marker: bool, target_exists: Option<bool>) -> bool {
    marker && !is_enabled(target_exists)
}

/// Reads a string value from the registry.
fn read_string(root: HKEY, key: *const u16, name: *const u16) -> Option<String> {
    let mut value = vec![0u16; MAX_READ];
    let mut size = (value.len() * 2) as u32;
    let result = unsafe {
        RegGetValueW(
            root,
            key,
            name,
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (result == ERROR_SUCCESS).then(|| {
        let text = &value[..size as usize / 2];
        let text = text.split(|&c| c == 0).next().unwrap_or_default();
        OsString::from_wide(text).to_string_lossy().into_owned()
    })
}

/// The installer's Buzu: InstallLocation from its uninstall entry, when the
/// executable is really there.
fn installed_exe() -> Option<PathBuf> {
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .find_map(|root| {
            let folder = read_string(root, UNINSTALL, w!("InstallLocation"))?;
            let exe = PathBuf::from(folder.trim().trim_matches('"')).join(EXE);
            exe.is_file().then_some(exe)
        })
}

/// What sign-in should start: the installed Buzu when there is one, so a test
/// or development copy never takes over; otherwise this copy.
fn startup_target(current: &Path, installed: Option<&Path>) -> PathBuf {
    installed.unwrap_or(current).to_path_buf()
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase()
}

fn read_entry() -> Result<Option<PathBuf>, String> {
    let mut value = vec![0u16; MAX_READ];
    let mut size = (value.len() * 2) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        )
    };
    match result {
        ERROR_SUCCESS => {
            let text = &value[..size as usize / 2];
            let text = text.split(|&c| c == 0).next().unwrap_or_default();
            let text = OsString::from_wide(text).to_string_lossy().into_owned();
            Ok(command_path(&text).map(PathBuf::from))
        }
        ERROR_FILE_NOT_FOUND | ERROR_UNSUPPORTED_TYPE => Ok(None),
        _ => Err("Windows couldn't read Buzu's startup setting.".into()),
    }
}

fn register(exe: &Path) -> Result<(), String> {
    let quote = u16::from(b'"');
    let command: Vec<u16> = std::iter::once(quote)
        .chain(exe.as_os_str().encode_wide())
        .chain([quote, 0])
        .collect();
    if command.len() > MAX_COMMAND + 1 {
        return Err("Move Buzu to a shorter path before enabling startup.".into());
    }
    let result = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            REG_SZ,
            command.as_ptr().cast(),
            std::mem::size_of_val(command.as_slice()) as u32,
        )
    };
    if result != ERROR_SUCCESS {
        return Err("Windows couldn't enable Buzu at startup.".into());
    }
    Ok(())
}

fn marker() -> Option<PathBuf> {
    crate::taskbar_trial::data_file(MARKER)
}

fn write_marker() -> Result<(), String> {
    let path = marker().ok_or("Windows couldn't locate Buzu's local data folder.")?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|_| "Buzu couldn't remember the startup choice.")?;
    }
    std::fs::write(&path, b"1").map_err(|_| "Buzu couldn't remember the startup choice.".into())
}

fn clear_marker() -> Result<(), String> {
    match marker().map(std::fs::remove_file) {
        Some(Err(error)) if error.kind() != std::io::ErrorKind::NotFound => {
            Err("Buzu couldn't forget the startup choice.".into())
        }
        _ => Ok(()),
    }
}

pub(crate) fn configure(enabled: Option<bool>) -> Result<Status, String> {
    let exe = std::env::current_exe().map_err(|_| "Windows couldn't locate Buzu.")?;
    let installed = installed_exe();
    let mut entry = read_entry()?;
    match enabled {
        Some(true) => {
            let target = startup_target(&exe, installed.as_deref());
            if !entry
                .as_deref()
                .is_some_and(|path| same_path(path, &target))
            {
                register(&target)?;
                entry = Some(target);
            }
            write_marker()?;
        }
        Some(false) => {
            let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) };
            if !matches!(result, ERROR_SUCCESS | ERROR_FILE_NOT_FOUND) {
                return Err("Windows couldn't disable Buzu at startup.".into());
            }
            entry = None;
            clear_marker()?;
        }
        None => {}
    }
    let exists = entry.as_deref().map(Path::is_file);
    Ok(Status {
        enabled: is_enabled(exists),
        current: entry.as_deref().is_some_and(|path| same_path(path, &exe)),
        path: entry.map(|path| path.to_string_lossy().into_owned()),
        installed: installed.map(|path| path.to_string_lossy().into_owned()),
    })
}

/// Restores a remembered sign-in entry that is missing or points at a deleted
/// build, or that a test copy left pointing away from the installed Buzu.
/// Only ever writes the installed Buzu's path. Never creates one the user
/// didn't ask for.
pub(crate) fn repair() {
    let Some(marker) = marker() else { return };
    let entry = match read_entry() {
        Ok(entry) => entry,
        Err(error) => return crate::problem_report::warn("startup", &error),
    };
    let Some(installed) = installed_exe() else {
        return;
    };
    let elsewhere = entry
        .as_deref()
        .is_some_and(|path| !same_path(path, &installed));
    if !marker.is_file() || !(needs_repair(true, entry.as_deref().map(Path::is_file)) || elsewhere)
    {
        return;
    }
    let result = register(&installed);
    if let Err(error) = result {
        crate::problem_report::warn("startup", &error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_quoted_and_bare_commands() {
        assert_eq!(
            command_path(r#""C:\Buzu App\Buzu.exe""#),
            Some(r"C:\Buzu App\Buzu.exe")
        );
        assert_eq!(
            command_path(r#""C:\Buzu\Buzu.exe" --tray"#),
            Some(r"C:\Buzu\Buzu.exe")
        );
        assert_eq!(
            command_path(r"C:\Buzu\Buzu.exe --tray"),
            Some(r"C:\Buzu\Buzu.exe")
        );
        assert_eq!(command_path("  "), None);
        assert_eq!(command_path(r#""""#), None);
        assert_eq!(command_path(r#""C:\unterminated"#), None);
    }

    #[test]
    fn enabled_only_for_an_existing_target() {
        assert!(is_enabled(Some(true)));
        assert!(!is_enabled(Some(false)));
        assert!(!is_enabled(None));
    }

    #[test]
    fn repairs_only_a_remembered_broken_entry() {
        assert!(needs_repair(true, None));
        assert!(needs_repair(true, Some(false)));
        assert!(!needs_repair(true, Some(true)));
        assert!(!needs_repair(false, None));
        assert!(!needs_repair(false, Some(false)));
        assert!(!needs_repair(false, Some(true)));
    }

    #[test]
    fn sign_in_starts_the_installed_copy() {
        let dev = Path::new(r"D:\dev\buzu-desktop.exe");
        let installed = Path::new(r"C:\Users\me\AppData\Local\Buzu\buzu-desktop.exe");
        assert_eq!(startup_target(dev, Some(installed)), installed);
        assert_eq!(startup_target(dev, None), dev);
    }

    #[test]
    fn compares_paths_without_case() {
        assert!(same_path(
            Path::new(r"C:\Buzu\Buzu.exe"),
            Path::new(r"c:\buzu\BUZU.EXE")
        ));
        assert!(!same_path(
            Path::new(r"C:\Buzu\Buzu.exe"),
            Path::new(r"D:\Buzu\Buzu.exe")
        ));
    }
}
