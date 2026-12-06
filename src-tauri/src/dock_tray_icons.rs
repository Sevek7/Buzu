//! Explorer's icon cache supplies artwork. The live UI Automation tree supplies actions.
use crate::{
    dock_icons::{cached_png_data_url, IconCache, ShellIcons},
    dock_tray::TrayItem,
};
use std::{io::Cursor, path::Path, ptr};
use tauri::AppHandle;
use windows_sys::{
    w,
    Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
    },
};

struct Key(HKEY);

impl Key {
    fn open(root: HKEY, name: *const u16) -> Option<Self> {
        let mut key = ptr::null_mut();
        (unsafe { RegOpenKeyExW(root, name, 0, KEY_READ, &mut key) } == 0).then_some(Self(key))
    }

    fn value(&self, name: *const u16, kind: u32, limit: u32) -> Option<Vec<u8>> {
        let mut size = 0;
        unsafe {
            if RegGetValueW(
                self.0,
                ptr::null(),
                name,
                kind,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut size,
            ) != 0
                || size == 0
                || size > limit
            {
                return None;
            }
            let mut bytes = vec![0; size as usize];
            if RegGetValueW(
                self.0,
                ptr::null(),
                name,
                kind,
                ptr::null_mut(),
                bytes.as_mut_ptr().cast(),
                &mut size,
            ) != 0
            {
                return None;
            }
            bytes.truncate(size as usize);
            Some(bytes)
        }
    }

    fn text(&self, name: *const u16) -> Option<String> {
        let bytes = self.value(name, RRF_RT_REG_SZ, 8192)?;
        let units: Vec<_> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .take_while(|unit| *unit != 0)
            .collect();
        String::from_utf16(&units).ok()
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { RegCloseKey(self.0) };
        }
    }
}

fn words(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

fn label(text: &str) -> String {
    let text = text.trim();
    let text = text
        .split_once(':')
        .filter(|(prefix, _)| prefix.trim().eq_ignore_ascii_case("administrator"))
        .map_or(text, |(_, name)| name.trim_start());
    let text = text
        .rsplit_once(' ')
        .filter(|(_, suffix)| {
            let Some(version) = suffix.strip_prefix(['v', 'V']) else {
                return false;
            };
            version.contains('.')
                && version
                    .split('.')
                    .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        })
        .map_or(text, |(name, _)| name);
    let normalized = words(text);
    if text.to_ascii_lowercase().ends_with(".exe") {
        return normalized
            .strip_suffix(" exe")
            .unwrap_or(&normalized)
            .to_owned();
    }
    normalized
}

fn quality(name: &str, tooltip: &str, executable: &str) -> (u8, usize) {
    if name.is_empty() {
        return (0, 0);
    }
    if name == tooltip {
        return (3, name.len());
    }
    if name == executable {
        return (2, name.len());
    }
    if tooltip.len() >= 5
        && name
            .strip_prefix(tooltip)
            .is_some_and(|rest| rest.starts_with(' '))
    {
        return (1, tooltip.len());
    }
    (0, 0)
}

#[derive(Default)]
enum Choice<T> {
    #[default]
    Missing,
    Unique(T),
    Ambiguous,
}

impl<T: PartialEq + Clone> Choice<T> {
    fn add(&mut self, value: &T) {
        match self {
            Self::Missing => *self = Self::Unique(value.clone()),
            Self::Unique(previous) if previous != value => *self = Self::Ambiguous,
            _ => {}
        }
    }
}

#[derive(Default)]
struct Match {
    score: (u8, usize),
    image: Choice<String>,
    executable: Choice<String>,
}

fn snapshot_icon(bytes: &[u8]) -> Option<String> {
    let image = cached_png_data_url(bytes)?;
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut pixels).ok()?;
    let alpha = match frame.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::GrayscaleAlpha => 2,
        _ => return Some(image),
    };
    pixels[..frame.buffer_size()]
        .chunks_exact(alpha)
        .any(|pixel| pixel[alpha - 1] != 0)
        .then_some(image)
}

