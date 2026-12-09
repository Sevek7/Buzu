//! Runs the confirmed quick file commands: one PDF from pictures, smaller
//! picture copies, and archives extracted into new folders. Every result is a
//! new file or folder written beside the originals (never over anything), and
//! each one is recorded so Undo can send it to the Recycle Bin.
use super::files::{Journal, Operation, Plan, Undo};
use std::{fs, path::Path};

const MAX_PDF: u64 = 1024 * 1024 * 1024;

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Writes through a hidden temporary name, so a half-written file never
/// appears under the final name, and never replaces an existing file.
pub(crate) fn write_new(to: &Path, bytes: &[u8]) -> Result<(), String> {
    if to.exists() {
        return Err(format!("“{}” already exists", file_name(to)));
    }
    let temp = to.with_file_name(format!(".buzu-{}-{}", std::process::id(), file_name(to)));
    fs::write(&temp, bytes).map_err(|_| format!("Cannot save “{}”", file_name(to)))?;
    if to.exists() {
        let _ = fs::remove_file(&temp);
        return Err(format!("“{}” already exists", file_name(to)));
    }
    fs::rename(&temp, to).map_err(|_| {
        let _ = fs::remove_file(&temp);
        format!("Cannot save “{}”", file_name(to))
    })
}

#[cfg(windows)]
pub(crate) fn run(plan: &Plan, journal: &mut Journal) -> Result<usize, String> {
    use super::{archive, imaging};
    match plan.operation {
        Operation::ConvertToPdf => {
            let to = &plan.steps.first().ok_or("Nothing to convert")?.to;
            let _com = imaging::Com::enter();
            let factory = imaging::new_factory()?;
            let mut pages = vec![];
            let mut total = 0u64;
            for step in &plan.steps {
                let page = imaging::page(&factory, &step.from)?;
                total += page.jpeg.len() as u64;
                if total > MAX_PDF {
                    return Err("That PDF would be larger than 1 GB. Choose fewer pictures".into());
                }
                pages.push(page);
            }
            write_new(to, &imaging::pdf(&pages))?;
            journal.undo.push(Undo::Created(to.clone()));
            Ok(1)
        }
        Operation::ShrinkImages => {
            let size = plan.shrink.unwrap_or(imaging::Shrink::DEFAULT);
            let _com = imaging::Com::enter();
            let factory = imaging::new_factory()?;
            for step in &plan.steps {
                let (bytes, png) = imaging::shrink(&factory, &step.from, size)?;
                // A picture with transparency is kept as PNG even if planned as JPEG.
                let mut to = step.to.clone();
                let planned_png = to
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("png"));
                if png != planned_png {
                    to.set_extension(if png { "png" } else { "jpg" });
                    let stem = to
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let ext = if png { "png" } else { "jpg" };
                    if to.exists() {
                        to = (2..1000)
                            .map(|n| to.with_file_name(format!("{stem} ({n}).{ext}")))
                            .find(|p| !p.exists())
                            .ok_or("Too many copies already exist")?;
                    }
                }
                write_new(&to, &bytes)?;
                journal.undo.push(Undo::Created(to));
            }
            Ok(plan.steps.len())
        }
        Operation::ExtractArchive => {
            for step in &plan.steps {
                if step.to.exists() {
                    return Err(format!("“{}” already exists", file_name(&step.to)));
                }
                let result = archive::extract(&step.from, &step.to);
                if step.to.exists() {
                    journal.undo.push(Undo::Created(step.to.clone()));
                }
                result?;
            }
            Ok(plan.steps.len())
        }
        _ => Err("This action has no file plan".into()),
    }
}

#[cfg(not(windows))]
pub(crate) fn run(_: &Plan, _: &mut Journal) -> Result<usize, String> {
    Err("This action is Windows-only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_only_new_files() {
        let dir = std::env::temp_dir().join(format!("buzu-convert-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("out.pdf");
        let _ = fs::remove_file(&file);
        write_new(&file, b"one").unwrap();
        assert!(write_new(&file, b"two").is_err());
        assert_eq!(fs::read(&file).unwrap(), b"one");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(dir);
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use crate::assistant::files::{Plan, Step};

    /// A 40×20 24-bit BMP with a red left half and a blue right half.
    fn bmp(path: &Path) {
        let (w, h) = (40u32, 20u32);
        let row = (w * 3).div_ceil(4) * 4;
        let size = 54 + row * h;
        let mut b = vec![];
        b.extend_from_slice(b"BM");
        b.extend_from_slice(&size.to_le_bytes());
        b.extend_from_slice(&[0; 4]);
        b.extend_from_slice(&54u32.to_le_bytes());
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&w.to_le_bytes());
        b.extend_from_slice(&h.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&24u16.to_le_bytes());
        b.extend_from_slice(&[0; 24]);
        for _ in 0..h {
            for x in 0..w {
                b.extend_from_slice(if x < w / 2 {
                    &[0, 0, 255]
                } else {
                    &[255, 0, 0]
                });
            }
            b.extend(std::iter::repeat_n(0, (row - w * 3) as usize));
        }
        fs::write(path, b).unwrap();
    }

    fn plan(operation: Operation, steps: Vec<Step>) -> Plan {
        Plan {
            id: 9,
            operation,
            title: "test".into(),
            steps,
            preview: vec![],
            needs_confirmation: false,
            shrink: Some(crate::assistant::imaging::Shrink::Percent(50)),
        }
    }

    #[test]
    fn makes_a_pdf_smaller_copies_and_extracts_a_zip() {
        let dir = std::env::temp_dir().join(format!("buzu-quick-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let picture = dir.join("a.bmp");
        bmp(&picture);

        let mut journal = Journal::default();
        let pdf = dir.join("a.pdf");
        let steps = vec![Step {
            from: picture.clone(),
            to: pdf.clone(),
        }];
        assert_eq!(
            run(&plan(Operation::ConvertToPdf, steps), &mut journal),
            Ok(1)
        );
        let bytes = fs::read(&pdf).unwrap();
        assert!(bytes.starts_with(b"%PDF-1.4") && bytes.ends_with(b"%%EOF\n"));
        assert!(bytes.windows(10).any(|w| w == b"/Width 40 "));

        let small = dir.join("a (small).jpg");
        let steps = vec![Step {
            from: picture.clone(),
            to: small.clone(),
        }];
        assert_eq!(
            run(&plan(Operation::ShrinkImages, steps), &mut journal),
            Ok(1)
        );
        let jpeg = fs::read(&small).unwrap();
        assert!(jpeg.starts_with(&[0xFF, 0xD8]));
        assert_eq!(journal.undo.len(), 2);

        // A zip made by Windows' own tar, then extracted into a new folder.
        fs::write(dir.join("note.txt"), "hello").unwrap();
        let zip = dir.join("pack.zip");
        let tar = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("System32")
            .join("tar.exe");
        let made = std::process::Command::new(tar)
            .current_dir(&dir)
            .args(["-a", "-cf", "pack.zip", "note.txt"])
            .status()
            .unwrap();
        assert!(made.success());
        let into = dir.join("pack");
        let steps = vec![Step {
            from: zip,
            to: into.clone(),
        }];
        assert_eq!(
            run(&plan(Operation::ExtractArchive, steps), &mut journal),
            Ok(1)
        );
        assert_eq!(fs::read_to_string(into.join("note.txt")).unwrap(), "hello");
        let _ = fs::remove_dir_all(dir);
    }
}
