#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod activity;
mod admin_powershell;
mod assistant;
mod chat;
mod checkin;
mod clipboard;
mod clock_time;
mod computer;
mod computer_catalog;
mod context;
mod cursor_gate;
mod desktop_policy;
mod desktop_tools;
mod device_control;
mod dictation;
#[cfg(windows)]
mod dock_file_drop;
#[cfg(windows)]
mod dock_genie;
#[cfg(windows)]
mod dock_icons;
#[cfg(windows)]
mod dock_peek;
#[cfg(windows)]
mod dock_recent;
#[cfg(windows)]
mod dock_system;
#[cfg(windows)]
mod dock_thumbnails;
#[cfg(windows)]
mod dock_tray;
#[cfg(windows)]
mod dock_tray_icons;
#[cfg(windows)]
mod dock_wifi;
#[cfg(windows)]
mod dock_windows_pins;
mod explain_key;
mod island;
mod island_anchor;
mod launch_entrance;
mod mcp_client;
mod media;
mod memory;
mod notify_watch;
mod placement;
mod pomodoro;
mod preferences;
mod problem_report;
mod profile;
mod registered_apps;
mod runtime_paths;
mod screen_message;
mod speech;
#[cfg(windows)]
mod start_apps;
#[cfg(windows)]
mod taskbar_trial;
#[cfg(windows)]
mod taskbar_visibility;
mod tts;
mod updates;
mod user_files;
mod wake;
mod widgets;
#[cfg(windows)]
mod windows_cursor;
#[cfg(windows)]
mod windows_desktop;
#[cfg(windows)]
mod windows_dock;
#[cfg(windows)]
mod windows_game;
#[cfg(windows)]
mod windows_game_fps;
#[cfg(windows)]
mod windows_game_hud;
#[cfg(windows)]
mod windows_game_thermal;
#[cfg(windows)]
mod windows_lifecycle;
#[cfg(windows)]
mod windows_startup;
#[cfg(windows)]
mod windows_tools;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        Mutex, OnceLock,
    },
};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

const OUTFITS: [&str; 12] = [
    "cape",
    "bare",
    "casual",
    "sports",
    "chef",
    "magician",
    "detective",
    "scholar",
    "ninja",
    "winter",
    "explorer",
    "business",
];
const FPS: [u16; 6] = [15, 30, 60, 90, 120, 160];
#[derive(Deserialize)]
struct ExpressionOption {
    id: String,
    #[serde(rename = "label")]
    _label: String,
}
fn expression_catalog() -> &'static [ExpressionOption] {
    static CATALOG: OnceLock<Vec<ExpressionOption>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../../src/desktop/expressionCatalog.json"))
            .expect("Compiled desktop expression catalog must be valid")
    })
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Settings {
    monitor: Option<String>,
    width: u32,
    head_only: bool,
    fps: Value,
    outfit: String,
    muted: bool,
    dashboard_theme: String,
    island: island::IslandSettings,
    // Files saved before a section existed take that section's own defaults,
    // not the fresh-install ones below.
    #[serde(default)]
    companion: preferences::CompanionPreferences,
    #[serde(default)]
    desktop: desktop_policy::DesktopPreferences,
    // Older settings files without a taskbar section keep the Windows taskbar.
    #[serde(default)]
    taskbar: preferences::TaskbarPreferences,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            monitor: None,
            width: 220,
            head_only: true,
            fps: json!(30),
            // Fresh installs start from the owner's tuned setup (9 December 2026).
            // Older files missing a section keep the earlier per-section defaults.
            outfit: "explorer".into(),
            muted: false,
            dashboard_theme: "glass".into(),
            island: Default::default(),
            companion: preferences::CompanionPreferences {
                widget_weather: true,
                auto_update: true,
                media: media::Preferences {
                    enabled: true,
                    ..Default::default()
                },
                ..Default::default()
            },
            desktop: desktop_policy::DesktopPreferences {
                placement: "smart".into(),
                ..Default::default()
            },
            // Fresh installs start with the Buzu taskbar on.
            taskbar: preferences::TaskbarPreferences {
                enabled: true,
                display: "all".into(),
                genie_minimize: false,
                ..Default::default()
            },
        }
    }
}
impl Settings {
    fn validated(mut self) -> Self {
        preferences::validate_surface_theme(&mut self.dashboard_theme);
        self.island = self.island.validated();
        self.companion = self.companion.validated();
        self.desktop = self.desktop.validated();
        self.taskbar = self.taskbar.validated();
        if ![160, 220, 280].contains(&self.width) {
            self.width = 220;
        }
        if !(self
            .fps
            .as_u64()
            .is_some_and(|v| FPS.iter().any(|f| u64::from(*f) == v))
            || self.fps == json!("unlimited"))
        {
            self.fps = json!(30);
        }
        if !OUTFITS.contains(&self.outfit.as_str()) {
            self.outfit = "explorer".into();
        }
        self
    }
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    settings: Settings,
    paused: bool,
    visible: bool,
    suspended: bool,
    expanded: bool,
    panel_revision: u32,
    shortcut_available: bool,
    settings_revision: u64,
    peeked: bool,
    on_battery: bool,
    /// Remaining charge from the same event-driven power status; None without
    /// a system battery. Used only for the companion's resting mood.
    battery_percent: Option<u8>,
    desktop: desktop_policy::RuntimeView,
    runtime_revision: u64,
}
struct Host {
    snapshot: Mutex<Snapshot>,
    settings_path: PathBuf,
    placing: AtomicBool,
    surface_expanded: AtomicBool,
    entrance: launch_entrance::LaunchEntrance,
    shortcut_id: AtomicU32,
    dashboard_opening: AtomicBool,
    desktop: Mutex<desktop_policy::Runtime>,
    observer_active: AtomicBool,
    runtime_revision: AtomicU64,
    dock_target: Mutex<Option<desktop_policy::Rect>>,
    compact_surface: Mutex<[Option<placement::CompactSurface>; 2]>,
    expanded_surface_height: Mutex<[f64; 2]>,
    setup_ready: AtomicBool,
    #[cfg(windows)]
    appbar: Mutex<windows_desktop::AppBar>,
    #[cfg(windows)]
    game: windows_game::GameMode,
    #[cfg(windows)]
    hidden_for_game: AtomicBool,
}

fn host(app: &AppHandle) -> tauri::State<'_, Host> {
    app.state::<Host>()
}

