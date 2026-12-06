//! Application frame rate from PresentMon's PID-filtered present events.
//! Capture is owned by the foreground HUD and never runs in the editor alone.
use crate::speech::process::Owned;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

const SHA: &str = "d74183e7ae630f72cd3690be0373ecbfdc6cbb86578148aab8fa2a7166068f34";
static NEXT: AtomicU64 = AtomicU64::new(1);
type Sample = Arc<Mutex<Option<(Instant, u16)>>>;

pub(crate) struct Fps {
    sample: Sample,
    reader: PathBuf,
    session: String,
    worker: Option<Owned>,
}

fn command(reader: &Path) -> Command {
    let mut cmd = Command::new(reader);
    cmd.creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

impl Fps {
    pub fn start(app: &AppHandle, pid: u32) -> Option<Self> {
        let managed = app.path().resource_dir().ok()?.join("fps/PresentMon.exe");
        let developer =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/presentmon/PresentMon.exe");
        let reader = [managed, developer].into_iter().find(|path| {
            std::fs::read(path).is_ok_and(|bytes| format!("{:x}", Sha256::digest(bytes)) == SHA)
        })?;
        let session = format!(
            "BuzuFPS-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let mut child = Owned::new(
            command(&reader)
                .args([
                    "--process_id",
                    &pid.to_string(),
                    "--session_name",
                    &session,
                    "--output_stdout",
                    "--no_console_stats",
                    "--no_track_input",
                    "--no_track_gpu",
                    "--no_track_display",
                    "--terminate_on_proc_exit",
                    "--v1_metrics",
                ])
                .stdout(Stdio::piped())
                .spawn()
                .ok()?,
        )
        .ok()?;
        let stream = child.child.stdout.take()?;
        let sample = Arc::new(Mutex::new(None));
        let received = Arc::clone(&sample);
        std::thread::Builder::new()
            .name("buzu-fps-read".into())
            .spawn(move || collect(BufReader::new(stream), pid, received))
            .ok()?;
        Some(Self {
            sample,
            reader,
            session,
            worker: Some(child),
        })
    }

    pub fn latest(&self) -> Option<u16> {
        self.sample
            .lock()
            .unwrap()
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(3))
            .map(|(_, fps)| fps)
    }
}
impl Drop for Fps {
    fn drop(&mut self) {
        let reader = self.reader.clone();
        let session = self.session.clone();
        let worker = self.worker.take();
        let _ = std::thread::Builder::new()
            .name("buzu-fps-stop".into())
            .spawn(move || {
                // A unique session name ensures the stop affects only this HUD.
                let _ = command(&reader)
                    .args(["--session_name", &session, "--terminate_existing_session"])
                    .stdout(Stdio::null())
                    .status();
                drop(worker);
            });
    }
}

struct Columns {
    pid: usize,
    swap_chain: usize,
    interval: usize,
}

impl Columns {
    fn from_header(line: &str) -> Option<Self> {
        let column = |name| {
            line.trim_start_matches('\u{feff}')
                .split(',')
                .position(|field| field.trim() == name)
        };
        Some(Self {
            pid: column("ProcessID")?,
            swap_chain: column("SwapChainAddress")?,
            interval: column("MsBetweenPresents")?,
        })
    }

    fn read<'a>(&self, line: &'a str, game_pid: u32) -> Option<(&'a str, f64)> {
        let first_delimiter = if let Some(quoted) = line.strip_prefix('"') {
            quoted.find("\",")? + 2
        } else {
            line.find(',')?
        };
        // The executable column can be quoted and contain commas.
        let mut pid = None;
        let mut chain = None;
        let mut interval = None;
        for (i, field) in line[first_delimiter + 1..].split(',').enumerate() {
            match i + 1 {
                position if position == self.pid => pid = field.parse::<u32>().ok(),
                position if position == self.swap_chain => chain = Some(field),
                position if position == self.interval => interval = field.parse::<f64>().ok(),
                _ => {}
            }
        }
        let ms = interval.filter(|ms| ms.is_finite() && *ms > 0. && *ms <= 1000.)?;
        (pid == Some(game_pid)).then_some((chain?, ms))
    }
}

fn collect(mut stream: impl BufRead, pid: u32, sample: Sample) {
    let mut columns = None;
    let mut window = Instant::now();
    let mut chains = HashMap::<String, (u32, f64)>::new();
    let mut line = String::new();
    while stream.read_line(&mut line).is_ok_and(|count| count != 0) {
        if let Some(current) = &columns {
            let current: &Columns = current;
            if let Some((chain, ms)) = current.read(line.trim_end(), pid) {
                let entry = chains.entry(chain.into()).or_default();
                entry.0 += 1;
                entry.1 += ms;
                if window.elapsed() >= Duration::from_millis(850) {
                    if let Some((frames, total)) = chains.values().max_by_key(|(frames, _)| *frames)
                    {
                        let fps = (1000. * f64::from(*frames) / *total)
                            .round()
                            .clamp(1., 9999.) as u16;
                        *sample.lock().unwrap() = Some((Instant::now(), fps));
                    }
                    chains.clear();
                    window = Instant::now();
                }
            }
        } else {
            columns = Columns::from_header(line.trim_end());
        }
        line.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::Columns;
    #[test]
    fn frame_rows_belong_to_the_game_and_contain_a_real_interval() {
        let columns =
            Columns::from_header("Application,ProcessID,SwapChainAddress,MsBetweenPresents")
                .unwrap();
        assert_eq!(
            columns.read("\"game, test.exe\",123,00a,16.7", 123),
            Some(("00a", 16.7))
        );
        assert_eq!(columns.read("game.exe,124,00a,16.7", 123), None);
        assert_eq!(columns.read("game.exe,123,00a,0", 123), None);
    }
}
