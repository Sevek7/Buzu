mod catalog;
mod chunking;
pub mod download;
pub(crate) mod process;
pub mod worker;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::watch;
const VOICE_SHORTCUT: &str = "Ctrl+`";

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ShortcutMode {
    #[default]
    Toggle,
    Hold,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub model: String,
    pub quant: String,
    pub language: String,
    pub device: Option<String>,
    pub shortcut: String,
    pub shortcut_enabled: bool,
    pub shortcut_mode: ShortcutMode,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            model: "whisper-small".into(),
            quant: "Q8_0".into(),
            language: "auto".into(),
            device: None,
            shortcut: VOICE_SHORTCUT.into(),
            shortcut_enabled: true,
            shortcut_mode: ShortcutMode::Toggle,
        }
    }
}
impl Config {
    fn validate(&self) -> Result<(), String> {
        let m = catalog::model(&self.model)?;
        if m.role != "asr" {
            return Err("Select a speech recognition model".into());
        }
        catalog::file(&self.model, &self.quant)?;
        if !catalog::supports(m, &self.language) {
            return Err("This speech model does not support the selected language".into());
        }
        if self
            .device
            .as_ref()
            .is_some_and(|s| s.len() > 512 || s.chars().any(char::is_control))
        {
            return Err("Invalid microphone device".into());
        }
        if crate::island::parse_shortcut(&self.shortcut).is_none() {
            return Err("Use Ctrl, Alt or Win with a supported key".into());
        }
        Ok(())
    }
}
fn read_config(bytes: &[u8]) -> Option<Config> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let legacy = value.get("shortcutMode").is_none();
    let mut config: Config = serde_json::from_value(value).ok()?;
    if legacy {
        config.shortcut = VOICE_SHORTCUT.into();
        config.shortcut_enabled = true;
    }
    config.validate().ok()?;
    Some(config)
}
#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub id: u64,
    pub phase: String,
    pub seconds: u32,
    pub text: String,
    pub error: String,
    pub hotkey_mode: Option<ShortcutMode>,
    pub send_requested: bool,
}
impl Default for Status {
    fn default() -> Self {
        Self {
            id: 0,
            phase: "idle".into(),
            seconds: 0,
            text: String::new(),
            error: String::new(),
            hotkey_mode: None,
            send_requested: false,
        }
    }
}
impl Status {
    fn take_hotkey_text(&mut self, id: u64) -> Option<String> {
        if self.id != id
            || self.phase != "ready"
            || self.hotkey_mode.is_none()
            || !self.send_requested
        {
            return None;
        }
        let text = std::mem::take(&mut self.text);
        *self = Self::default();
        Some(text)
    }
}
struct Active {
    id: u64,
    process: process::Owned,
    _done: watch::Sender<()>,
}
pub struct Service {
    config: Mutex<Config>,
    config_error: Mutex<Option<String>>,
    revision: AtomicU64,
    root: PathBuf,
    pub models: PathBuf,
    pub client: reqwest::Client,
    pub gate: Mutex<()>,
    active: Mutex<Option<Active>>,
    status: Mutex<Status>,
    serial: AtomicU64,
    pub download: Mutex<Option<watch::Sender<bool>>>,
    pub download_progress: Mutex<Option<Value>>,
    key: Mutex<Option<(u32, String)>>,
}
impl Service {
    pub fn new(root: PathBuf) -> Result<Self, String> {
        let path = root.join("speech.json");
        let (config, error) = if path.exists() {
            match fs::read(&path).ok().and_then(|b| read_config(&b)) {
                Some(c) => (c, None),
                None => (
                    Config::default(),
                    Some(
                        "Speech settings are damaged. Review and save them before recording."
                            .into(),
                    ),
                ),
            }
        } else {
            (Config::default(), None)
        };
        // A development checkout keeps large downloads beside the project. Installed
        // copies use their own writable application data directory.
        let models = crate::runtime_paths::checkout()
            .map(|project| project.join(".runtime/speech/models"))
            .unwrap_or_else(|| root.join("models"));
        Ok(Self {
            config: Mutex::new(config),
            config_error: Mutex::new(error),
            revision: AtomicU64::new(0),
            models,
            root,
            gate: Mutex::new(()),
            active: Mutex::new(None),
            status: Mutex::new(Status::default()),
            serial: AtomicU64::new(0),
            download: Mutex::new(None),
            download_progress: Mutex::new(None),
            key: Mutex::new(None),
            client: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::custom(|a| {
                    if a.previous().len() >= 5 || a.url().scheme() != "https" {
                        a.stop()
                    } else {
                        a.follow()
                    }
                }))
                .connect_timeout(Duration::from_secs(10))
                .read_timeout(Duration::from_secs(20))
                .timeout(Duration::from_secs(3600))
                .build()
                .map_err(|_| "Cannot create speech downloader")?,
        })
    }
    pub fn busy(&self) -> bool {
        self.active.lock().unwrap().is_some()
    }
    pub(crate) fn awaiting_hotkey_transcript(&self, id: u64) -> bool {
        let state = self.status.lock().unwrap();
        state.id == id
            && state.hotkey_mode.is_some()
            && state.send_requested
            && matches!(
                state.phase.as_str(),
                "starting" | "recording" | "processing"
            )
    }
    pub fn idle(&self) -> Result<(), String> {
        if self.busy() {
            Err("Finish or cancel voice input first".into())
        } else {
            Ok(())
        }
    }
    fn emit(&self, app: &AppHandle) {
        let state = self.status.lock().unwrap().clone();
        let _ = app.emit_to("companion", "speech-state", &state);
        let _ = app.emit_to("island", "speech-state", state);
    }
    pub fn cancel(&self, app: &AppHandle) {
        let _gate = self.gate.lock().unwrap();
        let active = self.active.lock().unwrap().take();
        let mut state = self.status.lock().unwrap();
        if active.is_none() && state.phase == "idle" {
            return;
        }
        drop(active);
        *state = Status::default();
        drop(state);
        self.emit(app);
    }
    pub fn shutdown(&self) {
        if let Some(c) = self.download.lock().unwrap().as_ref() {
            let _ = c.send(true);
        }
        self.active.lock().unwrap().take();
    }
    fn view(&self) -> Value {
        let config = self.config.lock().unwrap().clone();
        json!({"config":config,"revision":self.revision.load(Ordering::SeqCst),"error":*self.config_error.lock().unwrap(),"busy":self.busy(),"downloading":self.download.lock().unwrap().is_some(),"downloadProgress":*self.download_progress.lock().unwrap(),"benchmarkSource":catalog::benchmark_source(),"vadBytes":if download::valid(&self.models.join(&catalog::vad().filename),catalog::vad()){catalog::vad().size}else{0},"shortcutAvailable":self.key.lock().unwrap().is_some(),"attribution":include_str!("../../../licenses/Speech-THIRD-PARTY-NOTICES.md"),"engine":"transcribe.cpp 0.4.2 · CPU","vadReady":download::valid(&self.models.join(&catalog::vad().filename),catalog::vad()),"models":catalog::all().iter().filter(|m|m.role=="asr").map(|m|json!({"id":m.id,"name":m.name,"description":m.description,"family":m.family,"languages":m.languages,"license":m.license,"repository":m.repository,"curated":m.curated,"quant":m.quant,"benchmarks":m.benchmarks,"capabilities":m.capabilities,"files":m.files.iter().map(|(q,f)|(q,json!({"size":f.size,"installed":download::valid(&self.models.join(&f.filename),f)}))).collect::<std::collections::BTreeMap<_,_>>()})).collect::<Vec<_>>()})
    }
    fn start(&self, app: &AppHandle, hotkey_mode: Option<ShortcutMode>) -> Result<u64, String> {
        let _gate = self.gate.lock().unwrap();
        self.idle()?;
        allowed(app)?;
        if self.download.lock().unwrap().is_some() {
            return Err("Wait for the speech model download to finish".into());
        }
        if let Some(error) = self.config_error.lock().unwrap().as_ref() {
            return Err(error.clone());
        }
        let c = self.config.lock().unwrap().clone();
        c.validate()?;
        let f = catalog::file(&c.model, &c.quant)?;
        if !download::valid(&self.models.join(&f.filename), f)
            || !download::valid(&self.models.join(&catalog::vad().filename), catalog::vad())
        {
            return Err("Download your speech model in Settings → Voice & Audio first".into());
        }
        let id = self.serial.fetch_add(1, Ordering::SeqCst) + 1;
        let mut command =
            Command::new(std::env::current_exe().map_err(|_| "Cannot locate speech worker")?);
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
            .map_err(|_| "Cannot start the speech worker")?;
        let mut owned = process::Owned::new(child)?;
        let stdout = owned
            .child
            .stdout
            .take()
            .ok_or("Speech worker output missing")?;
        let input = worker::Input {
            model: self.models.join(&f.filename),
            vad: self.models.join(&catalog::vad().filename),
            language: c.language,
            device: c.device,
            pcm: None,
            model_id: c.model,
            quant: c.quant,
        };
        let bytes = serde_json::to_vec(&input).map_err(|_| "Cannot prepare voice input")?;
        let pipe = owned
            .child
            .stdin
            .as_mut()
            .ok_or("Speech worker input missing")?;
        pipe.write_all(&bytes)
            .and_then(|_| pipe.write_all(b"\n"))
            .and_then(|_| pipe.flush())
            .map_err(|_| "Cannot initialize speech worker")?;
        let (done, mut finished) = watch::channel(());
        *self.status.lock().unwrap() = Status {
            id,
            phase: "starting".into(),
            seconds: 0,
            text: String::new(),
            error: String::new(),
            hotkey_mode,
            send_requested: false,
        };
        *self.active.lock().unwrap() = Some(Active {
            id,
            process: owned,
            _done: done,
        });
        self.emit(app);
        if hotkey_mode.is_some() {
            crate::chat::prepare_local_runtime(app);
        }
        let handle = app.clone();
        std::thread::spawn(move || {
            let mut input = BufReader::new(stdout);
            loop {
                let mut line = String::new();
                match Read::by_ref(&mut input).take(65_536).read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    _ => {}
                }
                if line.len() >= 65_536 {
                    break;
                }
                let Some(raw) = line.strip_prefix("BUZU_SPEECH:") else {
                    continue;
                };
                let Ok(event) = serde_json::from_str::<worker::Event>(raw.trim()) else {
                    continue;
                };
                let terminal = matches!(
                    event,
                    worker::Event::Ready { .. } | worker::Event::Error { .. }
                );
                if let Some(s) = handle.try_state::<Service>() {
                    let _gate = s.gate.lock().unwrap();
                    if s.active.lock().unwrap().as_ref().is_none_or(|a| a.id != id) {
                        return;
                    }
                    let mut state = s.status.lock().unwrap();
                    match event {
                        worker::Event::Recording { seconds } => {
                            state.phase = "recording".into();
                            state.seconds = seconds.min(worker::MAX_SECONDS as u32);
                        }
                        worker::Event::Processing => state.phase = "processing".into(),
                        worker::Event::Ready { text } => {
                            state.phase = "ready".into();
                            state.text = text;
                        }
                        worker::Event::Error { message } => {
                            state.phase = "error".into();
                            state.error = message;
                        }
                    }
                    drop(state);
                    if terminal {
                        s.active.lock().unwrap().take();
                    }
                    s.emit(&handle);
                    if terminal {
                        return;
                    }
                } else {
                    return;
                }
            }
            if let Some(s) = handle.try_state::<Service>() {
                let _gate = s.gate.lock().unwrap();
                let mut slot = s.active.lock().unwrap();
                if slot.as_ref().is_some_and(|a| a.id == id) {
                    slot.take();
                    let mut state = s.status.lock().unwrap();
                    state.phase = "error".into();
                    state.error =
                        "Speech worker stopped unexpectedly. Try again or choose another model."
                            .into();
                    drop(state);
                    drop(slot);
                    s.emit(&handle);
                }
            }
        });
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::select! {biased;_=finished.changed()=>return,_=tokio::time::sleep(Duration::from_secs(240))=>{}}
            if let Some(s) = handle.try_state::<Service>() {
                let _gate = s.gate.lock().unwrap();
                let mut slot = s.active.lock().unwrap();
                if slot.as_ref().is_some_and(|a| a.id == id) {
                    slot.take();
                    let mut state = s.status.lock().unwrap();
                    state.phase = "error".into();
                    state.error =
                        "Voice input timed out. Try a shorter recording or a smaller model.".into();
                    drop(state);
                    drop(slot);
                    s.emit(&handle);
                }
            }
        });
        Ok(id)
    }
    fn stop(&self, app: &AppHandle, expected: Option<u64>) -> Result<(), String> {
        let _gate = self.gate.lock().unwrap();
        let mut state = self.status.lock().unwrap();
        if expected.is_some_and(|id| state.id != id) || state.send_requested {
            return Ok(());
        }
        if matches!(state.phase.as_str(), "starting" | "recording") {
            let mut slot = self.active.lock().unwrap();
            slot.as_mut()
                .ok_or("No recording is active")?
                .process
                .child
                .stdin
                .as_mut()
                .ok_or("Microphone control is unavailable")?
                .write_all(b"stop\n")
                .map_err(|_| "Cannot stop microphone")?;
        } else if state.hotkey_mode.is_none()
            || !matches!(state.phase.as_str(), "processing" | "ready")
        {
            return Err("Transcription is already running. Use Cancel to stop it.".into());
        }
        state.send_requested = state.hotkey_mode.is_some();
        let confirmed = state.send_requested && state.phase != "ready";
        let id = state.id;
        drop(state);
        self.emit(app);
        if confirmed {
            crate::chat::prepare_confirmed_voice(app, id);
        }
        Ok(())
    }
}
fn allowed(app: &AppHandle) -> Result<(), String> {
    let s = crate::snapshot(app);
    if s.settings.companion.privacy
        || !s.visible
        || s.paused
        || s.suspended
        || s.peeked
        || crate::host(app).entrance.active()
    {
        return Err("Show and resume Buzu, and turn Privacy Shield off before recording".into());
    }
    if app.state::<crate::chat::ChatService>().busy() {
        return Err("Wait for the current chat reply or press Stop before recording".into());
    }
    Ok(())
}
pub fn access(window: &WebviewWindow, capture: bool) -> Result<(), String> {
    crate::settings_window(window)?;
    if capture && !matches!(window.label(), "companion" | "island") {
        return Err("Start voice input from Buzu's island".into());
    }
    Ok(())
}
#[tauri::command]
pub fn speech_settings(window: WebviewWindow) -> Result<Value, String> {
    access(&window, false)?;
    Ok(window.state::<Service>().view())
}
#[tauri::command]
pub fn speech_state(window: WebviewWindow) -> Result<Status, String> {
    access(&window, true)?;
    Ok(window.state::<Service>().status.lock().unwrap().clone())
}
#[tauri::command]
pub fn speech_configure(
    window: WebviewWindow,
    config: Config,
    revision: u64,
) -> Result<Value, String> {
    access(&window, false)?;
    config.validate()?;
    let app = window.app_handle();
    let s = window.state::<Service>();
    let _gate = s.gate.lock().unwrap();
    s.idle()?;
    if revision != s.revision.load(Ordering::SeqCst) {
        return Err("Speech settings changed in another window. Reload and try again.".into());
    }
    let old = s.config.lock().unwrap().clone();
    set_hotkey(app, &config)?;
    if let Err(e) = crate::chat::write_local(&s.root.join("speech.json"), &config) {
        let _ = set_hotkey(app, &old);
        return Err(e);
    }
    *s.config.lock().unwrap() = config;
    *s.config_error.lock().unwrap() = None;
    s.revision.fetch_add(1, Ordering::SeqCst);
    let _ = app.emit("speech-models-changed", ());
    Ok(s.view())
}
#[tauri::command]
pub fn speech_devices(window: WebviewWindow) -> Result<Value, String> {
    access(&window, false)?;
    handy_recorder::list_input_devices()
        .map(|list| {
            json!(list
                .into_iter()
                .filter(|d| !d.is_monitor)
                .map(|d| json!({"id":d.id,"name":d.name,"default":d.is_default}))
                .collect::<Vec<_>>())
        })
        .map_err(|e| format!("Cannot list microphones: {e}"))
}
#[tauri::command]
pub fn speech_start(window: WebviewWindow) -> Result<(), String> {
    access(&window, true)?;
    window
        .state::<Service>()
        .start(window.app_handle(), None)
        .map(|_| ())
}
#[tauri::command]
pub fn speech_stop(window: WebviewWindow) -> Result<(), String> {
    access(&window, true)?;
    window.state::<Service>().stop(window.app_handle(), None)
}
#[tauri::command]
pub fn speech_take_hotkey(window: WebviewWindow, id: u64) -> Result<Option<String>, String> {
    access(&window, true)?;
    let app = window.app_handle();
    let s = window.state::<Service>();
    let _gate = s.gate.lock().unwrap();
    let owner = if crate::snapshot(app).desktop.mode == "floating" {
        "island"
    } else {
        "companion"
    };
    if window.label() != owner {
        return Ok(None);
    }
    allowed(app)?;
    let mut state = s.status.lock().unwrap();
    let text = state.take_hotkey_text(id);
    drop(state);
    if text.is_some() {
        s.emit(app);
    }
    Ok(text)
}
#[tauri::command]
pub fn speech_cancel(window: WebviewWindow) -> Result<(), String> {
    access(&window, true)?;
    window.state::<Service>().cancel(window.app_handle());
    Ok(())
}
#[tauri::command]
pub fn speech_delete(window: WebviewWindow, id: String, quant: String) -> Result<(), String> {
    access(&window, false)?;
    let s = window.state::<Service>();
    let _gate = s.gate.lock().unwrap();
    s.idle()?;
    if s.download.lock().unwrap().is_some() {
        return Err("Cancel the current speech download first".into());
    }
    let f = catalog::file(&id, &quant)?;
    if catalog::model(&id)?.role != "asr" {
        return Err("Cannot remove shared VAD through this action".into());
    }
    let p = s.models.join(&f.filename);
    if p.exists() {
        fs::remove_file(p).map_err(|_| "Cannot delete speech model")?;
    }
    let _ = window.app_handle().emit("speech-models-changed", ());
    Ok(())
}
fn set_hotkey(app: &AppHandle, c: &Config) -> Result<(), String> {
    #[cfg(windows)]
    {
        let window = app
            .get_webview_window("companion")
            .ok_or("Buzu window is unavailable")?;
        let s = app.state::<Service>();
        let mut key = s.key.lock().unwrap();
        if c.shortcut_enabled {
            if crate::island::parse_shortcut(&c.shortcut)
                == crate::island::parse_shortcut(&crate::snapshot(app).settings.island.shortcut)
            {
                return Err("Choose a voice shortcut different from Open island".into());
            }
            if key.as_ref().is_some_and(|(_, chord)| chord == &c.shortcut) {
                return Ok(());
            }
            let next = if key.as_ref().is_some_and(|(id, _)| *id == 5) {
                6
            } else {
                5
            };
            crate::windows_lifecycle::register_shortcut(&window, next, &c.shortcut)?;
            if let Some((old, _)) = key.take() {
                crate::windows_lifecycle::unregister_shortcut(&window, old);
            }
            *key = Some((next, c.shortcut.clone()));
        } else if let Some((old, _)) = key.take() {
            crate::windows_lifecycle::unregister_shortcut(&window, old);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (app, c);
        Err("Global voice shortcut is currently Windows-only".into())
    }
}
pub fn register(app: &AppHandle) {
    if let Some(s) = app.try_state::<Service>() {
        let c = s.config.lock().unwrap().clone();
        if c.shortcut_enabled {
            if let Err(error) = set_hotkey(app, &c) {
                eprintln!("Buzu voice shortcut: {error}");
            }
        }
    }
}
pub fn conflicts(app: &AppHandle, chord: &str) -> bool {
    app.try_state::<Service>().is_some_and(|s| {
        let registered = s.key.lock().unwrap();
        registered.as_ref().is_some_and(|(_, saved)| {
            crate::island::parse_shortcut(chord) == crate::island::parse_shortcut(saved)
        })
    })
}
pub fn shortcut(app: &AppHandle, id: u32) -> bool {
    let Some(s) = app.try_state::<Service>() else {
        return false;
    };
    if s.key
        .lock()
        .unwrap()
        .as_ref()
        .is_none_or(|(key, _)| *key != id)
    {
        return false;
    }
    let config = s.config.lock().unwrap().clone();
    if !config.shortcut_enabled {
        return true;
    }
    if crate::host(app).entrance.active() {
        return true;
    }
    let action = || -> Result<(), String> {
        let state = s.status.lock().unwrap().clone();
        if state.hotkey_mode == Some(ShortcutMode::Toggle)
            && matches!(
                state.phase.as_str(),
                "starting" | "recording" | "processing" | "ready"
            )
        {
            s.stop(app, Some(state.id))?;
        } else if !s.busy() && !(state.phase == "ready" && state.send_requested) {
            let current = crate::snapshot(app);
            if !current.settings.companion.privacy
                && !current.suspended
                && !current.paused
                && (!current.visible || current.peeked)
            {
                crate::show(app)?;
            }
            allowed(app)?;
            crate::set_panel(app, true, true)?;
            let _ = app.emit("desktop-tab", "mic");
            let recording = s.start(app, Some(config.shortcut_mode))?;
            #[cfg(windows)]
            if config.shortcut_mode == ShortcutMode::Hold {
                watch_release(app.clone(), recording, &config.shortcut);
            }
            #[cfg(not(windows))]
            let _ = recording;
        }
        Ok(())
    };
    if let Err(e) = action() {
        crate::report(app, e);
    }
    true
}

#[cfg(windows)]
fn watch_release(app: AppHandle, id: u64, chord: &str) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let Some((modifiers, key)) = crate::island::parse_shortcut(chord) else {
        return;
    };
    let down = move || {
        let pressed = |key| unsafe { GetAsyncKeyState(key) < 0 };
        pressed(key as i32)
            && (modifiers & 2 == 0 || pressed(0x11))
            && (modifiers & 1 == 0 || pressed(0x12))
            && (modifiers & 4 == 0 || pressed(0x10))
            && (modifiers & 8 == 0 || pressed(0x5b) || pressed(0x5c))
    };
    tauri::async_runtime::spawn(async move {
        let deadline = std::time::Instant::now() + Duration::from_secs(240);
        let s = app.state::<Service>();
        loop {
            {
                let state = s.status.lock().unwrap();
                if state.id != id || state.send_requested || state.phase == "error" {
                    return;
                }
            }
            if !down() {
                if let Err(error) = s.stop(&app, Some(id)) {
                    crate::report(&app, error);
                }
                return;
            }
            if std::time::Instant::now() >= deadline {
                return;
            }
            tokio::time::sleep(Duration::from_millis(16)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_voice_preferences_keep_the_model_and_enable_the_new_binding() {
        let config =
            read_config(br#"{"language":"ar","shortcut":"Ctrl+Alt+V","shortcutEnabled":false}"#)
                .unwrap();
        assert_eq!(config.shortcut, VOICE_SHORTCUT);
        assert!(config.shortcut_enabled);
        assert_eq!(config.language, "ar");
        let saved = Config {
            shortcut_mode: ShortcutMode::Hold,
            shortcut_enabled: false,
            ..config
        };
        assert_eq!(
            read_config(&serde_json::to_vec(&saved).unwrap()),
            Some(saved)
        );
    }
    #[test]
    fn shortcut_transcript_needs_its_finish_gesture_and_can_be_consumed_once() {
        let mut state = Status {
            id: 7,
            phase: "ready".into(),
            text: "Voice request".into(),
            hotkey_mode: Some(ShortcutMode::Hold),
            ..Default::default()
        };
        assert!(state.take_hotkey_text(7).is_none());
        state.send_requested = true;
        assert!(state.take_hotkey_text(6).is_none());
        assert_eq!(state.take_hotkey_text(7).as_deref(), Some("Voice request"));
        assert!(state.take_hotkey_text(7).is_none());
    }
    #[test]
    fn validates_model_language_and_bounded_shortcut() {
        let mut c = Config::default();
        assert!(c.validate().is_ok());
        c.language = "ar".into();
        assert!(c.validate().is_ok());
        c.model = "parakeet-unified-en-0.6b".into();
        assert!(c.validate().is_err());
        c.language = "auto".into();
        assert!(c.validate().is_ok());
        c.shortcut = "A".into();
        assert!(c.validate().is_err());
        c.shortcut = "Ctrl+Alt+V".into();
        c.model = "silero-vad-v6.2".into();
        c.quant = "F32".into();
        assert!(c.validate().is_err());
    }
    #[test]
    fn damaged_config_does_not_break_character_startup() {
        let root = std::env::temp_dir().join(format!("buzu-speech-policy-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("speech.json"), "broken").unwrap();
        let service = Service::new(root.clone()).unwrap();
        assert!(service.config_error.lock().unwrap().is_some());
        assert!(!service.busy());
        fs::remove_file(root.join("speech.json")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