fn compact_surface(app: &AppHandle, detached: bool, rounded: bool) -> placement::CompactSurface {
    host(app).compact_surface.lock().unwrap()[usize::from(detached)]
        .unwrap_or_else(|| placement::CompactSurface::idle(detached, rounded))
}
fn expanded_surface_height(app: &AppHandle, detached: bool) -> f64 {
    host(app).expanded_surface_height.lock().unwrap()[usize::from(detached)]
}
const QUIT_FLAG: &str = "--buzu-quit";
static FRESH_INSTALL: AtomicBool = AtomicBool::new(false);
/// True on the very first launch on this PC (no settings file existed).
pub(crate) fn fresh_install() -> bool {
    FRESH_INSTALL.load(Ordering::SeqCst)
}
fn snapshot(app: &AppHandle) -> Snapshot {
    let mut s = host(app).snapshot.lock().unwrap().clone();
    s.runtime_revision = host(app).runtime_revision.load(Ordering::SeqCst);
    let native = host(app);
    let runtime = native.desktop.lock().unwrap();
    s.desktop = runtime.view(
        &s.settings.desktop,
        s.settings.width,
        s.settings.head_only,
        s.settings.companion.privacy,
    );
    s.desktop.observing = s.desktop.observing && s.visible && !s.suspended;
    #[cfg(windows)]
    if !s.settings.companion.privacy && native.game.active(&s.settings.desktop) {
        s.desktop.gaming = true;
    }
    #[cfg(windows)]
    if s.visible && !s.settings.companion.privacy && native.game.hidden(&s.settings.desktop) {
        s.desktop.game_mode = true;
        s.desktop.reason = "Game mode · In the tray".into();
        s.visible = false;
    }
    if s.desktop.mode == "island" && s.desktop.profile.is_none() {
        if let Some((x, y)) = runtime.island_location {
            s.desktop.x = x;
            s.desktop.y = y;
        }
    }
    let fullscreen = (s.desktop.placement == "smart" || s.settings.desktop.reserve_top)
        && s.settings.desktop.fullscreen_peek
        && runtime.fullscreen
        && !runtime.fullscreen_override;
    s.peeked = s.peeked || s.desktop.auto_peek || fullscreen;
    if fullscreen && !s.desktop.game_mode {
        s.desktop.reason = "Full-screen app: staying out of the way".into();
    }
    s
}
fn invalidate_surface(app: &AppHandle) {
    let native = host(app);
    let mut s = native.snapshot.lock().unwrap();
    s.panel_revision = s.panel_revision.wrapping_add(1);
}
fn publish(app: &AppHandle) {
    let current = snapshot(app);
    #[cfg(windows)]
    {
        let game = &host(app).game;
        game.validate(
            &current.settings.desktop,
            current.settings.companion.privacy,
        );
        windows_game_hud::sync(app);
        windows_dock::refresh(app);
    }
    context::sync_lifecycle(app, &current);
    activity::sync_lifecycle(app, &current);
    media::sync_lifecycle(app, &current);
    if current.suspended || current.settings.companion.privacy || !current.visible || current.paused
    {
        assistant::clear(app);
    }
    if current.suspended || current.settings.companion.privacy {
        actions::interrupt_admin(app);
        if let Some(actions) = app.try_state::<actions::Service>() {
            actions.cancel_for_lifecycle();
        }
        if let Some(computer) = app.try_state::<computer::Service>() {
            computer.clear_pick();
        }
    }
    if current.settings.companion.privacy
        || !current.visible
        || current.suspended
        || current.paused
        || current.peeked
    {
        if let Some(speech) = app.try_state::<speech::Service>() {
            speech.cancel(app);
        }
    }
    tts::sync_lifecycle(app);
    if let Some(chat) = app.try_state::<chat::ChatService>() {
        let s = snapshot(app);
        if s.settings.companion.privacy || !s.visible || s.suspended || s.paused {
            chat.cancel();
            screen_message::clear(app, None);
        }
    }
    host(app).runtime_revision.fetch_add(1, Ordering::SeqCst);
    refresh_cursor(app);
    #[cfg(windows)]
    if let Some(w) = app.get_webview_window("companion") {
        windows_lifecycle::refresh_desktop(&w);
    }
    let _ = app.emit_to("companion", "desktop-state", snapshot(app));
    let _ = app.emit_to("dashboard", "desktop-state", snapshot(app));
    let _ = app.emit_to("island", "desktop-state", snapshot(app));
    updates::sync(app, snapshot(app).settings.companion.auto_update);
    wake::sync(app);
    pomodoro::sync(app);
}
/// A full-screen app (game, video, presentation) is in front.
pub(crate) fn fullscreen_app(app: &AppHandle) -> bool {
    let native = host(app);
    let runtime = native.desktop.lock().unwrap();
    runtime.fullscreen && !runtime.fullscreen_override
}
/// Restores the Windows taskbar and stops everything Buzu owns: used on exit
/// and right before an update installer replaces the app.
pub(crate) fn shutdown_owned(app: &AppHandle) {
    activity::shutdown(app);
    #[cfg(windows)]
    windows_dock::shutdown(app);
    #[cfg(windows)]
    if let Some(host) = app.try_state::<Host>() {
        host.game.stop();
        windows_game_hud::close();
    }
    if let Some(speech) = app.try_state::<speech::Service>() {
        speech.shutdown();
    }
    if let Some(wake) = app.try_state::<wake::Service>() {
        wake.shutdown();
    }
    if let Some(voice) = app.try_state::<tts::Service>() {
        voice.shutdown();
    }
    if let Some(watch) = app.try_state::<notify_watch::Service>() {
        watch.shutdown();
    }
    if let Some(chat) = app.try_state::<chat::ChatService>() {
        chat.shutdown();
    }
    if let Some(media) = app.try_state::<media::Service>() {
        media.shutdown();
    }
}
fn refresh_cursor(app: &AppHandle) {
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window("companion") {
        windows_lifecycle::refresh_cursor(&window);
    }
}
pub(crate) fn cursor_active(app: &AppHandle) -> bool {
    let state = snapshot(app);
    state.visible
        && !state.paused
        && !state.suspended
        && (!state.peeked || state.desktop.auto_peek)
        && (state.settings.island.tracking != "off"
            || state.desktop.placement == "smart"
            || host(app).desktop.lock().unwrap().dragging)
}
pub(crate) fn eco_active(app: &AppHandle) -> bool {
    let state = snapshot(app);
    state.settings.companion.eco || (state.settings.companion.eco_on_battery && state.on_battery)
}
fn report(app: &AppHandle, error: impl std::fmt::Display) {
    problem_report::error("desktop", &error);
    let _ = app.emit_to("companion", "desktop-error", error.to_string());
    let _ = app.emit_to("dashboard", "desktop-error", error.to_string());
}
fn persist(app: &AppHandle) -> Result<(), String> {
    let state = host(app);
    let value = snapshot(app).settings;
    let parent = state
        .settings_path
        .parent()
        .ok_or("Missing settings directory")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = state.settings_path.with_extension("tmp");
    fs::write(
        &temp,
        serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(temp, &state.settings_path).map_err(|e| e.to_string())
}
fn monitor_id(m: &tauri::Monitor) -> String {
    m.name()
        .cloned()
        .unwrap_or_else(|| format!("Display at {},{}", m.position().x, m.position().y))
}
fn selected_monitor(app: &AppHandle, preferred: Option<&str>) -> Result<tauri::Monitor, String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    if let Some(selected) = monitors
        .iter()
        .find(|monitor| preferred.is_some_and(|id| monitor_id(monitor) == id))
    {
        return Ok(selected.clone());
    }
    app.primary_monitor()
        .map_err(|e| e.to_string())?
        .or_else(|| monitors.into_iter().next())
        .ok_or_else(|| "No display is available".into())
}
fn place(app: &AppHandle) -> Result<(), String> {
    place_at(app, None)
}
// A launch settles at its existing physical anchor. Foreground information may
// arrive during the welcome; apply any new smart anchor on the next real event,
// rather than moving the window at the very end of its shrink animation.
fn place_at(app: &AppHandle, launch_anchor: Option<PhysicalPosition<i32>>) -> Result<(), String> {
    let state = host(app);
    if state.placing.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let result = (|| {
        let window = app
            .get_webview_window("companion")
            .ok_or("Companion window missing")?;
        let current = snapshot(app);
        #[cfg(windows)]
        if current.desktop.game_mode {
            if !state.hidden_for_game.load(Ordering::SeqCst) {
                state.entrance.finish();
                state.surface_expanded.store(false, Ordering::SeqCst);
                {
                    let mut snapshot = state.snapshot.lock().unwrap();
                    snapshot.expanded = false;
                    snapshot.panel_revision = snapshot.panel_revision.wrapping_add(1);
                }
                if let Ok(hwnd) = window.hwnd() {
                    state.appbar.lock().unwrap().remove(hwnd.0 as _);
                }
                *state.dock_target.lock().unwrap() = None;
                if let Some(island) = app.get_webview_window("island") {
                    island.hide().map_err(|e| e.to_string())?;
                }
                window.hide().map_err(|e| e.to_string())?;
                state.hidden_for_game.store(true, Ordering::SeqCst);
            }
            return Ok(());
        }
        let layout = &current.desktop;
        let settings = current.settings.clone();
        let selected = selected_monitor(app, settings.monitor.as_deref())?;
        let scale = selected.scale_factor();
        let mut work = selected.work_area().to_owned();
        #[cfg(windows)]
        let reserved = {
            let raw = selected.position();
            let dim = selected.size();
            let dock_window = if layout.mode == "floating" {
                app.get_webview_window("island")
                    .ok_or("Island shell missing")?
            } else {
                window.clone()
            };
            host(app).appbar.lock().unwrap().configure(
                &dock_window,
                settings.desktop.reserve_top
                    && !current.peeked
                    && current.visible
                    && !current.suspended,
                placement::Area {
                    x: raw.x,
                    y: raw.y,
                    width: dim.width,
                    height: dim.height,
                },
                ((placement::COMPACT_HEIGHT + f64::from(settings.island.offset_y.min(128))) * scale)
                    .round() as u32,
                false,
            )?
        };
        // Re-read after Explorer updates its work area for an AppBar.
        if let Ok(list) = app.available_monitors() {
            if let Some(m) = list.iter().find(|m| monitor_id(m) == monitor_id(&selected)) {
                work = m.work_area().to_owned();
            }
        }
        let mut peeked = current.peeked;
        let surface_expanded = state.surface_expanded.load(Ordering::SeqCst);
        let arrival = state.entrance.active()
            && layout.mode == "island"
            && !peeked
            && !current.expanded
            && !current.paused
            && !current.suspended
            && !settings.companion.privacy;
        let mut size = if layout.mode == "floating" {
            let s = placement::window_size(layout.width, layout.head_only, scale);
            (s.0.min(work.size.width), s.1.min(work.size.height))
        } else if peeked {
            placement::peek_size(scale, work.size.width, work.size.height)
        } else if arrival {
            placement::arrival_size(scale, work.size.width, work.size.height)
        } else {
            placement::island_size(surface_expanded, scale, work.size.width, work.size.height)
        };
        let area = placement::Area {
            x: work.position.x,
            y: work.position.y,
            width: work.size.width,
            height: work.size.height,
        };
        let mut point = if layout.mode == "floating" {
            desktop_policy::floating_position(area, size, layout.x, layout.y)
        } else if peeked {
            placement::peek_position(
                area,
                size,
                scale,
                settings.island.offset_y,
                &settings.companion.peek_edge,
            )
        } else if layout.profile.is_some() {
            desktop_policy::floating_position(
                area,
                (
                    size.0,
                    ((placement::PANEL_HEIGHT * scale).round() as u32).min(area.height),
                ),
                layout.x,
                layout.y,
            )
        } else {
            placement::island_position(
                placement::Area {
                    x: work.position.x,
                    y: work.position.y,
                    width: work.size.width,
                    height: work.size.height,
                },
                if arrival {
                    placement::island_size(false, scale, area.width, area.height)
                } else {
                    size
                },
                scale,
                settings.island.offset_x,
                settings.island.offset_y,
            )
        };
        #[cfg(windows)]
        if let Some(rect) = reserved.filter(|_| layout.mode == "island") {
            point.1 = rect.top + (settings.island.offset_y.min(128) as f64 * scale).round() as i32;
        }
        if !peeked
            && layout.placement == "smart"
            && !(settings.desktop.reserve_top && layout.mode == "island")
        {
            if layout.mode == "island" && (current.expanded || surface_expanded || arrival) {
                if let Some(anchor) = host(app).desktop.lock().unwrap().smart_anchor {
                    point = (
                        anchor
                            .0
                            .clamp(area.x, area.x + area.width.saturating_sub(size.0) as i32),
                        anchor.1.clamp(
                            area.y,
                            area.y
                                + area.height.saturating_sub(if arrival {
                                    placement::island_size(false, scale, area.width, area.height).1
                                } else {
                                    size.1
                                }) as i32,
                        ),
                    );
                }
            } else {
                let (foreground, chrome_bar, fullscreen) = {
                    let runtime = state.desktop.lock().unwrap();
                    (
                        runtime.foreground,
                        runtime.chrome_address_bar,
                        runtime.fullscreen,
                    )
                };
                let chrome_bar = if layout.mode == "island" {
                    island_anchor::browser_anchor(&current, chrome_bar)
                } else {
                    None
                };
                let chrome_anchor = chrome_bar.and_then(|bar| {
                    let width = (f64::from(settings.island.width) * scale).ceil() as u32;
                    desktop_policy::chrome_position(
                        area,
                        selected.position().x + (selected.size().width / 2) as i32,
                        size,
                        width,
                        bar,
                        &settings.desktop.zones,
                    )
                });
                let toolbar = if layout.mode == "island" {
                    chrome_bar.filter(|bar| bar.editing).map(|bar| bar.field)
                } else if !fullscreen {
                    foreground.map(|rect| desktop_policy::Rect {
                        h: rect.h.min((96. * scale).round() as u32),
                        ..rect
                    })
                } else {
                    None
                };
                let (safe, blocked) = chrome_anchor.map_or_else(
                    || {
                        desktop_policy::smart_position(
                            area,
                            size,
                            point,
                            &settings.desktop.zones,
                            foreground,
                            toolbar,
                            scale,
                        )
                    },
                    |anchor| (anchor, false),
                );
                if blocked {
                    let native = host(app);
                    {
                        let mut r = native.desktop.lock().unwrap();
                        r.auto_peek = true;
                        r.blocked = true;
                    }
                    peeked = true;
                    size = placement::peek_size(scale, area.width, area.height);
                    point = placement::peek_position(
                        area,
                        size,
                        scale,
                        settings.island.offset_y,
                        &settings.companion.peek_edge,
                    );
                } else {
                    point = safe;
                    if layout.mode == "island" {
                        host(app).desktop.lock().unwrap().smart_anchor = Some(safe);
                    }
                }
            }
        }
        if let Some(anchor) =
            launch_anchor.filter(|_| layout.mode == "island" && !peeked && !current.expanded)
        {
            #[cfg(windows)]
            let reserved_top = reserved.map(|r| r.top);
            #[cfg(not(windows))]
            let reserved_top = None;
            point =
                placement::arrival_settle_position(area, size, (anchor.x, anchor.y), reserved_top);
            host(app).desktop.lock().unwrap().smart_anchor = Some(point);
        }
        if arrival {
            size.1 = placement::arrival_available_height(area, point.1, size.1);
        }
        if window.inner_size().map_err(|e| e.to_string())? != PhysicalSize::new(size.0, size.1) {
            window
                .set_size(PhysicalSize::new(size.0, size.1))
                .map_err(|e| e.to_string())?;
        }
        if window.outer_position().map_err(|e| e.to_string())?
            != PhysicalPosition::new(point.0, point.1)
        {
            window
                .set_position(PhysicalPosition::new(point.0, point.1))
                .map_err(|e| e.to_string())?;
        }
        if !window.is_always_on_top().map_err(|e| e.to_string())? {
            window.set_always_on_top(true).map_err(|e| e.to_string())?;
        }
        let compact = compact_surface(app, false, settings.island.shape == "rounded");
        #[cfg(windows)]
        if peeked && layout.mode == "island" {
            windows_lifecycle::notch_region(&window, &settings.companion.peek_edge)?;
        } else {
            windows_lifecycle::surface_region(
                &window,
                if layout.mode == "floating" {
                    size.0 as f64 / scale
                } else if surface_expanded || arrival {
                    420.0
                } else {
                    compact.width
                },
                if layout.mode == "floating" || arrival {
                    size.1 as f64 / scale
                } else if surface_expanded {
                    expanded_surface_height(app, false)
                } else {
                    compact.height
                },
                if layout.mode == "floating" {
                    18.0
                } else if surface_expanded || arrival {
                    if settings.island.shape == "capsule" {
                        28.0
                    } else {
                        24.0
                    }
                } else {
                    compact.radius
                },
                if layout.mode == "floating" || surface_expanded || arrival {
                    0.
                } else {
                    compact.glow
                },
            )?;
        }
        if !peeked {
            host(app).desktop.lock().unwrap().home =
                if layout.mode == "floating" || surface_expanded || arrival {
                    desktop_policy::Rect {
                        x: point.0,
                        y: point.1,
                        w: size.0,
                        h: size.1,
                    }
                } else {
                    compact.bounds(point, size, scale)
                };
            if layout.mode == "island" {
                let x = (point.0 - area.x) as f64 / area.width.saturating_sub(size.0).max(1) as f64;
                let h = ((placement::PANEL_HEIGHT * scale).round() as u32).min(area.height);
                let y = (point.1 - area.y) as f64 / area.height.saturating_sub(h).max(1) as f64;
                host(app).desktop.lock().unwrap().island_location =
                    Some((x.clamp(0., 1.), y.clamp(0., 1.)));
            }
        }
        // A temporary fallback display must not replace the user's selection.
        state
            .snapshot
            .lock()
            .unwrap()
            .settings
            .monitor
            .get_or_insert_with(|| monitor_id(&selected));
        #[cfg(windows)]
        let reserved_top = reserved.map(|r| r.top);
        #[cfg(not(windows))]
        let reserved_top = None;
        island_anchor::place(
            app,
            area,
            scale,
            reserved_top,
            selected.position().x + (selected.size().width / 2) as i32,
        )?;
        #[cfg(windows)]
        if state.hidden_for_game.load(Ordering::SeqCst) {
            if current.visible {
                let hwnd = window.hwnd().map_err(|e| e.to_string())?;
                unsafe {
                    use windows_sys::Win32::UI::WindowsAndMessaging::{
                        ShowWindow, SW_SHOWNOACTIVATE,
                    };
                    ShowWindow(hwnd.0 as _, SW_SHOWNOACTIVATE);
                }
            }
            state.hidden_for_game.store(false, Ordering::SeqCst);
        }
        Ok(())
    })();
    state.placing.store(false, Ordering::SeqCst);
    refresh_cursor(app);
    result
}
fn show(app: &AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    host(app).game.show_buzu();
    host(app).desktop.lock().unwrap().manual();
    host(app).snapshot.lock().unwrap().peeked = false;
    host(app).snapshot.lock().unwrap().visible = true;
    if let Err(error) = place(app) {
        report(app, error);
    }
    let window = app
        .get_webview_window("companion")
        .ok_or("Companion window missing")?;
    window.show().map_err(|e| e.to_string())?;
    host(app).snapshot.lock().unwrap().visible = true;
    publish(app);
    Ok(())
}
fn hide(app: &AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    host(app).game.stop();
    host(app).entrance.finish();
    host(app).snapshot.lock().unwrap().visible = false;
    if let Some(w) = app.get_webview_window("island") {
        let _ = w.hide();
    }
    #[cfg(windows)]
    if let Some(w) = app.get_webview_window("companion") {
        if let Ok(hwnd) = w.hwnd() {
            host(app).appbar.lock().unwrap().remove(hwnd.0 as _);
        }
    }
    publish(app);
    app.get_webview_window("companion")
        .ok_or("Companion window missing")?
        .hide()
        .map_err(|e| e.to_string())
}
pub(crate) fn desktop_context(
    app: &AppHandle,
    id: Option<String>,
    rect: Option<desktop_policy::Rect>,
    pid: u32,
    chrome_address_bar: Option<desktop_policy::ChromeAddressBar>,
    framed_maximized: bool,
) {
    let s = snapshot(app);
    if s.settings.companion.privacy || (!s.visible && !s.desktop.game_mode) || s.suspended {
        return;
    }
    let fullscreen = !framed_maximized
        && chrome_address_bar.is_none()
        && rect.is_some_and(|rect| {
            selected_monitor(app, s.settings.monitor.as_deref()).is_ok_and(|monitor| {
                let position = monitor.position();
                let size = monitor.size();
                rect.covers(placement::Area {
                    x: position.x,
                    y: position.y,
                    width: size.width,
                    height: size.height,
                })
            })
        });
    {
        let native = host(app);
        let mut runtime = native.desktop.lock().unwrap();
        if runtime.dragging {
            return;
        }
        if runtime.blocked {
            runtime.blocked = false;
            runtime.auto_peek = false;
        }
        runtime.context_identity(id, rect, fullscreen, pid);
        runtime.chrome_address_bar = chrome_address_bar;
    }
    let next = snapshot(app);
    if s.desktop.mode != next.desktop.mode
        || s.desktop.width != next.desktop.width
        || s.desktop.head_only != next.desktop.head_only
        || s.peeked != next.peeked
    {
        invalidate_surface(app);
    }
    if let Err(e) = place(app) {
        report(app, e)
    }
    publish(app);
}
fn pointer_clock() -> u64 {
    static CLOCK: OnceLock<std::time::Instant> = OnceLock::new();
    CLOCK
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}
pub(crate) fn desktop_pointer(app: &AppHandle, x: i32, y: i32) {
    {
        let native = host(app);
        let s = native.snapshot.lock().unwrap();
        if s.settings.desktop.placement != "smart" && !s.settings.desktop.profiles_enabled {
            return;
        }
    }
    let s = snapshot(app);
    if !s.visible || s.paused || s.suspended || s.settings.companion.privacy {
        return;
    }
    let scale = app
        .get_webview_window("companion")
        .and_then(|w| w.scale_factor().ok())
        .unwrap_or(1.);
    let enabled = s.desktop.placement == "smart"
        && s.settings.desktop.quick_pass
        && !s.expanded
        && !host(app).surface_expanded.load(Ordering::SeqCst)
        && !host(app).entrance.active()
        && !s.peeked
        && !s.settings.desktop.reserve_top;
    let changed = host(app)
        .desktop
        .lock()
        .unwrap()
        .pointer(x, y, pointer_clock(), scale, enabled);
    if changed {
        invalidate_surface(app);
        if let Err(e) = place(app) {
            report(app, e)
        }
        publish(app);
        #[cfg(windows)]
        if !s.desktop.auto_peek {
            if let Some(w) = app.get_webview_window("companion") {
                if let Ok(h) = w.hwnd() {
                    unsafe {
                        windows_sys::Win32::UI::WindowsAndMessaging::SetTimer(
                            h.0 as _,
                            windows_desktop::YIELD_TIMER,
                            1250,
                            None,
                        );
                    }
                }
            }
        }
    }
}
pub(crate) fn display_changed(app: &AppHandle) {
    #[cfg(windows)]
    windows_dock::sync_displays(app);
    let _ = app.emit_to("dashboard", "desktop-displays-changed", ());
    host(app).desktop.lock().unwrap().smart_anchor = None;
    if host(app).desktop.lock().unwrap().dragging {
        return;
    }
    if let Err(error) = place(app) {
        report(app, error);
    }
    publish(app);
}
#[cfg(windows)]
pub(crate) fn power_changed(app: &AppHandle, suspended: bool) {
    let resumed = {
        let native = host(app);
        let mut state = native.snapshot.lock().unwrap();
        let resumed = state.suspended && !suspended;
        state.suspended = suspended;
        state.on_battery = on_battery();
        state.battery_percent = battery_percent();
        resumed
    };
    if !suspended {
        display_changed(app);
    }
    publish(app);
    if resumed {
        windows_dock::restore_saved(app);
    }
}
pub(crate) fn battery_changed(app: &AppHandle) {
    let next = on_battery();
    let percent = battery_percent();
    let native = host(app);
    let mut state = native.snapshot.lock().unwrap();
    if state.on_battery == next && state.battery_percent == percent {
        return;
    }
    state.on_battery = next;
    state.battery_percent = percent;
    drop(state);
    publish(app);
}

