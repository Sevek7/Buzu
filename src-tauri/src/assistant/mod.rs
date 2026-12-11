//! "Hey Buzu" assistant actions (stage 6B). A voice request takes one look at
//! the screen when it starts; the local model may then choose one
//! `assistant_action`, which is validated and run here. Changes that rename,
//! move, recycle or touch more than three items wait for a confirmation card in
//! the island, and the last batch can be undone.
pub(crate) mod archive;
pub(crate) mod context;
pub(crate) mod convert;
pub(crate) mod document;
pub(crate) mod files;
pub(crate) mod imaging;
pub(crate) mod organize;
pub(crate) mod vision;

use context::ScreenContext;
use files::{Destination, Journal, Operation, Plan, Request};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

const ARMED_FOR: Duration = Duration::from_secs(90);
const PLAN_FOR: Duration = Duration::from_secs(120);
const UNDO_FOR: Duration = Duration::from_secs(30 * 60);

struct Capture {
    serial: u64,
    context: Option<ScreenContext>,
}
struct Armed {
    text: String,
    at: Instant,
    context: ScreenContext,
}
struct Pending {
    plan: Plan,
    at: Instant,
    arabic: bool,
    /// A voice macro waiting for Confirm instead of a file plan.
    routine: Option<u64>,
    /// Sleep, waiting for Confirm.
    sleep: bool,
}
#[derive(Default)]
pub(crate) struct Service {
    serial: AtomicU64,
    capture: Mutex<Option<Capture>>,
    armed: Mutex<Option<Armed>>,
    pending: Mutex<Option<Pending>>,
    journal: Mutex<Option<(Journal, Instant)>>,
    /// The Explain this overlay's answer, while the user draws an area.
    snip: Mutex<Option<tokio::sync::oneshot::Sender<Option<vision::Rect>>>>,
}

fn private(app: &AppHandle) -> bool {
    crate::snapshot(app).settings.companion.privacy
}

