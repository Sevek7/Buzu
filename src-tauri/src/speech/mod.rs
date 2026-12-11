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
const DICTATION_SHORTCUT: &str = "Ctrl+Alt+D";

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
    /// Dictation into any app (opt-in): its own shortcut types the transcript
    /// into the window in front.
    pub dictation_enabled: bool,
    pub dictation_shortcut: String,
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
            // On by default since 10 December 2026: the user expected
            // Ctrl+Alt+D to work without finding the switch first.
            dictation_enabled: true,
            dictation_shortcut: DICTATION_SHORTCUT.into(),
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
        let dictation = crate::island::parse_shortcut(&self.dictation_shortcut);
        if dictation.is_none() {
            return Err("Use Ctrl, Alt or Win with a supported key for dictation".into());
        }
        if self.dictation_enabled
            && self.shortcut_enabled
            && dictation == crate::island::parse_shortcut(&self.shortcut)
        {
            return Err("Choose a dictation shortcut different from the voice shortcut".into());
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
    /// Started by "Hey Buzu": the request ends at the end of speech.
    pub wake: bool,
    /// Dictation: the text is typed into the app in front, not sent to chat.
    pub dictation: bool,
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
            wake: false,
            dictation: false,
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
    dictation_key: Mutex<Option<(u32, String)>>,
    dictation_target: Mutex<Option<crate::dictation::Target>>,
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
            dictation_key: Mutex::new(None),
            dictation_target: Mutex::new(None),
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
    /// Recording, transcribing, or holding a finished request for the chat.
    pub(crate) fn holding(&self) -> bool {
        if self.busy() {
            return true;
        }
        let state = self.status.lock().unwrap();
        state.phase == "ready" && state.send_requested
    }
    /// A request can be recorded and transcribed (model and VAD downloaded).
    pub(crate) fn command_ready(&self) -> bool {
        if self.config_error.lock().unwrap().is_some() || self.download.lock().unwrap().is_some() {
            return false;
        }
        let c = self.config.lock().unwrap().clone();
        catalog::file(&c.model, &c.quant).is_ok_and(|f| {
            download::valid(&self.models.join(&f.filename), f)
                && download::valid(&self.models.join(&catalog::vad().filename), catalog::vad())
        })
    }
    pub(crate) fn device(&self) -> Option<String> {
        self.config.lock().unwrap().device.clone()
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
        crate::wake::sync(app);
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
        self.dictation_target.lock().unwrap().take();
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
    fn start(
        &self,
        app: &AppHandle,
        hotkey_mode: Option<ShortcutMode>,
        wake: bool,
        dictation: bool,
    ) -> Result<u64, String> {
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
            // English only for now: "auto" let Whisper hear English as
            // Arabic (or other languages). A language chosen in Settings stays.
            language: if c.language == "auto" && !crate::chat::ARABIC {
                "en".into()
            } else {
                c.language
            },
            device: c.device,
            pcm: None,
            model_id: c.model,
            quant: c.quant,
            auto_stop: wake || dictation,
            skip_ms: if wake { worker::WAKE_SKIP_MS } else { 0 },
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
            wake,
            dictation,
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
                // Levels only feed the island's bar: no status change or wake sync.
                if let worker::Event::Level { rms } = event {
                    if handle.try_state::<Service>().is_some_and(|s| {
                        s.active
                            .lock()
                            .unwrap()
                            .as_ref()
                            .is_some_and(|a| a.id == id)
                    }) && rms.is_finite()
                    {
                        let _ = handle.emit_to("companion", "speech-level", rms);
                        let _ = handle.emit_to("island", "speech-level", rms);
                    }
                    continue;
                }
                let terminal = matches!(
                    event,
                    worker::Event::Ready { .. }
                        | worker::Event::Error { .. }
                        | worker::Event::Silent
                );
                let mut confirmed = None;
                let mut dictated = None;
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
                        worker::Event::Processing => {
                            state.phase = "processing".into();
                            // "Hey Buzu" ends at the end of speech: that is its send gesture.
                            if state.wake && !state.send_requested {
                                state.send_requested = true;
                                confirmed = Some(state.id);
                            }
                        }
                        worker::Event::Silent => {
                            // "I didn't catch that" in the island, then it collapses.
                            if state.wake {
                                let _ = handle.emit_to("companion", "speech-silent", ());
                                let _ = handle.emit_to("island", "speech-silent", ());
                            }
                            *state = Status::default()
                        }
                        worker::Event::Level { .. } => {}
                        worker::Event::Ready { text } if state.dictation => {
                            // Typed straight into the app; never kept or shown for chat.
                            *state = Status::default();
                            dictated = Some(text);
                        }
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
                    if let Some(id) = confirmed {
                        crate::chat::prepare_confirmed_voice(&handle, id);
                    }
                    if let Some(text) = dictated {
                        let target = s.dictation_target.lock().unwrap().take();
                        type_dictation(&handle, target, &text);
                    }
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
/// "Hey Buzu" was heard: record the request without taking focus from the
/// app the user is working in. The island shows it as the compact Listening
/// pill (an open panel switches to Voice). Press the voice shortcut to finish
/// early, or cancel from the island.
pub(crate) fn start_from_wake(app: &AppHandle) -> Result<u64, String> {
    let s = app.state::<Service>();
    allowed(app)?;
    // A new request interrupts Buzu, and his voice gets ready for the answer.
    crate::tts::stop(app);
    crate::tts::prepare(app, false);
    let id = s.start(app, Some(ShortcutMode::Toggle), true, false)?;
    crate::assistant::begin(app);
    Ok(id)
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
    crate::tts::stop(window.app_handle());
    crate::tts::prepare(window.app_handle(), false);
    window
        .state::<Service>()
        .start(window.app_handle(), None, false, false)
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
    if let Some(text) = &text {
        crate::assistant::arm(app, text);
        crate::tts::arm(app, text);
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
            // An unchanged voice shortcut stays as it is; the dictation one
            // below is still checked (returning here left dictation unregistered
            // when it was switched on later).
            if !key.as_ref().is_some_and(|(_, chord)| chord == &c.shortcut) {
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
            }
        } else if let Some((old, _)) = key.take() {
            crate::windows_lifecycle::unregister_shortcut(&window, old);
        }
        drop(key);
        let mut dictation = s.dictation_key.lock().unwrap();
        if c.dictation_enabled {
            if crate::island::parse_shortcut(&c.dictation_shortcut)
                == crate::island::parse_shortcut(&crate::snapshot(app).settings.island.shortcut)
            {
                return Err("Choose a dictation shortcut different from Open island".into());
            }
            if dictation
                .as_ref()
                .is_some_and(|(_, chord)| chord == &c.dictation_shortcut)
            {
                return Ok(());
            }
            let next = if dictation.as_ref().is_some_and(|(id, _)| *id == 7) {
                8
            } else {
                7
            };
            crate::windows_lifecycle::register_shortcut(&window, next, &c.dictation_shortcut)?;
            if let Some((old, _)) = dictation.take() {
                crate::windows_lifecycle::unregister_shortcut(&window, old);
            }
            *dictation = Some((next, c.dictation_shortcut.clone()));
        } else if let Some((old, _)) = dictation.take() {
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
        if c.shortcut_enabled || c.dictation_enabled {
            if let Err(error) = set_hotkey(app, &c) {
                crate::problem_report::warn("voice", format!("voice shortcut: {error}"));
            }
        }
    }
}
pub fn conflicts(app: &AppHandle, chord: &str) -> bool {
    app.try_state::<Service>().is_some_and(|s| {
        let same = |slot: &Mutex<Option<(u32, String)>>| {
            slot.lock().unwrap().as_ref().is_some_and(|(_, saved)| {
                crate::island::parse_shortcut(chord) == crate::island::parse_shortcut(saved)
            })
        };
        same(&s.key) || same(&s.dictation_key)
    })
}
pub fn shortcut(app: &AppHandle, id: u32) -> bool {
    let Some(s) = app.try_state::<Service>() else {
        return false;
    };
    if s.dictation_key
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|(key, _)| *key == id)
    {
        if !crate::host(app).entrance.active() {
            if let Err(error) = dictate(app, &s) {
                crate::report(app, error);
            }
        }
        return true;
    }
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
            // One look at the screen before the island takes focus.
            crate::assistant::wait(crate::assistant::begin(app));
            crate::set_panel(app, true, true)?;
            let _ = app.emit("desktop-tab", "mic");
            crate::tts::stop(app);
            crate::tts::prepare(app, false);
            let recording = s.start(app, Some(config.shortcut_mode), false, false)?;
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

/// The dictation shortcut: start listening for the app in front, or finish
/// early when pressed again.
fn dictate(app: &AppHandle, s: &Service) -> Result<(), String> {
    if !s.config.lock().unwrap().dictation_enabled {
        return Ok(());
    }
    let state = s.status.lock().unwrap().clone();
    if state.dictation && matches!(state.phase.as_str(), "starting" | "recording") {
        return s.stop(app, Some(state.id));
    }
    if s.busy() {
        return Err("Buzu is already listening. Finish or cancel that first".into());
    }
    allowed(app)?;
    let deny = app.state::<crate::wake::Service>().config();
    let target = crate::dictation::target(|process, title| deny.denies(process, title))?;
    *s.dictation_target.lock().unwrap() = Some(target);
    crate::tts::stop(app);
    if let Err(error) = s.start(app, None, false, true) {
        s.dictation_target.lock().unwrap().take();
        return Err(error);
    }
    Ok(())
}
fn type_dictation(app: &AppHandle, target: Option<crate::dictation::Target>, text: &str) {
    let units = crate::dictation::prepare(text);
    let Some(target) = target.filter(|_| !units.is_empty()) else {
        return;
    };
    let handle = app.clone();
    std::thread::spawn(move || {
        let current = crate::snapshot(&handle);
        let result = if current.settings.companion.privacy || current.paused || current.suspended {
            Err("Dictation was cancelled".to_string())
        } else {
            crate::dictation::type_into(&target, &units)
        };
        if let Err(error) = result {
            crate::report(&handle, format!("Dictation: {error}."));
        }
    });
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
    fn dictation_is_on_by_default_and_needs_its_own_shortcut() {
        let config = Config::default();
        assert!(config.dictation_enabled);
        assert_eq!(config.dictation_shortcut, DICTATION_SHORTCUT);
        let old = read_config(br#"{"model":"whisper-small","quant":"Q8_0","language":"auto","shortcut":"Ctrl+`","shortcutEnabled":true,"shortcutMode":"toggle"}"#).unwrap();
        assert!(old.dictation_enabled);
        let clash = Config {
            dictation_enabled: true,
            dictation_shortcut: "Ctrl+`".into(),
            ..Config::default()
        };
        assert!(clash.validate().is_err());
        let bad = Config {
            dictation_shortcut: "D".into(),
            ..Config::default()
        };
        assert!(bad.validate().is_err());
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
