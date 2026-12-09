//! User-approved Windows applications and manually saved work sessions.
use crate::chat::{time_ms, write_local};
use crate::computer_catalog::{Catalog, Scope, MAX_AGE};
use crate::context::clean;
use crate::registered_apps;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::watch;

const APPROVALS: usize = 32;
const SESSIONS: usize = 24;

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AppLink {
    pub id: u64,
    pub name: String,
    pub path: String,
}
impl AppLink {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.id == 0 || clean(&self.name, 80).is_err() || clean(&self.path, 1024).is_err() {
            return Err("Choose an approved Windows app".into());
        }
        Ok(())
    }
}
#[derive(Clone, Deserialize, Serialize)]
struct Program {
    app: AppLink,
    aliases: Vec<String>,
    fingerprint: String,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Session {
    pub id: u64,
    pub name: String,
    pub apps: Vec<AppLink>,
    pub chat_id: Option<String>,
    updated_at: u64,
}
#[derive(Clone, Deserialize, Serialize)]
struct Store {
    next_id: u64,
    programs: Vec<Program>,
    sessions: Vec<Session>,
    #[serde(default)]
    administrator_powershell: bool,
    #[serde(default)]
    administrator_revision: u64,
    #[serde(default)]
    direct_app_launch: bool,
    #[serde(default)]
    registered_app_launch: bool,
    #[serde(default)]
    desktop_actions: bool,
    #[serde(default)]
    desktop_action_revision: u64,
    #[serde(default)]
    direct_launch_revision: u64,
}
impl Default for Store {
    fn default() -> Self {
        Self {
            next_id: 1,
            programs: vec![],
            sessions: vec![],
            administrator_powershell: false,
            administrator_revision: 0,
            direct_app_launch: false,
            registered_app_launch: false,
            desktop_actions: false,
            desktop_action_revision: 0,
            direct_launch_revision: 0,
        }
    }
}
impl Store {
    fn fresh() -> Self {
        Self {
            registered_app_launch: true,
            desktop_actions: true,
            ..Self::default()
        }
    }
    fn id(&mut self) -> u64 {
        let value = self.next_id;
        self.next_id += 1;
        value
    }
    fn program(&self, id: u64) -> Option<&Program> {
        self.programs.iter().find(|item| item.app.id == id)
    }
    fn can_open_directly(&self) -> bool {
        self.direct_app_launch || self.registered_app_launch
    }
    fn match_app(&self, name: &str) -> Option<AppLink> {
        let request = alias(name);
        self.programs
            .iter()
            .find(|program| {
                std::iter::once(&program.app.name)
                    .chain(&program.aliases)
                    .any(|name| alias(name) == request)
            })
            .map(|program| program.app.clone())
    }
}

#[derive(Clone, Serialize)]
pub(crate) struct Picker {
    token: u64,
    path: String,
    name: String,
}
struct PendingPick {
    picker: Picker,
    fingerprint: String,
    at: Instant,
}
pub(crate) struct Service {
    file: PathBuf,
    store: Mutex<Store>,
    catalog: Mutex<Option<CachedCatalog>>,
    error: Option<String>,
    pending: Mutex<Option<PendingPick>>,
    next_pick: AtomicU64,
    picker_open: AtomicBool,
}

struct CachedCatalog {
    scope: Scope,
    collected_at: Instant,
    snapshot: Arc<Catalog>,
}

impl Service {
    pub(crate) fn new(file: PathBuf) -> Self {
        let read = || -> Result<Store, String> {
            match fs::metadata(&file) {
                Ok(meta) if meta.len() <= 512_000 => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    // A brand-new install may open installed apps and act on
                    // files (each risky step still asks); saved at once so it
                    // isn't mistaken for a missing file later.
                    if crate::fresh_install() {
                        let store = Store::fresh();
                        let _ = write_local(&file, &store);
                        return Ok(store);
                    }
                    return Ok(Store::default());
                }
                _ => return Err("Cannot open Computer Tools storage".into()),
            }
            let store: Store = serde_json::from_slice(
                &fs::read(&file).map_err(|_| "Cannot read Computer Tools storage")?,
            )
            .map_err(|_| "Computer Tools storage is damaged")?;
            if store.next_id == 0
                || store.next_id > 9_000_000_000
                || store.programs.len() > APPROVALS
                || store.sessions.len() > SESSIONS
                || store.programs.iter().any(|item| {
                    item.app.validate().is_err()
                        || item.fingerprint.len() != 64
                        || item.aliases.len() > 8
                })
                || store.sessions.iter().any(|item| {
                    clean(&item.name, 80).is_err()
                        || item.apps.len() > 8
                        || item.apps.iter().any(|app| app.validate().is_err())
                        || item
                            .chat_id
                            .as_deref()
                            .is_some_and(|id| crate::chat::valid_conversation_id(id).is_err())
                })
            {
                return Err("Computer Tools storage is damaged".into());
            }
            Ok(store)
        };
        let (store, error) = match read() {
            Ok(store) => (store, None),
            Err(error) => (Store::default(), Some(error)),
        };
        Self {
            file,
            store: Mutex::new(store),
            catalog: Mutex::new(None),
            error,
            pending: Mutex::new(None),
            next_pick: AtomicU64::new(1),
            picker_open: AtomicBool::new(false),
        }
    }
    fn write<T>(&self, edit: impl FnOnce(&mut Store) -> Result<T, String>) -> Result<T, String> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        let mut current = self.store.lock().unwrap();
        let mut next = current.clone();
        let value = edit(&mut next)?;
        write_local(&self.file, &next)?;
        *current = next;
        Ok(value)
    }
    pub(crate) fn clear_pick(&self) {
        self.pending.lock().unwrap().take();
    }

    fn catalog_scope(&self) -> Scope {
        let store = self.store.lock().unwrap();
        Scope {
            registered_apps: self.error.is_none() && store.registered_app_launch,
            chat_app_tools: self.error.is_none() && store.can_open_directly(),
            desktop_actions: self.error.is_none() && store.desktop_actions,
            approved: store.programs.iter().map(|item| item.app.clone()).collect(),
        }
    }
}