/// A voice request is starting: look at the screen once, on a separate thread.
/// The returned channel fires when the look is done, so the voice shortcut can
/// wait briefly before the island takes focus.
pub(crate) fn begin(app: &AppHandle) -> Option<mpsc::Receiver<()>> {
    let service = app.state::<Service>();
    *service.armed.lock().unwrap() = None;
    if private(app) {
        *service.capture.lock().unwrap() = None;
        return None;
    }
    let serial = service.serial.fetch_add(1, Ordering::SeqCst) + 1;
    *service.capture.lock().unwrap() = Some(Capture {
        serial,
        context: None,
    });
    let config = app.state::<crate::wake::Service>().config();
    let (done, finished) = mpsc::channel();
    let handle = app.clone();
    std::thread::spawn(move || {
        let context = context::capture(|process, title| config.denies(process, title));
        let service = handle.state::<Service>();
        let mut capture = service.capture.lock().unwrap();
        if let Some(current) = capture.as_mut().filter(|c| c.serial == serial) {
            current.context = Some(context);
        }
        let _ = done.send(());
    });
    Some(finished)
}
/// The voice shortcut waits up to this long for the look before opening the island.
pub(crate) fn wait(finished: Option<mpsc::Receiver<()>>) {
    if let Some(finished) = finished {
        let _ = finished.recv_timeout(Duration::from_millis(300));
    }
}
/// The finished transcript is about to be sent: tie the look to that text.
pub(crate) fn arm(app: &AppHandle, text: &str) {
    let service = app.state::<Service>();
    let context = service
        .capture
        .lock()
        .unwrap()
        .take()
        .and_then(|c| c.context);
    if let Some(context) = context.as_ref().filter(|_| !private(app)) {
        // Show what Buzu looked at, so the look is never invisible.
        let _ = app.emit("assistant-context", context.summary());
    }
    *service.armed.lock().unwrap() = context.filter(|_| !private(app)).map(|context| Armed {
        text: text.to_string(),
        at: Instant::now(),
        context,
    });
}
/// The screen look for exactly this voice message, once.
pub(crate) fn take_armed(app: &AppHandle, text: &str) -> Option<ScreenContext> {
    let armed = app.state::<Service>().armed.lock().unwrap().take()?;
    (armed.text == text && armed.at.elapsed() < ARMED_FOR && !private(app)).then_some(armed.context)
}
/// Privacy Shield, hiding or teardown: forget the look and any waiting card.
pub(crate) fn clear(app: &AppHandle) {
    let Some(service) = app.try_state::<Service>() else {
        return;
    };
    *service.capture.lock().unwrap() = None;
    *service.armed.lock().unwrap() = None;
    // Close an open Explain this overlay as cancelled.
    if let Some(sender) = service.snip.lock().unwrap().take() {
        let _ = sender.send(None);
    }
    if service.pending.lock().unwrap().take().is_some() {
        let _ = app.emit("assistant-plan", Value::Null);
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanView<'a> {
    id: u64,
    title: &'a str,
    preview: &'a [String],
    count: usize,
    recycle: bool,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ResultView {
    message: String,
    undo: bool,
    ok: bool,
}

fn known(destination: Destination) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::{
            FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music,
            FOLDERID_Pictures, FOLDERID_Videos,
        };
        let id = match destination {
            Destination::SameFolder => return None,
            Destination::Documents => FOLDERID_Documents,
            Destination::Downloads => FOLDERID_Downloads,
            Destination::Desktop => FOLDERID_Desktop,
            Destination::Pictures => FOLDERID_Pictures,
            Destination::Music => FOLDERID_Music,
            Destination::Videos => FOLDERID_Videos,
        };
        crate::start_apps::known_folder(&id)
    }
    #[cfg(not(windows))]
    {
        let _ = destination;
        None
    }
}
fn fixed(path: &Path) -> Result<(), String> {
    // The path may not exist yet (a new folder or copy): check its nearest parent.
    let existing = path.ancestors().find(|p| p.exists()).unwrap_or(path);
    crate::computer::require_fixed_drive(existing)
}
fn modified_date(path: &Path) -> String {
    let Ok(modified) = std::fs::metadata(path).and_then(|m| m.modified()) else {
        return String::new();
    };
    let days = modified
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0) as i64;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
#[cfg(windows)]
fn open(path: &Path, reveal: bool) -> Result<(), String> {
    if reveal {
        use std::os::windows::process::CommandExt;
        let explorer = std::env::var_os("SystemRoot")
            .map(|root| PathBuf::from(root).join("explorer.exe"))
            .ok_or("Windows folder not found")?;
        std::process::Command::new(explorer)
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn()
            .map(drop)
            .map_err(|_| "Windows couldn't open File Explorer".into())
    } else if crate::windows_tools::shell_open(path.as_os_str()) {
        Ok(())
    } else {
        Err(format!("Windows couldn't open “{}”", path.display()))
    }
}
#[cfg(not(windows))]
fn open(_: &Path, _: bool) -> Result<(), String> {
    Err("Opening files is Windows-only".into())
}

fn say(arabic: bool, english: impl Into<String>, arabic_text: impl Into<String>) -> String {
    if arabic {
        arabic_text.into()
    } else {
        english.into()
    }
}
/// "in 20 minutes" / "at 5pm" for the reply.
fn reminder_when(delay: u64, time: &str, arabic: bool) -> String {
    if !time.trim().is_empty() {
        return say(
            arabic,
            format!("at {}", time.trim()),
            format!("الساعة {}", time.trim()),
        );
    }
    let minutes = delay / 60_000;
    let (hours, rest) = (minutes / 60, minutes % 60);
    match (arabic, hours, rest) {
        (false, 0, m) => format!("in {m} minute{}", if m == 1 { "" } else { "s" }),
        (false, h, 0) => format!("in {h} hour{}", if h == 1 { "" } else { "s" }),
        (false, h, m) => format!("in {h} h {m} min"),
        (true, 0, m) => format!("بعد {m} دقيقة"),
        (true, h, 0) => format!("بعد {h} ساعة"),
        (true, h, m) => format!("بعد {h} ساعة و{m} دقيقة"),
    }
}

