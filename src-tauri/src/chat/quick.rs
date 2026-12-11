//! Instant answers: short, unambiguous commands are recognized natively and
//! handled without waiting for a model. The result is either a ready answer
//! (time, date) or the same action a model tool call would produce, so it runs
//! through the existing permissions, confirmations and undo. Anything else, or
//! anything unclear, goes to the model as before.

use super::app_tool::Action;
use crate::{assistant::files, desktop_tools};
use serde_json::json;

#[derive(Debug, PartialEq)]
pub(crate) enum Quick {
    Answer(String),
    Action(Action),
    /// The weather widget's city, answered from its (cached) forecast.
    Weather,
    /// Buzu's memory: remember / forget a note, or list what he remembers.
    Memory(Memory),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Memory {
    Remember(String),
    Forget(String),
    Recall,
}

/// "Remember that I prefer short answers", "don't forget that …", "forget that
/// my dog is called Luna", "what do you remember about me?". The note keeps the
/// user's own words and capitals. "Remember to …" is a reminder, not memory.
pub(crate) fn memory_request(original: &str) -> Option<Memory> {
    let text = normalize(original);
    if text.chars().count() > 260 {
        return None;
    }
    if [
        "what do you remember",
        "what do you know about me",
        "what have you remembered",
        "what are your memories",
        "show your memory",
        "show me your memory",
        "list your memories",
    ]
    .iter()
    .any(|p| text.starts_with(p))
    {
        return Some(Memory::Recall);
    }
    // The part of the user's own words after the matched lead.
    let lower = original.to_lowercase();
    let after = |lead: &str| -> Option<String> {
        let at = lower.find(lead)? + lead.len();
        let rest = original.get(at..)?.trim();
        let rest = rest
            .strip_prefix("that ")
            .or_else(|| rest.strip_prefix("That "))
            .unwrap_or(rest)
            .trim_matches(|c: char| {
                c.is_whitespace() || c == ',' || c == ':' || c == '.' || c == '!'
            });
        (rest.chars().filter(|c| c.is_alphanumeric()).count() >= 3).then(|| rest.to_string())
    };
    for lead in ["don't forget", "do not forget", "dont forget"] {
        let spoken = lead.replace('\'', " ");
        if text.starts_with(lead) || text.starts_with(&spoken) {
            if let Some(rest) = after(lead) {
                if !rest.to_lowercase().starts_with("to ") {
                    return Some(Memory::Remember(rest));
                }
            }
        }
    }
    if text.starts_with("remember ")
        && !text.starts_with("remember to ")
        && !text.starts_with("remember me")
    {
        return after("remember").map(Memory::Remember);
    }
    if let Some(rest) = text.strip_prefix("forget ") {
        let rest = rest
            .trim_start_matches("about ")
            .trim_start_matches("that ");
        if !matches!(rest, "it" | "that" | "this" | "about it" | "everything") {
            return after("forget")
                .map(|r| Memory::Forget(r.trim_start_matches("about ").to_string()));
        }
    }
    None
}

/// What the request may use: app launching, desktop actions (local model with
/// Computer Tools permission) and the user's macro names.
pub(crate) struct Allowed<'a> {
    pub open_apps: bool,
    pub desktop: bool,
    pub macros: &'a [String],
    /// A spoken request: a short unrecognizable one is answered "didn't catch that".
    pub voice: bool,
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

/// Arabic voice handling (phrases, Arabic replies) stays in the code for a
/// later release; for now Buzu is English only.
pub(crate) const ARABIC: bool = false;
/// Said when a short voice request isn't any command and doesn't read as a
/// sentence either (a mis-heard request): nothing runs.
pub(crate) const DIDNT_CATCH: &str = "Sorry, I didn't catch that. Could you say it again?";
pub(crate) const ENGLISH_ONLY: &str =
    "Sorry, I only understand English for now. Could you say it in English?";

fn arabic_text(text: &str) -> bool {
    text.chars().any(|c| ('\u{0600}'..='\u{06ff}').contains(&c))
}

const UNITS: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 8] = [
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

/// Number words become digits ("forty five" → 45, "a hundred" → 100). A lone
/// "one" stays a word, as in "the second one".
fn digits(words: Vec<String>) -> Vec<String> {
    let unit = |w: &str| UNITS.iter().position(|u| *u == w);
    let ten = |w: &str| TENS.iter().position(|t| *t == w).map(|i| (i + 2) * 10);
    let mut out = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        let next = words.get(i + 1).map(String::as_str);
        if let Some(t) = ten(w) {
            match next.and_then(unit).filter(|u| (1..10).contains(u)) {
                Some(u) => {
                    out.push((t + u).to_string());
                    i += 2;
                }
                None => {
                    out.push(t.to_string());
                    i += 1;
                }
            }
        } else if next == Some("hundred") && (matches!(w, "a" | "one")) {
            out.push("100".into());
            i += 2;
        } else if let Some(u) = unit(w).filter(|_| w != "one") {
            out.push(u.to_string());
            i += 1;
        } else {
            out.push(words[i].clone());
            i += 1;
        }
    }
    out
}