fn alias(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .replace(['َ', 'ُ', 'ِ', 'ّ', 'ْ', 'ـ'], "")
}
fn access(window: &WebviewWindow, settings: bool) -> Result<(), String> {
    crate::settings_window(window)?;
    if settings && window.label() != "dashboard" {
        return Err("Open Computer Tools in Buzu Settings".into());
    }
    let state = crate::snapshot(window.app_handle());
    if state.settings.companion.privacy || state.suspended {
        return Err("Computer Tools is paused".into());
    }
    Ok(())
}
fn notify(app: &AppHandle) {
    let _ = app.emit("buzu-computer-changed", ());
}

#[cfg(windows)]
fn choose_file(owner: isize) -> Result<Option<PathBuf>, String> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let filter: Vec<u16> = "Windows applications (*.exe)\0*.exe\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "Choose a Windows application for Buzu\0"
        .encode_utf16()
        .collect();
    let mut buffer = [0u16; 2048];
    let mut settings = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT
            | OFN_NODEREFERENCELINKS,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut settings) } == 0 {
        return if unsafe { CommDlgExtendedError() } == 0 {
            Ok(None)
        } else {
            Err("Windows could not open the file chooser".into())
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
fn choose_file(_: isize) -> Result<Option<PathBuf>, String> {
    Err("Opening Windows applications is supported on Windows".into())
}

#[cfg(windows)]
pub(crate) fn require_fixed_drive(path: &Path) -> Result<(), String> {
    use std::path::{Component, Prefix};
    use windows_sys::Win32::{
        Storage::FileSystem::GetDriveTypeW, System::WindowsProgramming::DRIVE_FIXED,
    };
    let letter = match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter,
            _ => return Err("Choose a file on a local fixed drive".into()),
        },
        _ => return Err("Choose a file on a local fixed drive".into()),
    };
    let root = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
    if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED {
        return Err("Choose a file on a local fixed drive".into());
    }
    Ok(())
}

