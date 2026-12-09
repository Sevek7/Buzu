//! "Report a problem": a small local log of Buzu's own warnings and errors,
//! and one JSON report the user saves where they choose and sends themselves.
//! Nothing uploads. The log keeps only warnings/errors, is bounded and rotated
//! (two files of at most 256 KB) and every line is scrubbed of paths, user
//! names, e-mail addresses and URL queries before it is written.
use serde_json::{json, Map, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::{Manager, WebviewWindow};

const LOG_FILE: &str = "buzu.log";
const OLD_LOG_FILE: &str = "buzu.1.log";
const MARKER: &str = "running.marker";
const MAX_LOG_BYTES: u64 = 256 * 1024;
const MAX_LINE: usize = 400;
/// Most recent log lines a report carries.
const REPORT_LINES: usize = 200;
const MAX_REPORT_BYTES: usize = 1024 * 1024;

static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();
static WRITE: Mutex<()> = Mutex::new(());
/// The last report saved, for "Open folder" (never sent to the renderer).
static LAST_SAVED: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Clone, Copy)]
pub(crate) enum Level {
    Warn,
    Error,
}

/// Starts the log for the main app process (not for worker processes): notes an
/// unexpected end of the previous run, marks this one, and records panics.
pub(crate) fn init(dir: PathBuf) {
    if fs::create_dir_all(&dir).is_err() || LOG_DIR.set(dir.clone()).is_err() {
        return;
    }
    let marker = dir.join(MARKER);
    if let Ok(started) = fs::read_to_string(&marker) {
        let started = started.trim().chars().take(40).collect::<String>();
        log(
            Level::Error,
            "crash",
            &format!("Buzu closed unexpectedly last time (started {started})"),
        );
    }
    let _ = fs::write(&marker, timestamp(now_secs()));
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info
            .location()
            .map(|l| format!(" at {}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".into());
        log(Level::Error, "crash", &format!("panic{place}: {message}"));
        previous(info);
    }));
}

/// What the main-thread watchdog should note after one check.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HangNote {
    None,
    /// The window thread has not answered for this many seconds.
    Stuck(u64),
    /// It answered again after being stuck this many seconds.
    Recovered(u64),
}

/// Pure bookkeeping for the watchdog: a ping is posted to the window thread,
/// and a ping unanswered for [`HangWatch::STUCK_AFTER`] is written once to the
/// log. A check that itself arrives very late (the PC slept) restarts the wait.
#[derive(Debug, Default)]
pub(crate) struct HangWatch {
    waiting: Option<std::time::Duration>,
    last_check: Option<std::time::Duration>,
    reported: bool,
}
impl HangWatch {
    pub const INTERVAL: std::time::Duration = std::time::Duration::from_secs(3);
    pub const STUCK_AFTER: std::time::Duration = std::time::Duration::from_secs(8);
    /// `now` is time since the watchdog started; `answered` says whether the
    /// last ping ran. Returns whether to post a new ping, and what to log.
    pub fn check(&mut self, now: std::time::Duration, answered: bool) -> (bool, HangNote) {
        let slept = self
            .last_check
            .is_some_and(|last| now.saturating_sub(last) > Self::INTERVAL * 3);
        self.last_check = Some(now);
        let Some(sent) = self.waiting else {
            self.waiting = Some(now);
            return (true, HangNote::None);
        };
        if answered {
            let note = if self.reported {
                HangNote::Recovered(now.saturating_sub(sent).as_secs())
            } else {
                HangNote::None
            };
            self.reported = false;
            self.waiting = Some(now);
            return (true, note);
        }
        if slept && !self.reported {
            self.waiting = Some(now);
            return (false, HangNote::None);
        }
        let waited = now.saturating_sub(sent);
        if waited >= Self::STUCK_AFTER && !self.reported {
            self.reported = true;
            return (false, HangNote::Stuck(waited.as_secs()));
        }
        (false, HangNote::None)
    }
}

