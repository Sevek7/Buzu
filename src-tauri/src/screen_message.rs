//! A transient click-through surface, shared by laser messages and timed notices.
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

const PREFIX: &str = "buzu-laser-";
static NEXT: AtomicU64 = AtomicU64::new(1);
static OPENING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ClockStyle {
    #[default]
    Orbit,
    Flip,
    Pulse,
}

#[derive(Clone, Copy)]
pub(crate) enum Style {
    Laser,
    Clock {
        hour: u16,
        face: ClockStyle,
        preview: bool,
    },
    Reminder {
        focus: bool,
    },
}

impl Style {
    fn kind(self) -> &'static str {
        match self {
            Self::Laser => "message",
            Self::Clock { .. } => "clock",
            Self::Reminder { .. } => "reminder",
        }
    }
}

pub(crate) fn clear(app: &AppHandle, kind: Option<&str>) {
    let prefix = kind.map_or_else(|| PREFIX.to_owned(), |kind| format!("{PREFIX}{kind}-"));
    for (label, window) in app.webview_windows() {
        if label.starts_with(&prefix) {
            let _ = window.destroy();
        }
    }
}

pub(crate) async fn show(
    app: &AppHandle,
    message: &str,
    style: Style,
    replace: bool,
    allowed: impl Fn() -> bool,
) -> Result<bool, String> {
    let _opening = OPENING.lock().await;
    if !allowed() {
        return Ok(false);
    }
    if replace {
        clear(app, None);
    } else if app
        .webview_windows()
        .keys()
        .any(|label| label.starts_with(PREFIX))
    {
        return Ok(false);
    }
    let monitor = app
        .get_webview_window("companion")
        .and_then(|window| window.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
        .ok_or("No screen is available for the message")?;
    let area = monitor.size();
    let origin = monitor.position();
    let scale = monitor.scale_factor();
    let width = ((700.0 * scale) as u32).min(area.width);
    let height = ((176.0 * scale) as u32).min(area.height);
    let label = format!(
        "{PREFIX}{}-{}",
        style.kind(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let appearance = match style {
        Style::Laser => json!({"kind":"message"}),
        Style::Clock {
            hour,
            face,
            preview,
        } => json!({"kind":"clock","hour":hour,"face":face,"preview":preview}),
        Style::Reminder { focus } => json!({"kind":"reminder","focus":focus}),
    };
    let script = format!(
        "window.buzuLaserText = {}; window.buzuLaserAppearance = {appearance};",
        json!(message)
    );
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App("laser.html".into()))
        .title("Buzu message")
        .initialization_script(script)
        .inner_size(700.0, 176.0)
        .visible(false)
        .focused(false)
        .focusable(false)
        .decorations(false)
        .transparent(true)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .build()
        .map_err(|error| error.to_string())?;
    let prepare = || -> tauri::Result<()> {
        window.set_ignore_cursor_events(true)?;
        window.set_size(PhysicalSize::new(width, height))?;
        window.set_position(PhysicalPosition::new(
            origin.x + ((area.width - width) / 2) as i32,
            origin.y + ((area.height - height) / 4) as i32,
        ))?;
        Ok(())
    };
    if let Err(error) = prepare() {
        let _ = window.destroy();
        return Err(error.to_string());
    }
    if !allowed() {
        let _ = window.destroy();
        return Ok(false);
    }
    if let Err(error) = window.show() {
        let _ = window.destroy();
        return Err(error.to_string());
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(5_100)).await;
        let _ = window.destroy();
    });
    Ok(true)
}
