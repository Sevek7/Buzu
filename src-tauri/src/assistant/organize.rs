//! Folder tidying for the voice assistant: sorting a folder's loose files into
//! category folders, and finding duplicate files to send to the Recycle Bin.
//! Both only plan here; the island confirmation card always runs them, Undo
//! moves sorted files back and removes only the category folders that are
//! still empty, and duplicates are never deleted outright.
use super::files::{self, Journal, Operation, Plan, Step, Undo};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// At most this many files are sorted at once.
const MAX_SORT: usize = 2_000;
/// Files changed this recently may still be downloading or being saved.
const SETTLE: Duration = Duration::from_secs(120);
/// Duplicate search bounds: files looked at, and bytes read to compare them.
const MAX_SCAN_FILES: usize = 20_000;
const MAX_HASH_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_DEPTH: usize = 8;
const PARTIAL_BYTES: usize = 64 * 1024;

pub(crate) const CATEGORIES: [&str; 7] = [
    "Images",
    "Documents",
    "Archives",
    "Installers",
    "Videos",
    "Audio",
    "Other",
];

/// The category folder for a file name, by extension.
pub(crate) fn category(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "heic" | "heif" | "tif" | "tiff"
        | "svg" | "ico" | "avif" | "raw" | "cr2" | "nef" | "arw" | "dng" | "jfif" => "Images",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
        | "txt" | "rtf" | "md" | "csv" | "epub" | "pages" | "key" | "numbers" => "Documents",
        "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "iso" | "cab" => {
            "Archives"
        }
        "exe" | "msi" | "msix" | "msixbundle" | "appx" | "appxbundle" => "Installers",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "flv" | "m4v" | "mpg" | "mpeg" | "3gp" => {
            "Videos"
        }
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "opus" | "mid" | "midi" => "Audio",
        _ => "Other",
    }
}

/// Files a tidy-up leaves alone: hidden names, unfinished downloads, Windows'
/// own folder files and shortcuts.
pub(crate) fn skipped_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with('.')
        || lower.starts_with('~')
        || ["desktop.ini", "thumbs.db"].contains(&lower.as_str())
        || [
            ".crdownload",
            ".part",
            ".partial",
            ".download",
            ".tmp",
            ".opdownload",
            ".!ut",
            ".aria2",
            ".lnk",
            ".url",
        ]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

#[cfg(windows)]
fn hidden(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_REPARSE_POINT
    meta.file_attributes() & (0x2 | 0x4 | 0x400) != 0
}
#[cfg(not(windows))]
fn hidden(_: &fs::Metadata) -> bool {
    false
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}
fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}
pub(crate) fn size_text(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= 1024.0 * MB {
        format!("{:.1} GB", b / (1024.0 * MB))
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{} KB", (bytes.div_ceil(1024)).max(1))
    }
}

/// What a tidy-up found: a plan for the confirmation card, or a plain answer
/// ("Nothing to sort").
pub(crate) enum Outcome {
    Plan(Plan),
    Nothing(String),
}

