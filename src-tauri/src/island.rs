use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct IslandSettings {
    pub width: u32,
    pub shape: String,
    pub theme: String,
    pub activation: String,
    pub shortcut: String,
    pub offset_x: i32,
    pub offset_y: u32,
    pub volume: u32,
    pub tracking: String,
}
impl Default for IslandSettings {
    fn default() -> Self {
        Self {
            width: 260,
            shape: "capsule".into(),
            theme: "glass".into(),
            activation: "hover".into(),
            shortcut: "Ctrl+Alt+B".into(),
            offset_x: 0,
            offset_y: 12,
            volume: 100,
            tracking: "head".into(),
        }
    }
}
impl IslandSettings {
    pub fn validated(mut self) -> Self {
        self.width = self.width.clamp(224, 360);
        self.volume = self.volume.min(100);
        if !["off", "eyes", "head"].contains(&self.tracking.as_str()) {
            self.tracking = "head".into();
        }
        self.offset_x = self.offset_x.clamp(-16000, 16000);
        self.offset_y = self.offset_y.min(8000);
        if !["capsule", "rounded"].contains(&self.shape.as_str()) {
            self.shape = "capsule".into();
        }
        crate::preferences::validate_surface_theme(&mut self.theme);
        if !["hover", "click", "shortcut"].contains(&self.activation.as_str()) {
            self.activation = "hover".into();
        }
        if parse_shortcut(&self.shortcut).is_none() {
            self.shortcut = Self::default().shortcut;
        }
        self
    }
}

/// Deliberately bounded syntax shared with the shortcut recorder. No hooks or
/// key logging: RegisterHotKey owns one chord and suppresses auto-repeat.
pub fn parse_shortcut(value: &str) -> Option<(u32, u32)> {
    let parts: Vec<_> = value.split('+').collect();
    if parts.len() < 2 || parts.len() > 5 {
        return None;
    }
    let mut modifiers = 0;
    for part in &parts[..parts.len() - 1] {
        let bit = match *part {
            "Ctrl" => 2,
            "Alt" => 1,
            "Shift" => 4,
            "Win" => 8,
            _ => return None,
        };
        if modifiers & bit != 0 {
            return None;
        }
        modifiers |= bit;
    }
    // Shift alone would steal normal text input.
    if modifiers & (1 | 2 | 8) == 0 {
        return None;
    }
    let key = *parts.last()?;
    let code = if key == "Space" {
        0x20
    } else if key == "`" {
        0xc0
    } else if key.len() == 1
        && (key.as_bytes()[0].is_ascii_uppercase() || key.as_bytes()[0].is_ascii_digit())
    {
        key.as_bytes()[0] as u32
    } else {
        let number = key
            .strip_prefix('F')
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| (1..=12).contains(n))?;
        0x70 + number - 1
    };
    Some((modifiers | 0x4000, code))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrades_old_preferences_and_bounds_untrusted_values() {
        let old: IslandSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.width, 260);
        assert_eq!(old.tracking, "head");
        assert_eq!(old.theme, "glass");
        let repaired = IslandSettings {
            width: u32::MAX,
            volume: 200,
            activation: "bad".into(),
            tracking: "bad".into(),
            theme: "bad".into(),
            ..old
        }
        .validated();
        assert_eq!((repaired.width, repaired.volume), (360, 100));
        assert_eq!(repaired.activation, "hover");
        assert_eq!(repaired.tracking, "head");
        assert_eq!(repaired.theme, "glass");
        assert_eq!(
            IslandSettings {
                tracking: "off".into(),
                ..Default::default()
            }
            .validated()
            .tracking,
            "off"
        );
    }
    #[test]
    fn shortcuts_are_bounded_and_do_not_capture_plain_typing() {
        assert_eq!(parse_shortcut("Ctrl+Alt+B"), Some((0x4003, 0x42)));
        assert_eq!(parse_shortcut("Ctrl+`"), Some((0x4002, 0xc0)));
        assert_eq!(parse_shortcut("Win+Shift+F12"), Some((0x400c, 0x7b)));
        for bad in [
            "B",
            "Shift+B",
            "Ctrl+Ctrl+B",
            "Ctrl+F13",
            "Alt+",
            "Ctrl+Enter",
            "Ctrl+Alt+Space+X",
        ] {
            assert_eq!(parse_shortcut(bad), None, "{bad}");
        }
    }
}
