//! Reads the text of a document for "Buzu, summarize this": plain text and
//! Markdown, Word .docx (its document XML inside the ZIP) and PDF (text drawn
//! by its pages, decoded through each font's ToUnicode map). Pure Rust and
//! bounded in every direction: file size, decompressed bytes, pages and text.
//! Pictures and scanned pages have no text and are reported as such.
use std::{collections::HashMap, fs, path::Path};

const MAX_FILE: u64 = 100 * 1024 * 1024;
const MAX_STREAM: usize = 32 * 1024 * 1024;
/// Text beyond this is not read at all; the summary covers the beginning.
pub(crate) const MAX_TEXT: usize = 200_000;
const MAX_PAGES: usize = 1_000;

#[derive(Debug, PartialEq)]
pub(crate) struct Extracted {
    pub text: String,
    /// Pages for a PDF, 0 otherwise.
    pub pages: usize,
}

pub(crate) fn supported(path: &Path) -> bool {
    kind(path).is_some()
}
fn kind(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    match ext.as_str() {
        "txt" | "md" | "markdown" | "text" | "log" | "csv" => Some("text"),
        "docx" => Some("docx"),
        "pdf" => Some("pdf"),
        _ => None,
    }
}

pub(crate) fn extract(path: &Path) -> Result<Extracted, String> {
    let kind = kind(path).ok_or("Buzu can summarize PDF, Word (.docx), text and Markdown files")?;
    let size = fs::metadata(path)
        .map_err(|_| "That file isn't there any more")?
        .len();
    if size > MAX_FILE {
        return Err("That file is over 100 MB, too large to summarize".into());
    }
    let bytes = fs::read(path).map_err(|_| "Cannot read that file. Is it open in another app?")?;
    let (text, pages) = match kind {
        "text" => (decode_text(&bytes), 0),
        "docx" => (docx_text(&bytes)?, 0),
        _ => {
            let (text, pages) = pdf_text(&bytes)?;
            (text, pages)
        }
    };
    let text = tidy(&text);
    if text.chars().filter(|c| c.is_alphanumeric()).count() < 20 {
        return Err(if kind == "pdf" {
            "That PDF has no readable text. It may be scanned pictures of pages".into()
        } else {
            "That file has no text to summarize".into()
        });
    }
    Ok(Extracted { text, pages })
}

/// Collapses runs of spaces and blank lines, and caps the length.
pub(crate) fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in text.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            blank += 1;
            if blank == 1 && !out.is_empty() {
                out.push('\n');
            }
            continue;
        }
        blank = 0;
        out.push_str(&line);
        out.push('\n');
        if out.len() > MAX_TEXT {
            break;
        }
    }
    let mut end = out.len().min(MAX_TEXT);
    while !out.is_char_boundary(end) {
        end -= 1;
    }
    out.truncate(end);
    out.trim().to_string()
}

/// Splits text into parts of at most `size` bytes, at line or word breaks.
pub(crate) fn chunks(text: &str, size: usize, limit: usize) -> (Vec<String>, bool) {
    let mut parts = vec![];
    let mut rest = text.trim();
    while !rest.is_empty() && parts.len() < limit {
        if rest.len() <= size {
            parts.push(rest.to_string());
            rest = "";
            break;
        }
        let mut cut = size;
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        let window = &rest[..cut];
        let at = window
            .rfind('\n')
            .filter(|i| *i > size / 2)
            .or_else(|| window.rfind(' ').filter(|i| *i > size / 2))
            .unwrap_or(cut);
        parts.push(rest[..at].trim().to_string());
        rest = rest[at..].trim_start();
    }
    (parts, !rest.is_empty())
}

// ---------- Plain text ----------

pub(crate) fn decode_text(bytes: &[u8]) -> String {
    let bytes = &bytes[..bytes.len().min(MAX_TEXT * 4)];
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    let utf16 = |rest: &[u8], le: bool| {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| {
                if le {
                    u16::from_le_bytes([p[0], p[1]])
                } else {
                    u16::from_be_bytes([p[0], p[1]])
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        // Not UTF-8: Windows' Western code page.
        Err(_) => bytes.iter().map(|b| win_ansi(*b)).collect(),
    }
}

fn win_ansi(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9F => HIGH[(b - 0x80) as usize],
        _ => b as char,
    }
}

// ---------- Word ----------

fn u16_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize)
}
fn u32_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize)
}

