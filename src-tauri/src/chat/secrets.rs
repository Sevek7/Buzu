// Keys never enter preference snapshots, portable backups, events or error bodies.
use std::{fs, path::Path};
#[cfg(windows)]
pub(crate) fn crypt(input: &[u8], encrypt: bool) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    let blob = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        if encrypt {
            CryptProtectData(
                &blob,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &blob,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return Err("Windows could not protect or unlock the API key".into());
    }
    let bytes =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe { LocalFree(output.pbData as _) };
    Ok(bytes)
}
#[cfg(not(windows))]
pub(crate) fn crypt(_: &[u8], _: bool) -> Result<Vec<u8>, String> {
    Err("Secure API key storage is currently supported on Windows only".into())
}
pub fn exists(root: &Path, id: &str) -> bool {
    root.join(format!("{id}.key")).exists()
}
pub fn save(root: &Path, id: &str, key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.len() > 4096 || key.contains(['\r', '\n']) {
        return Err("Invalid API key".into());
    }
    fs::create_dir_all(root).map_err(|_| "Cannot create key storage")?;
    let path = root.join(format!("{id}.key"));
    if key.is_empty() {
        if path.exists() {
            fs::remove_file(path).map_err(|_| "Cannot delete API key")?;
        }
        return Ok(());
    }
    fs::write(path, crypt(key.as_bytes(), true)?)
        .map_err(|_| "Cannot save protected API key".into())
}
pub fn read(root: &Path, id: &str) -> Result<String, String> {
    let encrypted = fs::read(root.join(format!("{id}.key")))
        .map_err(|_| "Add an API key in AI Models first")?;
    String::from_utf8(crypt(&encrypted, false)?)
        .map_err(|_| "Cannot decode protected API key".into())
}
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn protects_for_current_windows_user() {
        let original = b"buzu-test-secret";
        let encrypted = crypt(original, true).unwrap();
        assert!(!encrypted.windows(original.len()).any(|b| b == original));
        assert_eq!(crypt(&encrypted, false).unwrap(), original);
    }
}
