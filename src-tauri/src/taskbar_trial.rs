//! The recovery process outlives the dock and receives EOF when its owner exits.
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    ptr::null,
    sync::mpsc,
    thread,
    time::Duration,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
        System::{
            Registry::{
                RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY_CURRENT_USER,
                KEY_SET_VALUE, REG_SZ,
            },
            Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject, CREATE_NO_WINDOW},
        },
        UI::{
            Shell::{SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA},
            WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId},
        },
    },
};

pub(crate) const FLAG: &str = "--buzu-taskbar-trial";
pub(crate) const RESTORE_FLAG: &str = "--buzu-restore-taskbar";
pub(crate) const SECONDS: u64 = 15;

pub(crate) struct Trial {
    pipe: ChildStdin,
    child: Child,
    explorer: Option<u32>,
}

impl Trial {
    pub fn start(replacement: bool) -> Result<Option<Self>, String> {
        let explorer = taskbar().and_then(|bar| taskbar_owner(&bar));
        let mut child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
            .arg(FLAG)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Windows could not start the taskbar recovery process")?;
        let mut pipe = child
            .stdin
            .take()
            .ok_or("The taskbar trial could not be armed")?;
        let mut output = child
            .stdout
            .take()
            .ok_or("Taskbar confirmation is unavailable")?;
        pipe.write_all(if replacement { b"R" } else { b"T" })
            .map_err(|_| "The taskbar trial could not be armed")?;
        let trial = Self {
            pipe,
            child,
            explorer,
        };
        let (result, response) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("buzu-taskbar-ack".into())
            .spawn(move || {
                let mut reply = [0];
                if output.read_exact(&mut reply).is_ok() {
                    let _ = result.send(reply[0]);
                }
            })
            .map_err(|_| "The taskbar trial could not be verified")?;
        match response.recv_timeout(Duration::from_secs(3)) {
            Ok(b'A') => Ok(Some(trial)),
            Ok(b'H') => Ok(None),
            Ok(b'B') => Err("An earlier taskbar trial is still restoring Windows".into()),
            Ok(b'J') => Err("Buzu could not save the Windows taskbar recovery state".into()),
            _ => Err("Windows did not confirm the auto-hide trial".into()),
        }
    }

    pub fn active(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn hide_windows_taskbars(&mut self) -> std::io::Result<()> {
        self.pipe.write_all(b"H")
    }

    pub fn same_shell(&self) -> bool {
        self.explorer
            .is_some_and(|owner| taskbar().and_then(|bar| taskbar_owner(&bar)) == Some(owner))
    }

    pub fn finish(self) -> bool {
        let Self {
            pipe, mut child, ..
        } = self;
        drop(pipe);
        child.wait().is_ok_and(|status| status.success())
    }
}

struct SessionLock(HANDLE);

impl SessionLock {
    fn try_acquire() -> Option<Self> {
        unsafe {
            let handle = CreateMutexW(null(), 0, w!(r"Local\BuzuDockAutoHideTrial"));
            if handle.is_null() {
                return None;
            }
            if matches!(
                WaitForSingleObject(handle, 0),
                WAIT_OBJECT_0 | WAIT_ABANDONED
            ) {
                return Some(Self(handle));
            }
            CloseHandle(handle);
            None
        }
    }
}

impl Drop for SessionLock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

fn taskbar() -> Option<APPBARDATA> {
    let window = unsafe { FindWindowW(w!("Shell_TrayWnd"), null()) };
    (!window.is_null()).then(|| APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: window,
        ..Default::default()
    })
}

fn taskbar_owner(bar: &APPBARDATA) -> Option<u32> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(bar.hWnd, &mut pid) };
    (pid != 0).then_some(pid)
}

pub(crate) fn shell_ready() -> bool {
    taskbar().is_some()
}

fn get_state(bar: &mut APPBARDATA) -> usize {
    unsafe { SHAppBarMessage(ABM_GETSTATE, bar) }
}

fn set_state(bar: &mut APPBARDATA, state: usize) {
    bar.lParam = state as isize;
    unsafe { SHAppBarMessage(ABM_SETSTATE, bar) };
}

fn journal_path() -> Option<PathBuf> {
    data_file("taskbar-recovery")
}

/// Resolves a file in Buzu's per-user local data folder.
pub(crate) fn data_file(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    path.is_absolute()
        .then(|| path.join("app.buzu.companion").join(name))
}

fn register_recovery(command: Option<&[u16]>) -> bool {
    unsafe {
        let mut key = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\RunOnce"),
            0,
            KEY_SET_VALUE,
            &mut key,
        ) != 0
        {
            return false;
        }
        let name = w!("!BuzuRestoreTaskbar");
        let ok = match command {
            Some(command) => {
                RegSetValueExW(
                    key,
                    name,
                    0,
                    REG_SZ,
                    command.as_ptr().cast(),
                    std::mem::size_of_val(command) as u32,
                ) == 0
            }
            None => matches!(RegDeleteValueW(key, name), 0 | 2),
        };
        RegCloseKey(key);
        ok
    }
}

