//! Buzu's speaking voice: local Kokoro speech through sherpa-onnx, in a
//! separate worker process. Replies are spoken sentence by sentence while the
//! model is still writing; the companion plays them in order. Nothing is
//! written to disk and nothing leaves this PC.
pub(crate) mod model;
pub(crate) mod text;
pub(crate) mod worker;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::watch;

/// English Kokoro v1.0 voices and their speaker ids in the multi-language model.
pub const VOICES: [(&str, i32); 28] = [
    ("af_alloy", 0),
    ("af_aoede", 1),
    ("af_bella", 2),
    ("af_heart", 3),
    ("af_jessica", 4),
    ("af_kore", 5),
    ("af_nicole", 6),
    ("af_nova", 7),
    ("af_river", 8),
    ("af_sarah", 9),
    ("af_sky", 10),
    ("am_adam", 11),
    ("am_echo", 12),
    ("am_eric", 13),
    ("am_fenrir", 14),
    ("am_liam", 15),
    ("am_michael", 16),
    ("am_onyx", 17),
    ("am_puck", 18),
    ("am_santa", 19),
    ("bf_alice", 20),
    ("bf_emma", 21),
    ("bf_isabella", 22),
    ("bf_lily", 23),
    ("bm_daniel", 24),
    ("bm_fable", 25),
    ("bm_george", 26),
    ("bm_lewis", 27),
];
pub const DEFAULT_VOICE: &str = "af_heart";
/// Never says "Buzu", so a preview cannot wake the listener.
const PREVIEW_TEXT: &str = "Hi there! This is how I sound when I answer you.";
/// The worker (and its ~400 MB model) closes after this long without speech.
const WORKER_IDLE: Duration = Duration::from_secs(10 * 60);
/// A voice request is spoken only when its exact transcript is sent soon after.
const ARMED_FOR: Duration = Duration::from_secs(90);
/// A very long answer is spoken up to here; the rest stays in the chat.
const MAX_SENTENCES: u32 = 40;
/// Global hotkey id for Esc while Buzu speaks.
pub const ESCAPE_ID: u32 = 0x4254;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    /// Speak answers to "Buzu…" and voice-shortcut requests (default on).
    pub voice_replies: bool,
    /// Also speak answers to typed chat messages (default off).
    pub chat_replies: bool,
    pub voice: String,
    /// 0.5–2.0, 1 is natural speed.
    pub speed: f32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            voice_replies: true,
            chat_replies: false,
            voice: DEFAULT_VOICE.into(),
            speed: 1.0,
        }
    }
}
impl Config {
    pub fn validated(mut self) -> Result<Self, String> {
        if sid(&self.voice).is_none() {
            return Err("Choose one of Buzu's English voices".into());
        }
        if !self.speed.is_finite() || !(0.5..=2.0).contains(&self.speed) {
            return Err("Choose a speaking speed between 0.5× and 2×".into());
        }
        self.speed = (self.speed * 20.0).round() / 20.0;
        Ok(self)
    }
}
pub fn sid(voice: &str) -> Option<i32> {
    VOICES
        .iter()
        .find(|(id, _)| *id == voice)
        .map(|(_, sid)| *sid)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Reply { generation: u64, seq: u32 },
    Preview { token: u64 },
}

struct Worker {
    id: u64,
    input: mpsc::Sender<String>,
    _process: crate::speech::process::Owned,
}

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Timing {
    /// From the message being sent to the first sound.
    request_ms: u64,
    /// From the first finished sentence of the answer to its sound.
    sentence_ms: u64,
    /// Engine load time when it had to start for this answer, else 0.
    load_ms: u64,
}

/// Buzu's voice is part of Buzu: there is no way to remove it. Its files are
/// prepared in the background and fetched again if they go missing or fail
/// their checksum.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(crate) enum VoiceState {
    Checking,
    Ready,
    Preparing,
    Failed { message: String },
}

/// How long to wait before trying to fetch the voice again after a failure.
pub(crate) fn retry_after(attempt: usize) -> Duration {
    const MINUTES: [u64; 4] = [1, 5, 15, 30];
    Duration::from_secs(60 * MINUTES[attempt.min(MINUTES.len() - 1)])
}

