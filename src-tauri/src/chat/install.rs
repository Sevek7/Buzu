use super::{access, lifecycle::Operation, models, storage, ChatService};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tauri::{Manager, WebviewWindow};
const URL: &str =
    "https://github.com/ollama/ollama/releases/download/v0.40.16/ollama-windows-amd64.zip";
const SHA: &str = "50fcf5ad54277f2fa5d173ebfc93bcb017adbc0c9ef2314daabc96ca9e6aa64e";
pub fn digest(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|_| "Cannot verify local runtime archive")?;
    let mut hash = Sha256::new();
    let mut bytes = [0u8; 65536];
    loop {
        let count = file
            .read(&mut bytes)
            .map_err(|_| "Cannot read runtime archive")?;
        if count == 0 {
            break;
        }
        hash.update(&bytes[..count]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "''"))
}
struct TemporaryInstall {
    root: std::path::PathBuf,
    archive: std::path::PathBuf,
    stage: std::path::PathBuf,
}
struct Extraction {
    child: std::process::Child,
    #[cfg(windows)]
    job: isize,
}
impl Extraction {
    fn start(mut child: std::process::Child) -> Result<Self, String> {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::{Foundation::CloseHandle, System::JobObjects::*};
            let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if job.is_null()
                || unsafe {
                    SetInformationJobObject(
                        job,
                        JobObjectExtendedLimitInformation,
                        &limits as *const _ as _,
                        std::mem::size_of_val(&limits) as u32,
                    )
                } == 0
                || unsafe { AssignProcessToJobObject(job, child.as_raw_handle()) } == 0
            {
                let _ = child.kill();
                let _ = child.wait();
                if !job.is_null() {
                    unsafe { CloseHandle(job) };
                }
                return Err(
                    "Cannot attach runtime installer cleanup; installation was stopped".into(),
                );
            }
            Ok(Self {
                child,
                job: job as isize,
            })
        }
        #[cfg(not(windows))]
        {
            Ok(Self { child })
        }
    }
}
impl Drop for Extraction {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.job as _)
        };
        crate::speech::process::stop(&mut self.child, "local-ai");
    }
}
impl Drop for TemporaryInstall {
    fn drop(&mut self) {
        // Only our fixed archive and unique staging child may be removed, never the installed runtime or model folder.
        let Ok(root) = self.root.canonicalize() else {
            return;
        };
        if self
            .archive
            .parent()
            .and_then(|p| p.canonicalize().ok())
            .as_ref()
            == Some(&root)
            && self
                .archive
                .file_name()
                .is_some_and(|p| p == "ollama-0.40.16.zip.download")
        {
            let _ = fs::remove_file(&self.archive);
        }
        if self
            .stage
            .file_name()
            .is_some_and(|p| p.to_string_lossy().starts_with(".install-"))
            && self
                .stage
                .canonicalize()
                .is_ok_and(|p| p.starts_with(&root) && p != root)
        {
            let _ = fs::remove_dir_all(&self.stage);
        }
    }
}
#[tauri::command]
pub async fn model_runtime_install(
    window: WebviewWindow,
    request_id: String,
) -> Result<serde_json::Value, String> {
    access(&window, true)?;
    let (_operation, mut cancel) = Operation::reserve(&window, request_id.clone())?;
    let s = window.state::<ChatService>();
    let root = s.runtime.root();
    if root.join("ollama/ollama.exe").is_file() {
        return models::model_status(window.clone());
    }
    fs::create_dir_all(&root).map_err(|_| "Cannot create local AI installation folder")?;
    let archive = root.join("ollama-0.40.16.zip.download");
    let stage = root.join(format!(".install-{}", storage::now()));
    let _temporary = TemporaryInstall {
        root: root.clone(),
        archive: archive.clone(),
        stage: stage.clone(),
    };
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let path: Vec<u16> = root.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut available = 0;
        if unsafe {
            windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                path.as_ptr(),
                &mut available,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } != 0
            && available < 6_000_000_000
        {
            return Err("Free at least 6 GB for the runtime download and extraction, plus space for your model.".into());
        }
    }
    let download = async {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                let url = attempt.url();
                if attempt.previous().len() > 5
                    || url.scheme() != "https"
                    || !url
                        .host_str()
                        .is_some_and(|h| h == "github.com" || h.ends_with(".githubusercontent.com"))
                {
                    attempt.error("Unexpected runtime download redirect")
                } else {
                    attempt.follow()
                }
            }))
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| "Cannot initialize runtime download")?;
        let response = client
            .get(URL)
            .send()
            .await
            .map_err(|_| "Cannot reach the official Ollama release")?
            .error_for_status()
            .map_err(|_| "Official runtime download failed")?;
        let total = response.content_length().unwrap_or(1618244995);
        if total > 2_200_000_000 {
            return Err("Runtime archive exceeds expected size".into());
        }
        let mut file = fs::File::create(&archive).map_err(|_| "Cannot save runtime download")?;
        let mut bytes = response.bytes_stream();
        let mut received = 0;
        let mut last = Instant::now() - Duration::from_secs(1);
        while let Some(chunk) = tokio::time::timeout(Duration::from_secs(90), bytes.next())
            .await
            .map_err(|_| "Runtime download stalled")?
        {
            let chunk = chunk.map_err(|_| "Runtime download was interrupted")?;
            received += chunk.len() as u64;
            if received > 2_200_000_000 {
                return Err("Runtime archive exceeds expected size".into());
            }
            file.write_all(&chunk)
                .map_err(|_| "Cannot save runtime. Check free disk space.")?;
            if last.elapsed() > Duration::from_millis(200) {
                models::progress(
                    &window,
                    &request_id,
                    "runtime",
                    "Downloading Ollama runtime",
                    received,
                    total,
                );
                last = Instant::now();
            }
        }
        file.sync_all()
            .map_err(|_| "Cannot finish saving runtime archive")?;
        drop(file);
        Ok::<(), String>(())
    };
    tokio::select! {biased;_=cancel.changed()=>return Err("Runtime installation cancelled. No downloaded executable was run.".into()),r=tokio::time::timeout(Duration::from_secs(7200),download)=>r.map_err(|_|"Runtime download exceeded two hours")??}
    models::progress(
        &window,
        &request_id,
        "runtime",
        "Verifying the official archive",
        0,
        0,
    );
    let path = archive.clone();
    let hash = tauri::async_runtime::spawn_blocking(move || digest(&path))
        .await
        .map_err(|_| "Runtime verification failed")??;
    if hash != SHA {
        return Err("Official runtime checksum did not match. No executable was run.".into());
    }
    if *cancel.borrow() {
        return Err("Runtime installation cancelled".into());
    }
    fs::create_dir(&stage).map_err(|_| "Cannot create runtime staging folder")?;
    models::progress(
        &window,
        &request_id,
        "runtime",
        "Installing verified runtime",
        0,
        0,
    );
    let powershell = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:/Windows".into())
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut command = Command::new(powershell);
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!(
                "Expand-Archive -LiteralPath {} -DestinationPath {} -Force -ErrorAction Stop",
                quote(&archive),
                quote(&stage)
            ),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let child = command
        .spawn()
        .map_err(|_| "Cannot extract verified runtime")?;
    let mut extraction = Extraction::start(child)?;
    loop {
        if *cancel.borrow() {
            return Err("Runtime installation cancelled. Retry to install.".into());
        }
        if let Some(status) = extraction
            .child
            .try_wait()
            .map_err(|_| "Cannot finish runtime extraction")?
        {
            if !status.success() {
                return Err("Cannot extract runtime. Check free disk space.".into());
            }
            break;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    if !stage.join("ollama.exe").is_file() {
        return Err("Verified archive did not contain the expected runtime".into());
    }
    fs::rename(&stage, root.join("ollama")).map_err(|_| "Cannot finish runtime installation")?;
    let _ = fs::remove_file(archive);
    models::progress(&window, &request_id, "runtime", "Runtime installed", 1, 1);
    models::model_status(window)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn extraction_process_is_stopped_when_its_owner_is_dropped() {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::{
            Foundation::CloseHandle,
            System::Threading::{OpenProcess, WaitForSingleObject},
        };
        let exe = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let child = Command::new(exe)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 10",
            ])
            .creation_flags(0x08000000)
            .spawn()
            .unwrap();
        let handle = unsafe { OpenProcess(0x00100000, 0, child.id()) };
        assert!(!handle.is_null());
        let owned = Extraction::start(child).unwrap();
        drop(owned);
        assert_eq!(unsafe { WaitForSingleObject(handle, 5000) }, 0);
        unsafe { CloseHandle(handle) };
    }
    #[test]
    fn known_hash_and_literal_path_quoting() {
        let file = std::env::temp_dir().join(format!("buzu-hash-{}", storage::now()));
        fs::write(&file, b"abc").unwrap();
        assert_eq!(
            digest(&file).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        fs::remove_file(file).unwrap();
        assert_eq!(quote(Path::new("D:/Buzu/O'Brien")), "'D:/Buzu/O''Brien'");
    }
}
