use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub model: String,
    pub endpoint: String,
    pub cloud_consent: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub selected: String,
    pub profiles: Vec<Profile>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            selected: "local".into(),
            profiles: vec![
                Profile {
                    id: "local".into(),
                    model: "qwen3.5:4b".into(),
                    endpoint: "http://127.0.0.1:11435".into(),
                    cloud_consent: false,
                },
                Profile {
                    id: "openai".into(),
                    model: String::new(),
                    endpoint: "https://api.openai.com/v1".into(),
                    cloud_consent: false,
                },
                Profile {
                    id: "deepseek".into(),
                    model: "deepseek-chat".into(),
                    endpoint: "https://api.deepseek.com".into(),
                    cloud_consent: false,
                },
                Profile {
                    id: "anthropic".into(),
                    model: String::new(),
                    endpoint: "https://api.anthropic.com/v1".into(),
                    cloud_consent: false,
                },
                Profile {
                    id: "compatible".into(),
                    model: String::new(),
                    endpoint: String::new(),
                    cloud_consent: false,
                },
            ],
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub role: String,
    pub content: String,
    pub status: String,
    pub provider: String,
    pub model: String,
    /// How many of Buzu's memories the reply was given (shown under it).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub memories: u8,
}
fn is_zero(n: &u8) -> bool {
    *n == 0
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub updated: u64,
    pub messages: Vec<Message>,
    /// "" for typed chats, "voice" for a voice request the model answered
    /// (kept apart and cleared sooner), "quick" for an instant command, which
    /// is never saved as a chat.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
}
pub const VOICE: &str = "voice";
pub const QUICK: &str = "quick";
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub updated: u64,
    pub kind: String,
}