/// Words people (or speech-to-text) put around a request: the wake word and
/// how Whisper tends to spell it, fillers and politeness.
const LEADING: [&[&str]; 33] = [
    &["hey", "buzu"],
    &["hi", "buzu"],
    &["ok", "buzu"],
    &["okay", "buzu"],
    &["buzu"],
    &["buzzo"],
    &["boozoo"],
    &["bouzou"],
    &["buzo"],
    &["bozo"],
    &["buzzu"],
    &["busu"],
    &["boozu"],
    &["bouzu"],
    &["hey"],
    &["um"],
    &["uh"],
    &["umm"],
    &["so"],
    &["okay"],
    &["ok"],
    &["please"],
    &["just"],
    &["can", "you"],
    &["could", "you"],
    &["would", "you"],
    &["will", "you"],
    &["i", "want", "you", "to"],
    &["i", "need", "you", "to"],
    &["i'd", "like", "you", "to"],
    &["go", "ahead", "and"],
    &["let's"],
    &["lets"],
];
const TRAILING: [&[&str]; 9] = [
    &["please"],
    &["for", "me"],
    &["right", "now"],
    &["now"],
    &["thanks"],
    &["thank", "you"],
    &["buzu"],
    &["buzzo"],
    &["ok"],
];
const LEADING_AR: [&str; 4] = ["يا بوزو", "بوزو", "لو سمحت", "من فضلك"];
const TRAILING_AR: [&str; 2] = ["لو سمحت", "من فضلك"];

/// Lower-case words, Western digits, numbers as digits, no wake word,
/// fillers, politeness or punctuation (dots inside "youtube.com" stay).
fn normalize(text: &str) -> String {
    let mut s: String = text
        .trim()
        .to_lowercase()
        .replace("p.m.", "pm")
        .replace("a.m.", "am")
        .replace("p. m.", "pm")
        .replace("a. m.", "am")
        .chars()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '’' | '‘' => '\'',
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            ',' | '!' | '?' | '؟' | '،' | ';' | '"' | '“' | '”' | '(' | ')' | '…' => ' ',
            '-' | '–' | '—' => ' ',
            _ => c,
        })
        .collect();
    // A dot ends a word unless something follows it inside the word.
    let chars: Vec<char> = s.chars().collect();
    s = chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let inside = i > 0
                && chars[i - 1].is_alphanumeric()
                && chars.get(i + 1).is_some_and(|n| n.is_alphanumeric());
            if (c == '.' || c == ':') && !inside {
                ' '
            } else {
                c
            }
        })
        .collect();
    // Spellings speech-to-text (or quick typing) produces for command words.
    let words: Vec<String> = s
        .split_whitespace()
        .map(|w| {
            match w {
                "volum" | "volumn" | "volumes" | "voloom" => "volume",
                "pays" | "pasty" | "paced" | "pace" => "paste",
                "setty" | "sett" => "set a",
                "focussing" => "focusing",
                w => w,
            }
            .to_owned()
        })
        .collect();
    let words: Vec<String> = words
        .join(" ")
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let mut words: Vec<String> = digits(words);
    loop {
        let before = words.len();
        for lead in LEADING {
            if words.len() > lead.len() && words.iter().zip(lead.iter()).all(|(w, l)| w == l) {
                words.drain(..lead.len());
            }
        }
        for tail in TRAILING {
            if words.len() > tail.len()
                && words[words.len() - tail.len()..]
                    .iter()
                    .zip(tail.iter())
                    .all(|(w, l)| w == l)
            {
                words.truncate(words.len() - tail.len());
            }
        }
        if words.len() == before {
            break;
        }
    }
    let mut s = words.join(" ");
    if ARABIC {
        for prefix in LEADING_AR {
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest.trim().to_owned();
            }
        }
        for suffix in TRAILING_AR {
            if let Some(rest) = s.strip_suffix(suffix) {
                s = rest.trim().to_owned();
            }
        }
    }
    s
}

fn number(word: &str) -> Option<u32> {
    match word {
        "a" | "an" | "one" => Some(1),
        _ => word.parse().ok(),
    }
}