/// Plans sorting the files directly inside `folder` into category folders.
pub(crate) fn organize(id: u64, folder: &Path, now: SystemTime) -> Result<Outcome, String> {
    let entries = fs::read_dir(folder).map_err(|_| format!("Cannot read “{}”", name_of(folder)))?;
    let mut files = vec![];
    let mut skipped = 0usize;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let recent = meta
            .modified()
            .ok()
            .and_then(|m| now.duration_since(m).ok())
            .is_none_or(|age| age < SETTLE);
        if skipped_name(&name) || hidden(&meta) || recent {
            skipped += 1;
            continue;
        }
        files.push(name);
    }
    if files.is_empty() {
        return Ok(Outcome::Nothing(format!(
            "There are no loose files to sort in {}.",
            name_of(folder)
        )));
    }
    if files.len() > MAX_SORT {
        return Err(format!(
            "That folder has more than {MAX_SORT} loose files. Sort part of it first."
        ));
    }
    files.sort_by(|a, b| files::natural_cmp(a, b));
    let mut groups: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for name in files {
        let index = CATEGORIES
            .iter()
            .position(|c| *c == category(&name))
            .unwrap_or(CATEGORIES.len() - 1);
        groups.entry(index).or_default().push(name);
    }
    let mut steps = vec![];
    let mut preview = vec![];
    for (index, names) in &groups {
        let category = CATEGORIES[*index];
        let into = folder.join(category);
        if into.exists() && !into.is_dir() {
            return Err(format!(
                "A file named “{category}” is in the way of the {category} folder"
            ));
        }
        let mut planned = HashSet::new();
        for name in names {
            let target = free_name(&into, name, &planned);
            planned.insert(target.to_lowercase());
            steps.push(Step {
                from: folder.join(name),
                to: into.join(target),
            });
        }
        let sample: Vec<&str> = names.iter().take(3).map(String::as_str).collect();
        let more = if names.len() > 3 { ", …" } else { "" };
        let new = if into.is_dir() { "" } else { " (new folder)" };
        preview.push(format!(
            "{category}{new}: {} — {}{more}",
            plural(names.len(), "file"),
            sample.join(", ")
        ));
    }
    if skipped > 0 {
        preview.push(format!(
            "Left alone: {} (hidden, shortcuts, still downloading or just changed)",
            plural(skipped, "file")
        ));
    }
    let title = format!(
        "Sort {} in {} into {}",
        plural(steps.len(), "file"),
        name_of(folder),
        plural(groups.len(), "folder")
    );
    Ok(Outcome::Plan(Plan {
        id,
        operation: Operation::OrganizeFolder,
        title,
        steps,
        preview,
        needs_confirmation: true,
        shrink: None,
    }))
}
fn free_name(into: &Path, name: &str, planned: &HashSet<String>) -> String {
    let taken = |c: &str| into.join(c).exists() || planned.contains(&c.to_lowercase());
    if !taken(name) {
        return name.to_string();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (2..10_000)
        .map(|n| format!("{stem} ({n}){ext}"))
        .find(|c| !taken(c))
        .unwrap_or_else(|| format!("{stem} ({}){ext}", std::process::id()))
}

/// Moves files into their category folders. New folders are journaled so Undo
/// can remove them again, but only while they are still empty.
pub(crate) fn run_organize(plan: &Plan, journal: &mut Journal) -> Result<usize, String> {
    let mut done = 0;
    for step in &plan.steps {
        let into = step.to.parent().ok_or("Invalid file path")?;
        if !into.exists() {
            fs::create_dir(into).map_err(|_| format!("Cannot create “{}”", name_of(into)))?;
            journal.undo.push(Undo::Folder(into.to_path_buf()));
        }
        if !step.from.exists() {
            continue; // Moved or deleted since the preview: leave it.
        }
        if step.to.exists() {
            return Err(format!("“{}” already exists", name_of(&step.to)));
        }
        fs::rename(&step.from, &step.to).map_err(|_| {
            format!(
                "Cannot move “{}”. Is it open in another app?",
                name_of(&step.from)
            )
        })?;
        journal.undo.push(Undo::Back(step.clone()));
        done += 1;
    }
    Ok(done)
}

// ---------- Duplicates ----------

/// Lower is a better original: names without "copy" or "(2)", then the
/// oldest, then the shortest path.
fn copy_like(name: &str) -> bool {
    let lower = name.to_lowercase();
    let stem = lower.rsplit_once('.').map(|(s, _)| s).unwrap_or(&lower);
    let numbered = stem.trim_end().ends_with(')')
        && stem
            .rsplit_once('(')
            .is_some_and(|(_, n)| n.trim_end_matches(')').trim().parse::<u32>().is_ok());
    stem.contains(" - copy") || stem.ends_with(" copy") || stem.contains("copy of ") || numbered
}

struct Candidate {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
}

fn walk(
    root: &Path,
    cancelled: &dyn Fn() -> bool,
    found: &mut Vec<Candidate>,
) -> Result<(), String> {
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if cancelled() {
            return Err("STOPPED".into());
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            if hidden(&meta) || skipped_name(&name) {
                continue;
            }
            if kind.is_dir() {
                if depth < MAX_DEPTH {
                    stack.push((entry.path(), depth + 1));
                }
            } else if meta.len() > 0 {
                found.push(Candidate {
                    path: entry.path(),
                    size: meta.len(),
                    modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                });
                if found.len() > MAX_SCAN_FILES {
                    return Err(format!(
                        "That folder has more than {MAX_SCAN_FILES} files. Choose a smaller folder."
                    ));
                }
            }
        }
    }
    Ok(())
}