pub struct Service {
    path: PathBuf,
    /// Where Buzu keeps (and fetches) the voice files.
    folder: Mutex<PathBuf>,
    writable: PathBuf,
    voice: Mutex<VoiceState>,
    retry: tokio::sync::Notify,
    config: Mutex<Config>,
    config_error: Mutex<Option<String>>,
    revision: AtomicU64,
    worker: Mutex<Option<Worker>>,
    worker_serial: AtomicU64,
    serial: AtomicU64,
    targets: Mutex<HashMap<u64, Target>>,
    generation: AtomicU64,
    speaking: AtomicBool,
    /// When the companion should finish playing what it has (a fallback if
    /// it never reports back).
    playing_until: Mutex<Option<Instant>>,
    /// (generation, message sent, first sentence queued) for the latency note.
    started: Mutex<Option<(u64, Instant, Option<Instant>)>>,
    timing: Mutex<Option<Timing>>,
    load_ms: AtomicU64,
    worker_error: Mutex<Option<String>>,
    armed: Mutex<Option<(String, Instant)>>,
    idle: AtomicU64,
    escape: AtomicBool,
    download: Mutex<Option<watch::Sender<bool>>>,
    download_received: AtomicU64,
}

impl Service {
    pub fn new(root: PathBuf) -> Self {
        let path = root.join("voice.json");
        let (config, error) = match fs::read(&path) {
            Err(_) => (Config::default(), None),
            Ok(bytes) => match serde_json::from_slice::<Config>(&bytes)
                .map_err(|e| e.to_string())
                .and_then(Config::validated)
            {
                Ok(config) => (config, None),
                Err(_) => (
                    Config::default(),
                    Some("Buzu's voice settings are damaged. Review and save them.".to_string()),
                ),
            },
        };
        let writable = crate::runtime_paths::checkout()
            .map(|project| project.join(".runtime/voice/kokoro"))
            .unwrap_or_else(|| root.join("voice-model"));
        Self {
            path,
            folder: Mutex::new(writable.clone()),
            writable,
            voice: Mutex::new(VoiceState::Checking),
            retry: tokio::sync::Notify::new(),
            config: Mutex::new(config),
            config_error: Mutex::new(error),
            revision: AtomicU64::new(0),
            worker: Mutex::new(None),
            worker_serial: AtomicU64::new(0),
            serial: AtomicU64::new(0),
            targets: Mutex::new(HashMap::new()),
            generation: AtomicU64::new(1),
            speaking: AtomicBool::new(false),
            playing_until: Mutex::new(None),
            started: Mutex::new(None),
            timing: Mutex::new(None),
            load_ms: AtomicU64::new(0),
            worker_error: Mutex::new(None),
            armed: Mutex::new(None),
            idle: AtomicU64::new(0),
            escape: AtomicBool::new(false),
            download: Mutex::new(None),
            download_received: AtomicU64::new(0),
        }
    }
    fn folder(&self) -> PathBuf {
        self.folder.lock().unwrap().clone()
    }
    pub(crate) fn config(&self) -> Config {
        self.config.lock().unwrap().clone()
    }
    /// True while Buzu is saying something (the wake word waits).
    pub(crate) fn speaking(&self) -> bool {
        self.speaking.load(Ordering::SeqCst)
    }
    pub fn shutdown(&self) {
        if let Some(cancel) = self.download.lock().unwrap().as_ref() {
            let _ = cancel.send(true);
        }
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.speaking.store(false, Ordering::SeqCst);
        let worker = self.worker.lock().unwrap().take();
        drop(worker);
    }
    fn view(&self) -> Value {
        let downloading = self.download.lock().unwrap().is_some();
        json!({
            "config": self.config(),
            "revision": self.revision.load(Ordering::SeqCst),
            "error": *self.config_error.lock().unwrap(),
            "workerError": *self.worker_error.lock().unwrap(),
            "voices": VOICES.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            "model": {
                "name": model::NAME,
                "license": model::LICENSE,
                "source": model::SOURCE,
                "downloadSize": model::ARCHIVE_SIZE,
                "installedSize": model::installed_size(),
                "installed": model::present(&self.folder()),
            },
            "voice": *self.voice.lock().unwrap(),
            "downloadReceived": if downloading { self.download_received.load(Ordering::SeqCst) } else { 0 },
            "timing": *self.timing.lock().unwrap(),
        })
    }
    fn send(&self, line: String) -> bool {
        let input = self
            .worker
            .lock()
            .unwrap()
            .as_ref()
            .map(|w| w.input.clone());
        input.is_some_and(|input| input.send(line).is_ok())
    }
}