pub(crate) fn exe(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        return Err("Select an installed .exe file".into());
    }
    #[cfg(windows)]
    {
        require_fixed_drive(path)?;
        let checked =
            fs::canonicalize(path).map_err(|_| "The approved application could not be found")?;
        require_fixed_drive(&checked)?;
        if !checked
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        {
            return Err("Select an installed .exe file".into());
        }
        Ok(checked)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Opening Windows applications is supported on Windows".into())
    }
}

pub(crate) fn checked_file(path: &Path) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        options.share_mode(FILE_SHARE_READ);
    }
    let file = options
        .open(path)
        .map_err(|_| "Cannot verify the application file. Finish any update and try again")?;
    let info = file
        .metadata()
        .map_err(|_| "Cannot verify the application file")?;
    if !info.is_file() || info.len() > 512 * 1024 * 1024 {
        return Err("Choose an application file up to 512 MB".into());
    }
    Ok(file)
}
fn fingerprint(file: &mut File, cancelled: impl Fn() -> bool) -> Result<String, String> {
    let mut sha = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut first = true;
    loop {
        if cancelled() {
            return Err("Stopped before opening the application".into());
        }
        let size = file
            .read(&mut buffer)
            .map_err(|_| "Cannot verify the application file")?;
        if first && (size < 2 || &buffer[..2] != b"MZ") {
            return Err("The selected file is not a Windows executable".into());
        }
        if size == 0 {
            break;
        }
        first = false;
        sha.update(&buffer[..size]);
    }
    Ok(format!("{:x}", sha.finalize()))
}
fn display_path(path: &Path) -> Result<String, String> {
    let path = path
        .to_str()
        .ok_or("This application path is not supported")?;
    clean(path.strip_prefix(r"\\?\").unwrap_or(path), 1024)
}

#[tauri::command]
pub(crate) fn computer_state(window: WebviewWindow) -> Result<serde_json::Value, String> {
    access(&window, true)?;
    let service = window.state::<Service>();
    let store = service.store.lock().unwrap();
    Ok(
        serde_json::json!({"programs":store.programs.iter().map(|item| serde_json::json!({"app":item.app,"aliases":item.aliases})).collect::<Vec<_>>(),
        "sessions":store.sessions,"error":service.error,"administratorPowerShell":store.administrator_powershell,
        "directAppLaunch":store.direct_app_launch,"registeredAppLaunch":store.registered_app_launch,"desktopActions":store.desktop_actions}),
    )
}

#[tauri::command]
pub(crate) fn computer_direct_app_launch(
    window: WebviewWindow,
    enabled: bool,
) -> Result<(), String> {
    access(&window, true)?;
    window.state::<Service>().write(|store| {
        if store.direct_app_launch != enabled {
            store.direct_app_launch = enabled;
            store.direct_launch_revision = store.direct_launch_revision.wrapping_add(1);
        }
        Ok(())
    })?;
    refresh_catalog(window.app_handle().clone());
    notify(window.app_handle());
    Ok(())
}

#[tauri::command]
pub(crate) fn computer_registered_app_launch(
    window: WebviewWindow,
    enabled: bool,
) -> Result<(), String> {
    access(&window, true)?;
    window.state::<Service>().write(|store| {
        if store.registered_app_launch != enabled {
            store.registered_app_launch = enabled;
            store.direct_launch_revision = store.direct_launch_revision.wrapping_add(1);
        }
        Ok(())
    })?;
    refresh_catalog(window.app_handle().clone());
    notify(window.app_handle());
    Ok(())
}

#[tauri::command]
pub(crate) fn computer_desktop_actions(window: WebviewWindow, enabled: bool) -> Result<(), String> {
    access(&window, true)?;
    window.state::<Service>().write(|store| {
        if store.desktop_actions != enabled {
            store.desktop_actions = enabled;
            store.desktop_action_revision = store.desktop_action_revision.wrapping_add(1);
        }
        Ok(())
    })?;
    if !enabled {
        crate::desktop_tools::clear_message(window.app_handle());
    }
    refresh_catalog(window.app_handle().clone());
    notify(window.app_handle());
    Ok(())
}

pub(crate) fn desktop_action_revision(app: &AppHandle) -> Option<u64> {
    let service = app.state::<Service>();
    let store = service.store.lock().unwrap();
    (cfg!(windows) && service.error.is_none() && store.desktop_actions)
        .then_some(store.desktop_action_revision)
}

#[tauri::command]
pub(crate) fn computer_admin_powershell(
    window: WebviewWindow,
    enabled: bool,
) -> Result<(), String> {
    access(&window, true)?;
    let app = window.app_handle();
    window.state::<Service>().write(|store| {
        if store.administrator_powershell != enabled {
            store.administrator_powershell = enabled;
            store.administrator_revision = store.administrator_revision.wrapping_add(1);
        }
        Ok(())
    })?;
    if !enabled {
        crate::actions::interrupt_admin(app);
    }
    notify(app);
    Ok(())
}

pub(crate) fn administrator_revision(app: &AppHandle) -> Result<u64, String> {
    let state = crate::snapshot(app);
    if state.settings.companion.privacy || state.suspended {
        return Err("Administrator PowerShell is paused".into());
    }
    let service = app.state::<Service>();
    if let Some(error) = &service.error {
        return Err(error.clone());
    }
    let settings = service.store.lock().unwrap();
    if !settings.administrator_powershell {
        return Err("Enable Administrator PowerShell in Computer Tools first".into());
    }
    Ok(settings.administrator_revision)
}
#[tauri::command]
pub(crate) async fn computer_pick(window: WebviewWindow) -> Result<Option<Picker>, String> {
    access(&window, true)?;
    let service = window.state::<Service>();
    if service.error.is_some() {
        return Err("Computer Tools storage is unavailable".into());
    }
    if service.picker_open.swap(true, Ordering::AcqRel) {
        return Err("The application chooser is already open".into());
    }
    struct PickerGuard<'a>(&'a AtomicBool);
    impl Drop for PickerGuard<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    let _guard = PickerGuard(&service.picker_open);
    service.clear_pick();
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|_| "Buzu Settings is unavailable")?.0 as isize;
    #[cfg(not(windows))]
    let owner = 0;
    let (send, receive) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            let _ = send.send(choose_file(owner));
        })
        .map_err(|_| "Cannot open the application chooser")?;
    let Some(path) = receive
        .await
        .map_err(|_| "The application chooser was closed")??
    else {
        return Ok(None);
    };
    let (path, name, fingerprint) =
        tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
            let checked = exe(&path)?;
            let safe_path = display_path(&checked)?;
            let name = checked
                .file_stem()
                .and_then(|name| name.to_str())
                .and_then(|name| clean(name, 80).ok())
                .unwrap_or_default();
            let hash = fingerprint(&mut checked_file(&checked)?, || false)?;
            Ok((safe_path, name, hash))
        })
        .await
        .map_err(|_| "Cannot verify the selected application")??;
    access(&window, true)?;
    let picker = Picker {
        token: service.next_pick.fetch_add(1, Ordering::Relaxed),
        path,
        name,
    };
    *service.pending.lock().unwrap() = Some(PendingPick {
        picker: picker.clone(),
        fingerprint,
        at: Instant::now(),
    });
    Ok(Some(picker))
}

