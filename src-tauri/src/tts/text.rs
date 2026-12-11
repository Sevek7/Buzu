//! Text side of Buzu's voice: what to say (markdown and code removed, numbers,
//! times and symbols spelled out), where sentences end in a streaming reply,
//! and English words turned into Kokoro's phoneme symbols. Pure and tested; the
//! worker process supplies the pronouncing dictionary.
use std::collections::HashMap;

// ---------- Sentences from a streaming reply ----------

/// Splits streamed text into speakable sentences as soon as each one ends.
/// Code blocks are skipped: they are for reading, not hearing.
#[derive(Default)]
pub struct Sentences {
    buffer: String,
    in_code: bool,
    sent: usize,
}
impl Sentences {
    pub fn push(&mut self, delta: &str) -> Vec<String> {
        self.buffer.push_str(delta);
        let mut out = vec![];
        loop {
            if self.in_code {
                let Some(end) = self.buffer.find("```") else {
                    // Keep a possible partial fence only.
                    let keep = self.buffer.len().saturating_sub(2);
                    let keep = (keep..=self.buffer.len())
                        .find(|i| self.buffer.is_char_boundary(*i))
                        .unwrap_or(self.buffer.len());
                    self.buffer.drain(..keep);
                    return out;
                };
                self.buffer.drain(..end + 3);
                self.in_code = false;
                continue;
            }
            let fence = self.buffer.find("```");
            let end = sentence_end(&self.buffer, self.sent == 0);
            // A display formula ($$…$$ or \[…\]) is said in one piece, even
            // across lines: wait for its end.
            let end = match end.map(|e| (e, math_end(&self.buffer, e))) {
                Some((_, Some(None))) => None,
                Some((_, Some(Some(close)))) => Some(close),
                Some((e, None)) => Some(e),
                None => None,
            };
            match (fence, end) {
                (Some(f), e) if e.is_none_or(|e| f < e) => {
                    let before: String = self.buffer.drain(..f + 3).collect();
                    self.emit(&before[..f], &mut out);
                    self.in_code = true;
                }
                (_, Some(e)) => {
                    let sentence: String = self.buffer.drain(..e).collect();
                    self.emit(&sentence, &mut out);
                }
                _ => return out,
            }
        }
    }
    /// What is left when the reply ends.
    pub fn finish(&mut self) -> Vec<String> {
        let mut out = vec![];
        if !self.in_code {
            let rest = std::mem::take(&mut self.buffer);
            self.emit(&rest, &mut out);
        }
        self.buffer.clear();
        out
    }
    fn emit(&mut self, text: &str, out: &mut Vec<String>) {
        let spoken = speakable(text);
        if spoken.chars().any(char::is_alphanumeric) {
            self.sent += 1;
            out.push(spoken);
        }
    }
}

/// When `text[..end]` leaves a display formula open: Some(the byte index just
/// after its end), or Some(None) while its end hasn't arrived yet.
fn math_end(text: &str, end: usize) -> Option<Option<usize>> {
    let head = &text[..end];
    let (open, close) = if head.matches("$$").count() % 2 == 1 {
        (head.rfind("$$")?, "$$")
    } else if head.matches("\\[").count() > head.matches("\\]").count() {
        (head.rfind("\\[")?, "\\]")
    } else {
        return None;
    };
    Some(
        text[open + 2..]
            .find(close)
            .map(|i| open + 2 + i + close.len()),
    )
}

/// Byte index just after a finished sentence: end punctuation followed by
/// whitespace, or a line break. The first sentence may also end at a comma once
/// it is long, so Buzu starts talking sooner.
fn sentence_end(text: &str, first: bool) -> Option<usize> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (n, &(i, c)) in chars.iter().enumerate() {
        let next = chars.get(n + 1).map(|&(_, c)| c);
        if c == '\n' {
            if text[..i].trim().is_empty() {
                continue;
            }
            return Some(i + 1);
        }
        let next = next?;
        if !next.is_whitespace() {
            continue;
        }
        let long_enough = text[..i].chars().count() >= 60;
        if matches!(c, '.' | '!' | '?' | '…' | '؟') {
            // "e.g." and "Mr." are not sentence ends.
            let word = text[..i].rsplit(char::is_whitespace).next().unwrap_or("");
            if c == '.'
                && (word.chars().count() == 1
                    && word.chars().all(|c| c.is_alphabetic())
                    && word.chars().next().is_some_and(char::is_uppercase)
                    || ["e.g", "i.e", "etc", "vs", "Mr", "Mrs", "Ms", "Dr", "St"].contains(&word))
            {
                continue;
            }
            return Some(i + c.len_utf8());
        }
        if first && long_enough && matches!(c, ',' | ';' | ':') {
            return Some(i + 1);
        }
    }
    None
}

