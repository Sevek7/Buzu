//! Optional, keyless updates from the project's GitHub Releases. Automatic
//! checks are opt-in; downloading and installing always need the user's click.
//! A download is installed only when its SHA-256 matches the `.sha256` file
//! published beside it in the same release.
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::Notify;

const API: &str = "https://api.github.com/repos/Sevek7/Buzu/releases/latest";
const RELEASES: &str = "https://github.com/Sevek7/Buzu/releases/";
const DOWNLOADS: &str = "https://github.com/Sevek7/Buzu/releases/download/";
/// Hosts a release request or asset download may reach (redirects included).
const HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
const PRODUCT: &str = "Buzu";
const FIRST_CHECK: Duration = Duration::from_secs(60);
const INTERVAL_MS: u64 = 24 * 3_600_000;
/// When an automatic check is due during Privacy Shield, game mode or
/// suspension, try again once an hour later.
const DEFER_MS: u64 = 3_600_000;
const MAX_RELEASE_JSON: usize = 1 << 20;
const MAX_CHECKSUM: usize = 4096;
const MAX_INSTALLER: u64 = 512 << 20;
const MAX_NOTES: usize = 20_000;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// When the next automatic check is due (ms since epoch), or None when off.
pub(crate) fn next_check_ms(
    enabled: bool,
    started_ms: u64,
    last_check_ms: Option<u64>,
) -> Option<u64> {
    if !enabled {
        return None;
    }
    let first = started_ms + FIRST_CHECK.as_millis() as u64;
    Some(last_check_ms.map_or(first, |last| first.max(last + INTERVAL_MS)))
}

/// `v1.2.3` / `1.2.3-beta` → numbers plus an optional pre-release tag.
fn parse_version(text: &str) -> Option<([u64; 3], Option<String>)> {
    let text = text.trim();
    let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) => (core, Some(pre.split('+').next().unwrap_or(pre).to_string())),
        None => (text.split('+').next().unwrap_or(text), None),
    };
    let mut numbers = [0u64; 3];
    let mut parts = core.split('.');
    for slot in &mut numbers {
        if let Some(part) = parts.next() {
            *slot = part.parse().ok()?;
        }
    }
    if parts.next().is_some() || core.is_empty() {
        return None;
    }
    Some((numbers, pre.filter(|p| !p.is_empty())))
}

/// True when `latest` is a newer release than `current`.
pub(crate) fn is_newer(latest: &str, current: &str) -> bool {
    let (Some((a, a_pre)), Some((b, b_pre))) = (parse_version(latest), parse_version(current))
    else {
        return false;
    };
    match a.cmp(&b) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        // 1.0.0 is newer than 1.0.0-beta; pre-releases compare by text.
        std::cmp::Ordering::Equal => match (a_pre, b_pre) {
            (None, Some(_)) => true,
            (Some(x), Some(y)) => x > y,
            _ => false,
        },
    }
}

fn allowed_host(url: &reqwest::Url) -> bool {
    url.scheme() == "https" && url.host_str().is_some_and(|host| HOSTS.contains(&host))
}

/// Asset URLs must point at this repository's release downloads.
pub(crate) fn release_asset_url(url: &str) -> bool {
    url.starts_with(DOWNLOADS) && !url.contains("..") && reqwest::Url::parse(url).is_ok()
}

#[derive(Clone, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}
#[derive(Clone, Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

/// The Windows setup and its checksum file for `version`, when both exist
/// and point at this repository.
fn installer_assets(assets: &[Asset], version: &str) -> Option<(Asset, Asset)> {
    let name = format!("{PRODUCT}_{version}_x64-setup.exe");
    let checksum = format!("{name}.sha256");
    let find = |wanted: &str| {
        assets
            .iter()
            .find(|a| a.name == wanted && release_asset_url(&a.browser_download_url))
            .cloned()
    };
    Some((find(&name)?, find(&checksum)?))
}

/// Reads `<64 hex>  <file name>` (sha256sum format, optional `*`), checking
/// the name when one is given.
pub(crate) fn parse_checksum(text: &str, file: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let mut parts = line.split_whitespace();
    let hash = parts.next()?;
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    if let Some(name) = parts.next() {
        if name.trim_start_matches('*') != file {
            return None;
        }
    }
    Some(hash.to_ascii_lowercase())
}

fn page_url(release: &Release) -> String {
    if release.html_url.starts_with(RELEASES) {
        release.html_url.clone()
    } else {
        format!("{RELEASES}latest")
    }
}