/// Mute, zero volume, Privacy Shield, a game or an inactive companion: stay silent.
fn allowed(app: &AppHandle) -> bool {
    let s = crate::snapshot(app);
    !(s.settings.muted
        || s.settings.island.volume == 0
        || s.settings.companion.privacy
        || !s.visible
        || s.paused
        || s.suspended
        || s.peeked
        || s.desktop.gaming)
}

fn spawn_worker(app: &AppHandle, s: &Service) -> Result<(), String> {
    let mut slot = s.worker.lock().unwrap();
    if slot.is_some() {
        return Ok(());
    }
    if !model::present(&s.folder()) {
        ensure(app, false);
        return Err("Buzu's voice is still being prepared".into());
    }
    let id = s.worker_serial.fetch_add(1, Ordering::SeqCst) + 1;
    let mut command =
        Command::new(std::env::current_exe().map_err(|_| "Cannot locate the voice worker")?);
    command
        .arg(worker::FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window; below-normal priority so speech never starves the UI.
        command.creation_flags(0x08000000 | 0x00004000);
    }
    let child = command.spawn().map_err(|_| "Cannot start Buzu's voice")?;
    let mut owned = crate::speech::process::Owned::new(child)?;
    let stdout = owned
        .child
        .stdout
        .take()
        .ok_or("Voice worker output missing")?;
    let mut stdin = owned
        .child
        .stdin
        .take()
        .ok_or("Voice worker input missing")?;
    let first = serde_json::to_string(&worker::Input { folder: s.folder() })
        .map_err(|_| "Cannot prepare Buzu's voice")?;
    let (input, lines) = mpsc::channel::<String>();
    input
        .send(first)
        .map_err(|_| "Cannot prepare Buzu's voice")?;
    // Writing happens on its own thread, so a slow worker never blocks a caller.
    std::thread::Builder::new()
        .name("buzu-voice-input".into())
        .spawn(move || {
            for line in lines {
                if stdin
                    .write_all(line.as_bytes())
                    .and_then(|_| stdin.write_all(b"\n"))
                    .and_then(|_| stdin.flush())
                    .is_err()
                {
                    break;
                }
            }
        })
        .map_err(|_| "Cannot start Buzu's voice")?;
    let handle = app.clone();
    std::thread::Builder::new()
        .name("buzu-voice-output".into())
        .spawn(move || read_events(handle, id, stdout))
        .map_err(|_| "Cannot start Buzu's voice")?;
    *s.worker_error.lock().unwrap() = None;
    s.load_ms.store(0, Ordering::SeqCst);
    *slot = Some(Worker {
        id,
        input,
        _process: owned,
    });
    Ok(())
}

fn read_events(app: AppHandle, id: u64, stdout: std::process::ChildStdout) {
    let mut input = BufReader::new(stdout);
    loop {
        let mut line = String::new();
        // A sentence of audio is at most a few MB of base64.
        match Read::by_ref(&mut input)
            .take(64 * 1024 * 1024)
            .read_line(&mut line)
        {
            Ok(0) | Err(_) => break,
            _ => {}
        }
        let Some(raw) = line.trim().strip_prefix(worker::PREFIX) else {
            continue;
        };
        let Ok(event) = serde_json::from_str::<worker::Event>(raw) else {
            continue;
        };
        on_event(&app, event);
    }
    // The worker exited: forget it, and skip whatever it still owed.
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    let ended = {
        let mut slot = s.worker.lock().unwrap();
        if slot.as_ref().is_some_and(|w| w.id == id) {
            slot.take()
        } else {
            None
        }
    };
    if ended.is_some() {
        drop(ended);
        let owed: Vec<u64> = s.targets.lock().unwrap().keys().copied().collect();
        for id in owed {
            on_event(&app, worker::Event::Empty { id });
        }
    }
}

