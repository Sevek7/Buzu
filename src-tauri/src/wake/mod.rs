//! "Hey Buzu": an opt-in, local wake word. A small keyword-spotting worker
//! listens only while every condition allows it; on "Buzu" it exits (closing
//! the microphone) and the existing voice path records the request with
//! end-of-speech detection, transcribes it on this PC and sends it to chat.
pub(crate) mod model;
pub(crate) mod oww;
pub mod worker;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::watch;
use worker::Sensitivity;

const MAX_DENY: usize = 40;
/// Password managers and banking: no screen context is read while one of these
/// (an app file name or a word in the window title) is in front.
pub const DEFAULT_DENY: [&str; 14] = [
    "1password.exe",
    "bitwarden.exe",
    "keepass.exe",
    "keepassxc.exe",
    "dashlane.exe",
    "lastpass.exe",
    "nordpass.exe",
    "enpass.exe",
    "roboform.exe",
    "password",
    "bank",
    "banking",
    "paypal",
    "wallet",
];

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    /// Listen for "Buzu" (default off).
    pub wake_word: bool,
    pub sensitivity: Sensitivity,
    /// Short "ready" chime when Buzu hears his name (default on; also in
    /// Quiet, since it is feedback; never muted or at zero volume). The
    /// default was already on, so a stored `false` is the user's own choice.
    pub cue_sound: bool,
    /// Lowercase app file names or window-title words that block screen context.
    pub deny_list: Vec<String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            wake_word: false,
            sensitivity: Sensitivity::Normal,
            cue_sound: true,
            deny_list: DEFAULT_DENY.iter().map(|s| (*s).to_string()).collect(),
        }
    }
}
impl Config {
    /// Defaults for a brand-new install (9 December 2026): listening on, high
    /// sensitivity. Existing installs without a file keep `default()` (off).
    pub fn fresh() -> Self {
        Self {
            wake_word: true,
            sensitivity: Sensitivity::High,
            ..Self::default()
        }
    }
    pub fn validated(mut self) -> Result<Self, String> {
        let mut seen = Vec::new();
        for entry in self.deny_list.drain(..) {
            let entry = entry.trim().to_lowercase();
            if entry.is_empty() {
                continue;
            }
            if entry.chars().count() > 64 || entry.chars().any(char::is_control) {
                return Err("Each blocked app or word must be 64 characters or fewer".into());
            }
            if !seen.contains(&entry) {
                seen.push(entry);
            }
        }
        if seen.len() > MAX_DENY {
            return Err(format!("Keep at most {MAX_DENY} blocked apps or words"));
        }
        self.deny_list = seen;
        Ok(self)
    }
    /// True when this foreground app (file name) or window title is blocked.
    pub fn denies(&self, process: &str, title: &str) -> bool {
        let process = process.to_lowercase();
        let title = title.to_lowercase();
        self.deny_list.iter().any(|entry| {
            if entry.ends_with(".exe") {
                process == *entry
            } else {
                process.trim_end_matches(".exe").contains(entry.as_str())
                    || title.contains(entry.as_str())
            }
        })
    }
}

#[derive(Clone, Serialize, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub enabled: bool,
    pub listening: bool,
    /// Why Buzu is not listening right now (empty while listening or off).
    pub reason: String,
    pub error: String,
    pub testing: bool,
}

struct Worker {
    id: u64,
    _process: crate::speech::process::Owned,
}

pub struct Service {
    path: PathBuf,
    pub(crate) models: PathBuf,
    config: Mutex<Config>,
    config_error: Mutex<Option<String>>,
    revision: AtomicU64,
    worker: Mutex<Option<Worker>>,
    serial: AtomicU64,
    generation: AtomicU64,
    status: Mutex<Status>,
    voice_playing: AtomicBool,
    locked: AtomicBool,
    retry_after: Mutex<Option<Instant>>,
    failures: AtomicU64,
    testing: Mutex<Option<Instant>>,
    download: Mutex<Option<watch::Sender<bool>>>,
    download_received: AtomicU64,
    prepare_error: Mutex<Option<String>>,
    retry: tokio::sync::Notify,
}