#[tauri::command]
pub(crate) fn computer_allow(
    window: WebviewWindow,
    token: u64,
    name: String,
    aliases: Vec<String>,
) -> Result<AppLink, String> {
    access(&window, true)?;
    let name = clean(&name, 80)?;
    if aliases.len() > 8 {
        return Err("Enter up to eight app aliases".into());
    }
    let aliases = aliases
        .iter()
        .map(|item| clean(item, 80))
        .collect::<Result<Vec<_>, _>>()?;
    let service = window.state::<Service>();
    let mut pending = service.pending.lock().unwrap();
    let pick = pending
        .as_ref()
        .filter(|pick| pick.picker.token == token && pick.at.elapsed() < Duration::from_secs(600))
        .ok_or("Choose the application file again")?;
    let result = service.write(|store| {
        if store.programs.len() >= APPROVALS {
            return Err("Remove an approved app first".into());
        }
        if store.programs.iter().any(|item| {
            item.app.path.eq_ignore_ascii_case(&pick.picker.path)
                || std::iter::once(&item.app.name)
                    .chain(&item.aliases)
                    .any(|existing| {
                        std::iter::once(&name)
                            .chain(&aliases)
                            .any(|candidate| alias(existing) == alias(candidate))
                    })
        }) {
            return Err(
                "This file or name is already approved. Remove that approval before replacing it"
                    .into(),
            );
        }
        let app = AppLink {
            id: store.id(),
            name,
            path: pick.picker.path.clone(),
        };
        store.programs.push(Program {
            app: app.clone(),
            aliases,
            fingerprint: pick.fingerprint.clone(),
        });
        Ok(app)
    })?;
    pending.take();
    drop(pending);
    refresh_catalog(window.app_handle().clone());
    notify(window.app_handle());
    Ok(result)
}