// ---------- What to say ----------

/// Removes markdown, links, emoji and other things that shouldn't be read out.
pub fn speakable(text: &str) -> String {
    let text = &without_math(text);
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    // [label](url) → label
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        match after.find("](").and_then(|close| {
            after[close + 2..]
                .find(')')
                .map(|end| (close, close + 2 + end))
        }) {
            Some((close, end)) => {
                out.push_str(&rest[..open]);
                out.push_str(&after[..close]);
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[..open + 1]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    let words: Vec<String> = out
        .split_whitespace()
        .map(|w| {
            if w.starts_with("http://") || w.starts_with("https://") || w.starts_with("www.") {
                "a link".to_owned()
            } else {
                w.to_owned()
            }
        })
        .collect();
    let joined = words.join(" ");
    let cleaned: String = joined
        .chars()
        .filter(|c| !matches!(c, '*' | '#' | '`' | '_' | '~' | '>' | '|') && !is_emoji(*c))
        .collect();
    let cleaned = cleaned.replace(" - ", ", ");
    let cleaned = cleaned.trim_start_matches(|c: char| c == '-' || c == '•' || c.is_whitespace());
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Replaces LaTeX math ($…$, $$…$$, \(…\), \[…\]) with words: "6 \times 6 = 36"
/// becomes "6 times 6 equals 36". A "$" used for money ("$5 and $10") is not
/// math: the opening "$" must not be followed by a space, the closing one not
/// preceded by a space nor followed by a digit.
fn without_math(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let found = [("$$", "$$"), ("\\[", "\\]"), ("\\(", "\\)"), ("$", "$")]
            .iter()
            .filter_map(|(open, close)| rest.find(open).map(|i| (i, *open, *close)))
            .min_by_key(|(i, open, _)| (*i, std::cmp::Reverse(open.len())));
        let Some((start, open, close)) = found else {
            out.push_str(rest);
            return out;
        };
        let body_start = start + open.len();
        let end = rest[body_start..].find(close).map(|e| body_start + e);
        let valid = end.is_some_and(|end| {
            if open != "$" {
                return true;
            }
            let body = &rest[body_start..end];
            !body.is_empty()
                && !body.starts_with(char::is_whitespace)
                && !body.ends_with(char::is_whitespace)
                && !rest[end + 1..].starts_with(|c: char| c.is_ascii_digit())
                && !body.contains('\n')
        });
        match (end, valid) {
            (Some(end), true) => {
                out.push_str(&rest[..start]);
                out.push(' ');
                out.push_str(&spoken_math(&rest[body_start..end]));
                out.push(' ');
                rest = &rest[end + close.len()..];
            }
            _ => {
                out.push_str(&rest[..body_start]);
                rest = &rest[body_start..];
            }
        }
    }
}

/// Reads a LaTeX expression as words.
pub fn spoken_math(expr: &str) -> String {
    // The first group after a command: "\frac{a}{b}" → ("a", rest after it).
    fn group(s: &str) -> Option<(&str, &str)> {
        let s = s.trim_start();
        if !s.starts_with('{') {
            let c = s.chars().next()?;
            return Some((&s[..c.len_utf8()], &s[c.len_utf8()..]));
        }
        let mut depth = 0;
        for (i, c) in s.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((&s[1..i], &s[i + 1..]));
                    }
                }
                _ => {}
            }
        }
        None
    }
    let mut out = String::new();
    let mut rest = expr;
    while let Some(c) = rest.chars().next() {
        match c {
            '\\' => {
                let name: String = rest[1..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphabetic())
                    .collect();
                let after = &rest[1 + name.len()..];
                match name.as_str() {
                    "frac" | "dfrac" | "tfrac" => {
                        if let Some((top, r)) = group(after) {
                            if let Some((bottom, r)) = group(r) {
                                out.push_str(&format!(
                                    " {} over {} ",
                                    spoken_math(top),
                                    spoken_math(bottom)
                                ));
                                rest = r;
                                continue;
                            }
                        }
                        rest = after;
                    }
                    "sqrt" => {
                        if let Some((inner, r)) = group(after) {
                            out.push_str(&format!(" the square root of {} ", spoken_math(inner)));
                            rest = r;
                        } else {
                            rest = after;
                        }
                    }
                    "text" | "mathrm" | "textbf" | "mathbf" | "operatorname" | "boxed" => {
                        if let Some((inner, r)) = group(after) {
                            out.push(' ');
                            out.push_str(&if name == "boxed" {
                                spoken_math(inner)
                            } else {
                                inner.to_string()
                            });
                            out.push(' ');
                            rest = r;
                        } else {
                            rest = after;
                        }
                    }
                    _ => {
                        let word = match name.as_str() {
                            "times" | "cdot" | "ast" => " times ",
                            "div" => " divided by ",
                            "pm" => " plus or minus ",
                            "le" | "leq" => " is less than or equal to ",
                            "ge" | "geq" => " is greater than or equal to ",
                            "neq" | "ne" => " is not equal to ",
                            "approx" => " is about ",
                            "pi" => " pi ",
                            "infty" => " infinity ",
                            "degree" | "circ" => " degrees ",
                            "percent" => " percent ",
                            "alpha" | "beta" | "gamma" | "theta" | "lambda" | "sigma" | "mu"
                            | "delta" | "omega" => {
                                out.push(' ');
                                out.push_str(&name);
                                out.push(' ');
                                ""
                            }
                            _ if name.is_empty() => {
                                // "\%", "\," and other escaped symbols.
                                if let Some(r) = after.strip_prefix('%') {
                                    rest = r;
                                    out.push_str(" percent ");
                                    continue;
                                }
                                " "
                            }
                            _ => " ",
                        };
                        out.push_str(word);
                        rest = if name.is_empty() {
                            &after[after.chars().next().map_or(0, char::len_utf8)..]
                        } else {
                            after
                        };
                    }
                }
            }
            '^' => {
                let Some((power, r)) = group(&rest[1..]) else {
                    rest = &rest[1..];
                    continue;
                };
                out.push_str(match power.trim() {
                    "2" => " squared ",
                    "3" => " cubed ",
                    _ => "",
                });
                if !matches!(power.trim(), "2" | "3") {
                    out.push_str(&format!(" to the power of {} ", spoken_math(power)));
                }
                rest = r;
            }
            '_' => {
                if let Some((sub, r)) = group(&rest[1..]) {
                    out.push_str(&format!(" sub {} ", spoken_math(sub)));
                    rest = r;
                } else {
                    rest = &rest[1..];
                }
            }
            '=' => {
                out.push_str(" equals ");
                rest = &rest[1..];
            }
            '+' => {
                out.push_str(" plus ");
                rest = &rest[1..];
            }
            '-' | '−' => {
                out.push_str(" minus ");
                rest = &rest[c.len_utf8()..];
            }
            '/' => {
                out.push_str(" divided by ");
                rest = &rest[1..];
            }
            '<' => {
                out.push_str(" is less than ");
                rest = &rest[1..];
            }
            '>' => {
                out.push_str(" is greater than ");
                rest = &rest[1..];
            }
            '×' | '·' => {
                out.push_str(" times ");
                rest = &rest[c.len_utf8()..];
            }
            '{' | '}' | '&' => {
                out.push(' ');
                rest = &rest[1..];
            }
            _ => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_emoji(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0xFE0F | 0x200D | 0x2B00..=0x2BFF)
}

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

pub fn number_words(n: u64) -> String {
    match n {
        0..=19 => ONES[n as usize].into(),
        20..=99 => {
            let t = TENS[(n / 10) as usize];
            if n.is_multiple_of(10) {
                t.into()
            } else {
                format!("{t} {}", ONES[(n % 10) as usize])
            }
        }
        100..=999 => {
            let h = format!("{} hundred", ONES[(n / 100) as usize]);
            if n.is_multiple_of(100) {
                h
            } else {
                format!("{h} {}", number_words(n % 100))
            }
        }
        _ => {
            for (size, name) in [
                (1_000_000_000_000u64, "trillion"),
                (1_000_000_000, "billion"),
                (1_000_000, "million"),
                (1_000, "thousand"),
            ] {
                if n >= size {
                    let head = format!("{} {name}", number_words(n / size));
                    return if n.is_multiple_of(size) {
                        head
                    } else {
                        format!("{head} {}", number_words(n % size))
                    };
                }
            }
            unreachable!()
        }
    }
}

fn year_words(n: u64) -> String {
    if (2000..=2009).contains(&n) {
        return number_words(n);
    }
    let (a, b) = (n / 100, n % 100);
    match b {
        0 => format!("{} hundred", number_words(a)),
        1..=9 => format!("{} oh {}", number_words(a), number_words(b)),
        _ => format!("{} {}", number_words(a), number_words(b)),
    }
}

fn ordinal(words: String) -> String {
    let (head, last) = match words.rsplit_once(' ') {
        Some((h, l)) => (format!("{h} "), l.to_owned()),
        None => (String::new(), words),
    };
    let last = match last.as_str() {
        "one" => "first".into(),
        "two" => "second".into(),
        "three" => "third".into(),
        "five" => "fifth".into(),
        "eight" => "eighth".into(),
        "nine" => "ninth".into(),
        "twelve" => "twelfth".into(),
        l if l.ends_with('y') => format!("{}ieth", &l[..l.len() - 1]),
        l => format!("{l}th"),
    };
    format!("{head}{last}")
}

/// Spells out numbers, clock times, percentages and common symbols.
pub fn spell_out(text: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || chars[i] == ','
                        && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())
                        && i + 3 < chars.len() + 1)
            {
                i += 1;
            }
            let digits: String = chars[start..i].iter().filter(|c| **c != ',').collect();
            let value: u64 = digits.parse().unwrap_or(0);
            // Clock time 5:42
            if chars.get(i) == Some(&':')
                && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())
                && chars.get(i + 2).is_some_and(|d| d.is_ascii_digit())
                && value < 24
            {
                let minutes = (chars[i + 1] as u64 - 48) * 10 + (chars[i + 2] as u64 - 48);
                i += 3;
                out.push_str(&number_words(value));
                match minutes {
                    0 => {
                        let next: String = chars[i..].iter().collect();
                        let marker = next.trim_start().to_lowercase();
                        if !(marker.starts_with("am")
                            || marker.starts_with("pm")
                            || marker.starts_with("a.m")
                            || marker.starts_with("p.m"))
                        {
                            out.push_str(" o'clock");
                        }
                    }
                    1..=9 => {
                        out.push_str(" oh ");
                        out.push_str(&number_words(minutes));
                    }
                    _ => {
                        out.push(' ');
                        out.push_str(&number_words(minutes));
                    }
                }
                continue;
            }
            // Decimal 2.5
            if chars.get(i) == Some(&'.') && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit()) {
                out.push_str(&number_words(value));
                out.push_str(" point");
                i += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    out.push(' ');
                    out.push_str(ONES[(chars[i] as u8 - b'0') as usize]);
                    i += 1;
                }
                continue;
            }
            let suffix: String = chars[i..chars.len().min(i + 2)]
                .iter()
                .collect::<String>()
                .to_lowercase();
            if ["st", "nd", "rd", "th"].contains(&suffix.as_str())
                && !chars.get(i + 2).is_some_and(|c| c.is_alphabetic())
            {
                out.push_str(&ordinal(number_words(value)));
                i += 2;
                continue;
            }
            if digits.len() == 4
                && (1100..=2099).contains(&value)
                && !chars[start..i].contains(&',')
            {
                out.push_str(&year_words(value));
            } else if digits.len() > 15 {
                for d in digits.chars() {
                    out.push_str(ONES[(d as u8 - b'0') as usize]);
                    out.push(' ');
                }
            } else {
                out.push_str(&number_words(value));
            }
            // "5pm" → "five p m"
            if chars.get(i).is_some_and(|c| c.is_alphabetic()) {
                out.push(' ');
            }
            continue;
        }
        match c {
            '%' => out.push_str(" percent"),
            '&' => out.push_str(" and "),
            '+' => out.push_str(" plus "),
            '=' => out.push_str(" equals "),
            '@' => out.push_str(" at "),
            '$' => out.push_str(" dollars "),
            '°' => out.push_str(" degrees"),
            '/' => out.push(' '),
            _ => out.push(c),
        }
        i += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------- Pronunciation ----------