/// One file from a ZIP archive, by name.
pub(crate) fn zip_entry(zip: &[u8], wanted: &str) -> Result<Vec<u8>, String> {
    let bad = || "That Word file is damaged".to_string();
    let from = zip.len().saturating_sub(65_557);
    let end = (from..zip.len().saturating_sub(21))
        .rev()
        .find(|&i| zip[i..].starts_with(&[0x50, 0x4B, 0x05, 0x06]))
        .ok_or_else(bad)?;
    let count = u16_at(zip, end + 10).ok_or_else(bad)?;
    let mut at = u32_at(zip, end + 16).ok_or_else(bad)?;
    for _ in 0..count {
        if !zip
            .get(at..)
            .is_some_and(|b| b.starts_with(&[0x50, 0x4B, 0x01, 0x02]))
        {
            return Err(bad());
        }
        let method = u16_at(zip, at + 10).ok_or_else(bad)?;
        let packed = u32_at(zip, at + 20).ok_or_else(bad)?;
        let name_len = u16_at(zip, at + 28).ok_or_else(bad)?;
        let extra = u16_at(zip, at + 30).ok_or_else(bad)?;
        let comment = u16_at(zip, at + 32).ok_or_else(bad)?;
        let local = u32_at(zip, at + 42).ok_or_else(bad)?;
        let name = zip.get(at + 46..at + 46 + name_len).ok_or_else(bad)?;
        if name == wanted.as_bytes() {
            if packed == u32::MAX as usize || local == u32::MAX as usize {
                return Err("That Word file is too large to read".into());
            }
            if !zip
                .get(local..)
                .is_some_and(|b| b.starts_with(&[0x50, 0x4B, 0x03, 0x04]))
            {
                return Err(bad());
            }
            let start = local
                + 30
                + u16_at(zip, local + 26).ok_or_else(bad)?
                + u16_at(zip, local + 28).ok_or_else(bad)?;
            let data = zip.get(start..start + packed).ok_or_else(bad)?;
            return match method {
                0 => Ok(data.to_vec()),
                8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_STREAM)
                    .map_err(|_| bad()),
                _ => Err("That Word file uses an unsupported compression".into()),
            };
        }
        at += 46 + name_len + extra + comment;
    }
    Err("That doesn't look like a Word document".into())
}

