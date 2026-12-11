use super::storage;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
pub const DAY_MS: u64 = 86_400_000;
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Policy {
    pub retention_days: u16,
    pub runtime_idle_seconds: u64,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            retention_days: 30,
            runtime_idle_seconds: 900,
        }
    }
}
impl Policy {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=3650).contains(&self.retention_days) {
            return Err("Keep chats for 1–3650 days".into());
        }
        if !(30..=3600).contains(&self.runtime_idle_seconds) {
            return Err("Local runtime sleep must be 30–3600 seconds".into());
        }
        Ok(())
    }
}
pub fn load(root: &Path) -> Result<Policy, String> {
    let path = root.join("policy.json");
    if !path.exists() {
        return Ok(Policy::default());
    }
    let p: Policy =
        serde_json::from_slice(&fs::read(path).map_err(|_| "Cannot read chat data settings")?)
            .map_err(|_| {
                "Chat data settings are damaged. Save them again; automatic deletion is paused."
            })?;
    p.validate()?;
    Ok(p)
}
pub fn expiry(updated: u64, days: u16) -> u64 {
    updated.saturating_add(u64::from(days) * DAY_MS)
}
/// Voice requests the model answered are cleared after a week (sooner if
/// the chat policy is shorter), unless the user keeps the chat.
pub const VOICE_DAYS: u16 = 7;
pub fn days_for(kind: &str, days: u16) -> u16 {
    if kind == storage::VOICE {
        days.min(VOICE_DAYS)
    } else {
        days
    }
}
pub fn candidates(
    root: &Path,
    p: &Policy,
    time: u64,
    active: Option<&str>,
) -> Result<Vec<String>, String> {
    Ok(storage::list(root)?
        .into_iter()
        .filter(|c| {
            Some(c.id.as_str()) != active
                && expiry(c.updated, days_for(&c.kind, p.retention_days)) <= time
        })
        .map(|c| c.id)
        .collect())
}
pub fn purge(root: &Path, p: &Policy, time: u64, active: Option<&str>) -> Result<usize, String> {
    let ids = candidates(root, p, time, active)?;
    let mut removed = 0;
    for id in ids {
        storage::valid_id(&id)?;
        fs::remove_file(root.join("conversations").join(format!("{id}.json")))
            .map_err(|_| "Could not delete an expired chat; cleanup will retry later")?;
        removed += 1;
    }
    Ok(removed)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_and_boundaries() {
        let p = Policy::default();
        assert_eq!(p.retention_days, 30);
        assert_eq!(p.runtime_idle_seconds, 900);
        assert!(p.validate().is_ok());
        assert!(Policy {
            retention_days: 0,
            ..p.clone()
        }
        .validate()
        .is_err());
        assert!(Policy {
            runtime_idle_seconds: 10,
            ..p
        }
        .validate()
        .is_err());
        assert_eq!(expiry(0, 30), 30 * DAY_MS);
    }
    #[test]
    fn removes_only_expired_inactive_valid_chats() {
        let root = std::env::temp_dir().join(format!(
            "buzu-retention-{}-{}",
            std::process::id(),
            storage::now()
        ));
        for (id, updated) in [
            ("old", 0),
            ("boundary", DAY_MS),
            ("fresh", 2 * DAY_MS),
            ("active", 0),
        ] {
            storage::save_conversation(
                &root,
                &storage::Conversation {
                    id: id.into(),
                    title: id.into(),
                    updated,
                    messages: vec![],
                    kind: String::new(),
                },
            )
            .unwrap();
        }
        let p = Policy {
            retention_days: 30,
            ..Default::default()
        };
        assert_eq!(purge(&root, &p, 31 * DAY_MS, Some("active")).unwrap(), 2);
        assert!(storage::read_conversation(&root, "fresh").is_ok());
        assert!(storage::read_conversation(&root, "active").is_ok());
        for id in ["fresh", "active"] {
            fs::remove_file(root.join("conversations").join(format!("{id}.json"))).unwrap();
        }
        fs::remove_dir(root.join("conversations")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