/// Words the dictionary doesn't know but Buzu says often.
const EXTRA: [(&str, &str); 6] = [
    ("buzu", "bˈuzu"),
    ("buzu's", "bˈuzuz"),
    ("ollama", "olˈɑmə"),
    ("qwen", "kwˈɛn"),
    ("wi-fi", "wˈIfI"),
    ("ok", "ˌOkˈA"),
];

/// Kokoro's English dictionary: word → phoneme symbols (spaces removed).
pub fn parse_lexicon(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::with_capacity(180_000);
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if let Some(word) = parts.next() {
            let phones: String = parts.collect();
            if !phones.is_empty() {
                map.entry(word.to_lowercase()).or_insert(phones);
            }
        }
    }
    for (word, phones) in EXTRA {
        map.insert(word.into(), phones.into());
    }
    map
}

const VOICELESS: [char; 6] = ['p', 't', 'k', 'f', 'θ', 'ʧ'];
const SIBILANT: [char; 5] = ['s', 'z', 'ʃ', 'ʒ', 'ʤ'];

fn plural(stem: &str) -> String {
    match stem.chars().last() {
        Some(c) if SIBILANT.contains(&c) || stem.ends_with('ʧ') => format!("{stem}ɪz"),
        Some(c) if VOICELESS.contains(&c) => format!("{stem}s"),
        _ => format!("{stem}z"),
    }
}

