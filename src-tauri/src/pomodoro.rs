//! Pomodoro focus cycles: work, then a short break, and a long break after
//! every few work sessions. One sleeping task wakes only at the end of the
//! current phase or on an explicit change; nothing polls. Privacy Shield and a
//! paused/suspended Buzu hold the clock; a game or full-screen app only holds
//! the gentle nudge until it is gone. Settings live in `pomodoro.json`.
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::Notify;

const MINUTE: u64 = 60_000;
const MAX_FILE: u64 = 4 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Settings {
    pub work: u16,
    pub short_break: u16,
    pub long_break: u16,
    /// A long break after this many work sessions.
    pub long_every: u8,
    /// Start the next work session by itself after a break.
    pub auto_start_work: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            work: 25,
            short_break: 5,
            long_break: 15,
            long_every: 4,
            auto_start_work: false,
        }
    }
}
impl Settings {
    pub(crate) fn validated(self) -> Result<Self, String> {
        if !(1..=180).contains(&self.work)
            || !(1..=60).contains(&self.short_break)
            || !(1..=120).contains(&self.long_break)
            || !(2..=12).contains(&self.long_every)
        {
            return Err(
                "Focus 1–180 min, short break 1–60, long break 1–120, long break every 2–12 sessions"
                    .into(),
            );
        }
        Ok(self)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Phase {
    #[default]
    Idle,
    Work,
    ShortBreak,
    LongBreak,
    /// A break ended; the next focus session waits for the user.
    Ready,
}
impl Phase {
    fn minutes(self, s: &Settings) -> Option<u16> {
        match self {
            Self::Work => Some(s.work),
            Self::ShortBreak => Some(s.short_break),
            Self::LongBreak => Some(s.long_break),
            Self::Idle | Self::Ready => None,
        }
    }
}

/// The phase that follows `finished`. `completed` counts finished work
/// sessions, including this one when `finished` is work.
pub(crate) fn next_phase(finished: Phase, completed: u32, s: &Settings) -> Phase {
    match finished {
        Phase::Work if completed > 0 && completed.is_multiple_of(u32::from(s.long_every)) => {
            Phase::LongBreak
        }
        Phase::Work => Phase::ShortBreak,
        Phase::ShortBreak | Phase::LongBreak if s.auto_start_work => Phase::Work,
        Phase::ShortBreak | Phase::LongBreak => Phase::Ready,
        other => other,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Nudge {
    /// Work is over: take a break.
    Break,
    /// The break is over: back to focus (or ready to start).
    Focus,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Run {
    pub phase: Phase,
    /// While running.
    pub ends_at: Option<u64>,
    /// While paused (by the user or held by Buzu's state).
    pub remaining: Option<u64>,
    pub user_paused: bool,
    pub held: bool,
    pub completed: u32,
    pub nudge: Option<(Nudge, u64)>,
}
impl Run {
    fn begin(&mut self, phase: Phase, s: &Settings, now: u64) {
        self.phase = phase;
        self.user_paused = false;
        let length = phase.minutes(s).map(|m| u64::from(m) * MINUTE);
        if self.held {
            self.ends_at = None;
            self.remaining = length;
        } else {
            self.ends_at = length.map(|l| now + l);
            self.remaining = None;
        }
    }
    /// Moves past a phase that has ended; returns the nudge to show.
    pub(crate) fn advance(&mut self, s: &Settings, now: u64) -> Option<Nudge> {
        if !self.ends_at.is_some_and(|end| end <= now) {
            return None;
        }
        let finished = self.phase;
        if finished == Phase::Work {
            self.completed += 1;
        }
        let next = next_phase(finished, self.completed, s);
        self.begin(next, s, now);
        Some(if finished == Phase::Work {
            Nudge::Break
        } else {
            Nudge::Focus
        })
    }
    pub(crate) fn pause(&mut self, now: u64) {
        if let Some(end) = self.ends_at.take() {
            self.remaining = Some(end.saturating_sub(now));
        }
    }
    pub(crate) fn resume(&mut self, now: u64) {
        if self.held || self.user_paused {
            return;
        }
        if let Some(left) = self.remaining.take() {
            self.ends_at = Some(now + left);
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct View {
    phase: Phase,
    ends_at: Option<u64>,
    remaining_ms: Option<u64>,
    paused: bool,
    held: bool,
    completed: u32,
    settings: Settings,
    error: Option<String>,
}

impl View {
    pub(crate) fn settings(&self) -> Settings {
        self.settings
    }
    /// Paused by the user in the middle of a cycle.
    pub(crate) fn paused(&self) -> bool {
        self.paused && self.phase != Phase::Idle
    }
}

pub(crate) struct Service {
    file: PathBuf,
    settings: Mutex<Settings>,
    run: Mutex<Run>,
    wake: Notify,
    load_error: Option<String>,
}

fn now() -> u64 {
    crate::chat::time_ms()
}

impl Service {
    pub(crate) fn new(root: PathBuf) -> Self {
        let file = root.join("pomodoro.json");
        let (settings, load_error) = match std::fs::metadata(&file) {
            Err(_) => (Settings::default(), None),
            Ok(m) if m.len() > MAX_FILE => (
                Settings::default(),
                Some("The focus timer settings were damaged; defaults are in use".into()),
            ),
            Ok(_) => match std::fs::read(&file)
                .ok()
                .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
                .and_then(|s| s.validated().ok())
            {
                Some(s) => (s, None),
                None => (
                    Settings::default(),
                    Some("The focus timer settings were damaged; defaults are in use".into()),
                ),
            },
        };
        Self {
            file,
            settings: Mutex::new(settings),
            run: Mutex::new(Run::default()),
            wake: Notify::new(),
            load_error,
        }
    }
    pub(crate) fn view(&self) -> View {
        let run = self.run.lock().unwrap();
        View {
            phase: run.phase,
            ends_at: run.ends_at,
            remaining_ms: run.remaining,
            paused: run.user_paused,
            held: run.held,
            completed: run.completed,
            settings: *self.settings.lock().unwrap(),
            error: self.load_error.clone(),
        }
    }
}

fn changed(app: &AppHandle) {
    if let Some(s) = app.try_state::<Service>() {
        let _ = app.emit("pomodoro-state", s.view());
        s.wake.notify_one();
    }
}

/// Buzu's state that stops the clock (Privacy Shield, hidden, paused, suspended).
fn holds(app: &AppHandle) -> bool {
    let s = crate::snapshot(app);
    s.settings.companion.privacy || s.suspended || s.paused || (!s.visible && !s.desktop.game_mode)
}
/// A game or full-screen app: the clock runs, the nudge waits.
fn busy(app: &AppHandle) -> bool {
    crate::snapshot(app).desktop.gaming || crate::fullscreen_app(app)
}

/// Reconciles the timer with Buzu's lifecycle; called from `publish`.
pub(crate) fn sync(app: &AppHandle) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    let hold = holds(app);
    let mut run = s.run.lock().unwrap();
    if run.phase == Phase::Idle {
        return;
    }
    let at = now();
    let before = run.clone();
    if hold && !run.held {
        run.pause(at);
        run.held = true;
    } else if !hold && run.held {
        run.held = false;
        run.resume(at);
    }
    let changed_run = *run != before;
    let deliver = !hold && run.nudge.is_some();
    drop(run);
    if changed_run || deliver {
        changed(app);
    }
}

fn deliver_nudge(app: &AppHandle) {
    let s = app.state::<Service>();
    if holds(app) || busy(app) {
        return;
    }
    let Some((nudge, at)) = s.run.lock().unwrap().nudge.take() else {
        return;
    };
    // A nudge held for over an hour is stale; the island already shows the phase.
    if now().saturating_sub(at) > 60 * MINUTE {
        return;
    }
    let view = s.view();
    let minutes = view.phase.minutes(&view.settings);
    let _ = app.emit_to(
        "companion",
        "pomodoro-nudge",
        serde_json::json!({"kind": nudge, "phase": view.phase, "minutes": minutes}),
    );
}

/// Runs a control action from the island, Settings or the voice assistant.
pub(crate) fn control(app: &AppHandle, action: &str) -> Result<View, String> {
    let s = app.state::<Service>();
    if action != "stop" && crate::snapshot(app).settings.companion.privacy {
        return Err("Turn Privacy Shield off to use the focus timer".into());
    }
    let settings = *s.settings.lock().unwrap();
    let at = now();
    {
        let mut run = s.run.lock().unwrap();
        let held = holds(app);
        match action {
            "start" => {
                if matches!(
                    run.phase,
                    Phase::Work | Phase::ShortBreak | Phase::LongBreak
                ) {
                    if run.user_paused {
                        run.user_paused = false;
                        run.resume(at);
                    }
                } else {
                    if run.phase == Phase::Idle {
                        run.completed = 0;
                    }
                    run.held = held;
                    run.nudge = None;
                    run.begin(Phase::Work, &settings, at);
                }
            }
            "pause" => {
                if run.ends_at.is_none() && run.remaining.is_none() {
                    return Err("The focus timer isn't running".into());
                }
                run.pause(at);
                run.user_paused = true;
            }
            "resume" => {
                if !run.user_paused {
                    return Err("The focus timer isn't paused".into());
                }
                run.user_paused = false;
                run.resume(at);
            }
            "skip" => {
                if run.phase.minutes(&settings).is_none() {
                    return Err("There's nothing to skip".into());
                }
                let paused = run.user_paused;
                run.user_paused = false;
                run.remaining = None;
                run.ends_at = Some(at);
                run.advance(&settings, at);
                run.user_paused = paused && run.phase.minutes(&settings).is_some();
                if run.user_paused {
                    run.pause(at);
                }
            }
            "stop" => *run = Run::default(),
            _ => return Err("Unknown focus timer action".into()),
        }
    }
    changed(app);
    Ok(s.view())
}

pub(crate) fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let s = app.state::<Service>();
        loop {
            let deadline = s.run.lock().unwrap().ends_at;
            let sleep = deadline.map(|end| Duration::from_millis(end.saturating_sub(now())));
            tokio::select! {
                biased;
                _ = s.wake.notified() => {}
                _ = async { match sleep { Some(d) => tokio::time::sleep(d).await, None => std::future::pending::<()>().await } } => {}
            }
            let settings = *s.settings.lock().unwrap();
            let at = now();
            let nudge = {
                let mut run = s.run.lock().unwrap();
                let nudge = run.advance(&settings, at);
                if let Some(n) = nudge {
                    run.nudge = Some((n, at));
                }
                nudge
            };
            if nudge.is_some() {
                let _ = app.emit("pomodoro-state", s.view());
            }
            if s.run.lock().unwrap().nudge.is_some() {
                deliver_nudge(&app);
            }
        }
    });
}

#[tauri::command]
pub(crate) fn pomodoro_state(window: WebviewWindow) -> Result<View, String> {
    crate::settings_window(&window)?;
    Ok(window.state::<Service>().view())
}

#[tauri::command]
pub(crate) fn pomodoro_control(window: WebviewWindow, action: String) -> Result<View, String> {
    crate::settings_window(&window)?;
    control(window.app_handle(), &action)
}

#[tauri::command]
pub(crate) fn pomodoro_settings(window: WebviewWindow, settings: Settings) -> Result<View, String> {
    crate::settings_window(&window)?;
    if window.label() != "dashboard" {
        return Err("Open Buzu Settings first".into());
    }
    let settings = settings.validated()?;
    let s = window.state::<Service>();
    crate::chat::write_local(&s.file, &settings)
        .map_err(|_| "Buzu couldn't save the focus timer settings".to_string())?;
    *s.settings.lock().unwrap() = settings;
    changed(window.app_handle());
    Ok(s.view())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles_work_short_breaks_and_a_long_break() {
        let s = Settings::default();
        assert_eq!(next_phase(Phase::Work, 1, &s), Phase::ShortBreak);
        assert_eq!(next_phase(Phase::Work, 3, &s), Phase::ShortBreak);
        assert_eq!(next_phase(Phase::Work, 4, &s), Phase::LongBreak);
        assert_eq!(next_phase(Phase::Work, 8, &s), Phase::LongBreak);
        assert_eq!(next_phase(Phase::ShortBreak, 1, &s), Phase::Ready);
        let auto = Settings {
            auto_start_work: true,
            ..s
        };
        assert_eq!(next_phase(Phase::LongBreak, 4, &auto), Phase::Work);
    }

    #[test]
    fn advancing_counts_work_and_nudges_once() {
        let s = Settings::default();
        let mut run = Run::default();
        run.begin(Phase::Work, &s, 0);
        assert_eq!(run.ends_at, Some(25 * MINUTE));
        assert_eq!(run.advance(&s, 10), None);
        assert_eq!(run.advance(&s, 25 * MINUTE), Some(Nudge::Break));
        assert_eq!((run.phase, run.completed), (Phase::ShortBreak, 1));
        assert_eq!(run.ends_at, Some(30 * MINUTE));
        assert_eq!(run.advance(&s, 25 * MINUTE), None);
        assert_eq!(run.advance(&s, 30 * MINUTE), Some(Nudge::Focus));
        assert_eq!((run.phase, run.ends_at), (Phase::Ready, None));
    }

    #[test]
    fn holding_keeps_the_remaining_time() {
        let s = Settings::default();
        let mut run = Run::default();
        run.begin(Phase::Work, &s, 0);
        run.pause(10 * MINUTE);
        run.held = true;
        assert_eq!((run.ends_at, run.remaining), (None, Some(15 * MINUTE)));
        assert_eq!(run.advance(&s, 99 * MINUTE), None);
        run.held = false;
        run.resume(50 * MINUTE);
        assert_eq!(run.ends_at, Some(65 * MINUTE));
        // A user pause survives the hold ending.
        run.pause(60 * MINUTE);
        run.user_paused = true;
        run.resume(70 * MINUTE);
        assert_eq!((run.ends_at, run.remaining), (None, Some(5 * MINUTE)));
    }

    #[test]
    fn settings_reject_out_of_range_values() {
        assert!(Settings::default().validated().is_ok());
        assert!(Settings {
            work: 0,
            ..Default::default()
        }
        .validated()
        .is_err());
        assert!(Settings {
            long_every: 1,
            ..Default::default()
        }
        .validated()
        .is_err());
    }
}
