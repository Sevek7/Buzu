//! Local, opt-in foreground usage. Views never supply foreground observations.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::Notify;

mod schedule;
#[cfg(windows)]
mod windows;

const TICK: u64 = 5_000;
const DAY: u64 = 86_400_000;
const MAX_SLICES: usize = 12_000;
const MAX_FILE: u64 = 6_000_000;
const SUGGESTION_COOLDOWN: u64 = 30 * 60_000;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    General,
    Reader,
    Notes,
    Development,
    Design,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Category {
    General,
    Study,
    Development,
    Design,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct App {
    key: String,
    name: String,
    kind: Kind,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    app: App,
    start: u64,
    end: u64,
}

#[derive(Clone, Serialize, Deserialize)]
struct Focus {
    start: u64,
    end: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Study,
    Focus,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Suggestion {
    id: u64,
    mode: Mode,
    reason: String,
    applied: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Settings {
    enabled: bool,
    automatic: bool,
    idle_minutes: u8,
    retention_days: u8,
    excluded: BTreeMap<String, String>,
    categories: BTreeMap<String, Category>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            automatic: false,
            idle_minutes: 2,
            retention_days: 30,
            excluded: BTreeMap::new(),
            categories: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Store {
    settings: Settings,
    usage: Vec<Usage>,
    focus: Vec<Focus>,
    suggestions: Vec<Suggestion>,
    last_auto: u64,
    schedule_binding: Option<String>,
}

impl Store {
    fn expiration(&self) -> Option<u64> {
        self.usage
            .first()
            .map(|row| row.end)
            .into_iter()
            .chain(self.focus.iter().map(|row| row.end))
            .chain(self.suggestions.iter().map(|row| row.id))
            .min()
            .map(|oldest| oldest.saturating_add(u64::from(self.settings.retention_days) * DAY))
    }

    fn trim(&mut self, now: u64) -> bool {
        let cutoff = now.saturating_sub(u64::from(self.settings.retention_days) * DAY);
        let lengths = (self.usage.len(), self.focus.len(), self.suggestions.len());
        self.usage.retain(|row| row.end > cutoff);
        self.focus.retain(|row| row.end > cutoff);
        self.suggestions.retain(|row| row.id > cutoff);
        if self.usage.len() > MAX_SLICES {
            self.usage.drain(..self.usage.len() - MAX_SLICES);
        }
        lengths != (self.usage.len(), self.focus.len(), self.suggestions.len())
    }

    fn append(&mut self, app: App, start: u64, end: u64) {
        if let Some(last) = self.usage.last_mut() {
            if start < last.end {
                return;
            }
            if last.app.key == app.key && last.end == start {
                last.end = end;
                return;
            }
        }
        self.usage.push(Usage { app, start, end });
    }

    fn category(&self, app: &App) -> Category {
        self.settings
            .categories
            .get(&app.key)
            .copied()
            .unwrap_or(match app.kind {
                Kind::General => Category::General,
                Kind::Reader | Kind::Notes => Category::Study,
                Kind::Development => Category::Development,
                Kind::Design => Category::Design,
            })
    }

    fn recommendation(&self, now: u64, current: &App) -> Option<(Mode, String)> {
        let category = self.category(current);
        if category == Category::Study {
            let from = now.saturating_sub(20 * 60_000);
            let mut reader = 0;
            let mut notes = 0;
            for row in self.usage.iter().rev().take_while(|row| row.end > from) {
                if self.category(&row.app) != Category::Study
                    || self.settings.excluded.contains_key(&row.app.key)
                {
                    continue;
                }
                let elapsed = row.end.saturating_sub(row.start.max(from));
                match row.app.kind {
                    Kind::Reader => reader += elapsed,
                    Kind::Notes => notes += elapsed,
                    _ => {}
                }
            }
            if reader >= 60_000 && notes >= 60_000 {
                return Some((
                    Mode::Study,
                    "You used both a PDF reader and a notes app in the last 20 minutes.".into(),
                ));
            }
        }
        if matches!(category, Category::Development | Category::Design) {
            let last = self.usage.last()?;
            if last.app.key == current.key
                && last.end == now
                && last.end - last.start >= 10 * 60_000
            {
                return Some((
                    Mode::Focus,
                    format!("You spent 10 active minutes in {}.", current.name),
                ));
            }
        }
        None
    }
}

#[derive(Default)]
struct Runtime {
    store: Store,
    permitted: bool,
    locked: bool,
    previous: Option<(u64, App)>,
    focus_until: Option<u64>,
    suggestion: Option<Suggestion>,
    suggestion_seen: u64,
    idle: bool,
    dirty: bool,
    last_saved: u64,
    generation: u64,
    schedule: schedule::Schedule,
    published_schedule: Option<schedule::Block>,
}

impl Runtime {
    fn collecting(&self) -> bool {
        self.store.settings.enabled && self.permitted && !self.locked
    }

    fn stop_segment(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.previous = None;
        self.focus_until = None;
        self.suggestion = None;
        self.idle = false;
    }

    fn scheduled(&self, at: u64) -> Option<&schedule::Block> {
        (self.permitted && !self.locked)
            .then(|| self.schedule.active(at))
            .flatten()
    }

    fn observe(&mut self, now: u64, idle_for: u64, current: Option<App>) {
        if !self.collecting() {
            self.stop_segment();
            return;
        }
        self.idle = idle_for >= u64::from(self.store.settings.idle_minutes) * 60_000;
        let end = now.saturating_sub(
            idle_for.saturating_sub(u64::from(self.store.settings.idle_minutes) * 60_000),
        );
        if let Some((start, app)) = self.previous.take() {
            // Delayed samples (sleep, debugger pause or time changes) never backfill a gap.
            if now.saturating_sub(start) <= TICK * 2 && end > start {
                self.store.append(app, start, end);
                self.dirty = true;
            }
        }
        let current = current
            .filter(|app| !self.idle && !self.store.settings.excluded.contains_key(&app.key));
        if let Some(app) = &current {
            self.previous = Some((now, app.clone()));
        }
        if let Some(deadline) = self.focus_until {
            if let Some(focus) = self.store.focus.last_mut() {
                let end = now.min(deadline);
                if end >= focus.end && end - focus.end <= TICK * 2 {
                    focus.end = end;
                    self.dirty = true;
                }
            }
            if now >= deadline {
                self.focus_until = None;
            }
        }
        let recommendation = current
            .as_ref()
            .and_then(|app| self.store.recommendation(now, app));
        if let Some((mode, reason)) = recommendation {
            self.suggestion_seen = now;
            if self
                .suggestion
                .as_ref()
                .is_none_or(|entry| entry.mode != mode)
            {
                if let Some(previous) = self.store.suggestions.last().filter(|entry| {
                    entry.mode == mode && now.saturating_sub(entry.id) < SUGGESTION_COOLDOWN
                }) {
                    self.suggestion = Some(previous.clone());
                } else {
                    let entry = Suggestion {
                        id: now,
                        mode,
                        reason,
                        applied: false,
                    };
                    self.suggestion = Some(entry.clone());
                    self.store.suggestions.push(entry);
                    cap(&mut self.store.suggestions, 200);
                    self.dirty = true;
                }
            }
        } else if current.is_some()
            || self.idle
            || now.saturating_sub(self.suggestion_seen) > 120_000
        {
            self.suggestion = None;
        }
        self.dirty |= self.store.trim(now);
    }
}

fn cap<T>(rows: &mut Vec<T>, max: usize) {
    if rows.len() > max {
        rows.drain(..rows.len() - max);
    }
}

pub(crate) struct Service {
    path: PathBuf,
    state: Mutex<Runtime>,
    storage: Mutex<()>,
    wake: Notify,
    checkpoint: AtomicBool,
    load_error: Option<String>,
}

impl Service {
    pub(crate) fn new(path: PathBuf) -> Self {
        let result = read_store(&path);
        let load_error = result.as_ref().err().cloned();
        let mut store = result.unwrap_or_default();
        let dirty = store.trim(now());
        Self {
            path,
            wake: Notify::new(),
            checkpoint: AtomicBool::new(false),
            storage: Mutex::new(()),
            load_error,
            state: Mutex::new(Runtime {
                store,
                dirty,
                ..Runtime::default()
            }),
        }
    }

    fn write(&self, store: &Store) -> Result<(), String> {
        let storage = serde_json::to_vec(store).map_err(|_| "Cannot prepare activity history")?;
        let temporary = self.path.with_extension("tmp");
        if fs::create_dir_all(self.path.parent().ok_or("Invalid activity storage path")?)
            .and_then(|_| fs::write(&temporary, storage))
            .and_then(|_| fs::rename(&temporary, &self.path))
            .is_err()
        {
            let _ = fs::remove_file(temporary);
            return Err("Cannot save activity history".into());
        }
        Ok(())
    }

    fn flush(&self) {
        let _write = self.storage.lock().unwrap();
        let store = {
            let mut state = self.state.lock().unwrap();
            if !state.dirty {
                return;
            }
            state.dirty = false;
            state.last_saved = now();
            state.store.clone()
        };
        if self.write(&store).is_err() {
            self.state.lock().unwrap().dirty = true;
        }
    }
}

fn read_store(path: &Path) -> Result<Store, String> {
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Store::default()),
        Err(_) => return Err("Cannot read activity history".into()),
    };
    if meta.len() > MAX_FILE {
        return Err("Activity history exceeds its storage limit".into());
    }
    let store: Store =
        serde_json::from_slice(&fs::read(path).map_err(|_| "Cannot read activity history")?)
            .map_err(|_| "Activity history is damaged")?;
    if !valid_settings(&store.settings)
        || store.usage.len() > MAX_SLICES
        || store.focus.len() > 400
        || store.suggestions.len() > 200
        || store
            .usage
            .iter()
            .any(|row| row.end <= row.start || !valid_key(&row.app.key) || row.app.name.len() > 192)
        || store
            .usage
            .windows(2)
            .any(|pair| pair[0].end > pair[1].start)
    {
        return Err("Activity history is damaged".into());
    }
    Ok(store)
}

fn valid_key(key: &str) -> bool {
    key.split_once(':').is_some_and(|(kind, hash)| {
        matches!(kind, "app" | "exe")
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

fn valid_settings(settings: &Settings) -> bool {
    (1..=15).contains(&settings.idle_minutes)
        && matches!(settings.retention_days, 7 | 30 | 90)
        && settings.excluded.len() <= 128
        && settings.categories.len() <= 128
        && settings
            .excluded
            .iter()
            .all(|(key, name)| valid_key(key) && name.len() <= 192)
        && settings.categories.keys().all(|key| valid_key(key))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(crate) fn sync_lifecycle(app: &AppHandle, snapshot: &crate::Snapshot) {
    let Some(service) = app.try_state::<Service>() else {
        return;
    };
    let mut state = service.state.lock().unwrap();
    let permitted = !snapshot.suspended && !snapshot.settings.companion.privacy;
    if permitted == state.permitted {
        return;
    }
    state.permitted = permitted;
    if !permitted {
        state.stop_segment();
        state.schedule.generation = state.schedule.generation.wrapping_add(1);
    }
    drop(state);
    service.checkpoint.store(true, Ordering::Release);
    service.wake.notify_one();
    emit_change(app);
}

pub(crate) fn schedule_source_changed(app: &AppHandle) {
    let Some(service) = app.try_state::<Service>() else {
        return;
    };
    let current = crate::context::schedule_source(app);
    let mut state = service.state.lock().unwrap();
    if current.as_ref().map(|(key, _)| key) != state.store.schedule_binding.as_ref()
        && state.store.schedule_binding.take().is_some()
    {
        state.dirty = true;
        service.checkpoint.store(true, Ordering::Release);
    }
    state.schedule.clear();
    drop(state);
    service.wake.notify_one();
    emit_change(app);
}

pub(crate) fn schedule_lease(app: &AppHandle, key: &str) -> Option<Result<u64, &'static str>> {
    let service = app.try_state::<Service>()?;
    let state = service.state.lock().unwrap();
    (state.store.schedule_binding.as_deref() == Some(key)).then(|| {
        if state.permitted && !state.locked {
            Ok(state.schedule.generation)
        } else {
            Err("Schedule access is paused")
        }
    })
}

pub(crate) fn schedule_result(
    app: &AppHandle,
    key: &str,
    lease: u64,
    result: Result<&str, &str>,
) -> Result<usize, String> {
    let service = app.state::<Service>();
    let mut state = service.state.lock().unwrap();
    if !state.permitted
        || state.locked
        || state.schedule.generation != lease
        || state.store.schedule_binding.as_deref() != Some(key)
    {
        return Err("Schedule access was paused or disconnected".into());
    }
    let result = state.schedule.update(result);
    drop(state);
    service.wake.notify_one();
    emit_change(app);
    result
}

#[cfg(windows)]
pub(crate) fn lock_changed(app: &AppHandle, locked: bool) {
    let Some(service) = app.try_state::<Service>() else {
        return;
    };
    let mut state = service.state.lock().unwrap();
    if state.locked == locked {
        return;
    }
    state.locked = locked;
    if locked {
        state.stop_segment();
        state.schedule.generation = state.schedule.generation.wrapping_add(1);
    }
    drop(state);
    service.checkpoint.store(true, Ordering::Release);
    service.wake.notify_one();
    emit_change(app);
}

fn emit_change(app: &AppHandle) {
    let _ = app.emit("activity-suggestion-changed", ());
    let _ = app.emit_to("dashboard", "activity-updated", ());
}

#[cfg(windows)]
pub(crate) fn start(app: AppHandle) {
    schedule_source_changed(&app);
    tauri::async_runtime::spawn(async move {
        let mut sampler = windows::Sampler::default();
        loop {
            let service = app.state::<Service>();
            let delay = {
                let state = service.state.lock().unwrap();
                let at = now();
                let activity = if state.collecting() {
                    Some(TICK)
                } else {
                    if state.dirty {
                        Some(state.last_saved.saturating_add(30_000).saturating_sub(at))
                    } else {
                        state.store.expiration().map(|end| end.saturating_sub(at))
                    }
                };
                activity
                    .into_iter()
                    .chain(state.schedule.next_change(at).map(|time| time - at))
                    .min()
            };
            if let Some(delay) = delay {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(delay)) => {}
                    _ = service.wake.notified() => {}
                }
            } else {
                service.wake.notified().await;
                sampler = windows::Sampler::default();
            }
            let handle = app.clone();
            if let Ok(next) = tauri::async_runtime::spawn_blocking(move || {
                let service = handle.state::<Service>();
                let generation = {
                    let state = service.state.lock().unwrap();
                    state.collecting().then_some(state.generation)
                };
                let observation = generation.and_then(|_| sampler.read());
                let mut state = service.state.lock().unwrap();
                let before = state.suggestion.clone();
                let at = now();
                if state.collecting() && generation == Some(state.generation) {
                    if let Some((idle_for, observed)) = observation {
                        state.observe(at, idle_for, observed);
                    } else {
                        state.stop_segment();
                    }
                }
                state.dirty |= state.store.trim(at);
                let flush = service.checkpoint.swap(false, Ordering::AcqRel)
                    || at.saturating_sub(state.last_saved) >= 30_000
                    || !state.collecting() && state.store.expiration().is_none();
                let changed = before != state.suggestion;
                let active_schedule = state.scheduled(at).cloned();
                let schedule_changed = active_schedule != state.published_schedule;
                state.published_schedule = active_schedule;
                drop(state);
                if flush {
                    service.flush();
                }
                if changed || schedule_changed {
                    emit_change(&handle);
                } else if handle
                    .get_webview_window("dashboard")
                    .is_some_and(|view| view.is_visible().unwrap_or(false))
                {
                    let _ = handle.emit_to("dashboard", "activity-updated", ());
                }
                sampler
            })
            .await
            {
                sampler = next;
            } else {
                sampler = windows::Sampler::default();
            }
        }
    });
}

pub(crate) fn shutdown(app: &AppHandle) {
    if let Some(service) = app.try_state::<Service>() {
        let mut state = service.state.lock().unwrap();
        state.permitted = false;
        state.stop_segment();
        drop(state);
        service.flush();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Report {
    preferences: Settings,
    collecting: bool,
    idle: bool,
    usage: Vec<Usage>,
    focus: Vec<Focus>,
    suggestions: Vec<Suggestion>,
    current: Option<Suggestion>,
    schedule: ScheduleReport,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScheduleReport {
    available_source: Option<String>,
    connected: bool,
    checked: Option<u64>,
    error: Option<String>,
    current: Option<schedule::Block>,
    upcoming: Vec<schedule::Block>,
}

#[tauri::command]
pub(crate) async fn activity_refresh_schedule(window: WebviewWindow) -> Result<(), String> {
    dashboard(&window)?;
    crate::context::refresh_schedule(window.app_handle()).await
}

#[tauri::command]
pub(crate) fn activity_report(window: WebviewWindow) -> Result<Report, String> {
    dashboard(&window)?;
    let source = crate::context::schedule_source(window.app_handle());
    let service = window.state::<Service>();
    let mut state = service.state.lock().unwrap();
    if state.store.trim(now()) {
        state.dirty = true;
        service.wake.notify_one();
    }
    let from = now().saturating_sub(8 * DAY);
    Ok(Report {
        preferences: state.store.settings.clone(),
        collecting: state.collecting(),
        idle: state.idle,
        usage: state
            .store
            .usage
            .iter()
            .filter(|row| row.end > from)
            .cloned()
            .collect(),
        focus: state
            .store
            .focus
            .iter()
            .filter(|row| row.end > from)
            .cloned()
            .collect(),
        suggestions: state
            .store
            .suggestions
            .iter()
            .filter(|row| row.id > from)
            .cloned()
            .collect(),
        current: state.suggestion.clone(),
        schedule: ScheduleReport {
            connected: source
                .as_ref()
                .is_some_and(|(key, _)| state.store.schedule_binding.as_ref() == Some(key)),
            available_source: source.map(|(_, label)| label),
            checked: state.schedule.checked,
            error: state.schedule.error.clone(),
            current: state.scheduled(now()).cloned(),
            upcoming: if state.permitted && !state.locked {
                state
                    .schedule
                    .available(now())
                    .iter()
                    .filter(|block| block.end_at > now())
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            },
        },
    })
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Edit {
    Enabled {
        value: bool,
    },
    Automatic {
        value: bool,
    },
    Idle {
        minutes: u8,
    },
    Retention {
        days: u8,
    },
    Exclusion {
        key: String,
        excluded: bool,
    },
    Category {
        key: String,
        category: Option<Category>,
    },
    ClearHistory,
    Schedule {
        enabled: bool,
    },
}

#[tauri::command]
pub(crate) async fn activity_edit(window: WebviewWindow, edit: Edit) -> Result<(), String> {
    dashboard(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        dashboard(&window)?;
        let schedule_source = matches!(edit, Edit::Schedule { .. })
            .then(|| crate::context::schedule_source(window.app_handle()))
            .flatten();
        let schedule_change = matches!(edit, Edit::Schedule { .. });
        #[cfg(windows)]
        let catalog_name = if let Edit::Exclusion {
            key,
            excluded: true,
        } = &edit
        {
            crate::windows_dock::app_catalog(window.app_handle())
                .into_iter()
                .find(|app| &app.key == key)
                .map(|app| app.name)
        } else {
            None
        };
        #[cfg(not(windows))]
        let catalog_name: Option<String> = None;
        dashboard(&window)?;
        let service = window.state::<Service>();
        let _write = service.storage.lock().unwrap();
        let mut state = service.state.lock().unwrap();
        let mut next = state.store.clone();
        match edit {
            Edit::Enabled { value } => next.settings.enabled = value,
            Edit::Automatic { value } => next.settings.automatic = value,
            Edit::Idle { minutes } => next.settings.idle_minutes = minutes,
            Edit::Retention { days } => next.settings.retention_days = days,
            Edit::Exclusion { key, excluded } => {
                if !valid_key(&key) {
                    return Err("Choose a recorded app".into());
                }
                if excluded {
                    let name = next
                        .usage
                        .iter()
                        .find(|row| row.app.key == key)
                        .map(|row| row.app.name.clone())
                        .or(catalog_name)
                        .ok_or("Choose an installed or recorded app")?;
                    next.settings.excluded.insert(key.clone(), name);
                    next.usage.retain(|row| row.app.key != key);
                    next.suggestions.clear();
                } else {
                    next.settings.excluded.remove(&key);
                }
            }
            Edit::Category { key, category } => {
                if !valid_key(&key) {
                    return Err("Choose a recorded app".into());
                }
                if let Some(category) = category {
                    next.settings.categories.insert(key, category);
                } else {
                    next.settings.categories.remove(&key);
                }
            }
            Edit::ClearHistory => {
                next.usage.clear();
                next.focus.clear();
                next.suggestions.clear();
                next.last_auto = 0;
            }
            Edit::Schedule { enabled } => {
                next.schedule_binding = if enabled {
                    Some(
                        schedule_source
                            .as_ref()
                            .ok_or("Select a readable resource in Integrations first")?
                            .0
                            .clone(),
                    )
                } else {
                    None
                };
            }
        }
        if !valid_settings(&next.settings) {
            return Err("Choose a supported activity setting".into());
        }
        next.trim(now());
        service.write(&next)?;
        state.store = next;
        if schedule_change {
            state.schedule.clear();
        }
        state.dirty = false;
        state.last_saved = now();
        state.generation = state.generation.wrapping_add(1);
        state.previous = None;
        state.suggestion = None;
        if !state.collecting() || state.store.focus.is_empty() {
            state.focus_until = None;
        }
        drop(state);
        service.wake.notify_one();
        emit_change(window.app_handle());
        Ok(())
    })
    .await
    .map_err(|_| "Could not update activity tracking".to_owned())?
}

#[cfg(windows)]
#[tauri::command]
pub(crate) async fn activity_apps(
    window: WebviewWindow,
) -> Result<Vec<crate::windows_dock::AppItem>, String> {
    dashboard(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let apps = crate::windows_dock::app_catalog(window.app_handle());
        dashboard(&window)?;
        Ok(apps)
    })
    .await
    .map_err(|_| "Could not read the app catalog".to_owned())?
}

#[derive(Serialize)]
pub(crate) struct DockAdvice {
    current: Option<Suggestion>,
    automatic: bool,
    scheduled: Option<schedule::Block>,
}

#[tauri::command]
pub(crate) fn activity_advice(window: WebviewWindow) -> Result<DockAdvice, String> {
    dock(&window)?;
    let service = window.state::<Service>();
    let state = service.state.lock().unwrap();
    Ok(DockAdvice {
        scheduled: state.scheduled(now()).cloned(),
        current: state.suggestion.clone(),
        automatic: state.store.settings.automatic
            && state.collecting()
            && state.previous.is_some()
            && now().saturating_sub(state.store.last_auto) >= SUGGESTION_COOLDOWN,
    })
}

#[tauri::command]
pub(crate) fn activity_claim(window: WebviewWindow, id: u64) -> Result<bool, String> {
    dock(&window)?;
    #[cfg(windows)]
    if !crate::windows_dock::activity_auto_allowed(&window) {
        return Ok(false);
    }
    let service = window.state::<Service>();
    let mut state = service.state.lock().unwrap();
    let at = now();
    if !state.collecting()
        || state.previous.is_none()
        || state.scheduled(at).is_some()
        || !state.store.settings.automatic
        || at.saturating_sub(state.store.last_auto) < SUGGESTION_COOLDOWN
        || !state
            .suggestion
            .as_ref()
            .is_some_and(|s| s.id == id && !s.applied)
    {
        return Ok(false);
    }
    state.store.last_auto = at;
    if let Some(item) = state.suggestion.as_mut() {
        item.applied = true;
    }
    if let Some(item) = state.store.suggestions.last_mut().filter(|s| s.id == id) {
        item.applied = true;
    }
    state.dirty = true;
    drop(state);
    service.checkpoint.store(true, Ordering::Release);
    service.wake.notify_one();
    emit_change(window.app_handle());
    Ok(true)
}

#[tauri::command]
pub(crate) fn activity_focus(window: WebviewWindow, deadline: Option<u64>) -> Result<(), String> {
    dock(&window)?;
    let service = window.state::<Service>();
    let mut state = service.state.lock().unwrap();
    if !state.collecting() {
        return Ok(());
    }
    let at = now();
    let next = deadline.filter(|end| *end > at && *end <= at + 25 * 60_000 + 1_000);
    if next == state.focus_until {
        return Ok(());
    }
    if next.is_some() {
        state.store.focus.push(Focus { start: at, end: at });
        cap(&mut state.store.focus, 400);
        state.dirty = true;
    }
    state.focus_until = next;
    Ok(())
}

fn dashboard(window: &WebviewWindow) -> Result<(), String> {
    if window.label() != "dashboard" {
        return Err("Activity controls belong to Settings".into());
    }
    if crate::snapshot(window.app_handle())
        .settings
        .companion
        .privacy
    {
        return Err("Privacy Shield is on".into());
    }
    let service = window.state::<Service>();
    if let Some(error) = &service.load_error {
        return Err(error.clone());
    }
    Ok(())
}

fn dock(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    return crate::windows_dock::allowed(window);
    #[cfg(not(windows))]
    {
        let _ = window;
        Err("Activity is available on Windows".into())
    }
}

#[cfg(windows)]
#[tauri::command]
pub(crate) async fn activity_open(window: WebviewWindow) -> Result<(), String> {
    dock(&window)?;
    crate::open_dashboard(window.app_handle(), Some("activity")).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, kind: Kind, token: char) -> App {
        App {
            key: format!("exe:{}", token.to_string().repeat(64)),
            name: name.into(),
            kind,
        }
    }

    fn recording() -> Runtime {
        let mut state = Runtime {
            permitted: true,
            ..Runtime::default()
        };
        state.store.settings.enabled = true;
        state
    }

    #[test]
    fn default_and_lifecycle_gates_prevent_recording() {
        let mut state = Runtime {
            permitted: true,
            ..Runtime::default()
        };
        let browser = app("Browser", Kind::General, 'a');
        state.observe(DAY, 0, Some(browser.clone()));
        assert!(state.previous.is_none());
        state.store.settings.enabled = true;
        state.observe(DAY, 0, Some(browser.clone()));
        state.observe(DAY + TICK, 0, Some(browser.clone()));
        state.locked = true;
        state.observe(DAY + TICK * 2, 0, Some(browser.clone()));
        assert_eq!(state.store.usage.len(), 1);
        assert_eq!(state.store.usage[0].end, DAY + TICK);
        state.locked = false;
        state.permitted = false;
        state.observe(DAY + TICK * 3, 0, Some(browser));
        assert!(state.previous.is_none());
    }

    #[test]
    fn trims_idle_boundary_and_ignores_sleep_gaps_and_excluded_apps() {
        let mut state = recording();
        let browser = app("Browser", Kind::General, 'a');
        state.observe(DAY, 117_000, Some(browser.clone()));
        state.observe(DAY + TICK, 122_000, Some(browser.clone()));
        assert_eq!(state.store.usage[0].end, DAY + 3_000);
        assert!(state.idle);
        state.observe(DAY + TICK * 2, 0, Some(browser.clone()));
        state.observe(DAY + TICK * 100, 0, Some(browser.clone()));
        assert_eq!(state.store.usage.len(), 1);
        state
            .store
            .settings
            .excluded
            .insert(browser.key.clone(), browser.name.clone());
        state.previous = None;
        state.observe(DAY + TICK * 101, 0, Some(browser));
        assert!(state.previous.is_none());
    }

    #[test]
    fn study_requires_both_signals_and_respects_corrected_categories() {
        let mut store = Store::default();
        let pdf = app("PDF reader", Kind::Reader, 'a');
        let notes = app("Notes", Kind::Notes, 'b');
        let browser = app("Browser", Kind::General, 'c');
        store.append(pdf.clone(), DAY, DAY + 70_000);
        assert!(store.recommendation(DAY + 70_000, &pdf).is_none());
        store.append(notes.clone(), DAY + 70_000, DAY + 140_000);
        assert!(store.recommendation(DAY + 140_000, &browser).is_none());
        assert!(matches!(
            store.recommendation(DAY + 140_000, &notes),
            Some((Mode::Study, _))
        ));
        store.settings.categories.insert(pdf.key, Category::General);
        assert!(store.recommendation(DAY + 140_000, &notes).is_none());
    }

    #[test]
    fn expires_history_and_keeps_app_exclusions() {
        let mut store = Store::default();
        store.settings.retention_days = 7;
        let old = app("A", Kind::General, 'c');
        store
            .settings
            .excluded
            .insert(old.key.clone(), old.name.clone());
        store.append(old.clone(), DAY, DAY + TICK);
        store.append(app("B", Kind::General, 'd'), 10 * DAY, 10 * DAY + TICK);
        assert!(store.trim(11 * DAY));
        assert_eq!(store.usage.len(), 1);
        assert_eq!(
            store.settings.excluded.get(&old.key).map(String::as_str),
            Some("A")
        );
    }
}
