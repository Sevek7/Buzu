//! Read Windows' recent destinations on demand using their registered AppUserModelID.
use crate::{
    dock_file_drop,
    dock_system::visible_dock,
    windows_dock::{self, IconRequest},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
};
use tauri::{Manager, WebviewWindow};
use windows::{
    core::HSTRING,
    Win32::{
        System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER},
        UI::Shell::{
            ApplicationDocumentLists, Common::IObjectArray, IApplicationDocumentLists, IShellItem,
            IShellLinkW, ADLT_RECENT, SIGDN_FILESYSPATH, SLGP_RAWPATH,
        },
    },
};

const MAX_FILES: usize = 6;
const MAX_DESTINATIONS: u32 = 12;

#[derive(Serialize)]
pub(crate) struct RecentFile {
    id: String,
    name: String,
}

fn recent_panel(window: &WebviewWindow) -> Result<(), String> {
    visible_dock(window)?;
    windows_dock::panel_open(window)
        .then_some(())
        .ok_or_else(|| "The app menu is closed".into())
}

fn file_path(items: &IObjectArray, index: u32) -> Option<PathBuf> {
    unsafe {
        if let Ok(item) = items.GetAt::<IShellItem>(index) {
            let path = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            if path.is_null() {
                return None;
            }
            let file = OsString::from_wide(path.as_wide());
            CoTaskMemFree(Some(path.0.cast()));
            return Some(PathBuf::from(file));
        }
        let link: IShellLinkW = items.GetAt(index).ok()?;
        let mut path = vec![0u16; 32768];
        // Only the data-file path is used. Windows resolves the selected app's
        // file association independently when the user clicks the row.
        link.GetPath(&mut path, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        let end = path.iter().position(|&unit| unit == 0)?;
        Some(PathBuf::from(OsString::from_wide(&path[..end])))
    }
}

fn recent_paths(app_id: &str) -> Option<Vec<(RecentFile, PathBuf)>> {
    let items = unsafe {
        let list: IApplicationDocumentLists =
            CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER).ok()?;
        list.SetAppID(&HSTRING::from(app_id)).ok()?;
        list.GetList::<IObjectArray>(ADLT_RECENT, MAX_DESTINATIONS)
            .ok()?
    };
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    for index in 0..unsafe { items.GetCount() }.ok()?.min(MAX_DESTINATIONS) {
        let Some(path) =
            file_path(&items, index).filter(|path| dock_file_drop::file_type(path).is_some())
        else {
            continue;
        };
        if crate::computer::require_fixed_drive(&path).is_err() {
            continue;
        }
        let Some(name) = path.file_name() else {
            continue;
        };
        let mut hash = Sha256::new();
        hash.update(app_id.as_bytes());
        hash.update([0]);
        for unit in path.as_os_str().encode_wide() {
            hash.update(unit.to_le_bytes());
        }
        let id = format!("{:x}", hash.finalize());
        if seen.insert(id.clone()) {
            files.push((
                RecentFile {
                    id,
                    name: name.to_string_lossy().into_owned(),
                },
                path,
            ));
        }
        if files.len() == MAX_FILES {
            break;
        }
    }
    Some(files)
}

#[tauri::command]
pub(crate) async fn dock_recent_files(
    window: WebviewWindow,
    target: IconRequest,
    select: Option<String>,
) -> Result<Vec<RecentFile>, String> {
    recent_panel(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _apartment =
            crate::start_apps::Apartment::enter().ok_or("Windows recent files are unavailable")?;
        recent_panel(&window)?;
        let (identities, app_key) = windows_dock::recent_identity(window.app_handle(), &target)
            .ok_or("This app is no longer available")?;
        let files = identities
            .iter()
            .take(3)
            .filter_map(|id| recent_paths(id))
            .find(|rows| !rows.is_empty())
            .unwrap_or_default();
        if let Some(id) = select {
            let (_, path) = files
                .iter()
                .find(|(file, _)| file.id == id)
                .ok_or("This file is no longer in the app’s recent list")?;
            dock_file_drop::open(path, &app_key, || recent_panel(&window))?;
            return Ok(Vec::new());
        }
        recent_panel(&window)?;
        Ok(files.into_iter().map(|(file, _)| file).collect())
    })
    .await
    .map_err(|_| "Windows recent files are unavailable")?
}