#[tauri::command]
pub(crate) fn computer_revoke(window: WebviewWindow, id: u64) -> Result<(), String> {
    access(&window, true)?;
    window.state::<Service>().write(|store| {
        store.programs.retain(|program| program.app.id != id);
        Ok(())
    })?;
    refresh_catalog(window.app_handle().clone());
    notify(window.app_handle());
    Ok(())
}

enum InstalledApp {
    Executable(PathBuf),
    #[cfg(windows)]
    Packaged(crate::start_apps::PackagedApp),
}

pub(crate) const APP_NOT_FOUND: &str = "Windows did not find the app";

pub(crate) fn chat_launch_revision(app: &AppHandle) -> Option<u64> {
    let service = app.state::<Service>();
    let store = service.store.lock().unwrap();
    (service.error.is_none() && store.can_open_directly()).then_some(store.direct_launch_revision)
}

pub(crate) async fn open_from_chat(
    app: &AppHandle,
    name: &str,
    revision: u64,
    cancel: watch::Receiver<bool>,
) -> Result<String, String> {
    let state = crate::snapshot(app);
    if *cancel.borrow()
        || state.paused
        || state.suspended
        || !state.visible
        || state.settings.companion.privacy
    {
        return Err("App opening was paused before launch".into());
    }
    let application =
        registered_apps::application(name).ok_or("The model did not supply a valid app name")?;
    let (approved, installed) = {
        let service = app.state::<Service>();
        let store = service.store.lock().unwrap();
        if service.error.is_some()
            || !store.can_open_directly()
            || store.direct_launch_revision != revision
        {
            return Err("The app-opening permission changed before launch".into());
        }
        (store.match_app(name), store.registered_app_launch)
    };
    if let Some(program) = approved {
        let name = program.name.clone();
        crate::actions::open_direct(app, program, revision, cancel).await?;
        return Ok(name);
    }
    if !installed {
        return Err(format!(
            "{} is not on the approved app list",
            application.display_name
        ));
    }
    let (target, label) = tauri::async_runtime::spawn_blocking(move || {
        if let Some((path, label)) = registered_apps::resolve(&application) {
            return Some((InstalledApp::Executable(path), label));
        }
        #[cfg(windows)]
        return crate::start_apps::resolve_packaged(&application.start_name).map(|target| {
            let label = target.name.clone();
            (InstalledApp::Packaged(target), label)
        });
        #[cfg(not(windows))]
        None
    })
    .await
    .map_err(|_| "The app search could not be completed")?
    .ok_or(APP_NOT_FOUND)?;
    open_installed(app.clone(), target, revision, cancel).await?;
    Ok(label)
}
async fn open_installed(
    app: AppHandle,
    target: InstalledApp,
    revision: u64,
    cancel: watch::Receiver<bool>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _file = match &target {
            InstalledApp::Executable(path) => Some(checked_file(path)?),
            #[cfg(windows)]
            InstalledApp::Packaged(_) => None,
        };
        let service = app.state::<Service>();
        let store = service.store.lock().unwrap();
        let state = crate::snapshot(&app);
        if *cancel.borrow()
            || state.paused
            || !state.visible
            || state.suspended
            || state.settings.companion.privacy
            || !store.registered_app_launch
            || store.direct_launch_revision != revision
        {
            return Err("Opening registered Windows apps is paused".into());
        }
        match target {
            InstalledApp::Executable(path) => spawn_app(&path).map(|_| ()),
            #[cfg(windows)]
            InstalledApp::Packaged(app) => app.open(),
        }
    })
    .await
    .map_err(|_| "The application launch could not be verified")?
}