fn digest(path: &Path, limit: Option<usize>, cancelled: &dyn Fn() -> bool) -> Option<[u8; 32]> {
    let mut file = fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];
    let mut read_total = 0usize;
    loop {
        if cancelled() {
            return None;
        }
        let want = limit.map_or(buffer.len(), |l| buffer.len().min(l - read_total));
        if want == 0 {
            break;
        }
        let n = file.read(&mut buffer[..want]).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        read_total += n;
    }
    Some(hasher.finalize().into())
}

/// Groups of identical files under `root` (same size, then same SHA-256), each
/// sorted with the copy to keep first.
pub(crate) fn duplicate_groups(
    root: &Path,
    cancelled: &dyn Fn() -> bool,
) -> Result<(usize, Vec<Vec<PathBuf>>), String> {
    let mut found = vec![];
    walk(root, cancelled, &mut found)?;
    let scanned = found.len();
    let mut by_size: HashMap<u64, Vec<Candidate>> = HashMap::new();
    for c in found {
        by_size.entry(c.size).or_default().push(c);
    }
    let mut budget = MAX_HASH_BYTES;
    let mut groups = vec![];
    let mut sizes: Vec<u64> = by_size
        .iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(s, _)| *s)
        .collect();
    // Biggest first: those free the most space if the budget runs out.
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    for size in sizes {
        let same_size = by_size.remove(&size).unwrap_or_default();
        // A quick look at the start first, then the whole file.
        let mut by_start: HashMap<[u8; 32], Vec<Candidate>> = HashMap::new();
        for c in same_size {
            let Some(d) = digest(&c.path, Some(PARTIAL_BYTES), cancelled) else {
                if cancelled() {
                    return Err("STOPPED".into());
                }
                continue;
            };
            by_start.entry(d).or_default().push(c);
        }
        for (_, start_group) in by_start.into_iter().filter(|(_, v)| v.len() > 1) {
            let mut by_full: HashMap<[u8; 32], Vec<Candidate>> = HashMap::new();
            for c in start_group {
                if size > PARTIAL_BYTES as u64 {
                    if budget < size {
                        // Out of reading budget: report what was found so far.
                        return Ok((scanned, groups));
                    }
                    budget -= size;
                }
                let full = if size <= PARTIAL_BYTES as u64 {
                    digest(&c.path, Some(PARTIAL_BYTES), cancelled)
                } else {
                    digest(&c.path, None, cancelled)
                };
                let Some(d) = full else {
                    if cancelled() {
                        return Err("STOPPED".into());
                    }
                    continue;
                };
                by_full.entry(d).or_default().push(c);
            }
            for (_, mut same) in by_full.into_iter().filter(|(_, v)| v.len() > 1) {
                same.sort_by(|a, b| {
                    copy_like(&name_of(&a.path))
                        .cmp(&copy_like(&name_of(&b.path)))
                        .then(a.modified.cmp(&b.modified))
                        .then(a.path.as_os_str().len().cmp(&b.path.as_os_str().len()))
                        .then_with(|| files::natural_cmp(&name_of(&a.path), &name_of(&b.path)))
                });
                groups.push(same.into_iter().map(|c| c.path).collect());
            }
        }
    }
    Ok((scanned, groups))
}

