use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TaskbarEdge {
    Left,
    Right,
    #[default]
    #[serde(other)]
    Bottom,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct TaskbarPreferences {
    pub enabled: bool,
    pub scale: u32,
    pub display: String,
    pub float_over_windows: bool,
    pub genie_minimize: bool,
    pub edge: TaskbarEdge,
    pub smart_hide: bool,
}

impl Default for TaskbarPreferences {
    fn default() -> Self {
        Self {
            enabled: false,
            scale: 65,
            display: "follow".into(),
            float_over_windows: false,
            genie_minimize: true,
            edge: TaskbarEdge::default(),
            smart_hide: true,
        }
    }
}

impl TaskbarPreferences {
    pub fn validated(mut self) -> Self {
        self.scale = self.scale.clamp(60, 120);
        if self.display.trim().is_empty()
            || self.display.len() > 256
            || self.display.chars().any(char::is_control)
        {
            self.display = Self::default().display;
        }
        self
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompanionPreferences {
    pub card: String,
    pub personality: String,
    pub idle_motion: bool,
    pub peek_edge: String,
    pub eco: bool,
    pub eco_on_battery: bool,
    pub privacy: bool,
    pub reduced_motion: bool,
    pub interface_sounds: bool,
    /// Resting mood follows local time and battery state (default on).
    pub mood: bool,
    /// Short greeting when Windows signs in/unlocks and on launch (default on).
    pub greet: bool,
    /// Island Home widgets: weather needs a city, so it starts off.
    pub widget_weather: bool,
    pub widget_system: bool,
    pub widget_countdown: bool,
    pub weather_unit: String,
    /// Opt-in daily update check (manual Check now always works).
    pub auto_update: bool,
    /// Last first-run tour version finished or skipped (0 = never seen).
    pub onboarding_version: u32,
    /// App version whose "What's new" the user has seen ("" = not yet
    /// recorded: fresh installs and upgrades from before 0.2.0).
    pub seen_version: String,
    pub media: crate::media::Preferences,
    pub colors: BTreeMap<String, String>,
}
/// Current first-run tour; raise it to show a revised tour once more.
pub const ONBOARDING_VERSION: u32 = 1;
impl Default for CompanionPreferences {
    fn default() -> Self {
        Self {
            card: "quiet".into(),
            personality: "balanced".into(),
            idle_motion: true,
            peek_edge: "right".into(),
            eco: false,
            eco_on_battery: false,
            privacy: false,
            reduced_motion: false,
            interface_sounds: true,
            mood: true,
            greet: true,
            widget_weather: false,
            widget_system: true,
            widget_countdown: true,
            weather_unit: "c".into(),
            auto_update: false,
            onboarding_version: 0,
            seen_version: String::new(),
            media: Default::default(),
            colors: BTreeMap::new(),
        }
    }
}
impl CompanionPreferences {
    pub fn validated(mut self) -> Self {
        if !["quiet", "clock", "status", "nectar", "media"].contains(&self.card.as_str()) {
            self.card = "quiet".into();
        }
        if !["quiet", "balanced", "playful"].contains(&self.personality.as_str()) {
            self.personality = "balanced".into();
        }
        if !["c", "f"].contains(&self.weather_unit.as_str()) {
            self.weather_unit = "c".into();
        }
        self.onboarding_version = self.onboarding_version.min(ONBOARDING_VERSION);
        if !valid_version(&self.seen_version) {
            self.seen_version.clear();
        }
        if !["left", "right"].contains(&self.peek_edge.as_str()) {
            self.peek_edge = "right".into();
        }
        self.colors.retain(|id, color| {
            super::OUTFITS.contains(&id.as_str())
                && id != "bare"
                && color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|b| b.is_ascii_hexdigit())
        });
        self
    }
}
/// A dotted release version such as 0.2.0 or 1.0.0-beta.1 (at most 32 bytes).
fn valid_version(text: &str) -> bool {
    let core = text.split(['-', '+']).next().unwrap_or("");
    text.len() <= 32
        && core.split('.').count() == 3
        && core
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
}
pub(crate) fn validate_surface_theme(theme: &mut String) {
    if ![
        "glass", "aurora", "frost", "paper", "oled", "terminal", "copper", "contrast",
    ]
    .contains(&theme.as_str())
    {
        *theme = "glass".into();
    }
}

const ROOT: &[&str] = &[
    "monitor",
    "width",
    "headOnly",
    "fps",
    "outfit",
    "muted",
    "dashboardTheme",
];
const ISLAND: &[&str] = &[
    "width",
    "shape",
    "theme",
    "activation",
    "shortcut",
    "offsetX",
    "offsetY",
    "volume",
    "tracking",
];
const COMPANION: &[&str] = &[
    "card",
    "personality",
    "idleMotion",
    "peekEdge",
    "eco",
    "ecoOnBattery",
    "privacy",
    "reducedMotion",
    "interfaceSounds",
    "mood",
    "greet",
    "widgetWeather",
    "widgetSystem",
    "widgetCountdown",
    "weatherUnit",
    "autoUpdate",
    "onboardingVersion",
    "seenVersion",
    "media",
    "colors",
];
const DESKTOP: &[&str] = &[
    "mode",
    "placement",
    "x",
    "y",
    "floatingSize",
    "quickPass",
    "fullscreenPeek",
    "autoGameMode",
    "gameApps",
    "gamePerformance",
    "gameMetrics",
    "profilesEnabled",
    "profiles",
    "zones",
    "reserveTop",
    "accessories",
];
/// Merge only explicitly edited fields. Arrays, nested arbitrary JSON and
/// unknown paths cannot smuggle new data into the persisted preference file.
pub fn patch(mut current: Value, updates: Map<String, Value>) -> Result<Value, String> {
    // A settings backup can restore 40+ portable preferences at once.
    if updates.is_empty() || updates.len() > 64 {
        return Err("Invalid number of preference edits".into());
    }
    if serde_json::to_vec(&updates)
        .map_err(|e| e.to_string())?
        .len()
        > 65536
    {
        return Err("Preference update is too large".into());
    }
    for (path, value) in updates {
        let parts: Vec<_> = path.split('.').collect();
        match parts.as_slice() {
            [key] if ROOT.contains(key) => current[*key] = value,
            ["island", key] if ISLAND.contains(key) => current["island"][*key] = value,
            ["companion", key] if COMPANION.contains(key) => current["companion"][*key] = value,
            ["companion", "media", key @ ("enabled" | "spectrum")] if value.is_boolean() => {
                current["companion"]["media"][*key] = value;
            }
            ["desktop", key] if DESKTOP.contains(key) => current["desktop"][*key] = value,
            ["taskbar", key @ ("scale" | "display" | "floatOverWindows" | "genieMinimize" | "edge"
            | "smartHide")] => {
                current["taskbar"][*key] = value;
            }
            ["desktop", "gameMetrics", key @ ("fps" | "cpu" | "gpu" | "ram" | "cpuTemp" | "gpuTemp")] =>
            {
                current["desktop"]["gameMetrics"][*key] = value;
            }
            _ => return Err(format!("Unknown preference: {path}")),
        }
    }
    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn island_media_switches_only_update_the_requested_boolean() {
        let current = json!({"companion":{"media":{
            "enabled":true, "spectrum":true, "style":"wave", "headphones":false
        }}});
        let edits = Map::from_iter([("companion.media.spectrum".into(), json!(false))]);
        let next = patch(current.clone(), edits).unwrap();
        assert_eq!(
            next["companion"]["media"],
            json!({
                "enabled":true, "spectrum":false, "style":"wave", "headphones":false
            })
        );
        let unrelated = Map::from_iter([("companion.media.style".into(), json!("bars"))]);
        assert!(patch(current, unrelated).is_err());
    }

    #[test]
    fn migrates_old_settings_without_losing_identity() {
        let old: super::super::Settings =
            serde_json::from_value(json!({"outfit":"ninja","island":{"volume":45}})).unwrap();
        let old = old.validated();
        assert_eq!(old.outfit, "ninja");
        assert_eq!(old.dashboard_theme, "glass");
        assert_eq!(old.island.volume, 45);
        assert_eq!(old.companion.card, "quiet");
        assert!(old.companion.idle_motion);
        assert!(old.companion.interface_sounds);
        assert!(old.companion.mood);
        assert!(old.companion.greet);
        assert!(!old.companion.widget_weather && old.companion.widget_system);
        assert_eq!(old.companion.weather_unit, "c");
        assert!(!old.companion.auto_update);
        // Upgrading users have never seen the tour, so they get it once.
        assert_eq!(old.companion.onboarding_version, 0);
        // No recorded version: "What's new" only records, never shows.
        assert_eq!(old.companion.seen_version, "");
        assert!(!old.taskbar.enabled);
    }
    #[test]
    fn fresh_installs_start_with_the_buzu_taskbar() {
        let fresh = super::super::Settings::default().taskbar;
        assert!(fresh.enabled && fresh.smart_hide && !fresh.float_over_windows);
        assert!(!fresh.genie_minimize);
        let all = super::super::Settings::default();
        assert_eq!(all.outfit, "explorer");
        assert!(all.companion.widget_weather && all.companion.auto_update);
        assert!(all.companion.media.enabled);
        assert_eq!(all.desktop.placement, "smart");
        assert!(!all.desktop.profiles_enabled && !all.desktop.reserve_top);
        // Personal and progress fields stay empty for everyone.
        assert!(all.monitor.is_none());
        assert_eq!(all.companion.onboarding_version, 0);
        assert_eq!((fresh.scale, fresh.display.as_str()), (65, "all"));
        assert!(fresh.edge == TaskbarEdge::Bottom);
        let upgraded: super::super::Settings =
            serde_json::from_value(json!({"outfit":"winter"})).unwrap();
        assert!(!upgraded.taskbar.enabled);
    }
    #[test]
    fn field_edits_preserve_other_window_changes_and_reject_unknown_paths() {
        let mut settings = super::super::Settings::default();
        settings.taskbar.enabled = true;
        let base = serde_json::to_value(settings).unwrap();
        let a = patch(
            base.clone(),
            json!({"outfit":"winter"}).as_object().unwrap().clone(),
        )
        .unwrap();
        let b = patch(a, json!({"island.volume":25}).as_object().unwrap().clone()).unwrap();
        assert_eq!(b["outfit"], "winter");
        assert_eq!(b["island"]["volume"], 25);
        assert_eq!(b["taskbar"]["enabled"], true);
        assert!(patch(
            base.clone(),
            json!({"taskbar.enabled": false})
                .as_object()
                .unwrap()
                .clone()
        )
        .is_err());
        assert!(patch(
            base,
            json!({"companion.__proto__":{}})
                .as_object()
                .unwrap()
                .clone()
        )
        .is_err());
    }
    #[test]
    fn temperature_switches_migrate_and_update_independently() {
        let old: super::super::Settings = serde_json::from_value(json!({
            "desktop": {"gameMetrics": {"fps": false, "cpu": true, "gpu": true, "ram": true}}
        }))
        .unwrap();
        let base = serde_json::to_value(old).unwrap();
        assert_eq!(base["desktop"]["gameMetrics"]["cpuTemp"], true);
        let edits = json!({"desktop.gameMetrics.gpuTemp": false});
        let updated = patch(base, edits.as_object().unwrap().clone()).unwrap();
        let metrics = &updated["desktop"]["gameMetrics"];
        assert_eq!(metrics["cpuTemp"], true);
        assert_eq!(metrics["gpuTemp"], false);
        assert_eq!(metrics["fps"], false);
    }
    #[test]
    fn invalid_colors_and_unrecognized_modes_do_not_enter_runtime() {
        let p:CompanionPreferences=serde_json::from_value(json!({"card":"fake","personality":"fake","colors":{"ninja":"#123AbC","bare":"#112233","winter":"url(secret)"}})).unwrap();
        let p = p.validated();
        assert_eq!(p.card, "quiet");
        assert_eq!(p.personality, "balanced");
        assert_eq!(p.colors.len(), 1);
    }
    #[test]
    fn seen_version_keeps_only_release_versions() {
        let ok: CompanionPreferences =
            serde_json::from_value(json!({"seenVersion":"0.2.0"})).unwrap();
        assert_eq!(ok.validated().seen_version, "0.2.0");
        for bad in ["0.2", "<script>", "1.2.3.4", &"9".repeat(40)] {
            let p: CompanionPreferences =
                serde_json::from_value(json!({ "seenVersion": bad })).unwrap();
            assert_eq!(p.validated().seen_version, "", "{bad}");
        }
    }
}