fn on_event(app: &AppHandle, event: worker::Event) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    match event {
        worker::Event::Ready { load_ms } => {
            s.load_ms.store(load_ms.max(1), Ordering::SeqCst);
        }
        worker::Event::Audio { id, rate, pcm, .. } => {
            let target = s.targets.lock().unwrap().remove(&id);
            match target {
                Some(Target::Reply { generation, seq }) => {
                    if generation != s.generation.load(Ordering::SeqCst) {
                        return;
                    }
                    let seconds = (pcm.len() as f64 * 3.0 / 4.0 / 2.0) / f64::from(rate.max(1));
                    {
                        let mut until = s.playing_until.lock().unwrap();
                        let start = until
                            .filter(|t| *t > Instant::now())
                            .unwrap_or_else(Instant::now);
                        *until = Some(start + Duration::from_secs_f64(seconds));
                    }
                    if seq == 0 {
                        record_timing(&s, generation);
                    }
                    let _ = app.emit_to(
                        "companion",
                        "tts-reply",
                        json!({"kind":"audio","generation":generation,"seq":seq,"rate":rate,"pcm":pcm}),
                    );
                    watch_end(app, generation);
                }
                Some(Target::Preview { token }) => {
                    let _ = app.emit_to(
                        "dashboard",
                        "tts-preview",
                        json!({"token":token,"rate":rate,"pcm":pcm}),
                    );
                }
                None => {}
            }
        }
        worker::Event::Empty { id } | worker::Event::Error { id: Some(id), .. } => {
            let target = s.targets.lock().unwrap().remove(&id);
            match target {
                Some(Target::Reply { generation, seq }) => {
                    if generation == s.generation.load(Ordering::SeqCst) {
                        let _ = app.emit_to(
                            "companion",
                            "tts-reply",
                            json!({"kind":"skip","generation":generation,"seq":seq}),
                        );
                        watch_end(app, generation);
                    }
                }
                Some(Target::Preview { token }) => {
                    let _ = app.emit_to(
                        "dashboard",
                        "tts-preview",
                        json!({"token":token,"error":"Buzu couldn't say that"}),
                    );
                }
                None => {}
            }
        }
        worker::Event::Error { id: None, message } => {
            crate::problem_report::warn("voice", format!("voice worker: {message}"));
            if message == model::DAMAGED {
                // Fetch fresh copies; the voice works again once they are verified.
                ensure(app, true);
            }
            *s.worker_error.lock().unwrap() = Some(message);
        }
    }
}

fn record_timing(s: &Service, generation: u64) {
    let started = *s.started.lock().unwrap();
    if let Some((g, sent, first)) = started {
        if g == generation {
            let now = Instant::now();
            let timing = Timing {
                request_ms: now.duration_since(sent).as_millis() as u64,
                sentence_ms: first.map_or(0, |f| now.duration_since(f).as_millis() as u64),
                load_ms: s.load_ms.load(Ordering::SeqCst),
            };
            *s.timing.lock().unwrap() = Some(timing);
        }
    }
}

/// If the companion never reports the end of playback (reloaded, closed),
/// the wake word resumes shortly after the audio would have finished.
fn watch_end(app: &AppHandle, generation: u64) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let until = handle
                .try_state::<Service>()
                .and_then(|s| *s.playing_until.lock().unwrap())
                .unwrap_or_else(Instant::now);
            tokio::time::sleep_until(tokio::time::Instant::from_std(
                until + Duration::from_secs(3),
            ))
            .await;
            let Some(s) = handle.try_state::<Service>() else {
                return;
            };
            if s.generation.load(Ordering::SeqCst) != generation || !s.speaking() {
                return;
            }
            let owed = s
                .targets
                .lock()
                .unwrap()
                .values()
                .any(|t| matches!(t, Target::Reply { generation: g, .. } if *g == generation));
            let later = s
                .playing_until
                .lock()
                .unwrap()
                .is_some_and(|t| t + Duration::from_secs(3) > Instant::now());
            if !owed && !later {
                finished(&handle, generation);
                return;
            }
            if owed && !later {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    });
}

/// Playback of this answer ended: the wake word may listen again.
fn finished(app: &AppHandle, generation: u64) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    if s.generation.load(Ordering::SeqCst) != generation {
        return;
    }
    if s.speaking.swap(false, Ordering::SeqCst) {
        set_escape(app, false);
        crate::wake::sync(app);
    }
    schedule_idle(app);
}

/// Stops speaking at once: queued sentences are dropped and the companion
/// stops playback. Holds no lock while the wake word is told.
pub(crate) fn stop(app: &AppHandle) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    let pending = s
        .targets
        .lock()
        .unwrap()
        .values()
        .any(|t| matches!(t, Target::Reply { .. }));
    let was = s.speaking.swap(false, Ordering::SeqCst);
    if !was && !pending {
        return;
    }
    let generation = s.generation.fetch_add(1, Ordering::SeqCst) + 1;
    s.targets
        .lock()
        .unwrap()
        .retain(|_, t| matches!(t, Target::Preview { .. }));
    *s.playing_until.lock().unwrap() = None;
    if let Ok(line) = serde_json::to_string(&worker::Request::Cancel { generation }) {
        s.send(line);
    }
    let _ = app.emit_to("companion", "tts-stop", ());
    if was {
        set_escape(app, false);
        crate::wake::sync(app);
    }
    schedule_idle(app);
}