fn catalog_allowed(app: &AppHandle) -> bool {
    let state = crate::snapshot(app);
    !state.suspended && !state.settings.companion.privacy
}

pub(crate) async fn device_catalog(app: &AppHandle) -> Result<Arc<Catalog>, String> {
    load_catalog(app, false).await
}

async fn load_catalog(app: &AppHandle, scheduled: bool) -> Result<Arc<Catalog>, String> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let service = app.state::<Service>();
        // Serialize discovery and file replacement, even if a caller cancels
        // its wait while Windows is still enumerating registrations.
        let mut cache = service.catalog.lock().unwrap();
        if !catalog_allowed(&app) {
            return Err("Device catalog is paused".into());
        }
        let scope = service.catalog_scope();
        if let Some(current) = cache.as_ref().filter(|current| {
            !scheduled && current.scope == scope && current.collected_at.elapsed() < MAX_AGE
        }) {
            return Ok(Arc::clone(&current.snapshot));
        }
        let snapshot = Arc::new(Catalog::scan(&scope));
        if !catalog_allowed(&app) || service.catalog_scope() != scope {
            return Err("Device catalog access changed".into());
        }
        if let Err(error) = write_local(
            &service.file.with_file_name("computer-catalog.json"),
            snapshot.as_ref(),
        ) {
            crate::problem_report::warn(
                "computer",
                format!("Device catalog could not be saved: {error}"),
            );
        }
        *cache = Some(CachedCatalog {
            scope,
            collected_at: Instant::now(),
            snapshot: Arc::clone(&snapshot),
        });
        Ok(snapshot)
    })
    .await
    .map_err(|_| "Windows could not refresh the device catalog".to_owned())?
}

fn refresh_catalog(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let _ = device_catalog(&app).await;
    });
}

pub(crate) fn start_catalog(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let _ = device_catalog(&app).await;
        loop {
            tokio::time::sleep(MAX_AGE).await;
            let _ = load_catalog(&app, true).await;
        }
    });
}

pub(crate) async fn chat_app_names(app: &AppHandle, revision: u64) -> Result<Vec<String>, String> {
    if chat_launch_revision(app) != Some(revision) || !catalog_allowed(app) {
        return Err("The app permission changed".into());
    }
    let catalog = device_catalog(app).await?;
    if chat_launch_revision(app) != Some(revision) || !catalog_allowed(app) {
        return Err("The app permission changed".into());
    }
    Ok(catalog.app_names().into_iter().map(str::to_owned).collect())
}

pub(crate) fn spawn_app(path: &Path) -> Result<std::process::Child, String> {
    let mut command = std::process::Command::new(path);
    if let Some(parent) = path.parent() {
        command.current_dir(parent);
    }
    command
        .spawn()
        .map_err(|_| "Windows could not start this application".into())
}

