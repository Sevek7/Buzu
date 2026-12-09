//! Instant answers: short, unambiguous commands are recognized natively and
//! handled without waiting for a model. The result is either a ready answer
//! (time, date) or the same action a model tool call would produce, so it runs
//! through the existing permissions, confirmations and undo. Anything else, or
//! anything unclear, goes to the model as before.

use super::app_tool::Action;
use crate::{assistant::files, desktop_tools};
use serde_json::json;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Quick {
    Answer(String),
    Action(Action),
}

/// What the request may use: app launching, desktop actions (local model with
/// Computer Tools permission) and the user's macro names.
pub(crate) struct Allowed<'a> {
    pub open_apps: bool,
    pub desktop: bool,
    pub macros: &'a [String],
}

/// Local wall clock, for time and date answers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Now {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    /// 0 = Sunday.
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
}

pub(crate) fn now() -> Option<Now> {
    #[cfg(windows)]
    {
        let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        Some(Now {
            year: t.wYear,
            month: t.wMonth as u8,
            day: t.wDay as u8,
            weekday: t.wDayOfWeek as u8,
            hour: t.wHour as u8,
            minute: t.wMinute as u8,
        })
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn arabic_text(text: &str) -> bool {
    text.chars().any(|c| ('\u{0600}'..='\u{06ff}').contains(&c))
}

/// Lower-case, Western digits, no wake word, politeness or end punctuation.
fn normalize(text: &str) -> String {
    let mut s: String = text
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '’' => '\'',
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            _ => c,
        })
        .collect();
    loop {
        let before = s.len();
        s = s
            .trim_matches(|c: char| c.is_whitespace() || ".,!?؟،:;".contains(c))
            .to_owned();
        for prefix in [
            "hey buzu",
            "hi buzu",
            "ok buzu",
            "buzu",
            "يا بوزو",
            "بوزو",
            "please",
            "can you",
            "could you",
            "لو سمحت",
            "من فضلك",
        ] {
            if let Some(rest) = s.strip_prefix(prefix) {
                if rest.is_empty()
                    || rest.starts_with(|c: char| c.is_whitespace() || ",،".contains(c))
                {
                    s = rest.to_owned();
                }
            }
        }
        for suffix in ["please", "for me", "لو سمحت", "من فضلك"] {
            if let Some(rest) = s.strip_suffix(suffix) {
                if rest.is_empty()
                    || rest.ends_with(|c: char| c.is_whitespace() || ",،".contains(c))
                {
                    s = rest.to_owned();
                }
            }
        }
        if s.len() == before {
            break;
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn number(word: &str) -> Option<u32> {
    match word {
        "a" | "an" | "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "five" => Some(5),
        "ten" => Some(10),
        "fifteen" => Some(15),
        "twenty" => Some(20),
        "thirty" => Some(30),
        "sixty" => Some(60),
        _ => word.parse().ok(),
    }
}

/// "5 minutes", "1 hour", "an hour": a duration in minutes.
fn minutes(words: &[&str]) -> Option<u32> {
    match words {
        [n, unit] => {
            let n = number(n)?;
            match *unit {
                "minute" | "minutes" | "min" | "mins" | "دقيقه" | "دقايق" | "دقائق" => {
                    Some(n)
                }
                "hour" | "hours" | "ساعه" | "ساعات" => n.checked_mul(60),
                _ => None,
            }
        }
        [n] => {
            let n = n
                .strip_suffix("min")
                .or_else(|| n.strip_suffix('m'))
                .and_then(|n| n.parse().ok())?;
            Some(n)
        }
        _ => None,
    }
}

fn assistant(operation: &str, excerpt: &str, extra: serde_json::Value) -> Option<Action> {
    let mut v = json!({"operation":operation,"request_excerpt":excerpt});
    if let (Some(v), Some(extra)) = (v.as_object_mut(), extra.as_object()) {
        v.extend(extra.clone());
    }
    files::Request::parse(&v.to_string())
        .ok()
        .map(Action::Assistant)
}

fn desktop(operation: &str, excerpt: &str) -> Option<Action> {
    desktop_tools::Request::parse(
        &json!({"operation":operation,"request_excerpt":excerpt,"target":null}).to_string(),
    )
    .ok()
    .map(Action::Desktop)
}

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const WEEKDAYS_AR: [&str; 7] = [
    "الحد",
    "الاتنين",
    "التلات",
    "الأربع",
    "الخميس",
    "الجمعة",
    "السبت",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub(crate) fn time_answer(now: Now, arabic: bool) -> String {
    let hour = match now.hour % 12 {
        0 => 12,
        h => h,
    };
    if arabic {
        let part = if now.hour < 12 {
            "صباحًا"
        } else {
            "مساءً"
        };
        format!("الساعة {hour}:{:02} {part}.", now.minute)
    } else {
        let part = if now.hour < 12 { "AM" } else { "PM" };
        format!("It's {hour}:{:02} {part}.", now.minute)
    }
}

pub(crate) fn date_answer(now: Now, arabic: bool) -> String {
    let weekday = usize::from(now.weekday % 7);
    let month = MONTHS[usize::from(now.month.clamp(1, 12) - 1)];
    if arabic {
        format!(
            "النهارده {}، {}/{}/{}.",
            WEEKDAYS_AR[weekday], now.day, now.month, now.year
        )
    } else {
        format!(
            "Today is {}, {} {month} {}.",
            WEEKDAYS[weekday], now.day, now.year
        )
    }
}

fn device(text: &str) -> Option<String> {
    let mapped = match text {
        "turn it up" | "louder" | "turn up the volume" | "turn the volume up" | "علي الصوت"
        | "على الصوت" => "volume up",
        "turn it down"
        | "quieter"
        | "turn down the volume"
        | "turn the volume down"
        | "وطي الصوت" => "volume down",
        "mute"
        | "mute the sound"
        | "mute sound"
        | "mute the volume"
        | "اكتم الصوت"
        | "اقفل الصوت" => "mute",
        "unmute" | "unmute the sound" | "شغل الصوت" => "unmute",
        "lock the pc"
        | "lock my pc"
        | "lock pc"
        | "lock the computer"
        | "lock my computer"
        | "lock the screen"
        | "lock screen"
        | "اقفل الجهاز"
        | "اقفل الكمبيوتر" => "lock",
        "go to sleep"
        | "put the pc to sleep"
        | "put my pc to sleep"
        | "sleep the pc"
        | "put the computer to sleep"
        | "نيم الجهاز" => "sleep",
        _ => {
            let rest = [
                "set the volume to",
                "set volume to",
                "set the volume",
                "set volume",
                "volume",
                "set the brightness to",
                "set brightness to",
                "set the brightness",
                "set brightness",
                "brightness",
            ]
            .iter()
            .find_map(|p| text.strip_prefix(p).map(|r| (p, r.trim())))?;
            let kind = if rest.0.contains("bright") {
                "brightness"
            } else {
                "volume"
            };
            let level = rest.1.trim_end_matches('%').trim();
            let level = match level {
                "up" | "down" => level.to_owned(),
                _ => level.parse::<u8>().ok().filter(|n| *n <= 100)?.to_string(),
            };
            return Some(format!("{kind} {level}"));
        }
    };
    Some(mapped.into())
}

fn timer(words: &[&str]) -> Option<u32> {
    // "set a 5 minute timer", "start a timer for 10 minutes", "timer 5 min", "countdown 20 minutes"
    let words: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| {
            ![
                "set", "start", "a", "an", "the", "for", "of", "ابدا", "اعمل", "شغل",
            ]
            .contains(w)
        })
        .collect();
    match words.as_slice() {
        [kind, rest @ ..] if ["timer", "countdown", "تايمر", "عداد"].contains(kind) => {
            minutes(rest)
        }
        [n, unit, kind] if ["timer", "countdown"].contains(kind) => {
            minutes(&[n, unit.trim_end_matches('s')]).or_else(|| minutes(&[n, unit]))
        }
        _ => None,
    }
}

fn reminder(text: &str, excerpt: &str) -> Option<Action> {
    let rest = text.strip_prefix("remind me ")?;
    let split = |rest: &str, marker: &str| {
        rest.split_once(marker)
            .map(|(a, b)| (a.trim().to_owned(), b.trim().to_owned()))
    };
    // "in 20 minutes to X" / "to X in 20 minutes"
    let relative = |when: &str| {
        let words: Vec<&str> = when.split_whitespace().collect();
        minutes(&words)
    };
    let pick = |about: &str| about.strip_prefix("to ").unwrap_or(about).trim().to_owned();
    let (about, minutes, time) = if let Some(after) = rest.strip_prefix("in ") {
        let (when, about) = split(after, " to ")?;
        (pick(&about), relative(&when)?, String::new())
    } else if let Some(after) = rest.strip_prefix("at ") {
        let (when, about) = split(after, " to ")?;
        crate::clock_time::parse(&when)?;
        (pick(&about), 0, when)
    } else {
        let about = rest.strip_prefix("to ")?;
        if let Some((about, when)) = about.rsplit_once(" in ") {
            (about.trim().to_owned(), relative(when)?, String::new())
        } else {
            let (about, when) = about.rsplit_once(" at ")?;
            crate::clock_time::parse(when)?;
            (about.trim().to_owned(), 0, when.trim().to_owned())
        }
    };
    if about.is_empty() {
        return None;
    }
    // Keep the user's own capitals ("call Ahmed").
    let lower = excerpt.to_lowercase();
    let about = match lower.find(&about) {
        Some(at) if lower.len() == excerpt.len() => excerpt[at..at + about.len()].to_owned(),
        _ => about,
    };
    let mut extra = json!({"text":about});
    if time.is_empty() {
        extra["minutes"] = json!(minutes);
    } else {
        extra["time"] = json!(time);
    }
    assistant("remind", excerpt, extra)
}

fn focus(words: &[&str]) -> Option<&'static str> {
    let (first, rest) = words.split_first()?;
    let action = match *first {
        "start" | "begin" => "start",
        "pause" => "pause",
        "resume" | "continue" => "resume",
        "skip" => "skip",
        "stop" | "end" | "cancel" => "stop",
        _ => return None,
    };
    let subject = rest.join(" ");
    let subject = subject
        .trim_start_matches("the ")
        .trim_start_matches("a ")
        .trim_start_matches("my ");
    [
        "focus",
        "focus session",
        "focus timer",
        "pomodoro",
        "pomodoro timer",
        "focus mode session",
    ]
    .contains(&subject)
    .then_some(action)
}

fn media(text: &str) -> Option<&'static str> {
    Some(match text {
        "pause the music" | "pause music" | "play music" | "resume music" | "resume the music"
        | "play the music" => "media_toggle",
        "next song" | "next track" | "skip song" | "skip this song" | "skip track" => "media_next",
        "previous song" | "previous track" | "last song" | "go back a song" => "media_previous",
        _ => return None,
    })
}

const NOT_AN_APP: [&str; 14] = [
    "this", "that", "it", "these", "those", "file", "files", "folder", "selected", "link", "page",
    "email", "message", "and",
];

fn open(text: &str, excerpt: &str, allowed: &Allowed) -> Option<Action> {
    let target = [
        "open the ",
        "open my ",
        "open ",
        "launch ",
        "start ",
        "افتح ",
        "شغل ",
    ]
    .iter()
    .find_map(|p| text.strip_prefix(p))?
    .trim();
    let target = target.strip_suffix(" app").unwrap_or(target).trim();
    let target = ["the ", "my "]
        .iter()
        .find_map(|p| target.strip_prefix(p))
        .unwrap_or(target)
        .trim();
    if target.is_empty() || target.split_whitespace().count() > 3 {
        return None;
    }
    if allowed.desktop {
        match target {
            "downloads" | "downloads folder" | "التنزيلات" => {
                return desktop("open_downloads", excerpt)
            }
            "documents" | "documents folder" => return desktop("open_documents", excerpt),
            "screenshots" | "screenshots folder" => return desktop("open_screenshots", excerpt),
            _ => {}
        }
        if !target.contains(' ') && target.contains('.') && !target.starts_with('.') {
            return assistant("open_web", excerpt, json!({"text":target}));
        }
    }
    if !allowed.open_apps
        || target.contains(['.', '/', '\\', ':'])
        || target.split_whitespace().any(|w| NOT_AN_APP.contains(&w))
    {
        return None;
    }
    Some(Action::Open {
        name: target.to_owned(),
        request_excerpt: excerpt.to_owned(),
    })
}

/// Recognizes a simple command, or returns None so the model answers.
pub(crate) fn route(original: &str, now: Option<Now>, allowed: &Allowed) -> Option<Quick> {
    let excerpt = original.trim();
    if excerpt.chars().count() > 80 {
        return None;
    }
    let text = normalize(excerpt);
    if text.is_empty() {
        return None;
    }
    let arabic = arabic_text(&text);
    let words: Vec<&str> = text.split_whitespace().collect();
    if let Some(now) = now {
        if [
            "what time is it",
            "what time is it now",
            "what's the time",
            "whats the time",
            "what is the time",
            "tell me the time",
            "time",
            "the time",
            "current time",
            "الساعه كام",
            "الساعه كام دلوقتي",
            "كم الساعه",
            "الساعه كم",
            "الوقت",
        ]
        .contains(&text.as_str())
        {
            return Some(Quick::Answer(time_answer(now, arabic)));
        }
        if [
            "what's the date",
            "whats the date",
            "what is the date",
            "what's today's date",
            "what is today's date",
            "todays date",
            "today's date",
            "date",
            "what day is it",
            "what day is it today",
            "what is today",
            "what's today",
            "النهارده كام",
            "تاريخ النهارده",
            "النهارده ايه",
            "التاريخ",
            "النهارده يوم ايه",
        ]
        .contains(&text.as_str())
        {
            return Some(Quick::Answer(date_answer(now, arabic)));
        }
    }
    if allowed.desktop {
        if let Some(command) = device(&text) {
            if crate::device_control::parse(&command).is_ok() {
                return assistant("device_control", excerpt, json!({"text":command}))
                    .map(Quick::Action);
            }
        }
        if let Some(minutes) = timer(&words).filter(|m| (1..=1440).contains(m)) {
            let label = if arabic { "عداد" } else { "Timer" };
            return assistant(
                "countdown",
                excerpt,
                json!({"minutes":minutes,"text":label}),
            )
            .map(Quick::Action);
        }
        if let Some(action) = reminder(&text, excerpt) {
            return Some(Quick::Action(action));
        }
        if let Some(action) = focus(&words) {
            return assistant("focus_timer", excerpt, json!({"text":action})).map(Quick::Action);
        }
        if let Some(operation) = media(&text) {
            return desktop(operation, excerpt).map(Quick::Action);
        }
        for prefix in ["run macro ", "run the macro ", "run ", "start ", "شغل "] {
            if let Some(name) = text.strip_prefix(prefix) {
                if let Some(found) = allowed.macros.iter().find(|m| normalize(m) == name) {
                    return assistant("run_macro", excerpt, json!({"text":found}))
                        .map(Quick::Action);
                }
            }
        }
    }
    open(&text, excerpt, allowed).map(Quick::Action)
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: Now = Now {
        year: 2026,
        month: 12,
        day: 9,
        weekday: 3,
        hour: 17,
        minute: 5,
    };
    fn all() -> Allowed<'static> {
        static MACROS: [String; 0] = [];
        Allowed {
            open_apps: true,
            desktop: true,
            macros: &MACROS,
        }
    }
    fn op(q: Option<Quick>) -> String {
        match q {
            Some(Quick::Action(Action::Assistant(r))) => {
                format!("{:?}:{}:{:?}:{}", r.operation, r.text, r.minutes, r.time)
            }
            Some(Quick::Action(Action::Desktop(r))) => format!("{:?}", r.operation),
            Some(Quick::Action(Action::Open { name, .. })) => format!("open:{name}"),
            Some(Quick::Action(Action::List)) => "list".into(),
            Some(Quick::Answer(a)) => a,
            None => "model".into(),
        }
    }
    #[test]
    fn answers_time_and_date_at_once() {
        assert_eq!(
            op(route("What time is it?", Some(NOW), &all())),
            "It's 5:05 PM."
        );
        assert_eq!(
            op(route("Hey Buzu, what's the time", Some(NOW), &all())),
            "It's 5:05 PM."
        );
        assert_eq!(
            op(route("الساعة كام؟", Some(NOW), &all())),
            "الساعة 5:05 مساءً."
        );
        assert_eq!(
            op(route("what day is it", Some(NOW), &all())),
            "Today is Wednesday, 9 December 2026."
        );
        assert_eq!(
            time_answer(
                Now {
                    hour: 0,
                    minute: 7,
                    ..NOW
                },
                false
            ),
            "It's 12:07 AM."
        );
    }
    #[test]
    fn device_commands_use_the_existing_device_control() {
        assert_eq!(
            op(route("Volume 40", Some(NOW), &all())),
            "DeviceControl:volume 40:None:"
        );
        assert_eq!(
            op(route("set the volume to 30%", None, &all())),
            "DeviceControl:volume 30:None:"
        );
        assert_eq!(
            op(route("turn it up", None, &all())),
            "DeviceControl:volume up:None:"
        );
        assert_eq!(op(route("Mute.", None, &all())), "DeviceControl:mute:None:");
        assert_eq!(
            op(route("brightness 70", None, &all())),
            "DeviceControl:brightness 70:None:"
        );
        assert_eq!(
            op(route("lock the PC", None, &all())),
            "DeviceControl:lock:None:"
        );
        assert_eq!(
            op(route("go to sleep", None, &all())),
            "DeviceControl:sleep:None:"
        );
        assert_eq!(op(route("volume 400", None, &all())), "model");
    }
    #[test]
    fn timers_reminders_and_focus() {
        assert_eq!(
            op(route("set a 5 minute timer", None, &all())),
            "Countdown:Timer:Some(5):"
        );
        assert_eq!(
            op(route("start a timer for 10 minutes", None, &all())),
            "Countdown:Timer:Some(10):"
        );
        assert_eq!(
            op(route("timer 1 hour", None, &all())),
            "Countdown:Timer:Some(60):"
        );
        assert_eq!(
            op(route(
                "remind me in 20 minutes to take the tea off",
                None,
                &all()
            )),
            "Remind:take the tea off:Some(20):"
        );
        assert_eq!(
            op(route("remind me to call Ahmed at 5pm", None, &all())),
            "Remind:call Ahmed:None:5pm"
        );
        assert_eq!(
            op(route("remind me at 17:30 to stretch", None, &all())),
            "Remind:stretch:None:17:30"
        );
        assert_eq!(
            op(route("start a focus session", None, &all())),
            "FocusTimer:start:None:"
        );
        assert_eq!(
            op(route("pause the pomodoro", None, &all())),
            "FocusTimer:pause:None:"
        );
        assert_eq!(op(route("next song", None, &all())), "MediaNext");
    }
    #[test]
    fn opens_apps_folders_and_sites() {
        assert_eq!(op(route("open Spotify", None, &all())), "open:spotify");
        assert_eq!(
            op(route("launch the calculator app", None, &all())),
            "open:calculator"
        );
        assert_eq!(op(route("افتح واتساب", None, &all())), "open:واتساب");
        assert_eq!(op(route("open downloads", None, &all())), "OpenDownloads");
        assert_eq!(
            op(route("open youtube.com", None, &all())),
            "OpenWeb:youtube.com:None:"
        );
        assert_eq!(op(route("open this file", None, &all())), "model");
        assert_eq!(
            op(route("open the link in my email and reply", None, &all())),
            "model"
        );
    }
    #[test]
    fn macros_run_only_by_their_exact_name() {
        let macros = ["Work mode".to_string()];
        let allowed = Allowed {
            open_apps: true,
            desktop: true,
            macros: &macros,
        };
        assert_eq!(
            op(route("run work mode", None, &allowed)),
            "RunMacro:Work mode:None:"
        );
        assert_eq!(
            op(route("Buzu, start Work Mode", None, &allowed)),
            "RunMacro:Work mode:None:"
        );
        assert_eq!(op(route("run play mode", None, &allowed)), "model");
    }
    #[test]
    fn everything_else_and_missing_permissions_go_to_the_model() {
        for text in [
            "How are you today?",
            "what time is it in Tokyo",
            "explain how volume works",
            "time to go",
            "tell me a joke about timers",
            "remind me what we talked about",
        ] {
            assert_eq!(op(route(text, Some(NOW), &all())), "model", "{text}");
        }
        let none = Allowed {
            open_apps: false,
            desktop: false,
            macros: &[],
        };
        assert_eq!(op(route("volume 40", None, &none)), "model");
        assert_eq!(op(route("open spotify", None, &none)), "model");
        assert_eq!(
            op(route("what time is it", Some(NOW), &none)),
            "It's 5:05 PM."
        );
    }
}