/// Changes outside the conversation (Privacy Shield, hide, pause, mute,
/// volume 0) silence Buzu at once.
pub(crate) fn sync_lifecycle(app: &AppHandle) {
    if !allowed(app) {
        stop(app);
    }
}

/// Esc anywhere stops Buzu's voice, only while he is speaking.
fn set_escape(app: &AppHandle, on: bool) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    if s.escape.swap(on, Ordering::SeqCst) == on {
        return;
    }
    #[cfg(windows)]
    {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(window) = handle.get_webview_window("companion") else {
                return;
            };
            let s = handle.state::<Service>();
            // Registration follows the latest wish, so quick on/off pairs settle.
            crate::windows_lifecycle::unregister_shortcut(&window, ESCAPE_ID);
            if s.escape.load(Ordering::SeqCst)
                && !crate::windows_lifecycle::register_bare_key(&window, ESCAPE_ID, 0x1B)
            {
                s.escape.store(false, Ordering::SeqCst);
            }
        });
    }
}

/// The global Esc while speaking. Returns true when the id was Buzu's voice key.
pub(crate) fn shortcut(app: &AppHandle, id: u32) -> bool {
    if id != ESCAPE_ID {
        return false;
    }
    stop(app);
    true
}

/// Closes the worker after a while without speech, freeing its memory.
fn schedule_idle(app: &AppHandle) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    let ticket = s.idle.fetch_add(1, Ordering::SeqCst) + 1;
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(WORKER_IDLE).await;
        let Some(s) = handle.try_state::<Service>() else {
            return;
        };
        if s.idle.load(Ordering::SeqCst) != ticket || s.speaking() {
            return;
        }
        let worker = s.worker.lock().unwrap().take();
        drop(worker);
    });
}

/// Starts the voice ahead of a likely answer (a voice request began, or the
/// chat opened with spoken chat replies on), so the first sentence is quick.
pub(crate) fn prepare(app: &AppHandle, typed: bool) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    let config = s.config();
    let wanted = if typed {
        config.chat_replies
    } else {
        config.voice_replies || config.chat_replies
    };
    if !wanted || !allowed(app) {
        return;
    }
    if !model::present(&s.folder()) {
        ensure(app, false);
        return;
    }
    s.idle.fetch_add(1, Ordering::SeqCst);
    let handle = app.clone();
    std::thread::spawn(move || {
        let s = handle.state::<Service>();
        if spawn_worker(&handle, &s).is_ok() {
            schedule_idle(&handle);
        }
    });
}

/// The transcript of a voice request is about to be sent.
pub(crate) fn arm(app: &AppHandle, text: &str) {
    if let Some(s) = app.try_state::<Service>() {
        *s.armed.lock().unwrap() = Some((text.trim().to_string(), Instant::now()));
    }
}
fn take_armed(s: &Service, text: &str) -> bool {
    s.armed
        .lock()
        .unwrap()
        .take()
        .is_some_and(|(armed, at)| armed == text.trim() && at.elapsed() < ARMED_FOR)
}