fn unescape_xml(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e < 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let ch = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The visible text of WordprocessingML: runs, tabs, breaks and paragraphs.
pub(crate) fn word_xml_text(xml: &str) -> String {
    let mut out = String::new();
    let mut inside_text = false;
    let mut rest = xml;
    while let Some(open) = rest.find('<') {
        if inside_text {
            out.push_str(&unescape_xml(&rest[..open]));
        }
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        let tag = &rest[open + 1..open + close];
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or_default();
        let closing = tag.starts_with('/');
        let empty = tag.ends_with('/');
        match name {
            "w:t" => inside_text = !closing && !empty,
            "w:tab" if !closing => out.push('\t'),
            "w:br" | "w:cr" if !closing => out.push('\n'),
            "w:p" if closing => out.push('\n'),
            _ => {}
        }
        if out.len() > MAX_TEXT {
            break;
        }
        rest = &rest[open + close + 1..];
    }
    out
}

fn docx_text(bytes: &[u8]) -> Result<String, String> {
    let xml = zip_entry(bytes, "word/document.xml")?;
    Ok(word_xml_text(&String::from_utf8_lossy(&xml)))
}

// ---------- PDF ----------

#[derive(Clone, Debug, PartialEq)]
enum Obj {
    Null,
    Num(f64),
    Name(String),
    Str(Vec<u8>),
    Arr(Vec<Obj>),
    Dict(Vec<(String, Obj)>),
    Ref(u32),
    /// A content-stream operator or other keyword.
    Op(String),
}
impl Obj {
    fn get(&self, key: &str) -> Option<&Obj> {
        match self {
            Obj::Dict(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn name(&self) -> Option<&str> {
        match self {
            Obj::Name(n) => Some(n),
            _ => None,
        }
    }
    fn num(&self) -> Option<f64> {
        match self {
            Obj::Num(n) => Some(*n),
            _ => None,
        }
    }
}

fn is_white(b: u8) -> bool {
    matches!(b, b' ' | b'\n' | b'\r' | b'\t' | 0x0C | 0)
}
fn is_delim(b: u8) -> bool {
    matches!(
        b,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

struct Lexer<'a> {
    b: &'a [u8],
    i: usize,
}
impl<'a> Lexer<'a> {
    fn new(b: &'a [u8], i: usize) -> Self {
        Self { b, i }
    }
    fn skip(&mut self) {
        while self.i < self.b.len() {
            if is_white(self.b[self.i]) {
                self.i += 1;
            } else if self.b[self.i] == b'%' {
                while self.i < self.b.len() && !matches!(self.b[self.i], b'\n' | b'\r') {
                    self.i += 1;
                }
            } else {
                break;
            }
        }
    }
    fn word(&mut self) -> &'a [u8] {
        let start = self.i;
        while self.i < self.b.len() && !is_white(self.b[self.i]) && !is_delim(self.b[self.i]) {
            self.i += 1;
        }
        &self.b[start..self.i]
    }
    /// The next value; `depth` bounds nesting.
    fn value(&mut self, depth: usize) -> Option<Obj> {
        self.skip();
        let c = *self.b.get(self.i)?;
        if depth > 32 {
            return None;
        }
        match c {
            b'/' => {
                self.i += 1;
                let raw = self.word();
                let mut name = Vec::with_capacity(raw.len());
                let mut k = 0;
                while k < raw.len() {
                    if raw[k] == b'#' && k + 2 < raw.len() {
                        if let Ok(v) =
                            u8::from_str_radix(&String::from_utf8_lossy(&raw[k + 1..k + 3]), 16)
                        {
                            name.push(v);
                            k += 3;
                            continue;
                        }
                    }
                    name.push(raw[k]);
                    k += 1;
                }
                Some(Obj::Name(String::from_utf8_lossy(&name).into_owned()))
            }
            b'(' => Some(Obj::Str(self.literal())),
            b'<' if self.b.get(self.i + 1) == Some(&b'<') => {
                self.i += 2;
                let mut pairs = vec![];
                loop {
                    self.skip();
                    if self.b.get(self.i..self.i + 2) == Some(b">>") {
                        self.i += 2;
                        break;
                    }
                    let key = match self.value(depth + 1)? {
                        Obj::Name(n) => n,
                        _ => return None,
                    };
                    let value = self.value(depth + 1)?;
                    pairs.push((key, value));
                }
                Some(Obj::Dict(pairs))
            }
            b'<' => {
                self.i += 1;
                let mut hex = vec![];
                while let Some(&h) = self.b.get(self.i) {
                    self.i += 1;
                    if h == b'>' {
                        break;
                    }
                    if h.is_ascii_hexdigit() {
                        hex.push(h);
                    }
                }
                if hex.len() % 2 == 1 {
                    hex.push(b'0');
                }
                Some(Obj::Str(
                    hex.chunks(2)
                        .filter_map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok())
                        .collect(),
                ))
            }
            b'[' => {
                self.i += 1;
                let mut items = vec![];
                loop {
                    self.skip();
                    match self.b.get(self.i) {
                        None => break,
                        Some(b']') => {
                            self.i += 1;
                            break;
                        }
                        _ => items.push(self.value(depth + 1)?),
                    }
                }
                Some(Obj::Arr(items))
            }
            b']' | b'>' | b')' | b'{' | b'}' => {
                self.i += 1;
                Some(Obj::Op(String::from_utf8_lossy(&[c]).into_owned()))
            }
            b'+' | b'-' | b'.' | b'0'..=b'9' => {
                let word = self.word();
                let n: f64 = std::str::from_utf8(word).ok()?.parse().unwrap_or(0.0);
                // "12 0 R" is a reference.
                let save = self.i;
                if word.iter().all(u8::is_ascii_digit) {
                    self.skip();
                    let generation = self.word();
                    if !generation.is_empty() && generation.iter().all(u8::is_ascii_digit) {
                        self.skip();
                        if self.b.get(self.i) == Some(&b'R')
                            && self
                                .b
                                .get(self.i + 1)
                                .is_none_or(|b| is_white(*b) || is_delim(*b))
                        {
                            self.i += 1;
                            return Some(Obj::Ref(n as u32));
                        }
                    }
                    self.i = save;
                }
                Some(Obj::Num(n))
            }
            _ => {
                let word = self.word();
                if word.is_empty() {
                    self.i += 1;
                    return Some(Obj::Op(String::new()));
                }
                Some(match word {
                    b"null" => Obj::Null,
                    b"true" => Obj::Num(1.0),
                    b"false" => Obj::Num(0.0),
                    _ => Obj::Op(String::from_utf8_lossy(word).into_owned()),
                })
            }
        }
    }
    fn literal(&mut self) -> Vec<u8> {
        self.i += 1;
        let mut out = vec![];
        let mut level = 1;
        while let Some(&c) = self.b.get(self.i) {
            self.i += 1;
            match c {
                b'(' => {
                    level += 1;
                    out.push(c);
                }
                b')' => {
                    level -= 1;
                    if level == 0 {
                        break;
                    }
                    out.push(c);
                }
                b'\\' => {
                    let Some(&e) = self.b.get(self.i) else { break };
                    self.i += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'\r' => {
                            if self.b.get(self.i) == Some(&b'\n') {
                                self.i += 1;
                            }
                        }
                        b'\n' => {}
                        b'0'..=b'7' => {
                            let mut v = (e - b'0') as u32;
                            for _ in 0..2 {
                                match self.b.get(self.i) {
                                    Some(&d @ b'0'..=b'7') => {
                                        v = v * 8 + (d - b'0') as u32;
                                        self.i += 1;
                                    }
                                    _ => break,
                                }
                            }
                            out.push(v as u8);
                        }
                        other => out.push(other),
                    }
                }
                _ => out.push(c),
            }
        }
        out
    }
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from >= hay.len() {
        return None;
    }
    hay[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

struct Pdf {
    objects: HashMap<u32, (Obj, Option<Vec<u8>>)>,
}
impl Pdf {
    fn parse(b: &[u8]) -> Result<Self, String> {
        if !b.starts_with(b"%PDF") && find(&b[..b.len().min(1024)], b"%PDF", 0).is_none() {
            return Err("That doesn't look like a PDF".into());
        }
        let mut objects = HashMap::new();
        let mut at = 0;
        while let Some(o) = find(b, b" obj", at) {
            at = o + 4;
            if b.get(at).is_some_and(|c| !is_white(*c) && !is_delim(*c)) {
                continue;
            }
            // Walk back over "<id> <generation>".
            let mut k = o;
            while k > 0 && b[k - 1].is_ascii_digit() {
                k -= 1;
            }
            if k == o || k == 0 || !is_white(b[k - 1]) {
                continue;
            }
            let mut j = k - 1;
            while j > 0 && is_white(b[j - 1]) {
                j -= 1;
            }
            let id_end = j;
            while j > 0 && b[j - 1].is_ascii_digit() {
                j -= 1;
            }
            if j == id_end || (j > 0 && !is_white(b[j - 1]) && !is_delim(b[j - 1])) {
                continue;
            }
            let Ok(id) = std::str::from_utf8(&b[j..id_end])
                .unwrap_or("x")
                .parse::<u32>()
            else {
                continue;
            };
            let mut lexer = Lexer::new(b, at);
            let Some(value) = lexer.value(0) else {
                continue;
            };
            lexer.skip();
            let mut stream = None;
            if b[lexer.i..].starts_with(b"stream") {
                let mut start = lexer.i + 6;
                if b.get(start) == Some(&b'\r') {
                    start += 1;
                }
                if b.get(start) == Some(&b'\n') {
                    start += 1;
                }
                let length = value.get("Length").and_then(Obj::num).map(|n| n as usize);
                let end = match length {
                    Some(n)
                        if start + n <= b.len()
                            && find(
                                &b[start + n..(start + n + 32).min(b.len())],
                                b"endstream",
                                0,
                            )
                            .is_some() =>
                    {
                        start + n
                    }
                    _ => find(b, b"endstream", start).unwrap_or(b.len()),
                };
                stream = Some(b[start..end].to_vec());
                at = end;
            } else {
                at = lexer.i.max(at);
            }
            objects.insert(id, (value, stream));
        }
        let mut pdf = Self { objects };
        pdf.unpack_object_streams();
        if pdf.objects.values().any(|(v, _)| {
            v.get("Encrypt").is_some() || v.get("Filter").and_then(Obj::name) == Some("Standard")
        }) || find(b, b"/Encrypt", b.len().saturating_sub(4096)).is_some()
        {
            return Err("That PDF is password-protected, so Buzu can't read it".into());
        }
        Ok(pdf)
    }
    fn unpack_object_streams(&mut self) {
        let containers: Vec<u32> = self
            .objects
            .iter()
            .filter(|(_, (v, s))| {
                s.is_some() && v.get("Type").and_then(Obj::name) == Some("ObjStm")
            })
            .map(|(id, _)| *id)
            .collect();
        for id in containers {
            let Some(data) = self.stream(id) else {
                continue;
            };
            let (dict, _) = &self.objects[&id];
            let count = dict.get("N").and_then(Obj::num).unwrap_or(0.0) as usize;
            let first = dict.get("First").and_then(Obj::num).unwrap_or(0.0) as usize;
            let mut header = Lexer::new(&data, 0);
            let mut entries = vec![];
            for _ in 0..count.min(100_000) {
                let (Some(Obj::Num(n)), Some(Obj::Num(off))) = (header.value(0), header.value(0))
                else {
                    break;
                };
                entries.push((n as u32, off as usize));
            }
            for (n, off) in entries {
                if self.objects.contains_key(&n) {
                    continue;
                }
                let mut lexer = Lexer::new(&data, first + off);
                if let Some(value) = lexer.value(0) {
                    self.objects.insert(n, (value, None));
                }
            }
        }
    }
    fn resolve<'a>(&'a self, obj: &'a Obj) -> &'a Obj {
        let mut current = obj;
        for _ in 0..8 {
            match current {
                Obj::Ref(id) => match self.objects.get(id) {
                    Some((v, _)) => current = v,
                    None => return &Obj::Null,
                },
                _ => return current,
            }
        }
        &Obj::Null
    }
    /// A stream's decoded bytes (Flate or none), bounded.
    fn stream(&self, id: u32) -> Option<Vec<u8>> {
        let (dict, raw) = self.objects.get(&id)?;
        let raw = raw.as_ref()?;
        let filters: Vec<String> = match dict.get("Filter").map(|f| self.resolve(f)) {
            None => vec![],
            Some(Obj::Name(n)) => vec![n.clone()],
            Some(Obj::Arr(items)) => items
                .iter()
                .filter_map(|i| i.name().map(str::to_string))
                .collect(),
            _ => return None,
        };
        let mut data = raw.clone();
        for filter in filters {
            data = match filter.as_str() {
                "FlateDecode" | "Fl" => {
                    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&data, MAX_STREAM)
                        .or_else(|_| {
                            miniz_oxide::inflate::decompress_to_vec_with_limit(
                                data.get(2..).unwrap_or_default(),
                                MAX_STREAM,
                            )
                        })
                        .ok()?
                }
                _ => return None,
            };
        }
        Some(data)
    }
    fn ref_stream(&self, obj: &Obj) -> Option<Vec<u8>> {
        match obj {
            Obj::Ref(id) => self.stream(*id),
            _ => None,
        }
    }
    /// Page objects in reading order, each with its inherited resources.
    fn pages(&self) -> Vec<(u32, Obj)> {
        let mut pages = vec![];
        let root = self
            .objects
            .values()
            .find(|(v, _)| v.get("Type").and_then(Obj::name) == Some("Catalog"))
            .and_then(|(v, _)| v.get("Pages").cloned());
        if let Some(Obj::Ref(id)) = root {
            self.walk_pages(id, &Obj::Null, &mut pages, 0);
        }
        if pages.is_empty() {
            let mut ids: Vec<u32> = self
                .objects
                .iter()
                .filter(|(_, (v, _))| v.get("Type").and_then(Obj::name) == Some("Page"))
                .map(|(id, _)| *id)
                .collect();
            ids.sort_unstable();
            for id in ids {
                let resources = self.objects[&id]
                    .0
                    .get("Resources")
                    .cloned()
                    .unwrap_or(Obj::Null);
                pages.push((id, resources));
            }
        }
        pages.truncate(MAX_PAGES);
        pages
    }
    fn walk_pages(&self, id: u32, inherited: &Obj, pages: &mut Vec<(u32, Obj)>, depth: usize) {
        if depth > 32 || pages.len() >= MAX_PAGES {
            return;
        }
        let Some((node, _)) = self.objects.get(&id) else {
            return;
        };
        let resources = node
            .get("Resources")
            .cloned()
            .unwrap_or_else(|| inherited.clone());
        match node.get("Kids").map(|k| self.resolve(k)) {
            Some(Obj::Arr(kids)) => {
                for kid in kids {
                    if let Obj::Ref(kid) = kid {
                        if *kid != id {
                            self.walk_pages(*kid, &resources, pages, depth + 1);
                        }
                    }
                }
            }
            _ => pages.push((id, resources)),
        }
    }
    fn fonts(&self, resources: &Obj) -> HashMap<String, Font> {
        let mut fonts = HashMap::new();
        let resources = self.resolve(resources);
        if let Some(Obj::Dict(pairs)) = resources.get("Font").map(|f| self.resolve(f)) {
            for (name, font) in pairs {
                fonts.insert(name.clone(), self.font(self.resolve(font)));
            }
        }
        fonts
    }
    fn font(&self, font: &Obj) -> Font {
        let mut map = HashMap::new();
        let mut widths = vec![];
        if let Some(cmap) = font.get("ToUnicode").and_then(|t| self.ref_stream(t)) {
            parse_cmap(&cmap, &mut map, &mut widths);
        }
        let two_byte = font.get("Subtype").and_then(Obj::name) == Some("Type0");
        if widths.is_empty() {
            widths.push(if two_byte { 2 } else { 1 });
        }
        widths.sort_unstable();
        widths.dedup();
        Font {
            map,
            widths,
            two_byte,
        }
    }
}

struct Font {
    map: HashMap<(u8, u32), String>,
    widths: Vec<u8>,
    two_byte: bool,
}
impl Font {
    fn decode(&self, bytes: &[u8], out: &mut String) {
        if self.map.is_empty() {
            if !self.two_byte {
                out.extend(bytes.iter().map(|b| win_ansi(*b)));
            }
            return;
        }
        let mut i = 0;
        while i < bytes.len() {
            let mut matched = false;
            for &w in &self.widths {
                let w_us = w as usize;
                if i + w_us > bytes.len() {
                    continue;
                }
                let code = bytes[i..i + w_us]
                    .iter()
                    .fold(0u32, |a, b| (a << 8) | *b as u32);
                if let Some(text) = self.map.get(&(w, code)) {
                    out.push_str(text);
                    i += w_us;
                    matched = true;
                    break;
                }
            }
            if !matched {
                i += self.widths[0] as usize;
            }
        }
    }
}

fn utf16be(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks(2)
        .map(|p| u16::from_be_bytes([p[0], *p.get(1).unwrap_or(&0)]))
        .collect();
    String::from_utf16_lossy(&units)
}
fn code(bytes: &[u8]) -> u32 {
    bytes.iter().take(4).fold(0u32, |a, b| (a << 8) | *b as u32)
}

fn parse_cmap(data: &[u8], map: &mut HashMap<(u8, u32), String>, widths: &mut Vec<u8>) {
    let mut lexer = Lexer::new(data, 0);
    let mut mode = "";
    let mut operands: Vec<Obj> = vec![];
    while let Some(token) = lexer.value(0) {
        if map.len() > 200_000 {
            break;
        }
        match token {
            Obj::Op(op) => {
                match op.as_str() {
                    "beginbfchar" => mode = "char",
                    "beginbfrange" => mode = "range",
                    "begincodespacerange" => mode = "space",
                    "endbfchar" | "endbfrange" | "endcodespacerange" => mode = "",
                    _ => {}
                }
                operands.clear();
            }
            value => {
                operands.push(value);
                match (mode, operands.as_slice()) {
                    ("space", [Obj::Str(lo), Obj::Str(_)]) => {
                        widths.push(lo.len().clamp(1, 4) as u8);
                        operands.clear();
                    }
                    ("char", [Obj::Str(src), Obj::Str(dst)]) => {
                        map.insert((src.len().clamp(1, 4) as u8, code(src)), utf16be(dst));
                        operands.clear();
                    }
                    ("range", [Obj::Str(lo), Obj::Str(hi), Obj::Str(dst)]) => {
                        let width = lo.len().clamp(1, 4) as u8;
                        let (lo, hi) = (code(lo), code(hi));
                        if hi >= lo && hi - lo < 65_536 && !dst.is_empty() {
                            let mut dst = dst.clone();
                            for c in lo..=hi {
                                map.insert((width, c), utf16be(&dst));
                                // Increment the last byte of the destination.
                                if let Some(last) = dst.last_mut() {
                                    *last = last.wrapping_add(1);
                                }
                            }
                        }
                        operands.clear();
                    }
                    ("range", [Obj::Str(lo), Obj::Str(_), Obj::Arr(items)]) => {
                        let width = lo.len().clamp(1, 4) as u8;
                        let lo = code(lo);
                        for (k, item) in items.iter().enumerate().take(65_536) {
                            if let Obj::Str(dst) = item {
                                map.insert((width, lo + k as u32), utf16be(dst));
                            }
                        }
                        operands.clear();
                    }
                    (_, items) if items.len() > 3 => operands.clear(),
                    _ => {}
                }
            }
        }
    }
}

/// Text shown by one content stream, with line breaks where lines move.
fn content_text(pdf: &Pdf, data: &[u8], resources: &Obj, out: &mut String, depth: usize) {
    let fonts = pdf.fonts(resources);
    let fallback = Font {
        map: HashMap::new(),
        widths: vec![1],
        two_byte: false,
    };
    let mut font = &fallback;
    let mut lexer = Lexer::new(data, 0);
    let mut operands: Vec<Obj> = vec![];
    let mut last_y: Option<f64> = None;
    while let Some(token) = lexer.value(0) {
        if out.len() > MAX_TEXT {
            return;
        }
        let Obj::Op(op) = token else {
            operands.push(token);
            if operands.len() > 64 {
                operands.drain(..32);
            }
            continue;
        };
        match op.as_str() {
            "Tf" => {
                if let Some(name) = operands.iter().find_map(Obj::name) {
                    font = fonts.get(name).unwrap_or(&fallback);
                }
            }
            "Tj" | "'" | "\"" => {
                if op != "Tj" {
                    out.push('\n');
                }
                if let Some(Obj::Str(s)) = operands.last() {
                    font.decode(s, out);
                }
            }
            "TJ" => {
                if let Some(Obj::Arr(items)) = operands.last() {
                    for item in items {
                        match item {
                            Obj::Str(s) => font.decode(s, out),
                            Obj::Num(n) if *n < -180.0 => out.push(' '),
                            _ => {}
                        }
                    }
                }
            }
            "Td" | "TD" => {
                let ty = operands.get(1).and_then(Obj::num).unwrap_or(0.0);
                let tx = operands.first().and_then(Obj::num).unwrap_or(0.0);
                if ty.abs() > 0.5 {
                    out.push('\n');
                } else if tx.abs() > 0.5 {
                    out.push(' ');
                }
            }
            "Tm" => {
                let y = operands.get(5).and_then(Obj::num);
                match (last_y, y) {
                    (Some(a), Some(b)) if (a - b).abs() > 0.5 => out.push('\n'),
                    _ => out.push(' '),
                }
                last_y = y.or(last_y);
            }
            "T*" => out.push('\n'),
            "ET" => out.push(' '),
            "ID" => {
                // Inline image data: skip to "EI".
                let mut k = lexer.i;
                while k + 2 < data.len() {
                    if is_white(data[k])
                        && &data[k + 1..k + 3] == b"EI"
                        && data.get(k + 3).is_none_or(|b| is_white(*b))
                    {
                        break;
                    }
                    k += 1;
                }
                lexer.i = k + 3;
            }
            "Do" if depth < 3 => {
                let name = operands.iter().find_map(Obj::name).unwrap_or_default();
                let resources_dict = pdf.resolve(resources);
                if let Some(Obj::Ref(id)) = resources_dict
                    .get("XObject")
                    .map(|x| pdf.resolve(x))
                    .and_then(|x| x.get(name))
                {
                    if let Some((form, _)) = pdf.objects.get(id) {
                        if form.get("Subtype").and_then(Obj::name) == Some("Form") {
                            if let Some(inner) = pdf.stream(*id) {
                                let own = form.get("Resources").cloned();
                                content_text(
                                    pdf,
                                    &inner,
                                    own.as_ref().unwrap_or(resources),
                                    out,
                                    depth + 1,
                                );
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        operands.clear();
    }
}

fn pdf_text(bytes: &[u8]) -> Result<(String, usize), String> {
    let pdf = Pdf::parse(bytes)?;
    let pages = pdf.pages();
    if pages.is_empty() {
        return Err("Buzu couldn't find any pages in that PDF".into());
    }
    let mut out = String::new();
    for (id, resources) in &pages {
        let page = &pdf.objects[id].0;
        let contents: Vec<Obj> = match page.get("Contents") {
            Some(Obj::Arr(items)) => items.clone(),
            Some(other) => match pdf.resolve(other) {
                Obj::Arr(items) => items.clone(),
                _ => vec![other.clone()],
            },
            None => vec![],
        };
        let mut data = vec![];
        for part in contents {
            if let Some(bytes) = pdf.ref_stream(&part) {
                data.extend_from_slice(&bytes);
                data.push(b'\n');
            }
        }
        content_text(&pdf, &data, resources, &mut out, 0);
        out.push_str("\n\n");
        if out.len() > MAX_TEXT {
            break;
        }
    }
    Ok((out, pages.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small PDF: two pages, one plain WinAnsi font and one Type0 font with a
    /// ToUnicode map, its content Flate-compressed, objects in an object stream.
    fn sample_pdf() -> Vec<u8> {
        let deflate = |b: &[u8]| miniz_oxide::deflate::compress_to_vec_zlib(b, 6);
        let page1 = deflate(b"BT /F1 12 Tf 72 720 Td (Quarterly report: sales grew \\(a lot\\)) Tj 0 -14 Td [(Second) -250 (line)] TJ ET");
        let page2 = b"BT /F2 12 Tf 72 720 Td <00010002> Tj ET".to_vec();
        let cmap = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap 1 begincodespacerange <0000> <FFFF> endcodespacerange 2 beginbfchar <0001> <0645> <0002> <0631> endbfchar endcmap end end".to_vec();
        let mut pdf = b"%PDF-1.5\n".to_vec();
        let mut obj = |id: u32, body: &[u8], stream: Option<&[u8]>| {
            pdf.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
            pdf.extend_from_slice(body);
            if let Some(s) = stream {
                pdf.extend_from_slice(b"\nstream\n");
                pdf.extend_from_slice(s);
                pdf.extend_from_slice(b"\nendstream");
            }
            pdf.extend_from_slice(b"\nendobj\n");
        };
        obj(1, b"<< /Type /Catalog /Pages 2 0 R >>", None);
        obj(
            4,
            format!("<< /Length {} /Filter /FlateDecode >>", page1.len()).as_bytes(),
            Some(&page1),
        );
        obj(
            6,
            format!("<< /Length {} >>", page2.len()).as_bytes(),
            Some(&page2),
        );
        obj(
            8,
            format!("<< /Length {} >>", cmap.len()).as_bytes(),
            Some(&cmap),
        );
        // Pages, fonts and the page objects live in a compressed object stream.
        let objects = [
            (2, "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 /Resources << /Font << /F1 7 0 R /F2 9 0 R >> >> >>"),
            (3, "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>"),
            (5, "<< /Type /Page /Parent 2 0 R /Contents [6 0 R] >>"),
            (7, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"),
            (9, "<< /Type /Font /Subtype /Type0 /Encoding /Identity-H /ToUnicode 8 0 R >>"),
        ];
        let mut header = String::new();
        let mut body = String::new();
        for (id, text) in objects {
            header.push_str(&format!("{id} {} ", body.len()));
            body.push_str(text);
            body.push(' ');
        }
        let packed = deflate(format!("{header}{body}").as_bytes());
        obj(
            10,
            format!(
                "<< /Type /ObjStm /N 5 /First {} /Length {} /Filter /FlateDecode >>",
                header.len(),
                packed.len()
            )
            .as_bytes(),
            Some(&packed),
        );
        pdf.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");
        pdf
    }

    #[test]
    fn reads_pdf_text_through_fonts_and_object_streams() {
        let (text, pages) = pdf_text(&sample_pdf()).unwrap();
        assert_eq!(pages, 2);
        let text = tidy(&text);
        assert!(
            text.contains("Quarterly report: sales grew (a lot)"),
            "{text}"
        );
        assert!(text.contains("Second line"), "{text}");
        assert!(text.contains("مر"), "{text}");
        let first = text.find("Quarterly").unwrap();
        assert!(text.find("مر").unwrap() > first, "pages keep their order");
        let mut locked = sample_pdf();
        let end = locked.len() - 6;
        locked.splice(end..end, b"/Encrypt 11 0 R\n".iter().copied());
        assert!(pdf_text(&locked).unwrap_err().contains("password"));
        assert!(pdf_text(b"not a pdf").is_err());
    }

    #[test]
    fn reads_word_text_from_the_zip() {
        let xml = r#"<?xml version="1.0"?><w:document><w:body><w:p><w:r><w:t>Hello &amp; welcome</w:t></w:r><w:r><w:tab/><w:t xml:space="preserve"> to Buzu</w:t></w:r></w:p><w:p><w:r><w:t>Next</w:t><w:br/><w:t>line &#x41;</w:t></w:r></w:p></w:body></w:document>"#;
        assert_eq!(
            word_xml_text(xml),
            "Hello & welcome\t to Buzu\nNext\nline A\n"
        );
        // A one-file ZIP (deflated) holding word/document.xml.
        let name = b"word/document.xml";
        let packed = miniz_oxide::deflate::compress_to_vec(xml.as_bytes(), 6);
        let mut zip = vec![];
        zip.extend_from_slice(&[0x50, 0x4B, 0x03, 0x04, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&[0; 4]); // crc (unchecked)
        zip.extend_from_slice(&(packed.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(xml.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(name);
        zip.extend_from_slice(&packed);
        let central = zip.len();
        zip.extend_from_slice(&[0x50, 0x4B, 0x01, 0x02, 20, 0, 20, 0, 0, 0, 8, 0, 0, 0, 0, 0]);
        zip.extend_from_slice(&[0; 4]);
        zip.extend_from_slice(&(packed.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(xml.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&[0; 12]);
        zip.extend_from_slice(&0u32.to_le_bytes());
        zip.extend_from_slice(name);
        let size = zip.len() - central;
        zip.extend_from_slice(&[0x50, 0x4B, 0x05, 0x06, 0, 0, 0, 0, 1, 0, 1, 0]);
        zip.extend_from_slice(&(size as u32).to_le_bytes());
        zip.extend_from_slice(&(central as u32).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        assert!(docx_text(&zip).unwrap().starts_with("Hello & welcome"));
        assert!(zip_entry(&zip, "word/missing.xml").is_err());
        assert!(docx_text(b"PK nothing").is_err());
    }

    #[test]
    fn decodes_text_files_and_splits_long_text() {
        assert_eq!(decode_text(b"\xEF\xBB\xBFhi"), "hi");
        assert_eq!(decode_text(&[0xFF, 0xFE, b'h', 0, b'i', 0]), "hi");
        assert_eq!(decode_text(b"caf\xE9 \x80"), "café €");
        assert_eq!(tidy("  a   b \n\n\n\n c  "), "a b\n\nc");
        let text = "word ".repeat(1000);
        let (parts, more) = chunks(&text, 1000, 3);
        assert_eq!(parts.len(), 3);
        assert!(more && parts.iter().all(|p| p.len() <= 1000 && !p.ends_with(' ')));
        let (parts, more) = chunks("short", 1000, 3);
        assert_eq!((parts, more), (vec!["short".to_string()], false));
        assert!(supported(Path::new("a.PDF")) && !supported(Path::new("a.doc")));
    }

    /// Manual check against real files: BUZU_DOCS="a.pdf;b.docx" cargo test -- --ignored
    #[test]
    #[ignore]
    fn reads_real_documents() {
        for path in std::env::var("BUZU_DOCS").unwrap_or_default().split(';') {
            match extract(Path::new(path)) {
                Ok(e) => println!(
                    "{path}: {} pages, {} chars, {} letters",
                    e.pages,
                    e.text.chars().count(),
                    e.text.chars().filter(|c| c.is_alphabetic()).count()
                ),
                Err(error) => println!("{path}: {error}"),
            }
        }
    }
}
