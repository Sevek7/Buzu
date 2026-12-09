use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::Duration,
};
pub const ENDPOINT: &str = "http://127.0.0.1:11435";
pub struct Runtime {
    root: PathBuf,
    child: Mutex<Option<Child>>,
    #[cfg(windows)]
    job: Mutex<Option<isize>>,
}
impl Runtime {
    pub fn new(fallback: PathBuf) -> Self {
        let root = crate::runtime_paths::checkout()
            .map(|project| project.join(".runtime"))
            .filter(|project| project.join("ollama/ollama.exe").is_file())
            .unwrap_or(fallback);
        Self {
            root,
            child: Mutex::new(None),
            #[cfg(windows)]
            job: Mutex::new(None),
        }
    }
    pub fn root(&self) -> PathBuf {
        self.root.clone()
    }
    pub fn owns_server(&self) -> bool {
        self.child
            .lock()
            .unwrap()
            .as_mut()
            .is_some_and(|child| child.try_wait().is_ok_and(|status| status.is_none()))
    }
    pub async fn ensure(&self, client: &reqwest::Client) -> Result<(), String> {
        if client
            .get(format!("{ENDPOINT}/api/version"))
            .timeout(Duration::from_secs(1))
            .send()
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            return Ok(());
        }
        {
            let mut slot = self.child.lock().unwrap();
            if slot
                .as_mut()
                .is_none_or(|c| c.try_wait().ok().flatten().is_some())
            {
                let root = self.root();
                let exe = root.join("ollama/ollama.exe");
                if !exe.exists() {
                    return Err("Local runtime is not installed. Open Models and choose Install local runtime.".into());
                }
                let mut command = Command::new(exe);
                command
                    .arg("serve")
                    .env("OLLAMA_HOST", "127.0.0.1:11435")
                    .env("OLLAMA_MODELS", root.join("models"))
                    .env("OLLAMA_NO_CLOUD", "1")
                    .env("OLLAMA_KEEP_ALIVE", "0")
                    .env("OLLAMA_MAX_LOADED_MODELS", "1")
                    .env("OLLAMA_NUM_PARALLEL", "1")
                    .env("OLLAMA_CONTEXT_LENGTH", "4096")
                    .env("OLLAMA_FLASH_ATTENTION", "1")
                    .env("OLLAMA_KV_CACHE_TYPE", "q8_0")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    command.creation_flags(0x08000000);
                }
                let mut child = command
                    .spawn()
                    .map_err(|_| "Cannot start the local Ollama runtime")?;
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
                        return Err("Cannot attach local runtime cleanup; it was stopped".into());
                    }
                    if let Some(old) = self.job.lock().unwrap().replace(job as isize) {
                        unsafe { CloseHandle(old as _) };
                    }
                }
                *slot = Some(child);
            }
        }
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if client
                .get(format!("{ENDPOINT}/api/version"))
                .timeout(Duration::from_secs(1))
                .send()
                .await
                .is_ok_and(|r| r.status().is_success())
            {
                return Ok(());
            }
        }
        Err("Local runtime did not become ready. Check the installation and GPU driver.".into())
    }
    pub fn shutdown(&self) {
        #[cfg(windows)]
        if let Some(job) = self.job.lock().unwrap().take() {
            unsafe { windows_sys::Win32::Foundation::CloseHandle(job as _) };
        }
        if let Some(mut child) = self.child.lock().unwrap().take() {
            crate::speech::process::stop(&mut child, "local-ai");
        }
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.shutdown();
    }
}