/// Speaks one answer as it is written.
pub(crate) struct Speaker {
    app: AppHandle,
    generation: u64,
    seq: u32,
    sid: i32,
    speed: f32,
    sentences: text::Sentences,
    heard: String,
    ended: bool,
    /// A voice request: a long or structured answer moves to the chat.
    voice: bool,
    /// The answer outgrew the island's card; the rest is read in the chat.
    long: bool,
}
impl Speaker {
    /// A new message always silences the previous answer. Returns a speaker
    /// when this answer should be heard: a voice request (or any message with
    /// chat replies on), the voice downloaded, and Buzu not muted or hidden.
    pub(crate) fn start(app: &AppHandle, text: &str, sent: Instant) -> Option<Self> {
        stop(app);
        let s = app.try_state::<Service>()?;
        let voice = take_armed(&s, text);
        let config = s.config();
        let wanted = if voice {
            config.voice_replies || config.chat_replies
        } else {
            config.chat_replies
        };
        if !wanted || !allowed(app) || !model::present(&s.folder()) {
            return None;
        }
        // Anything still on its way from an earlier answer is now stale.
        let generation = s.generation.fetch_add(1, Ordering::SeqCst) + 1;
        *s.started.lock().unwrap() = Some((generation, sent, None));
        s.idle.fetch_add(1, Ordering::SeqCst);
        if s.worker.lock().unwrap().is_none() {
            let handle = app.clone();
            std::thread::spawn(move || {
                let s = handle.state::<Service>();
                if let Err(error) = spawn_worker(&handle, &s) {
                    *s.worker_error.lock().unwrap() = Some(error);
                }
            });
        }
        Some(Self {
            app: app.clone(),
            generation,
            seq: 0,
            sid: sid(&config.voice).unwrap_or(3),
            speed: config.speed,
            sentences: text::Sentences::default(),
            heard: String::new(),
            ended: false,
            voice,
            long: false,
        })
    }
    fn current(&self) -> bool {
        self.app
            .try_state::<Service>()
            .is_some_and(|s| s.generation.load(Ordering::SeqCst) == self.generation)
    }
    /// More of the answer arrived while it streams.
    pub(crate) fn push(&mut self, delta: &str) {
        if self.ended || !self.current() {
            return;
        }
        self.heard.push_str(delta);
        let sentences = self.sentences.push(delta);
        if self.overflowed() {
            return;
        }
        for sentence in sentences {
            self.say(&sentence);
        }
    }
    /// A voice answer that outgrows the island's card stops being read aloud:
    /// Buzu says where the rest is, once.
    fn overflowed(&mut self) -> bool {
        if self.long {
            return true;
        }
        if !self.voice || crate::chat::fits_compact(&self.heard) {
            return false;
        }
        self.long = true;
        self.say(crate::chat::LEAD_IN);
        true
    }
    /// The answer is complete. `content` is the saved reply: an instant answer,
    /// an action's result, or the streamed text.
    pub(crate) fn finish(mut self, content: &str) {
        if self.long {
            self.end();
            return;
        }
        if self.voice && !crate::chat::fits_compact(content) && !self.ended && self.current() {
            // An action's result or the final text is long: say only the lead-in.
            self.heard = content.to_string();
            self.overflowed();
            self.end();
            return;
        }
        if !self.ended && self.current() {
            if let Some(rest) = content.strip_prefix(self.heard.as_str()) {
                let rest = rest.to_string();
                for sentence in self.sentences.push(&rest) {
                    self.say(&sentence);
                }
                for sentence in self.sentences.finish() {
                    self.say(&sentence);
                }
            } else {
                // An action replaced what streamed: say its result instead.
                self.sentences = text::Sentences::default();
                for sentence in self.sentences.push(content) {
                    self.say(&sentence);
                }
                for sentence in self.sentences.finish() {
                    self.say(&sentence);
                }
            }
        }
        self.end();
    }
    fn end(&mut self) {
        if self.ended {
            return;
        }
        self.ended = true;
        if !self.current() {
            return;
        }
        if self.seq == 0 {
            schedule_idle(&self.app);
            return;
        }
        let _ = self.app.emit_to(
            "companion",
            "tts-reply",
            json!({"kind":"end","generation":self.generation,"total":self.seq}),
        );
        watch_end(&self.app, self.generation);
    }
    fn say(&mut self, sentence: &str) {
        if self.seq >= MAX_SENTENCES || !allowed(&self.app) {
            return;
        }
        let spoken = text::speakable(sentence);
        // The voice is English: sentences in Arabic stay in the chat only.
        if spoken.trim().is_empty()
            || spoken
                .chars()
                .any(|c| ('\u{0600}'..='\u{06ff}').contains(&c))
        {
            return;
        }
        let Some(s) = self.app.try_state::<Service>() else {
            return;
        };
        if s.generation.load(Ordering::SeqCst) != self.generation {
            self.ended = true;
            return;
        }
        if self.seq == 0 {
            if let Some(started) = s.started.lock().unwrap().as_mut() {
                if started.0 == self.generation {
                    started.2 = Some(Instant::now());
                }
            }
            let _ = self.app.emit_to(
                "companion",
                "tts-reply",
                json!({"kind":"start","generation":self.generation}),
            );
            if !s.speaking.swap(true, Ordering::SeqCst) {
                set_escape(&self.app, true);
                crate::wake::sync(&self.app);
            }
        }
        let id = s.serial.fetch_add(1, Ordering::SeqCst) + 1;
        s.targets.lock().unwrap().insert(
            id,
            Target::Reply {
                generation: self.generation,
                seq: self.seq,
            },
        );
        self.seq += 1;
        let line = serde_json::to_string(&worker::Request::Say {
            id,
            generation: self.generation,
            text: spoken,
            sid: self.sid,
            speed: self.speed,
        })
        .unwrap_or_default();
        if s.worker.lock().unwrap().is_none() {
            let _ = spawn_worker(&self.app, &s);
        }
        if !s.send(line) {
            on_event(&self.app, worker::Event::Empty { id });
        }
    }
}
impl Drop for Speaker {
    fn drop(&mut self) {
        self.end();
    }
}