fn past(stem: &str) -> String {
    match stem.chars().last() {
        Some('t' | 'd') => format!("{stem}ɪd"),
        Some(c) if VOICELESS.contains(&c) || SIBILANT[..1].contains(&c) || c == 'ʃ' => {
            format!("{stem}t")
        }
        _ => format!("{stem}d"),
    }
}

const LETTERS: [&str; 26] = [
    "ˈA",
    "bˈi",
    "sˈi",
    "dˈi",
    "ˈi",
    "ˈɛf",
    "ʤˈi",
    "ˈAʧ",
    "ˈI",
    "ʤˈA",
    "kˈA",
    "ˈɛl",
    "ˈɛm",
    "ˈɛn",
    "ˈO",
    "pˈi",
    "kjˈu",
    "ˈɑɹ",
    "ˈɛs",
    "tˈi",
    "jˈu",
    "vˈi",
    "dˈʌbəlju",
    "ˈɛks",
    "wˈI",
    "zˈi",
];

/// Phonemes for one word: dictionary, common endings, two-word compounds,
/// spelled-out short acronyms, then simple spelling rules.
pub fn word(word: &str, lexicon: &HashMap<String, String>) -> String {
    let original = word;
    let w = word.to_lowercase();
    // "PDFs", "URLs": a plural acronym is spelled, then a "z".
    if let Some(stem) = original.strip_suffix('s') {
        if (2..=5).contains(&stem.len()) && stem.chars().all(|c| c.is_ascii_uppercase()) {
            let letters: String = stem
                .chars()
                .map(|c| LETTERS[(c as u8 - b'A') as usize])
                .collect();
            return format!("{letters}z");
        }
    }
    if let Some(p) = lexicon.get(&w) {
        return p.clone();
    }
    let known = |s: &str| lexicon.get(s).cloned();
    if let Some(stem) = w.strip_suffix("'s") {
        if let Some(p) = known(stem) {
            return plural(&p);
        }
    }
    if let Some(stem) = w.strip_suffix("es") {
        if let Some(p) = known(stem) {
            return format!("{p}ɪz");
        }
    }
    if let Some(stem) = w.strip_suffix('s') {
        if let Some(p) = known(stem) {
            return plural(&p);
        }
        if let Some(stem) = stem.strip_suffix("ie").map(|s| format!("{s}y")) {
            if let Some(p) = known(&stem) {
                return plural(&p);
            }
        }
    }
    if let Some(stem) = w.strip_suffix("ing") {
        for s in [
            stem.to_owned(),
            format!("{stem}e"),
            stem[..stem.len().saturating_sub(1)].to_owned(),
        ] {
            if let Some(p) = known(&s) {
                return format!("{p}ɪŋ");
            }
        }
    }
    if let Some(stem) = w.strip_suffix("ed") {
        for s in [
            stem.to_owned(),
            format!("{stem}e"),
            stem[..stem.len().saturating_sub(1)].to_owned(),
        ] {
            if let Some(p) = known(&s) {
                return past(&p);
            }
        }
    }
    for (suffix, sound) in [
        ("ly", "li"),
        ("ers", "əɹz"),
        ("er", "əɹ"),
        ("ness", "nəs"),
        ("ful", "fəl"),
    ] {
        if let Some(stem) = w.strip_suffix(suffix) {
            if let Some(p) = known(stem) {
                return format!("{p}{sound}");
            }
        }
    }
    if w.contains('-') {
        return w
            .split('-')
            .filter(|p| !p.is_empty())
            .map(|p| self::word(p, lexicon))
            .collect::<Vec<_>>()
            .join(" ");
    }
    // Two dictionary words run together ("taskbar").
    for split in (3..w.len().saturating_sub(2)).rev() {
        if !w.is_char_boundary(split) {
            continue;
        }
        if let (Some(a), Some(b)) = (known(&w[..split]), known(&w[split..])) {
            return format!("{a}{}", b.replace('ˈ', "ˌ"));
        }
    }
    let letters = original.chars().count();
    if letters <= 4 && original.chars().all(|c| c.is_ascii_uppercase()) && letters > 1 {
        return original
            .chars()
            .map(|c| LETTERS[(c as u8 - b'A') as usize])
            .collect::<Vec<_>>()
            .join("");
    }
    spelled(&w)
}