/// A duration in minutes anywhere in the words: "5 minutes", "an hour",
/// "half an hour", "1 hour and 30 minutes", "10min", "2h". Seconds round up to
/// whole minutes.
fn duration(words: &[&str]) -> Option<u32> {
    let mut total: u32 = 0;
    let mut seconds: u32 = 0;
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        if w == "half" && words.get(i + 2).is_some_and(|u| u.starts_with("hour")) {
            total += 30;
            i += 3;
            continue;
        }
        if w == "and" && words.get(i + 1) == Some(&"a") && words.get(i + 2) == Some(&"half") {
            total += 30;
            i += 3;
            continue;
        }
        if let Some(n) = number(w) {
            match words.get(i + 1).copied() {
                Some("minute" | "minutes" | "min" | "mins" | "دقيقه" | "دقايق" | "دقائق") =>
                {
                    total = total.checked_add(n)?;
                    i += 2;
                    continue;
                }
                Some("hour" | "hours" | "hr" | "hrs" | "ساعه" | "ساعات") => {
                    total = total.checked_add(n.checked_mul(60)?)?;
                    i += 2;
                    continue;
                }
                Some("second" | "seconds" | "sec" | "secs") => {
                    seconds = seconds.checked_add(n)?;
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        for (suffix, factor) in [("min", 1), ("m", 1), ("h", 60)] {
            if let Some(n) = w.strip_suffix(suffix).and_then(|n| n.parse::<u32>().ok()) {
                total = total.checked_add(n.checked_mul(factor)?)?;
            }
        }
        i += 1;
    }
    let total = total + seconds.div_ceil(60);
    (total > 0).then_some(total)
}

fn only(words: &[&str], allowed: &[&str]) -> bool {
    words.iter().all(|w| allowed.contains(w))
}
fn any(words: &[&str], wanted: &[&str]) -> bool {
    words.iter().any(|w| wanted.contains(w))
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
    if arabic && ARABIC {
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
    if arabic && ARABIC {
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

/// "what time is it (now)", "tell me the time", "what's the date today",
/// "what day is it": Some(true) for the time, Some(false) for the date.
fn clock_question(text: &str, words: &[&str]) -> Option<bool> {
    const ASK: [&str; 18] = [
        "what",
        "what's",
        "whats",
        "is",
        "it",
        "the",
        "now",
        "right",
        "currently",
        "current",
        "tell",
        "me",
        "do",
        "you",
        "know",
        "exactly",
        "say",
        "today",
    ];
    if words.len() > 8 {
        return None;
    }
    let asking = any(words, &["what", "what's", "whats", "tell"]) || words.len() <= 2;
    let rest: Vec<&str> = words.iter().copied().filter(|w| !ASK.contains(w)).collect();
    if asking && rest == ["time"] {
        return Some(true);
    }
    if asking
        && matches!(
            rest.as_slice(),
            ["date"] | ["day"] | ["today's", "date"] | ["todays", "date"] | ["day", "of", "week"]
        )
    {
        return Some(false);
    }
    if asking && rest.is_empty() && words.contains(&"today") && words.len() <= 4 {
        return Some(false);
    }
    if ARABIC {
        if [
            "الساعه كام",
            "الساعه كام دلوقتي",
            "كم الساعه",
            "الساعه كم",
            "الوقت",
        ]
        .contains(&text)
        {
            return Some(true);
        }
        if [
            "النهارده كام",
            "تاريخ النهارده",
            "النهارده ايه",
            "التاريخ",
            "النهارده يوم ايه",
        ]
        .contains(&text)
        {
            return Some(false);
        }
    }
    None
}

const QUESTION: [&str; 12] = [
    "what", "what's", "whats", "how", "why", "is", "does", "do", "are", "which", "who", "explain",
];

/// Volume, brightness, mute, lock and sleep, as the device_control text.
fn device(text: &str, words: &[&str]) -> Option<String> {
    if words.is_empty() || words.len() > 10 || QUESTION.contains(&words[0]) {
        return None;
    }
    if ARABIC {
        let mapped = match text {
            "علي الصوت" | "على الصوت" => "volume up",
            "وطي الصوت" => "volume down",
            "اكتم الصوت" | "اقفل الصوت" => "mute",
            "شغل الصوت" => "unmute",
            "اقفل الجهاز" | "اقفل الكمبيوتر" => "lock",
            "نيم الجهاز" => "sleep",
            _ => "",
        };
        if !mapped.is_empty() {
            return Some(mapped.into());
        }
    }
    const SOUND: [&str; 6] = ["sound", "volume", "audio", "speakers", "speaker", "music"];
    if any(
        words,
        &[
            "mic",
            "microphone",
            "notifications",
            "notification",
            "chat",
            "tab",
            "video",
            "call",
        ],
    ) {
        return None;
    }
    let short = words.len() <= 6;
    if short && (any(words, &["unmute", "unmuted"]) || text.contains("un mute")) {
        return Some("unmute".into());
    }
    if short && any(words, &SOUND) && (text.contains("back on") || text.contains("turn on")) {
        return Some("unmute".into());
    }
    if short && text.ends_with("sound on") {
        return Some("unmute".into());
    }
    if short && any(words, &["mute", "muted", "silence"]) {
        return Some("mute".into());
    }
    if short && any(words, &SOUND) && (text.contains("turn off") || text.ends_with(" off")) {
        return Some("mute".into());
    }
    const PC: [&str; 14] = [
        "the",
        "my",
        "this",
        "pc",
        "computer",
        "screen",
        "laptop",
        "windows",
        "it",
        "device",
        "machine",
        "up",
        "workstation",
        "desktop",
    ];
    if words[0] == "lock" && only(&words[1..], &PC) {
        return Some("lock".into());
    }
    if words.contains(&"sleep")
        && only(
            words,
            &[
                "go", "to", "sleep", "put", "the", "my", "pc", "computer", "laptop", "mode",
                "into", "make", "send", "in", "this", "it",
            ],
        )
    {
        return Some("sleep".into());
    }
    let bright = words
        .iter()
        .any(|w| w.starts_with("bright") || ["dim", "dimmer", "darker"].contains(w));
    let loud = any(
        words,
        &[
            "volume", "sound", "audio", "louder", "quieter", "softer", "speakers",
        ],
    );
    const UP: [&str; 8] = [
        "up", "raise", "increase", "louder", "higher", "brighter", "more", "boost",
    ];
    const DOWN: [&str; 9] = [
        "down", "lower", "decrease", "quieter", "softer", "dim", "dimmer", "darker", "reduce",
    ];
    let up = any(words, &UP);
    let down = any(words, &DOWN);
    let kind = match (bright, loud) {
        (true, _) => "brightness",
        (false, true) => "volume",
        // "turn it up", "a bit louder"
        (false, false)
            if (up || down)
                && words.iter().all(|w| {
                    [
                        "turn", "it", "up", "down", "a", "bit", "little", "lower", "raise", "by",
                    ]
                    .contains(w)
                        || w.trim_end_matches('%').parse::<u32>().is_ok()
                })
                && any(words, &["turn", "raise", "lower"]) =>
        {
            "volume"
        }
        _ => return None,
    };
    let numbers: Vec<(usize, u32)> = words
        .iter()
        .enumerate()
        .filter_map(|(i, w)| w.trim_end_matches('%').parse::<u32>().ok().map(|n| (i, n)))
        .collect();
    match numbers.as_slice() {
        [] => {}
        [(i, n)] => {
            if *n > 100 {
                return None;
            }
            // "turn it up by 20" is a step; "volume up to 80" is a level.
            if *i > 0 && words[i - 1] == "by" {
                return match (up, down) {
                    (true, false) => Some(format!("{kind} up {n}")),
                    (false, true) => Some(format!("{kind} down {n}")),
                    _ => None,
                };
            }
            return Some(format!("{kind} {n}"));
        }
        _ => return None,
    }
    if any(words, &["max", "maximum", "full"]) {
        return Some(format!("{kind} 100"));
    }
    if any(words, &["minimum", "min", "zero"]) {
        return Some(format!("{kind} 0"));
    }
    match (up, down) {
        (true, false) => Some(format!("{kind} up")),
        (false, true) => Some(format!("{kind} down")),
        _ => None,
    }
}

/// "set a 5 minute timer", "timer for ten minutes", "countdown 1 hour".
fn timer(words: &[&str]) -> Option<u32> {
    if words.len() > 10
        || !(any(words, &["timer", "countdown"])
            || (words.contains(&"count") && words.contains(&"down")))
        || any(
            words,
            &[
                "cancel", "stop", "how", "what", "much", "left", "delete", "remove",
            ],
        )
        || QUESTION.contains(&words[0])
    {
        return None;
    }
    const OK: [&str; 30] = [
        "set",
        "start",
        "a",
        "an",
        "the",
        "for",
        "of",
        "timer",
        "countdown",
        "count",
        "down",
        "minute",
        "minutes",
        "min",
        "mins",
        "hour",
        "hours",
        "hr",
        "half",
        "and",
        "second",
        "seconds",
        "new",
        "make",
        "create",
        "put",
        "on",
        "up",
        "me",
        "give",
    ];
    words
        .iter()
        .all(|w| OK.contains(w) || w.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .then(|| duration(words))?
}

const MISSING_ABOUT: &str =
    "What should I remind you about? Say, for example: remind me in 20 minutes to drink water.";
fn missing_when(about: &str) -> String {
    format!("When should I remind you? Say, for example: remind me in 20 minutes to {about}.")
}

fn reminder(text: &str, excerpt: &str) -> Option<Quick> {
    let rest = [
        "remind me ",
        "set a reminder ",
        "set reminder ",
        "add a reminder ",
        "create a reminder ",
        "make a reminder ",
        "reminder ",
    ]
    .iter()
    .find_map(|p| text.strip_prefix(p))?;
    // A clock time: "5pm", "5 pm", "17:30", "5:30 pm", "at 5".
    let clock = |when: &str| {
        let when = when.trim();
        (when.len() <= 12 && crate::clock_time::parse(when).is_some()).then(|| when.to_owned())
    };
    let relative = |when: &str| {
        let words: Vec<&str> = when.split_whitespace().collect();
        (words.len() <= 6).then(|| duration(&words)).flatten()
    };
    let strip_to = |about: &str| {
        about
            .trim()
            .strip_prefix("to ")
            .or_else(|| about.trim().strip_prefix("about "))
            .or_else(|| about.trim().strip_prefix("that "))
            .unwrap_or(about.trim())
            .trim()
            .to_owned()
    };
    // (about, minutes, clock)
    let mut plan: Option<(String, u32, String)> = None;
    for lead in ["in ", "after ", "for "] {
        if let Some(after) = rest.strip_prefix(lead) {
            let (when, about) = match after
                .split_once(" to ")
                .or_else(|| after.split_once(" about "))
            {
                Some((w, a)) => (w, a),
                None => (after, ""),
            };
            if let Some(m) = relative(when) {
                plan = Some((strip_to(about), m, String::new()));
            } else if lead == "for " {
                if let Some(t) = clock(when) {
                    plan = Some((strip_to(about), 0, t));
                }
            }
        }
    }
    if plan.is_none() {
        if let Some(after) = rest.strip_prefix("at ") {
            let (when, about) = after.split_once(" to ").unwrap_or((after, ""));
            if let Some(t) = clock(when) {
                plan = Some((strip_to(about), 0, t));
            }
        }
    }
    if plan.is_none() {
        let about = rest
            .strip_prefix("to ")
            .or_else(|| rest.strip_prefix("about "))
            .or_else(|| rest.strip_prefix("that "))?;
        for marker in [" in ", " after ", " at "] {
            if let Some((what, when)) = about.rsplit_once(marker) {
                let found = if marker == " at " {
                    clock(when).map(|t| (0, t))
                } else {
                    relative(when).map(|m| (m, String::new()))
                };
                if let Some((m, t)) = found {
                    plan = Some((what.trim().to_owned(), m, t));
                    break;
                }
            }
        }
        if plan.is_none() {
            // "remind me to call Ahmed": everything but the time.
            if about.split_whitespace().count() > 8 {
                return None;
            }
            return Some(Quick::Answer(missing_when(about.trim())));
        }
    }
    let (about, minutes, time) = plan?;
    if about.is_empty() {
        return Some(Quick::Answer(MISSING_ABOUT.into()));
    }
    if minutes > 7 * 24 * 60 {
        return Some(Quick::Answer(
            "I can set reminders up to a week ahead.".into(),
        ));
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
    assistant("remind", excerpt, extra).map(Quick::Action)
}

fn focus(words: &[&str]) -> Option<&'static str> {
    if words.len() > 7 || !any(words, &["focus", "focusing", "pomodoro"]) {
        return None;
    }
    const OK: [&str; 24] = [
        "start", "begin", "pause", "resume", "continue", "skip", "stop", "end", "cancel", "the",
        "a", "my", "focus", "focusing", "session", "timer", "mode", "pomodoro", "on", "off",
        "turn", "time", "finish", "unpause",
    ];
    if !only(words, &OK) {
        return None;
    }
    Some(if any(words, &["pause"]) {
        "pause"
    } else if any(words, &["resume", "continue", "unpause"]) {
        "resume"
    } else if any(words, &["skip"]) {
        "skip"
    } else if any(words, &["stop", "end", "cancel", "off", "finish"]) {
        "stop"
    } else {
        "start"
    })
}

/// "show my clipboard", "open clips", "paste the second one".
fn clipboard(text: &str, words: &[&str]) -> Option<String> {
    const SHOW: [&str; 16] = [
        "show",
        "open",
        "me",
        "my",
        "the",
        "clipboard",
        "clips",
        "clip",
        "history",
        "view",
        "display",
        "see",
        "list",
        "up",
        "pull",
        "board",
    ];
    if any(words, &["clipboard", "clips"]) && only(words, &SHOW) {
        return Some("show".into());
    }
    if [
        "what did i copy",
        "what have i copied",
        "what's on my clipboard",
        "whats on my clipboard",
        "what is on my clipboard",
        "what's in my clipboard",
        "what is in my clipboard",
    ]
    .contains(&text)
    {
        return Some("show".into());
    }
    match words {
        ["paste", rest @ ..] => crate::clipboard::ordinal(rest).map(|n| format!("paste {n}")),
        ["copy", rest @ ..] if !rest.is_empty() => {
            crate::clipboard::ordinal(rest).map(|n| format!("copy {n}"))
        }
        _ => None,
    }
}

fn media(words: &[&str]) -> Option<&'static str> {
    if words.is_empty() || words.len() > 6 {
        return None;
    }
    const NEXT: [&str; 11] = [
        "next", "skip", "song", "track", "the", "this", "play", "go", "to", "music", "one",
    ];
    if any(words, &["next", "skip"]) && only(words, &NEXT) {
        return Some("media_next");
    }
    const PREVIOUS: [&str; 12] = [
        "previous", "back", "last", "song", "track", "the", "play", "go", "a", "music", "one", "to",
    ];
    if only(words, &PREVIOUS)
        && (words.contains(&"previous")
            || (any(words, &["back", "last"]) && any(words, &["song", "track"])))
    {
        return Some("media_previous");
    }
    const TOGGLE: [&str; 11] = [
        "pause", "play", "resume", "stop", "the", "music", "song", "track", "media", "playback",
        "my",
    ];
    if any(words, &["pause", "play", "resume", "stop"])
        && only(words, &TOGGLE)
        && (any(words, &["music", "song", "track", "media", "playback"])
            || matches!(words, ["pause"] | ["resume"]))
    {
        return Some("media_toggle");
    }
    None
}

/// "what's the weather", "is it raining", "how cold is it outside".
fn weather(words: &[&str]) -> bool {
    if words.len() > 9 || any(words, &["open", "app", "show"]) {
        return false;
    }
    // Another city goes to the model; the weather widget knows one city.
    if let Some(i) = words.iter().position(|w| *w == "in") {
        if !words
            .get(i + 1)
            .is_some_and(|w| ["the", "here", "outside", "now", "today"].contains(w))
        {
            return false;
        }
    }
    any(words, &["weather", "temperature", "forecast"])
        || (any(
            words,
            &["raining", "snowing", "cold", "hot", "warm", "sunny"],
        ) && any(words, &["outside", "today", "it"])
            && matches!(words.first(), Some(&"is") | Some(&"how")))
}

const NOT_AN_APP: [&str; 14] = [
    "this", "that", "it", "these", "those", "file", "files", "folder", "selected", "link", "page",
    "email", "message", "and",
];

fn open(text: &str, excerpt: &str, allowed: &Allowed) -> Option<Action> {
    let mut leads = vec![
        "open up ",
        "open the ",
        "open my ",
        "open ",
        "launch ",
        "start ",
    ];
    if ARABIC {
        leads.extend(["افتح ", "شغل "]);
    }
    let target = leads.iter().find_map(|p| text.strip_prefix(p))?.trim();
    // "open youtube com", "open youtube dot com": a web address said aloud.
    // Speech recognition sometimes hears ".com" as "calm"; that counts only
    // after a known site, so an app named Calm still opens.
    let spoken_site = ["com", "come", "dot com", "calm"].iter().find_map(|end| {
        let name = target
            .strip_suffix(&format!(" {end}"))?
            .trim()
            .trim_end_matches(" dot")
            .trim();
        if *end == "calm" && known_site(name).is_none() {
            return None;
        }
        (!name.is_empty() && !name.contains(' ')).then(|| format!("{name}.com"))
    });
    let target = spoken_site.as_deref().unwrap_or(target);
    let target = target
        .strip_suffix(" app")
        .or_else(|| target.strip_suffix(" application"))
        .or_else(|| target.strip_suffix(" program"))
        .unwrap_or(target)
        .trim();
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
            "downloads" | "downloads folder" | "download folder" | "التنزيلات" => {
                return desktop("open_downloads", excerpt)
            }
            "documents" | "documents folder" => return desktop("open_documents", excerpt),
            "screenshots" | "screenshots folder" => return desktop("open_screenshots", excerpt),
            "clips" | "clipboard" | "clipboard history" => {
                return assistant("clipboard", excerpt, json!({"text":"show"}))
            }
            _ => {}
        }
        if !target.contains(' ') && target.contains('.') && !target.starts_with('.') {
            return assistant("open_web", excerpt, json!({"text":target}));
        }
    }
    if !allowed.open_apps
        || target.contains(['/', '\\', ':'])
        || target.split_whitespace().any(|w| NOT_AN_APP.contains(&w))
    {
        return None;
    }
    if target.contains('.') {
        return None;
    }
    Some(Action::Open {
        name: target.to_owned(),
        request_excerpt: excerpt.to_owned(),
    })
}

/// Well-known sites: "open youtube" opens the site when no app has that name.
pub(crate) fn known_site(name: &str) -> Option<&'static str> {
    Some(match name.trim().to_lowercase().as_str() {
        "youtube" | "you tube" => "youtube.com",
        "google" => "google.com",
        "gmail" | "g mail" => "mail.google.com",
        "facebook" => "facebook.com",
        "instagram" => "instagram.com",
        "twitter" | "x" => "x.com",
        "netflix" => "netflix.com",
        "github" | "git hub" => "github.com",
        "reddit" => "reddit.com",
        "linkedin" | "linked in" => "linkedin.com",
        "wikipedia" => "wikipedia.org",
        "amazon" => "amazon.com",
        "chatgpt" | "chat gpt" => "chatgpt.com",
        "whatsapp web" => "web.whatsapp.com",
        "google maps" | "maps" => "maps.google.com",
        "google drive" | "drive" => "drive.google.com",
        "outlook" => "outlook.live.com",
        "twitch" => "twitch.tv",
        "tiktok" | "tik tok" => "tiktok.com",
        _ => return None,
    })
}

/// Words that make a short voice request read as conversation, not noise.
const CHAT_WORDS: [&str; 52] = [
    "hi", "hello", "hey", "thanks", "thank", "yes", "no", "yeah", "yep", "nope", "okay", "ok",
    "bye", "goodbye", "good", "morning", "evening", "night", "sup", "what's", "whats", "up", "why",
    "how", "who", "what", "where", "when", "help", "sure", "cool", "nice", "great", "awesome", "i",
    "you", "me", "it", "we", "love", "sorry", "explain", "that's", "thats", "wow", "haha", "lol",
    "buzu", "please", "stop", "wait", "continue",
];

/// Recognizes a simple command, or returns None so the model answers.
/// A spoken "explain this" (Explain this…: the user draws the area and Buzu
/// explains it). Short requests only, so "explain how tides work" still goes
/// to the model as an ordinary question.
pub(crate) fn explain_request(original: &str) -> bool {
    let text = normalize(original);
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() || words.len() > 7 {
        return false;
    }
    let pointing = |w: &&str| {
        matches!(
            *w,
            "this" | "that" | "screen" | "selection" | "selected" | "here" | "area" | "window"
        )
    };
    let asks = matches!(words[0], "explain" | "describe")
        || text.starts_with("what is this")
        || text.starts_with("what's this")
        || text.starts_with("whats this")
        || text.starts_with("what am i looking at")
        || text.starts_with("what is on my screen")
        || text.starts_with("what's on my screen")
        || text.starts_with("tell me what this")
        || text.starts_with("help me understand this");
    asks && (words.iter().any(pointing) || text.contains("looking at"))
}

pub(crate) fn route(original: &str, now: Option<Now>, allowed: &Allowed) -> Option<Quick> {
    if let Some(memory) = memory_request(original) {
        return Some(Quick::Memory(memory));
    }
    let excerpt = original.trim();
    if excerpt.chars().count() > 100 {
        return None;
    }
    let text = normalize(excerpt);
    if text.is_empty() {
        return None;
    }
    let arabic = arabic_text(&text);
    if arabic && !ARABIC {
        return allowed.voice.then(|| Quick::Answer(ENGLISH_ONLY.into()));
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    if let Some(now) = now {
        match clock_question(&text, &words) {
            Some(true) => return Some(Quick::Answer(time_answer(now, arabic))),
            Some(false) => return Some(Quick::Answer(date_answer(now, arabic))),
            None => {}
        }
    }
    if weather(&words) {
        return Some(Quick::Weather);
    }
    if allowed.desktop {
        if let Some(command) = device(&text, &words) {
            if crate::device_control::parse(&command).is_ok() {
                return assistant("device_control", excerpt, json!({"text":command}))
                    .map(Quick::Action);
            }
        }
        if let Some(minutes) = timer(&words) {
            if !(1..=1440).contains(&minutes) {
                return Some(Quick::Answer(
                    "Timers can run from 1 minute to 24 hours.".into(),
                ));
            }
            let label = if arabic && ARABIC {
                "عداد"
            } else {
                "Timer"
            };
            return assistant(
                "countdown",
                excerpt,
                json!({"minutes":minutes,"text":label}),
            )
            .map(Quick::Action);
        }
        if let Some(quick) = reminder(&text, excerpt) {
            return Some(quick);
        }
        if let Some(action) = focus(&words) {
            return assistant("focus_timer", excerpt, json!({"text":action})).map(Quick::Action);
        }
        if let Some(request) = clipboard(&text, &words) {
            return assistant("clipboard", excerpt, json!({"text":request})).map(Quick::Action);
        }
        if let Some(operation) = media(&words) {
            return desktop(operation, excerpt).map(Quick::Action);
        }
        if let Some(found) = macro_named(&text, allowed.macros) {
            return assistant("run_macro", excerpt, json!({"text":found})).map(Quick::Action);
        }
    }
    if let Some(action) = open(&text, excerpt, allowed) {
        return Some(Quick::Action(action));
    }
    // A short voice request that is neither a command nor a sentence was
    // probably mis-heard: ask again instead of letting the model guess (and
    // perhaps act).
    if allowed.voice && words.len() <= 2 && !any(&words, &CHAT_WORDS) {
        return Some(Quick::Answer(DIDNT_CATCH.into()));
    }
    None
}

/// "run Morning setup", "start the work mode macro", or just the name.
fn macro_named<'a>(text: &str, macros: &'a [String]) -> Option<&'a String> {
    let mut name = text;
    for prefix in [
        "run the ",
        "run ",
        "start the ",
        "start ",
        "do the ",
        "do ",
        "play the ",
        "execute ",
        "launch ",
        "شغل ",
    ] {
        if let Some(rest) = name.strip_prefix(prefix) {
            name = rest;
            break;
        }
    }
    for suffix in [" macro", " routine", " shortcut"] {
        if let Some(rest) = name.strip_suffix(suffix) {
            name = rest;
        }
    }
    let name = name.strip_prefix("macro ").unwrap_or(name).trim();
    macros.iter().find(|m| normalize(m) == name)
}

/// Developer check (`buzu-desktop.exe --buzu-route-check [macro names…]`):
/// reads one transcript per stdin line and prints, as one JSON line each, how
/// the instant-command router reads it. Nothing runs and nothing is saved.
pub(crate) const CHECK_FLAG: &str = "--buzu-route-check";
pub(crate) fn check_main() -> i32 {
    use std::io::BufRead;
    let macros: Vec<String> = std::env::args()
        .skip_while(|a| a != CHECK_FLAG)
        .skip(1)
        .collect();
    let allowed = Allowed {
        open_apps: true,
        desktop: true,
        macros: &macros,
        voice: true,
    };
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let (route, detail) = match route(&line, now(), &allowed) {
            None => ("model", String::new()),
            Some(Quick::Answer(answer)) => ("answer", answer),
            Some(Quick::Weather) => ("weather", String::new()),
            Some(Quick::Memory(m)) => ("memory", format!("{m:?}")),
            Some(Quick::Action(action)) => ("action", describe(&action)),
        };
        println!(
            "{}",
            json!({"text": line, "route": route, "detail": detail})
        );
    }
    0
}
pub(crate) fn describe(action: &Action) -> String {
    match action {
        Action::Mcp { alias, .. } => format!("mcp:{alias}"),
        Action::Assistant(r) => {
            let mut out = format!("{:?}", r.operation);
            if !r.text.is_empty() {
                out += &format!(" text={:?}", r.text);
            }
            if let Some(m) = r.minutes {
                out += &format!(" minutes={m}");
            }
            if !r.time.is_empty() {
                out += &format!(" time={:?}", r.time);
            }
            out
        }
        Action::Desktop(r) => format!("{:?}", r.operation),
        Action::Open { name, .. } => format!("Open {name:?}"),
        Action::List => "ListApps".into(),
    }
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
            voice: false,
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
            Some(Quick::Action(Action::Mcp { alias, .. })) => alias,
            Some(Quick::Answer(a)) => a,
            Some(Quick::Weather) => "weather".into(),
            Some(Quick::Memory(m)) => format!("memory:{m:?}"),
            None => "model".into(),
        }
    }
    fn voice() -> Allowed<'static> {
        Allowed {
            voice: true,
            ..all()
        }
    }
    /// Transcripts as Whisper writes them, including the user's own (9 December 2026).
    #[test]
    fn remember_forget_and_recall() {
        use super::Memory::*;
        assert_eq!(
            memory_request("Buzu, remember that I prefer short answers."),
            Some(Remember("I prefer short answers".into()))
        );
        assert_eq!(
            memory_request("Don't forget my sister's name is Mona"),
            Some(Remember("my sister's name is Mona".into()))
        );
        assert_eq!(
            memory_request("forget that my dog is called Luna"),
            Some(Forget("my dog is called Luna".into()))
        );
        assert_eq!(
            memory_request("what do you remember about me?"),
            Some(Recall)
        );
        // Reminders and ordinary sentences are not memory.
        assert_eq!(
            memory_request("remember to drink water in 10 minutes"),
            None
        );
        assert_eq!(memory_request("don't forget to call mom"), None);
        assert_eq!(memory_request("forget it"), None);
        assert_eq!(memory_request("I remember that day"), None);
    }
    #[test]
    fn spoken_explain_this_requests() {
        for yes in [
            "Explain this",
            "Hey Buzu, explain this.",
            "Buzu explain what's on my screen",
            "explain this selection please",
            "Explain that for me",
            "What is this?",
            "What am I looking at?",
            "describe this window",
            "explain this error",
        ] {
            assert!(explain_request(yes), "{yes}");
        }
        for no in [
            "Explain how tides work",
            "explain quantum physics to me",
            "what time is it",
            "open youtube",
            "explain this to me like I'm five years old in a long story please",
        ] {
            assert!(!explain_request(no), "{no}");
        }
    }
    #[test]
    fn tolerates_how_speech_to_text_writes_requests() {
        let cases = [
            ("Turn volume to 40.", "DeviceControl:volume 40:None:"),
            ("volum up to 80", "DeviceControl:volume 80:None:"),
            ("Volume up to 80.", "DeviceControl:volume 80:None:"),
            (
                "Set the volume to forty percent.",
                "DeviceControl:volume 40:None:",
            ),
            ("Buzu, volume 40.", "DeviceControl:volume 40:None:"),
            ("Hey Buzu, turn it up.", "DeviceControl:volume up:None:"),
            ("Turn it up by 20.", "DeviceControl:volume up 20:None:"),
            ("Turn the volume down.", "DeviceControl:volume down:None:"),
            ("Turn the sound off.", "DeviceControl:mute:None:"),
            ("Mute", "DeviceControl:mute:None:"),
            ("Unmute.", "DeviceControl:unmute:None:"),
            (
                "Set brightness to seventy.",
                "DeviceControl:brightness 70:None:",
            ),
            ("Lock my computer.", "DeviceControl:lock:None:"),
            ("Put the PC to sleep.", "DeviceControl:sleep:None:"),
            ("Set a 5-minute timer.", "Countdown:Timer:Some(5):"),
            ("Set a timer for ten minutes.", "Countdown:Timer:Some(10):"),
            ("Timer for half an hour.", "Countdown:Timer:Some(30):"),
            ("Remind me in 20 minutes to fly.", "Remind:fly:Some(20):"),
            (
                "Remind me in twenty minutes to drink water.",
                "Remind:drink water:Some(20):",
            ),
            (
                "Remind me to call Ahmed at 5 p.m.",
                "Remind:call Ahmed:None:5 pm",
            ),
            (
                "Set a reminder for 5pm to call mom.",
                "Remind:call mom:None:5pm",
            ),
            ("Remind me in 20 minutes.", MISSING_ABOUT),
            ("Start focus.", "FocusTimer:start:None:"),
            ("Focus mode on.", "FocusTimer:start:None:"),
            ("Stop the focus timer.", "FocusTimer:stop:None:"),
            ("Next song.", "MediaNext"),
            ("Skip this song.", "MediaNext"),
            ("Play the previous song.", "MediaPrevious"),
            ("Pause the music.", "MediaToggle"),
            ("Open clips.", "Clipboard:show:None:"),
            ("Show me my clipboard history.", "Clipboard:show:None:"),
            ("Paste the first one.", "Clipboard:paste 1:None:"),
            ("Paste number two.", "Clipboard:paste 2:None:"),
            ("Open WhatsApp.", "open:whatsapp"),
            ("Open up Spotify.", "open:spotify"),
            ("Open YouTube.com.", "OpenWeb:youtube.com:None:"),
            ("What is the weather now?", "weather"),
            ("What's the weather like today?", "weather"),
            ("Is it raining outside?", "weather"),
            (
                "Boozoo turned volume to 40.",
                "DeviceControl:volume 40:None:",
            ),
            ("Boozu, start focus.", "FocusTimer:start:None:"),
            ("Setty 5 minute timer.", "Countdown:Timer:Some(5):"),
            ("Boozoo Pays the Second One.", "Clipboard:paste 2:None:"),
            ("Pasty second one.", "Clipboard:paste 2:None:"),
            ("Boozoo Open YouTube, com.", "OpenWeb:youtube.com:None:"),
            ("Open YouTube come", "OpenWeb:youtube.com:None:"),
            ("Boozu Open YouTube Calm", "OpenWeb:youtube.com:None:"),
            ("Start focusing.", "FocusTimer:start:None:"),
            (
                "Remind me to call odd at 5 p.m.",
                "Remind:call odd:None:5 pm",
            ),
            ("What is the time?", "It's 5:05 PM."),
            ("Buzzo, what time is it right now?", "It's 5:05 PM."),
            ("What is the date?", "Today is Wednesday, 9 December 2026."),
            ("What day is today?", "Today is Wednesday, 9 December 2026."),
        ];
        for (text, expected) in cases {
            assert_eq!(op(route(text, Some(NOW), &voice())), expected, "{text}");
        }
    }
    #[test]
    fn misheard_voice_requests_are_not_guessed() {
        for text in ["Langes", "Damn Tomorrow", "Exhiblensis!"] {
            assert_eq!(op(route(text, Some(NOW), &voice())), DIDNT_CATCH, "{text}");
            assert_eq!(op(route(text, Some(NOW), &all())), "model", "{text}");
        }
        for text in ["How are you, Buzzo?", "Hello", "Thank you", "I know."] {
            assert_eq!(op(route(text, Some(NOW), &voice())), "model", "{text}");
        }
        assert_eq!(
            op(route("تروني أني أخبرت أحمد عباس", Some(NOW), &voice())),
            ENGLISH_ONLY
        );
    }
    #[test]
    fn asks_for_the_missing_part_of_a_reminder() {
        assert_eq!(
            op(route("remind me to call Ahmed", None, &all())),
            missing_when("call ahmed")
        );
        assert_eq!(
            op(route("remind me in 2 weeks to pay", None, &all())),
            "model"
        );
        assert_eq!(
            op(route("what's the weather in London", None, &all())),
            "model"
        );
        assert_eq!(known_site("YouTube"), Some("youtube.com"));
        assert_eq!(known_site("Spotify"), None);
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
        if ARABIC {
            assert_eq!(
                op(route("الساعة كام؟", Some(NOW), &all())),
                "الساعة 5:05 مساءً."
            );
        }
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
        // English only for now: Arabic goes to the model (or, spoken, gets a note).
        assert_eq!(op(route("افتح واتساب", None, &all())), "model");
        assert_eq!(op(route("افتح واتساب", None, &voice())), ENGLISH_ONLY);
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
            voice: false,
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
    fn clipboard_history_by_voice() {
        assert_eq!(
            op(route("Show my clipboard", None, &all())),
            "Clipboard:show:None:"
        );
        assert_eq!(
            op(route("paste the second one", None, &all())),
            "Clipboard:paste 2:None:"
        );
        assert_eq!(
            op(route("Paste number 3.", None, &all())),
            "Clipboard:paste 3:None:"
        );
        assert_eq!(
            op(route("paste the last one", None, &all())),
            "Clipboard:paste 1:None:"
        );
        assert!(route("paste", None, &all()).is_none());
        assert!(route("paste this into word", None, &all()).is_none());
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
            voice: false,
        };
        assert_eq!(op(route("volume 40", None, &none)), "model");
        assert_eq!(op(route("open spotify", None, &none)), "model");
        assert_eq!(
            op(route("what time is it", Some(NOW), &none)),
            "It's 5:05 PM."
        );
    }
}
