//! Native owner for the inbox, reminders and explicitly shared context.
mod clock;
pub(crate) mod mcp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::PathBuf,
    sync::{atomic::AtomicBool, Mutex},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::{watch, Notify};
use tokio::time::Instant;

const MAX_INBOX: usize = 100;
/// The island's notification bell keeps the last ten; older ones are deleted.
const KEEP_INBOX: usize = 10;
const MINUTE: u64 = 60_000;
const BANNER_DURATION: u64 = 7_000;
const BANNER_COOLDOWN: u64 = 20_000;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Preferences {
    heartbeat: bool,
    interval_minutes: u16,
    quiet: bool,
    respect_windows: bool,
    local_summary: bool,
    use_source_in_local_chat: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            heartbeat: true,
            interval_minutes: 30,
            quiet: false,
            respect_windows: true,
            local_summary: false,
            use_source_in_local_chat: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Notice {
    id: u64,
    title: String,
    detail: String,
    source: String,
    created_at: u64,
    read: bool,
    reminder: bool,
    #[serde(default)]
    on_screen: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reminder {
    id: u64,
    title: String,
    due_at: u64,
    focus: bool,
    #[serde(default)]
    on_screen: bool,
}

struct Delivery {
    count: usize,
    /// The newest fresh reminder (not a focus timer), for Buzu's reaction.
    reaction: Option<String>,
    focus_finished: bool,
    on_screen: Option<Reminder>,
    banner_id: Option<u64>,
}

#[derive(Clone, Copy)]
struct Banner {
    id: u64,
    expires_at: u64,
}

fn promote_banner(last: &mut Option<Banner>, id: u64, at: u64) {
    if last.is_none_or(|banner| at >= banner.expires_at + BANNER_COOLDOWN) {
        *last = Some(Banner {
            id,
            expires_at: at + BANNER_DURATION,
        });
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Note {
    id: u64,
    text: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Store {
    preferences: Preferences,
    clock: clock::Preferences,
    next_id: u64,
    inbox: Vec<Notice>,
    reminders: Vec<Reminder>,
    source: Option<mcp::Source>,
    last_digest: Option<String>,
    latest_source_notice: Option<u64>,
    memory_enabled: bool,
    notes: Vec<Note>,
}
impl Default for Store {
    fn default() -> Self {
        Self {
            preferences: Preferences::default(),
            clock: clock::Preferences::default(),
            next_id: 1,
            inbox: vec![],
            reminders: vec![],
            source: None,
            last_digest: None,
            latest_source_notice: None,
            memory_enabled: false,
            notes: vec![],
        }
    }
}

impl Store {
    fn schedule(
        &mut self,
        title: &str,
        minutes: u16,
        focus: bool,
        on_screen: bool,
    ) -> Result<u64, String> {
        if !(1..=10_080).contains(&minutes) {
            return Err("Choose a time from 1 minute to 7 days".into());
        }
        self.schedule_in(title, u64::from(minutes) * MINUTE, focus, on_screen)
    }
    /// A reminder `delay` milliseconds from now (at most 7 days).
    fn schedule_in(
        &mut self,
        title: &str,
        delay: u64,
        focus: bool,
        on_screen: bool,
    ) -> Result<u64, String> {
        let title = clean(title, 100)?;
        if !(1_000..=10_080 * MINUTE).contains(&delay) {
            return Err("Choose a time from 1 minute to 7 days".into());
        }
        if self.reminders.len() >= 32 {
            return Err("Cancel a scheduled reminder first".into());
        }
        let id = self.allocate();
        self.reminders.push(Reminder {
            id,
            title,
            focus,
            on_screen,
            due_at: now() + delay,
        });
        Ok(id)
    }
    fn allocate(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    fn push(&mut self, notice: Notice) {
        self.inbox.insert(0, notice);
        self.inbox.truncate(KEEP_INBOX);
    }
    fn deliver_due(&mut self, at: u64) -> Delivery {
        let mut due = vec![];
        self.reminders.retain(|reminder| {
            if reminder.due_at <= at {
                due.push(reminder.clone());
                false
            } else {
                true
            }
        });
        due.sort_by_key(|reminder| reminder.due_at);
        for reminder in &due {
            let (detail, source) = if reminder.focus {
                ("Your scheduled focus time has ended.", "Buzu Focus")
            } else {
                ("You scheduled this reminder.", "Buzu Reminder")
            };
            self.push(Notice {
                id: reminder.id,
                title: reminder.title.clone(),
                detail: detail.into(),
                source: source.into(),
                created_at: reminder.due_at,
                read: false,
                reminder: true,
                on_screen: reminder.on_screen,
            });
        }
        let fresh = |reminder: &&Reminder| at.saturating_sub(reminder.due_at) <= 5_000;
        let priority = |reminder: &&Reminder| (reminder.focus, reminder.due_at);
        let on_screen = due
            .iter()
            .filter(fresh)
            .filter(|reminder| reminder.on_screen)
            .max_by_key(priority)
            .cloned();
        let banner_id = if on_screen.is_some() {
            None
        } else {
            due.iter()
                .filter(fresh)
                .max_by_key(priority)
                .map(|reminder| reminder.id)
        };
        Delivery {
            count: due.len(),
            reaction: due
                .iter()
                .filter(fresh)
                .filter(|reminder| !reminder.focus)
                .max_by_key(|reminder| reminder.due_at)
                .map(|reminder| reminder.title.clone()),
            focus_finished: due.iter().filter(fresh).any(|reminder| reminder.focus),
            on_screen,
            banner_id,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Gate {
    private: bool,
    suspended: bool,
    background_allowed: bool,
    revision: u64,
}

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct HeartbeatStatus {
    next_check_at: Option<u64>,
    last_check_at: Option<u64>,
    checking: bool,
    result: Option<String>,
}

pub(crate) struct Service {
    file: PathBuf,
    store: Mutex<Store>,
    banner: Mutex<Option<Banner>>,
    load_error: Option<String>,
    gate: watch::Sender<Gate>,
    wake: Notify,
    clock_wake: Notify,
    operation: tokio::sync::Mutex<()>,
    status: Mutex<HeartbeatStatus>,
    client: reqwest::Client,
}

impl Service {
    pub(crate) fn new(root: PathBuf) -> Result<Self, reqwest::Error> {
        let file = root.join("context.json");
        let read = || -> Result<Store, String> {
            let metadata = match fs::metadata(&file) {
                Ok(value) => value,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(Store::default())
                }
                Err(_) => return Err("Cannot open Buzu context storage".into()),
            };
            if metadata.len() > 512_000 {
                return Err("Buzu context storage is too large".into());
            }
            let mut store: Store = serde_json::from_slice(
                &fs::read(&file).map_err(|_| "Cannot read Buzu context storage")?,
            )
            .map_err(|_| "Buzu context storage is damaged")?;
            if !(5..=240).contains(&store.preferences.interval_minutes)
                || store.clock.validate().is_err()
                || store.next_id == 0
                || store.next_id > 9_000_000_000
                || store.inbox.len() > MAX_INBOX
                || store.reminders.len() > 32
                || store.notes.len() > 24
            {
                return Err("Buzu context storage is damaged".into());
            }
            if let Some(source) = &store.source {
                source.validate()?;
            }
            store.inbox.truncate(KEEP_INBOX);
            Ok(store)
        };
        let (store, load_error) = match read() {
            Ok(store) => (store, None),
            Err(error) => (Store::default(), Some(error)),
        };
        Ok(Self {
            file,
            store: Mutex::new(store),
            banner: Mutex::new(None),
            load_error,
            gate: watch::channel(Gate::default()).0,
            wake: Notify::new(),
            clock_wake: Notify::new(),
            operation: tokio::sync::Mutex::new(()),
            status: Mutex::default(),
            client: reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(4))
                .timeout(Duration::from_secs(9))
                .build()?,
        })
    }

    fn modify<T>(&self, change: impl FnOnce(&mut Store) -> Result<T, String>) -> Result<T, String> {
        if let Some(error) = &self.load_error {
            return Err(error.clone());
        }
        let mut store = self.store.lock().unwrap();
        let mut next = store.clone();
        let value = change(&mut next)?;
        chat_write(&self.file, &next)?;
        *store = next;
        Ok(value)
    }

    fn revise(&self) {
        self.gate
            .send_modify(|gate| gate.revision = gate.revision.wrapping_add(1));
    }

    /// The old plain-text memory notes and switch, for moving them to the
    /// encrypted memory (None when there is nothing to move).
    pub(crate) fn take_notes(&self) -> Option<(bool, Vec<String>)> {
        let store = self.store.lock().unwrap();
        (!store.notes.is_empty() || store.memory_enabled).then(|| {
            (
                store.memory_enabled,
                store.notes.iter().map(|n| n.text.clone()).collect(),
            )
        })
    }
    /// Removes the old notes once they are in the encrypted memory.
    pub(crate) fn clear_notes(&self) {
        let _ = self.modify(|store| {
            store.notes.clear();
            store.memory_enabled = false;
            Ok(())
        });
    }

    pub(crate) fn local_prompt_context(&self) -> (Vec<String>, Option<serde_json::Value>) {
        if self.gate.borrow().private || self.load_error.is_some() {
            return (vec![], None);
        }
        let store = self.store.lock().unwrap();
        let notes = if store.memory_enabled {
            store
                .notes
                .iter()
                .rev()
                .take(6)
                .map(|note| note.text.clone())
                .collect()
        } else {
            vec![]
        };
        let update = if store.preferences.use_source_in_local_chat && store.source.is_some() {
            store.inbox.iter().find(|notice| Some(notice.id) == store.latest_source_notice)
                .map(|notice| serde_json::json!({
                    "source": notice.source, "resource": notice.title, "checkedAtMs": notice.created_at, "update": notice.detail
                }))
        } else {
            None
        };
        (notes, update)
    }
}

use crate::chat::{time_ms as now, write_local as chat_write};

pub(crate) fn sync_lifecycle(app: &AppHandle, snapshot: &super::Snapshot) {
    if let Some(service) = app.try_state::<Service>() {
        let updated = service.gate.send_if_modified(|gate| {
            let next = Gate {
                private: snapshot.settings.companion.privacy,
                suspended: snapshot.suspended,
                background_allowed: snapshot.visible
                    && !snapshot.paused
                    && !snapshot.peeked
                    && !snapshot.suspended
                    && !snapshot.settings.companion.privacy,
                revision: gate.revision,
            };
            if *gate == next {
                return false;
            }
            *gate = next;
            true
        });
        if updated {
            if !service.gate.borrow().background_allowed {
                crate::screen_message::clear(app, Some("clock"));
                crate::screen_message::clear(app, Some("reminder"));
                stop_clock_sound();
            }
            changed(app);
        }
        if snapshot.settings.muted || snapshot.settings.island.volume == 0 {
            stop_clock_sound();
        }
    }
}

fn stop_clock_sound() {
    clock::stop_sound();
}

#[cfg(windows)]
pub(crate) fn wake_clock(app: &AppHandle) {
    if let Some(service) = app.try_state::<Service>() {
        service.clock_wake.notify_one();
    }
}

fn check_access(window: &WebviewWindow, settings_only: bool) -> Result<(), String> {
    super::settings_window(window)?;
    if settings_only && window.label() != "dashboard" {
        return Err("Open Buzu Settings first".into());
    }
    if super::snapshot(window.app_handle())
        .settings
        .companion
        .privacy
    {
        return Err("Turn Privacy Shield off to use this section".into());
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn windows_allows_attention() -> bool {
    use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS};
    let mut state = QUNS_ACCEPTS_NOTIFICATIONS;
    let result = unsafe { SHQueryUserNotificationState(&mut state) };
    result >= 0 && state == QUNS_ACCEPTS_NOTIFICATIONS
}
#[cfg(not(windows))]
pub(crate) fn windows_allows_attention() -> bool {
    true
}

fn changed(app: &AppHandle) {
    let _ = app.emit("buzu-context-changed", ());
}

#[tauri::command]
pub(crate) fn context_inbox(window: WebviewWindow) -> Result<serde_json::Value, String> {
    check_access(&window, false)?;
    let service = window.state::<Service>();
    let gate = *service.gate.borrow();
    let store = service.store.lock().unwrap();
    let attention = allows_attention(gate, &store.preferences);
    let banner = if attention && window.label() != "dashboard" {
        service.banner.lock().unwrap().and_then(|banner| {
            let notice = store
                .inbox
                .iter()
                .find(|notice| notice.id == banner.id && !notice.read)?;
            (now() < banner.expires_at).then(|| {
                serde_json::json!({
                    "id": banner.id,
                    "expiresAt": banner.expires_at,
                    "title": notice.title,
                    "source": notice.source,
                    "detail": notice.detail.chars().take(140).collect::<String>(),
                    "reminder": notice.reminder,
                })
            })
        })
    } else {
        None
    };
    let limit = KEEP_INBOX;
    Ok(serde_json::json!({
        "items": store.inbox.iter().take(limit).collect::<Vec<_>>(),
        "unread": store.inbox.iter().filter(|notice| !notice.read).count(),
        "attention": attention,
        "banner": banner,
        "error": service.load_error,
    }))
}

/// For check-ins: whether Buzu may get the user's attention now (Buzu shown
/// and active, inbox not set to quiet, Windows not in Do not disturb or a
/// presentation).
pub(crate) fn attention_allowed(app: &AppHandle) -> bool {
    app.try_state::<Service>().is_some_and(|service| {
        let gate = *service.gate.borrow();
        allows_attention(gate, &service.store.lock().unwrap().preferences)
    })
}

/// For check-ins: titles of reminders that went off at least `older_ms` ago
/// and are still unread, newest first.
pub(crate) fn unread_reminders(app: &AppHandle, older_ms: u64) -> Vec<String> {
    let Some(service) = app.try_state::<Service>() else {
        return vec![];
    };
    let cutoff = now().saturating_sub(older_ms);
    let store = service.store.lock().unwrap();
    store
        .inbox
        .iter()
        .filter(|n| n.reminder && !n.read && n.created_at <= cutoff)
        .map(|n| n.title.clone())
        .collect()
}

fn allows_attention(gate: Gate, prefs: &Preferences) -> bool {
    gate.background_allowed
        && !prefs.quiet
        && (!prefs.respect_windows || windows_allows_attention())
}

fn focus_finished(app: &AppHandle, service: &Service) {
    let gate = *service.gate.borrow();
    if !allows_attention(gate, &service.store.lock().unwrap().preferences)
        || app.state::<crate::chat::ChatService>().busy()
        || app.state::<crate::speech::Service>().idle().is_err()
    {
        return;
    }
    let _ = app.emit_to("companion", "buzu-focus-finished", ());
}

/// Buzu looks up and shows the reminder in a bubble when it is due.
fn reminder_reaction(app: &AppHandle, service: &Service, title: &str) {
    let gate = *service.gate.borrow();
    if !allows_attention(gate, &service.store.lock().unwrap().preferences)
        || app.state::<crate::speech::Service>().idle().is_err()
    {
        return;
    }
    let _ = app.emit_to("companion", "buzu-reminder-due", title);
}

/// A reminder from the voice assistant, shown on screen when it is due.
pub(crate) fn schedule_voice(app: &AppHandle, title: &str, delay: u64) -> Result<u64, String> {
    let service = app.state::<Service>();
    let id = service.modify(|store| {
        let gate = *service.gate.borrow();
        if gate.private || gate.suspended {
            return Err("Context access is paused".into());
        }
        store.schedule_in(title, delay, false, true)
    })?;
    service.wake.notify_one();
    changed(app);
    Ok(id)
}

async fn show_reminder(app: &AppHandle, reminder: Reminder) {
    let service = app.state::<Service>();
    let _ = crate::screen_message::show(
        app,
        &reminder.title,
        crate::screen_message::Style::Reminder {
            focus: reminder.focus,
        },
        false,
        || {
            allows_attention(
                *service.gate.borrow(),
                &service.store.lock().unwrap().preferences,
            )
        },
    )
    .await;
}

#[tauri::command]
pub(crate) async fn context_clock_preview(
    window: WebviewWindow,
    face: crate::screen_message::ClockStyle,
    sound: bool,
) -> Result<(), String> {
    check_access(&window, true)?;
    clock::preview(window.app_handle(), face, sound).await
}

#[tauri::command]
pub(crate) fn context_settings(window: WebviewWindow) -> Result<serde_json::Value, String> {
    check_access(&window, true)?;
    let service = window.state::<Service>();
    let store = service.store.lock().unwrap();
    Ok(serde_json::json!({
        "preferences": store.preferences, "clock": store.clock, "reminders": store.reminders, "source": store.source,
        "memoryEnabled": store.memory_enabled, "notes": store.notes, "error": service.load_error,
        "heartbeat": *service.status.lock().unwrap()
    }))
}

pub(crate) fn clean(text: &str, limit: usize) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > limit || text.chars().any(char::is_control) {
        return Err(format!("Enter 1–{limit} characters on one line"));
    }
    Ok(text.into())
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Change {
    Preferences {
        preferences: Preferences,
    },
    Clock {
        preferences: clock::Preferences,
    },
    Schedule {
        title: String,
        minutes: u16,
        focus: bool,
        #[serde(default)]
        on_screen: bool,
    },
    CancelReminder {
        id: u64,
    },
    Read {
        id: u64,
    },
    ReadAll,
    ClearAll,
    Dismiss {
        id: u64,
    },
    Snooze {
        id: u64,
    },
    Source {
        source: Option<mcp::Source>,
    },
    MemoryEnabled {
        enabled: bool,
    },
    SaveNote {
        id: Option<u64>,
        text: String,
    },
    DeleteNote {
        id: u64,
    },
}

#[tauri::command]
pub(crate) fn context_change(window: WebviewWindow, change: Change) -> Result<(), String> {
    check_access(
        &window,
        // The island may mark read, snooze or finish (dismiss) a reminder.
        !matches!(
            change,
            Change::Read { .. }
                | Change::ReadAll
                | Change::ClearAll
                | Change::Snooze { .. }
                | Change::Dismiss { .. }
        ),
    )?;
    let app = window.app_handle();
    let service = window.state::<Service>();
    let reschedule = matches!(change, Change::Preferences { .. } | Change::Source { .. });
    let old_schedule_source = matches!(change, Change::Source { .. }).then(|| schedule_source(app));
    let clock_changed = matches!(change, Change::Clock { .. } | Change::Preferences { .. });
    service.modify(|store| {
        match change {
            Change::Preferences { preferences } => {
                if !(5..=240).contains(&preferences.interval_minutes) {
                    return Err("Choose an interval from 5 to 240 minutes".into());
                }
                store.preferences = preferences;
            }
            Change::Clock { preferences } => {
                preferences.validate()?;
                store.clock = preferences;
            }
            Change::Schedule {
                title,
                minutes,
                focus,
                on_screen,
            } => {
                store.schedule(&title, minutes, focus, on_screen)?;
            }
            Change::CancelReminder { id } => store.reminders.retain(|reminder| reminder.id != id),
            Change::Read { id } => {
                if let Some(notice) = store.inbox.iter_mut().find(|notice| notice.id == id) {
                    notice.read = true;
                }
            }
            Change::ReadAll => store.inbox.iter_mut().for_each(|notice| notice.read = true),
            Change::ClearAll => store.inbox.clear(),
            Change::Dismiss { id } => store.inbox.retain(|notice| notice.id != id),
            Change::Snooze { id } => {
                if store.reminders.len() >= 32 {
                    return Err("Cancel a scheduled reminder first".into());
                }
                let index = store
                    .inbox
                    .iter()
                    .position(|notice| notice.id == id && notice.reminder)
                    .ok_or("Reminder not found")?;
                let notice = store.inbox.remove(index);
                store.reminders.push(Reminder {
                    id,
                    title: notice.title,
                    due_at: now() + 10 * MINUTE,
                    focus: false,
                    on_screen: notice.on_screen,
                });
            }
            Change::Source { source } => {
                if let Some(source) = &source {
                    source.validate()?;
                }
                if source != store.source {
                    store.last_digest = None;
                    store.latest_source_notice = None;
                }
                store.source = source;
            }
            Change::MemoryEnabled { enabled } => store.memory_enabled = enabled,
            Change::SaveNote { id, text } => {
                let text = clean(&text, 200)?;
                if let Some(id) = id {
                    let index = store
                        .notes
                        .iter()
                        .position(|note| note.id == id)
                        .ok_or("Memory note not found")?;
                    store.notes.remove(index);
                    store.notes.push(Note { id, text });
                } else {
                    if store.notes.len() >= 24 {
                        return Err("Remove a memory note first".into());
                    }
                    let id = store.allocate();
                    store.notes.push(Note { id, text });
                }
            }
            Change::DeleteNote { id } => store.notes.retain(|note| note.id != id),
        }
        Ok(())
    })?;
    if reschedule {
        service.revise();
    }
    if old_schedule_source.is_some_and(|previous| previous != schedule_source(app)) {
        crate::activity::schedule_source_changed(app);
    }
    if clock_changed {
        service.clock_wake.notify_one();
        crate::screen_message::clear(app, Some("clock"));
        stop_clock_sound();
    }
    service.wake.notify_one();
    changed(app);
    Ok(())
}

#[tauri::command]
pub(crate) async fn context_discover(
    window: WebviewWindow,
    source: mcp::Source,
) -> Result<Vec<mcp::Resource>, String> {
    check_access(&window, true)?;
    source.validate()?;
    let service = window.state::<Service>();
    let mut gate = service.gate.subscribe();
    if gate.borrow_and_update().private || gate.borrow().suspended {
        return Err("Context access is paused".into());
    }
    let _operation = service
        .operation
        .try_lock()
        .map_err(|_| "A context check is already running")?;
    tokio::select! {
        biased;
        _ = gate.changed() => Err("Context access stopped".into()),
        result = mcp::discover(&service.client, &source) => result,
    }
}

#[tauri::command]
pub(crate) async fn context_check_now(window: WebviewWindow) -> Result<(), String> {
    check_access(&window, true)?;
    check_source(window.app_handle(), true, None, None)
        .await
        .map(|_| ())
}

pub(crate) fn schedule_from_recipe(
    app: &AppHandle,
    title: &str,
    minutes: u16,
    focus: bool,
) -> Result<u64, String> {
    let service = app.state::<Service>();
    let id = service.modify(|store| {
        let gate = *service.gate.borrow();
        if gate.private || gate.suspended {
            return Err("Context access is paused".into());
        }
        store.schedule(title, minutes, focus, false)
    })?;
    service.wake.notify_one();
    changed(app);
    Ok(id)
}

pub(crate) async fn check_from_recipe(
    app: &AppHandle,
    cancel: watch::Receiver<bool>,
) -> Result<String, String> {
    check_source(app, true, Some(cancel), None).await
}

fn active_tool_source(service: &Service) -> Result<(mcp::Source, watch::Receiver<Gate>), String> {
    if let Some(error) = &service.load_error {
        return Err(error.clone());
    }
    let mut gate = service.gate.subscribe();
    let initial = *gate.borrow_and_update();
    if initial.private || initial.suspended {
        return Err("Context access is paused".into());
    }
    let source = service
        .store
        .lock()
        .unwrap()
        .source
        .clone()
        .ok_or("Connect an MCP server in Integrations")?;
    Ok((source, gate))
}

pub(crate) async fn recipe_tools(app: &AppHandle) -> Result<Vec<mcp::Tool>, String> {
    let service = app.state::<Service>();
    let (source, mut gate) = active_tool_source(&service)?;
    let _operation = service
        .operation
        .try_lock()
        .map_err(|_| "Another context operation is already running")?;
    tokio::select! {
        biased;
        _ = gate.changed() => Err("Tool discovery stopped".into()),
        tools = mcp::discover_tools(&service.client, &source) => tools,
    }
}

pub(crate) async fn recipe_tool(
    app: &AppHandle,
    binding: &mcp::ToolBinding,
    arguments: &serde_json::Value,
    dispatched: &AtomicBool,
    mut cancel: watch::Receiver<bool>,
) -> Result<String, String> {
    let service = app.state::<Service>();
    let (source, mut gate) = active_tool_source(&service)?;
    if source.identity() != binding.connection_key
        || source.name != binding.source
        || source.destination() != binding.destination
    {
        return Err("The connection changed. Update the tool step from the current catalog".into());
    }
    let _operation = service
        .operation
        .try_lock()
        .map_err(|_| "Another context operation is already running")?;
    mcp::call_tool(
        &service.client,
        &source,
        binding,
        arguments,
        dispatched,
        async {
            if *cancel.borrow_and_update() {
                return;
            }
            tokio::select! { _ = gate.changed() => {}, _ = cancel.changed() => {} }
        },
    )
    .await
}

fn schedule_key(source: &mcp::Source) -> Option<String> {
    let resource = source.resource.as_ref()?;
    let mut hash = Sha256::new();
    hash.update(source.identity());
    hash.update(&resource.uri);
    Some(format!("{:x}", hash.finalize()))
}

pub(crate) fn schedule_source(app: &AppHandle) -> Option<(String, String)> {
    let service = app.try_state::<Service>()?;
    let store = service.store.lock().unwrap();
    let source = store.source.as_ref()?;
    let resource = source.resource.as_ref()?;
    Some((
        schedule_key(source)?,
        format!("{} · {}", source.name, resource.name),
    ))
}

pub(crate) async fn refresh_schedule(app: &AppHandle) -> Result<(), String> {
    let (key, _) = schedule_source(app).ok_or("Select a readable resource in Integrations")?;
    let lease = crate::activity::schedule_lease(app, &key)
        .ok_or("Connect the schedule from Activity first")??;
    check_source(app, true, None, Some((key, lease)))
        .await
        .map(|_| ())
}

async fn check_source(
    app: &AppHandle,
    explicit: bool,
    cancel: Option<watch::Receiver<bool>>,
    requested_schedule: Option<(String, u64)>,
) -> Result<String, String> {
    let service = app.state::<Service>();
    let mut gate = service.gate.subscribe();
    let initial = *gate.borrow_and_update();
    if initial.private || initial.suspended || (!explicit && !initial.background_allowed) {
        return if explicit {
            Err("Context access is paused".into())
        } else {
            Ok(String::new())
        };
    }
    if let Some(error) = &service.load_error {
        return Err(error.clone());
    }
    let _operation = service
        .operation
        .try_lock()
        .map_err(|_| "A context check is already running")?;
    let (source, last_digest, local_summary) = {
        let store = service.store.lock().unwrap();
        if !explicit && !store.preferences.heartbeat {
            return Ok(String::new());
        }
        let source = store
            .source
            .clone()
            .ok_or("Connect a context source before checking")?;
        if source.resource.is_none() {
            return Err("Select a readable resource in Integrations".into());
        }
        (
            source,
            store.last_digest.clone(),
            store.preferences.local_summary,
        )
    };
    service.status.lock().unwrap().checking = true;
    changed(app);
    let summary_gate = gate.clone();
    let commit_gate = gate.clone();
    let schedule = schedule_key(&source)
        .and_then(|key| crate::activity::schedule_lease(app, &key).map(|lease| (key, lease)));
    let work = async {
        let schedule = schedule
            .map(|(key, lease)| lease.map(|lease| (key, lease)))
            .transpose()?;
        if requested_schedule.is_some() && requested_schedule != schedule {
            return Err("The approved schedule connection changed".into());
        }
        let contents = mcp::read(&service.client, &source).await;
        if let Some((key, lease)) = &schedule {
            if *commit_gate.borrow() != initial
                || service.store.lock().unwrap().source.as_ref() != Some(&source)
            {
                return Err("Context check stopped".into());
            }
            return crate::activity::schedule_result(
                app,
                key,
                *lease,
                contents
                    .as_deref()
                    .map_err(|_| "The connected schedule could not be read"),
            )
            .map(|count| format!("Schedule refreshed with {count} blocks"));
        }
        let contents = contents?;
        let parsed = serde_json::from_str::<serde_json::Value>(&contents);
        if parsed
            .as_ref()
            .is_ok_and(|value| value["schema"] == "buzu.schedule.v1")
        {
            return Ok("Connect this schedule in Activity to use its blocks".into());
        }
        let canonical = parsed.map_or_else(
            |_| contents.split_whitespace().collect::<Vec<_>>().join(" "),
            |value| value.to_string(),
        );
        let digest = format!("{:x}", Sha256::digest(canonical.as_bytes()));
        if last_digest.as_deref() == Some(&digest) {
            return Ok("No change in the selected resource".into());
        }
        let summary = if local_summary && !contents.trim().is_empty() {
            crate::chat::summarize_context(app, &contents, summary_gate).await
        } else {
            None
        };
        // No model actions are interpreted. Only a short display string can be stored.
        if *commit_gate.borrow() != initial {
            return Err("Context check stopped".into());
        }
        let resource = source
            .resource
            .as_ref()
            .ok_or("Choose a context resource")?;
        let detail = summary.unwrap_or_else(|| {
            let preview = contents.split_whitespace().collect::<Vec<_>>().join(" ");
            if preview.is_empty() {
                "The selected resource is empty.".into()
            } else {
                preview.chars().take(200).collect()
            }
        });
        service.modify(|store| {
            if store.source.as_ref() != Some(&source) || *commit_gate.borrow() != initial {
                return Err("Context check stopped".into());
            }
            let id = store.allocate();
            store.push(Notice {
                id,
                title: resource.name.clone(),
                detail,
                source: source.name.clone(),
                created_at: now(),
                read: false,
                reminder: false,
                on_screen: false,
            });
            store.last_digest = Some(digest);
            store.latest_source_notice = Some(id);
            Ok(())
        })?;
        Ok("An update was added to the inbox".into())
    };
    tokio::pin!(work);
    let result: Result<String, String> = tokio::select! {
        biased;
        _ = gate.changed() => Err("Context check stopped".into()),
        _ = async {
            if let Some(mut cancel) = cancel {
                if !*cancel.borrow_and_update() { let _ = cancel.changed().await; }
            } else { std::future::pending::<()>().await; }
        } => Err("Context check stopped".into()),
        result = &mut work => result,
    };
    {
        let mut status = service.status.lock().unwrap();
        status.checking = false;
        status.last_check_at = Some(now());
        status.result = Some(match &result {
            Ok(message) | Err(message) => message.clone(),
        });
    }
    changed(app);
    result
}

/// Adds a Buzu-owned notice (for example an available update) to the inbox
/// and offers it as the compact island banner.
pub(crate) fn post_notice(
    app: &AppHandle,
    title: &str,
    detail: &str,
    source: &str,
) -> Result<(), String> {
    let Some(service) = app.try_state::<Service>() else {
        return Ok(());
    };
    let at = now();
    let id = service.modify(|store| {
        let id = store.allocate();
        store.push(Notice {
            id,
            title: title.into(),
            detail: detail.into(),
            source: source.into(),
            created_at: at,
            read: false,
            reminder: false,
            on_screen: false,
        });
        Ok(id)
    })?;
    promote_banner(&mut service.banner.lock().unwrap(), id, at);
    changed(app);
    Ok(())
}

pub(crate) fn start(app: AppHandle) {
    clock::start(app.clone());
    tauri::async_runtime::spawn(async move {
        let service = app.state::<Service>();
        if service.load_error.is_some() {
            return;
        }
        let mut gate = service.gate.subscribe();
        let mut heartbeat = None;
        let mut last_revision = None;
        loop {
            let scope = *gate.borrow_and_update();
            let (reminder_at, interval) = {
                let store = service.store.lock().unwrap();
                let reminder_at = if scope.private || scope.suspended {
                    None
                } else {
                    store.reminders.iter().map(|reminder| reminder.due_at).min()
                };
                let interval = (scope.background_allowed
                    && store.preferences.heartbeat
                    && store
                        .source
                        .as_ref()
                        .is_some_and(|source| source.resource.is_some()))
                .then(|| Duration::from_secs(u64::from(store.preferences.interval_minutes) * 60));
                (reminder_at, interval)
            };
            if last_revision != Some(scope.revision) || heartbeat.is_none() || interval.is_none() {
                heartbeat = interval.map(|interval| Instant::now() + interval);
                last_revision = Some(scope.revision);
            }
            let next_check = heartbeat.map(|due| {
                now() + due.saturating_duration_since(Instant::now()).as_millis() as u64
            });
            {
                let mut status = service.status.lock().unwrap();
                if status.next_check_at.map(|time| time / 1000)
                    != next_check.map(|time| time / 1000)
                {
                    status.next_check_at = next_check;
                    drop(status);
                    changed(&app);
                }
            }
            // The native scheduler sleeps until an explicit settings/lifecycle change or the next deadline.
            let reminder = reminder_at
                .map(|time| Instant::now() + Duration::from_millis(time.saturating_sub(now())));
            let deadline = reminder.into_iter().chain(heartbeat).min();
            tokio::select! {
                biased;
                _ = gate.changed() => continue,
                _ = service.wake.notified() => continue,
                _ = async { if let Some(deadline) = deadline { tokio::time::sleep_until(deadline).await; }
                    else { std::future::pending::<()>().await; } } => {}
            }
            if reminder_at.is_some_and(|deadline| deadline <= now())
                && !gate.borrow().private
                && !gate.borrow().suspended
            {
                match service.modify(|store| Ok(store.deliver_due(now()))) {
                    Ok(delivery) if delivery.count > 0 => {
                        if let Some(id) = delivery.banner_id.filter(|_| {
                            let snapshot = crate::snapshot(&app);
                            let attention_gate = *gate.borrow();
                            !snapshot.expanded
                                && app.state::<crate::speech::Service>().idle().is_ok()
                                && allows_attention(
                                    attention_gate,
                                    &service.store.lock().unwrap().preferences,
                                )
                        }) {
                            promote_banner(&mut service.banner.lock().unwrap(), id, now());
                        }
                        changed(&app);
                        if delivery.focus_finished {
                            focus_finished(&app, &service);
                        }
                        if let Some(title) = delivery.reaction.clone() {
                            reminder_reaction(&app, &service, &title);
                        }
                        if let Some(reminder) = delivery.on_screen {
                            let app = app.clone();
                            tauri::async_runtime::spawn(async move {
                                show_reminder(&app, reminder).await
                            });
                        }
                    }
                    Err(_) => tokio::time::sleep(Duration::from_secs(60)).await,
                    _ => {}
                }
            }
            if heartbeat.is_some_and(|deadline| deadline <= Instant::now()) {
                heartbeat = None;
                let _ = check_source(&app, false, None, None).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delivering_due_reminders_is_idempotent_and_does_not_consume_future_work() {
        let mut store = Store::default();
        store.reminders.push(Reminder {
            id: 1,
            title: "Focus".into(),
            focus: true,
            on_screen: true,
            due_at: 11,
        });
        store.reminders.push(Reminder {
            id: 2,
            title: "Later".into(),
            focus: false,
            on_screen: true,
            due_at: 12,
        });
        let delivery = store.deliver_due(11);
        assert_eq!(delivery.count, 1);
        assert!(delivery.focus_finished);
        assert_eq!(delivery.on_screen.unwrap().title, "Focus");
        assert!(delivery.banner_id.is_none());
        assert_eq!(store.deliver_due(11).count, 0);
        assert_eq!(store.inbox[0].source, "Buzu Focus");
        assert_eq!(store.inbox[0].created_at, 11);
        assert_eq!(store.reminders[0].id, 2);
        let late = store.deliver_due(10_000);
        assert_eq!(late.count, 1);
        assert!(!late.focus_finished && late.on_screen.is_none());
        assert!(late.banner_id.is_none());
    }

    #[test]
    fn batch_keeps_every_reminder_and_promotes_only_the_highest_priority() {
        let mut store = Store::default();
        for (id, due_at, focus) in [(1, 8_000, true), (2, 9_000, false), (3, 1_000, true)] {
            store.reminders.push(Reminder {
                id,
                due_at,
                focus,
                title: id.to_string(),
                on_screen: false,
            });
        }
        let delivery = store.deliver_due(10_000);
        assert_eq!(delivery.count, 3);
        assert_eq!(delivery.banner_id, Some(1));
        assert_eq!(store.inbox.len(), 3);
    }

    #[test]
    fn cooldown_keeps_the_first_banner_from_being_replaced_or_extended() {
        let mut last = None;
        promote_banner(&mut last, 1, 1_000);
        let expires_at = last.unwrap().expires_at;
        assert_eq!(expires_at, 1_000 + BANNER_DURATION);
        promote_banner(&mut last, 2, expires_at - 1);
        promote_banner(&mut last, 3, expires_at + BANNER_COOLDOWN - 1);
        assert_eq!(last.unwrap().id, 1);
        assert_eq!(last.unwrap().expires_at, expires_at);
        promote_banner(&mut last, 4, expires_at + BANNER_COOLDOWN);
        assert_eq!(last.unwrap().id, 4);
    }
}
