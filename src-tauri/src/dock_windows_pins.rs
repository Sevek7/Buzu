//! Read Explorer's pinned items without changing the Windows taskbar.
use crate::{computer, start_apps, windows_tools};
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use windows::{
    core::Interface,
    Win32::{
        Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
        System::Com::CoTaskMemFree,
        UI::Shell::{
            FOLDERID_UserPinned, FOLDERID_Windows, PropertiesSystem::IPropertyStore,
            SHGetNameFromIDList, SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY,
        },
    },
};
use windows_sys::{
    w,
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY},
    },
};

const MAX_BYTES: u32 = 1024 * 1024;
const MAX_PINS: usize = 128;

pub(super) enum Pin {
    App(String),
    Shortcut(Shortcut),
}

#[derive(Clone)]
pub(super) struct Shortcut {
    pub file: PathBuf,
    pub name: String,
    pub app_id: Option<String>,
    pub executable: Option<PathBuf>,
    pub direct: bool,
}

impl Shortcut {
    pub fn shell_executable(&self) -> Option<PathBuf> {
        // The built-in File Explorer pin targets a Shell item rather than an executable.
        if self.direct
            && self.executable.is_none()
            && self
                .app_id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case("Microsoft.Windows.Explorer"))
        {
            return Some(start_apps::known_folder(&FOLDERID_Windows)?.join("explorer.exe"));
        }
        None
    }

    pub fn is_divider(&self) -> bool {
        self.direct
            && self
                .file
                .file_stem()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.trim().is_empty())
            && self.executable.as_deref().is_some_and(|path| {
                let Some(folder) = path.parent() else {
                    return false;
                };
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                    && path
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| {
                            !name.is_empty() && name.bytes().all(|byte| byte == b'_')
                        })
                    && folder
                        .file_name()
                        .is_some_and(|name| name.eq_ignore_ascii_case("Shortcuts"))
                    && folder
                        .parent()
                        .and_then(Path::file_name)
                        .is_some_and(|name| name.eq_ignore_ascii_case("TaskSeparator11"))
            })
    }

    pub fn open(&self) -> Result<(), String> {
        let _apartment = start_apps::Apartment::enter()
            .ok_or("Windows couldn't initialize its shortcut launcher")?;
        let folder = pinned_folder().ok_or("The Windows pins folder is unavailable")?;
        let file = local_shortcut(&folder, &self.file)
            .ok_or("This Windows shortcut is no longer available")?;
        windows_tools::shell_open(file.as_os_str())
            .then_some(())
            .ok_or_else(|| "Windows couldn't open the pinned shortcut".into())
    }
}

fn pinned_folder() -> Option<PathBuf> {
    fs::canonicalize(start_apps::known_folder(&FOLDERID_UserPinned)?).ok()
}

fn local_shortcut(folder: &Path, path: &Path) -> Option<PathBuf> {
    if !path.extension()?.eq_ignore_ascii_case("lnk") {
        return None;
    }
    computer::require_fixed_drive(path).ok()?;
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return None;
    }
    let file = fs::canonicalize(path).ok()?;
    (file.starts_with(folder.join("TaskBar"))
        || file.starts_with(folder.join("ImplicitAppShortcuts")))
    .then_some(file)
}

fn favorites() -> Result<Vec<u8>, &'static str> {
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband");
    let name = w!("Favorites");
    let mut size = 0;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_BINARY,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS || size == 0 || size > MAX_BYTES {
        return Err("Windows couldn't read the pinned apps list.");
    }
    let mut data = vec![0; size as usize];
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_BINARY,
            std::ptr::null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return Err("Windows couldn't read the pinned apps list.");
    }
    data.truncate(size as usize);
    Ok(data)
}

fn valid_item_list(mut data: &[u8]) -> bool {
    while let Some(size) = data
        .first_chunk::<2>()
        .map(|bytes| u16::from_le_bytes(*bytes) as usize)
    {
        if size == 0 {
            return data.len() == 2;
        }
        if size < 2 || size > data.len() {
            return false;
        }
        data = &data[size..];
    }
    false
}

