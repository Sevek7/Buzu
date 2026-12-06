//! Optional, local Windows media state. No media is stored or sent to chat.
#[cfg(windows)]
mod spectrum;
#[cfg(windows)]
mod windows;

use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
        Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::oneshot;

const BAND_COUNT: usize = 14;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SpectrumStyle {
    #[default]
    Bars,
    Wave,
    Ribbon,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Preferences {
    pub(crate) enabled: bool,
    pub(crate) spectrum: bool,
    pub(crate) headphones: bool,
    pub(crate) style: SpectrumStyle,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            spectrum: true,
            headphones: true,
            style: SpectrumStyle::Bars,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum SpectrumStatus {
    #[default]
    Idle,
    Live,
    Unavailable,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum MediaKind {
    #[default]
    Unknown,
    Music,
    Video,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct View {
    revision: u32,
    session: bool,
    title: String,
    artist: String,
    playing: bool,
    kind: MediaKind,
    cinema: bool,
    #[serde(skip)]
    source: String,
    can_toggle: bool,
    can_next: bool,
    can_previous: bool,
    spectrum: SpectrumStatus,
    unavailable: bool,
}

impl View {
    fn system_audio(&self) -> bool {
        !self.playing && self.spectrum == SpectrumStatus::Live
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Policy {
    active: bool,
    spectrum: bool,
    fps: u64,
    owner: &'static str,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            active: false,
            spectrum: false,
            fps: 30,
            owner: "companion",
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Transport {
    Toggle,
    Next,
    Previous,
}

enum Command {
    Wake,
    CurrentSessionChanged,
    Transport(Transport, Option<View>, oneshot::Sender<Result<(), String>>),
}

#[derive(Default)]
pub(crate) struct Service {
    policy: Mutex<Policy>,
    view: Mutex<View>,
    levels: Mutex<[f32; BAND_COUNT]>,
    worker: Mutex<Option<SyncSender<Command>>>,
    stopping: AtomicBool,
}

impl Service {
    fn policy(&self) -> Policy {
        *self.policy.lock().unwrap()
    }

    fn publish(&self, app: &AppHandle, view: View) {
        let policy = self.policy.lock().unwrap();
        let mut view = if policy.active { view } else { View::default() };
        if !policy.spectrum {
            view.spectrum = SpectrumStatus::Idle;
        }
        if view.spectrum != SpectrumStatus::Live {
            *self.levels.lock().unwrap() = [0.0; BAND_COUNT];
        }
        let mut current = self.view.lock().unwrap();
        view.cinema = current.cinema
            && (view.session || view.system_audio())
            && view.system_audio() == current.system_audio()
            && view.source == current.source
            && view.kind == current.kind
            && view.title == current.title
            && view.artist == current.artist;
        view.revision = current.revision;
        if *current != view {
            view.revision = view.revision.wrapping_add(1);
            *current = view;
            let _ = app.emit("buzu-media-state", &*current);
        }
    }

    pub(crate) fn shutdown(&self) {
        self.stopping.store(true, Ordering::Release);
        if let Some(worker) = self.worker.lock().unwrap().take() {
            let _ = worker.try_send(Command::Wake);
        }
    }
}

pub(crate) fn sync_lifecycle(app: &AppHandle, snapshot: &crate::Snapshot) {
    let Some(service) = app.try_state::<Service>() else {
        return;
    };
    let prefs = &snapshot.settings.companion;
    let policy = Policy {
        active: prefs.media.enabled
            && snapshot.visible
            && !snapshot.suspended
            && !snapshot.paused
            && !snapshot.peeked
            && !prefs.privacy,
        spectrum: prefs.media.spectrum,
        fps: if prefs.eco || (prefs.eco_on_battery && snapshot.on_battery) {
            15
        } else {
            snapshot.settings.fps.as_u64().unwrap_or(30).clamp(15, 30)
        },
        owner: if snapshot.desktop.mode == "floating" {
            "island"
        } else {
            "companion"
        },
    };
    {
        let mut current = service.policy.lock().unwrap();
        if *current == policy {
            return;
        }
        *current = policy;
    }
    if !policy.active {
        service.publish(app, View::default());
    }
    let mut worker = service.worker.lock().unwrap();
    if let Some(sender) = worker.as_ref() {
        // A bounded queue coalesces bursts of lifecycle and metadata events.
        match sender.try_send(Command::Wake) {
            Ok(()) | Err(mpsc::TrySendError::Full(_)) => return,
            Err(mpsc::TrySendError::Disconnected(_)) => *worker = None,
        }
    }
    if !policy.active {
        return;
    }
    #[cfg(windows)]
    {
        let (sender, receiver) = mpsc::sync_channel(16);
        let target = app.clone();
        let signals = sender.clone();
        if std::thread::Builder::new()
            .name("buzu-media".into())
            .spawn(move || windows::run(target, signals, receiver))
            .is_ok()
        {
            *worker = Some(sender);
            return;
        }
    }
    service.publish(
        app,
        View {
            unavailable: true,
            ..View::default()
        },
    );
}

#[tauri::command]
pub(crate) fn media_state(window: WebviewWindow) -> Result<View, String> {
    crate::settings_window(&window)?;
    Ok(current_view(&window))
}

#[cfg(windows)]
#[tauri::command]
pub(crate) fn dock_media_state(window: WebviewWindow) -> Result<View, String> {
    crate::dock_system::visible_dock(&window)?;
    Ok(current_view(&window))
}

fn current_view(window: &WebviewWindow) -> View {
    let service = window.state::<Service>();
    if !service.policy().active {
        return View::default();
    }
    let result = service.view.lock().unwrap().clone();
    result
}

#[tauri::command]
pub(crate) fn media_cinema(
    window: WebviewWindow,
    title: String,
    artist: String,
    system_audio: bool,
    watching: bool,
) -> Result<(), String> {
    crate::settings_window(&window)?;
    let service = window.state::<Service>();
    let policy = service.policy.lock().unwrap();
    if !policy.active {
        return Err("Media controls are paused".into());
    }
    let mut view = service.view.lock().unwrap();
    if (!view.session && !view.system_audio())
        || view.system_audio() != system_audio
        || view.title != title
        || view.artist != artist
    {
        return Err("The current media item has changed".into());
    }
    if view.cinema != watching {
        view.cinema = watching;
        window
            .app_handle()
            .emit("buzu-media-state", &*view)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn media_levels(window: WebviewWindow) -> Result<[f32; BAND_COUNT], String> {
    crate::settings_window(&window)?;
    let service = window.state::<Service>();
    let policy = service.policy();
    if !policy.active || !policy.spectrum {
        return Ok([0.0; BAND_COUNT]);
    }
    let levels = *service.levels.lock().unwrap();
    Ok(levels)
}

#[tauri::command]
pub(crate) async fn media_transport(
    window: WebviewWindow,
    action: Transport,
) -> Result<(), String> {
    crate::settings_window(&window)?;
    transport(&window, action, None).await
}

#[cfg(windows)]
#[tauri::command]
pub(crate) async fn dock_media_toggle(window: WebviewWindow, revision: u32) -> Result<(), String> {
    crate::dock_system::visible_dock(&window)?;
    let expected = current_view(&window);
    if expected.revision != revision || !expected.session || !expected.can_toggle {
        return Err("The current media has changed".into());
    }
    transport(&window, Transport::Toggle, Some(expected)).await
}

async fn transport(
    window: &WebviewWindow,
    action: Transport,
    expected: Option<View>,
) -> Result<(), String> {
    let service = window.state::<Service>();
    if !service.policy().active {
        return Err("Media controls are paused".into());
    }
    let (send, receive) = oneshot::channel();
    {
        let worker = service.worker.lock().unwrap();
        worker
            .as_ref()
            .ok_or("Windows media controls are unavailable")?
            .try_send(Command::Transport(action, expected, send))
            .map_err(|_| "Windows media controls are busy")?;
    }
    tokio::time::timeout(Duration::from_secs(4), receive)
        .await
        .map_err(|_| "The media player did not respond")?
        .map_err(|_| "The media session closed")?
}
