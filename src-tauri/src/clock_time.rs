//! Reminder clock times ("17:00", "5pm", "5:30 م") turned into a delay from
//! now in the PC's local time. Pure parsing, plus one Windows clock read.

const DAY_SECONDS: u32 = 24 * 3600;

/// Hour (0–23 when `pm` is known, else 1–12 or 0–23 as typed), minute, and
/// whether an AM/PM marker was given.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) struct ClockTime {
    pub hour: u8,
    pub minute: u8,
    /// Some(true) for PM, Some(false) for AM, None when not said.
    pub pm: Option<bool>,
}

fn arabic_digits(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            '٫' | '：' => ':',
            other => other,
        })
        .collect()
}

pub(crate) fn parse(text: &str) -> Option<ClockTime> {
    let text = arabic_digits(&text.trim().to_lowercase());
    let mut pm = None;
    let mut body = text.as_str();
    for (marker, value) in [
        ("p.m.", true),
        ("a.m.", false),
        ("pm", true),
        ("am", false),
        ("مساء", true),
        ("م", true),
        ("صباح", false),
        ("ص", false),
    ] {
        if let Some(index) = body.find(marker) {
            pm = Some(value);
            body = &body[..index];
            break;
        }
    }
    let body = body.trim().trim_start_matches("at ").trim();
    let (hour, minute) = match body.split_once([':', '.']) {
        Some((h, m)) => (h.trim().parse::<u8>().ok()?, m.trim().parse::<u8>().ok()?),
        None => (body.parse::<u8>().ok()?, 0),
    };
    if minute > 59 {
        return None;
    }
    match pm {
        Some(_) if !(1..=12).contains(&hour) => None,
        None if hour > 23 => None,
        _ => Some(ClockTime { hour, minute, pm }),
    }
}

/// Seconds from `now` (seconds since local midnight) until the next time the
/// clock shows `time`. Without AM/PM, a 1–12 hour means whichever of the
/// morning or evening time comes first.
pub(crate) fn seconds_until(now: u32, time: ClockTime) -> u32 {
    let at = |hour: u8| (u32::from(hour) * 3600 + u32::from(time.minute) * 60) % DAY_SECONDS;
    let wait = |target: u32| {
        let delta = (target + DAY_SECONDS - now % DAY_SECONDS) % DAY_SECONDS;
        if delta == 0 {
            DAY_SECONDS
        } else {
            delta
        }
    };
    match time.pm {
        Some(pm) => wait(at(time.hour % 12 + if pm { 12 } else { 0 })),
        None if (1..=12).contains(&time.hour) => {
            wait(at(time.hour % 12)).min(wait(at(time.hour % 12 + 12)))
        }
        None => wait(at(time.hour)),
    }
}

/// Seconds since local midnight on this PC.
pub(crate) fn local_seconds() -> Option<u32> {
    #[cfg(windows)]
    {
        let mut time = windows_sys::Win32::Foundation::SYSTEMTIME::default();
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut time) };
        Some(u32::from(time.wHour) * 3600 + u32::from(time.wMinute) * 60 + u32::from(time.wSecond))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Milliseconds from now until `text`, or an error the user can read.
pub(crate) fn delay_ms(text: &str) -> Result<u64, String> {
    let time = parse(text).ok_or_else(|| format!("I didn't understand the time “{text}”"))?;
    let now = local_seconds().ok_or("Windows didn't give the local time")?;
    Ok(u64::from(seconds_until(now, time)) * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_clock_times() {
        let t = |h, m, pm| {
            Some(ClockTime {
                hour: h,
                minute: m,
                pm,
            })
        };
        assert_eq!(parse("17:00"), t(17, 0, None));
        assert_eq!(parse("5pm"), t(5, 0, Some(true)));
        assert_eq!(parse("5:30 PM"), t(5, 30, Some(true)));
        assert_eq!(parse("at 9.15 am"), t(9, 15, Some(false)));
        assert_eq!(parse("٥ م"), t(5, 0, Some(true)));
        assert_eq!(parse("10 مساء"), t(10, 0, Some(true)));
        assert_eq!(parse("5"), t(5, 0, None));
        assert_eq!(parse("25:00"), None);
        assert_eq!(parse("13pm"), None);
        assert_eq!(parse("5:75"), None);
        assert_eq!(parse("soon"), None);
    }

    #[test]
    fn waits_until_the_next_matching_time() {
        let clock = |h: u32, m: u32| h * 3600 + m * 60;
        let five_pm = parse("17:00").unwrap();
        assert_eq!(seconds_until(clock(16, 0), five_pm), 3600);
        assert_eq!(seconds_until(clock(18, 0), five_pm), 23 * 3600);
        // "at 5" at 14:00 means 17:00; at 06:00 it also means 17:00; at 04:00 it's 05:00.
        let five = parse("5").unwrap();
        assert_eq!(seconds_until(clock(14, 0), five), 3 * 3600);
        assert_eq!(seconds_until(clock(4, 0), five), 3600);
        assert_eq!(seconds_until(clock(18, 0), five), 11 * 3600);
        assert_eq!(seconds_until(clock(23, 0), parse("12am").unwrap()), 3600);
        assert_eq!(seconds_until(clock(11, 0), parse("12pm").unwrap()), 3600);
        // Exactly now means tomorrow, never zero.
        assert_eq!(seconds_until(clock(17, 0), five_pm), DAY_SECONDS);
    }
}