fn ran(
    app: &AppHandle,
    title: &str,
    count: Result<usize, String>,
    journal: Journal,
    arabic: bool,
) -> String {
    let service = app.state::<Service>();
    let undo = !journal.undo.is_empty();
    if undo {
        *service.journal.lock().unwrap() = Some((journal, Instant::now()));
    }
    let (message, ok) = match count {
        Ok(_) => (
            say(arabic, format!("Done: {title}."), format!("تمام: {title}.")),
            true,
        ),
        Err(error) if undo => (
            say(
                arabic,
                format!("{error}. The part that finished can be undone."),
                format!("{error}. تقدر تتراجع عن اللي اتعمل."),
            ),
            false,
        ),
        Err(error) => (error, false),
    };
    let _ = app.emit(
        "assistant-result",
        ResultView {
            message: message.clone(),
            undo,
            ok,
        },
    );
    message
}

/// The taskbar modes a request or macro may choose.
pub(crate) const TASKBAR_MODES: [&str; 4] = ["everyday", "focus", "study", "gaming"];
/// Switches the Buzu taskbar to the mode named in `text`.
pub(crate) fn taskbar_mode(app: &AppHandle, text: &str) -> Result<&'static str, String> {
    let text = text.to_lowercase();
    let mode = TASKBAR_MODES
        .into_iter()
        .find(|m| text.contains(m))
        .ok_or("Taskbar modes are Everyday, Focus, Study and Gaming")?;
    #[cfg(windows)]
    {
        if !crate::windows_dock::replacement_active(app) {
            return Err("Turn on the Buzu taskbar first".into());
        }
        crate::windows_dock::emit_docks(app, "dock-select-mode", mode);
    }
    #[cfg(not(windows))]
    let _ = app;
    Ok(mode)
}

