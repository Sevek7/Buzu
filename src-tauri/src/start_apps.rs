//! Read local Start menu links on demand. Only their argument-free executable targets can run.
use crate::{computer, registered_apps::version};
use std::{
    ffi::OsString,
    fs,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows::{
    core::{Interface, BSTR, GUID, PCWSTR},
    Win32::{
        Storage::{
            EnhancedStorage::PKEY_AppUserModel_ID, FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
            CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
            COINIT_DISABLE_OLE1DDE, STGM_READ,
        },
        UI::Shell::{
            ApplicationActivationManager, BHID_EnumItems, FOLDERID_AppsFolder,
            FOLDERID_CommonPrograms, FOLDERID_Programs, IApplicationActivationManager,
            IEnumShellItems, IShellItem, IShellLinkW, PropertiesSystem::IPropertyStore,
            SHGetKnownFolderItem, SHGetKnownFolderPath, ShellLink, AO_NONE, KF_FLAG_DONT_VERIFY,
            SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SLGP_RAWPATH,
        },
    },
};

pub(crate) struct Apartment;
impl Apartment {
    pub(crate) fn enter() -> Option<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
            .ok()
            .ok()?;
        Some(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

#[derive(Clone)]
pub(crate) struct PackagedApp {
    pub(crate) name: String,
    pub(crate) id: String,
}

impl PackagedApp {
    pub(crate) fn open(self) -> Result<(), String> {
        let _apartment =
            Apartment::enter().ok_or("Windows couldn't initialize the app launcher")?;
        let manager: IApplicationActivationManager =
            unsafe { CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER) }
                .map_err(|_| "Windows couldn't create its app launcher")?;
        let id: Vec<u16> = self.id.encode_utf16().chain(Some(0)).collect();
        unsafe { manager.ActivateApplication(PCWSTR(id.as_ptr()), PCWSTR::null(), AO_NONE) }
            .map(|_| ())
            .map_err(|_| "Windows couldn't start the packaged app".into())
    }
}

fn item_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    let pointer = unsafe { item.GetDisplayName(kind) }.ok()?;
    let name = unsafe { pointer.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pointer.0.cast())) };
    name
}

pub(crate) fn is_packaged_id(id: &str) -> bool {
    let Some((family, app)) = id.split_once('!') else {
        return false;
    };
    let Some((package, publisher)) = family.rsplit_once('_') else {
        return false;
    };
    !package.is_empty()
        && publisher.len() == 13
        && !app.is_empty()
        && package
            .bytes()
            .chain(app.bytes())
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'-' | b'_'))
        && publisher.bytes().all(|ch| ch.is_ascii_alphanumeric())
}

pub(crate) fn packaged_apps() -> Vec<PackagedApp> {
    let Some(_apartment) = Apartment::enter() else {
        return Vec::new();
    };
    let Ok(folder): Result<IShellItem, _> =
        (unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DONT_VERIFY, None) })
    else {
        return Vec::new();
    };
    let Ok(items): Result<IEnumShellItems, _> =
        (unsafe { folder.BindToHandler(None, &BHID_EnumItems) })
    else {
        return Vec::new();
    };
    let mut batch: [Option<IShellItem>; 16] = std::array::from_fn(|_| None);
    let mut apps = Vec::new();
    for _ in 0..128 {
        let mut size = 0;
        if unsafe { items.Next(&mut batch, Some(&mut size)) }.is_err() || size == 0 {
            break;
        }
        for item in batch
            .iter_mut()
            .take(size as usize)
            .filter_map(Option::take)
        {
            let Some(id) =
                item_name(&item, SIGDN_PARENTRELATIVEPARSING).filter(|id| is_packaged_id(id))
            else {
                continue;
            };
            if let Some(name) = item_name(&item, SIGDN_NORMALDISPLAY)
                .filter(|name| crate::registered_apps::application(name).is_some())
            {
                apps.push(PackagedApp { name, id });
            }
        }
    }
    apps
}

pub(crate) fn resolve_packaged(name: &str) -> Option<PackagedApp> {
    packaged_apps()
        .into_iter()
        .find(|app| app.name.to_lowercase() == name)
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
enum NameMatch {
    Version(Vec<u32>),
    Exact,
}

fn match_name(request: &str, name: &str) -> Option<NameMatch> {
    let name = name.to_lowercase();
    if name == request {
        return Some(NameMatch::Exact);
    }
    if let Some(base) = name.strip_suffix(" (classic)") {
        if base == request
            || (base.len() >= 5
                && request
                    .strip_suffix(base)
                    .is_some_and(|prefix| prefix.ends_with(' ')))
        {
            return Some(NameMatch::Version(Vec::new()));
        }
    }
    let suffix = name.strip_prefix(request)?.strip_prefix(' ')?;
    version(suffix).map(NameMatch::Version)
}

pub(crate) fn known_folder(id: &GUID) -> Option<PathBuf> {
    let path = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None) }.ok()?;
    let folder = PathBuf::from(OsString::from_wide(unsafe { path.as_wide() }));
    unsafe { CoTaskMemFree(Some(path.0.cast())) };
    computer::require_fixed_drive(&folder).ok()?;
    computer::require_fixed_drive(&fs::canonicalize(&folder).ok()?).ok()?;
    Some(folder)
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Candidate {
    rank: NameMatch,
    user: bool,
    label: String,
    path: PathBuf,
}