fn record_recovery(path: &Path, original: usize) -> bool {
    if original > 3 {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let mut command = vec![b'"' as u16];
    command.extend(exe.as_os_str().encode_wide());
    if command[1..]
        .iter()
        .any(|&character| matches!(character, 0 | 34))
    {
        return false;
    }
    command.extend(format!("\" {RESTORE_FLAG}\0").encode_utf16());
    if command.len() > 260 || fs::create_dir_all(path.parent().unwrap()).is_err() {
        return false;
    }
    let Ok(mut journal) = OpenOptions::new().write(true).create_new(true).open(path) else {
        return false;
    };
    let saved = journal
        .write_all(&[original as u8])
        .and_then(|_| journal.sync_all())
        .is_ok();
    drop(journal);
    if saved && register_recovery(Some(&command)) {
        return true;
    }
    let _ = fs::remove_file(path);
    false
}

fn restore(original: usize, active: usize) -> bool {
    if original == active {
        return true;
    }
    for _ in 0..40 {
        if let Some(mut current) = taskbar() {
            if get_state(&mut current) != active {
                return true;
            }
            set_state(&mut current, original);
            if get_state(&mut current) == original {
                return true;
            }
        }
        thread::sleep(Duration::from_millis(250));
    }
    false
}

fn restore_visibility() -> bool {
    for _ in 0..40 {
        if taskbar().is_some_and(|bar| crate::taskbar_visibility::update(bar.hWnd, false)) {
            return true;
        }
        thread::sleep(Duration::from_millis(250));
    }
    false
}

fn clear_recovery(path: &Path) -> bool {
    if fs::remove_file(path).is_ok() {
        register_recovery(None);
        true
    } else {
        false
    }
}

fn recover(path: &Path) -> bool {
    let original = match fs::read(path) {
        Ok(bytes) => match bytes.as_slice() {
            [original @ 0..=3] => usize::from(*original),
            _ => return false,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
        Err(_) => return false,
    };
    let restored_state = restore(original, original | ABS_AUTOHIDE as usize);
    let restored_visibility = restore_visibility();
    restored_state && restored_visibility && clear_recovery(path)
}

pub(crate) fn recover_pending() -> i32 {
    let Some(path) = journal_path() else {
        return 1;
    };
    for _ in 0..64 {
        if matches!(path.try_exists(), Ok(false)) {
            return 0;
        }
        if let Some(_lock) = SessionLock::try_acquire() {
            return i32::from(!recover(&path));
        }
        thread::sleep(Duration::from_millis(250));
    }
    1
}

pub(crate) fn recover_if_orphaned() {
    if let Some(path) = journal_path() {
        if matches!(path.try_exists(), Ok(true)) {
            if let Some(_lock) = SessionLock::try_acquire() {
                recover(&path);
            }
        }
    }
}

fn reply(byte: u8) -> bool {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(&[byte])
        .and_then(|_| stdout.flush())
        .is_ok()
}

fn wait_for_owner(send: mpsc::SyncSender<()>) {
    let mut stdin = std::io::stdin().lock();
    let mut command = [0];
    // Explorer can rebuild a taskbar after the initial hide. Treat each request
    // as a refresh while the owner pipe is still open.
    while stdin.read_exact(&mut command).is_ok() && command == *b"H" && send.send(()).is_ok() {}
}

pub(crate) fn run() -> i32 {
    let mut arm = [0];
    if std::io::stdin().read_exact(&mut arm).is_err() || !matches!(arm[0], b'T' | b'R') {
        return 1;
    }
    let replacement = arm[0] == b'R';
    let Some(_lock) = SessionLock::try_acquire() else {
        reply(b'B');
        return 1;
    };
    let path = if replacement {
        let Some(path) = journal_path() else {
            reply(b'J');
            return 1;
        };
        if !recover(&path) {
            reply(b'J');
            return 1;
        }
        Some(path)
    } else {
        None
    };
    let Some(mut bar) = taskbar() else {
        reply(b'E');
        return 1;
    };
    let original = get_state(&mut bar);
    let active = original | ABS_AUTOHIDE as usize;
    if active == original && !replacement {
        reply(b'H');
        return 0;
    }
    let (updates, owner) = mpsc::sync_channel(1);
    if thread::Builder::new()
        .name("buzu-taskbar-owner".into())
        .spawn(move || wait_for_owner(updates))
        .is_err()
    {
        reply(b'E');
        return 1;
    }
    if matches!(owner.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
        return 1;
    }
    if let Some(path) = &path {
        if !record_recovery(path, original) {
            reply(b'J');
            return 1;
        }
    }
    if active != original {
        set_state(&mut bar, active);
    }
    let confirmed = (0..20).any(|_| {
        let confirmed = get_state(&mut bar) == active;
        if !confirmed {
            thread::sleep(Duration::from_millis(50));
        }
        confirmed
    });
    if confirmed && reply(b'A') {
        if replacement {
            let explorer = taskbar_owner(&bar);
            let mut hidden = false;
            loop {
                match owner.recv_timeout(Duration::from_secs(1)) {
                    Ok(()) => hidden = true,
                    Err(mpsc::RecvTimeoutError::Timeout) => (),
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
                let Some(mut current) = taskbar() else {
                    break;
                };
                // Explorer may rebuild a taskbar window when displays change.
                // A new shell process or a changed auto-hide setting ends ownership.
                if explorer.is_none()
                    || taskbar_owner(&current) != explorer
                    || get_state(&mut current) != active
                {
                    break;
                }
                if hidden && !crate::taskbar_visibility::update(current.hWnd, true) {
                    break;
                }
            }
        } else {
            let _ = owner.recv_timeout(Duration::from_secs(SECONDS));
        }
    } else {
        reply(b'E');
    }
    let restored = restore(original, active);
    if let Some(path) = path {
        let visibility = restore_visibility();
        return i32::from(!(restored && visibility && clear_recovery(&path)));
    }
    i32::from(!restored)
}