/// Rough English spelling-to-sound rules for names and new words.
pub fn spelled(word: &str) -> String {
    let w: Vec<char> = word.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    let n = w.len();
    if n == 0 {
        return String::new();
    }
    if n == 1 {
        return LETTERS[(w[0] as u8 - b'a') as usize].into();
    }
    // A final silent e makes the vowel before it long ("time", "note").
    let silent_e =
        n > 3 && w[n - 1] == 'e' && !"aeiou".contains(w[n - 2]) && "aeiouy".contains(w[n - 3]);
    let end = if silent_e { n - 1 } else { n };
    let mut out = String::new();
    let mut stressed = false;
    let mut i = 0;
    let at = |i: usize| w.get(i).copied().unwrap_or(' ');
    while i < end {
        let rest: String = w[i..end].iter().collect();
        let mut vowel = |out: &mut String, sound: &str| {
            if !stressed {
                out.push('ˈ');
                stressed = true;
            }
            out.push_str(sound);
        };
        let groups: [(&str, &str, bool); 24] = [
            ("tch", "ʧ", false),
            ("igh", "I", true),
            ("sh", "ʃ", false),
            ("ch", "ʧ", false),
            ("th", "θ", false),
            ("ph", "f", false),
            ("ck", "k", false),
            ("ng", "ŋ", false),
            ("qu", "kw", false),
            ("wh", "w", false),
            ("ee", "i", true),
            ("ea", "i", true),
            ("oo", "u", true),
            ("ou", "W", true),
            ("ow", "O", true),
            ("ai", "A", true),
            ("ay", "A", true),
            ("oi", "Y", true),
            ("oy", "Y", true),
            ("au", "ɔ", true),
            ("aw", "ɔ", true),
            ("ie", "i", true),
            ("oa", "O", true),
            ("ue", "u", true),
        ];
        if let Some((g, sound, is_vowel)) = groups.iter().find(|(g, _, _)| rest.starts_with(g)) {
            if *is_vowel {
                vowel(&mut out, sound);
            } else {
                out.push_str(sound);
            }
            i += g.len();
            continue;
        }
        let c = w[i];
        let long = silent_e && i == end - 2;
        let sound: &str = match c {
            'a' if long => "A",
            'e' if long => "i",
            'i' if long => "I",
            'o' if long => "O",
            'u' if long => "u",
            'a' => "æ",
            'e' if i == end - 1 && end == n && n > 2 => "i",
            'e' => "ɛ",
            'i' => "ɪ",
            'o' if i == end - 1 => "O",
            'o' => "ɑ",
            'u' => "u",
            'y' if i == 0 => "j",
            'y' => "i",
            'c' if matches!(at(i + 1), 'e' | 'i' | 'y') => "s",
            'c' => "k",
            'g' if matches!(at(i + 1), 'e' | 'i') && i + 1 < end => "ʤ",
            'g' => "ɡ",
            'j' => "ʤ",
            'x' => "ks",
            'r' => "ɹ",
            'q' => "k",
            other => {
                if i > 0 && w[i - 1] == other {
                    i += 1;
                    continue;
                }
                out.push(other);
                i += 1;
                continue;
            }
        };
        if "aeiouy".contains(c) && !(c == 'y' && i == 0) {
            vowel(&mut out, sound);
        } else {
            out.push_str(sound);
        }
        i += 1;
    }
    out
}