fn set_panel(app: &AppHandle, expanded: bool, focus: bool) -> Result<(), String> {
    if host(app).entrance.active() {
        return Ok(());
    }
    if expanded {
        #[cfg(windows)]
        host(app).game.show_buzu();
        let native = host(app);
        let mut r = native.desktop.lock().unwrap();
        r.auto_peek = false;
        r.yield_home = None;
        r.fullscreen_override = true;
    }
    {
        let native = host(app);
        let mut state = native.snapshot.lock().unwrap();
        if state.expanded != expanded {
            state.panel_revision = state.panel_revision.wrapping_add(1);
        }
        state.expanded = expanded;
        if expanded {
            state.peeked = false;
        }
    }
    if expanded {
        host(app).entrance.finish();
        host(app).surface_expanded.store(true, Ordering::SeqCst);
        place(app)?;
        if !snapshot(app).visible {
            island_window(app)?.show().map_err(|e| e.to_string())?;
            host(app).snapshot.lock().unwrap().visible = true;
        }
        if focus {
            island_window(app)?.set_focus().map_err(|e| e.to_string())?;
        }
    }
    publish(app);
    Ok(())
}
pub(crate) fn shortcut_pressed(app: &AppHandle, id: u32) {
    if tts::shortcut(app, id)
        || speech::shortcut(app, id)
        || clipboard::shortcut(app, id)
        || explain_key::shortcut(app, id)
    {
        return;
    }
    if host(app).shortcut_id.load(Ordering::SeqCst) != id {
        return;
    }
    let expanded = !snapshot(app).expanded || !snapshot(app).visible;
    if let Err(error) = set_panel(app, expanded, expanded) {
        report(app, error);
    }
}
pub(crate) fn remember_position(app: &AppHandle) {
    if snapshot(app).peeked && snapshot(app).desktop.mode == "island" {
        return;
    }
    let result = (|| -> Result<(), String> {
        let window = app
            .get_webview_window("companion")
            .ok_or("Missing window")?;
        let monitor = selected_monitor(app, snapshot(app).settings.monitor.as_deref())?;
        let work = monitor.work_area();
        let scale = monitor.scale_factor();
        let point = window.outer_position().map_err(|e| e.to_string())?;
        let size = window.outer_size().map_err(|e| e.to_string())?;
        let layout = snapshot(app).desktop;
        if layout.mode == "floating" {
            let x = (point.x - work.position.x) as f64
                / (work.size.width.saturating_sub(size.width).max(1)) as f64;
            let y = (point.y - work.position.y) as f64
                / (work.size.height.saturating_sub(size.height).max(1)) as f64;
            let native = host(app);
            let mut runtime = native.desktop.lock().unwrap();
            runtime.dragging = false;
            let mut save_global = true;
            if let Some(v) = runtime.override_layout.as_mut() {
                v.x = x.clamp(0., 1.);
                v.y = y.clamp(0., 1.);
                save_global = v.app.is_empty();
            }
            if save_global {
                let mut s = native.snapshot.lock().unwrap();
                s.settings.desktop.x = x.clamp(0., 1.);
                s.settings.desktop.y = y.clamp(0., 1.);
                s.settings_revision = s.settings_revision.wrapping_add(1);
            }
            drop(runtime);
            place(app)?;
            publish(app);
            return persist(app);
        }
        {
            let native = host(app);
            let mut state = native.snapshot.lock().unwrap();
            state.settings.island.offset_x = ((point.x as f64 + size.width as f64 / 2.0
                - work.position.x as f64
                - work.size.width as f64 / 2.0)
                / scale)
                .round() as i32;
            state.settings.island.offset_y = ((point.y as f64 - work.position.y as f64) / scale)
                .round()
                .max(0.0) as u32;
            state.settings_revision = state.settings_revision.wrapping_add(1);
        }
        place(app)?;
        publish(app);
        persist(app)
    })();
    if let Err(error) = result {
        report(app, error);
    }
}

