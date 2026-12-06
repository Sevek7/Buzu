//! A reviewed, foreground launch broker. Windows owns the elevation decision.
use serde::{Deserialize, Serialize};
use std::sync::{atomic::AtomicBool, Arc};
use tauri::{AppHandle, Manager};
use tokio::sync::watch;

pub(crate) const DECLINED: &str = "Elevation was cancelled in Windows.";

#[derive(Clone, Deserialize, Serialize)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Request {
    Console,
    Command { script: String, keep_open: bool },
}
impl Request {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if let Self::Command { script, .. } = self {
            if script.trim().is_empty()
                || script.contains('\0')
                || script.encode_utf16().count() > 4096
            {
                return Err("Enter a PowerShell command of up to 4,096 characters".into());
            }
        }
        Ok(())
    }
    pub(crate) fn is_command(&self) -> bool {
        matches!(self, Self::Command { .. })
    }
}

#[derive(Clone)]
pub(crate) struct Pending {
    pub request: Request,
    pub revision: u64,
}

pub(crate) async fn execute(
    app: &AppHandle,
    pending: Pending,
    cancel: watch::Receiver<bool>,
    dispatched: Arc<AtomicBool>,
) -> Result<String, String> {
    pending.request.validate()?;
    #[cfg(windows)]
    let owner = app
        .get_webview_window("dashboard")
        .ok_or("Open the Action Center before confirming")?
        .hwnd()
        .map_err(|_| "The approval window is unavailable")?
        .0 as isize;
    #[cfg(not(windows))]
    let owner = 0;
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let stopped = || {
            *cancel.borrow()
                || crate::computer::administrator_revision(&app).ok() != Some(pending.revision)
        };
        platform(owner, pending.request, &dispatched, stopped)
    })
    .await
    .map_err(|_| "The PowerShell launch result is unavailable")?
}

#[cfg(windows)]
fn parameters(request: &Request) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let mut args = String::from("-NoProfile -NoLogo");
    if let Request::Command { script, keep_open } = request {
        let bytes: Vec<_> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        if *keep_open {
            args.push_str(" -NoExit");
        }
        args.push_str(" -EncodedCommand ");
        args.push_str(&STANDARD.encode(bytes));
    }
    args
}

#[cfg(windows)]
fn platform(
    owner: isize,
    request: Request,
    dispatched: &AtomicBool,
    stopped: impl Fn() -> bool,
) -> Result<String, String> {
    use std::{
        os::windows::ffi::{OsStrExt, OsStringExt},
        path::PathBuf,
        ptr::null,
        sync::atomic::Ordering,
    };
    use windows_sys::Win32::{
        Foundation::{
            CloseHandle, GetLastError, ERROR_CANCELLED, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
        },
        System::{
            Com::{
                CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
            },
            SystemInformation::GetSystemDirectoryW,
            Threading::{GetExitCodeProcess, WaitForSingleObject},
        },
        UI::{
            Shell::{
                ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }
    struct Process(HANDLE);
    impl Drop for Process {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CloseHandle(self.0) };
            }
        }
    }
    let wide = |value: &str| value.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let mut system = [0u16; 2048];
    let count = unsafe { GetSystemDirectoryW(system.as_mut_ptr(), system.len() as u32) } as usize;
    if count == 0 || count >= system.len() {
        return Err("Cannot locate the Windows system directory".into());
    }
    let directory = PathBuf::from(std::ffi::OsString::from_wide(&system[..count]));
    let executable = directory
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    if !executable.is_file() {
        return Err("Windows PowerShell 5.1 was not found".into());
    }
    let file: Vec<_> = executable
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let verb = wide("runas");
    let args = wide(&parameters(&request));
    let mut start = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
        hwnd: owner as _,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: args.as_ptr(),
        lpDirectory: system.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    if unsafe {
        CoInitializeEx(
            null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        )
    } < 0
    {
        return Err("Cannot initialize the Windows elevation request".into());
    }
    let _apartment = Apartment;
    if stopped() {
        return Err("Stopped before requesting Windows elevation".into());
    }
    // Only the Windows system executable and its runas verb grant elevation.
    // The reviewed script is an encoded argument, not part of a shell command line.
    if unsafe { ShellExecuteExW(&mut start) } == 0 {
        return match unsafe { GetLastError() } {
            ERROR_CANCELLED => Err(DECLINED.into()),
            code => Err(format!(
                "Windows could not start Administrator PowerShell (error {code})."
            )),
        };
    }
    dispatched.store(true, Ordering::Release);
    let process = Process(start.hProcess);
    if stopped() {
        return Err("Windows already accepted the launch. Check the PowerShell window".into());
    }
    match request {
        Request::Console => {
            return Ok("Windows accepted the Administrator PowerShell console launch.".into())
        }
        Request::Command {
            keep_open: true, ..
        } => {
            return Ok(
                "Windows opened the elevated console. Check it for the command result.".into(),
            )
        }
        Request::Command { .. } => {}
    }
    if process.0.is_null() {
        return Err("Windows did not provide the PowerShell exit status".into());
    }
    loop {
        if stopped() {
            return Err(
                "Buzu stopped tracking the command. Check PowerShell for its result".into(),
            );
        }
        match unsafe { WaitForSingleObject(process.0, 200) } {
            WAIT_OBJECT_0 => {
                let mut code = 0;
                if unsafe { GetExitCodeProcess(process.0, &mut code) } == 0 {
                    return Err("Windows did not provide the PowerShell exit status".into());
                }
                return if code == 0 {
                    Ok("PowerShell exited with code 0.".into())
                } else {
                    Err(format!("PowerShell exited with code {code}"))
                };
            }
            WAIT_TIMEOUT => {}
            _ => return Err("Windows stopped reporting the PowerShell process".into()),
        }
    }
}

#[cfg(not(windows))]
fn platform(_: isize, _: Request, _: &AtomicBool, _: impl Fn() -> bool) -> Result<String, String> {
    Err("Administrator PowerShell is available on Windows".into())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};

    #[test]
    fn windows_parameters_preserve_the_reviewed_script_verbatim() {
        let script = "Write-Output 'أهلاً'\r\n# \"quote\" & |".to_owned();
        let request = Request::Command {
            script: script.clone(),
            keep_open: true,
        };
        request.validate().unwrap();
        let args = parameters(&request);
        let data = STANDARD
            .decode(args.split_whitespace().last().unwrap())
            .unwrap();
        assert_eq!(
            data,
            script
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>()
        );
        assert!(args.starts_with("-NoProfile -NoLogo -NoExit -EncodedCommand "));
        assert_eq!(parameters(&Request::Console), "-NoProfile -NoLogo");
    }
}