/// Plans recycling every duplicate but the one to keep in each group.
pub(crate) fn duplicates(
    id: u64,
    root: &Path,
    cancelled: &dyn Fn() -> bool,
) -> Result<Outcome, String> {
    let (scanned, groups) = duplicate_groups(root, cancelled)?;
    if groups.is_empty() {
        return Ok(Outcome::Nothing(format!(
            "No duplicate files in {} ({} checked).",
            name_of(root),
            plural(scanned, "file")
        )));
    }
    let mut steps = vec![];
    let mut preview = vec![];
    let mut bytes = 0u64;
    for group in &groups {
        let keep = &group[0];
        for extra in &group[1..] {
            bytes += fs::metadata(extra).map(|m| m.len()).unwrap_or(0);
            steps.push(Step {
                from: extra.clone(),
                to: keep.clone(),
            });
        }
    }
    let relative = |p: &Path| {
        p.strip_prefix(root)
            .map(|r| r.display().to_string())
            .unwrap_or_else(|_| p.display().to_string())
    };
    for step in steps.iter().take(50) {
        preview.push(format!(
            "{} (same as {})",
            relative(&step.from),
            relative(&step.to)
        ));
    }
    let title = format!(
        "Move {} to the Recycle Bin ({} freed, keeping one of each)",
        plural(steps.len(), "duplicate file"),
        size_text(bytes)
    );
    Ok(Outcome::Plan(Plan {
        id,
        operation: Operation::FindDuplicates,
        title,
        steps,
        preview,
        needs_confirmation: true,
        shrink: None,
    }))
}