fn register_shortcut(app: &AppHandle, chord: &str) -> Result<(), String> {
    if speech::conflicts(app, chord) {
        return Err("This shortcut is assigned to voice input. Choose another.".into());
    }
    #[cfg(windows)]
    {
        let window = app
            .get_webview_window("companion")
            .ok_or("Missing window")?;
        let old = host(app).shortcut_id.load(Ordering::SeqCst);
        if old != 0
            && island::parse_shortcut(chord)
                == island::parse_shortcut(&snapshot(app).settings.island.shortcut)
        {
            return Ok(());
        }
        let id = if old == 1 { 2 } else { 1 };
        windows_lifecycle::register_shortcut(&window, id, chord)?;
        if old != 0 {
            windows_lifecycle::unregister_shortcut(&window, old);
        }
        host(app).shortcut_id.store(id, Ordering::SeqCst);
        host(app).snapshot.lock().unwrap().shortcut_available = true;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (app, chord);
        Err("Global shortcut is currently Windows-only".into())
    }
}
fn checked(
    app: &AppHandle,
    id: &str,
    label: &str,
    value: bool,
) -> tauri::Result<CheckMenuItem<tauri::Wry>> {
    CheckMenuItem::with_id(app, id, label, true, value, None::<&str>)
}
fn controls(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let state = snapshot(app);
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(
        app,
        "dock-toggle",
        if state.desktop.mode == "floating" {
            "Return Buzu to island"
        } else {
            "Detach Buzu"
        },
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "quick-settings",
        "Quick settings",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "chat",
        "Open Buzu Chat",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "actions",
        "Open Action Center",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "dashboard",
        "Open dashboard",
        true,
        None::<&str>,
    )?)?;
    #[cfg(windows)]
    menu.append(&MenuItem::with_id(
        app,
        "taskbar-preview",
        "Open taskbar preview",
        true,
        None::<&str>,
    )?)?;
    #[cfg(windows)]
    menu.append(&MenuItem::with_id(
        app,
        "taskbar-restore",
        "Restore Windows taskbar",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "peek",
        "Peek at screen edge",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "show",
        "Show Buzu",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "hide",
        "Hide to tray",
        true,
        None::<&str>,
    )?)?;
    menu.append(&checked(app, "pause", "Pause animation", state.paused)?)?;
    menu.append(&checked(app, "mute", "Mute Buzu", state.settings.muted)?)?;
    #[cfg(windows)]
    if state.settings.desktop.game_performance {
        menu.append(&MenuItem::with_id(
            app,
            "move-game-overlay",
            "Move game overlay",
            true,
            None::<&str>,
        )?)?;
    }
    menu.append(&MenuItem::with_id(
        app,
        "island",
        "Open / close Island",
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    let displays = Submenu::new(app, "Selected screen (one only)", true)?;
    for monitor in app.available_monitors()? {
        let id = monitor_id(&monitor);
        let label = format!(
            "{} · {}×{} · {}%",
            id,
            monitor.size().width,
            monitor.size().height,
            (monitor.scale_factor() * 100.0).round()
        );
        displays.append(&checked(
            app,
            &format!("monitor:{id}"),
            &label,
            Some(id) == state.settings.monitor,
        )?)?;
    }
    menu.append(&displays)?;
    let sizes = Submenu::new(app, "Floating size", true)?;
    for width in [80, 110, 140, 180, 220, 280] {
        sizes.append(&checked(
            app,
            &format!("float-size:{width}"),
            match width {
                80 => "Tiny · 80 px",
                110 => "Small · 110 px",
                140 => "Medium · 140 px",
                180 => "180 px",
                220 => "220 px",
                280 => "Large",
                _ => "Medium",
            },
            width
                == if state.desktop.mode == "floating" {
                    state.desktop.width
                } else {
                    state.settings.desktop.floating_size
                },
        )?)?;
    }
    menu.append(&sizes)?;
    let rates = Submenu::new(app, "Drawing FPS", true)?;
    for fps in FPS {
        rates.append(&checked(
            app,
            &format!("fps:{fps}"),
            &fps.to_string(),
            state.settings.fps == json!(fps),
        )?)?;
    }
    rates.append(&checked(
        app,
        "fps:unlimited",
        "Unlimited",
        state.settings.fps == json!("unlimited"),
    )?)?;
    menu.append(&rates)?;
    menu.append(&checked(
        app,
        "body",
        "Show full body when floating",
        !state.desktop.head_only,
    )?)?;
    let outfits = Submenu::new(app, "Outfit", true)?;
    for name in OUTFITS {
        outfits.append(&checked(
            app,
            &format!("outfit:{name}"),
            name,
            name == state.settings.outfit,
        )?)?;
    }
    menu.append(&outfits)?;
    let expressions = Submenu::new(app, "Expressions", true)?;
    for entry in expression_catalog() {
        expressions.append(&MenuItem::with_id(
            app,
            format!("expression:{}", entry.id),
            entry.id.clone(),
            true,
            None::<&str>,
        )?)?;
    }
    menu.append(&expressions)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        "quit",
        "Quit Buzu",
        true,
        None::<&str>,
    )?)?;
    Ok(menu)
}
fn refresh_tray(app: &AppHandle) {
    match controls(app) {
        Ok(menu) => {
            if let Some(tray) = app.tray_by_id("buzu") {
                if let Err(error) = tray.set_menu(Some(menu)) {
                    report(app, error);
                }
            }
        }
        Err(error) => report(app, error),
    }
}
fn menu_action(app: &AppHandle, id: &str) {
    let action = (|| -> Result<(), String> {
        match id {
            "dock-toggle" => {
                return desktop_mode(
                    app.get_webview_window("companion")
                        .ok_or("Companion missing")?,
                    if snapshot(app).desktop.mode == "floating" {
                        "island"
                    } else {
                        "floating"
                    }
                    .into(),
                )
            }
            "quick-settings" => {
                set_panel(app, true, true)?;
                return app
                    .emit_to(
                        if snapshot(app).desktop.mode == "floating" {
                            "island"
                        } else {
                            "companion"
                        },
                        "desktop-tab",
                        "settings",
                    )
                    .map_err(|e| e.to_string());
            }
            "body" => {
                return desktop_display(
                    app.get_webview_window("companion")
                        .ok_or("Companion missing")?,
                    !snapshot(app).desktop.head_only,
                )
            }
            "dashboard" | "chat" | "actions" => {
                let section = match id {
                    "chat" => Some("chat"),
                    "actions" => Some("actions"),
                    _ => None,
                };
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = open_dashboard(&app, section).await {
                        report(&app, e);
                    }
                });
                return Ok(());
            }
            "peek" => return set_peek(app, true),
            #[cfg(windows)]
            "taskbar-preview" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = windows_dock::open(app.clone(), false).await {
                        report(&app, error);
                    }
                });
                return Ok(());
            }
            #[cfg(windows)]
            "taskbar-restore" => {
                windows_dock::restore_windows_taskbar(app);
                return remember_taskbar(app, false);
            }
            "show" => return show(app),
            "hide" => return hide(app),
            #[cfg(windows)]
            "move-game-overlay" => return windows_game_hud::edit(app),
            "quit" => {
                app.exit(0);
                return Ok(());
            }
            "island" => return set_panel(app, !snapshot(app).expanded, true),
            _ => {}
        }
        if let Some(value) = id.strip_prefix("float-size:") {
            return desktop_resize(
                app.get_webview_window("companion")
                    .ok_or("Companion missing")?,
                value.parse().map_err(|_| "Invalid size")?,
            );
        }
        if let Some(name) = id.strip_prefix("expression:") {
            // Only IDs from our static native menu can dispatch a performance.
            if !snapshot(app).settings.companion.privacy
                && expression_catalog().iter().any(|entry| entry.id == name)
            {
                app.emit_to("companion", "desktop-expression", name)
                    .map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let mut needs_placement = false;
        {
            let native = host(app);
            let mut state = native.snapshot.lock().unwrap();
            match id {
                "pause" => state.paused = !state.paused,
                "mute" => state.settings.muted = !state.settings.muted,
                "body" => {
                    state.settings.head_only = !state.settings.head_only;
                    needs_placement = true;
                }
                _ => {
                    if let Some(value) = id.strip_prefix("monitor:") {
                        state.settings.monitor = Some(value.into());
                        needs_placement = true;
                    } else if let Some(value) = id.strip_prefix("size:") {
                        state.settings.width = value.parse().map_err(|_| "Invalid width")?;
                        needs_placement = true;
                    } else if let Some(value) = id.strip_prefix("fps:") {
                        state.settings.fps = if value == "unlimited" {
                            json!(value)
                        } else {
                            json!(value.parse::<u16>().map_err(|_| "Invalid FPS")?)
                        };
                    } else if let Some(value) = id.strip_prefix("outfit:") {
                        state.settings.outfit = value.into();
                    } else {
                        return Err("Unknown desktop action".into());
                    }
                }
            }
            state.settings = state.settings.clone().validated();
            state.settings_revision = state.settings_revision.wrapping_add(1);
        }
        if needs_placement {
            place(app)?;
        }
        publish(app);
        persist(app)?;
        #[cfg(windows)]
        if id.starts_with("monitor:") {
            windows_dock::sync_displays(app);
        }
        Ok(())
    })();
    if let Err(error) = action {
        report(app, error);
    }
    refresh_tray(app);
}
fn companion_only(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "companion" {
        Ok(())
    } else {
        Err("This command belongs to the companion window".into())
    }
}
fn shell_window(window: &WebviewWindow) -> Result<(), String> {
    if ["companion", "island"].contains(&window.label()) {
        Ok(())
    } else {
        Err("This command belongs to the island shell".into())
    }
}
fn island_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    app.get_webview_window(if snapshot(app).desktop.mode == "floating" {
        "island"
    } else {
        "companion"
    })
    .ok_or("Island window missing".into())
}
fn settings_window(window: &WebviewWindow) -> Result<(), String> {
    if ["companion", "island", "dashboard"].contains(&window.label()) {
        Ok(())
    } else {
        Err("Unknown settings window".into())
    }
}
fn on_battery() -> bool {
    #[cfg(windows)]
    {
        let mut status = windows_sys::Win32::System::Power::SYSTEM_POWER_STATUS::default();
        (unsafe { windows_sys::Win32::System::Power::GetSystemPowerStatus(&mut status) } != 0
            && status.ACLineStatus == 0)
    }
    #[cfg(not(windows))]
    {
        false
    }
}
/// Charge percentage, read only when Windows reports a power-status change.
fn battery_percent() -> Option<u8> {
    #[cfg(windows)]
    {
        let mut status = windows_sys::Win32::System::Power::SYSTEM_POWER_STATUS::default();
        let ok =
            unsafe { windows_sys::Win32::System::Power::GetSystemPowerStatus(&mut status) } != 0;
        (ok && status.BatteryFlag != 255
            && status.BatteryFlag & 128 == 0
            && status.BatteryLifePercent <= 100)
            .then_some(status.BatteryLifePercent)
    }
    #[cfg(not(windows))]
    {
        None
    }
}
fn set_peek(app: &AppHandle, peeked: bool) -> Result<(), String> {
    host(app).desktop.lock().unwrap().manual();
    {
        let native = host(app);
        let mut state = native.snapshot.lock().unwrap();
        state.peeked = peeked;
        state.expanded = false;
        state.panel_revision = state.panel_revision.wrapping_add(1);
    }
    host(app).surface_expanded.store(false, Ordering::SeqCst);
    place(app)?;
    if peeked {
        app.get_webview_window("companion")
            .ok_or("Companion window missing")?
            .show()
            .map_err(|e| e.to_string())?;
        host(app).snapshot.lock().unwrap().visible = true;
    }
    publish(app);
    Ok(())
}
fn dashboard_background(theme: &str) -> tauri::window::Color {
    match theme {
        "frost" => tauri::window::Color(240, 244, 250, 255),
        "paper" => tauri::window::Color(249, 238, 223, 255),
        "contrast" => tauri::window::Color(0, 0, 0, 255),
        "aurora" => tauri::window::Color(22, 31, 46, 255),
        _ => tauri::window::Color(27, 31, 38, 255),
    }
}
fn dashboard_window_theme(theme: &str) -> tauri::Theme {
    match theme {
        "frost" | "paper" => tauri::Theme::Light,
        _ => tauri::Theme::Dark,
    }
}