/// Runs the model's chosen action for a chat turn and returns the reply text.
pub(crate) async fn run_from_chat(
    app: &AppHandle,
    request: Request,
    screen: Option<ScreenContext>,
    arabic: bool,
    cancel: tokio::sync::watch::Receiver<bool>,
) -> Result<String, String> {
    if private(app) {
        return Err("Privacy Shield is on".into());
    }
    let screen = screen.unwrap_or_default();
    match request.operation {
        Operation::OpenWeb => {
            let url = files::web_target(&request.text)?;
            #[cfg(windows)]
            if !crate::windows_tools::shell_open(std::ffi::OsStr::new(&url)) {
                return Err("Windows couldn't open the browser".into());
            }
            return Ok(say(
                arabic,
                "I opened it in your browser.",
                "فتحتهالك في المتصفح.",
            ));
        }
        Operation::Countdown => {
            let minutes = request.minutes.unwrap_or(5);
            crate::widgets::start_countdown(app, &request.text, minutes)?;
            return Ok(say(
                arabic,
                format!("Countdown started: {minutes} min. It's on the island's Home."),
                format!("بدأت عداد {minutes} دقيقة. هتلاقيه في صفحة الجزيرة الرئيسية."),
            ));
        }
        Operation::TaskbarMode => {
            let mode = taskbar_mode(app, &request.text)?;
            return Ok(say(
                arabic,
                format!("The taskbar is in {mode} mode."),
                format!("شريط المهام دلوقتي في وضع {mode}."),
            ));
        }
        Operation::ExplainScreen | Operation::SummarizeFile => {
            return Err("This runs through the chat reply".into());
        }
        Operation::RunMacro => {
            let routine = crate::actions::find_routine(app, &request.text)?;
            if !routine.confirm {
                crate::actions::start_quick(app, routine.id, true)?;
                return Ok(say(
                    arabic,
                    format!("Running “{}”.", routine.name),
                    format!("بشغّل “{}”.", routine.name),
                ));
            }
            let service = app.state::<Service>();
            let id = service.serial.fetch_add(1, Ordering::SeqCst) + 1;
            let title = format!("Run “{}”", routine.name);
            let _ = app.emit(
                "assistant-plan",
                &PlanView {
                    id,
                    title: &title,
                    preview: &routine.steps,
                    count: routine.steps.len(),
                    recycle: false,
                },
            );
            *service.pending.lock().unwrap() = Some(Pending {
                plan: Plan {
                    id,
                    operation: Operation::RunMacro,
                    title: title.clone(),
                    steps: vec![],
                    preview: routine.steps,
                    needs_confirmation: true,
                    shrink: None,
                },
                at: Instant::now(),
                arabic,
                routine: Some(routine.id),
                sleep: false,
            });
            return Ok(say(
                arabic,
                format!("{title}? It closes apps, so confirm in the card above the chat."),
                format!("{title}؟ هيقفل برامج، فأكد من الكارت اللي فوق الشات."),
            ));
        }
        Operation::DeviceControl => {
            let command = crate::device_control::parse(&request.text)?;
            if command != crate::device_control::Command::Sleep {
                return tauri::async_runtime::spawn_blocking(move || {
                    crate::device_control::run(command, arabic)
                })
                .await
                .map_err(|_| "Windows couldn't change that setting")?;
            }
            let service = app.state::<Service>();
            let id = service.serial.fetch_add(1, Ordering::SeqCst) + 1;
            let title = say(arabic, "Put the PC to sleep", "تشغيل وضع السكون");
            let preview = vec![say(
                arabic,
                "Windows sleeps right after you confirm. Save your work first.",
                "الويندوز هينام أول ما تأكد. احفظ شغلك الأول.",
            )];
            let _ = app.emit(
                "assistant-plan",
                &PlanView {
                    id,
                    title: &title,
                    preview: &preview,
                    count: 1,
                    recycle: false,
                },
            );
            *service.pending.lock().unwrap() = Some(Pending {
                plan: Plan {
                    id,
                    operation: Operation::DeviceControl,
                    title: title.clone(),
                    steps: vec![],
                    preview,
                    needs_confirmation: true,
                    shrink: None,
                },
                at: Instant::now(),
                arabic,
                routine: None,
                sleep: true,
            });
            return Ok(say(
                arabic,
                "Put the PC to sleep? Confirm in the card above the chat.",
                "أنيّم الجهاز؟ أكد من الكارت اللي فوق الشات.",
            ));
        }
        Operation::Clipboard => {
            return crate::clipboard::voice(app, &request.text.to_lowercase()).await;
        }
        Operation::Remind => {
            let delay = if request.time.trim().is_empty() {
                u64::from(request.minutes.unwrap_or(0)) * 60_000
            } else {
                crate::clock_time::delay_ms(&request.time)?
            };
            crate::context::schedule_voice(app, &request.text, delay)?;
            let when = reminder_when(delay, &request.time, arabic);
            return Ok(say(
                arabic,
                format!("Okay, I'll remind you {when}: {}.", request.text),
                format!("تمام، هفكرك {when}: {}.", request.text),
            ));
        }
        Operation::FocusTimer => {
            let text = request.text.to_lowercase();
            let action = [
                ("pause", "pause"),
                ("resume", "resume"),
                ("continue", "resume"),
                ("skip", "skip"),
                ("stop", "stop"),
                ("end", "stop"),
                ("cancel", "stop"),
                ("start", "start"),
            ]
            .into_iter()
            .find(|(word, _)| text.contains(word))
            .map(|(_, action)| action)
            .unwrap_or("start");
            let view = crate::pomodoro::control(app, action)?;
            let settings = view.settings();
            return Ok(match action {
                "start" => say(
                    arabic,
                    format!(
                        "Focus timer started: {} minutes of focus, then a {}-minute break.",
                        settings.work, settings.short_break
                    ),
                    format!(
                        "بدأت البومودورو: {} دقيقة تركيز وبعدها بريك {} دقايق.",
                        settings.work, settings.short_break
                    ),
                ),
                "pause" => say(arabic, "Focus timer paused.", "وقفت البومودورو مؤقتًا."),
                "resume" => say(arabic, "Focus timer resumed.", "كملت البومودورو."),
                "skip" => say(
                    arabic,
                    "Skipped to the next part.",
                    "عديت للمرحلة اللي بعدها.",
                ),
                _ => say(arabic, "Focus timer stopped.", "قفلت البومودورو."),
            });
        }
        _ => {}
    }
    if screen.blocked {
        return Err(
            "The app in front is on your privacy block list, so I didn't look at it".into(),
        );
    }
    let service = app.state::<Service>();
    let id = service.serial.fetch_add(1, Ordering::SeqCst) + 1;
    let plan = tauri::async_runtime::spawn_blocking(move || match request.operation {
        Operation::OrganizeFolder | Operation::FindDuplicates => {
            let folder = tidy_folder(&request, &screen)?;
            let cancelled = move || *cancel.borrow();
            let outcome = if request.operation == Operation::OrganizeFolder {
                organize::organize(id, &folder, std::time::SystemTime::now())
            } else {
                organize::duplicates(id, &folder, &cancelled)
            }?;
            Ok(outcome)
        }
        _ => files::plan(id, &request, &screen, known, fixed, modified_date)
            .map(organize::Outcome::Plan),
    })
    .await
    .map_err(|_| "The action stopped unexpectedly")??;
    let plan = match plan {
        organize::Outcome::Plan(plan) => plan,
        organize::Outcome::Nothing(message) => return Ok(message),
    };
    if matches!(
        plan.operation,
        Operation::OpenItem | Operation::ShowInFolder
    ) {
        let reveal = plan.operation == Operation::ShowInFolder;
        for step in &plan.steps {
            open(&step.from, reveal)?;
        }
        return Ok(say(
            arabic,
            format!("{}.", plan.title),
            "فتحته.".to_string(),
        ));
    }
    if plan.needs_confirmation {
        let view = PlanView {
            id: plan.id,
            title: &plan.title,
            preview: &plan.preview,
            // Sorting previews one line per folder rather than per file.
            count: if plan.operation == Operation::OrganizeFolder {
                plan.preview.len()
            } else {
                plan.steps.len()
            },
            recycle: matches!(
                plan.operation,
                Operation::RecycleFiles | Operation::FindDuplicates
            ),
        };
        let _ = app.emit("assistant-plan", &view);
        let title = plan.title.clone();
        *service.pending.lock().unwrap() = Some(Pending {
            plan,
            at: Instant::now(),
            arabic,
            routine: None,
            sleep: false,
        });
        return Ok(say(
            arabic,
            format!("{title}? Check the list and confirm in the card above the chat."),
            format!("{title}؟ راجع القائمة وأكد من الكارت اللي فوق الشات."),
        ));
    }
    let title = plan.title.clone();
    let (journal, count) =
        tauri::async_runtime::spawn_blocking(move || files::run(&plan, files::recycle))
            .await
            .map_err(|_| "The action stopped unexpectedly")?;
    let message = ran(app, &title, count, journal, arabic);
    Ok(message)
}