fn ordered_items(mut data: &[u8]) -> Option<Vec<Option<&[u8]>>> {
    let mut items = Vec::new();
    // Explorer writes a category byte and length before each item list and 0xff at the end.
    while data != [0xff] {
        if items.len() >= MAX_PINS {
            return None;
        }
        let (&category, rest) = data.split_first()?;
        let (size, rest) = rest.split_first_chunk::<4>()?;
        let (item, tail) = rest.split_at_checked(u32::from_le_bytes(*size) as usize)?;
        items.push((category == 0 && valid_item_list(item)).then_some(item));
        data = tail;
    }
    Some(items)
}

fn item_name(item: &[u8], kind: SIGDN) -> Option<String> {
    // Win32 receives an aligned, validated list, independent of registry record alignment.
    let mut words = vec![0u32; item.len().div_ceil(4)];
    unsafe { std::ptr::copy_nonoverlapping(item.as_ptr(), words.as_mut_ptr().cast(), item.len()) };
    let name = unsafe { SHGetNameFromIDList(words.as_ptr().cast(), kind) }.ok()?;
    let value = unsafe { name.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(name.0.cast())) };
    value
}

pub(super) fn read() -> Result<Vec<Option<Pin>>, &'static str> {
    let _apartment = start_apps::Apartment::enter()
        .ok_or("Windows couldn't initialize its pinned apps reader.")?;
    let folder = pinned_folder();
    let data = favorites()?;
    let items = ordered_items(&data).ok_or("This Windows pinned apps format is unsupported.")?;
    Ok(items
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            let item = item?;
            let identifier = item_name(item, SIGDN_DESKTOPABSOLUTEPARSING)?;
            if start_apps::is_packaged_id(&identifier) {
                return Some(Pin::App(identifier));
            }
            let file = local_shortcut(folder.as_deref()?, Path::new(&identifier))?;
            let link = start_apps::load_link(&file)?;
            let executable = start_apps::shortcut_executable(&link);
            let app_id = link
                .cast::<IPropertyStore>()
                .ok()
                .as_ref()
                .and_then(start_apps::declared_app_id);
            let mut arguments = vec![0u16; 32768];
            let direct = unsafe { link.GetArguments(&mut arguments) }.is_ok() && arguments[0] == 0;
            let name = item_name(item, SIGDN_NORMALDISPLAY)
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| format!("Windows shortcut {}", index + 1));
            Some(Pin::Shortcut(Shortcut {
                file,
                name,
                app_id,
                executable,
                direct,
            }))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_task_separator_pins_without_matching_regular_shortcuts() {
        let mut shortcut = Shortcut {
            file: PathBuf::from("\u{a0}\u{a0}.lnk"),
            name: "Windows shortcut 11".into(),
            app_id: None,
            executable: Some(PathBuf::from(
                r"C:\Documents\TaskSeparator11\Shortcuts\__.exe",
            )),
            direct: true,
        };
        assert!(shortcut.is_divider());
        shortcut.file = PathBuf::from("Editor.lnk");
        assert!(!shortcut.is_divider());
        shortcut.file = PathBuf::from("\u{a0}.lnk");
        shortcut.executable = Some(PathBuf::from(r"C:\Documents\OtherApp\Shortcuts\__.exe"));
        assert!(!shortcut.is_divider());
    }

    #[test]
    fn preserves_records_and_rejects_truncated_lists() {
        let data = [0, 5, 0, 0, 0, 3, 0, 8, 0, 0, 1, 2, 0, 0, 0, 0, 0, 0xff];
        assert_eq!(ordered_items(&data).unwrap(), [Some(&data[5..10]), None]);
        assert!(ordered_items(&data[..data.len() - 1]).is_none());
        assert!(ordered_items(&[0, 255, 255, 255, 255]).is_none());
        assert!(!valid_item_list(&[1, 0, 0, 0]));
    }
}