async fn open_dashboard(app: &AppHandle, section: Option<&str>) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("dashboard") {
        if let Some(section) = section {
            let _ = app.emit_to("dashboard", "desktop-section", section);
        }
        w.unminimize().map_err(|e| e.to_string())?;
        w.show().map_err(|e| e.to_string())?;
        return w.set_focus().map_err(|e| e.to_string());
    }
    if host(app).dashboard_opening.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let page = section.map_or_else(
        || "dashboard.html".to_string(),
        |route| format!("dashboard.html#{route}"),
    );
    let theme = dashboard_window_theme(&snapshot(app).settings.dashboard_theme);
    let result =
        tauri::WebviewWindowBuilder::new(app, "dashboard", tauri::WebviewUrl::App(page.into()))
            .title("Buzu · Dashboard")
            .inner_size(1040.0, 760.0)
            .min_inner_size(720.0, 520.0)
            .resizable(true)
            .theme(Some(theme))
            // The theme's own canvas under the page, so resizing or maximizing
            // never shows a black edge before the page catches up.
            .background_color(dashboard_background(
                &snapshot(app).settings.dashboard_theme,
            ))
            .center()
            .build()
            .map(|_| ())
            .map_err(|e| e.to_string());
    host(app).dashboard_opening.store(false, Ordering::SeqCst);
    result
}
#[tauri::command]
async fn desktop_dashboard(window: WebviewWindow, section: Option<String>) -> Result<(), String> {
    settings_window(&window)?;
    open_dashboard(
        window.app_handle(),
        section.as_deref().filter(|s| {
            matches!(
                *s,
                "voice"
                    | "speech-models"
                    | "chat"
                    | "models"
                    | "overview"
                    | "notifications"
                    | "taskbar"
                    | "actions"
                    | "computer-tools"
                    | "welcome"
                    | "privacy"
                    | "whats-new"
            ) || s
                .strip_prefix("chat/")
                .is_some_and(|id| chat::valid_conversation_id(id).is_ok())
                || s.strip_prefix("actions/").is_some_and(|id| {
                    id.bytes().all(|ch| ch.is_ascii_digit())
                        && id
                            .parse::<u64>()
                            .is_ok_and(|id| id > 0 && id <= 9_000_000_000)
                })
        }),
    )
    .await
}
#[tauri::command]
fn desktop_dashboard_close(window: WebviewWindow) -> Result<(), String> {
    if window.label() != "dashboard" {
        return Err("Dashboard only".into());
    }
    window.close().map_err(|e| e.to_string())
}
#[tauri::command]
fn desktop_peek(window: WebviewWindow, peeked: bool) -> Result<(), String> {
    settings_window(&window)?;
    set_peek(window.app_handle(), peeked)
}
#[tauri::command]
fn desktop_visibility(window: WebviewWindow, visible: bool) -> Result<(), String> {
    settings_window(&window)?;
    if visible {
        show(window.app_handle())
    } else {
        hide(window.app_handle())
    }
}
#[tauri::command]
fn desktop_move_game_overlay(window: WebviewWindow) -> Result<(), String> {
    settings_window(&window)?;
    #[cfg(windows)]
    return windows_game_hud::edit(window.app_handle());
    #[cfg(not(windows))]
    Err("The game overlay is available on Windows.".into())
}
#[tauri::command]
fn desktop_audition(window: WebviewWindow, id: String) -> Result<(), String> {
    settings_window(&window)?;
    if host(window.app_handle()).entrance.active() {
        return Ok(());
    }
    let s = snapshot(window.app_handle());
    if !s.visible || s.peeked || s.paused || s.suspended || s.settings.companion.privacy {
        return Err(
            "Show and resume Buzu, and turn Privacy Shield off to try an expression.".into(),
        );
    }
    if !expression_catalog().iter().any(|entry| entry.id == id) {
        return Err("Unknown expression".into());
    }
    window
        .app_handle()
        .emit_to("companion", "desktop-expression", id)
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn desktop_patch(
    window: WebviewWindow,
    updates: serde_json::Map<String, Value>,
    revision: u64,
) -> Result<Snapshot, String> {
    settings_window(&window)?;
    let app = window.app_handle();
    let current = snapshot(app);
    if revision != current.settings_revision {
        return Err("SETTINGS_CONFLICT: preferences changed in another window".into());
    }
    let value = preferences::patch(
        serde_json::to_value(&current.settings).map_err(|e| e.to_string())?,
        updates,
    )?;
    let settings: Settings = serde_json::from_value(value).map_err(|e| e.to_string())?;
    apply_settings(app, settings.validated())
}
fn apply_settings(app: &AppHandle, settings: Settings) -> Result<Snapshot, String> {
    let before = snapshot(app);
    #[cfg(windows)]
    let dashboard_style = dashboard_window_theme(&settings.dashboard_theme);
    #[cfg(windows)]
    let dashboard_style_changed =
        dashboard_window_theme(&before.settings.dashboard_theme) != dashboard_style;
    #[cfg(windows)]
    let dock_display_changed = settings.taskbar.display != before.settings.taskbar.display
        || settings.monitor != before.settings.monitor;
    #[cfg(windows)]
    let dock_motion_changed = settings.taskbar.genie_minimize
        != before.settings.taskbar.genie_minimize
        || settings.companion.reduced_motion != before.settings.companion.reduced_motion;
    let runtime_before = host(app).desktop.lock().unwrap().clone();
    if settings.island.shortcut != before.settings.island.shortcut {
        register_shortcut(app, &settings.island.shortcut)?;
    }
    let geometry = |s: &Settings| {
        json!([
            s.monitor,
            s.island.width,
            s.island.shape,
            s.island.offset_x,
            s.island.offset_y,
            s.companion.peek_edge,
            s.desktop.mode,
            s.desktop.placement,
            s.desktop.x,
            s.desktop.y,
            s.desktop.floating_size,
            s.desktop.profiles_enabled,
            s.desktop.profiles,
            s.desktop.zones,
            s.desktop.reserve_top,
            s.desktop.quick_pass,
            s.desktop.fullscreen_peek,
            s.desktop.auto_game_mode,
            s.width,
            s.head_only,
            s.companion.privacy
        ])
    };
    let needs_placement = geometry(&settings) != geometry(&before.settings);
    let profiles_changed = json!([settings.desktop.profiles_enabled, settings.desktop.profiles])
        != json!([
            before.settings.desktop.profiles_enabled,
            before.settings.desktop.profiles
        ]);
    if needs_placement {
        let native = host(app);
        let mut r = native.desktop.lock().unwrap();
        if profiles_changed {
            r.manual_override = false;
            r.override_layout = None;
        } else {
            r.manual();
        }
        if !settings.desktop.profiles_enabled {
            r.active_app = None;
        }
        if settings.companion.privacy {
            r.context(None, None, false);
            r.context_pid = 0;
        }
    }
    host(app).snapshot.lock().unwrap().settings = settings;
    if needs_placement {
        invalidate_surface(app);
    }
    let result = (|| {
        if needs_placement {
            place(app)?;
        }
        persist(app)
    })();
    if let Err(e) = result {
        // The previous chord can become unavailable while rolling back a disk
        // failure. Never leave the newly registered chord active while the
        // saved preferences claim a different shortcut.
        if register_shortcut(app, &before.settings.island.shortcut).is_err() {
            let id = host(app).shortcut_id.swap(0, Ordering::SeqCst);
            #[cfg(windows)]
            if let Some(window) = app.get_webview_window("companion") {
                if id != 0 {
                    windows_lifecycle::unregister_shortcut(&window, id);
                }
            }
            #[cfg(not(windows))]
            let _ = id;
            host(app).snapshot.lock().unwrap().shortcut_available = false;
        }
        host(app).snapshot.lock().unwrap().settings = before.settings;
        *host(app).desktop.lock().unwrap() = runtime_before;
        if needs_placement {
            let _ = place(app);
        }
        publish(app);
        return Err(e);
    }
    host(app).snapshot.lock().unwrap().settings_revision = before.settings_revision.wrapping_add(1);
    #[cfg(windows)]
    if dashboard_style_changed {
        if let Some(window) = app.get_webview_window("dashboard") {
            let _ = window.set_theme(Some(dashboard_style));
        }
    }
    #[cfg(windows)]
    if dock_display_changed {
        windows_dock::sync_displays(app);
    } else if dock_motion_changed {
        windows_dock::refresh(app);
    }
    publish(app);
    refresh_tray(app);
    Ok(snapshot(app))
}

#[cfg(windows)]
fn remember_taskbar(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let mut settings = snapshot(app).settings;
    if settings.taskbar.enabled != enabled {
        settings.taskbar.enabled = enabled;
        apply_settings(app, settings)?;
    }
    Ok(())
}
fn require_desktop_ready(app: &AppHandle) -> Result<(), String> {
    if !app
        .try_state::<Host>()
        .is_some_and(|h| h.setup_ready.load(Ordering::SeqCst))
    {
        return Err("BUZU_STARTING".into());
    }
    Ok(())
}

#[tauri::command]
fn desktop_ready(window: WebviewWindow) -> Result<Snapshot, String> {
    settings_window(&window)?;
    require_desktop_ready(window.app_handle())?;
    Ok(snapshot(window.app_handle()))
}
/// Read-only Phase 0 evidence from the actual native window, not a DOM guess.
#[tauri::command]
fn desktop_diagnostics(window: WebviewWindow) -> Result<Value, String> {
    settings_window(&window)?;
    let window = window
        .app_handle()
        .get_webview_window("companion")
        .ok_or("Companion window missing")?;
    let query = || -> tauri::Result<Value> {
        #[cfg(windows)]
        let reserved = host(window.app_handle())
            .appbar
            .lock()
            .unwrap()
            .rect
            .is_some();
        #[cfg(not(windows))]
        let reserved = false;
        Ok(json!({
            "state":snapshot(window.app_handle()),
            "foregroundObserverRegistered":host(window.app_handle()).observer_active.load(Ordering::SeqCst),
            "workspaceReserved":reserved,
            "processId":std::process::id(),
            "position":window.outer_position()?,
            "size":window.outer_size()?,
            "scaleFactor":window.scale_factor()?,
            "topmost":window.is_always_on_top()?,
            "visible":window.is_visible()?,
            "focused":window.is_focused()?,
            "monitors":window.available_monitors()?
        }))
    };
    query().map_err(|error| error.to_string())
}
#[tauri::command]
fn desktop_show(window: WebviewWindow, entrance: Option<bool>) -> Result<bool, String> {
    settings_window(&window)?;
    let app = window.app_handle();
    let s = snapshot(app);
    let prepared = window.label() == "companion"
        && host(app).entrance.begin(
            entrance.unwrap_or(false)
                && !s.expanded
                && !s.paused
                && !s.suspended
                && !s.peeked
                && !s.settings.companion.privacy
                && !s.settings.companion.reduced_motion,
        );
    if let Err(error) = show(app) {
        host(app).entrance.finish();
        let _ = place(app);
        wake::sync(app);
        return Err(error);
    }
    if prepared {
        // One bounded failsafe if the WebView dies before returning its envelope.
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(9));
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(state) = handle.try_state::<Host>() {
                    if state.entrance.finish() {
                        let anchor = handle
                            .get_webview_window("companion")
                            .and_then(|w| w.outer_position().ok());
                        let _ = place_at(&handle, anchor);
                        // The opening held the wake word back ("Starting up").
                        wake::sync(&handle);
                    }
                }
            });
        });
    }
    Ok(prepared)
}
#[tauri::command]
fn desktop_entrance_done(window: WebviewWindow) -> Result<(), String> {
    companion_only(&window)?;
    if host(window.app_handle()).entrance.finish() {
        // The opening held the wake word back ("Starting up"); nothing else
        // re-checks it, so listening would stay off until another change.
        wake::sync(window.app_handle());
        place_at(window.app_handle(), window.outer_position().ok())?;
    }
    Ok(())
}
#[tauri::command]
fn desktop_menu(window: WebviewWindow) -> Result<(), String> {
    shell_window(&window)?;
    if host(window.app_handle()).entrance.active() {
        return Ok(());
    }
    window
        .popup_menu(&controls(window.app_handle()).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn desktop_drag(window: WebviewWindow) -> Result<(), String> {
    companion_only(&window)?;
    if snapshot(window.app_handle()).settings.desktop.reserve_top {
        return Err(
            "Detach Buzu or turn off workspace reservation before moving the island".into(),
        );
    }
    window.start_dragging().map_err(|e| e.to_string())
}
#[tauri::command]
fn desktop_mode(window: WebviewWindow, mode: String) -> Result<(), String> {
    settings_window(&window)?;
    if !["island", "floating"].contains(&mode.as_str()) {
        return Err("Unknown companion mode".into());
    }
    let app = window.app_handle();
    let s = snapshot(app);
    let overridden = host(app)
        .desktop
        .lock()
        .unwrap()
        .override_layout
        .as_ref()
        .is_some_and(|p| !p.app.is_empty());
    if s.desktop.profile.is_some() || s.desktop.manual_override && overridden {
        host(app)
            .desktop
            .lock()
            .unwrap()
            .override_view(&s.desktop, &mode);
    } else {
        let mut settings = s.settings.clone();
        settings.desktop.mode = mode;
        apply_settings(app, settings)?;
    }
    {
        let native = host(app);
        let mut state = native.snapshot.lock().unwrap();
        state.expanded = false;
        state.peeked = false;
        state.panel_revision = state.panel_revision.wrapping_add(1);
    }
    host(app).surface_expanded.store(false, Ordering::SeqCst);
    place(app)?;
    publish(app);
    Ok(())
}
#[tauri::command]
fn desktop_pickup(window: WebviewWindow) -> Result<(), String> {
    companion_only(&window)?;
    if host(window.app_handle()).entrance.active() {
        return Ok(());
    }
    let app = window.app_handle();
    let before = snapshot(app);
    if before.desktop.mode != "floating" {
        desktop_mode(window.clone(), "floating".into())?;
        #[cfg(windows)]
        unsafe {
            let mut p = windows_sys::Win32::Foundation::POINT::default();
            if windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) != 0 {
                let scale = window.scale_factor().map_err(|e| e.to_string())?;
                let layout = snapshot(app).desktop;
                let x = p.x - ((48. + layout.width as f64 * 0.5) * scale) as i32;
                let y = p.y
                    - ((28. + layout.width as f64 * if layout.head_only { 0.55 } else { 0.33 })
                        * scale) as i32;
                window
                    .set_position(PhysicalPosition::new(x, y))
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    let current = snapshot(app).desktop;
    let has_override = host(app).desktop.lock().unwrap().override_layout.is_some();
    if current.profile.is_some() || current.placement == "smart" || has_override {
        host(app)
            .desktop
            .lock()
            .unwrap()
            .override_view(&current, "floating");
    }
    host(app).desktop.lock().unwrap().dragging = true;
    refresh_cursor(app);
    let result = window.start_dragging().map_err(|e| e.to_string());
    if result.is_err() {
        native_drag_ended(app);
    }
    // start_dragging enqueues an OS move: IPC completion is not gesture end.
    // WM_EXITSIZEMOVE owns release, cancellation and drop-to-dock.
    result
}
pub(crate) fn native_drag_ended(app: &AppHandle) {
    let owned = {
        let native = host(app);
        let mut r = native.desktop.lock().unwrap();
        std::mem::take(&mut r.dragging)
    };
    #[cfg(windows)]
    let escaped =
        unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x1B) } < 0;
    #[cfg(not(windows))]
    let escaped = false;
    if owned {
        let _ = app.emit_to(
            "companion",
            "desktop-drag-ended",
            json!({"cancelled":escaped}),
        );
        #[cfg(windows)]
        if !escaped {
            if let Some(w) = app.get_webview_window("companion") {
                let mut p = windows_sys::Win32::Foundation::POINT::default();
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
                }
                if island_anchor::drop_hits(app, p.x, p.y, w.scale_factor().unwrap_or(1.)) {
                    if let Err(e) = desktop_mode(w, "island".into()) {
                        report(app, e);
                    }
                    refresh_cursor(app);
                    return;
                }
            }
        }
    }
    remember_position(app);
    refresh_cursor(app);
}

#[tauri::command]
fn desktop_resize(window: WebviewWindow, width: u32) -> Result<(), String> {
    settings_window(&window)?;
    let app = window.app_handle();
    let s = snapshot(app);
    let width = width.clamp(80, 280);
    if s.desktop.mode == "floating"
        && (s.desktop.profile.is_some()
            || host(app).desktop.lock().unwrap().override_layout.is_some())
    {
        let native = host(app);
        let mut r = native.desktop.lock().unwrap();
        let mut view = s.desktop.clone();
        view.width = width;
        r.override_view(&view, "floating");
        drop(r);
        invalidate_surface(app);
        place(app)?;
        publish(app);
        Ok(())
    } else {
        let mut settings = s.settings;
        settings.desktop.floating_size = width;
        apply_settings(app, settings).map(|_| ())
    }
}
#[tauri::command]
fn desktop_display(window: WebviewWindow, head_only: bool) -> Result<(), String> {
    settings_window(&window)?;
    let app = window.app_handle();
    let s = snapshot(app);
    let overridden = host(app).desktop.lock().unwrap().override_layout.is_some();
    if s.desktop.profile.is_some() || overridden {
        let native = host(app);
        let mut r = native.desktop.lock().unwrap();
        r.override_view(&s.desktop, &s.desktop.mode);
        if let Some(v) = r.override_layout.as_mut() {
            v.head_only = head_only;
        }
    } else {
        let mut settings = s.settings;
        settings.head_only = head_only;
        apply_settings(app, settings)?;
    }
    invalidate_surface(app);
    place(app)?;
    publish(app);
    Ok(())
}
#[tauri::command]
fn desktop_use_global(window: WebviewWindow) -> Result<(), String> {
    settings_window(&window)?;
    let app = window.app_handle();
    {
        let native = host(app);
        let mut r = native.desktop.lock().unwrap();
        r.manual_override = false;
        r.override_layout = None;
        r.fullscreen_override = false;
    }
    invalidate_surface(app);
    place(app)?;
    publish(app);
    Ok(())
}
#[tauri::command]
fn desktop_manual_global(window: WebviewWindow) -> Result<(), String> {
    settings_window(&window)?;
    let app = window.app_handle();
    host(app).desktop.lock().unwrap().manual();
    invalidate_surface(app);
    place(app)?;
    publish(app);
    Ok(())
}

#[tauri::command]
fn desktop_panel(window: WebviewWindow, expanded: bool, focus: bool) -> Result<(), String> {
    shell_window(&window)?;
    set_panel(window.app_handle(), expanded, focus)
}
/// Called only when a CSS shell transition settles. A stale close cannot shrink
/// a newly reopened panel. No character clock or per-frame native resize.
#[tauri::command]
fn desktop_settle(window: WebviewWindow, expanded: bool, revision: u32) -> Result<(), String> {
    shell_window(&window)?;
    let app = window.app_handle();
    if host(app).entrance.active() {
        return Ok(());
    }
    let state = snapshot(app);
    if state.expanded != expanded || state.panel_revision != revision {
        return Ok(());
    }
    if host(app).surface_expanded.swap(expanded, Ordering::SeqCst) == expanded {
        return Ok(());
    }
    place(app)
}
#[tauri::command]
fn desktop_surface(
    window: WebviewWindow,
    width: f64,
    height: f64,
    radius: f64,
    revision: u32,
    glow: Option<bool>,
) -> Result<(), String> {
    shell_window(&window)?;
    let detached = window.label() == "island";
    // The entrance only reserves the companion window. A visible detached
    // Island must still publish its final media bounds while Buzu is arriving.
    if !detached && host(window.app_handle()).entrance.active() {
        return Ok(());
    }
    let state = snapshot(window.app_handle());
    if detached && state.desktop.mode != "floating" {
        return Ok(());
    }
    if revision != state.panel_revision {
        return Ok(());
    }
    if !width.is_finite()
        || !height.is_finite()
        || !radius.is_finite()
        || !(1.0..=800.0).contains(&width)
        || !(1.0..=800.0).contains(&height)
    {
        return Err("Invalid island surface".into());
    }
    // The soft glow for unseen notifications only exists on the compact island.
    let glow_room = if glow == Some(true) && !state.expanded && !state.peeked {
        placement::GLOW_ROOM
    } else {
        0.
    };
    #[cfg(windows)]
    if state.peeked && (window.label() == "island" || state.desktop.mode != "floating") {
        windows_lifecycle::notch_region(&window, &state.settings.companion.peek_edge)?;
    } else {
        windows_lifecycle::surface_region(
            &window,
            width,
            height,
            radius.clamp(0.0, 60.0),
            glow_room,
        )?;
    }
    if state.expanded && !state.peeked && (detached || state.desktop.mode == "island") {
        host(window.app_handle())
            .expanded_surface_height
            .lock()
            .unwrap()[usize::from(detached)] =
            height.clamp(placement::PANEL_MIN_HEIGHT, placement::PANEL_HEIGHT);
    }
    if !state.expanded
        && !state.peeked
        && state.visible
        && (detached || state.desktop.mode == "island")
        && height <= placement::COMPACT_HEIGHT
    {
        let surface = placement::CompactSurface {
            width,
            height,
            radius: radius.clamp(0.0, 60.0),
            glow: glow_room,
        };
        let app = window.app_handle();
        let origin = window.outer_position().map_err(|e| e.to_string())?;
        let size = window.inner_size().map_err(|e| e.to_string())?;
        let scale = window.scale_factor().map_err(|e| e.to_string())?;
        let bounds = surface.bounds((origin.x, origin.y), (size.width, size.height), scale);
        host(app).compact_surface.lock().unwrap()[usize::from(detached)] = Some(surface);
        if detached {
            *host(app).dock_target.lock().unwrap() = Some(bounds);
        }
        host(app).desktop.lock().unwrap().home = bounds;
    }
    Ok(())
}
#[tauri::command]
fn desktop_settings(window: WebviewWindow, settings: Settings) -> Result<Snapshot, String> {
    companion_only(&window)?;
    apply_settings(window.app_handle(), settings.validated())
}
#[tauri::command]
fn desktop_monitors(window: WebviewWindow) -> Result<Value, String> {
    settings_window(&window)?;
    Ok(json!(window.available_monitors().map_err(|e|e.to_string())?.iter().map(|m|json!({"id":monitor_id(m),"label":format!("{} · {}×{} · {}%",monitor_id(m),m.size().width,m.size().height,(m.scale_factor()*100.0).round())})).collect::<Vec<_>>()))
}

#[tauri::command]
async fn desktop_taskbar_preview(
    window: WebviewWindow,
    controls: Option<bool>,
) -> Result<(), String> {
    settings_window(&window)?;
    require_desktop_ready(window.app_handle())?;
    #[cfg(windows)]
    return windows_dock::open(window.app_handle().clone(), controls.unwrap_or_default()).await;
    #[cfg(not(windows))]
    {
        let _ = controls;
        Err("The taskbar preview is available on Windows".into())
    }
}

#[tauri::command]
async fn desktop_taskbar_replacement(
    window: WebviewWindow,
    enabled: Option<bool>,
    close_dock: Option<bool>,
) -> Result<bool, String> {
    require_desktop_ready(window.app_handle())?;
    #[cfg(windows)]
    let dock = windows_dock::is_surface(&window);
    #[cfg(not(windows))]
    let dock = false;
    if !dock || enabled.is_some() {
        settings_window(&window)?;
    }
    #[cfg(windows)]
    {
        let app = window.app_handle();
        if let Some(enabled) = enabled {
            let active = windows_dock::replace(app.clone(), enabled, true).await?;
            if !enabled && close_dock == Some(true) {
                windows_dock::close(&window).await?;
            }
            return Ok(active);
        }
        Ok(windows_dock::replacement_active(app))
    }
    #[cfg(not(windows))]
    {
        let _ = close_dock;
        Err("The Buzu taskbar is available on Windows".into())
    }
}

#[tauri::command]
fn desktop_startup(window: WebviewWindow, enabled: Option<bool>) -> Result<Value, String> {
    if window.label() != "dashboard" {
        return Err("Open Buzu Settings to change Windows startup.".into());
    }
    #[cfg(windows)]
    return windows_startup::configure(enabled)
        .and_then(|status| serde_json::to_value(status).map_err(|error| error.to_string()));
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Err("This setting is available on Windows.".into())
    }
}