impl Service {
    pub fn new(root: PathBuf) -> Self {
        let path = root.join("assistant.json");
        let (config, error) = match fs::read(&path) {
            // A brand-new install starts listening for "Buzu"; the choice is
            // saved at once so later launches don't treat it as missing.
            Err(_) if crate::fresh_install() => {
                let config = Config::fresh();
                let _ = crate::chat::write_local(&path, &config);
                (config, None)
            }
            Err(_) => (Config::default(), None),
            Ok(bytes) => match serde_json::from_slice::<Config>(&bytes)
                .map_err(|e| e.to_string())
                .and_then(Config::validated)
            {
                Ok(config) => (config, None),
                Err(_) => (
                    Config::default(),
                    Some("Voice assistant settings are damaged. Review and save them.".to_string()),
                ),
            },
        };
        let models = crate::runtime_paths::checkout()
            .map(|project| project.join(".runtime/wake/model"))
            .unwrap_or_else(|| root.join("wake-model"));
        Self {
            path,
            models,
            config: Mutex::new(config),
            config_error: Mutex::new(error),
            revision: AtomicU64::new(0),
            worker: Mutex::new(None),
            serial: AtomicU64::new(0),
            generation: AtomicU64::new(0),
            status: Mutex::new(Status::default()),
            voice_playing: AtomicBool::new(false),
            locked: AtomicBool::new(false),
            retry_after: Mutex::new(None),
            failures: AtomicU64::new(0),
            testing: Mutex::new(None),
            download: Mutex::new(None),
            download_received: AtomicU64::new(0),
            prepare_error: Mutex::new(None),
            retry: tokio::sync::Notify::new(),
        }
    }
    pub(crate) fn config(&self) -> Config {
        self.config.lock().unwrap().clone()
    }
    fn testing(&self) -> bool {
        self.testing
            .lock()
            .unwrap()
            .is_some_and(|until| Instant::now() < until)
    }
    pub fn shutdown(&self) {
        if let Some(cancel) = self.download.lock().unwrap().as_ref() {
            let _ = cancel.send(true);
        }
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.worker.lock().unwrap().take();
    }
    fn view(&self) -> Value {
        let downloading = self.download.lock().unwrap().is_some();
        json!({
            "config": self.config(),
            "revision": self.revision.load(Ordering::SeqCst),
            "error": *self.config_error.lock().unwrap(),
            "status": *self.status.lock().unwrap(),
            // Buzu's own model is compiled in, so it is always there.
            "model": {
                "name": oww::NAME,
                "license": oww::LICENSE,
                "source": oww::SOURCE,
                "downloadSize": 0,
                "installedSize": oww::bundled_size(),
                "installed": true,
            },
            // Used only if Buzu's own model cannot start.
            "fallback": {
                "name": model::NAME,
                "license": model::LICENSE,
                "source": model::SOURCE,
                "downloadSize": model::ARCHIVE_SIZE,
                "installedSize": model::installed_size(),
                "installed": model::present(&self.models),
            },
            "downloading": downloading,
            "prepareError": *self.prepare_error.lock().unwrap(),
            "downloadReceived": if downloading { self.download_received.load(Ordering::SeqCst) } else { 0 },
            "defaultDenyList": DEFAULT_DENY,
            "attribution": format!(
                "{}\n\n{}",
                include_str!("../../../licenses/Buzu-wake-word-NOTICE.txt").trim(),
                include_str!("../../../licenses/sherpa-onnx-Apache-2.0.txt").lines().take(3).collect::<Vec<_>>().join("\n")
            ),
        })
    }
}

fn emit(app: &AppHandle, status: Status) {
    for label in ["companion", "island", "dashboard"] {
        let _ = app.emit_to(label, "wake-state", &status);
    }
}

/// Everything that must be true before the microphone may listen for "Buzu".
pub(crate) fn blocker(app: &AppHandle) -> Option<&'static str> {
    let s = app.try_state::<Service>()?;
    let config = s.config();
    let testing = s.testing();
    if !config.wake_word && !testing {
        return Some("off");
    }
    if s.config_error.lock().unwrap().is_some() {
        return Some("Review the voice assistant settings");
    }
    // Buzu's own wake word model is built in; the downloaded keyword spotter
    // is only the fallback, so fetching it never holds listening back.
    if !model::present(&s.models) && s.download.lock().unwrap().is_none() {
        ensure(app, false);
    }
    let current = crate::snapshot(app);
    if current.settings.companion.privacy {
        return Some("Privacy Shield is on");
    }
    if current.desktop.gaming {
        return Some("Game mode");
    }
    if !current.visible {
        return Some("Buzu is hidden");
    }
    if current.paused || current.suspended {
        return Some("Buzu is paused");
    }
    if current.peeked {
        return Some("Buzu is tucked away");
    }
    if crate::host(app).entrance.active() {
        return Some("Starting up");
    }
    if crate::fullscreen_app(app) {
        return Some("A full-screen app is in front");
    }
    if s.locked.load(Ordering::SeqCst) {
        return Some("Windows is locked");
    }
    if let Some(speech) = app.try_state::<crate::speech::Service>() {
        if speech.holding() {
            return Some("Listening to your request");
        }
        if !speech.command_ready() {
            return Some("Download a speech model in Voice & Audio");
        }
    }
    if app
        .try_state::<crate::chat::ChatService>()
        .is_some_and(|chat| chat.busy())
    {
        return Some("Replying");
    }
    if s.voice_playing.load(Ordering::SeqCst)
        || app
            .try_state::<crate::tts::Service>()
            .is_some_and(|voice| voice.speaking())
    {
        return Some("Buzu is speaking");
    }
    None
}