fn access(window: &WebviewWindow) -> Result<(), String> {
    crate::settings_window(window)
}

#[tauri::command]
pub(crate) fn tts_settings(window: WebviewWindow) -> Result<Value, String> {
    access(&window)?;
    Ok(window.state::<Service>().view())
}
#[tauri::command]
pub(crate) fn tts_configure(
    window: WebviewWindow,
    config: Config,
    revision: u64,
) -> Result<Value, String> {
    access(&window)?;
    let config = config.validated()?;
    let s = window.state::<Service>();
    if revision != s.revision.load(Ordering::SeqCst) {
        return Err("Voice settings changed in another window. Reload and try again.".into());
    }
    crate::chat::write_local(&s.path, &config)?;
    *s.config.lock().unwrap() = config;
    *s.config_error.lock().unwrap() = None;
    s.revision.fetch_add(1, Ordering::SeqCst);
    Ok(s.view())
}
/// Tries again now after a failed attempt to prepare Buzu's voice.
#[tauri::command]
pub(crate) fn tts_retry(window: WebviewWindow) -> Result<Value, String> {
    access(&window)?;
    let app = window.app_handle();
    let s = window.state::<Service>();
    if s.download.lock().unwrap().is_some() {
        s.retry.notify_one();
    } else {
        ensure(app, true);
    }
    Ok(s.view())
}

/// Starts checking Buzu's voice files a little after launch, so it never
/// slows startup.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(8)).await;
        ensure(&app, false);
    });
}

fn set_voice(app: &AppHandle, state: VoiceState) {
    if let Some(s) = app.try_state::<Service>() {
        *s.voice.lock().unwrap() = state;
        let _ = app.emit_to("dashboard", "tts-state", ());
    }
}

/// Makes sure Buzu's voice files are on this PC: the pinned release, fetched
/// once in the background and again if the files go missing or fail their
/// checksum. One run at a time; shutdown
/// cancels it. `full` checks every file's SHA-256 rather than only its size.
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
        prepare_files(&app, full, receiver).await;
        if let Some(s) = app.try_state::<Service>() {
            *s.download.lock().unwrap() = None;
        }
    });
}

