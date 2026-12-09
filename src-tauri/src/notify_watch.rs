//! Notification reactions: when a Windows notification arrives from an app the
//! user allowed, Buzu looks up and shows who it's from (and, unless Privacy
//! Shield is on or the user turned it off, its first lines) in a bubble.
//! Opt-in (`notification_reactions.json`, default off), per-app allow list,
//! never during Do Not Disturb, presentations, games or full-screen apps.
//! The worker runs only while the feature is on; it registers for Windows'
//! change event and falls back to a light check every few seconds when Windows
//! doesn't deliver that event to unpackaged apps. Nothing is stored except the
//! settings; recently seen app names stay in memory for the settings page.
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

const MAX_APPS: usize = 60;
const MAX_FILE: u64 = 16 * 1024;
/// Notifications closer together than this become one "3 new" reaction.
pub(crate) const BURST_MS: u64 = 2_000;
const RECENT: usize = 30;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct App {
    /// Windows app identity (AppUserModelID).
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Config {
    pub enabled: bool,
    /// React to every app instead of only the chosen ones.
    pub all_apps: bool,
    pub apps: Vec<App>,
    /// Show the sender and first line, not only the app name.
    pub show_text: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            all_apps: false,
            apps: vec![],
            show_text: true,
        }
    }
}
fn line(text: &str, limit: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > limit {
        format!("{}…", text.chars().take(limit - 1).collect::<String>())
    } else {
        text
    }
}
impl Config {
    pub(crate) fn validated(mut self) -> Result<Self, String> {
        if self.apps.len() > MAX_APPS {
            return Err(format!("Choose at most {MAX_APPS} apps"));
        }
        for app in &mut self.apps {
            if app.id.trim().is_empty()
                || app.id.len() > 300
                || app.name.chars().count() > 80
                || app.id.chars().chain(app.name.chars()).any(char::is_control)
            {
                return Err("An app in the list isn't valid".into());
            }
            app.name = line(&app.name, 80);
        }
        let mut seen = std::collections::HashSet::new();
        self.apps.retain(|app| seen.insert(app.id.to_lowercase()));
        Ok(self)
    }
    pub(crate) fn allows(&self, app_id: &str) -> bool {
        self.enabled
            && (self.all_apps || self.apps.iter().any(|a| a.id.eq_ignore_ascii_case(app_id)))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Reaction {
    pub app: String,
    /// Empty under Privacy Shield or when text is off.
    pub title: String,
    pub body: String,
    /// More than one notification arrived together.
    pub count: u32,
}

/// What Buzu shows for a notification.
pub(crate) fn reaction(app: &str, texts: &[String], private: bool, show_text: bool) -> Reaction {
    let reveal = !private && show_text;
    let pick = |i: usize, limit| {
        texts
            .get(i)
            .filter(|_| reveal)
            .map(|t| line(t, limit))
            .unwrap_or_default()
    };
    Reaction {
        app: line(if app.trim().is_empty() { "An app" } else { app }, 40),
        title: pick(0, 60),
        body: pick(1, 90),
        count: 1,
    }
}

/// Folds notifications that arrive within `BURST_MS` of the first into one.
#[derive(Default)]
pub(crate) struct Burst {
    pending: Option<(Reaction, u64)>,
}
impl Burst {
    /// Adds a notification; returns a reaction that is ready to show.
    pub(crate) fn add(&mut self, next: Reaction, at: u64) -> Option<Reaction> {
        match self.pending.take() {
            Some((mut current, started)) if at.saturating_sub(started) < BURST_MS => {
                current.count += 1;
                if current.app != next.app {
                    current.app =
                        format!("{} and others", current.app.trim_end_matches(" and others"));
                }
                current.title = next.title;
                current.body = next.body;
                self.pending = Some((current, started));
                None
            }
            previous => {
                self.pending = Some((next, at));
                previous.map(|(r, _)| r)
            }
        }
    }
    /// The pending reaction once its burst window has passed.
    pub(crate) fn flush(&mut self, at: u64, force: bool) -> Option<Reaction> {
        match self.pending {
            Some((_, started)) if force || at.saturating_sub(started) >= BURST_MS => {
                self.pending.take().map(|(r, _)| r)
            }
            _ => None,
        }
    }
    pub(crate) fn waiting(&self) -> bool {
        self.pending.is_some()
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    config: Config,
    /// allowed, denied, unspecified or unavailable.
    access: String,
    listening: bool,
    recent: Vec<App>,
    error: Option<String>,
}

pub(crate) struct Service {
    file: PathBuf,
    config: Mutex<Config>,
    recent: Mutex<VecDeque<App>>,
    worker: Mutex<Option<std::sync::mpsc::Sender<()>>>,
    listening: std::sync::atomic::AtomicBool,
    /// A damaged settings file, or why the watcher stopped; cleared on save.
    problem: Mutex<Option<String>>,
}

impl Service {
    pub(crate) fn new(root: PathBuf) -> Self {
        let file = root.join("notification_reactions.json");
        let (config, load_error) = match std::fs::metadata(&file) {
            Err(_) => (Config::default(), None),
            Ok(m) if m.len() > MAX_FILE => (
                Config::default(),
                Some("Notification reaction settings were damaged and are off".into()),
            ),
            Ok(_) => match std::fs::read(&file)
                .ok()
                .and_then(|b| serde_json::from_slice::<Config>(&b).ok())
                .and_then(|c| c.validated().ok())
            {
                Some(c) => (c, None),
                None => (
                    Config::default(),
                    Some("Notification reaction settings were damaged and are off".into()),
                ),
            },
        };
        Self {
            file,
            config: Mutex::new(config),
            recent: Mutex::new(VecDeque::new()),
            worker: Mutex::new(None),
            listening: Default::default(),
            problem: Mutex::new(load_error),
        }
    }
    pub(crate) fn config(&self) -> Config {
        self.config.lock().unwrap().clone()
    }
    fn remember(&self, app: App) {
        let mut recent = self.recent.lock().unwrap();
        recent.retain(|a| !a.id.eq_ignore_ascii_case(&app.id));
        recent.push_front(app);
        recent.truncate(RECENT);
    }
    /// Stops the worker (Privacy keeps it running, but reactions show the app name only).
    pub(crate) fn shutdown(&self) {
        self.worker.lock().unwrap().take();
        self.listening
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Buzu may react now: visible, not paused, and Windows isn't asking for quiet.
fn may_react(app: &AppHandle) -> bool {
    let s = crate::snapshot(app);
    s.visible
        && !s.paused
        && !s.suspended
        && !s.desktop.game_mode
        && !crate::fullscreen_app(app)
        && crate::context::windows_allows_attention()
}

fn emit_state(app: &AppHandle) {
    if let Ok(state) = state(app) {
        let _ = app.emit("notify-state", state);
    }
}

fn state(app: &AppHandle) -> Result<State, String> {
    let s = app.state::<Service>();
    let recent: Vec<App> = s.recent.lock().unwrap().iter().cloned().collect();
    let error = s.problem.lock().unwrap().clone();
    Ok(State {
        recent,
        config: s.config(),
        access: platform::access(),
        listening: s.listening.load(std::sync::atomic::Ordering::SeqCst),
        error,
    })
}

/// Starts or stops the worker to match the settings.
pub(crate) fn sync(app: &AppHandle) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    let wanted = s.config().enabled;
    let mut worker = s.worker.lock().unwrap();
    if wanted && worker.is_none() {
        let (stop, stopped) = std::sync::mpsc::channel();
        *worker = Some(stop);
        let handle = app.clone();
        std::thread::spawn(move || platform::run(handle, stopped));
    } else if !wanted && worker.is_some() {
        worker.take();
    }
}

/// Called by the worker for each new notification.
fn arrived(app: &AppHandle, app_id: &str, app_name: &str, texts: &[String]) -> Option<Reaction> {
    let s = app.state::<Service>();
    let current = crate::snapshot(app);
    let private = current.settings.companion.privacy;
    if !private && !app_id.is_empty() {
        s.remember(App {
            id: app_id.into(),
            name: line(app_name, 80),
        });
        emit_state(app);
    }
    let config = s.config();
    config
        .allows(app_id)
        .then(|| reaction(app_name, texts, private, config.show_text))
}

fn show(app: &AppHandle, reaction: Reaction) {
    if may_react(app) {
        let _ = app.emit_to("companion", "buzu-notification", reaction);
    }
}

/// Turns notification reactions on or off (a voice macro step), keeping the
/// rest of the settings.
pub(crate) fn set_enabled(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let s = app.state::<Service>();
    let mut config = s.config();
    if config.enabled == enabled {
        return Ok(());
    }
    config.enabled = enabled;
    crate::chat::write_local(&s.file, &config)
        .map_err(|_| "Buzu couldn't save the notification settings".to_string())?;
    *s.config.lock().unwrap() = config;
    sync(app);
    emit_state(app);
    Ok(())
}

#[tauri::command]
pub(crate) fn notify_state(window: WebviewWindow) -> Result<State, String> {
    crate::settings_window(&window)?;
    state(window.app_handle())
}

#[tauri::command]
pub(crate) fn notify_configure(window: WebviewWindow, config: Config) -> Result<State, String> {
    crate::settings_window(&window)?;
    if window.label() != "dashboard" {
        return Err("Open Buzu Settings first".into());
    }
    let config = config.validated()?;
    let app = window.app_handle();
    let s = app.state::<Service>();
    crate::chat::write_local(&s.file, &config)
        .map_err(|_| "Buzu couldn't save the notification settings".to_string())?;
    *s.config.lock().unwrap() = config;
    *s.problem.lock().unwrap() = None;
    sync(app);
    emit_state(app);
    state(app)
}

#[tauri::command]
pub(crate) async fn notify_request_access(window: WebviewWindow) -> Result<State, String> {
    crate::settings_window(&window)?;
    if window.label() != "dashboard" {
        return Err("Open Buzu Settings first".into());
    }
    tauri::async_runtime::spawn_blocking(platform::request)
        .await
        .map_err(|_| "Windows didn't answer".to_string())??;
    state(window.app_handle())
}

#[tauri::command]
pub(crate) fn notify_open_settings(window: WebviewWindow) -> Result<(), String> {
    crate::settings_window(&window)?;
    #[cfg(windows)]
    if crate::windows_tools::shell_open(std::ffi::OsStr::new("ms-settings:privacy-notifications")) {
        return Ok(());
    }
    Err("Open Windows Settings → Privacy & security → Notifications".into())
}

#[cfg(windows)]
mod platform {
    use super::{arrived, show, Burst};
    use std::{
        collections::HashSet,
        sync::mpsc::{Receiver, RecvTimeoutError},
        time::Duration,
    };
    use tauri::{AppHandle, Manager};
    use windows::{
        Foundation::TypedEventHandler,
        Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        UI::Notifications::{
            KnownNotificationBindings,
            Management::{
                UserNotificationListener, UserNotificationListenerAccessStatus as Access,
            },
            NotificationKinds, UserNotification,
        },
    };

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() };
        }
    }

    pub(super) fn access() -> String {
        let status = UserNotificationListener::Current().and_then(|l| l.GetAccessStatus());
        match status {
            Ok(Access::Allowed) => "allowed",
            Ok(Access::Denied) => "denied",
            Ok(_) => "unspecified",
            Err(_) => "unavailable",
        }
        .into()
    }

    pub(super) fn request() -> Result<(), String> {
        let listener = UserNotificationListener::Current()
            .map_err(|_| "Windows notification access isn't available")?;
        let status = listener
            .RequestAccessAsync()
            .and_then(|op| op.join())
            .map_err(|_| "Windows didn't answer the access request")?;
        if status == Access::Allowed {
            Ok(())
        } else {
            Err("Windows didn't allow notification access. Turn on “Let apps access your notifications” in Windows Settings → Privacy → Notifications.".into())
        }
    }

    fn texts(item: &UserNotification) -> Vec<String> {
        (|| -> windows::core::Result<Vec<String>> {
            let binding = item
                .Notification()?
                .Visual()?
                .GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
            let elements = binding.GetTextElements()?;
            let mut out = vec![];
            for i in 0..elements.Size()?.min(3) {
                out.push(elements.GetAt(i)?.Text()?.to_string_lossy());
            }
            Ok(out)
        })()
        .unwrap_or_default()
    }

    fn identity(item: &UserNotification) -> (String, String) {
        let info = item.AppInfo().ok();
        let id = info
            .as_ref()
            .and_then(|i| i.AppUserModelId().ok())
            .map(|h| h.to_string_lossy())
            .unwrap_or_default();
        let name = info
            .as_ref()
            .and_then(|i| i.DisplayInfo().ok())
            .and_then(|d| d.DisplayName().ok())
            .map(|h| h.to_string_lossy())
            .unwrap_or_default();
        (id, name)
    }

    fn now() -> u64 {
        crate::chat::time_ms()
    }

    pub(super) fn run(app: AppHandle, stop: Receiver<()>) {
        let service = app.state::<super::Service>();
        let set = |on: bool| {
            service
                .listening
                .store(on, std::sync::atomic::Ordering::SeqCst);
            super::emit_state(&app);
        };
        let fail = |why: &str| {
            *service.problem.lock().unwrap() = Some(why.into());
            service.worker.lock().unwrap().take();
            set(false);
        };
        if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
            return fail("Windows couldn't start the notification watcher");
        }
        let _apartment = Apartment;
        let Ok(listener) = UserNotificationListener::Current() else {
            return fail("Windows notification access isn't available");
        };
        if !matches!(listener.GetAccessStatus(), Ok(Access::Allowed)) {
            return fail("Allow notification access to let Buzu react");
        }
        // Wake on Windows' change event; unpackaged apps may not get it, so a
        // light check every few seconds backs it up while the feature is on.
        let (signal, signals) = std::sync::mpsc::sync_channel::<()>(1);
        // Unpackaged apps usually can't register the event ("Element not
        // found"); keep a sender so the channel stays open for the timed check.
        let _open = signal.clone();
        let token = listener
            .NotificationChanged(&TypedEventHandler::new(move |_, _| {
                let _ = signal.try_send(());
                Ok(())
            }))
            .ok();
        let interval = if token.is_some() {
            Duration::from_secs(15)
        } else {
            Duration::from_secs(3)
        };
        let list = || -> Vec<UserNotification> {
            listener
                .GetNotificationsAsync(NotificationKinds::Toast)
                .and_then(|op| op.join())
                .map(|v| v.into_iter().collect())
                .unwrap_or_default()
        };
        let mut seen: HashSet<u32> = list().iter().filter_map(|n| n.Id().ok()).collect();
        let mut burst = Burst::default();
        set(true);
        loop {
            let wait = if burst.waiting() {
                Duration::from_millis(500)
            } else {
                interval
            };
            match signals.recv_timeout(wait) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            match stop.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                _ => break,
            }
            let current = list();
            let ids: HashSet<u32> = current.iter().filter_map(|n| n.Id().ok()).collect();
            for item in &current {
                let Ok(id) = item.Id() else { continue };
                if seen.contains(&id) {
                    continue;
                }
                let (app_id, name) = identity(item);
                if let Some(reaction) = arrived(&app, &app_id, &name, &texts(item)) {
                    if let Some(ready) = burst.add(reaction, now()) {
                        show(&app, ready);
                    }
                }
            }
            seen = ids;
            if let Some(ready) = burst.flush(now(), false) {
                show(&app, ready);
            }
        }
        if let Some(token) = token {
            let _ = listener.RemoveNotificationChanged(token);
        }
        set(false);
    }
}