/// Reconciles the listener with the current state: stops at once when any
/// condition fails, and starts again after a short settle delay.
pub(crate) fn sync(app: &AppHandle) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    let blocked = blocker(app);
    let enabled = s.config().wake_word;
    let testing = s.testing();
    if let Some(reason) = blocked {
        let stopped = s.worker.lock().unwrap().take().is_some();
        s.generation.fetch_add(1, Ordering::SeqCst);
        let mut status = s.status.lock().unwrap();
        let next = Status {
            enabled,
            listening: false,
            reason: if reason == "off" {
                String::new()
            } else {
                reason.into()
            },
            error: status.error.clone(),
            testing,
        };
        if stopped || *status != next {
            *status = next.clone();
            drop(status);
            emit(app, next);
        }
        return;
    }
    if s.worker.lock().unwrap().is_some() {
        return;
    }
    let retry = *s.retry_after.lock().unwrap();
    let delay = retry
        .map(|at| at.saturating_duration_since(Instant::now()))
        .unwrap_or_default()
        .max(Duration::from_millis(1200));
    let generation = s.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(delay).await;
        let s = handle.state::<Service>();
        if s.generation.load(Ordering::SeqCst) != generation || blocker(&handle).is_some() {
            return;
        }
        if let Err(error) = start(&handle) {
            fail(&handle, error);
        }
    });
}

fn fail(app: &AppHandle, error: String) {
    let s = app.state::<Service>();
    if error == model::DAMAGED || error == model::MISSING {
        ensure(app, true);
    }
    s.worker.lock().unwrap().take();
    let failures = s.failures.fetch_add(1, Ordering::SeqCst) + 1;
    // 15 s, 30 s, 60 s … at most 5 minutes between attempts.
    let wait = Duration::from_secs((15u64 << failures.min(5).saturating_sub(1)).min(300));
    *s.retry_after.lock().unwrap() = Some(Instant::now() + wait);
    let status = {
        let mut status = s.status.lock().unwrap();
        status.listening = false;
        status.error = error;
        status.clone()
    };
    emit(app, status);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(wait).await;
        sync(&handle);
    });
}

fn start(app: &AppHandle) -> Result<(), String> {
    let s = app.state::<Service>();
    let mut slot = s.worker.lock().unwrap();
    if slot.is_some() {
        return Ok(());
    }
    let device = app
        .try_state::<crate::speech::Service>()
        .and_then(|speech| speech.device());
    let id = s.serial.fetch_add(1, Ordering::SeqCst) + 1;
    let mut command =
        Command::new(std::env::current_exe().map_err(|_| "Cannot locate the wake worker")?);
    command
        .arg(worker::FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let child = command
        .spawn()
        .map_err(|_| "Cannot start the wake word listener")?;
    let mut owned = crate::speech::process::Owned::new(child)?;
    let stdout = owned
        .child
        .stdout
        .take()
        .ok_or("Wake worker output missing")?;
    let input = worker::Input {
        folder: s.models.clone(),
        sensitivity: s.config().sensitivity,
        device,
        pcm: None,
    };
    let bytes = serde_json::to_vec(&input).map_err(|_| "Cannot prepare the wake word listener")?;
    let pipe = owned
        .child
        .stdin
        .as_mut()
        .ok_or("Wake worker input missing")?;
    pipe.write_all(&bytes)
        .and_then(|_| pipe.write_all(b"\n"))
        .and_then(|_| pipe.flush())
        .map_err(|_| "Cannot start the wake word listener")?;
    *slot = Some(Worker {
        id,
        _process: owned,
    });
    drop(slot);
    let handle = app.clone();
    std::thread::spawn(move || read_events(handle, id, stdout));
    Ok(())
}

fn read_events(app: AppHandle, id: u64, stdout: std::process::ChildStdout) {
    let mut input = BufReader::new(stdout);
    let current = |app: &AppHandle| {
        app.state::<Service>()
            .worker
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|w| w.id == id)
    };
    loop {
        let mut line = String::new();
        match Read::by_ref(&mut input).take(4096).read_line(&mut line) {
            Ok(0) | Err(_) => break,
            _ => {}
        }
        let Some(raw) = line.strip_prefix("BUZU_WAKE:") else {
            continue;
        };
        let Ok(event) = serde_json::from_str::<worker::Event>(raw.trim()) else {
            continue;
        };
        if !current(&app) {
            return;
        }
        let s = app.state::<Service>();
        match event {
            worker::Event::Listening => {
                s.failures.store(0, Ordering::SeqCst);
                *s.retry_after.lock().unwrap() = None;
                let status = {
                    let mut status = s.status.lock().unwrap();
                    *status = Status {
                        enabled: s.config().wake_word,
                        listening: true,
                        reason: String::new(),
                        error: String::new(),
                        testing: s.testing(),
                    };
                    status.clone()
                };
                emit(&app, status);
            }
            worker::Event::Detected { .. } => {
                s.worker.lock().unwrap().take();
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || detected(&handle));
                return;
            }
            worker::Event::Error { message } => {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || fail(&handle, message));
                return;
            }
            worker::Event::Measured { .. } => {}
        }
    }
    if current(&app) {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            fail(
                &handle,
                "The wake word listener stopped unexpectedly".into(),
            )
        });
    }
}