/// Notes in the log when Buzu's window thread stops answering, so a "not
/// responding" freeze leaves a trace. One small ping every few seconds.
pub(crate) fn watch_main_thread(app: tauri::AppHandle) {
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    };
    let answered = Arc::new(AtomicU64::new(0));
    let _ = std::thread::Builder::new()
        .name("buzu-hang-watch".into())
        .spawn(move || {
            let started = std::time::Instant::now();
            let mut watch = HangWatch::default();
            let mut serial = 0u64;
            loop {
                let (ping, note) =
                    watch.check(started.elapsed(), answered.load(Ordering::SeqCst) == serial);
                match note {
                    HangNote::Stuck(seconds) => log(
                        Level::Error,
                        "hang",
                        &format!("Buzu's window thread has not responded for {seconds} s"),
                    ),
                    HangNote::Recovered(seconds) => log(
                        Level::Warn,
                        "hang",
                        &format!("Buzu's window thread responded again after {seconds} s"),
                    ),
                    HangNote::None => {}
                }
                if ping {
                    serial += 1;
                    let (answered, id) = (answered.clone(), serial);
                    if app
                        .run_on_main_thread(move || answered.store(id, Ordering::SeqCst))
                        .is_err()
                    {
                        return;
                    }
                }
                std::thread::sleep(HangWatch::INTERVAL);
            }
        });
}

/// A clean exit: the next start will not report a crash.
pub(crate) fn clean_exit() {
    if let Some(dir) = LOG_DIR.get() {
        let _ = fs::remove_file(dir.join(MARKER));
    }
}

/// Writes one scrubbed warning/error line (and mirrors it to stderr).
pub(crate) fn log(level: Level, area: &str, message: &str) {
    let level = match level {
        Level::Warn => "WARN",
        Level::Error => "ERROR",
    };
    let area: String = area
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(24)
        .collect();
    let message = scrub(message);
    eprintln!("Buzu {area}: {message}");
    let Some(dir) = LOG_DIR.get() else { return };
    let line = format!("{} {level} [{area}] {message}\n", timestamp(now_secs()));
    let _lock = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let path = dir.join(LOG_FILE);
    if fs::metadata(&path).is_ok_and(|m| m.len() + line.len() as u64 > MAX_LOG_BYTES) {
        let _ = fs::rename(&path, dir.join(OLD_LOG_FILE));
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(line.as_bytes());
    }
}
pub(crate) fn warn(area: &str, message: impl std::fmt::Display) {
    log(Level::Warn, area, &message.to_string());
}
pub(crate) fn error(area: &str, message: impl std::fmt::Display) {
    log(Level::Error, area, &message.to_string());
}

