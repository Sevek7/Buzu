//! Clipboard history: text, pictures and copied files, kept on this PC only and
//! encrypted for the Windows user (DPAPI). On by default with a first-use
//! notice; a limit (10–200 items) and an expiry (1–30 days), pause and clear.
//! Nothing is recorded under Privacy Shield, from apps on the "Never look at"
//! list (password managers by default), or when the copying app asks Windows
//! to keep it out of clipboard history/monitors. A message-only window listens
//! for Windows' clipboard-change message; nothing polls. Opened from the
//! taskbar button, its shortcut or by voice ("show my clipboard", "paste the
//! second one"). Settings live in `clipboard.json`, items under `clipboard/`.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Mutex,
    },
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

const MAX_FILE: u64 = 4 * 1024;
const MAX_INDEX: u64 = 96 * 1024 * 1024;
pub(crate) const SHORTCUT: &str = "Win+Alt+V";
pub(crate) const SHORTCUTS: [&str; 4] =
    ["Win+Alt+V", "Ctrl+Alt+V", "Alt+Shift+V", "Ctrl+Shift+Space"];
const HOTKEY_A: u32 = 9;
const HOTKEY_B: u32 = 10;
/// Longer text is left out rather than kept cut short.
const MAX_TEXT: usize = 200_000;
const MAX_FILES: usize = 200;
const MAX_PIXELS: u64 = 40_000_000;
const THUMB_W: u32 = 240;
const THUMB_H: u32 = 120;
const PREVIEW: usize = 400;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Config {
    pub enabled: bool,
    pub paused: bool,
    pub limit: u32,
    pub days: u32,
    pub shortcut_enabled: bool,
    pub shortcut: String,
    pub notice_seen: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            paused: false,
            limit: 50,
            days: 7,
            shortcut_enabled: true,
            shortcut: SHORTCUT.into(),
            notice_seen: false,
        }
    }
}
impl Config {
    pub(crate) fn validated(self) -> Result<Self, String> {
        if !(10..=200).contains(&self.limit) || !(1..=30).contains(&self.days) {
            return Err("Keep 10 to 200 items for 1 to 30 days".into());
        }
        if !SHORTCUTS.contains(&self.shortcut.as_str()) {
            return Err("Choose one of the listed shortcuts".into());
        }
        Ok(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    Text,
    Image,
    Files,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Entry {
    pub id: u64,
    /// Unix milliseconds of the last copy.
    pub at: u64,
    pub kind: Kind,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    /// Small PNG preview, base64.
    #[serde(default)]
    pub thumb: String,
    pub hash: String,
    /// The program that copied it.
    #[serde(default)]
    pub app: String,
}

/// What was read from the clipboard.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Captured {
    Text(String),
    Files(Vec<String>),
    Image {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}
impl Captured {
    fn hash(&self) -> String {
        let mut h = Sha256::new();
        match self {
            Captured::Text(t) => {
                h.update(b"t");
                h.update(t.as_bytes());
            }
            Captured::Files(f) => {
                h.update(b"f");
                for p in f {
                    h.update(p.to_lowercase().as_bytes());
                    h.update([0]);
                }
            }
            Captured::Image {
                width,
                height,
                rgba,
            } => {
                h.update(b"i");
                h.update(width.to_le_bytes());
                h.update(height.to_le_bytes());
                h.update(rgba);
            }
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
    /// Empty or oversized content is not kept.
    pub(crate) fn keepable(&self) -> bool {
        match self {
            Captured::Text(t) => !t.trim().is_empty() && t.chars().count() <= MAX_TEXT,
            Captured::Files(f) => !f.is_empty() && f.len() <= MAX_FILES,
            Captured::Image {
                width,
                height,
                rgba,
            } => {
                *width > 0
                    && *height > 0
                    && u64::from(*width) * u64::from(*height) <= MAX_PIXELS
                    && rgba.len() as u64 == u64::from(*width) * u64::from(*height) * 4
            }
        }
    }
}

/// The ordered list, newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct History {
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub next: u64,
}
impl History {
    /// Adds an entry (or moves an identical one to the top). Returns the ids
    /// that fell off the end.
    pub(crate) fn add(&mut self, mut entry: Entry, limit: usize) -> Vec<u64> {
        let mut removed = vec![];
        if let Some(i) = self.entries.iter().position(|e| e.hash == entry.hash) {
            let mut old = self.entries.remove(i);
            old.at = entry.at;
            if !entry.app.is_empty() {
                old.app = std::mem::take(&mut entry.app);
            }
            self.entries.insert(0, old);
        } else {
            self.next += 1;
            entry.id = self.next;
            self.entries.insert(0, entry);
        }
        while self.entries.len() > limit {
            removed.extend(self.entries.pop().map(|e| e.id));
        }
        removed
    }
    /// Drops entries older than `days` and beyond `limit`.
    pub(crate) fn prune(&mut self, now: u64, days: u32, limit: usize) -> Vec<u64> {
        let oldest = now.saturating_sub(u64::from(days) * 86_400_000);
        let mut removed = vec![];
        let mut kept = Vec::with_capacity(self.entries.len());
        for (i, e) in std::mem::take(&mut self.entries).into_iter().enumerate() {
            if e.at < oldest || i >= limit {
                removed.push(e.id);
            } else {
                kept.push(e);
            }
        }
        self.entries = kept;
        removed
    }
    pub(crate) fn touch(&mut self, id: u64, now: u64) {
        if let Some(i) = self.entries.iter().position(|e| e.id == id) {
            let mut e = self.entries.remove(i);
            e.at = now;
            self.entries.insert(0, e);
        }
    }
    pub(crate) fn remove(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        before != self.entries.len()
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Box-downscales RGBA to fit `max_w`×`max_h` (never upscales).
pub(crate) fn shrink(
    width: u32,
    height: u32,
    rgba: &[u8],
    max_w: u32,
    max_h: u32,
) -> (u32, u32, Vec<u8>) {
    let scale = (f64::from(max_w) / f64::from(width))
        .min(f64::from(max_h) / f64::from(height))
        .min(1.0);
    let w = ((f64::from(width) * scale).round() as u32).max(1);
    let h = ((f64::from(height) * scale).round() as u32).max(1);
    if w == width && h == height {
        return (w, h, rgba.to_vec());
    }
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let y0 = (u64::from(y) * u64::from(height) / u64::from(h)) as u32;
        let y1 = ((u64::from(y + 1) * u64::from(height) / u64::from(h)) as u32).max(y0 + 1);
        for x in 0..w {
            let x0 = (u64::from(x) * u64::from(width) / u64::from(w)) as u32;
            let x1 = ((u64::from(x + 1) * u64::from(width) / u64::from(w)) as u32).max(x0 + 1);
            let mut sum = [0u64; 4];
            let mut n = 0u64;
            for sy in y0..y1.min(height) {
                for sx in x0..x1.min(width) {
                    let i = ((sy * width + sx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += u64::from(rgba[i + c]);
                    }
                    n += 1;
                }
            }
            let o = ((y * w + x) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (sum[c] / n.max(1)) as u8;
            }
        }
    }
    (w, h, out)
}

pub(crate) fn png_encode(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder
            .write_header()
            .map_err(|_| "Cannot save the picture")?;
        writer
            .write_image_data(rgba)
            .map_err(|_| "Cannot save the picture")?;
    }
    Ok(bytes)
}

pub(crate) fn png_decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder
        .read_info()
        .map_err(|_| "The saved picture is damaged")?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|_| "The saved picture is damaged")?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err("The saved picture is damaged".into());
    }
    buffer.truncate(info.buffer_size());
    Ok((info.width, info.height, buffer))
}

/// Reads a CF_DIB (BITMAPINFO + pixels) with 24 or 32 bits per pixel.
pub(crate) fn dib_to_rgba(dib: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let u32_at = |i: usize| {
        dib.get(i..i + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let header = u32_at(0)? as usize;
    let width = u32_at(4)? as i32;
    let height = u32_at(8)? as i32;
    let bits = u16::from_le_bytes([*dib.get(14)?, *dib.get(15)?]);
    let compression = u32_at(16)?;
    let colors = u32_at(32).unwrap_or(0) as usize;
    if header < 40 || width <= 0 || height == 0 || !matches!(bits, 24 | 32) {
        return None;
    }
    // BI_RGB, or BI_BITFIELDS with the usual BGRA masks.
    if compression != 0 && compression != 3 {
        return None;
    }
    let (w, h) = (width as u32, height.unsigned_abs());
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    let masks = if compression == 3 && header == 40 {
        12
    } else {
        0
    };
    let offset = header + masks + colors * 4;
    let bpp = (bits / 8) as usize;
    let stride = (w as usize * bits as usize).div_ceil(32) * 4;
    if dib.len() < offset + stride * h as usize {
        return None;
    }
    let mut out = vec![0u8; w as usize * h as usize * 4];
    let mut any_alpha = false;
    for y in 0..h as usize {
        let row = if height > 0 { h as usize - 1 - y } else { y };
        let src = &dib[offset + row * stride..];
        for x in 0..w as usize {
            let p = &src[x * bpp..];
            let o = (y * w as usize + x) * 4;
            out[o] = p[2];
            out[o + 1] = p[1];
            out[o + 2] = p[0];
            out[o + 3] = if bpp == 4 { p[3] } else { 255 };
            any_alpha |= bpp == 4 && p[3] != 0;
        }
    }
    // Many apps leave the alpha byte at zero: that means opaque.
    if bpp == 4 && !any_alpha {
        out.as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|p| p[3] = 255);
    }
    Some((w, h, out))
}

/// A bottom-up 32-bit CF_DIB for writing a picture back.
pub(crate) fn rgba_to_dib(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut dib = Vec::with_capacity(40 + rgba.len());
    dib.extend(40u32.to_le_bytes());
    dib.extend((width as i32).to_le_bytes());
    dib.extend((height as i32).to_le_bytes());
    dib.extend(1u16.to_le_bytes());
    dib.extend(32u16.to_le_bytes());
    dib.extend(0u32.to_le_bytes());
    dib.extend((rgba.len() as u32).to_le_bytes());
    dib.extend([0u8; 16]);
    for y in (0..height as usize).rev() {
        for p in rgba[y * width as usize * 4..(y + 1) * width as usize * 4]
            .as_chunks::<4>()
            .0
        {
            dib.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    dib
}

/// Which item a spoken "paste the second one" means (1 = the latest copy).
pub(crate) fn ordinal(words: &[&str]) -> Option<usize> {
    const FILLER: [&str; 16] = [
        "the",
        "one",
        "item",
        "number",
        "clipboard",
        "from",
        "my",
        "history",
        "entry",
        "thing",
        "please",
        "no",
        "#",
        "in",
        "copy",
        "copied",
    ];
    let rest: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| !FILLER.contains(w))
        .collect();
    match rest.as_slice() {
        // "number one" (the filler list includes "one", as in "the second one").
        [] if words.contains(&"one") && words.contains(&"number") => Some(1),
        [] => None,
        [w] => match *w {
            "1" | "1st" | "first" | "last" | "latest" | "newest" | "recent" => Some(1),
            "2" | "2nd" | "second" | "previous" => Some(2),
            "3" | "3rd" | "third" => Some(3),
            "4" | "4th" | "fourth" => Some(4),
            "5" | "5th" | "fifth" => Some(5),
            "6" | "6th" | "sixth" => Some(6),
            "7" | "7th" | "seventh" => Some(7),
            "8" | "8th" | "eighth" => Some(8),
            "9" | "9th" | "ninth" => Some(9),
            "10" | "10th" | "tenth" => Some(10),
            w => w.parse::<usize>().ok().filter(|n| (1..=200).contains(n)),
        },
        ["most", "recent"] => Some(1),
        _ => None,
    }
}

fn name_of(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct View {
    id: u64,
    at: u64,
    kind: Kind,
    preview: String,
    files: Vec<String>,
    count: usize,
    width: u32,
    height: u32,
    thumb: String,
    app: String,
}
impl From<&Entry> for View {
    fn from(e: &Entry) -> Self {
        Self {
            id: e.id,
            at: e.at,
            kind: e.kind,
            preview: e.text.chars().take(PREVIEW).collect(),
            files: e.files.iter().take(6).map(|p| name_of(p)).collect(),
            count: e.files.len(),
            width: e.width,
            height: e.height,
            thumb: if e.thumb.is_empty() {
                String::new()
            } else {
                format!("data:image/png;base64,{}", e.thumb)
            },
            app: e.app.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    config: Config,
    shortcuts: [&'static str; 4],
    items: Vec<View>,
    private: bool,
    listening: bool,
    /// Where a click pastes, when Buzu was opened from another app.
    paste_target: Option<String>,
    error: Option<String>,
}

pub(crate) struct Service {
    file: PathBuf,
    root: PathBuf,
    config: Mutex<Config>,
    history: Mutex<History>,
    problem: Mutex<Option<String>>,
    /// The listener window (as isize) while it runs.
    worker: Mutex<Option<isize>>,
    listening: AtomicBool,
    /// The clipboard sequence number of Buzu's own last write.
    own_seq: AtomicU32,
    key: Mutex<Option<(u32, String)>>,
    /// The app in front when the history was opened by shortcut or taskbar.
    return_to: Mutex<Option<crate::dictation::Target>>,
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::create_dir_all(path.parent().ok_or("Invalid path")?)
        .map_err(|_| "Cannot create the clipboard folder")?;
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, bytes).map_err(|_| "Cannot save the clipboard history")?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&temporary, path).map_err(|_| "Cannot save the clipboard history".into())
}

impl Service {
    pub(crate) fn new(config_root: PathBuf, data_root: PathBuf) -> Self {
        let file = config_root.join("clipboard.json");
        let root = data_root.join("clipboard");
        let (config, mut problem) = match std::fs::metadata(&file) {
            Err(_) => (Config::default(), None),
            Ok(m) if m.len() > MAX_FILE => (
                Config::default(),
                Some("Clipboard history settings were damaged and were reset".to_string()),
            ),
            Ok(_) => match std::fs::read(&file)
                .ok()
                .and_then(|b| serde_json::from_slice::<Config>(&b).ok())
                .and_then(|c| c.validated().ok())
            {
                Some(c) => (c, None),
                None => (
                    Config::default(),
                    Some("Clipboard history settings were damaged and were reset".into()),
                ),
            },
        };
        let index = root.join("index.bin");
        let history = match std::fs::metadata(&index) {
            Err(_) => History::default(),
            Ok(m) if m.len() > MAX_INDEX => History::default(),
            Ok(_) => match std::fs::read(&index)
                .ok()
                .and_then(|b| crate::chat::secrets::crypt(&b, false).ok())
                .and_then(|b| serde_json::from_slice::<History>(&b).ok())
            {
                Some(h) => h,
                None => {
                    problem.get_or_insert_with(|| {
                        "The saved clipboard history couldn't be unlocked, so it started fresh"
                            .into()
                    });
                    History::default()
                }
            },
        };
        let service = Self {
            file,
            root,
            config: Mutex::new(config),
            history: Mutex::new(history),
            problem: Mutex::new(problem),
            worker: Mutex::new(None),
            listening: AtomicBool::new(false),
            own_seq: AtomicU32::new(0),
            key: Mutex::new(None),
            return_to: Mutex::new(None),
        };
        service.prune();
        service.sweep();
        service
    }
    pub(crate) fn config(&self) -> Config {
        self.config.lock().unwrap().clone()
    }
    fn image_path(&self, id: u64) -> PathBuf {
        self.root.join(format!("img-{id}.bin"))
    }
    fn save(&self, history: &History) -> Result<(), String> {
        let json = serde_json::to_vec(history).map_err(|_| "Cannot save the clipboard history")?;
        write_bytes(
            &self.root.join("index.bin"),
            &crate::chat::secrets::crypt(&json, true)?,
        )
    }
    fn forget(&self, ids: &[u64]) {
        for id in ids {
            let _ = std::fs::remove_file(self.image_path(*id));
        }
    }
    /// Expired items are removed when Buzu starts, on each copy and each look.
    fn prune(&self) {
        let config = self.config();
        let mut history = self.history.lock().unwrap();
        let removed = history.prune(now_ms(), config.days, config.limit as usize);
        if !removed.is_empty() {
            let _ = self.save(&history);
            drop(history);
            self.forget(&removed);
        }
    }
    /// Removes picture files no entry points to (an interrupted save).
    fn sweep(&self) {
        let keep: std::collections::HashSet<String> = self
            .history
            .lock()
            .unwrap()
            .entries
            .iter()
            .map(|e| format!("img-{}.bin", e.id))
            .collect();
        if let Ok(dir) = std::fs::read_dir(&self.root) {
            for item in dir.flatten() {
                let name = item.file_name().to_string_lossy().into_owned();
                if (name.starts_with("img-") && !keep.contains(&name)) || name.ends_with(".tmp") {
                    let _ = std::fs::remove_file(item.path());
                }
            }
        }
    }
    fn clear(&self) -> Result<(), String> {
        let mut history = self.history.lock().unwrap();
        let ids: Vec<u64> = history.entries.iter().map(|e| e.id).collect();
        history.entries.clear();
        self.save(&history)?;
        drop(history);
        self.forget(&ids);
        Ok(())
    }
    fn store(&self, captured: Captured, app: String) -> Result<bool, String> {
        if !captured.keepable() {
            return Ok(false);
        }
        let hash = captured.hash();
        let mut entry = Entry {
            id: 0,
            at: now_ms(),
            kind: Kind::Text,
            text: String::new(),
            files: vec![],
            width: 0,
            height: 0,
            thumb: String::new(),
            hash,
            app,
        };
        let mut picture = None;
        match captured {
            Captured::Text(text) => entry.text = text,
            Captured::Files(files) => {
                entry.kind = Kind::Files;
                entry.text = files
                    .iter()
                    .map(|p| name_of(p))
                    .collect::<Vec<_>>()
                    .join(", ");
                entry.files = files;
            }
            Captured::Image {
                width,
                height,
                rgba,
            } => {
                use base64::Engine;
                entry.kind = Kind::Image;
                entry.width = width;
                entry.height = height;
                let (tw, th, small) = shrink(width, height, &rgba, THUMB_W, THUMB_H);
                entry.thumb =
                    base64::engine::general_purpose::STANDARD.encode(png_encode(tw, th, &small)?);
                picture = Some(png_encode(width, height, &rgba)?);
            }
        }
        let config = self.config();
        let mut history = self.history.lock().unwrap();
        let known = history.entries.iter().any(|e| e.hash == entry.hash);
        let mut removed = history.add(entry, config.limit as usize);
        removed.extend(history.prune(now_ms(), config.days, config.limit as usize));
        if let (Some(png), false) = (picture, known) {
            let id = history.entries[0].id;
            write_bytes(
                &self.image_path(id),
                &crate::chat::secrets::crypt(&png, true)?,
            )?;
        }
        self.save(&history)?;
        drop(history);
        self.forget(&removed);
        Ok(true)
    }
}

fn private(app: &AppHandle) -> bool {
    crate::snapshot(app).settings.companion.privacy
}

fn state(app: &AppHandle) -> State {
    let s = app.state::<Service>();
    s.prune();
    let private = private(app);
    let config = s.config();
    let items = if private || !config.enabled {
        vec![]
    } else {
        s.history
            .lock()
            .unwrap()
            .entries
            .iter()
            .map(View::from)
            .collect()
    };
    let paste_target = s
        .return_to
        .lock()
        .unwrap()
        .as_ref()
        .map(|t| t.app.trim_end_matches(".exe").to_string());
    let error = s.problem.lock().unwrap().clone();
    State {
        paste_target,
        config,
        shortcuts: SHORTCUTS,
        items,
        private,
        listening: s.listening.load(Ordering::SeqCst),
        error,
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit("clipboard-changed", ());
}

/// Called by the listener for every clipboard change.
fn copied(app: &AppHandle) {
    let s = app.state::<Service>();
    let config = s.config();
    if !config.enabled || config.paused || private(app) {
        return;
    }
    if platform::sequence() == s.own_seq.load(Ordering::SeqCst) {
        return;
    }
    let deny = app.state::<crate::wake::Service>().config();
    let Some((captured, source)) = platform::read(|process, title| deny.denies(process, title))
    else {
        return;
    };
    match s.store(captured, source) {
        Ok(true) => {
            changed(app);
            if !config.notice_seen {
                let mut next = s.config();
                next.notice_seen = true;
                if crate::chat::write_local(&s.file, &next).is_ok() {
                    *s.config.lock().unwrap() = next;
                    let _ = app.emit_to("companion", "clipboard-first", ());
                }
            }
        }
        Ok(false) => {}
        Err(error) => crate::problem_report::warn("clipboard", error),
    }
}

/// Starts or stops the listener and the shortcut to match the settings.
pub(crate) fn sync(app: &AppHandle) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    let config = s.config();
    let mut worker = s.worker.lock().unwrap();
    if config.enabled && worker.is_none() {
        let handle = app.clone();
        let (ready, started) = std::sync::mpsc::channel();
        std::thread::spawn(move || platform::run(handle, ready));
        if let Ok(Some(hwnd)) = started.recv_timeout(std::time::Duration::from_secs(2)) {
            *worker = Some(hwnd);
            s.listening.store(true, Ordering::SeqCst);
        } else {
            crate::problem_report::warn("clipboard", "the clipboard listener didn't start");
        }
    } else if !config.enabled {
        if let Some(hwnd) = worker.take() {
            platform::stop(hwnd);
        }
        s.listening.store(false, Ordering::SeqCst);
    }
    drop(worker);
    if let Err(error) = set_hotkey(app, &config) {
        *s.problem.lock().unwrap() = Some(error);
    }
}

pub(crate) fn shutdown(app: &AppHandle) {
    if let Some(s) = app.try_state::<Service>() {
        if let Some(hwnd) = s.worker.lock().unwrap().take() {
            platform::stop(hwnd);
        }
        s.listening.store(false, Ordering::SeqCst);
    }
}

fn set_hotkey(app: &AppHandle, config: &Config) -> Result<(), String> {
    #[cfg(windows)]
    {
        let window = app
            .get_webview_window("companion")
            .ok_or("Buzu window is unavailable")?;
        let s = app.state::<Service>();
        let mut key = s.key.lock().unwrap();
        let wanted = config.enabled && config.shortcut_enabled;
        if !wanted {
            if let Some((old, _)) = key.take() {
                crate::windows_lifecycle::unregister_shortcut(&window, old);
            }
            return Ok(());
        }
        if key
            .as_ref()
            .is_some_and(|(_, chord)| chord == &config.shortcut)
        {
            return Ok(());
        }
        let same = |chord: &str| {
            crate::island::parse_shortcut(chord) == crate::island::parse_shortcut(&config.shortcut)
        };
        if same(&crate::snapshot(app).settings.island.shortcut) {
            return Err(
                "The clipboard shortcut is the same as Open island. Choose another.".into(),
            );
        }
        if crate::speech::conflicts(app, &config.shortcut) {
            return Err(
                "The clipboard shortcut is assigned to voice input. Choose another.".into(),
            );
        }
        let next = if key.as_ref().is_some_and(|(id, _)| *id == HOTKEY_A) {
            HOTKEY_B
        } else {
            HOTKEY_A
        };
        let registered =
            crate::windows_lifecycle::register_shortcut(&window, next, &config.shortcut);
        if let Some((old, _)) = key.take() {
            crate::windows_lifecycle::unregister_shortcut(&window, old);
        }
        registered.map_err(|_| {
            format!(
                "{} is taken by another app. Choose another clipboard shortcut.",
                config.shortcut
            )
        })?;
        *key = Some((next, config.shortcut.clone()));
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (app, config);
        Ok(())
    }
}

/// The clipboard shortcut was pressed.
pub(crate) fn shortcut(app: &AppHandle, id: u32) -> bool {
    let Some(s) = app.try_state::<Service>() else {
        return false;
    };
    if !s
        .key
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|(key, _)| *key == id)
    {
        return false;
    }
    let current = crate::snapshot(app);
    if current.expanded && current.visible {
        // Pressing it again closes the island.
        let _ = crate::set_panel(app, false, false);
        return true;
    }
    if let Err(error) = open(app, true) {
        crate::report(app, error);
    }
    true
}

/// Opens the island on the clipboard history. `from_app`: remember the app in
/// front so a click can paste straight into it.
pub(crate) fn open(app: &AppHandle, from_app: bool) -> Result<(), String> {
    let s = app.state::<Service>();
    *s.return_to.lock().unwrap() = if from_app {
        let deny = app.state::<crate::wake::Service>().config();
        crate::dictation::target(|process, title| deny.denies(process, title)).ok()
    } else {
        None
    };
    let current = crate::snapshot(app);
    if current.suspended || current.paused {
        return Err("Buzu is paused".into());
    }
    if !current.visible || current.peeked {
        crate::show(app)?;
    }
    crate::set_panel(app, true, true)?;
    let _ = app.emit("desktop-tab", "clipboard");
    Ok(())
}

fn nth(app: &AppHandle, n: usize) -> Result<Entry, String> {
    let s = app.state::<Service>();
    if !s.config().enabled {
        return Err("Clipboard history is off. Turn it on in Settings → Privacy & Data".into());
    }
    if private(app) {
        return Err("Privacy Shield is on, so clipboard history is hidden".into());
    }
    s.prune();
    let history = s.history.lock().unwrap();
    history
        .entries
        .get(n.saturating_sub(1))
        .cloned()
        .ok_or_else(|| match history.entries.len() {
            0 => "Your clipboard history is empty".to_string(),
            1 => "There's only one thing in your clipboard history".to_string(),
            count => format!("There are only {count} things in your clipboard history"),
        })
}

/// Puts an item back on the clipboard (and moves it to the top).
fn put_back(app: &AppHandle, entry: &Entry) -> Result<(), String> {
    let s = app.state::<Service>();
    let picture = if entry.kind == Kind::Image {
        let bytes = std::fs::read(s.image_path(entry.id))
            .map_err(|_| "That picture isn't saved anymore")?;
        let mut png = crate::chat::secrets::crypt(&bytes, false)?;
        let decoded = png_decode(&png);
        png.fill(0);
        Some(decoded?)
    } else {
        None
    };
    if entry.kind == Kind::Files && !entry.files.iter().any(|p| Path::new(p).exists()) {
        return Err("Those files aren't there anymore".into());
    }
    let seq = platform::write(entry, picture.as_ref())?;
    s.own_seq.store(seq, Ordering::SeqCst);
    let mut history = s.history.lock().unwrap();
    history.touch(entry.id, now_ms());
    let _ = s.save(&history);
    drop(history);
    changed(app);
    Ok(())
}

fn ordinal_word(n: usize) -> String {
    match n {
        1 => "first (newest)".into(),
        2 => "second".into(),
        3 => "third".into(),
        4 => "fourth".into(),
        5 => "fifth".into(),
        n => format!("number {n}"),
    }
}

/// A voice or chat request: "show", "copy N" or "paste N".
pub(crate) async fn voice(app: &AppHandle, text: &str) -> Result<String, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    match words.first().copied() {
        Some("show") | Some("open") => {
            let handle = app.clone();
            tauri::async_runtime::spawn_blocking(move || open(&handle, true))
                .await
                .map_err(|_| "Buzu couldn't open the clipboard")??;
            Ok("Here's your clipboard history.".into())
        }
        Some(verb @ ("paste" | "copy")) => {
            let n = ordinal(&words[1..]).unwrap_or(1);
            let entry = nth(app, n)?;
            let handle = app.clone();
            let paste = verb == "paste";
            tauri::async_runtime::spawn_blocking(move || {
                put_back(&handle, &entry)?;
                if !paste {
                    return Ok(format!(
                        "Copied the {} one. Press Ctrl+V where you want it.",
                        ordinal_word(n)
                    ));
                }
                let deny = handle.state::<crate::wake::Service>().config();
                match crate::dictation::target(|process, title| deny.denies(process, title)) {
                    Ok(target) => {
                        platform::paste(&target)?;
                        Ok(format!("Pasted the {} one.", ordinal_word(n)))
                    }
                    // Typed in Buzu's own chat, or the app in front is blocked.
                    Err(_) => Ok(format!(
                        "Copied the {} one. Press Ctrl+V where you want it.",
                        ordinal_word(n)
                    )),
                }
            })
            .await
            .map_err(|_| "Buzu couldn't reach the clipboard")?
        }
        _ => Err("Say show my clipboard, or paste the second one".into()),
    }
}

#[tauri::command]
pub(crate) fn clipboard_state(window: WebviewWindow) -> Result<State, String> {
    crate::settings_window(&window)?;
    Ok(state(window.app_handle()))
}

#[tauri::command]
pub(crate) fn clipboard_configure(window: WebviewWindow, config: Config) -> Result<State, String> {
    crate::settings_window(&window)?;
    let app = window.app_handle();
    let s = app.state::<Service>();
    let mut config = config.validated()?;
    // The notice is native-owned.
    config.notice_seen = s.config().notice_seen;
    let was = s.config();
    crate::chat::write_local(&s.file, &config)
        .map_err(|_| "Buzu couldn't save the clipboard settings".to_string())?;
    *s.config.lock().unwrap() = config.clone();
    *s.problem.lock().unwrap() = None;
    if was.enabled && !config.enabled {
        s.clear()?;
    } else if was.limit != config.limit || was.days != config.days {
        s.prune();
    }
    sync(app);
    changed(app);
    Ok(state(app))
}

#[tauri::command]
pub(crate) async fn clipboard_use(window: WebviewWindow, id: u64) -> Result<String, String> {
    crate::settings_window(&window)?;
    let app = window.app_handle().clone();
    if private(&app) {
        return Err("Privacy Shield is on".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let s = app.state::<Service>();
        let entry = s
            .history
            .lock()
            .unwrap()
            .entries
            .iter()
            .find(|e| e.id == id)
            .cloned()
            .ok_or("That item isn't in the history anymore")?;
        put_back(&app, &entry)?;
        let target = s.return_to.lock().unwrap().take();
        let _ = crate::set_panel(&app, false, false);
        match target {
            Some(target) => {
                platform::focus(&target);
                platform::paste(&target)
                    .map(|_| "Pasted".to_string())
                    .or_else(|_| Ok("Copied. Press Ctrl+V where you want it.".to_string()))
            }
            None => Ok("Copied. Press Ctrl+V where you want it.".to_string()),
        }
    })
    .await
    .map_err(|_| "Buzu couldn't reach the clipboard".to_string())?
}

#[tauri::command]
pub(crate) fn clipboard_delete(window: WebviewWindow, id: u64) -> Result<State, String> {
    crate::settings_window(&window)?;
    let app = window.app_handle();
    let s = app.state::<Service>();
    let mut history = s.history.lock().unwrap();
    if history.remove(id) {
        s.save(&history)?;
        drop(history);
        s.forget(&[id]);
        changed(app);
    }
    Ok(state(app))
}

#[tauri::command]
pub(crate) fn clipboard_clear(window: WebviewWindow) -> Result<State, String> {
    crate::settings_window(&window)?;
    let app = window.app_handle();
    app.state::<Service>().clear()?;
    changed(app);
    Ok(state(app))
}

#[tauri::command]
pub(crate) fn clipboard_pause(window: WebviewWindow, paused: bool) -> Result<State, String> {
    crate::settings_window(&window)?;
    let app = window.app_handle();
    let s = app.state::<Service>();
    let mut config = s.config();
    config.paused = paused;
    crate::chat::write_local(&s.file, &config)
        .map_err(|_| "Buzu couldn't save the clipboard settings".to_string())?;
    *s.config.lock().unwrap() = config;
    changed(app);
    Ok(state(app))
}

/// The taskbar's clipboard button.
#[tauri::command]
pub(crate) fn clipboard_open(window: WebviewWindow) -> Result<(), String> {
    if window.label() != "dock" {
        crate::settings_window(&window)?;
    }
    open(window.app_handle(), window.label() == "dock")
}

#[cfg(windows)]
mod platform {
    use super::Captured;
    use std::ptr::{null, null_mut};
    use tauri::AppHandle;
    use windows_sys::{
        w,
        Win32::{
            Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM},
            System::{
                DataExchange::{
                    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
                    GetClipboardOwner, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
                    OpenClipboard, RegisterClipboardFormatW, RemoveClipboardFormatListener,
                    SetClipboardData,
                },
                LibraryLoader::GetModuleHandleW,
                Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE},
                Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT},
                Threading::{
                    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
                },
            },
            UI::{
                Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL},
                Shell::{DragQueryFileW, DROPFILES},
                WindowsAndMessaging::{
                    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
                    GetForegroundWindow, GetMessageW, GetWindowTextW, GetWindowThreadProcessId,
                    PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
                    HWND_MESSAGE, MSG, WM_CLIPBOARDUPDATE, WM_CLOSE, WM_DESTROY, WNDCLASSW,
                },
            },
        },
    };