/// "Buzu" was heard: a test only reports it; otherwise record the request.
fn detected(app: &AppHandle) {
    let s = app.state::<Service>();
    if s.testing.lock().unwrap().take().is_some() {
        let _ = app.emit_to("dashboard", "wake-test", json!({"heard": true}));
        let status = Status {
            enabled: s.config().wake_word,
            ..Default::default()
        };
        *s.status.lock().unwrap() = status.clone();
        emit(app, status);
        sync(app);
        return;
    }
    if blocker(app).is_some_and(|reason| reason != "Listening to your request") {
        sync(app);
        return;
    }
    // Feedback first, within a few milliseconds of detection: the chime and the
    // Listening pill, and a brief flash of the star on the Buzu taskbar.
    let cue = s.config().cue_sound;
    let _ = app.emit_to("companion", "wake-detected", json!({"sound": cue}));
    let _ = app.emit_to("island", "wake-detected", json!({"sound": false}));
    #[cfg(windows)]
    crate::windows_dock::emit_docks(app, "dock-wake-heard", ());
    if let Err(error) = crate::speech::start_from_wake(app) {
        crate::report(app, error);
    }
    let status = Status {
        enabled: s.config().wake_word,
        listening: false,
        reason: "Listening to your request".into(),
        ..Default::default()
    };
    *s.status.lock().unwrap() = status.clone();
    emit(app, status);
    sync(app);
}

pub(crate) fn lock_changed(app: &AppHandle, locked: bool) {
    if let Some(s) = app.try_state::<Service>() {
        s.locked.store(locked, Ordering::SeqCst);
        sync(app);
    }
}

fn access(window: &WebviewWindow) -> Result<(), String> {
    crate::settings_window(window)
}

#[tauri::command]
pub(crate) fn wake_settings(window: WebviewWindow) -> Result<Value, String> {
    access(&window)?;
    Ok(window.state::<Service>().view())
}
#[tauri::command]
pub(crate) fn wake_state(window: WebviewWindow) -> Result<Status, String> {
    access(&window)?;
    // The island can ask before setup has finished.
    let service = window.try_state::<Service>().ok_or("Buzu is starting")?;
    let status = service.status.lock().unwrap().clone();
    Ok(status)
}
#[tauri::command]
pub(crate) fn wake_configure(
    window: WebviewWindow,
    config: Config,
    revision: u64,
) -> Result<Value, String> {
    access(&window)?;
    let config = config.validated()?;
    let s = window.state::<Service>();
    if revision != s.revision.load(Ordering::SeqCst) {
        return Err(
            "Voice assistant settings changed in another window. Reload and try again.".into(),
        );
    }
    let restart = s.config().sensitivity != config.sensitivity;
    crate::chat::write_local(&s.path, &config)?;
    *s.config.lock().unwrap() = config;
    *s.config_error.lock().unwrap() = None;
    s.revision.fetch_add(1, Ordering::SeqCst);
    *s.retry_after.lock().unwrap() = None;
    s.failures.store(0, Ordering::SeqCst);
    s.status.lock().unwrap().error.clear();
    if restart {
        s.worker.lock().unwrap().take();
    }
    sync(window.app_handle());
    let _ = window
        .app_handle()
        .emit_to("dashboard", "wake-settings-changed", ());
    Ok(s.view())
}
/// Tries again now after a failed attempt to prepare the wake word model.
#[tauri::command]
pub(crate) fn wake_retry(window: WebviewWindow) -> Result<Value, String> {
    access(&window)?;
    let s = window.state::<Service>();
    if s.download.lock().unwrap().is_some() {
        s.retry.notify_one();
    } else {
        ensure(window.app_handle(), true);
    }
    Ok(s.view())
}