pub(crate) fn approved(app: &AppHandle, id: u64) -> Result<AppLink, String> {
    let service = app.state::<Service>();
    let store = service.store.lock().unwrap();
    store
        .program(id)
        .map(|item| item.app.clone())
        .ok_or_else(|| "This application is no longer approved".into())
}
pub(crate) async fn launch(
    app: &AppHandle,
    program: AppLink,
    cancel: watch::Receiver<bool>,
    dispatched: Arc<AtomicBool>,
    direct_revision: Option<u64>,
) -> Result<String, String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let service = handle.state::<Service>();
        let verify = || {
            let store = service.store.lock().unwrap();
            store.program(program.id).filter(|item| item.app == program)
                .map(|item| item.fingerprint.clone()).ok_or_else(|| "This application is no longer approved".to_string())
        };
        let expected = verify()?;
        let stopped = || *cancel.borrow();
        let path = exe(Path::new(&program.path))?;
        let mut file = checked_file(&path)?;
        if display_path(&path)? != program.path || fingerprint(&mut file, stopped)? != expected {
            return Err("The application file changed. Remove its approval and select the updated app again".into());
        }
        let locked = service.store.lock().unwrap();
        let state = crate::snapshot(&handle);
        if stopped() || state.suspended || state.settings.companion.privacy { return Err("Stopped before opening the application".into()); }
        if direct_revision.is_some_and(|revision| !locked.can_open_directly() || locked.direct_launch_revision != revision || state.paused || !state.visible) {
            return Err("Direct app launches were turned off. Send the request again to review it".into());
        }
        if !locked.program(program.id).is_some_and(|item| item.app == program && item.fingerprint == expected) {
            return Err("This application is no longer approved".into());
        }
        let child = spawn_app(&path)?;
        dispatched.store(true, Ordering::Release);
        drop(file);
        Ok(format!("Windows accepted the launch of {} (PID {}).", program.name, child.id()))
    }).await.map_err(|_| "The application launch could not be verified")?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SessionInput {
    id: Option<u64>,
    name: String,
    app_ids: Vec<u64>,
    chat_id: Option<String>,
}
#[tauri::command]
pub(crate) fn computer_save_session(
    window: WebviewWindow,
    input: SessionInput,
) -> Result<u64, String> {
    access(&window, true)?;
    let name = clean(&input.name, 80)?;
    if input.app_ids.len() > 8 || (input.app_ids.is_empty() && input.chat_id.is_none()) {
        return Err("Choose up to eight applications or a saved chat".into());
    }
    if let Some(id) = &input.chat_id {
        crate::chat::available_conversation(window.app_handle(), id)?;
    }
    let mut seen = std::collections::HashSet::new();
    let id = window.state::<Service>().write(|store| {
        let apps = input
            .app_ids
            .iter()
            .map(|id| {
                if !seen.insert(id) {
                    return Err("Choose each app once");
                }
                store
                    .program(*id)
                    .map(|program| program.app.clone())
                    .ok_or("One of the selected apps is no longer approved")
            })
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(id) = input.id {
            let saved = store
                .sessions
                .iter_mut()
                .find(|session| session.id == id)
                .ok_or("Session not found")?;
            *saved = Session {
                id,
                name,
                apps,
                chat_id: input.chat_id,
                updated_at: time_ms(),
            };
            return Ok(id);
        }
        if store.sessions.len() >= SESSIONS {
            return Err("Remove a saved session first".into());
        }
        let id = store.id();
        store.sessions.push(Session {
            id,
            name,
            apps,
            chat_id: input.chat_id,
            updated_at: time_ms(),
        });
        Ok(id)
    })?;
    notify(window.app_handle());
    Ok(id)
}
#[tauri::command]
pub(crate) fn computer_delete_session(window: WebviewWindow, id: u64) -> Result<(), String> {
    access(&window, true)?;
    window.state::<Service>().write(|store| {
        store.sessions.retain(|session| session.id != id);
        Ok(())
    })?;
    notify(window.app_handle());
    Ok(())
}
pub(crate) fn session(app: &AppHandle, id: u64) -> Result<Session, String> {
    let service = app.state::<Service>();
    let store = service.store.lock().unwrap();
    let saved = store
        .sessions
        .iter()
        .find(|session| session.id == id)
        .ok_or("Session not found")?;
    if saved.apps.iter().any(|app| {
        !store
            .program(app.id)
            .is_some_and(|program| program.app == *app)
    }) {
        return Err(
            "A saved application is no longer approved. Edit the session before resuming".into(),
        );
    }
    Ok(saved.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_structured_names_to_individually_approved_apps() {
        let app = AppLink {
            id: 1,
            name: "Notepad".into(),
            path: r"C:\Windows\notepad.exe".into(),
        };
        let mut store = Store::default();
        store.programs.push(Program {
            app,
            aliases: vec!["My notes app".into()],
            fingerprint: "a".repeat(64),
        });
        assert_eq!(store.match_app("  NOTEPAD  ").map(|app| app.id), Some(1));
        assert_eq!(store.match_app("My notes app").map(|app| app.id), Some(1));
        assert!(store.match_app("Open Notepad").is_none());
        assert!(store.match_app("Notepad /a").is_none());
    }
}