#[cfg(not(windows))]
mod platform {
    pub(super) fn access() -> String {
        "unavailable".into()
    }
    pub(super) fn request() -> Result<(), String> {
        Err("Notification reactions are Windows-only".into())
    }
    pub(super) fn run(_: tauri::AppHandle, _: std::sync::mpsc::Receiver<()>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privacy_and_the_text_switch_hide_the_content() {
        let texts = vec!["Ahmed".to_string(), "Are you coming tonight?".to_string()];
        let full = reaction("WhatsApp", &texts, false, true);
        assert_eq!(
            (full.title.as_str(), full.body.as_str()),
            ("Ahmed", "Are you coming tonight?")
        );
        let private = reaction("WhatsApp", &texts, true, true);
        assert_eq!(
            (
                private.app.as_str(),
                private.title.as_str(),
                private.body.as_str()
            ),
            ("WhatsApp", "", "")
        );
        assert!(reaction("WhatsApp", &texts, false, false).title.is_empty());
        assert_eq!(reaction("", &[], false, true).app, "An app");
        let long = reaction("Mail", &["x".repeat(200)], false, true);
        assert_eq!(long.title.chars().count(), 60);
    }

    #[test]
    fn only_chosen_apps_unless_all_apps() {
        let mut config = Config {
            enabled: true,
            apps: vec![App {
                id: "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".into(),
                name: "WhatsApp".into(),
            }],
            ..Default::default()
        };
        assert!(config.allows("5319275a.whatsappdesktop_cv1g1gvanyjgm!app"));
        assert!(!config.allows("Microsoft.Teams"));
        config.all_apps = true;
        assert!(config.allows("Microsoft.Teams"));
        config.enabled = false;
        assert!(!config.allows("Microsoft.Teams"));
        assert!(!Config::default().allows("anything"));
    }

    #[test]
    fn bursts_become_one_reaction() {
        let r = |app: &str, title: &str| Reaction {
            app: app.into(),
            title: title.into(),
            body: String::new(),
            count: 1,
        };
        let mut burst = Burst::default();
        assert_eq!(burst.add(r("WhatsApp", "a"), 0), None);
        assert_eq!(burst.add(r("WhatsApp", "b"), 500), None);
        assert_eq!(burst.add(r("Teams", "c"), 1_000), None);
        assert_eq!(burst.flush(1_500, false), None);
        let folded = burst.flush(BURST_MS, false).unwrap();
        assert_eq!(
            (folded.count, folded.app.as_str(), folded.title.as_str()),
            (3, "WhatsApp and others", "c")
        );
        // A notification after the window shows the earlier one and starts anew.
        assert_eq!(burst.add(r("Mail", "x"), 100_000), None);
        assert_eq!(burst.add(r("Mail", "y"), 200_000).unwrap().title, "x");
        assert!(burst.waiting());
    }

    #[test]
    fn settings_drop_duplicates_and_reject_bad_entries() {
        let app = |id: &str| App {
            id: id.into(),
            name: "A".into(),
        };
        let config = Config {
            apps: vec![app("X"), app("x"), app("Y")],
            ..Default::default()
        }
        .validated()
        .unwrap();
        assert_eq!(config.apps.len(), 2);
        assert!(Config {
            apps: vec![app("")],
            ..Default::default()
        }
        .validated()
        .is_err());
    }
}