/// Instant voice/typed commands: a small log instead of one chat each.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct QuickEntry {
    pub at: u64,
    pub text: String,
    pub reply: String,
    pub ok: bool,
}
pub const QUICK_KEEP: usize = 50;
pub const QUICK_HOURS: u64 = 24;
fn quick_file(root: &Path) -> std::path::PathBuf {
    root.join("quick-commands.json")
}
/// The log's entries, newest first, without those older than a day.
pub fn quick_log(root: &Path, time: u64) -> Vec<QuickEntry> {
    let mut list: Vec<QuickEntry> = fs::read(quick_file(root))
        .ok()
        .filter(|b| b.len() < 1_000_000)
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    list.retain(|e| e.at.saturating_add(QUICK_HOURS * 3_600_000) > time);
    list.sort_by_key(|e| std::cmp::Reverse(e.at));
    list.truncate(QUICK_KEEP);
    list
}
pub fn quick_add(root: &Path, entry: QuickEntry) -> Result<(), String> {
    let mut list = quick_log(root, entry.at);
    list.insert(0, entry);
    list.truncate(QUICK_KEEP);
    write(&quick_file(root), &list)
}
pub fn quick_clear(root: &Path) -> Result<(), String> {
    match fs::remove_file(quick_file(root)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err("Cannot clear the quick commands log".into())
        }
        _ => Ok(()),
    }
}
pub fn write<T: Serialize>(path: &Path, data: &T) -> Result<(), String> {
    fs::create_dir_all(path.parent().ok_or("Invalid storage path")?)
        .map_err(|_| "Cannot create Buzu chat storage")?;
    let bytes = serde_json::to_vec(data).map_err(|_| "Cannot serialize Buzu chat data")?;
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, bytes).map_err(|_| "Cannot write Buzu chat storage")?;
    // Windows rename does not replace an existing target; ReplaceFile preserves the original on failure.
    #[cfg(windows)]
    if path.exists() {
        use std::os::windows::ffi::OsStrExt;
        let dest: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let src: Vec<u16> = temporary.as_os_str().encode_wide().chain(Some(0)).collect();
        let ok = unsafe {
            windows_sys::Win32::Storage::FileSystem::ReplaceFileW(
                dest.as_ptr(),
                src.as_ptr(),
                std::ptr::null(),
                0,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        return if ok != 0 {
            Ok(())
        } else {
            Err("Cannot replace Buzu chat storage".into())
        };
    }
    fs::rename(&temporary, path).map_err(|_| "Cannot commit Buzu chat storage".into())
}
pub fn read_config(root: &Path) -> Result<Config, String> {
    let p = root.join("models.json");
    if !p.exists() {
        return Ok(Config::default());
    }
    let config: Config =
        serde_json::from_slice(&fs::read(p).map_err(|_| "Cannot read model settings")?)
            .map_err(|_| "Model settings are damaged; restore models.json from a backup")?;
    if config.profiles.len() != 5 || !config.profiles.iter().any(|p| p.id == config.selected) {
        return Err("Invalid model settings".into());
    }
    Ok(config)
}
pub fn valid_id(id: &str) -> Result<(), String> {
    if !id.is_empty() && id.len() < 80 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        Ok(())
    } else {
        Err("Invalid conversation ID".into())
    }
}
pub fn read_conversation(root: &Path, id: &str) -> Result<Conversation, String> {
    valid_id(id)?;
    let path = root.join("conversations").join(format!("{id}.json"));
    if fs::metadata(&path)
        .map_err(|_| "Conversation not found")?
        .len()
        > 2_000_000
    {
        return Err("Conversation exceeds storage limit".into());
    }
    let conversation: Conversation =
        serde_json::from_slice(&fs::read(path).map_err(|_| "Cannot read conversation")?)
            .map_err(|_| "Conversation file is damaged")?;
    if conversation.id != id {
        return Err("Conversation file ID does not match its filename".into());
    }
    Ok(conversation)
}
pub fn save_conversation(root: &Path, c: &Conversation) -> Result<(), String> {
    valid_id(&c.id)?;
    write(
        &root.join("conversations").join(format!("{}.json", c.id)),
        c,
    )
}
pub fn rename_conversation(root: &Path, id: &str, title: &str) -> Result<Conversation, String> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 100 || title.chars().any(char::is_control) {
        return Err("Write a title of 1–100 characters on one line".into());
    }
    let mut conversation = read_conversation(root, id)?;
    conversation.title = title.into();
    save_conversation(root, &conversation)?;
    Ok(conversation)
}
pub fn list(root: &Path) -> Result<Vec<Summary>, String> {
    let directory = root.join("conversations");
    if !directory.exists() {
        return Ok(vec![]);
    }
    let mut result = vec![];
    for e in fs::read_dir(directory)
        .map_err(|_| "Cannot list conversations")?
        .flatten()
    {
        if e.path().extension().is_some_and(|x| x == "json") {
            if let Some(id) = e.path().file_stem().and_then(|s| s.to_str()) {
                if let Ok(c) = read_conversation(root, id) {
                    result.push(Summary {
                        id: c.id,
                        title: c.title,
                        updated: c.updated,
                        kind: c.kind,
                    })
                }
            }
        }
    }
    result.sort_by_key(|c| std::cmp::Reverse(c.updated));
    Ok(result)
}
pub fn context(c: &Conversation) -> Vec<serde_json::Value> {
    // Only successful turns form future context; a stopped/failed partial answer is never replayed as complete.
    let mut result = vec![];
    for pair in c.messages.as_chunks::<2>().0 {
        if pair[1].status == "complete" {
            for m in pair {
                result.push(serde_json::json!({"role":m.role,"content":m.content}))
            }
        }
    }
    // Bound context by characters and complete turn pairs, keeping the most recent turns.
    let mut size: usize = result
        .iter()
        .map(|v| v["content"].as_str().unwrap_or("").len())
        .sum();
    while !result.is_empty() && (result.len() > 20 || size > 12_000) {
        for _ in 0..2 {
            size -= result.remove(0)["content"].as_str().unwrap_or("").len()
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replaces_persisted_data_without_losing_the_original_on_a_failed_read() {
        let root = std::env::temp_dir().join(format!(
            "buzu-chat-storage-{}-{}",
            std::process::id(),
            now()
        ));
        let file = root.join("models.json");
        write(&file, &Config::default()).unwrap();
        let next = Config {
            selected: "deepseek".into(),
            ..Default::default()
        };
        write(&file, &next).unwrap();
        assert_eq!(read_config(&root).unwrap().selected, "deepseek");
        fs::write(&file, b"damaged").unwrap();
        assert!(read_config(&root).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"damaged");
        fs::remove_file(file).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn rejects_path_traversal() {
        for id in ["../models", "a/b", "", "x.json"] {
            assert!(valid_id(id).is_err())
        }
        assert!(valid_id("chat-123").is_ok());
    }
    #[test]
    fn quick_log_keeps_a_day_and_fifty_entries() {
        let root =
            std::env::temp_dir().join(format!("buzu-quick-{}-{}", std::process::id(), now()));
        let hour = 3_600_000;
        for i in 0..60u64 {
            quick_add(
                &root,
                QuickEntry {
                    at: 100 * hour + i,
                    text: format!("mute {i}"),
                    reply: "Sound muted.".into(),
                    ok: true,
                },
            )
            .unwrap();
        }
        let list = quick_log(&root, 100 * hour + 60);
        assert_eq!(list.len(), QUICK_KEEP);
        assert_eq!(list[0].text, "mute 59");
        assert!(quick_log(&root, 125 * hour).is_empty());
        quick_clear(&root).unwrap();
        quick_clear(&root).unwrap();
        assert!(quick_log(&root, 0).is_empty());
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn renaming_a_chat_preserves_its_retention_timestamp() {
        let root =
            std::env::temp_dir().join(format!("buzu-chat-title-{}-{}", std::process::id(), now()));
        let chat = Conversation {
            id: "chat-1".into(),
            title: "Original".into(),
            updated: 1234,
            messages: vec![],
            kind: String::new(),
        };
        save_conversation(&root, &chat).unwrap();
        assert!(rename_conversation(&root, &chat.id, " \n ").is_err());
        let renamed = rename_conversation(&root, &chat.id, "  محادثة بوزو  ").unwrap();
        assert_eq!(renamed.updated, chat.updated);
        let item = list(&root).unwrap().pop().unwrap();
        assert_eq!(item.title, "محادثة بوزو");
        assert_eq!(item.updated, chat.updated);
        fs::remove_file(root.join("conversations/chat-1.json")).unwrap();
        fs::remove_dir(root.join("conversations")).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn excludes_stopped_turns() {
        let m = |role: &str, status: &str| Message {
            role: role.into(),
            status: status.into(),
            content: "hello".into(),
            provider: "local".into(),
            model: "test".into(),
            memories: 0,
        };
        let c = Conversation {
            id: "test".into(),
            title: "test".into(),
            updated: 0,
            messages: vec![
                m("user", "complete"),
                m("assistant", "stopped"),
                m("user", "complete"),
                m("assistant", "complete"),
            ],
            kind: String::new(),
        };
        assert_eq!(context(&c).len(), 2);
    }
}