/// The wake word model is part of Buzu: checked a little after launch and
/// fetched in the background when it is missing.
pub fn prepare_model_on_launch(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        ensure(&app, false);
    });
}

/// Makes sure the pinned wake word model is on this PC, fetching it again if it
/// goes missing or fails its checksum. One run at a time; shutdown cancels it.
pub(crate) fn ensure(app: &AppHandle, full: bool) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    let (cancel, receiver) = watch::channel(false);
    {
        let mut slot = s.download.lock().unwrap();
        if slot.is_some() {
            return;
        }
        *slot = Some(cancel);
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        prepare_model(&app, full, receiver).await;
        let own = app.clone();
        tauri::async_runtime::spawn(async move { prepare_own_model(&own).await });
        if let Some(s) = app.try_state::<Service>() {
            *s.download.lock().unwrap() = None;
            s.failures.store(0, Ordering::SeqCst);
            *s.retry_after.lock().unwrap() = None;
        }
        sync(&app);
        let _ = app.emit_to("dashboard", "wake-settings-changed", ());
    });
}

/// Store builds: fetch the trained "Buzu" classifier once. Until it arrives
/// (or if it can't), the keyword spotter listens instead.
/// The trained "Buzu" classifier is core: fetched on first run, and again if
/// it goes missing or fails its checksum (1, 5, 30 minutes, then every 6 hours
/// while Buzu runs). The keyword spotter listens until it arrives. A build
/// from the source tree copies the local file instead.
async fn prepare_own_model(app: &AppHandle) {
    const RETRY: [u64; 4] = [60, 300, 1800, 21_600];
    let mut attempt = 0;
    loop {
        let Some(s) = app.try_state::<Service>() else {
            return;
        };
        let folder = s.models.clone();
        let fine = tauri::async_runtime::spawn_blocking({
            let folder = folder.clone();
            move || oww::verified(&folder) || oww::copy_from_source(&folder)
        })
        .await
        .unwrap_or(false);
        if fine && attempt == 0 {
            return;
        }
        let result = if fine {
            Ok(())
        } else {
            let client = app.state::<crate::speech::Service>().client.clone();
            oww::download(&client, &folder).await
        };
        match result {
            Ok(()) => {
                // Restart listening with the own model.
                s.worker.lock().unwrap().take();
                sync(app);
                return;
            }
            Err(error) => crate::problem_report::warn("wake", error),
        }
        let wait = RETRY[attempt.min(RETRY.len() - 1)];
        attempt += 1;
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

async fn prepare_model(app: &AppHandle, full: bool, mut cancel: watch::Receiver<bool>) {
    let mut attempt = 0;
    loop {
        let Some(s) = app.try_state::<Service>() else {
            return;
        };
        let folder = s.models.clone();
        let fine = tauri::async_runtime::spawn_blocking(move || {
            if full {
                model::verify(&folder).is_ok()
            } else {
                model::present(&folder)
            }
        })
        .await
        .unwrap_or(false);
        if fine || *cancel.borrow() {
            *s.prepare_error.lock().unwrap() = None;
            return;
        }
        s.download_received.store(0, Ordering::SeqCst);
        s.worker.lock().unwrap().take();
        sync(app);
        let _ = app.emit_to("dashboard", "wake-settings-changed", ());
        let client = app.state::<crate::speech::Service>().client.clone();
        let progress_app = app.clone();
        let result = model::download(&client, s.models.clone(), &mut cancel, move |received| {
            progress_app
                .state::<Service>()
                .download_received
                .store(received, Ordering::SeqCst);
            let _ = progress_app.emit_to(
                "dashboard",
                "wake-download",
                json!({"received": received, "total": model::ARCHIVE_SIZE}),
            );
        })
        .await;
        match result {
            Ok(()) => {
                *s.prepare_error.lock().unwrap() = None;
                return;
            }
            Err(message) => {
                if *cancel.borrow() {
                    return;
                }
                crate::problem_report::warn("wake", format!("preparing the model: {message}"));
                *s.prepare_error.lock().unwrap() = Some(message);
                let _ = app.emit_to("dashboard", "wake-settings-changed", ());
                let wait = crate::tts::retry_after(attempt);
                attempt += 1;
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {}
                    _ = s.retry.notified() => {}
                    _ = cancel.changed() => return,
                }
            }
        }
    }
}
/// The companion reports Buzu's own voice so the listener never hears it.
#[tauri::command]
pub(crate) fn wake_voice(window: WebviewWindow, playing: bool) -> Result<(), String> {
    crate::companion_only(&window)?;
    let s = window.state::<Service>();
    if s.voice_playing.swap(playing, Ordering::SeqCst) != playing {
        sync(window.app_handle());
    }
    Ok(())
}
/// Listens for "Buzu" for 15 seconds and reports whether it was heard; a test
/// never records a request.
#[tauri::command]
pub(crate) fn wake_test(window: WebviewWindow) -> Result<(), String> {
    access(&window)?;
    let app = window.app_handle().clone();
    let s = window.state::<Service>();
    *s.testing.lock().unwrap() = Some(Instant::now() + Duration::from_secs(15));
    s.failures.store(0, Ordering::SeqCst);
    *s.retry_after.lock().unwrap() = None;
    if let Some(reason) = blocker(&app) {
        *s.testing.lock().unwrap() = None;
        return Err(format!("Buzu can’t listen right now: {reason}."));
    }
    // A test restarts the listener so the new attempt starts promptly.
    if !s.config().wake_word {
        s.worker.lock().unwrap().take();
    }
    sync(&app);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(15)).await;
        let s = handle.state::<Service>();
        let expired = {
            let mut testing = s.testing.lock().unwrap();
            let expired = testing.is_some_and(|until| Instant::now() >= until);
            if expired {
                *testing = None;
            }
            expired
        };
        if expired {
            let _ = handle.emit_to("dashboard", "wake-test", json!({"heard": false}));
            if !s.config().wake_word {
                s.worker.lock().unwrap().take();
            }
            sync(&handle);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_installs_listen_but_existing_defaults_stay_off() {
        let fresh = Config::fresh();
        assert!(fresh.wake_word && fresh.sensitivity == Sensitivity::High && fresh.cue_sound);
        assert_eq!(fresh.deny_list, Config::default().deny_list);
        assert!(!Config::default().wake_word);
    }
    #[test]
    fn defaults_are_off_with_password_managers_and_banking_blocked() {
        let config = Config::default();
        assert!(!config.wake_word);
        assert_eq!(config.sensitivity, Sensitivity::Normal);
        assert!(config.denies("1Password.exe", "Vault"));
        assert!(config.denies("chrome.exe", "My Bank – Online Banking"));
        assert!(config.denies("msedge.exe", "PayPal: Summary"));
        assert!(!config.denies("explorer.exe", "Downloads"));
        assert!(!config.denies("code.exe", "main.rs - Buzu"));
    }
    #[test]
    fn deny_list_is_trimmed_deduplicated_and_bounded() {
        let config = Config {
            deny_list: vec![
                "  Bank ".into(),
                "bank".into(),
                "".into(),
                "MyVault.EXE".into(),
            ],
            ..Default::default()
        }
        .validated()
        .unwrap();
        assert_eq!(config.deny_list, vec!["bank", "myvault.exe"]);
        assert!(config.denies("myvault.exe", ""));
        assert!(!config.denies("notmyvault.exe", ""));
        let long = Config {
            deny_list: vec!["x".repeat(65)],
            ..Default::default()
        };
        assert!(long.validated().is_err());
        let many = Config {
            deny_list: (0..41).map(|i| format!("app{i}")).collect(),
            ..Default::default()
        };
        assert!(many.validated().is_err());
    }
    #[test]
    fn damaged_settings_keep_the_wake_word_off() {
        let root = std::env::temp_dir().join(format!("buzu-wake-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("assistant.json"),
            b"{\"wakeWord\":true,\"unknown\":1}",
        )
        .unwrap();
        let service = Service::new(root.clone());
        assert!(!service.config().wake_word);
        assert!(service.config_error.lock().unwrap().is_some());
        fs::remove_dir_all(root).unwrap();
    }
}
