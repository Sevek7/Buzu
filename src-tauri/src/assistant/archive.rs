//! "Extract here": unpacks ZIP, 7z, RAR, TAR and CAB archives into a new
//! folder beside the archive with Windows' own `tar.exe` (libarchive, part of
//! Windows 10 1803 and later). libarchive already refuses absolute paths and
//! "..", and Buzu lists the archive first: links are refused, and the total
//! size and file count are bounded before anything is written.

pub(crate) const ARCHIVES: [&str; 12] = [
    "zip", "7z", "rar", "tar", "tgz", "gz", "tbz", "tbz2", "bz2", "txz", "xz", "cab",
];
const MAX_ENTRIES: usize = 50_000;
const MAX_BYTES: u64 = 20 * 1024 * 1024 * 1024;

pub(crate) fn is_archive(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ARCHIVES.contains(&e.to_ascii_lowercase().as_str()))
}

/// The folder name for an archive: "photos.tar.gz" → "photos".
pub(crate) fn folder_name(file: &str) -> String {
    let mut cut = file.len();
    if let Some(i) = file.rfind('.') {
        if i > 0 && ARCHIVES.contains(&file[i + 1..].to_ascii_lowercase().as_str()) {
            cut = i;
            if cut > 4 && file[..cut].to_ascii_lowercase().ends_with(".tar") {
                cut -= 4;
            }
        }
    }
    let stem = file[..cut].trim().trim_end_matches('.');
    if stem.is_empty() {
        "Extracted".into()
    } else {
        stem.into()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Listing {
    pub entries: usize,
    pub bytes: u64,
}

/// Reads `tar -tv` output: refuses links, totals the sizes.
pub(crate) fn check_listing(text: &str) -> Result<Listing, String> {
    let mut listing = Listing {
        entries: 0,
        bytes: 0,
    };
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let kind = line.chars().next().unwrap_or('-');
        if kind == 'l' || kind == 'h' || line.contains(" link to ") || line.contains(" -> ") {
            return Err("This archive contains links, so Buzu won't extract it".into());
        }
        let size = line
            .split_whitespace()
            .nth(4)
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or("Buzu couldn't read this archive's contents")?;
        listing.entries += 1;
        listing.bytes = listing.bytes.saturating_add(size);
        if listing.entries > MAX_ENTRIES || listing.bytes > MAX_BYTES {
            return Err(
                "This archive is too large to extract here (over 50,000 files or 20 GB)".into(),
            );
        }
    }
    if listing.entries == 0 {
        return Err("This archive is empty or Windows can't read it".into());
    }
    Ok(listing)
}

#[cfg(windows)]
fn tar(args: &[&std::ffi::OsStr]) -> Result<std::process::Output, String> {
    use std::os::windows::process::CommandExt;
    let tool = std::env::var_os("SystemRoot")
        .map(|root| {
            std::path::PathBuf::from(root)
                .join("System32")
                .join("tar.exe")
        })
        .filter(|p| p.is_file())
        .ok_or("This version of Windows can't extract archives")?;
    std::process::Command::new(tool)
        .args(args)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|_| "Windows couldn't start its archive tool".to_string())
}

/// Lists, checks and extracts `archive` into the new folder `into`.
#[cfg(windows)]
pub(crate) fn extract(
    archive: &std::path::Path,
    into: &std::path::Path,
) -> Result<Listing, String> {
    let name = archive
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let listed = tar(&["-tvf".as_ref(), archive.as_os_str()])?;
    if !listed.status.success() {
        return Err(format!(
            "Windows can't open “{name}”. It may be damaged, password-protected or a type Windows doesn't support"
        ));
    }
    let listing = check_listing(&String::from_utf8_lossy(&listed.stdout))?;
    std::fs::create_dir(into).map_err(|_| "Buzu couldn't create the folder to extract into")?;
    let done = tar(&[
        "-xf".as_ref(),
        archive.as_os_str(),
        "-C".as_ref(),
        into.as_os_str(),
    ])?;
    if !done.status.success() {
        return Err(format!(
            "Extracting “{name}” stopped part-way (it may be password-protected or damaged)"
        ));
    }
    Ok(listing)
}
#[cfg(not(windows))]
pub(crate) fn extract(_: &std::path::Path, _: &std::path::Path) -> Result<Listing, String> {
    Err("Extracting is Windows-only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_folder_after_the_archive() {
        assert_eq!(folder_name("photos.zip"), "photos");
        assert_eq!(folder_name("backup.tar.gz"), "backup");
        assert_eq!(folder_name("v1.2 notes.rar"), "v1.2 notes");
        assert_eq!(folder_name(".zip"), ".zip");
    }

    #[test]
    fn listing_refuses_links_and_counts_sizes() {
        let ok = "drwxr-xr-x  0 0      0           0 Jan 01  2024 docs/\n-rw-r--r--  0 0      0        1234 Jan 01  2024 docs/a b.txt\n";
        assert_eq!(
            check_listing(ok).unwrap(),
            Listing {
                entries: 2,
                bytes: 1234
            }
        );
        assert!(check_listing("lrwxrwxrwx  0 0 0 0 Jan 01  2024 x -> /etc\n").is_err());
        assert!(check_listing("hrw-r--r--  0 0 0 0 Jan 01  2024 x link to y\n").is_err());
        assert!(check_listing("").is_err());
        assert!(check_listing("-rw-r--r--  0 0 0 99999999999999 Jan 01  2024 bomb\n").is_err());
        assert!(is_archive(std::path::Path::new("a.RAR")));
        assert!(!is_archive(std::path::Path::new("a.docx")));
    }
}