    static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

    fn process_name(pid: u32) -> String {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return String::new();
            }
            let mut buffer = [0u16; 1024];
            let mut size = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut size) != 0;
            CloseHandle(handle);
            if !ok {
                return String::new();
            }
            std::path::Path::new(&String::from_utf16_lossy(&buffer[..size as usize]))
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        }
    }

    fn title(hwnd: HWND) -> String {
        let mut buffer = [0u16; 512];
        let n = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
        String::from_utf16_lossy(&buffer[..n.max(0) as usize])
    }

    pub(super) fn sequence() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    struct Open;
    impl Open {
        fn new(owner: HWND) -> Option<Self> {
            for _ in 0..10 {
                if unsafe { OpenClipboard(owner) } != 0 {
                    return Some(Open);
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            None
        }
    }
    impl Drop for Open {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    unsafe fn bytes(format: u32) -> Option<Vec<u8>> {
        let handle = GetClipboardData(format);
        if handle.is_null() {
            return None;
        }
        let size = GlobalSize(handle);
        let data = GlobalLock(handle) as *const u8;
        if data.is_null() {
            return None;
        }
        let copy = std::slice::from_raw_parts(data, size).to_vec();
        GlobalUnlock(handle);
        Some(copy)
    }

    /// Reads the clipboard unless the copying app or its content asks not to
    /// be recorded. Returns the content and the copying program.
    pub(super) fn read(deny: impl Fn(&str, &str) -> bool) -> Option<(Captured, String)> {
        unsafe {
            let owner = GetClipboardOwner();
            let mut pid = 0;
            if !owner.is_null() {
                GetWindowThreadProcessId(owner, &mut pid);
            }
            let front = GetForegroundWindow();
            let mut front_pid = 0;
            GetWindowThreadProcessId(front, &mut front_pid);
            let pid = if pid == 0 { front_pid } else { pid };
            let process = process_name(pid);
            let window_title = if pid == front_pid {
                title(front)
            } else {
                title(owner)
            };
            if deny(&process, &window_title) {
                return None;
            }
            let _open = Open::new(null_mut())?;
            for name in [
                w!("ExcludeClipboardContentFromMonitorProcessing"),
                w!("Clipboard Viewer Ignore"),
            ] {
                if IsClipboardFormatAvailable(RegisterClipboardFormatW(name)) != 0 {
                    return None;
                }
            }
            let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
            if IsClipboardFormatAvailable(history) != 0 {
                if let Some(value) = bytes(history) {
                    if value.len() >= 4 && value[..4] == [0, 0, 0, 0] {
                        return None;
                    }
                }
            }
            let captured = if IsClipboardFormatAvailable(CF_HDROP as u32) != 0 {
                let handle = GetClipboardData(CF_HDROP as u32);
                if handle.is_null() {
                    return None;
                }
                let count = DragQueryFileW(handle, u32::MAX, null_mut(), 0) as usize;
                if count == 0 || count > super::MAX_FILES {
                    return None;
                }
                let mut files = Vec::with_capacity(count);
                for i in 0..count as u32 {
                    let len = DragQueryFileW(handle, i, null_mut(), 0);
                    let mut buffer = vec![0u16; len as usize + 1];
                    let n = DragQueryFileW(handle, i, buffer.as_mut_ptr(), buffer.len() as u32);
                    files.push(String::from_utf16_lossy(&buffer[..n as usize]));
                }
                Captured::Files(files)
            } else if IsClipboardFormatAvailable(CF_UNICODETEXT as u32) != 0 {
                let raw = bytes(CF_UNICODETEXT as u32)?;
                if raw.len() / 2 > super::MAX_TEXT * 2 {
                    return None;
                }
                let units: Vec<u16> = raw
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| u16::from_le_bytes(*b))
                    .take_while(|u| *u != 0)
                    .collect();
                Captured::Text(String::from_utf16_lossy(&units))
            } else if IsClipboardFormatAvailable(CF_DIB as u32) != 0 {
                let dib = bytes(CF_DIB as u32)?;
                let (width, height, rgba) = super::dib_to_rgba(&dib)?;
                Captured::Image {
                    width,
                    height,
                    rgba,
                }
            } else {
                return None;
            };
            Some((captured, process))
        }
    }

    unsafe fn put(format: u32, data: &[u8]) -> Result<(), String> {
        let handle = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1));
        if handle.is_null() {
            return Err("Not enough memory to copy that".into());
        }
        let target = GlobalLock(handle) as *mut u8;
        if target.is_null() {
            return Err("Not enough memory to copy that".into());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), target, data.len());
        GlobalUnlock(handle);
        // On success Windows owns the memory.
        if SetClipboardData(format, handle).is_null() {
            return Err("Windows didn't accept the copy".into());
        }
        Ok(())
    }

    fn wide(text: &str) -> Vec<u8> {
        text.encode_utf16()
            .chain(Some(0))
            .flat_map(|u| u.to_le_bytes())
            .collect()
    }

    /// Writes an item; returns the new clipboard sequence number.
    pub(super) fn write(
        entry: &super::Entry,
        picture: Option<&(u32, u32, Vec<u8>)>,
    ) -> Result<u32, String> {
        unsafe {
            let _open = Open::new(null_mut()).ok_or("Another app is using the clipboard")?;
            if EmptyClipboard() == 0 {
                return Err("Another app is using the clipboard".into());
            }
            match entry.kind {
                super::Kind::Text => put(CF_UNICODETEXT as u32, &wide(&entry.text))?,
                super::Kind::Files => {
                    let mut data = vec![0u8; std::mem::size_of::<DROPFILES>()];
                    let header = DROPFILES {
                        pFiles: data.len() as u32,
                        pt: Default::default(),
                        fNC: 0,
                        fWide: 1,
                    };
                    std::ptr::copy_nonoverlapping(
                        &header as *const DROPFILES as *const u8,
                        data.as_mut_ptr(),
                        data.len(),
                    );
                    for path in entry
                        .files
                        .iter()
                        .filter(|p| std::path::Path::new(p).exists())
                    {
                        data.extend(wide(path));
                    }
                    data.extend([0, 0]);
                    put(CF_HDROP as u32, &data)?;
                    // Paste copies, never moves.
                    put(
                        RegisterClipboardFormatW(w!("Preferred DropEffect")),
                        &1u32.to_le_bytes(),
                    )?;
                }
                super::Kind::Image => {
                    let (width, height, rgba) =
                        picture.ok_or("That picture isn't saved anymore")?;
                    let mut dib = super::rgba_to_dib(*width, *height, rgba);
                    put(CF_DIB as u32, &dib)?;
                    dib.fill(0);
                    if let Ok(mut png) = super::png_encode(*width, *height, rgba) {
                        let _ = put(RegisterClipboardFormatW(w!("PNG")), &png);
                        png.fill(0);
                    }
                }
            }
        }
        Ok(sequence())
    }

    /// Dictation: puts `text` on the clipboard for one paste, marked so that
    /// clipboard histories (Windows' and Buzu's) skip it, presses Ctrl+V and
    /// puts the previous text back. Returns Ok(false) without touching
    /// anything when the clipboard holds something that can't be put back
    /// (files or a picture), so the caller types the text instead.
    pub(crate) fn paste_transient(text: &str) -> Result<bool, String> {
        use windows_sys::Win32::System::DataExchange::EnumClipboardFormats;
        unsafe fn mark() {
            let _ = put(
                RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")),
                &[0],
            );
            let _ = put(
                RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")),
                &0u32.to_le_bytes(),
            );
            let _ = put(
                RegisterClipboardFormatW(w!("CanUploadToCloudClipboard")),
                &0u32.to_le_bytes(),
            );
        }
        let saved = unsafe {
            let _open = Open::new(null_mut()).ok_or("Another app is using the clipboard")?;
            let mut format = EnumClipboardFormats(0);
            while format != 0 {
                // Files, pictures, metafiles and palettes can't be put back.
                if matches!(format, 2 | 3 | 8 | 9 | 14 | 15 | 17) {
                    return Ok(false);
                }
                format = EnumClipboardFormats(format);
            }
            let saved = if IsClipboardFormatAvailable(CF_UNICODETEXT as u32) != 0 {
                bytes(CF_UNICODETEXT as u32)
            } else {
                None
            };
            if EmptyClipboard() == 0 {
                return Err("Another app is using the clipboard".into());
            }
            put(CF_UNICODETEXT as u32, &wide(text))?;
            mark();
            saved
        };
        std::thread::sleep(std::time::Duration::from_millis(40));
        let pasted = crate::windows_tools::press_keys(&[VK_CONTROL, b'V' as u16]);
        // Give the app time to read the clipboard before restoring it.
        std::thread::sleep(std::time::Duration::from_millis(400));
        unsafe {
            if let Some(_open) = Open::new(null_mut()) {
                EmptyClipboard();
                if let Some(mut saved) = saved {
                    let _ = put(CF_UNICODETEXT as u32, &saved);
                    mark();
                    saved.fill(0);
                }
            }
        }
        pasted.map(|_| true)
    }

    /// Brings back the app the history was opened from.
    pub(super) fn focus(target: &crate::dictation::Target) {
        unsafe { SetForegroundWindow(target.hwnd as HWND) };
        std::thread::sleep(std::time::Duration::from_millis(150));
    }

    /// Presses Ctrl+V in the target window, if it is still in front.
    pub(super) fn paste(target: &crate::dictation::Target) -> Result<(), String> {
        let held = || {
            [0x10, 0x11, 0x12, 0x5b, 0x5c]
                .iter()
                .any(|k| unsafe { GetAsyncKeyState(*k) } < 0)
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while held() {
            if std::time::Instant::now() > deadline {
                return Err("Keys are held down".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        if unsafe { GetForegroundWindow() } as isize != target.hwnd {
            return Err("You switched windows".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
        crate::windows_tools::press_keys(&[VK_CONTROL, b'V' as u16])
    }

    unsafe extern "system" fn proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_CLIPBOARDUPDATE => {
                if let Some(app) = APP.get() {
                    super::copied(app);
                }
                0
            }
            WM_CLOSE => {
                RemoveClipboardFormatListener(hwnd);
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub(super) fn run(app: AppHandle, ready: std::sync::mpsc::Sender<Option<isize>>) {
        let _ = APP.set(app);
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = w!("BuzuClipboardListener");
            RegisterClassW(&WNDCLASSW {
                hInstance: instance,
                lpszClassName: class,
                lpfnWndProc: Some(proc),
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                0,
                class,
                w!("Buzu clipboard"),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() || AddClipboardFormatListener(hwnd) == 0 {
                if !hwnd.is_null() {
                    DestroyWindow(hwnd);
                }
                let _ = ready.send(None);
                return;
            }
            let _ = ready.send(Some(hwnd as isize));
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        }
    }

    pub(super) fn stop(hwnd: isize) {
        unsafe { PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0) };
    }
}

pub(crate) use platform::paste_transient;

#[cfg(not(windows))]
mod platform {
    use super::Captured;
    pub(super) fn sequence() -> u32 {
        0
    }
    pub(super) fn read(_: impl Fn(&str, &str) -> bool) -> Option<(Captured, String)> {
        None
    }
    pub(super) fn write(_: &super::Entry, _: Option<&(u32, u32, Vec<u8>)>) -> Result<u32, String> {
        Err("Clipboard history is Windows-only".into())
    }
    pub(super) fn focus(_: &crate::dictation::Target) {}
    pub(crate) fn paste_transient(_: &str) -> Result<bool, String> {
        Ok(false)
    }
    pub(super) fn paste(_: &crate::dictation::Target) -> Result<(), String> {
        Err("Clipboard history is Windows-only".into())
    }
    pub(super) fn run(_: tauri::AppHandle, ready: std::sync::mpsc::Sender<Option<isize>>) {
        let _ = ready.send(None);
    }
    pub(super) fn stop(_: isize) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str, at: u64) -> Entry {
        let c = Captured::Text(t.into());
        Entry {
            id: 0,
            at,
            kind: Kind::Text,
            text: t.into(),
            files: vec![],
            width: 0,
            height: 0,
            thumb: String::new(),
            hash: c.hash(),
            app: String::new(),
        }
    }

    #[test]
    fn copies_go_on_top_and_repeats_move_up() {
        let mut h = History::default();
        h.add(text("a", 1), 3);
        h.add(text("b", 2), 3);
        h.add(text("a", 3), 3);
        assert_eq!(
            h.entries
                .iter()
                .map(|e| e.text.as_str())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert_eq!(h.entries[0].at, 3);
        h.add(text("c", 4), 3);
        let removed = h.add(text("d", 5), 3);
        assert_eq!(removed, vec![2]);
        assert_eq!(
            h.entries
                .iter()
                .map(|e| e.text.as_str())
                .collect::<Vec<_>>(),
            ["d", "c", "a"]
        );
        assert!(h.remove(1));
        assert!(!h.remove(1));
    }

    #[test]
    fn old_items_expire() {
        let mut h = History::default();
        let day = 86_400_000;
        h.add(text("old", 0), 50);
        h.add(text("new", 9 * day), 50);
        let removed = h.prune(10 * day, 7, 50);
        assert_eq!(removed, vec![1]);
        assert_eq!(h.entries.len(), 1);
        assert_eq!(h.prune(10 * day, 7, 0).len(), 1);
    }

    #[test]
    fn settings_stay_in_range() {
        assert!(Config::default().validated().is_ok());
        assert!(Config {
            limit: 5,
            ..Config::default()
        }
        .validated()
        .is_err());
        assert!(Config {
            days: 31,
            ..Config::default()
        }
        .validated()
        .is_err());
        assert!(Config {
            shortcut: "V".into(),
            ..Config::default()
        }
        .validated()
        .is_err());
        for s in SHORTCUTS {
            assert!(crate::island::parse_shortcut(s).is_some(), "{s}");
        }
    }

    #[test]
    fn empty_or_huge_content_is_not_kept() {
        assert!(!Captured::Text("  \n".into()).keepable());
        assert!(Captured::Text("hi".into()).keepable());
        assert!(!Captured::Text("x".repeat(MAX_TEXT + 1)).keepable());
        assert!(!Captured::Files(vec![]).keepable());
        assert!(!Captured::Image {
            width: 2,
            height: 2,
            rgba: vec![0; 3]
        }
        .keepable());
    }

    #[test]
    fn spoken_positions() {
        let n = |s: &str| ordinal(&s.split_whitespace().collect::<Vec<_>>());
        assert_eq!(n("the second one"), Some(2));
        assert_eq!(n("the last one"), Some(1));
        assert_eq!(n("number 3"), Some(3));
        assert_eq!(n("the 4th item"), Some(4));
        assert_eq!(n("the most recent one"), Some(1));
        assert_eq!(n("this into word"), None);
        assert_eq!(n(""), None);
    }

    #[test]
    fn pictures_round_trip_through_dib_and_png() {
        let rgba: Vec<u8> = (0..3 * 2)
            .flat_map(|i| [i as u8 * 10, 50, 200, 255])
            .collect();
        let dib = rgba_to_dib(3, 2, &rgba);
        assert_eq!(dib_to_rgba(&dib), Some((3, 2, rgba.clone())));
        let png = png_encode(3, 2, &rgba).unwrap();
        assert_eq!(png_decode(&png).unwrap(), (3, 2, rgba.clone()));
        // A 24-bit top-down picture with row padding.
        let mut dib24 = rgba_to_dib(1, 1, &[0; 4])[..40].to_vec();
        dib24[8..12].copy_from_slice(&(-1i32).to_le_bytes());
        dib24[14..16].copy_from_slice(&24u16.to_le_bytes());
        dib24.extend([1, 2, 3, 0]);
        assert_eq!(dib_to_rgba(&dib24), Some((1, 1, vec![3, 2, 1, 255])));
        // An all-zero alpha channel means opaque.
        let dib0 = rgba_to_dib(1, 1, &[9, 8, 7, 0]);
        assert_eq!(dib_to_rgba(&dib0), Some((1, 1, vec![9, 8, 7, 255])));
    }

    #[test]
    fn thumbnails_fit_and_never_grow() {
        let rgba = vec![255u8; 480 * 60 * 4];
        let (w, h, small) = shrink(480, 60, &rgba, THUMB_W, THUMB_H);
        assert_eq!((w, h), (240, 30));
        assert_eq!(small.len(), 240 * 30 * 4);
        let (w, h, _) = shrink(10, 10, &[0; 400], THUMB_W, THUMB_H);
        assert_eq!((w, h), (10, 10));
    }
}