/// One sentence as Kokoro phoneme symbols: words joined by spaces, with the
/// punctuation Kokoro uses for pauses and intonation.
pub fn phonemes(sentence: &str, lexicon: &HashMap<String, String>) -> String {
    let text = spell_out(sentence);
    let mut out = String::new();
    let mut current = String::new();
    let flush = |current: &mut String, out: &mut String| {
        let token = current.trim_matches('\'');
        if !token.is_empty() {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            out.push_str(&word(token, lexicon));
        }
        current.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() || c == '\'' || c == '’' || (c == '-' && !current.is_empty()) {
            current.push(if c == '’' { '\'' } else { c });
            continue;
        }
        flush(&mut current, &mut out);
        let mark = match c {
            ',' | ';' | ':' | '.' | '!' | '?' | '…' => Some(c),
            '—' | '–' => Some('—'),
            '"' | '“' | '”' => Some('"'),
            '(' | ')' => Some(','),
            _ => None,
        };
        if let Some(mark) = mark {
            while out.ends_with(' ') {
                out.pop();
            }
            if !out.is_empty() && !out.ends_with(mark) {
                out.push(mark);
            }
        }
    }
    flush(&mut current, &mut out);
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lexicon() -> HashMap<String, String> {
        parse_lexicon(
            "hello h ə l ˈ O\nminute m ˈ ɪ n ə t\nit's ɪ t s\nfive f ˈ I v\nforty f ˈ ɔ ɹ t i\ntwo t ˈ u\np p ˈ i\nm ˈ ɛ m\nwork w ˈ ɜ ɹ k\ntask t ˈ æ s k\nbar b ˈ ɑ ɹ\nplay p l ˈ A\nmatch m ˈ æ ʧ\nstop s t ˈ ɑ p\nlove l ˈ ʌ v\nI ˈ I\nam æ m\n",
        )
    }
    #[test]
    fn known_words_endings_and_buzu() {
        let l = lexicon();
        assert_eq!(word("Hello", &l), "həlˈO");
        assert_eq!(word("Buzu", &l), "bˈuzu");
        assert_eq!(word("minutes", &l), "mˈɪnəts");
        assert_eq!(word("plays", &l), "plˈAz");
        assert_eq!(word("matches", &l), "mˈæʧɪz");
        assert_eq!(word("working", &l), "wˈɜɹkɪŋ");
        assert_eq!(word("stopped", &l), "stˈɑpt");
        assert_eq!(word("loved", &l), "lˈʌvd");
        assert_eq!(word("taskbar", &l), "tˈæskbˌɑɹ");
        assert_eq!(word("PDF", &l), "pˈidˈiˈɛf");
        assert_eq!(word("PDFs", &l), "pˈidˈiˈɛfz");
        assert!(!word("Spotify", &l).is_empty());
        assert!(word("Spotify", &l).contains('ˈ'));
    }
    #[test]
    fn numbers_times_and_symbols_are_spelled_out() {
        assert_eq!(spell_out("It's 5:42 PM."), "It's five forty two PM.");
        assert_eq!(spell_out("at 10:00"), "at ten o'clock");
        assert_eq!(spell_out("5:00 pm"), "five pm");
        assert_eq!(spell_out("9:05"), "nine oh five");
        assert_eq!(spell_out("volume 40%"), "volume forty percent");
        assert_eq!(
            spell_out("Today is 9 December 2026."),
            "Today is nine December twenty twenty six."
        );
        assert_eq!(
            spell_out("1,250 files"),
            "one thousand two hundred fifty files"
        );
        assert_eq!(spell_out("2.5 GB"), "two point five GB");
        assert_eq!(spell_out("the 3rd time"), "the third time");
        assert_eq!(spell_out("5pm"), "five pm");
        assert_eq!(number_words(101), "one hundred one");
        assert_eq!(number_words(2_000_015), "two million fifteen");
    }
    #[test]
    fn sentences_and_punctuation_become_phonemes() {
        let l = lexicon();
        assert_eq!(phonemes("Hello, Buzu!", &l), "həlˈO, bˈuzu!");
        assert_eq!(phonemes("Five minutes.", &l), "fˈIv mˈɪnəts.");
    }
    #[test]
    fn markdown_links_and_emoji_are_not_read_out() {
        assert_eq!(
            speakable("**Sure!** Here's the [docs](https://x.y/z) 😊"),
            "Sure! Here's the docs"
        );
        assert_eq!(speakable("- First item"), "First item");
        assert_eq!(speakable("See https://example.com now"), "See a link now");
    }
    #[test]
    fn math_is_read_as_words() {
        assert_eq!(speakable("* $6 \\times 6 = 36$"), "6 times 6 equals 36");
        assert_eq!(speakable("$$ 36 + 36 = 72 $$"), "36 plus 36 equals 72");
        assert_eq!(speakable("### ✅ Final Answer: **72**"), "Final Answer: 72");
        assert_eq!(
            speakable("So \\(\\frac{1}{2} x^2\\) and \\[\\sqrt{9} = 3\\]"),
            "So 1 over 2 x squared and the square root of 9 equals 3"
        );
        assert_eq!(speakable("It costs $5 and $10."), "It costs $5 and $10.");
        assert_eq!(
            spoken_math("a^{10} - b_1"),
            "a to the power of 10 minus b sub 1"
        );
        assert_eq!(spoken_math("50\\%"), "50 percent");
        let mut s = Sentences::default();
        let mut said = s.push("**Step 3:**\n$$\n36 + 36 = 72\n$$\nDone. ");
        said.extend(s.finish());
        assert_eq!(said, vec!["Step 3:", "36 plus 36 equals 72", "Done."]);
    }
    #[test]
    fn streamed_text_is_spoken_sentence_by_sentence() {
        let mut s = Sentences::default();
        assert!(s.push("Hi the").is_empty());
        assert_eq!(s.push("re! How are"), vec!["Hi there!"]);
        assert_eq!(s.push(" you? I'm"), vec!["How are you?"]);
        assert!(s.push(" fine, e.g. good").is_empty());
        let mut time = Sentences::default();
        assert_eq!(time.push("It's 5:42 PM. Have a"), vec!["It's 5:42 PM."]);
        assert_eq!(s.finish(), vec!["I'm fine, e.g. good"]);
        let mut code = Sentences::default();
        let mut said = code.push("Try this:\n```rust\nfn main() {}\n```\nThat's it. ");
        said.extend(code.finish());
        assert_eq!(said, vec!["Try this:", "That's it."]);
        // A long first sentence starts at its first comma.
        let mut long = Sentences::default();
        let said = long.push(
            "Well, there are quite a few things we could look at together today, for example ",
        );
        assert_eq!(
            said,
            vec!["Well, there are quite a few things we could look at together today,"]
        );
        // Version numbers and decimals don't split.
        let mut n = Sentences::default();
        assert!(n.push("Version 2.5 is").is_empty());
    }
}