fn main() {
    #[cfg(windows)]
    match std::env::args().nth(1).as_deref() {
        Some(taskbar_trial::FLAG) => std::process::exit(taskbar_trial::run()),
        Some(taskbar_trial::RESTORE_FLAG) => std::process::exit(taskbar_trial::recover_pending()),
        _ => {}
    }
    if std::env::args().any(|arg| arg == speech::worker::FLAG) {
        std::process::exit(speech::worker::main());
    }
    if std::env::args().any(|arg| arg == wake::worker::FLAG) {
        std::process::exit(wake::worker::main());
    }
    if std::env::args().any(|arg| arg == dictation::CHECK_FLAG) {
        std::process::exit(dictation::check_main());
    }
    if std::env::args().any(|arg| arg == chat::ROUTE_CHECK_FLAG) {
        std::process::exit(chat::route_check());
    }
    if std::env::args().any(|arg| arg == tts::worker::FLAG) {
        std::process::exit(tts::worker::main());
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            // `buzu-desktop.exe --buzu-quit` closes the running copy cleanly
            // (taskbar restored, workers stopped), e.g. before a test rebuild.
            if args.iter().any(|arg| arg == QUIT_FLAG) {
                app.exit(0);
                return;
            }
            if let Err(error) = show(app) {
                report(app, error);
            }
        }))
        .invoke_handler(tauri::generate_handler![
            speech::speech_settings,
            speech::speech_configure,
            speech::speech_devices,
            speech::speech_state,
            speech::speech_start,
            speech::speech_stop,
            speech::speech_take_hotkey,
            speech::speech_cancel,
            speech::speech_delete,
            speech::download::speech_download,
            speech::download::speech_download_cancel,
            wake::wake_settings,
            wake::wake_state,
            wake::wake_configure,
            wake::wake_retry,
            wake::wake_voice,
            tts::tts_settings,
            tts::tts_configure,
            tts::tts_retry,
            tts::tts_preview,
            tts::tts_stop,
            tts::tts_finished,
            wake::wake_test,
            assistant::assistant_confirm,
            assistant::assistant_cancel,
            assistant::assistant_undo,
            assistant::vision::assistant_snip_result,
            chat::chat_settings,
            chat::chat_configure,
            chat::chat_list,
            chat::chat_read,
            chat::chat_delete,
            chat::chat_rename,
            chat::chat_keep,
            chat::chat_quick_log,
            chat::chat_quick_clear,
            chat::chat_send,
            chat::chat_cancel,
            chat::chat_prepare_local,
            chat::chat_probe,
            context::context_inbox,
            context::context_settings,
            profile::profile_get,
            profile::profile_save,
            memory::memory_state,
            mcp_client::mcp_state,
            mcp_client::mcp_set_on,
            mcp_client::mcp_save_server,
            mcp_client::mcp_configure_server,
            mcp_client::mcp_tool_policy,
            mcp_client::mcp_remove_server,
            mcp_client::mcp_discover,
            mcp_client::mcp_clear_log,
            mcp_client::mcp_answer,
            memory::memory_enable,
            memory::memory_save,
            memory::memory_delete,
            profile::profile_forget,
            profile::profile_greeting,
            widgets::widgets_state,
            widgets::widgets_geocode,
            widgets::widgets_set_location,
            widgets::widgets_weather,
            widgets::widgets_system,
            widgets::widgets_set_countdown,
            pomodoro::pomodoro_state,
            notify_watch::notify_state,
            clipboard::clipboard_state,
            explain_key::explain_shortcut_state,
            checkin::checkin_state,
            checkin::checkin_configure,
            checkin::checkin_now,
            checkin::checkin_clear_log,
            chat::chat_open_link,
            explain_key::explain_shortcut_configure,
            clipboard::clipboard_configure,
            clipboard::clipboard_use,
            clipboard::clipboard_delete,
            clipboard::clipboard_clear,
            clipboard::clipboard_pause,
            clipboard::clipboard_open,
            notify_watch::notify_configure,
            notify_watch::notify_request_access,
            notify_watch::notify_open_settings,
            pomodoro::pomodoro_control,
            pomodoro::pomodoro_settings,
            widgets::widgets_finish_countdown,
            user_files::settings_backup_save,
            user_files::settings_backup_open,
            problem_report::problem_report_preview,
            problem_report::problem_report_save,
            problem_report::problem_report_reveal,
            updates::updates_status,
            updates::updates_check,
            updates::updates_install,
            updates::updates_cancel,
            updates::updates_open_release,
            context::context_change,
            context::context_clock_preview,
            media::media_state,
            media::media_cinema,
            media::media_levels,
            media::media_transport,
            #[cfg(windows)]
            media::dock_media_state,
            #[cfg(windows)]
            media::dock_media_toggle,
            context::context_discover,
            context::context_check_now,
            actions::actions_state,
            actions::actions_save,
            actions::actions_delete,
            actions::actions_discover_tools,
            actions::actions_control,
            actions::actions_routines,
            actions::actions_quick,
            computer::computer_state,
            computer::computer_admin_powershell,
            computer::computer_direct_app_launch,
            computer::computer_registered_app_launch,
            computer::computer_desktop_actions,
            computer::computer_pick,
            computer::computer_allow,
            computer::computer_revoke,
            computer::computer_save_session,
            computer::computer_delete_session,
            chat::lifecycle::chat_policy,
            chat::lifecycle::chat_policy_preview,
            chat::lifecycle::chat_policy_set,
            chat::models::model_status,
            chat::models::model_download,
            chat::models::model_use,
            chat::install::model_runtime_install,
            desktop_ready,
            desktop_diagnostics,
            desktop_show,
            desktop_entrance_done,
            desktop_menu,
            desktop_drag,
            desktop_pickup,
            desktop_display,
            desktop_resize,
            desktop_mode,
            desktop_use_global,
            desktop_manual_global,
            desktop_panel,
            desktop_settle,
            desktop_surface,
            desktop_settings,
            desktop_monitors,
            desktop_patch,
            activity::activity_report,
            activity::activity_refresh_schedule,
            activity::activity_edit,
            #[cfg(windows)]
            activity::activity_apps,
            #[cfg(windows)]
            activity::activity_open,
            activity::activity_advice,
            activity::activity_claim,
            activity::activity_focus,
            desktop_dashboard,
            desktop_peek,
            desktop_visibility,
            desktop_move_game_overlay,
            desktop_audition,
            desktop_dashboard_close,
            desktop_taskbar_preview,
            desktop_taskbar_replacement,
            desktop_startup,
            #[cfg(windows)]
            windows_dock::dock_windows,
            #[cfg(windows)]
            windows_dock::dock_icons,
            #[cfg(windows)]
            dock_recent::dock_recent_files,
            #[cfg(windows)]
            windows_dock::dock_focus,
            #[cfg(windows)]
            windows_dock::dock_close_windows,
            #[cfg(windows)]
            windows_dock::dock_thumbnails,
            #[cfg(windows)]
            windows_dock::dock_peek,
            #[cfg(windows)]
            windows_dock::dock_raise_for_drop,
            #[cfg(windows)]
            windows_dock::dock_apps,
            #[cfg(windows)]
            windows_dock::dock_windows_pins,
            windows_dock::dock_open_suggested_site,
            #[cfg(windows)]
            windows_dock::dock_launch,
            #[cfg(windows)]
            windows_dock::dock_open_drop,
            windows_dock::dock_file_offer,
            #[cfg(windows)]
            dock_system::dock_system_status,
            #[cfg(windows)]
            dock_system::dock_system_flyout,
            #[cfg(windows)]
            dock_system::dock_audio,
            #[cfg(windows)]
            dock_system::dock_audio_adjust,
            #[cfg(windows)]
            windows_dock::dock_volume_feedback,
            #[cfg(windows)]
            dock_system::dock_audio_outputs,
            #[cfg(windows)]
            dock_system::dock_audio_mixer,
            #[cfg(windows)]
            dock_tray::dock_tray,
            #[cfg(windows)]
            dock_wifi::dock_wifi,
            #[cfg(windows)]
            windows_dock::dock_sound_details,
            #[cfg(windows)]
            windows_dock::dock_reveal,
            #[cfg(windows)]
            windows_dock::dock_panel,
            #[cfg(windows)]
            windows_dock::dock_side_regions,
            #[cfg(windows)]
            windows_dock::dock_rail_apps,
            #[cfg(windows)]
            windows_dock::dock_reserve,
            #[cfg(windows)]
            windows_dock::dock_quick_preference,
            #[cfg(windows)]
            windows_dock::dock_open_settings,
            #[cfg(windows)]
            windows_dock::dock_trial,
            windows_dock::dock_restore_taskbar,
            #[cfg(windows)]
            windows_dock::dock_close,
        ])
        .setup(|app| {
            if std::env::args().any(|arg| arg == QUIT_FLAG) {
                // Nothing was running to close.
                std::process::exit(0);
            }
            if let Ok(dir) = app.path().app_local_data_dir() {
                problem_report::init(dir.join("logs"));
            }
            problem_report::watch_main_thread(app.handle().clone());
            #[cfg(windows)]
            {
                app.manage(windows_dock::State::default());
                tauri::async_runtime::spawn_blocking(taskbar_trial::recover_if_orphaned);
                tauri::async_runtime::spawn_blocking(windows_startup::repair);
            }
            // A first launch has no settings file yet. Only then do the
            // assistant and computer-tools files start from the fresh defaults;
            // an existing install missing them keeps the old, off defaults.
            FRESH_INSTALL.store(
                !app.path()
                    .app_config_dir()?
                    .join("desktop-phase0.json")
                    .exists(),
                Ordering::SeqCst,
            );
            // Light services first: the windows may already ask for their state.
            app.manage(wake::Service::new(app.path().app_config_dir()?));
            app.manage(tts::Service::new(app.path().app_config_dir()?));
            tts::start(app.handle());
            wake::prepare_model_on_launch(app.handle());
            app.manage(speech::Service::new(
                app.path().app_config_dir()?.join("speech"),
            )?);
            app.manage(assistant::Service::default());
            app.manage(pomodoro::Service::new(app.path().app_config_dir()?));
            app.manage(notify_watch::Service::new(app.path().app_config_dir()?));
            app.manage(clipboard::Service::new(
                app.path().app_config_dir()?,
                app.path().app_local_data_dir()?,
            ));
            app.manage(explain_key::Service::new(app.path().app_config_dir()?));
            app.manage(checkin::Service::new(app.path().app_config_dir()?));
            app.manage(chat::ChatService::new(
                app.path().app_config_dir()?.join("chat"),
            )?);
            app.manage(context::Service::new(
                app.path().app_config_dir()?.join("context"),
            )?);
            app.manage(profile::Service::new(
                app.path().app_config_dir()?.join("profile.json"),
            ));
            app.manage(memory::Service::new(app.path().app_config_dir()?));
            app.manage(mcp_client::Service::new(app.path().app_config_dir()?));
            memory::migrate(app.handle());
            app.manage(updates::Service::new(
                app.path().app_config_dir()?.join("updates.json"),
            ));
            app.manage(widgets::Service::new(
                app.path().app_config_dir()?.join("widgets.json"),
            )?);
            app.manage(actions::Service::new(
                app.path().app_config_dir()?.join("actions.json"),
            ));
            app.manage(computer::Service::new(
                app.path().app_config_dir()?.join("computer.json"),
            ));
            app.manage(media::Service::default());
            app.manage(activity::Service::new(
                app.path().app_config_dir()?.join("activity.json"),
            ));
            let path = app.path().app_config_dir()?.join("desktop-phase0.json");
            let settings = fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Settings>(&bytes).ok())
                .unwrap_or_default()
                .validated();
            app.manage(Host {
                settings_path: path,
                snapshot: Mutex::new(Snapshot {
                    settings,
                    paused: false,
                    visible: false,
                    suspended: false,
                    expanded: false,
                    panel_revision: 0,
                    shortcut_available: false,
                    settings_revision: 0,
                    peeked: false,
                    on_battery: on_battery(),
                    battery_percent: battery_percent(),
                    desktop: Default::default(),
                    runtime_revision: 0,
                }),
                placing: AtomicBool::new(false),
                surface_expanded: AtomicBool::new(false),
                entrance: Default::default(),
                shortcut_id: AtomicU32::new(0),
                dashboard_opening: AtomicBool::new(false),
                desktop: Mutex::new(Default::default()),
                observer_active: AtomicBool::new(false),
                runtime_revision: AtomicU64::new(0),
                dock_target: Mutex::new(None),
                compact_surface: Mutex::new([None; 2]),
                expanded_surface_height: Mutex::new([placement::PANEL_BASE_HEIGHT; 2]),
                setup_ready: AtomicBool::new(false),
                #[cfg(windows)]
                appbar: Mutex::new(Default::default()),
                #[cfg(windows)]
                game: Default::default(),
                #[cfg(windows)]
                hidden_for_game: AtomicBool::new(false),
            });
            chat::start_lifecycle(app.handle().clone());
            let window = app
                .get_webview_window("companion")
                .ok_or("Companion window missing")?;
            #[cfg(windows)]
            windows_lifecycle::install(&window)?;
            #[cfg(windows)]
            activity::start(app.handle().clone());
            #[cfg(windows)]
            windows_lifecycle::install_anchor(
                &app.get_webview_window("island")
                    .ok_or("Island shell missing")?,
                &window,
            )?;
            let chord = snapshot(app.handle()).settings.island.shortcut;
            if let Err(error) = register_shortcut(app.handle(), &chord) {
                problem_report::warn("shortcut", &error);
            }
            speech::register(app.handle());
            place(app.handle()).map_err(std::io::Error::other)?;
            let tray = TrayIconBuilder::with_id("buzu")
                .tooltip("Buzu · Dynamic Island — right-click for controls")
                .icon(
                    app.default_window_icon()
                        .ok_or("Buzu icon missing")?
                        .clone(),
                )
                .menu(&controls(app.handle())?)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        if let Err(error) = show(tray.app_handle()) {
                            report(tray.app_handle(), error);
                        }
                    }
                })
                .build(app)?;
            let _ = tray;
            host(app.handle()).setup_ready.store(true, Ordering::SeqCst);
            #[cfg(windows)]
            windows_dock::restore_saved(app.handle());
            context::sync_lifecycle(app.handle(), &snapshot(app.handle()));
            media::sync_lifecycle(app.handle(), &snapshot(app.handle()));
            context::start(app.handle().clone());
            pomodoro::start(app.handle().clone());
            checkin::start(app.handle().clone());
            notify_watch::sync(app.handle());
            clipboard::sync(app.handle());
            explain_key::sync(app.handle());
            updates::sync(
                app.handle(),
                snapshot(app.handle()).settings.companion.auto_update,
            );
            updates::start(app.handle().clone());
            computer::start_catalog(app.handle().clone());
            wake::sync(app.handle());
            Ok(())
        })
        .on_menu_event(|app, event| menu_action(app, event.id().as_ref()))
        .on_window_event(|window, event| {
            if window.label() == "dashboard" && matches!(event, tauri::WindowEvent::Destroyed) {
                if let Some(chat) = window.app_handle().try_state::<chat::ChatService>() {
                    chat.cancel_owner("dashboard");
                }
            }
            if window.label() != "companion" {
                return;
            }
            if !window
                .app_handle()
                .try_state::<Host>()
                .is_some_and(|h| h.setup_ready.load(Ordering::SeqCst))
            {
                return;
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Err(error) = hide(window.app_handle()) {
                    report(window.app_handle(), error);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Buzu desktop failed to start")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                shutdown_owned(app);
                clipboard::shutdown(app);
                problem_report::clean_exit();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_expression_menu_includes_all_unique_studio_ids() {
        let entries = expression_catalog();
        let ids = entries
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(entries.len(), 27);
        assert_eq!(ids.len(), entries.len());
        assert!(ids.contains("grin"));
        assert!(ids.contains("sneeze") && ids.contains("kiss") && ids.contains("whistle"));
    }
    #[test]
    fn repairs_untrusted_persisted_preferences() {
        let value = Settings {
            width: 9999,
            fps: json!(240),
            outfit: "not-an-outfit".into(),
            dashboard_theme: "unknown".into(),
            ..Default::default()
        }
        .validated();
        assert_eq!(value.width, 220);
        assert_eq!(value.fps, json!(30));
        assert_eq!(value.outfit, "explorer");
        assert_eq!(value.dashboard_theme, "glass");
    }
    #[test]
    fn keeps_supported_preferences() {
        let value = Settings {
            width: 160,
            fps: json!("unlimited"),
            outfit: "ninja".into(),
            monitor: Some("DISPLAY2".into()),
            dashboard_theme: "paper".into(),
            ..Default::default()
        }
        .validated();
        assert_eq!(value.width, 160);
        assert_eq!(value.fps, json!("unlimited"));
        assert_eq!(value.monitor.as_deref(), Some("DISPLAY2"));
        assert_eq!(value.dashboard_theme, "paper");
        assert_eq!(value.island.theme, "glass");
    }
}