/// The folder to sort or search: Downloads (or another known folder) when
/// named, else a single selected folder, the folder under the pointer, or the
/// open folder.
fn tidy_folder(request: &Request, screen: &ScreenContext) -> Result<PathBuf, String> {
    let folder = if request.destination != Destination::SameFolder {
        known(request.destination).ok_or("Windows couldn't find that folder")?
    } else {
        let selected = (request.target == files::Target::Selection
            && screen.selected.len() == 1
            && screen.selected[0].is_dir())
        .then(|| screen.selected[0].clone());
        let pointed = (request.target == files::Target::UnderMouse)
            .then(|| screen.under_mouse.as_ref().and_then(|m| m.path.clone()))
            .flatten()
            .filter(|p| p.is_dir());
        selected
            .or(pointed)
            .or_else(|| screen.folder.clone())
            .ok_or("Open the folder in File Explorer, or say Downloads")?
    };
    files::safe_path(&folder, &files::protected_roots())?;
    fixed(&folder)?;
    if !folder.is_dir() {
        return Err("That folder isn't there any more".into());
    }
    Ok(folder)
}

/// The one document to summarize: the selected file or the file under the
/// pointer, read on a fixed drive only.
pub(crate) fn summary_target(
    request: &Request,
    screen: Option<&ScreenContext>,
) -> Result<PathBuf, String> {
    let screen = screen.filter(|s| !s.blocked).ok_or(
        "Select the document in File Explorer and ask with your voice, like “Buzu, summarize this”",
    )?;
    let path = match request.target {
        files::Target::Selection if screen.selected.len() > 1 => {
            return Err("Select one document at a time".into())
        }
        files::Target::Selection if screen.selected.len() == 1 => screen.selected[0].clone(),
        _ => screen
            .under_mouse
            .as_ref()
            .and_then(|m| m.path.clone())
            .ok_or("Select the document in File Explorer and ask again")?,
    };
    if !path.is_file() || !document::supported(&path) {
        return Err("Buzu can summarize PDF, Word (.docx), text and Markdown files".into());
    }
    fixed(&path)?;
    Ok(path)
}

