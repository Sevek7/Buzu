//! Owns Buzu's optional per-user Windows sign-in entry.
use std::{os::windows::ffi::OsStrExt, ptr::null_mut};
use windows_sys::{
    w,
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, ERROR_UNSUPPORTED_TYPE},
        System::Registry::{
            RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
            RRF_RT_REG_SZ,
        },
    },
};

const RUN: *const u16 = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: *const u16 = w!("app.buzu.companion");
const MAX_COMMAND: usize = 260;

pub(crate) fn configure(enabled: Option<bool>) -> Result<bool, String> {
    let exe = std::env::current_exe().map_err(|_| "Windows couldn't locate Buzu.")?;
    let quote = u16::from(b'"');
    let command: Vec<u16> = std::iter::once(quote)
        .chain(exe.as_os_str().encode_wide())
        .chain([quote, 0])
        .collect();
    let mut existing = [0u16; MAX_COMMAND + 1];
    let mut size = std::mem::size_of_val(&existing) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            existing.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let registered = match result {
        ERROR_SUCCESS => existing.get(..size as usize / 2) == Some(command.as_slice()),
        ERROR_FILE_NOT_FOUND | ERROR_UNSUPPORTED_TYPE => false,
        _ => return Err("Windows couldn't read Buzu's startup setting.".into()),
    };
    match enabled {
        Some(true) if !registered => {
            if command.len() > MAX_COMMAND + 1 {
                return Err("Move Buzu to a shorter path before enabling startup.".into());
            }
            let result = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN,
                    NAME,
                    REG_SZ,
                    command.as_ptr().cast(),
                    std::mem::size_of_val(command.as_slice()) as u32,
                )
            };
            if result != ERROR_SUCCESS {
                return Err("Windows couldn't enable Buzu at startup.".into());
            }
            Ok(true)
        }
        Some(false) if registered => {
            let result = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) };
            if !matches!(result, ERROR_SUCCESS | ERROR_FILE_NOT_FOUND) {
                return Err("Windows couldn't disable Buzu at startup.".into());
            }
            Ok(false)
        }
        _ => Ok(registered),
    }
}