fn client(timeout: Option<Duration>) -> Result<reqwest::Client, String> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > 5 {
            attempt.error("too many redirects")
        } else if allowed_host(attempt.url()) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    let mut builder = reqwest::Client::builder()
        .user_agent("Buzu-Updater")
        .redirect(policy)
        .https_only(true)
        .connect_timeout(Duration::from_secs(15));
    if let Some(timeout) = timeout {
        builder = builder.timeout(timeout);
    }
    builder.build().map_err(|e| e.to_string())
}

fn network(error: reqwest::Error) -> String {
    if error.is_timeout() || error.is_connect() || error.is_request() {
        "Couldn't reach GitHub. Check your connection and try again.".into()
    } else {
        format!("Update failed: {error}")
    }
}

fn status_error(status: reqwest::StatusCode) -> String {
    match status.as_u16() {
        404 => "No updates published yet.".into(),
        403 | 429 => "GitHub is limiting update checks right now. Try again in an hour.".into(),
        code => format!("GitHub answered with an error ({code}). Try again later."),
    }
}

async fn read_limited(response: reqwest::Response, limit: usize) -> Result<Vec<u8>, String> {
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return Err("GitHub's answer was unexpectedly large.".into());
    }
    let mut body = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(network)?;
        if body.len() + chunk.len() > limit {
            return Err("GitHub's answer was unexpectedly large.".into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn fetch_release() -> Result<Release, String> {
    let response = client(Some(Duration::from_secs(30)))?
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .map_err(network)?;
    if !response.status().is_success() {
        return Err(status_error(response.status()));
    }
    let body = read_limited(response, MAX_RELEASE_JSON).await?;
    let release: Release = serde_json::from_slice(&body)
        .map_err(|_| "The published release information is invalid.".to_string())?;
    if release.draft || release.prerelease || parse_version(&release.tag_name).is_none() {
        return Err("No updates published yet.".into());
    }
    Ok(release)
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Record {
    last_check_ms: Option<u64>,
    result: Option<String>,
}

#[derive(Clone)]
struct Offer {
    version: String,
    notes: String,
    date: Option<String>,
    page: String,
    installer: Option<(Asset, Asset)>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Available {
    version: String,
    notes: String,
    date: Option<String>,
    installable: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Status {
    current_version: String,
    checking: bool,
    installing: bool,
    verifying: bool,
    downloaded: u64,
    total: Option<u64>,
    last_check_ms: Option<u64>,
    result: Option<String>,
    available: Option<Available>,
}

#[derive(Default)]
struct Runtime {
    checking: bool,
    installing: bool,
    verifying: bool,
    downloaded: u64,
    total: Option<u64>,
    available: Option<Offer>,
}

pub(crate) struct Service {
    file: PathBuf,
    record: Mutex<Record>,
    runtime: Mutex<Runtime>,
    started_ms: u64,
    wake: Notify,
    auto: AtomicBool,
    cancel: AtomicBool,
}

impl Service {
    pub(crate) fn new(file: PathBuf) -> Self {
        let record = fs::read(&file)
            .ok()
            .filter(|bytes| bytes.len() < 4096)
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            file,
            record: Mutex::new(record),
            runtime: Mutex::default(),
            started_ms: now_ms(),
            wake: Notify::new(),
            auto: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        }
    }
    fn status(&self, app: &AppHandle) -> Status {
        let record = self.record.lock().unwrap().clone();
        let runtime = self.runtime.lock().unwrap();
        Status {
            current_version: app.package_info().version.to_string(),
            checking: runtime.checking,
            installing: runtime.installing,
            verifying: runtime.verifying,
            downloaded: runtime.downloaded,
            total: runtime.total,
            last_check_ms: record.last_check_ms,
            result: record.result,
            available: runtime.available.as_ref().map(|offer| Available {
                version: offer.version.clone(),
                notes: offer.notes.clone(),
                date: offer.date.clone(),
                installable: offer.installer.is_some(),
            }),
        }
    }
    fn record(&self, result: String) {
        let next = {
            let mut record = self.record.lock().unwrap();
            record.last_check_ms = Some(now_ms());
            record.result = Some(result);
            record.clone()
        };
        let _ = crate::chat::write_local(&self.file, &next);
    }
}

fn changed(app: &AppHandle) {
    if let Some(service) = app.try_state::<Service>() {
        let _ = app.emit("buzu-update-state", service.status(app));
    }
}

/// Called whenever the snapshot is published; wakes the scheduler only when
/// the opt-in actually changes.
pub(crate) fn sync(app: &AppHandle, enabled: bool) {
    if let Some(service) = app.try_state::<Service>() {
        if service.auto.swap(enabled, Ordering::SeqCst) != enabled {
            service.wake.notify_one();
        }
    }
}

async fn check(app: &AppHandle, automatic: bool) -> Result<Status, String> {
    let service = app.state::<Service>();
    {
        let mut runtime = service.runtime.lock().unwrap();
        if runtime.checking || runtime.installing {
            return Ok(service.status(app));
        }
        runtime.checking = true;
    }
    changed(app);
    let current = app.package_info().version.to_string();
    let result = fetch_release().await.map(|release| {
        let version = release
            .tag_name
            .trim()
            .trim_start_matches(['v', 'V'])
            .to_string();
        is_newer(&version, &current).then(|| Offer {
            installer: installer_assets(&release.assets, &version),
            notes: release
                .body
                .as_deref()
                .unwrap_or_default()
                .chars()
                .take(MAX_NOTES)
                .collect(),
            date: release.published_at.clone(),
            page: page_url(&release),
            version,
        })
    });
    let found = {
        let mut runtime = service.runtime.lock().unwrap();
        runtime.checking = false;
        match &result {
            Ok(offer) => {
                let fresh = offer.as_ref().is_some_and(|o| {
                    runtime
                        .available
                        .as_ref()
                        .is_none_or(|a| a.version != o.version)
                });
                runtime.available = offer.clone();
                fresh
                    .then(|| offer.as_ref().map(|o| o.version.clone()))
                    .flatten()
            }
            Err(_) => None,
        }
    };
    let message = match &result {
        Ok(Some(offer)) => format!("Buzu {} is available.", offer.version),
        Ok(None) => "You have the latest version.".into(),
        Err(error) => error.clone(),
    };
    service.record(message);
    if let Some(version) = found.filter(|_| automatic) {
        let _ = crate::context::post_notice(
            app,
            &format!("Buzu {version} is available"),
            "Open Settings → Updates to read what's new and install it.",
            "Buzu Updates",
        );
    }
    changed(app);
    result.map(|_| service.status(app))
}

fn dashboard(window: &WebviewWindow) -> Result<(), String> {
    if window.label() != "dashboard" {
        return Err("Open Buzu Settings first".into());
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn updates_status(window: WebviewWindow) -> Result<Status, String> {
    dashboard(&window)?;
    Ok(window.state::<Service>().status(window.app_handle()))
}

/// "Check now" works whether or not automatic checks are on.
#[tauri::command]
pub(crate) async fn updates_check(window: WebviewWindow) -> Result<Status, String> {
    dashboard(&window)?;
    check(window.app_handle(), false).await
}

/// Opens the offered release (or the latest release) in the default browser.
#[tauri::command]
pub(crate) fn updates_open_release(window: WebviewWindow) -> Result<(), String> {
    dashboard(&window)?;
    let page = window
        .state::<Service>()
        .runtime
        .lock()
        .unwrap()
        .available
        .as_ref()
        .map_or_else(|| format!("{RELEASES}latest"), |offer| offer.page.clone());
    if !page.starts_with(RELEASES) {
        return Err("Unexpected release address".into());
    }
    open(&page, None)
}

#[tauri::command]
pub(crate) fn updates_cancel(window: WebviewWindow) -> Result<(), String> {
    dashboard(&window)?;
    window
        .state::<Service>()
        .cancel
        .store(true, Ordering::SeqCst);
    Ok(())
}

fn update_dir() -> PathBuf {
    std::env::temp_dir().join("Buzu-update")
}

async fn download_checksum(asset: &Asset) -> Result<String, String> {
    let response = client(Some(Duration::from_secs(30)))?
        .get(&asset.browser_download_url)
        .send()
        .await
        .map_err(network)?;
    if !response.status().is_success() {
        return Err(status_error(response.status()));
    }
    let body = read_limited(response, MAX_CHECKSUM).await?;
    let name = asset.name.trim_end_matches(".sha256");
    parse_checksum(&String::from_utf8_lossy(&body), name).ok_or_else(|| {
        "The release's checksum file is invalid, so the update wasn't installed.".into()
    })
}

/// Streams the installer to `part`, returning its SHA-256.
async fn download_installer(app: &AppHandle, asset: &Asset, part: &Path) -> Result<String, String> {
    let service = app.state::<Service>();
    let response = client(None)?
        .get(&asset.browser_download_url)
        .send()
        .await
        .map_err(network)?;
    if !response.status().is_success() {
        return Err(status_error(response.status()));
    }
    let total = response
        .content_length()
        .or((asset.size > 0).then_some(asset.size));
    if total.is_some_and(|n| n > MAX_INSTALLER) {
        return Err("The installer is unexpectedly large, so it wasn't downloaded.".into());
    }
    service.runtime.lock().unwrap().total = total;
    let mut file = fs::File::create(part).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let (mut downloaded, mut last_emit) = (0u64, 0u64);
    let mut stream = response.bytes_stream();
    loop {
        if service.cancel.load(Ordering::SeqCst) {
            return Err("Download cancelled.".into());
        }
        let next = tokio::time::timeout(Duration::from_secs(60), stream.next())
            .await
            .map_err(|_| "The download stalled. Try again later.".to_string())?;
        let Some(chunk) = next else { break };
        let chunk = chunk.map_err(network)?;
        downloaded += chunk.len() as u64;
        if downloaded > MAX_INSTALLER {
            return Err("The installer is unexpectedly large, so it wasn't downloaded.".into());
        }
        hasher.update(&chunk);
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        service.runtime.lock().unwrap().downloaded = downloaded;
        // About every 256 KiB, not per network chunk.
        if downloaded - last_emit >= 256 * 1024 {
            last_emit = downloaded;
            changed(app);
        }
    }
    file.sync_all().map_err(|e| e.to_string())?;
    if total.is_some_and(|n| n != downloaded) {
        return Err("The download was incomplete. Try again.".into());
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Downloads the setup, verifies it against the release's `.sha256` file,
/// restores the Windows taskbar, closes Buzu's own runtimes and starts the
/// installer, which reinstalls and reopens Buzu.
#[tauri::command]
pub(crate) async fn updates_install(window: WebviewWindow) -> Result<(), String> {
    dashboard(&window)?;
    let app = window.app_handle().clone();
    let service = app.state::<Service>();
    let (installer, checksum) = {
        let mut runtime = service.runtime.lock().unwrap();
        if runtime.installing || runtime.checking {
            return Ok(());
        }
        let offer = runtime
            .available
            .as_ref()
            .ok_or("Check for updates first")?;
        let assets = offer.installer.clone().ok_or(
            "This release has no verified Windows installer. Open the release page instead.",
        )?;
        runtime.installing = true;
        runtime.verifying = false;
        runtime.downloaded = 0;
        runtime.total = None;
        assets
    };
    service.cancel.store(false, Ordering::SeqCst);
    changed(&app);
    let dir = update_dir();
    let target = dir.join(&installer.name);
    let part = dir.join(format!("{}.part", installer.name));
    let result = async {
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let expected = download_checksum(&checksum).await?;
        let actual = download_installer(&app, &installer, &part).await?;
        service.runtime.lock().unwrap().verifying = true;
        changed(&app);
        if actual != expected {
            return Err(
                "The download didn't match the release's checksum, so it wasn't installed. Open the release page instead."
                    .to_string(),
            );
        }
        fs::rename(&part, &target).map_err(|e| e.to_string())
    }
    .await;
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&dir);
        {
            let mut runtime = service.runtime.lock().unwrap();
            runtime.installing = false;
            runtime.verifying = false;
        }
        service.record(error.clone());
        changed(&app);
        return Err(error);
    }
    // Same order as an in-place update: release the taskbar and owned
    // runtimes, start the installer (passive, relaunching Buzu), then leave.
    crate::shutdown_owned(&app);
    match open(&target.to_string_lossy(), Some("/P /UPDATE /R")) {
        Ok(()) => std::process::exit(0),
        Err(error) => {
            let message =
                format!("{error}. Restart Buzu, or run the installer from the release page.");
            service.runtime.lock().unwrap().installing = false;
            service.record(message.clone());
            changed(&app);
            Err(message)
        }
    }
}

#[cfg(windows)]
fn open(target: &str, parameters: Option<&str>) -> Result<(), String> {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr::null_mut};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide = |text: &str| -> Vec<u16> { OsStr::new(text).encode_wide().chain(Some(0)).collect() };
    let (operation, file) = (wide("open"), wide(target));
    let parameters = parameters.map(wide);
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            parameters.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err("Windows couldn't open it".into())
    }
}
#[cfg(not(windows))]
fn open(_target: &str, _parameters: Option<&str>) -> Result<(), String> {
    Err("Updates install only on Windows".into())
}

/// One sleeping task: it wakes for the next due check or when the opt-in
/// changes. Nothing runs while automatic checks are off.
pub(crate) fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let service = app.state::<Service>();
            let enabled = service.auto.load(Ordering::SeqCst);
            let last = service.record.lock().unwrap().last_check_ms;
            let Some(due) = next_check_ms(enabled, service.started_ms, last) else {
                service.wake.notified().await;
                continue;
            };
            let wait = Duration::from_millis(due.saturating_sub(now_ms()));
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = service.wake.notified() => continue,
            }
            let snapshot = crate::snapshot(&app);
            if snapshot.settings.companion.privacy
                || snapshot.desktop.game_mode
                || snapshot.suspended
            {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(DEFER_MS)) => {}
                    _ = service.wake.notified() => {}
                }
                continue;
            }
            let _ = check(&app, true).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_is_opt_in_waits_a_minute_and_then_a_day() {
        assert_eq!(next_check_ms(false, 1_000, None), None);
        assert_eq!(next_check_ms(true, 1_000, None), Some(61_000));
        assert_eq!(next_check_ms(true, 1_000, Some(0)), Some(INTERVAL_MS));
        assert_eq!(
            next_check_ms(true, INTERVAL_MS * 3, Some(0)),
            Some(INTERVAL_MS * 3 + 60_000)
        );
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("v0.1.10", "0.1.9"));
        assert!(is_newer("0.2.0", "0.1.1"));
        assert!(!is_newer("v0.1.1", "0.1.1"));
        assert!(!is_newer("0.1.0", "0.1.1"));
        assert!(is_newer("1.0.0", "1.0.0-beta"));
        assert!(!is_newer("1.0.0-beta", "1.0.0"));
        assert!(!is_newer("latest", "0.1.1"));
        assert!(!is_newer("1.2.3.4", "0.1.1"));
    }

    fn asset(name: &str, url: &str) -> Asset {
        Asset {
            name: name.into(),
            browser_download_url: url.into(),
            size: 1,
        }
    }

    #[test]
    fn picks_only_this_repositorys_setup_and_checksum() {
        let base = "https://github.com/Sevek7/Buzu/releases/download/v0.2.0/";
        let assets = vec![
            asset(
                "Buzu_0.2.0_x64-setup.exe",
                &format!("{base}Buzu_0.2.0_x64-setup.exe"),
            ),
            asset(
                "Buzu_0.2.0_x64-setup.exe.sha256",
                &format!("{base}Buzu_0.2.0_x64-setup.exe.sha256"),
            ),
        ];
        let (setup, sum) = installer_assets(&assets, "0.2.0").unwrap();
        assert_eq!(setup.name, "Buzu_0.2.0_x64-setup.exe");
        assert_eq!(sum.name, "Buzu_0.2.0_x64-setup.exe.sha256");
        // Missing checksum or a foreign host means no install button.
        assert!(installer_assets(&assets[..1], "0.2.0").is_none());
        let foreign = vec![
            asset(
                "Buzu_0.2.0_x64-setup.exe",
                "https://example.com/Buzu_0.2.0_x64-setup.exe",
            ),
            assets[1].clone(),
        ];
        assert!(installer_assets(&foreign, "0.2.0").is_none());
        assert!(!release_asset_url(
            "https://github.com/Other/Buzu/releases/download/x.exe"
        ));
        assert!(!release_asset_url(
            "http://github.com/Sevek7/Buzu/releases/download/x.exe"
        ));
        assert!(allowed_host(
            &reqwest::Url::parse("https://release-assets.githubusercontent.com/a").unwrap()
        ));
        assert!(!allowed_host(
            &reqwest::Url::parse("https://evil.example/a").unwrap()
        ));
        assert!(!allowed_host(
            &reqwest::Url::parse("http://github.com/a").unwrap()
        ));
    }

    #[test]
    fn reads_sha256sum_files() {
        let hash = "ab".repeat(32);
        assert_eq!(
            parse_checksum(&format!("{}  Buzu.exe\n", hash.to_uppercase()), "Buzu.exe"),
            Some(hash.clone())
        );
        assert_eq!(
            parse_checksum(&format!("{hash} *Buzu.exe"), "Buzu.exe"),
            Some(hash.clone())
        );
        assert_eq!(
            parse_checksum(&format!("\n{hash}\n"), "Buzu.exe"),
            Some(hash.clone())
        );
        assert_eq!(
            parse_checksum(&format!("{hash}  Other.exe"), "Buzu.exe"),
            None
        );
        assert_eq!(parse_checksum("not-a-hash  Buzu.exe", "Buzu.exe"), None);
        assert_eq!(parse_checksum("", "Buzu.exe"), None);
    }

    #[test]
    fn friendly_errors() {
        assert_eq!(
            status_error(reqwest::StatusCode::NOT_FOUND),
            "No updates published yet."
        );
        assert!(status_error(reqwest::StatusCode::FORBIDDEN).contains("limiting"));
    }
}