fn shell(window: &WebviewWindow) -> Result<(), String> {
    if ["companion", "island"].contains(&window.label()) {
        Ok(())
    } else {
        Err("This command belongs to the island".into())
    }
}
#[tauri::command]
pub(crate) async fn assistant_confirm(window: WebviewWindow, id: u64) -> Result<String, String> {
    shell(&window)?;
    let app = window.app_handle().clone();
    if private(&app) {
        return Err("Privacy Shield is on".into());
    }
    let pending = {
        let service = app.state::<Service>();
        let mut pending = service.pending.lock().unwrap();
        match pending.take() {
            Some(p) if p.plan.id == id && p.at.elapsed() < PLAN_FOR => p,
            Some(p) if p.plan.id != id => {
                *pending = Some(p);
                return Err("That card is out of date".into());
            }
            _ => {
                let _ = app.emit("assistant-plan", Value::Null);
                return Err("That request expired. Ask Buzu again.".into());
            }
        }
    };
    let _ = app.emit("assistant-plan", Value::Null);
    let Pending {
        plan,
        arabic,
        routine,
        sleep,
        ..
    } = pending;
    if sleep {
        // Let the card close and the reply land before the PC sleeps.
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(1_500));
            if let Err(error) = crate::device_control::sleep() {
                crate::problem_report::warn("device", format!("sleep: {error}"));
            }
        });
        return Ok(say(
            arabic,
            "Going to sleep. See you soon.",
            "هنام دلوقتي. أشوفك قريب.",
        ));
    }
    if let Some(routine) = routine {
        crate::actions::start_quick(&app, routine, true)?;
        return Ok(say(
            arabic,
            format!("{}: started.", plan.title),
            format!("{}: بدأ.", plan.title),
        ));
    }
    let title = plan.title.clone();
    let (journal, count) =
        tauri::async_runtime::spawn_blocking(move || files::run(&plan, files::recycle))
            .await
            .map_err(|_| "The action stopped unexpectedly")?;
    Ok(ran(&app, &title, count, journal, arabic))
}
#[tauri::command]
pub(crate) fn assistant_cancel(window: WebviewWindow, id: u64) -> Result<(), String> {
    shell(&window)?;
    let app = window.app_handle();
    let service = app.state::<Service>();
    let mut pending = service.pending.lock().unwrap();
    if pending.as_ref().is_some_and(|p| p.plan.id == id) {
        *pending = None;
    }
    let _ = app.emit("assistant-plan", Value::Null);
    Ok(())
}
#[tauri::command]
pub(crate) async fn assistant_undo(window: WebviewWindow) -> Result<String, String> {
    shell(&window)?;
    let app = window.app_handle().clone();
    if private(&app) {
        return Err("Privacy Shield is on".into());
    }
    let journal = app.state::<Service>().journal.lock().unwrap().take();
    let Some((journal, at)) = journal.filter(|(_, at)| at.elapsed() < UNDO_FOR) else {
        let _ = app.emit("assistant-result", json!(null));
        return Err("There's nothing recent to undo".into());
    };
    let _ = at;
    let title = journal.title.clone();
    let result =
        tauri::async_runtime::spawn_blocking(move || files::undo(&journal, files::recycle))
            .await
            .map_err(|_| "Undo stopped unexpectedly")?;
    let message = match &result {
        Ok(_) => format!("Undone: {title}."),
        Err(error) => error.clone(),
    };
    let _ = app.emit(
        "assistant-result",
        ResultView {
            message: message.clone(),
            undo: false,
            ok: result.is_ok(),
        },
    );
    result.map(|_| message)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modified_dates_are_civil() {
        let dir = std::env::temp_dir().join(format!("buzu-date-{}", std::process::id()));
        std::fs::write(&dir, "x").unwrap();
        let date = modified_date(&dir);
        assert_eq!(date.len(), 10);
        assert!(date.starts_with("20"));
        std::fs::remove_file(dir).unwrap();
        assert_eq!(modified_date(Path::new("Z:\\missing\\nothing")), "");
    }
}