async fn prepare_files(app: &AppHandle, full: bool, mut cancel: watch::Receiver<bool>) {
    let mut attempt = 0;
    loop {
        let Some(s) = app.try_state::<Service>() else {
            return;
        };
        let candidates = vec![s.writable.clone()];
        let found = tauri::async_runtime::spawn_blocking(move || {
            candidates.into_iter().find(|folder| {
                if full {
                    model::verify(folder).is_ok()
                } else {
                    model::present(folder)
                }
            })
        })
        .await
        .ok()
        .flatten();
        if let Some(folder) = found {
            if *s.folder.lock().unwrap() != folder {
                // Let the next answer start a worker on the good copy.
                let worker = s.worker.lock().unwrap().take();
                drop(worker);
                *s.folder.lock().unwrap() = folder;
            }
            *s.worker_error.lock().unwrap() = None;
            set_voice(app, VoiceState::Ready);
            return;
        }
        if *cancel.borrow() {
            return;
        }
        s.download_received.store(0, Ordering::SeqCst);
        set_voice(app, VoiceState::Preparing);
        let worker = s.worker.lock().unwrap().take();
        drop(worker);
        *s.folder.lock().unwrap() = s.writable.clone();
        let client = app.state::<crate::speech::Service>().client.clone();
        let progress_app = app.clone();
        let result = model::download(&client, s.writable.clone(), &mut cancel, move |received| {
            progress_app
                .state::<Service>()
                .download_received
                .store(received, Ordering::SeqCst);
            let _ = progress_app.emit_to(
                "dashboard",
                "tts-download",
                json!({"received": received, "total": model::ARCHIVE_SIZE}),
            );
        })
        .await;
        match result {
            Ok(()) => {
                *s.worker_error.lock().unwrap() = None;
                set_voice(app, VoiceState::Ready);
                return;
            }
            Err(message) => {
                if *cancel.borrow() {
                    return;
                }
                crate::problem_report::warn("voice", format!("preparing the voice: {message}"));
                set_voice(app, VoiceState::Failed { message });
                let wait = retry_after(attempt);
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
/// Plays a short sample in Settings with the chosen voice and speed.
#[tauri::command]
pub(crate) async fn tts_preview(
    window: WebviewWindow,
    voice: String,
    speed: f32,
) -> Result<u64, String> {
    access(&window)?;
    let app = window.app_handle().clone();
    let sid = sid(&voice).ok_or("Choose one of Buzu's English voices")?;
    if !speed.is_finite() || !(0.5..=2.0).contains(&speed) {
        return Err("Choose a speaking speed between 0.5× and 2×".into());
    }
    let s = window.state::<Service>();
    s.idle.fetch_add(1, Ordering::SeqCst);
    let spawned = {
        let handle = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let s = handle.state::<Service>();
            spawn_worker(&handle, &s)
        })
        .await
        .map_err(|_| "Cannot start Buzu's voice".to_string())?
    };
    spawned?;
    let id = s.serial.fetch_add(1, Ordering::SeqCst) + 1;
    s.targets
        .lock()
        .unwrap()
        .insert(id, Target::Preview { token: id });
    let line = serde_json::to_string(&worker::Request::Say {
        id,
        // Previews are never dropped by an answer being stopped.
        generation: u64::MAX,
        text: PREVIEW_TEXT.into(),
        sid,
        speed,
    })
    .map_err(|_| "Cannot prepare the preview")?;
    if !s.send(line) {
        s.targets.lock().unwrap().remove(&id);
        return Err("Buzu's voice stopped. Try again.".into());
    }
    schedule_idle(&app);
    Ok(id)
}
/// Stop speaking (Esc in the island, the Stop button).
#[tauri::command]
pub(crate) fn tts_stop(window: WebviewWindow) -> Result<(), String> {
    crate::settings_window(&window)?;
    stop(window.app_handle());
    Ok(())
}
/// The companion played the whole answer.
#[tauri::command]
pub(crate) fn tts_finished(window: WebviewWindow, generation: u64) -> Result<(), String> {
    crate::companion_only(&window)?;
    finished(window.app_handle(), generation);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_fetching_the_voice_with_growing_waits() {
        assert_eq!(retry_after(0), Duration::from_secs(60));
        assert_eq!(retry_after(1), Duration::from_secs(300));
        assert_eq!(retry_after(9), Duration::from_secs(1800));
    }
    #[test]
    fn heart_is_the_default_english_voice() {
        let config = Config::default();
        assert_eq!(config.voice, "af_heart");
        assert_eq!(sid(&config.voice), Some(3));
        assert!(config.voice_replies && !config.chat_replies);
        assert_eq!(sid("bm_lewis"), Some(27));
        assert_eq!(sid("ef_dora"), None);
        assert!(VOICES.iter().all(|(id, _)| ["af_", "am_", "bf_", "bm_"]
            .iter()
            .any(|p| id.starts_with(p))));
    }
    #[test]
    fn settings_are_validated() {
        let ok = Config {
            speed: 1.13,
            ..Config::default()
        }
        .validated()
        .unwrap();
        assert!((ok.speed - 1.15).abs() < 1e-6);
        for bad in [
            Config {
                voice: "zf_xiaobei".into(),
                ..Config::default()
            },
            Config {
                speed: 3.0,
                ..Config::default()
            },
            Config {
                speed: f32::NAN,
                ..Config::default()
            },
        ] {
            assert!(bad.validated().is_err());
        }
        let old: Config = serde_json::from_str(r#"{"voice":"am_puck"}"#).unwrap();
        assert!(old.voice_replies && old.speed == 1.0);
        assert!(serde_json::from_str::<Config>(r#"{"unknown":1}"#).is_err());
    }
}
