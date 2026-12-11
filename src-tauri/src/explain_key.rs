//! The "Explain this" keyboard shortcut: one global hotkey that opens the
//! island chat and starts Explain this… (draw an area, Buzu explains it), the
//! same as its button. Settings live in `explain.json`.

use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

/// Ctrl+Alt+E is AltGr+E (the € sign) on many keyboard layouts, so it is an
/// option, not the default.
pub(crate) const SHORTCUT: &str = "Ctrl+Alt+X";
pub(crate) const SHORTCUTS: [&str; 4] = ["Ctrl+Alt+X", "Ctrl+Alt+E", "Ctrl+Shift+X", "Win+Alt+X"];
const HOTKEY_A: u32 = 11;
const HOTKEY_B: u32 = 12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Config {
    pub enabled: bool,
    pub shortcut: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            shortcut: SHORTCUT.into(),
        }
    }
}
impl Config {
    fn validated(self) -> Result<Self, String> {
        if !SHORTCUTS.contains(&self.shortcut.as_str()) {
            return Err("Choose one of the offered Explain this shortcuts".into());
        }
        Ok(self)
    }
}

pub(crate) struct Service {
    file: PathBuf,
    config: Mutex<Config>,
    key: Mutex<Option<(u32, String)>>,
    problem: Mutex<Option<String>>,
}
impl Service {
    pub(crate) fn new(config_dir: PathBuf) -> Self {
        let file = config_dir.join("explain.json");
        let config = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Config>(&b).ok())
            .and_then(|c| c.validated().ok())
            .unwrap_or_default();
        Self {
            file,
            config: Mutex::new(config),
            key: Mutex::new(None),
            problem: Mutex::new(None),
        }
    }
    fn config(&self) -> Config {
        self.config.lock().unwrap().clone()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    config: Config,
    shortcuts: [&'static str; 4],
    registered: bool,
    error: Option<String>,
}
fn state(app: &AppHandle) -> State {
    let s = app.state::<Service>();
    let registered = s.key.lock().unwrap().is_some();
    let error = s.problem.lock().unwrap().clone();
    State {
        config: s.config(),
        shortcuts: SHORTCUTS,
        registered,
        error,
    }
}

/// Registers (or releases) the shortcut to match the settings.
pub(crate) fn sync(app: &AppHandle) {
    let Some(s) = app.try_state::<Service>() else {
        return;
    };
    let problem = set_hotkey(app, &s.config()).err();
    if let Some(problem) = &problem {
        crate::problem_report::warn("explain", format!("Explain this shortcut: {problem}"));
    }
    *s.problem.lock().unwrap() = problem;
}

fn set_hotkey(app: &AppHandle, config: &Config) -> Result<(), String> {
    #[cfg(windows)]
    {
        let window = app
            .get_webview_window("companion")
            .ok_or("Buzu window is unavailable")?;
        let s = app.state::<Service>();
        let mut key = s.key.lock().unwrap();
        if !config.enabled {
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
        if same(&crate::snapshot(app).settings.island.shortcut)
            || crate::speech::conflicts(app, &config.shortcut)
        {
            return Err(format!(
                "{} is already one of Buzu's shortcuts. Choose another.",
                config.shortcut
            ));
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
                "{} is taken by another app. Choose another Explain this shortcut.",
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

/// The shortcut was pressed: the island opens its chat and starts Explain this….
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
    if current.settings.companion.privacy {
        crate::report(app, "Explain this is off while Privacy Shield is on.");
        return true;
    }
    if !current.visible || current.peeked {
        let _ = crate::show(app);
    }
    let _ = crate::set_panel(app, true, true);
    let _ = app.emit_to("companion", "explain-request", ());
    true
}

#[tauri::command]
pub(crate) fn explain_shortcut_state(window: WebviewWindow) -> Result<State, String> {
    crate::settings_window(&window)?;
    Ok(state(window.app_handle()))
}

#[tauri::command]
pub(crate) fn explain_shortcut_configure(
    window: WebviewWindow,
    config: Config,
) -> Result<State, String> {
    crate::settings_window(&window)?;
    let app = window.app_handle();
    let config = config.validated()?;
    let s = app.state::<Service>();
    crate::chat::write_local(&s.file, &config)
        .map_err(|_| "Buzu couldn't save the Explain this shortcut".to_string())?;
    *s.config.lock().unwrap() = config;
    sync(app);
    Ok(state(app))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_defaults_and_choices() {
        let c = Config::default();
        assert!(c.enabled);
        assert_eq!(c.shortcut, "Ctrl+Alt+X");
        for s in SHORTCUTS {
            assert!(crate::island::parse_shortcut(s).is_some(), "{s}");
            assert!(!crate::clipboard::SHORTCUTS.contains(&s));
        }
        assert!(Config {
            shortcut: "Ctrl+Alt+D".into(),
            ..c
        }
        .validated()
        .is_err());
    }
}
