//! Check-ins (the "heartbeat"): opt-in, Buzu looks every half hour (by
//! default) for a real reason to speak up, and says nothing otherwise.
//! Reasons: you've been at the computer a long time without a break, reminders
//! went off that you haven't looked at, the focus timer has been paused a
//! while, or the battery is low. Quiet hours, Windows Do not disturb and
//! presentations, games and full-screen apps, Privacy Shield and a daily
//! maximum all keep him quiet. Every decision is kept in a short log (the
//! reason and what happened). The local model may only reword the nudge, and
//! only when Buzu's own runtime is already running; it never decides.
//! Settings and log live in `checkin.json`; nothing leaves the PC.

use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf, sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::Notify;

const MINUTE: u64 = 60_000;
/// How often the computer-use clock is sampled while check-ins are on.
const SAMPLE: Duration = Duration::from_secs(120);
/// No input for this long counts as a break.
const BREAK_MS: u64 = 4 * MINUTE;
/// The same kind of reason is not repeated sooner than this.
const COOLDOWN_MS: u64 = 2 * 60 * MINUTE;
const LOG_KEEP: usize = 50;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Settings {
    pub enabled: bool,
    pub interval_minutes: u16,
    /// Minutes after midnight; equal start and end means no quiet hours.
    pub quiet_start: u16,
    pub quiet_end: u16,
    pub max_per_day: u8,
    pub sitting: bool,
    pub sitting_minutes: u16,
    pub reminders: bool,
    pub focus: bool,
    pub battery: bool,
    /// Let the local model reword the nudge (only when it is already running).
    pub local_wording: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_minutes: 30,
            quiet_start: 22 * 60,
            quiet_end: 8 * 60,
            max_per_day: 4,
            sitting: true,
            sitting_minutes: 90,
            reminders: true,
            focus: true,
            battery: true,
            local_wording: true,
        }
    }
}
impl Settings {
    pub(crate) fn validated(self) -> Result<Self, String> {
        if !(15..=120).contains(&self.interval_minutes) {
            return Err("Check every 15 to 120 minutes".into());
        }
        if self.quiet_start >= 24 * 60 || self.quiet_end >= 24 * 60 {
            return Err("Quiet hours must be times of day".into());
        }
        if !(1..=12).contains(&self.max_per_day) {
            return Err("Allow 1 to 12 check-ins a day".into());
        }
        if !(45..=240).contains(&self.sitting_minutes) {
            return Err("A long stretch is 45 to 240 minutes".into());
        }
        Ok(self)
    }
}

