//! Buzu's memory: things the user asked him to remember ("Buzu, remember that
//! I prefer short answers", or Remember this on a chat message). Opt-in (off
//! until turned on), at most 50 short notes, encrypted for this Windows user
//! (DPAPI) in `memory.bin`, and given only to local models: the few notes that
//! relate to the message (or the newest ones), never under Privacy Shield. A
//! reply that used memory says so. Settings → About You → Memory lists, edits
//! and deletes them. Replaces the earlier plain-text notes in context.json,
//! which are moved here once.

use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

const MAX_ITEMS: usize = 50;
const MAX_TEXT: usize = 200;
/// Notes given to one reply.
const PER_REPLY: usize = 6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Item {
    pub id: u64,
    pub text: String,
    pub created: u64,
    #[serde(default)]
    pub used: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Stored {
    pub enabled: bool,
    pub next_id: u64,
    pub items: Vec<Item>,
}

/// A note as typed: one line, trimmed, bounded, not empty.
pub(crate) fn clean(text: &str) -> Result<String, String> {
    let text = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>();
    let text = text
        .trim_matches(|c: char| c == '"' || c == '“' || c == '”' || c == '.' || c.is_whitespace())
        .to_string();
    if text.is_empty() {
        return Err("Tell me what to remember".into());
    }
    if text.chars().count() > MAX_TEXT {
        return Err(format!("Keep a memory under {MAX_TEXT} characters"));
    }
    Ok(text)
}

fn words(text: &str) -> Vec<String> {
    const SKIP: [&str; 30] = [
        "that", "this", "with", "have", "from", "what", "your", "about", "when", "they", "them",
        "will", "would", "like", "the", "and", "you", "are", "for", "was", "but", "not", "can",
        "has", "how", "who", "why", "should", "new", "its",
    ];
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 3 && !SKIP.contains(w))
        .map(|w| w.trim_end_matches('s').to_string())
        .collect()
}

impl Stored {
    /// The notes for one reply: those sharing words with the message first,
    /// then the newest, at most six. Returns their ids.
    pub(crate) fn pick(&self, message: &str) -> Vec<u64> {
        if !self.enabled {
            return vec![];
        }
        let asked = words(message);
        let mut scored: Vec<(usize, usize, u64)> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let mine = words(&item.text);
                let score = mine.iter().filter(|w| asked.contains(w)).count();
                (score, i, item.id)
            })
            .collect();
        // Higher score first, then newer (later in the list).
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        scored
            .into_iter()
            .take(PER_REPLY)
            .map(|(_, _, id)| id)
            .collect()
    }
    pub(crate) fn add(&mut self, text: &str, now: u64) -> Result<Item, String> {
        let text = clean(text)?;
        if let Some(same) = self
            .items
            .iter()
            .find(|i| i.text.eq_ignore_ascii_case(&text))
        {
            return Ok(same.clone());
        }
        if self.items.len() >= MAX_ITEMS {
            return Err(format!(
                "I can keep {MAX_ITEMS} memories. Delete one in Settings → About You first"
            ));
        }
        self.next_id = self.next_id.max(1);
        let item = Item {
            id: self.next_id,
            text,
            created: now,
            used: 0,
        };
        self.next_id += 1;
        self.items.push(item.clone());
        Ok(item)
    }
    pub(crate) fn edit(&mut self, id: u64, text: &str) -> Result<(), String> {
        let text = clean(text)?;
        let item = self
            .items
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or("That memory isn't there anymore")?;
        item.text = text;
        Ok(())
    }
    /// The one memory a spoken "forget …" means, if exactly one matches.
    pub(crate) fn find_one(&self, what: &str) -> Result<u64, String> {
        let asked = words(what);
        let matches: Vec<&Item> = self
            .items
            .iter()
            .filter(|i| {
                let mine = words(&i.text);
                !asked.is_empty() && asked.iter().all(|w| mine.contains(w))
            })
            .collect();
        match matches.as_slice() {
            [one] => Ok(one.id),
            [] => Err("I don't remember anything like that".into()),
            _ => Err(
                "That matches more than one memory. Delete the right one in Settings → About You"
                    .into(),
            ),
        }
    }
}

pub(crate) struct Service {
    file: PathBuf,
    stored: Mutex<Stored>,
    problem: Mutex<Option<String>>,
}