pub(super) fn assign(app: &AppHandle, items: &mut [TrayItem]) {
    let Some(root) = Key::open(HKEY_CURRENT_USER, w!("Control Panel\\NotifyIconSettings")) else {
        return;
    };
    let names: Vec<_> = items.iter().map(|item| label(&item.name)).collect();
    let mut matched: Vec<_> = names.iter().map(|_| Match::default()).collect();
    for index in 0..512 {
        let mut subkey = [0; 128];
        let mut length = subkey.len() as u32;
        if unsafe {
            RegEnumKeyExW(
                root.0,
                index,
                subkey.as_mut_ptr(),
                &mut length,
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        } != 0
        {
            break;
        }
        let Some(key) = Key::open(root.0, subkey.as_ptr()) else {
            continue;
        };
        let tooltip = key
            .text(w!("InitialTooltip"))
            .map(|text| {
                label(
                    text.lines()
                        .find(|line| !line.trim().is_empty())
                        .unwrap_or_default(),
                )
            })
            .unwrap_or_default();
        let file = key.text(w!("ExecutablePath")).unwrap_or_default();
        let path = Path::new(&file);
        let executable = path
            .file_stem()
            .and_then(|name| name.to_str())
            .map(words)
            .unwrap_or_default();
        let local_exe = path.is_absolute()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));

        let mut image = None;
        for (name, entry) in names.iter().zip(&mut matched) {
            let score = quality(name, &tooltip, &executable);
            if score.0 == 0 || score < entry.score {
                continue;
            }
            let image = image.get_or_insert_with(|| {
                key.value(w!("IconSnapshot"), RRF_RT_REG_BINARY, 64 * 1024)
                    .as_deref()
                    .and_then(snapshot_icon)
            });
            if image.is_none() && !local_exe {
                continue;
            }
            if score > entry.score {
                *entry = Match {
                    score,
                    ..Match::default()
                };
            }
            if let Some(image) = image {
                entry.image.add(image);
            }
            if local_exe {
                entry.executable.add(&file);
            }
        }
    }
    let icons = ShellIcons::enter();
    let cache = IconCache::for_dock(app);
    for (item, entry) in items.iter_mut().zip(matched) {
        item.icon = match (entry.image, entry.executable) {
            (Choice::Unique(image), _) => Some(image),
            (_, Choice::Unique(file)) => (|| {
                let file = crate::computer::exe(Path::new(&file)).ok()?;
                let icons = icons.as_ref()?;
                icons
                    .executable(&file, &cache)
                    .or_else(|| icons.executable_fallback(&file))
            })(),
            _ => None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_live_labels_and_distinguishes_shared_names() {
        assert_eq!(
            quality(
                &words(" Intel® Killer™ Performance Suite "),
                &words("Intel Killer Performance Suite"),
                ""
            ),
            (3, 30)
        );
        assert_eq!(
            quality(
                &words("NVIDIA Settings Driver update available"),
                "nvidia settings",
                ""
            ),
            (1, 15)
        );
        assert_eq!(quality(&words("EverythingElse"), "everything", ""), (0, 0));

        assert_eq!(label("Everything.EXE"), "everything");
        assert_eq!(
            label("Administrator: PowerToys v0.102.3101"),
            label("PowerToys v0.92.1")
        );
        assert_eq!(label("VideoTool vPro"), "videotool vpro");
        assert_eq!(quality("settings", "settings", "settings"), (3, 8));
        let mut icon = Choice::default();
        icon.add(&"same icon");
        icon.add(&"same icon");
        assert!(matches!(icon, Choice::Unique("same icon")));
        icon.add(&"other icon");
        icon.add(&"same icon");
        assert!(matches!(icon, Choice::Ambiguous));
    }

    #[test]
    fn skips_blank_or_unreadable_snapshots() {
        let png = |alpha| {
            let mut image = Vec::new();
            let mut encoder = png::Encoder::new(&mut image, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[200, 80, 20, alpha]).unwrap();
            writer.finish().unwrap();
            image
        };
        assert!(snapshot_icon(&png(255)).is_some());
        assert!(snapshot_icon(&png(0)).is_none());
        assert!(snapshot_icon(b"broken").is_none());
    }
}
