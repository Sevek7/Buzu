use std::process::Child;

/// How long a caller may wait for a stopped worker before moving on. Windows
/// finishes a terminated process asynchronously: one stuck in an audio, GPU or
/// file driver call can take seconds to exit. Waiting without a limit on the
/// main thread froze Buzu ("not responding") on 8 December 2026.
pub const STOP_WAIT_MS: u32 = 300;

/// Terminates `child` and waits at most [`STOP_WAIT_MS`]. If it has not exited
/// yet, a background thread notes in the problem log how long it took; the
/// caller never blocks longer. Returns true when the process had exited.
pub fn stop(child: &mut Child, area: &'static str) -> bool {
    let _ = child.kill();
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::{
            Foundation::{CloseHandle, DuplicateHandle, DUPLICATE_SAME_ACCESS, WAIT_OBJECT_0},
            System::Threading::{GetCurrentProcess, WaitForSingleObject, INFINITE},
        };
        let handle = child.as_raw_handle();
        if unsafe { WaitForSingleObject(handle as _, STOP_WAIT_MS) } == WAIT_OBJECT_0 {
            let _ = child.wait();
            return true;
        }
        let mut copy = std::ptr::null_mut();
        let duplicated = unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                handle as _,
                GetCurrentProcess(),
                &mut copy,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            )
        } != 0;
        if duplicated {
            let copy = copy as isize;
            let started = std::time::Instant::now();
            let _ = std::thread::Builder::new()
                .name("buzu-worker-exit".into())
                .spawn(move || {
                    unsafe {
                        WaitForSingleObject(copy as _, INFINITE);
                        CloseHandle(copy as _);
                    }
                    crate::problem_report::warn(
                        area,
                        format!(
                            "A stopped helper process took {} ms to exit",
                            started.elapsed().as_millis() + STOP_WAIT_MS as u128
                        ),
                    );
                });
        }
        false
    }
    #[cfg(not(windows))]
    {
        let _ = area;
        child.wait().is_ok()
    }
}
/// Kill-on-close is also enforced by Windows if Buzu crashes or is terminated.
pub struct Owned {
    pub child: Child,
    #[cfg(windows)]
    job: isize,
}
impl Owned {
    pub fn new(mut child: Child) -> Result<Self, String> {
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
                return Err("Cannot guarantee speech worker cleanup".into());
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
impl Drop for Owned {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.job as _)
        };
        stop(&mut self.child, "worker");
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn owned_worker_is_terminated_when_its_owner_is_dropped() {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::{
            Foundation::{CloseHandle, WAIT_OBJECT_0},
            System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
        };
        let child = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 30",
            ])
            .creation_flags(0x08000000)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, child.id()) };
        assert!(!handle.is_null());
        let owned = Owned::new(child).unwrap();
        assert_ne!(unsafe { WaitForSingleObject(handle, 0) }, WAIT_OBJECT_0);
        drop(owned);
        assert_eq!(unsafe { WaitForSingleObject(handle, 1000) }, WAIT_OBJECT_0);
        unsafe { CloseHandle(handle) };
    }
    #[test]
    fn stopping_a_worker_never_waits_longer_than_the_limit() {
        use std::os::windows::process::CommandExt;
        // An ordinary process exits promptly after the kill: stop reports it.
        let mut child = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 30",
            ])
            .creation_flags(0x08000000)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let started = std::time::Instant::now();
        assert!(stop(&mut child, "test"));
        assert!(started.elapsed() < std::time::Duration::from_millis(STOP_WAIT_MS as u64 + 700));
        // Stopping an already finished process returns at once.
        let started = std::time::Instant::now();
        assert!(stop(&mut child, "test"));
        assert!(started.elapsed() < std::time::Duration::from_millis(STOP_WAIT_MS as u64));
    }
}