/// Removes what could identify the user or their files from a log line.
pub(crate) fn scrub(text: &str) -> String {
    let user = std::env::var("USERNAME")
        .ok()
        .filter(|u| u.chars().count() >= 3);
    let mut out = String::new();
    for word in text.split_inclusive(char::is_whitespace) {
        let trimmed = word.trim_end();
        let tail = &word[trimmed.len()..];
        let core = trimmed.trim_matches(|c: char| "\"'`()[]{}<>,;".contains(c));
        let lower = core.to_ascii_lowercase();
        let bytes = core.as_bytes();
        let replaced = if bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/')
            || core.starts_with("\\\\")
            || core.starts_with('/') && core[1..].contains('/')
            || core.contains('\\')
            || lower.starts_with("file:")
        {
            Some("<path>".to_string())
        } else if core.contains('@') && core.contains('.') {
            Some("<email>".to_string())
        } else if (lower.starts_with("http://") || lower.starts_with("https://"))
            && core.contains('?')
        {
            Some(format!(
                "{}?<query>",
                &core[..core.find('?').unwrap_or(core.len())]
            ))
        } else {
            None
        };
        match replaced {
            Some(r) => out.push_str(&trimmed.replacen(core, &r, 1)),
            None => out.push_str(trimmed),
        }
        out.push_str(tail);
    }
    if let Some(user) = user {
        out = replace_ignore_case(&out, &user, "<user>");
    }
    let mut out: String = out
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if out.chars().count() > MAX_LINE {
        out = out.chars().take(MAX_LINE).collect::<String>() + "…";
    }
    out
}
fn replace_ignore_case(text: &str, needle: &str, with: &str) -> String {
    let lower = text.to_lowercase();
    let needle_lower = needle.to_lowercase();
    if needle_lower.is_empty() || lower.len() != text.len() {
        return text.replace(needle, with);
    }
    let mut out = String::new();
    let mut at = 0;
    while let Some(found) = lower[at..].find(&needle_lower) {
        out.push_str(&text[at..at + found]);
        out.push_str(with);
        at += found + needle_lower.len();
    }
    out.push_str(&text[at..]);
    out
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
/// "2026-12-08 16:59:05Z" from Unix seconds (civil-from-days, H. Hinnant).
pub(crate) fn timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

/// The newest `REPORT_LINES` warning/error lines, oldest first, scrubbed again.
fn recent_lines(dir: &Path) -> Vec<String> {
    let mut lines = vec![];
    for name in [OLD_LOG_FILE, LOG_FILE] {
        if let Ok(text) = fs::read_to_string(dir.join(name)) {
            lines.extend(
                text.lines()
                    .filter(|l| l.contains(" WARN [") || l.contains(" ERROR ["))
                    .map(scrub),
            );
        }
    }
    let skip = lines.len().saturating_sub(REPORT_LINES);
    lines.split_off(skip)
}

#[cfg(windows)]
fn windows_version() -> Value {
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    };
    const KEY: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let text = |name: &str| -> Option<String> {
        let mut value = [0u16; 128];
        let mut size = std::mem::size_of_val(&value) as u32;
        let ok = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                wide(KEY).as_ptr(),
                wide(name).as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                value.as_mut_ptr().cast(),
                &mut size,
            )
        } == 0;
        let end = value.iter().position(|&c| c == 0).unwrap_or(value.len());
        ok.then(|| String::from_utf16_lossy(&value[..end]).trim().to_string())
            .filter(|s| !s.is_empty() && s.len() < 80)
    };
    let mut ubr = 0u32;
    let mut size = 4u32;
    let has_ubr = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(KEY).as_ptr(),
            wide("UBR").as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut ubr as *mut u32).cast(),
            &mut size,
        )
    } == 0;
    let build = text("CurrentBuildNumber").unwrap_or_default();
    let mut product = text("ProductName").unwrap_or_else(|| "Windows".into());
    // Windows 11 still reports "Windows 10" in ProductName.
    if build.parse::<u32>().is_ok_and(|b| b >= 22_000) {
        product = product.replace("Windows 10", "Windows 11");
    }
    json!({
        "product": product,
        "version": text("DisplayVersion"),
        "build": if has_ubr { format!("{build}.{ubr}") } else { build },
        "architecture": std::env::consts::ARCH,
    })
}
#[cfg(not(windows))]
fn windows_version() -> Value {
    json!({"product": std::env::consts::OS, "architecture": std::env::consts::ARCH})
}

/// Displays without names, IDs or positions: size, scale and which is primary.
fn displays(window: &WebviewWindow) -> Value {
    let primary = window.primary_monitor().ok().flatten();
    let monitors = window.available_monitors().unwrap_or_default();
    Value::Array(
        monitors
            .iter()
            .map(|m| {
                let size = m.size();
                json!({
                    "width": size.width,
                    "height": size.height,
                    "scale": (m.scale_factor() * 100.0).round() / 100.0,
                    "dpi": (m.scale_factor() * 96.0).round() as u32,
                    "primary": primary.as_ref().is_some_and(|p| p.position() == m.position() && p.size() == m.size()),
                })
            })
            .collect(),
    )
}

/// Feature switches from the dashboard: short names, booleans or short words only.
fn features(input: &Value) -> Result<Value, String> {
    let object = input.as_object().ok_or("Invalid feature list")?;
    if object.len() > 64 {
        return Err("Invalid feature list".into());
    }
    let mut out = Map::new();
    for (key, value) in object {
        let key_ok = !key.is_empty()
            && key.len() <= 40
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
        let value_ok = value.is_boolean()
            || value.as_u64().is_some_and(|n| n <= 100_000)
            || value.as_str().is_some_and(|s| {
                s.len() <= 24 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            });
        if !key_ok || !value_ok {
            return Err("Invalid feature list".into());
        }
        out.insert(key.clone(), value.clone());
    }
    Ok(Value::Object(out))
}