/// What Buzu knows at a check.
#[derive(Clone, Debug, Default)]
pub(crate) struct Facts {
    /// Minutes of use without a break of at least four minutes.
    pub active_minutes: u64,
    pub unread_reminders: Vec<String>,
    pub focus_paused_minutes: Option<u64>,
    pub on_battery: bool,
    pub battery_percent: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Kind {
    Sitting,
    Reminders,
    Focus,
    Battery,
}

/// What Buzu remembers between checks.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Memory {
    pub last: HashMap<Kind, u64>,
    pub day: u32,
    pub shown_today: u8,
    /// The battery level last warned about (20 or 10), cleared when charging.
    pub battery_warned: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Decision {
    /// Nothing worth saying.
    Nothing,
    /// A reason, but something keeps Buzu quiet.
    Held(Kind, String, &'static str),
    Say(Kind, String),
}

/// The reason with the most weight, if any, as a plain sentence.
pub(crate) fn reason(
    facts: &Facts,
    s: &Settings,
    memory: &Memory,
    now: u64,
) -> Option<(Kind, String)> {
    let fresh = |kind| {
        memory
            .last
            .get(&kind)
            .is_none_or(|at| now.saturating_sub(*at) >= COOLDOWN_MS)
    };
    if s.battery && facts.on_battery {
        if let Some(p) = facts.battery_percent {
            let level = if p <= 10 { 10 } else { 20 };
            if p <= 20 && memory.battery_warned.is_none_or(|w| w > level) {
                return Some((
                    Kind::Battery,
                    format!("Your battery is at {p}%. Maybe plug in soon?"),
                ));
            }
        }
    }
    if s.reminders && !facts.unread_reminders.is_empty() && fresh(Kind::Reminders) {
        let first = &facts.unread_reminders[0];
        let text = match facts.unread_reminders.len() {
            1 => format!("Your reminder “{first}” went off a while ago. Did you get to it?"),
            n => format!("{n} reminders went off that you haven't looked at, like “{first}”."),
        };
        return Some((Kind::Reminders, text));
    }
    if s.sitting && facts.active_minutes >= u64::from(s.sitting_minutes) && fresh(Kind::Sitting) {
        let hours = facts.active_minutes / 60;
        let span = match (hours, facts.active_minutes % 60) {
            (0, m) => format!("{m} minutes"),
            (1, m) if m < 15 => "an hour".to_string(),
            (h, m) if m < 15 => format!("{h} hours"),
            (1, _) => "over an hour".to_string(),
            (h, _) => format!("over {h} hours"),
        };
        return Some((
            Kind::Sitting,
            format!("You've been at it for {span} without a break. Stretch for a minute?"),
        ));
    }
    if s.focus && facts.focus_paused_minutes.is_some_and(|m| m >= 20) && fresh(Kind::Focus) {
        return Some((
            Kind::Focus,
            "Your focus timer has been paused for a while. Pick it back up, or stop it?".into(),
        ));
    }
    None
}

/// True inside quiet hours (which may run past midnight).
pub(crate) fn quiet(s: &Settings, minute_of_day: u16) -> bool {
    match s.quiet_start.cmp(&s.quiet_end) {
        std::cmp::Ordering::Equal => false,
        std::cmp::Ordering::Less => (s.quiet_start..s.quiet_end).contains(&minute_of_day),
        std::cmp::Ordering::Greater => {
            minute_of_day >= s.quiet_start || minute_of_day < s.quiet_end
        }
    }
}

/// The whole decision: a reason, then everything that keeps Buzu quiet.
/// `blocked` is the outside reason (Do not disturb, game…), if any.
pub(crate) fn decide(
    facts: &Facts,
    s: &Settings,
    memory: &Memory,
    now: u64,
    day: u32,
    minute_of_day: u16,
    blocked: Option<&'static str>,
) -> Decision {
    let Some((kind, text)) = reason(facts, s, memory, now) else {
        return Decision::Nothing;
    };
    let shown = if memory.day == day {
        memory.shown_today
    } else {
        0
    };
    let hold = if quiet(s, minute_of_day) {
        Some("quiet hours")
    } else if shown >= s.max_per_day {
        Some("daily maximum reached")
    } else {
        blocked
    };
    match hold {
        Some(why) => Decision::Held(kind, text, why),
        None => Decision::Say(kind, text),
    }
}

/// Records that a check-in was shown.
pub(crate) fn remember(memory: &mut Memory, kind: Kind, facts: &Facts, now: u64, day: u32) {
    if memory.day != day {
        memory.day = day;
        memory.shown_today = 0;
    }
    memory.shown_today += 1;
    memory.last.insert(kind, now);
    if kind == Kind::Battery {
        memory.battery_warned = facts.battery_percent.map(|p| if p <= 10 { 10 } else { 20 });
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LogEntry {
    pub at: u64,
    pub kind: Option<Kind>,
    pub text: String,
    /// "shown", or why it wasn't.
    pub outcome: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Stored {
    settings: Settings,
    memory: Memory,
    log: Vec<LogEntry>,
}

pub(crate) struct Service {
    file: PathBuf,
    stored: Mutex<Stored>,
    /// When the current stretch of use began (ms), None during a break.
    active_since: Mutex<Option<u64>>,
    focus_paused_since: Mutex<Option<u64>>,
    next_check: Mutex<Option<u64>>,
    wake: Notify,
}

fn now() -> u64 {
    crate::chat::time_ms()
}

impl Service {
    pub(crate) fn new(root: PathBuf) -> Self {
        let file = root.join("checkin.json");
        let mut stored = std::fs::read(&file)
            .ok()
            .filter(|b| b.len() < 256 * 1024)
            .and_then(|b| serde_json::from_slice::<Stored>(&b).ok())
            .unwrap_or_default();
        stored.settings = stored.settings.clone().validated().unwrap_or_default();
        stored.log.truncate(LOG_KEEP);
        Self {
            file,
            stored: Mutex::new(stored),
            active_since: Mutex::new(None),
            focus_paused_since: Mutex::new(None),
            next_check: Mutex::new(None),
            wake: Notify::new(),
        }
    }
    fn save(&self, stored: &Stored) {
        if crate::chat::write_local(&self.file, stored).is_err() {
            crate::problem_report::warn("checkin", "couldn't save check-in settings");
        }
    }
    fn settings(&self) -> Settings {
        self.stored.lock().unwrap().settings.clone()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    settings: Settings,
    log: Vec<LogEntry>,
    next_check: Option<u64>,
    active_minutes: u64,
}
fn state(app: &AppHandle) -> State {
    let s = app.state::<Service>();
    let (settings, log) = {
        let stored = s.stored.lock().unwrap();
        (stored.settings.clone(), stored.log.clone())
    };
    let next_check = *s.next_check.lock().unwrap();
    let active_minutes = active_minutes(&s, now());
    State {
        settings,
        log,
        next_check,
        active_minutes,
    }
}

fn active_minutes(s: &Service, at: u64) -> u64 {
    s.active_since
        .lock()
        .unwrap()
        .map_or(0, |since| at.saturating_sub(since) / MINUTE)
}

/// Milliseconds since the last keyboard or mouse input.
fn idle_ms() -> Option<u64> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            System::SystemInformation::GetTickCount,
            UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        };
        let mut input = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if unsafe { GetLastInputInfo(&mut input) } == 0 {
            return None;
        }
        Some(u64::from(
            unsafe { GetTickCount() }.wrapping_sub(input.dwTime),
        ))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Local date as a day number (for the daily maximum) and minute of the day.
fn local_day_and_minute() -> (u32, u16) {
    #[cfg(windows)]
    {
        let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        (
            u32::from(t.wYear) * 400 + u32::from(t.wMonth) * 32 + u32::from(t.wDay),
            t.wHour * 60 + t.wMinute,
        )
    }
    #[cfg(not(windows))]
    {
        let at = now() / MINUTE;
        ((at / 1440) as u32, (at % 1440) as u16)
    }
}

/// What keeps Buzu from speaking up right now, if anything.
fn blocked(app: &AppHandle) -> Option<&'static str> {
    let snap = crate::snapshot(app);
    if snap.settings.companion.privacy {
        Some("Privacy Shield")
    } else if snap.paused || snap.suspended || !snap.visible {
        Some("Buzu paused or hidden")
    } else if snap.desktop.gaming || crate::fullscreen_app(app) {
        Some("game or full-screen app")
    } else if !crate::context::attention_allowed(app) {
        Some("Do not disturb or quiet inbox")
    } else if app.state::<crate::chat::ChatService>().busy()
        || app.state::<crate::speech::Service>().idle().is_err()
    {
        Some("Buzu was busy")
    } else {
        None
    }
}

fn facts(app: &AppHandle, s: &Service, at: u64) -> Facts {
    let snap = crate::snapshot(app);
    let focus = app.state::<crate::pomodoro::Service>().view();
    let paused = focus.paused();
    let mut since = s.focus_paused_since.lock().unwrap();
    *since = if paused { since.or(Some(at)) } else { None };
    Facts {
        active_minutes: active_minutes(s, at),
        unread_reminders: crate::context::unread_reminders(app, 10 * MINUTE),
        focus_paused_minutes: since.map(|t| at.saturating_sub(t) / MINUTE),
        on_battery: snap.on_battery,
        battery_percent: snap.battery_percent,
    }
}

fn log(app: &AppHandle, entry: LogEntry) {
    let s = app.state::<Service>();
    let mut stored = s.stored.lock().unwrap();
    stored.log.insert(0, entry);
    stored.log.truncate(LOG_KEEP);
    s.save(&stored);
    drop(stored);
    let _ = app.emit("checkin-changed", ());
}

/// Asks Buzu's already-running local model to reword the nudge. Never starts
/// the runtime for this; falls back to the plain sentence.
async fn reword(app: &AppHandle, text: &str) -> String {
    tokio::time::timeout(
        Duration::from_secs(8),
        crate::chat::reword_locally(app, text),
    )
    .await
    .ok()
    .flatten()
    .filter(|t| !t.is_empty() && t.chars().count() <= 200)
    .unwrap_or_else(|| text.to_string())
}

async fn check(app: &AppHandle, explicit: bool) {
    let s = app.state::<Service>();
    let settings = s.settings();
    let at = now();
    let facts = facts(app, &s, at);
    let (day, minute) = local_day_and_minute();
    let memory = s.stored.lock().unwrap().memory.clone();
    let decision = decide(&facts, &settings, &memory, at, day, minute, blocked(app));
    match decision {
        Decision::Nothing => {
            if explicit {
                log(
                    app,
                    LogEntry {
                        at,
                        kind: None,
                        text: "Nothing worth mentioning.".into(),
                        outcome: "checked".into(),
                    },
                );
            }
        }
        Decision::Held(kind, text, why) => log(
            app,
            LogEntry {
                at,
                kind: Some(kind),
                text,
                outcome: format!("held: {why}"),
            },
        ),
        Decision::Say(kind, text) => {
            let spoken = if settings.local_wording {
                reword(app, &text).await
            } else {
                text.clone()
            };
            {
                let mut stored = s.stored.lock().unwrap();
                remember(&mut stored.memory, kind, &facts, at, day);
                s.save(&stored);
            }
            let _ = app.emit_to(
                "companion",
                "buzu-checkin",
                serde_json::json!({ "kind": kind, "text": spoken }),
            );
            log(
                app,
                LogEntry {
                    at,
                    kind: Some(kind),
                    text: spoken,
                    outcome: "shown".into(),
                },
            );
        }
    }
    if !facts.on_battery {
        s.stored.lock().unwrap().memory.battery_warned = None;
    }
}

/// The check-in loop: samples the computer-use clock every two minutes and
/// checks for reasons every interval, only while check-ins are on.
pub(crate) fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let s = app.state::<Service>();
        loop {
            let settings = s.settings();
            if !settings.enabled {
                *s.active_since.lock().unwrap() = None;
                *s.next_check.lock().unwrap() = None;
                s.wake.notified().await;
                continue;
            }
            let at = now();
            if let Some(idle) = idle_ms() {
                let mut since = s.active_since.lock().unwrap();
                if idle >= BREAK_MS {
                    *since = None;
                } else if since.is_none() {
                    *since = Some(at.saturating_sub(idle));
                }
            }
            let interval = u64::from(settings.interval_minutes) * MINUTE;
            let due = *s.next_check.lock().unwrap().get_or_insert(at + interval);
            if at >= due {
                *s.next_check.lock().unwrap() = Some(at + interval);
                check(&app, false).await;
                let _ = app.emit("checkin-changed", ());
            }
            tokio::select! {
                _ = s.wake.notified() => {}
                _ = tokio::time::sleep(SAMPLE) => {}
            }
        }
    });
}

#[tauri::command]
pub(crate) fn checkin_state(window: WebviewWindow) -> Result<State, String> {
    crate::settings_window(&window)?;
    Ok(state(window.app_handle()))
}

#[tauri::command]
pub(crate) fn checkin_configure(
    window: WebviewWindow,
    settings: Settings,
) -> Result<State, String> {
    crate::settings_window(&window)?;
    let app = window.app_handle();
    let settings = settings.validated()?;
    let s = app.state::<Service>();
    {
        let mut stored = s.stored.lock().unwrap();
        if stored.settings.interval_minutes != settings.interval_minutes || !stored.settings.enabled
        {
            *s.next_check.lock().unwrap() = None;
        }
        stored.settings = settings;
        s.save(&stored);
    }
    s.wake.notify_one();
    Ok(state(app))
}

/// "Check now": runs one check at once (still respecting everything that keeps
/// Buzu quiet) and logs the result.
#[tauri::command]
pub(crate) async fn checkin_now(window: WebviewWindow) -> Result<State, String> {
    crate::settings_window(&window)?;
    let app = window.app_handle().clone();
    if !app.state::<Service>().settings().enabled {
        return Err("Turn check-ins on first".into());
    }
    check(&app, true).await;
    Ok(state(&app))
}

#[tauri::command]
pub(crate) fn checkin_clear_log(window: WebviewWindow) -> Result<State, String> {
    crate::settings_window(&window)?;
    let app = window.app_handle();
    let s = app.state::<Service>();
    {
        let mut stored = s.stored.lock().unwrap();
        stored.log.clear();
        s.save(&stored);
    }
    Ok(state(app))
}

#[cfg(test)]
mod tests {
    use super::*;
    const H: u64 = 60 * MINUTE;
    fn on() -> Settings {
        Settings {
            enabled: true,
            ..Settings::default()
        }
    }
    #[test]
    fn says_nothing_without_a_real_reason() {
        let facts = Facts {
            active_minutes: 30,
            ..Facts::default()
        };
        assert_eq!(
            decide(&facts, &on(), &Memory::default(), 10 * H, 1, 600, None),
            Decision::Nothing
        );
    }
    #[test]
    fn long_sitting_unread_reminders_focus_and_battery() {
        let m = Memory::default();
        let sitting = Facts {
            active_minutes: 95,
            ..Facts::default()
        };
        let Decision::Say(Kind::Sitting, text) = decide(&sitting, &on(), &m, 10 * H, 1, 600, None)
        else {
            panic!()
        };
        assert!(text.contains("an hour"), "{text}");
        let reminders = Facts {
            unread_reminders: vec!["drink water".into(), "fly".into()],
            active_minutes: 200,
            ..Facts::default()
        };
        let Decision::Say(Kind::Reminders, text) =
            decide(&reminders, &on(), &m, 10 * H, 1, 600, None)
        else {
            panic!()
        };
        assert!(text.contains("2 reminders") && text.contains("drink water"));
        let focus = Facts {
            focus_paused_minutes: Some(25),
            ..Facts::default()
        };
        assert!(matches!(
            decide(&focus, &on(), &m, 10 * H, 1, 600, None),
            Decision::Say(Kind::Focus, _)
        ));
        let battery = Facts {
            on_battery: true,
            battery_percent: Some(18),
            ..Facts::default()
        };
        assert!(matches!(
            decide(&battery, &on(), &m, 10 * H, 1, 600, None),
            Decision::Say(Kind::Battery, _)
        ));
        let plugged = Facts {
            on_battery: false,
            ..battery
        };
        assert_eq!(
            decide(&plugged, &on(), &m, 10 * H, 1, 600, None),
            Decision::Nothing
        );
    }
    #[test]
    fn switches_off_per_reason() {
        let s = Settings {
            sitting: false,
            ..on()
        };
        let facts = Facts {
            active_minutes: 300,
            ..Facts::default()
        };
        assert_eq!(
            decide(&facts, &s, &Memory::default(), 10 * H, 1, 600, None),
            Decision::Nothing
        );
    }
    #[test]
    fn quiet_hours_daily_maximum_and_outside_blocks_hold_it() {
        let facts = Facts {
            active_minutes: 120,
            ..Facts::default()
        };
        let m = Memory::default();
        // 23:00 is inside 22:00–08:00, 07:59 too, 08:00 isn't.
        assert!(matches!(
            decide(&facts, &on(), &m, 10 * H, 1, 23 * 60, None),
            Decision::Held(_, _, "quiet hours")
        ));
        assert!(quiet(&on(), 7 * 60 + 59));
        assert!(!quiet(&on(), 8 * 60));
        let none = Settings {
            quiet_start: 0,
            quiet_end: 0,
            ..on()
        };
        assert!(!quiet(&none, 3 * 60));
        let full = Memory {
            day: 1,
            shown_today: 4,
            ..Memory::default()
        };
        assert!(matches!(
            decide(&facts, &on(), &full, 10 * H, 1, 600, None),
            Decision::Held(_, _, "daily maximum reached")
        ));
        // A new day resets the count.
        assert!(matches!(
            decide(&facts, &on(), &full, 10 * H, 2, 600, None),
            Decision::Say(..)
        ));
        assert!(matches!(
            decide(
                &facts,
                &on(),
                &m,
                10 * H,
                1,
                600,
                Some("game or full-screen app")
            ),
            Decision::Held(_, _, "game or full-screen app")
        ));
    }
    #[test]
    fn does_not_repeat_itself() {
        let facts = Facts {
            active_minutes: 120,
            on_battery: true,
            battery_percent: Some(19),
            ..Facts::default()
        };
        let mut m = Memory::default();
        remember(&mut m, Kind::Battery, &facts, 10 * H, 1);
        // Battery once at 20%, again at 10%.
        let Decision::Say(kind, _) = decide(&facts, &on(), &m, 10 * H + MINUTE, 1, 600, None)
        else {
            panic!()
        };
        assert_eq!(kind, Kind::Sitting);
        remember(&mut m, Kind::Sitting, &facts, 10 * H + MINUTE, 1);
        assert_eq!(
            decide(&facts, &on(), &m, 11 * H, 1, 600, None),
            Decision::Nothing
        );
        let lower = Facts {
            battery_percent: Some(9),
            ..facts.clone()
        };
        assert!(matches!(
            decide(&lower, &on(), &m, 11 * H, 1, 600, None),
            Decision::Say(Kind::Battery, _)
        ));
        // The sitting nudge may come back after two hours.
        assert!(matches!(
            decide(&facts, &on(), &m, 12 * H + 2 * MINUTE, 1, 600, None),
            Decision::Say(Kind::Sitting, _)
        ));
        assert_eq!(m.shown_today, 2);
    }
    #[test]
    fn settings_are_bounded() {
        assert!(!Settings::default().enabled);
        assert!(Settings {
            interval_minutes: 5,
            ..on()
        }
        .validated()
        .is_err());
        assert!(Settings {
            max_per_day: 0,
            ..on()
        }
        .validated()
        .is_err());
        assert!(on().validated().is_ok());
    }
}