fn collect(menu: PathBuf, name: Option<&str>, user: bool, links: &mut Vec<Candidate>) {
    let mut pending = vec![(menu, 0)];
    let mut remaining = 8192;
    while let Some((directory, depth)) = pending.pop() {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            if remaining == 0 {
                return;
            }
            remaining -= 1;
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                continue;
            }
            let path = entry.path();
            if metadata.is_dir() && depth < 5 {
                pending.push((path, depth + 1));
                continue;
            }
            if !metadata.is_file()
                || !path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"))
            {
                continue;
            }
            let Some(label) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            if let Some(rank) = name.map_or(Some(NameMatch::Exact), |name| match_name(name, label))
            {
                links.push(Candidate {
                    rank,
                    user,
                    label: label.into(),
                    path,
                });
            }
        }
    }
}

pub(crate) fn load_link(shortcut: &Path) -> Option<IShellLinkW> {
    let filename: Vec<u16> = shortcut.as_os_str().encode_wide().chain(Some(0)).collect();
    let link: IShellLinkW =
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let file: IPersistFile = link.cast().ok()?;
    unsafe { file.Load(PCWSTR(filename.as_ptr()), STGM_READ) }.ok()?;
    Some(link)
}

pub(crate) fn declared_app_id(properties: &IPropertyStore) -> Option<String> {
    let value = unsafe { properties.GetValue(&PKEY_AppUserModel_ID) }.ok()?;
    let id = BSTR::try_from(&value).ok()?.to_string();
    (!id.is_empty()).then_some(id)
}

fn target(link: &IShellLinkW) -> Option<PathBuf> {
    let mut arguments = vec![0u16; 32768];
    unsafe { link.GetArguments(&mut arguments) }.ok()?;
    if arguments[0] != 0 {
        return None;
    }
    shortcut_executable(link)
}

pub(crate) fn shortcut_executable(link: &IShellLinkW) -> Option<PathBuf> {
    let mut path = [0u16; 1024];
    unsafe { link.GetPath(&mut path, null_mut(), SLGP_RAWPATH.0 as u32) }.ok()?;
    let end = path.iter().position(|&unit| unit == 0)?;
    computer::exe(Path::new(&OsString::from_wide(&path[..end]))).ok()
}

fn start_links(name: Option<&str>) -> Vec<Candidate> {
    let mut links = Vec::new();
    for (id, user) in [
        (&FOLDERID_Programs, true),
        (&FOLDERID_CommonPrograms, false),
    ] {
        if let Some(folder) = known_folder(id) {
            collect(folder, name, user, &mut links);
        }
    }
    links.sort_unstable_by(|first, second| second.cmp(first));
    links
}

pub(crate) fn resolve(name: &str) -> Option<(PathBuf, String)> {
    let _apartment = Apartment::enter()?;
    start_links(Some(name))
        .into_iter()
        .find_map(|link| target(&load_link(&link.path)?).map(|path| (path, link.label)))
}

pub(crate) fn desktop_apps() -> Vec<(String, PathBuf)> {
    installed_desktop_apps(|name, path, _| (name, path))
}

pub(crate) fn dock_desktop_apps() -> Vec<(String, PathBuf, Option<String>)> {
    installed_desktop_apps(|name, path, link| {
        let id = link
            .cast::<IPropertyStore>()
            .ok()
            .as_ref()
            .and_then(declared_app_id);
        (name, path, id)
    })
}

fn installed_desktop_apps<T>(entry: impl Fn(String, PathBuf, &IShellLinkW) -> T) -> Vec<T> {
    let Some(_apartment) = Apartment::enter() else {
        return Vec::new();
    };
    start_links(None)
        .into_iter()
        .take(512)
        .filter_map(|candidate| {
            let link = load_link(&candidate.path)?;
            Some(entry(candidate.label, target(&link)?, &link))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_ids_must_be_packaged_application_ids() {
        assert!(is_packaged_id("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"));
        assert!(!is_packaged_id(r"C:\Apps\WhatsApp.exe"));
        assert!(!is_packaged_id("Some_App!App --argument"));
    }

    #[test]
    fn prefers_exact_names_then_highest_numeric_version() {
        let exact = match_name("blender", "Blender");
        let earlier = match_name("blender", "Blender 5.2");
        let later = match_name("blender", "Blender 5.10");
        assert!(exact > later && later > earlier);
        assert_eq!(
            match_name("blender 5.2", "Blender 5.2"),
            Some(NameMatch::Exact)
        );
        assert_eq!(match_name("blender", "Blender Documentation"), None);
        assert_eq!(match_name("blender", "Blender 5.2 Uninstall"), None);
    }
}