fn build(window: &WebviewWindow, input: &Value, diagnostics: &Value) -> Result<String, String> {
    let features = features(input)?;
    if !diagnostics.is_object() || diagnostics.to_string().len() > 16 * 1024 {
        return Err("Invalid diagnostics".into());
    }
    // The existing health check is already redacted; scrub its text again.
    let diagnostics: Value = serde_json::from_str(&scrub_json(diagnostics))
        .map_err(|_| "Invalid diagnostics".to_string())?;
    let lines = LOG_DIR.get().map(|d| recent_lines(d)).unwrap_or_default();
    let crashes: Vec<&String> = lines.iter().filter(|l| l.contains("[crash]")).collect();
    let app = window.app_handle();
    let report = json!({
        "format": "buzu-problem-report",
        "version": 1,
        "generated": timestamp(now_secs()),
        "app": {
            "version": app.package_info().version.to_string(),
            "build": if cfg!(debug_assertions) { "debug" } else { "release" },
        },
        "windows": windows_version(),
        "displays": displays(window),
        "features": features,
        "recentCrashes": crashes,
        "recentLog": lines,
        "diagnostics": diagnostics,
        "privacy": "No chat text, transcripts, notification contents, file names or paths, About You details, API keys, window titles or app names are included.",
    });
    serde_json::to_string_pretty(&report).map_err(|e| e.to_string())
}
fn scrub_json(value: &Value) -> String {
    fn walk(value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(scrub(s)),
            Value::Array(a) => Value::Array(a.iter().map(walk).collect()),
            Value::Object(o) => {
                Value::Object(o.iter().map(|(k, v)| (k.clone(), walk(v))).collect())
            }
            other => other.clone(),
        }
    }
    walk(value).to_string()
}

fn access(window: &WebviewWindow) -> Result<(), String> {
    crate::user_files::dashboard(window)
}

/// Builds the report for the dashboard's preview; nothing is written.
#[tauri::command]
pub(crate) fn problem_report_preview(
    window: WebviewWindow,
    features: Value,
    diagnostics: Value,
) -> Result<String, String> {
    access(&window)?;
    let window = window
        .app_handle()
        .get_webview_window("companion")
        .unwrap_or(window);
    build(&window, &features, &diagnostics)
}

/// Saves the previewed report where the user chooses (Desktop by default).
#[tauri::command]
pub(crate) async fn problem_report_save(
    window: WebviewWindow,
    report: String,
    suggested: String,
) -> Result<Option<String>, String> {
    access(&window)?;
    if report.len() > MAX_REPORT_BYTES
        || serde_json::from_str::<Value>(&report)
            .ok()
            .and_then(|v| v.get("format").and_then(|f| f.as_str()).map(str::to_owned))
            .as_deref()
            != Some("buzu-problem-report")
    {
        return Err("Preview the report again before saving".into());
    }
    let dialog = crate::user_files::Dialog {
        title: "Save Buzu problem report",
        filter: "Buzu problem report (*.json)\0*.json\0",
        extension: "json",
        file_name: format!(
            "{}.json",
            crate::user_files::safe_file_name(&suggested, "Buzu problem report")
                .trim_end_matches(".json")
        ),
        folder: crate::user_files::Folder::Desktop,
    };
    let Some(path) = crate::user_files::choose(&window, dialog, true).await? else {
        return Ok(None);
    };
    let saved = path.clone();
    let name = tauri::async_runtime::spawn_blocking(move || {
        crate::user_files::write_file(&saved, report.as_bytes())
            .map(|_| crate::user_files::display_name(&saved))
    })
    .await
    .map_err(|_| "Buzu couldn't save the report".to_string())??;
    *LAST_SAVED.lock().unwrap() = Some(path);
    Ok(Some(name))
}