impl Service {
    pub(crate) fn new(root: PathBuf) -> Self {
        let file = root.join("memory.bin");
        let (stored, problem) = match std::fs::read(&file) {
            Err(_) => (Stored::default(), None),
            Ok(bytes) => match crate::chat::secrets::crypt(&bytes, false)
                .ok()
                .and_then(|plain| serde_json::from_slice::<Stored>(&plain).ok())
                .filter(|s| s.items.len() <= MAX_ITEMS)
            {
                Some(s) => (s, None),
                None => (
                    Stored::default(),
                    Some("Buzu's memory file couldn't be read (it is encrypted for your Windows account). Saving a new memory replaces it.".into()),
                ),
            },
        };
        Self {
            file,
            stored: Mutex::new(stored),
            problem: Mutex::new(problem),
        }
    }
    fn save(&self, stored: &Stored) -> Result<(), String> {
        let plain = serde_json::to_vec(stored).map_err(|_| "Buzu couldn't save his memory")?;
        let sealed = crate::chat::secrets::crypt(&plain, true)?;
        let temp = self.file.with_extension("tmp");
        std::fs::write(&temp, sealed)
            .and_then(|_| std::fs::rename(&temp, &self.file))
            .map_err(|_| "Buzu couldn't save his memory".to_string())?;
        *self.problem.lock().unwrap() = None;
        Ok(())
    }
    fn change<T>(&self, f: impl FnOnce(&mut Stored) -> Result<T, String>) -> Result<T, String> {
        let mut stored = self.stored.lock().unwrap();
        let mut next = stored.clone();
        let value = f(&mut next)?;
        self.save(&next)?;
        *stored = next;
        Ok(value)
    }
    pub(crate) fn enabled(&self) -> bool {
        self.stored.lock().unwrap().enabled
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit("memory-changed", ());
}

/// The notes for a local reply (empty when memory is off or under Privacy
/// Shield); counts their use.
pub(crate) fn for_reply(app: &AppHandle, message: &str) -> Vec<String> {
    if crate::snapshot(app).settings.companion.privacy {
        return vec![];
    }
    let Some(s) = app.try_state::<Service>() else {
        return vec![];
    };
    let ids = s.stored.lock().unwrap().pick(message);
    if ids.is_empty() {
        return vec![];
    }
    let texts = s
        .change(|stored| {
            Ok(stored
                .items
                .iter_mut()
                .filter(|i| ids.contains(&i.id))
                .map(|i| {
                    i.used = i.used.saturating_add(1);
                    i.text.clone()
                })
                .collect::<Vec<_>>())
        })
        .unwrap_or_default();
    texts
}

/// "Buzu, remember that …".
pub(crate) fn remember(app: &AppHandle, text: &str) -> String {
    let s = app.state::<Service>();
    if crate::snapshot(app).settings.companion.privacy {
        return "I don't save memories while Privacy Shield is on.".into();
    }
    if !s.enabled() {
        return "My memory is off. Turn it on in Settings → About You → Memory, then tell me again."
            .into();
    }
    match s.change(|stored| stored.add(text, crate::chat::time_ms())) {
        Ok(item) => {
            changed(app);
            format!("Got it. I'll remember: {}.", item.text)
        }
        Err(e) => format!("{e}."),
    }
}

/// "Buzu, forget that …".
pub(crate) fn forget(app: &AppHandle, text: &str) -> String {
    let s = app.state::<Service>();
    let result = s.change(|stored| {
        let id = stored.find_one(text)?;
        let gone = stored
            .items
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.text.clone());
        stored.items.retain(|i| i.id != id);
        Ok(gone.unwrap_or_default())
    });
    match result {
        Ok(gone) => {
            changed(app);
            format!("Done, I forgot: {gone}.")
        }
        Err(e) => format!("{e}."),
    }
}

/// "What do you remember about me?"
pub(crate) fn recall(app: &AppHandle) -> String {
    let s = app.state::<Service>();
    if !s.enabled() {
        return "My memory is off, so I'm not keeping anything. You can turn it on in Settings → About You → Memory.".into();
    }
    let stored = s.stored.lock().unwrap();
    match stored.items.len() {
        0 => "Nothing yet. Say “Buzu, remember that …” and I'll keep it.".into(),
        n => {
            let list = stored
                .items
                .iter()
                .rev()
                .take(8)
                .map(|i| format!("- {}", i.text))
                .collect::<Vec<_>>()
                .join("\n");
            let more = if n > 8 {
                format!("\n…and {} more in Settings → About You.", n - 8)
            } else {
                String::new()
            };
            format!("Here's what I remember:\n{list}{more}")
        }
    }
}

