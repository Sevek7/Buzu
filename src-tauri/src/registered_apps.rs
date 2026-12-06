//! Resolve a canonical app name against Windows registrations and Start shortcuts.
use std::path::PathBuf;

pub(crate) struct Application {
    executable: Option<String>,
    pub(crate) start_name: String,
    pub(crate) display_name: String,
}

#[cfg(windows)]
const APP_PATHS: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths";

pub(crate) fn application(name: &str) -> Option<Application> {
    let name = name.trim();
    if !(1..=96).contains(&name.len()) || name.chars().any(char::is_control) {
        return None;
    }
    let normalized = name.to_lowercase();
    let stem = normalized.strip_suffix(".exe").unwrap_or(&normalized);
    if !stem.chars().next().is_some_and(char::is_alphanumeric)
        || !stem.split_whitespace().all(|part| {
            !part.starts_with('-')
                && part.chars().all(|ch| {
                    ch.is_alphanumeric() || matches!(ch, '-' | '_' | '+' | '.' | '(' | ')' | '\'')
                })
        })
        || stem.contains("..")
        || stem.ends_with('.')
    {
        return None;
    }
    let executable = stem
        .bytes()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_'))
        .then(|| format!("{stem}.exe"));
    Some(Application {
        executable,
        start_name: stem.into(),
        display_name: name.into(),
    })
}

pub(crate) fn version(suffix: &str) -> Option<Vec<u32>> {
    let mut parts = Vec::with_capacity(4);
    for token in suffix.split('.') {
        if parts.len() == 4
            || token.is_empty()
            || !token.bytes().all(|digit| digit.is_ascii_digit())
        {
            return None;
        }
        parts.push(token.parse().ok()?);
    }
    Some(parts)
}

#[cfg(windows)]
fn registered_path(executable: &str) -> Option<PathBuf> {
    use std::{
        ffi::OsString,
        os::windows::ffi::OsStringExt,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY,
        RRF_SUBKEY_WOW6464KEY,
    };

    let key: Vec<u16> = format!(r"{APP_PATHS}\{executable}")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for view in [RRF_SUBKEY_WOW6464KEY, RRF_SUBKEY_WOW6432KEY] {
            let mut buffer = [0u16; 1024];
            let mut bytes = std::mem::size_of_val(&buffer) as u32;
            let status = unsafe {
                RegGetValueW(
                    root,
                    key.as_ptr(),
                    null(),
                    RRF_RT_REG_SZ | view,
                    null_mut(),
                    buffer.as_mut_ptr().cast(),
                    &mut bytes,
                )
            };
            if status != 0 {
                continue;
            }
            let end = buffer.iter().position(|&unit| unit == 0)?;
            let file = PathBuf::from(OsString::from_wide(&buffer[..end]));
            if file.is_absolute()
                && file
                    .file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case(executable))
            {
                return Some(file);
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn registered_path(_: &str) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
pub(crate) fn app_paths() -> Vec<(String, PathBuf)> {
    use std::{collections::BTreeSet, ptr};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        KEY_ENUMERATE_SUB_KEYS, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };

    let subkey: Vec<u16> = APP_PATHS.encode_utf16().chain(Some(0)).collect();
    let mut names = BTreeSet::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for view in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
            let mut key = ptr::null_mut();
            if unsafe {
                RegOpenKeyExW(
                    root,
                    subkey.as_ptr(),
                    0,
                    KEY_ENUMERATE_SUB_KEYS | view,
                    &mut key,
                )
            } != 0
            {
                continue;
            }
            let mut buffer = [0u16; 256];
            for index in 0..512 {
                let mut count = buffer.len() as u32;
                if unsafe {
                    RegEnumKeyExW(
                        key,
                        index,
                        buffer.as_mut_ptr(),
                        &mut count,
                        ptr::null(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                    )
                } != 0
                {
                    break;
                }
                let name = String::from_utf16_lossy(&buffer[..count as usize]).to_lowercase();
                if name.ends_with(".exe") {
                    names.insert(name);
                }
            }
            unsafe { RegCloseKey(key) };
        }
    }
    names
        .into_iter()
        .filter_map(|name| {
            let app = application(&name)?;
            let executable = app.executable.as_deref()?;
            let path = crate::computer::exe(&registered_path(executable)?).ok()?;
            path.file_name()?
                .eq_ignore_ascii_case(executable)
                .then_some((app.start_name, path))
        })
        .collect()
}

pub(crate) fn resolve(application: &Application) -> Option<(PathBuf, String)> {
    if let Some(path) = application.executable.as_deref().and_then(|executable| {
        let path = crate::computer::exe(&registered_path(executable)?).ok()?;
        path.file_name()?
            .eq_ignore_ascii_case(executable)
            .then_some(path)
    }) {
        return Some((path, application.display_name.clone()));
    }
    #[cfg(windows)]
    return crate::start_apps::resolve(&application.start_name);
    #[cfg(not(windows))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_canonical_names_and_rejects_commands() {
        assert_eq!(
            application("Snipping Tool").unwrap().start_name,
            "snipping tool"
        );
        assert_eq!(
            application("Chrome.exe").unwrap().executable.as_deref(),
            Some("chrome.exe")
        );
        assert_eq!(
            application("Blender 5.2").unwrap().start_name,
            "blender 5.2"
        );
        for name in [
            "Chrome --incognito",
            "chrome; cmd",
            r"C:\Chrome.exe",
            "../chrome",
            "chrome & exit",
            "cmd\nNotepad",
        ] {
            assert!(application(name).is_none());
        }
    }
}