/// Shows the last saved report in File Explorer.
#[tauri::command]
pub(crate) fn problem_report_reveal(window: WebviewWindow) -> Result<(), String> {
    access(&window)?;
    let path = LAST_SAVED
        .lock()
        .unwrap()
        .clone()
        .filter(|p| p.is_file())
        .ok_or("Save a report first")?;
    #[cfg(windows)]
    {
        let mut select = std::ffi::OsString::from("/select,");
        select.push(path.as_os_str());
        std::process::Command::new("explorer.exe")
            .arg(select)
            .spawn()
            .map_err(|_| "File Explorer couldn't open the folder".to_string())?;
    }
    #[cfg(not(windows))]
    let _ = path;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hang_watch_reports_a_stuck_window_thread_once_and_its_recovery() {
        let s = std::time::Duration::from_secs;
        let mut w = HangWatch::default();
        assert_eq!(w.check(s(0), true), (true, HangNote::None));
        assert_eq!(w.check(s(3), true), (true, HangNote::None));
        assert_eq!(w.check(s(6), false), (false, HangNote::None));
        assert_eq!(w.check(s(9), false), (false, HangNote::None));
        assert_eq!(w.check(s(12), false), (false, HangNote::Stuck(9)));
        assert_eq!(w.check(s(15), false), (false, HangNote::None));
        assert_eq!(w.check(s(18), true), (true, HangNote::Recovered(15)));
        assert_eq!(w.check(s(21), true), (true, HangNote::None));
    }
    #[test]
    fn hang_watch_ignores_time_the_pc_spent_asleep() {
        let s = std::time::Duration::from_secs;
        let mut w = HangWatch::default();
        w.check(s(0), true);
        assert_eq!(w.check(s(3), true), (true, HangNote::None));
        // The watchdog itself was paused for an hour: restart the wait.
        assert_eq!(w.check(s(3603), false), (false, HangNote::None));
        assert_eq!(w.check(s(3606), false), (false, HangNote::None));
        assert_eq!(w.check(s(3609), true), (true, HangNote::None));
    }
    #[test]
    fn scrubs_paths_emails_and_queries() {
        let line = scrub(
            r#"Couldn't open "C:\Users\sam\Desktop\secret plan.pdf" or \\server\share\x, mail sam@example.com, see https://example.com/a?token=1 and /home/sam/file"#,
        );
        for secret in ["Users", "server", "sam@", "token", "/home"] {
            assert!(!line.contains(secret), "{secret}: {line}");
        }
        assert!(line.contains("<path>") && line.contains("<email>") && line.contains("?<query>"));
        assert!(line.starts_with("Couldn't open"));
        assert_eq!(
            scrub("Buzu taskbar: Access is denied"),
            "Buzu taskbar: Access is denied"
        );
        assert!(scrub(&"x".repeat(900)).chars().count() <= MAX_LINE + 1);
        assert!(!scrub("a\nb\u{7}").contains('\n'));
    }
    #[test]
    fn timestamps_are_utc_dates() {
        assert_eq!(timestamp(0), "1970-01-01 00:00:00Z");
        assert_eq!(timestamp(1_796_747_945), "2026-12-08 16:39:05Z");
    }
    #[test]
    fn features_accept_only_short_switches() {
        assert!(features(&json!({"taskbar.enabled": true, "mode": "island", "fps": 60})).is_ok());
        assert!(features(&json!({"title": "Secret window - Chrome"})).is_err());
        assert!(features(&json!({"bad key!": true})).is_err());
        assert!(features(&json!({"x": {"nested": true}})).is_err());
    }
    #[test]
    fn report_lines_are_bounded_and_filtered() {
        let dir = std::env::temp_dir().join(format!("buzu-log-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut text = String::from("2026-01-01 00:00:00Z INFO [x] ignored\n");
        for i in 0..300 {
            text.push_str(&format!("2026-01-01 00:00:00Z WARN [t] line {i}\n"));
        }
        fs::write(dir.join(LOG_FILE), text).unwrap();
        let lines = recent_lines(&dir);
        assert_eq!(lines.len(), REPORT_LINES);
        assert!(lines.last().unwrap().ends_with("line 299"));
        let _ = fs::remove_dir_all(&dir);
    }
}