/// Recycles the confirmed duplicates, checking first that each one and the copy
/// being kept are still there and still the same size.
pub(crate) fn run_duplicates(
    plan: &Plan,
    recycle: impl Fn(&[PathBuf]) -> Result<(), String>,
) -> Result<usize, String> {
    let size = |p: &Path| {
        fs::metadata(p)
            .ok()
            .filter(|m| m.is_file())
            .map(|m| m.len())
    };
    let paths: Vec<PathBuf> = plan
        .steps
        .iter()
        .filter(|s| size(&s.from).is_some() && size(&s.from) == size(&s.to))
        .map(|s| s.from.clone())
        .collect();
    if paths.is_empty() {
        return Err("Those files changed since the list was made. Ask again.".into());
    }
    recycle(&paths)?;
    Ok(paths.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("buzu-organize-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn later() -> SystemTime {
        SystemTime::now() + Duration::from_secs(3600)
    }

    #[test]
    fn categories_and_skips() {
        assert_eq!(category("Photo.JPG"), "Images");
        assert_eq!(category("report.docx"), "Documents");
        assert_eq!(category("setup.msi"), "Installers");
        assert_eq!(category("pack.tar.gz"), "Archives");
        assert_eq!(category("clip.mkv"), "Videos");
        assert_eq!(category("song.flac"), "Audio");
        assert_eq!(category("README"), "Other");
        assert_eq!(category("data.bin"), "Other");
        for name in [
            "movie.mp4.crdownload",
            "big.part",
            ".hidden",
            "desktop.ini",
            "~$draft.docx",
            "App.lnk",
        ] {
            assert!(skipped_name(name), "{name}");
        }
        assert!(!skipped_name("notes.txt"));
        assert!(copy_like("photo - Copy.jpg") && copy_like("photo (2).jpg"));
        assert!(copy_like("Copy of report.pdf") && !copy_like("photo.jpg"));
        assert!(!copy_like("Meeting (draft).docx"));
        assert_eq!(size_text(1536 * 1024), "1.5 MB");
    }

    #[test]
    fn sorts_loose_files_and_undo_moves_them_back() {
        let dir = temp("sort");
        for name in [
            "a.jpg",
            "b.pdf",
            "c.zip",
            "setup.exe",
            "odd.xyz",
            "x.crdownload",
        ] {
            fs::write(dir.join(name), name).unwrap();
        }
        fs::create_dir(dir.join("Images")).unwrap();
        fs::write(dir.join("Images").join("a.jpg"), "older").unwrap();
        fs::create_dir(dir.join("Projects")).unwrap();
        // Just-modified files are left alone.
        let Outcome::Nothing(_) = organize(1, &dir, SystemTime::now()).unwrap() else {
            panic!("fresh files must be skipped");
        };
        let Outcome::Plan(plan) = organize(1, &dir, later()).unwrap() else {
            panic!("expected a plan");
        };
        assert_eq!(plan.steps.len(), 5);
        assert!(plan.needs_confirmation);
        assert!(plan.preview[0].starts_with("Images: 1 file"));
        assert!(plan
            .preview
            .iter()
            .any(|l| l.starts_with("Documents (new folder)")));
        assert!(plan
            .preview
            .last()
            .unwrap()
            .starts_with("Left alone: 1 file"));
        assert_eq!(plan.steps[0].to, dir.join("Images").join("a (2).jpg"));

        let mut journal = Journal::default();
        assert_eq!(run_organize(&plan, &mut journal), Ok(5));
        assert!(dir.join("Installers").join("setup.exe").is_file());
        assert!(dir.join("Other").join("odd.xyz").is_file());
        assert!(dir.join("x.crdownload").is_file());
        // The user saves something new into Documents before undoing.
        fs::write(dir.join("Documents").join("new.txt"), "keep").unwrap();
        assert_eq!(files::undo(&journal, |_| Ok(())), Ok(5));
        for name in ["a.jpg", "b.pdf", "c.zip", "setup.exe", "odd.xyz"] {
            assert!(dir.join(name).is_file(), "{name}");
        }
        assert!(dir.join("Images").join("a.jpg").is_file());
        assert!(dir.join("Documents").join("new.txt").is_file());
        assert!(!dir.join("Archives").exists() && !dir.join("Other").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn finds_duplicates_and_keeps_the_original_looking_copy() {
        let dir = temp("dups");
        fs::create_dir(dir.join("sub")).unwrap();
        fs::write(dir.join("photo.jpg"), "same bytes").unwrap();
        fs::write(dir.join("photo - Copy.jpg"), "same bytes").unwrap();
        fs::write(dir.join("sub").join("photo (2).jpg"), "same bytes").unwrap();
        fs::write(dir.join("other.jpg"), "different!").unwrap(); // same size, other bytes
        fs::write(dir.join("empty1.txt"), "").unwrap();
        fs::write(dir.join("empty2.txt"), "").unwrap();
        let never = || false;
        let Outcome::Plan(plan) = duplicates(4, &dir, &never).unwrap() else {
            panic!("expected duplicates");
        };
        assert_eq!(plan.steps.len(), 2);
        assert!(plan.steps.iter().all(|s| s.to == dir.join("photo.jpg")));
        assert!(plan.title.contains("2 duplicate files"));
        let recycled = std::cell::RefCell::new(vec![]);
        // One duplicate changes before confirmation: it is kept.
        fs::write(dir.join("photo - Copy.jpg"), "now longer bytes").unwrap();
        assert_eq!(
            run_duplicates(&plan, |p| {
                recycled.borrow_mut().extend_from_slice(p);
                Ok(())
            }),
            Ok(1)
        );
        assert_eq!(
            *recycled.borrow(),
            vec![dir.join("sub").join("photo (2).jpg")]
        );
        let stop = || true;
        assert_eq!(duplicates(5, &dir, &stop).err().as_deref(), Some("STOPPED"));
        fs::remove_dir_all(&dir).unwrap();
        let clean = temp("nodups");
        fs::write(clean.join("one.txt"), "1").unwrap();
        let Outcome::Nothing(text) = duplicates(6, &clean, &never).unwrap() else {
            panic!("no duplicates expected");
        };
        assert!(text.contains("1 file checked"));
        fs::remove_dir_all(clean).unwrap();
    }
}