/// Moves notes from the old plain-text store (context.json) here, once.
pub(crate) fn migrate(app: &AppHandle) {
    let Some(context) = app.try_state::<crate::context::Service>() else {
        return;
    };
    let Some((enabled, notes)) = context.take_notes() else {
        return;
    };
    let s = app.state::<Service>();
    let at = crate::chat::time_ms();
    let moved = s.change(|stored| {
        stored.enabled |= enabled;
        for note in &notes {
            let _ = stored.add(note, at);
        }
        Ok(())
    });
    if moved.is_err() {
        crate::problem_report::warn("memory", "couldn't move the old memory notes");
        return;
    }
    context.clear_notes();
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    enabled: bool,
    items: Vec<Item>,
    max: usize,
    problem: Option<String>,
}
fn state(app: &AppHandle) -> State {
    let s = app.state::<Service>();
    let stored = s.stored.lock().unwrap().clone();
    let problem = s.problem.lock().unwrap().clone();
    State {
        enabled: stored.enabled,
        items: stored.items.into_iter().rev().collect(),
        max: MAX_ITEMS,
        problem,
    }
}

fn dashboard(window: &WebviewWindow) -> Result<(), String> {
    crate::settings_window(window)?;
    if crate::snapshot(window.app_handle())
        .settings
        .companion
        .privacy
    {
        return Err("Turn Privacy Shield off to see Buzu's memory".into());
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn memory_state(window: WebviewWindow) -> Result<State, String> {
    dashboard(&window)?;
    Ok(state(window.app_handle()))
}

#[tauri::command]
pub(crate) fn memory_enable(window: WebviewWindow, enabled: bool) -> Result<State, String> {
    dashboard(&window)?;
    let app = window.app_handle();
    app.state::<Service>().change(|s| {
        s.enabled = enabled;
        Ok(())
    })?;
    changed(app);
    Ok(state(app))
}

/// Saves a new memory (id None) or edits one. Also used by "Remember this" on
/// a chat message, after the user confirms it.
#[tauri::command]
pub(crate) fn memory_save(
    window: WebviewWindow,
    id: Option<u64>,
    text: String,
) -> Result<State, String> {
    dashboard(&window)?;
    let app = window.app_handle();
    let s = app.state::<Service>();
    if !s.enabled() {
        return Err("Turn Buzu's memory on first (Settings → About You → Memory)".into());
    }
    s.change(|stored| match id {
        Some(id) => stored.edit(id, &text),
        None => stored.add(&text, crate::chat::time_ms()).map(|_| ()),
    })?;
    changed(app);
    Ok(state(app))
}

#[tauri::command]
pub(crate) fn memory_delete(window: WebviewWindow, id: Option<u64>) -> Result<State, String> {
    dashboard(&window)?;
    let app = window.app_handle();
    app.state::<Service>().change(|s| {
        match id {
            Some(id) => s.items.retain(|i| i.id != id),
            None => s.items.clear(),
        }
        Ok(())
    })?;
    changed(app);
    Ok(state(app))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn store(texts: &[&str]) -> Stored {
        let mut s = Stored {
            enabled: true,
            ..Stored::default()
        };
        for (i, t) in texts.iter().enumerate() {
            s.add(t, i as u64).unwrap();
        }
        s
    }
    #[test]
    fn nothing_is_used_while_memory_is_off() {
        let mut s = store(&["I prefer short answers"]);
        s.enabled = false;
        assert!(s.pick("hello").is_empty());
    }
    #[test]
    fn related_notes_come_first_then_the_newest() {
        let s = store(&[
            "My dog is called Luna",
            "I work as a nurse",
            "I prefer short answers",
            "My sister lives in Cairo",
            "I'm learning Japanese",
            "I like tea",
            "My favourite colour is purple",
            "I study at night",
        ]);
        let ids = s.pick("what should I name my new dog?");
        assert_eq!(ids.len(), 6);
        assert_eq!(ids[0], 1, "the dog note first");
        // The rest are the newest.
        assert_eq!(&ids[1..], &[8, 7, 6, 5, 4]);
    }
    #[test]
    fn notes_are_cleaned_bounded_and_not_duplicated() {
        let mut s = store(&[]);
        let a = s.add("  “I prefer   short answers.”  ", 1).unwrap();
        assert_eq!(a.text, "I prefer short answers");
        let b = s.add("i prefer short answers", 2).unwrap();
        assert_eq!(a.id, b.id);
        assert!(s.add("   ", 3).is_err());
        assert!(s.add(&"x".repeat(201), 3).is_err());
        for i in 0..49 {
            s.add(&format!("note number {i}"), 4).unwrap();
        }
        assert!(s.add("one too many", 5).is_err());
    }
    #[test]
    fn forgets_only_an_unambiguous_match() {
        let s = store(&["My dog is called Luna", "My cat is called Milo"]);
        assert_eq!(s.find_one("my dog"), Ok(1));
        assert!(s.find_one("called").is_err());
        assert!(s.find_one("my car").is_err());
    }
    #[test]
    fn edits_in_place() {
        let mut s = store(&["I like tea"]);
        s.edit(1, "I like green tea").unwrap();
        assert_eq!(s.items[0].text, "I like green tea");
        assert!(s.edit(9, "x").is_err());
    }
}
