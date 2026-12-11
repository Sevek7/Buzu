//! Local, deterministic Phase 2 policy. No OS reads, voice ownership or timers.
use crate::placement::Area;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Zone {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
impl Default for Zone {
    fn default() -> Self {
        Self {
            x: 0.,
            y: 0.,
            width: 0.2,
            height: 0.15,
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct AppProfile {
    pub app: String,
    pub mode: String,
    pub placement: String,
    pub width: u32,
    pub head_only: bool,
    pub x: f64,
    pub y: f64,
    pub game_mode: bool,
}
impl Default for AppProfile {
    fn default() -> Self {
        Self {
            app: String::new(),
            mode: "island".into(),
            placement: "free".into(),
            width: 220,
            head_only: true,
            x: 0.5,
            y: 0.,
            game_mode: false,
        }
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct DesktopPreferences {
    pub mode: String,
    pub placement: String,
    pub x: f64,
    pub y: f64,
    pub floating_size: u32,
    pub quick_pass: bool,
    pub fullscreen_peek: bool,
    pub auto_game_mode: bool,
    /// Extra games (program names such as `game.exe`) that turn on game mode
    /// when they fill a screen, besides Steam and games Windows recognizes.
    pub game_apps: Vec<String>,
    pub game_performance: bool,
    pub game_metrics: GameMetrics,
    pub game_overlay_position: Option<OverlayPosition>,
    pub profiles_enabled: bool,
    pub profiles: Vec<AppProfile>,
    pub zones: Vec<Zone>,
    pub reserve_top: bool,
    pub accessories: BTreeMap<String, String>,
}
impl Default for DesktopPreferences {
    fn default() -> Self {
        Self {
            mode: "island".into(),
            placement: "free".into(),
            x: 0.8,
            y: 0.5,
            floating_size: 110,
            quick_pass: true,
            fullscreen_peek: true,
            auto_game_mode: true,
            game_apps: Vec::new(),
            game_performance: false,
            game_metrics: GameMetrics::default(),
            game_overlay_position: None,
            profiles_enabled: false,
            profiles: Vec::new(),
            zones: Vec::new(),
            reserve_top: false,
            accessories: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct GameMetrics {
    pub fps: bool,
    pub cpu: bool,
    pub gpu: bool,
    pub ram: bool,
    pub cpu_temp: bool,
    pub gpu_temp: bool,
}
impl Default for GameMetrics {
    fn default() -> Self {
        Self {
            fps: true,
            cpu: true,
            gpu: true,
            ram: true,
            cpu_temp: true,
            gpu_temp: true,
        }
    }
}
impl GameMetrics {
    pub fn enabled(self) -> [bool; 6] {
        [
            self.fps,
            self.cpu,
            self.gpu,
            self.ram,
            self.cpu_temp,
            self.gpu_temp,
        ]
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct OverlayPosition {
    pub x: f64,
    pub y: f64,
}
fn unit(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0., 1.)
    } else {
        0.5
    }
}
pub fn app_id(value: &str) -> Option<String> {
    let v = value.trim().to_lowercase();
    (v.len() <= 96
        && v.ends_with(".exe")
        && v.len() > 4
        && !v
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c)))
    .then_some(v)
}
fn mode(v: &str) -> String {
    if v == "floating" {
        "floating"
    } else {
        "island"
    }
    .into()
}
fn placement(v: &str) -> String {
    if v == "smart" { "smart" } else { "free" }.into()
}
impl DesktopPreferences {
    pub fn validated(mut self) -> Self {
        self.mode = mode(&self.mode);
        self.placement = placement(&self.placement);
        self.x = unit(self.x);
        self.y = unit(self.y);
        self.floating_size = self.floating_size.clamp(80, 280);
        let mut seen = Vec::new();
        self.profiles.retain_mut(|p| {
            let Some(id) = app_id(&p.app) else {
                return false;
            };
            if seen.contains(&id) || seen.len() >= 16 {
                return false;
            }
            seen.push(id.clone());
            p.app = id;
            p.mode = mode(&p.mode);
            p.placement = placement(&p.placement);
            p.width = p.width.clamp(80, 280);
            p.x = unit(p.x);
            p.y = unit(p.y);
            true
        });
        let mut games = Vec::new();
        for app in &self.game_apps {
            if let Some(id) = app_id(app) {
                if !games.contains(&id) && games.len() < 50 {
                    games.push(id);
                }
            }
        }
        self.game_apps = games;
        self.zones.truncate(8);
        if let Some(position) = self.game_overlay_position.as_mut() {
            position.x = unit(position.x);
            position.y = unit(position.y);
        }
        for z in &mut self.zones {
            z.x = unit(z.x).min(0.95);
            z.y = unit(z.y).min(0.95);
            z.width = unit(z.width).clamp(0.03, 1. - z.x);
            z.height = unit(z.height).clamp(0.03, 1. - z.y);
        }
        self.accessories.retain(|outfit, value| {
            crate::OUTFITS.contains(&outfit.as_str())
                && ["default", "none", "headphones", "glasses"].contains(&value.as_str())
                && (["bare", "cape", "casual", "sports", "scholar", "business"]
                    .contains(&outfit.as_str())
                    || value == "default")
        });
        self
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Copy)]
pub struct ChromeAddressBar {
    pub field: Rect,
    pub editing: bool,
}

impl Rect {
    pub fn covers(self, area: Area) -> bool {
        self.overlap(Self {
            x: area.x,
            y: area.y,
            w: area.width,
            h: area.height,
        }) == u64::from(area.width) * u64::from(area.height)
    }

    pub fn contains(self, x: i32, y: i32, pad: i32) -> bool {
        x >= self.x - pad
            && y >= self.y - pad
            && (x as i64) < self.x as i64 + self.w as i64 + pad as i64
            && (y as i64) < self.y as i64 + self.h as i64 + pad as i64
    }
    pub(crate) fn overlap(self, b: Self) -> u64 {
        let w = (self.x as i64 + self.w as i64).min(b.x as i64 + b.w as i64)
            - (self.x as i64).max(b.x as i64);
        let h = (self.y as i64 + self.h as i64).min(b.y as i64 + b.h as i64)
            - (self.y as i64).max(b.y as i64);
        w.max(0) as u64 * h.max(0) as u64
    }
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeView {
    pub mode: String,
    pub placement: String,
    pub width: u32,
    pub head_only: bool,
    pub x: f64,
    pub y: f64,
    pub profile: Option<String>,
    pub active_app: Option<String>,
    pub manual_override: bool,
    pub auto_peek: bool,
    pub reason: String,
    pub observing: bool,
    pub game_mode: bool,
    /// A game is running in front (Buzu may be in the tray or shown on request):
    /// his sounds, voice, bubbles, wake word and taskbar stay out of the way.
    pub gaming: bool,
}
impl Default for RuntimeView {
    fn default() -> Self {
        Self {
            mode: "island".into(),
            placement: "free".into(),
            width: 220,
            head_only: true,
            x: 0.8,
            y: 0.5,
            profile: None,
            active_app: None,
            manual_override: false,
            auto_peek: false,
            reason: "Your saved placement".into(),
            observing: false,
            game_mode: false,
            gaming: false,
        }
    }
}
#[derive(Clone, Default)]
pub struct Runtime {
    pub active_app: Option<String>,
    pub foreground: Option<Rect>,
    pub chrome_address_bar: Option<ChromeAddressBar>,
    pub fullscreen: bool,
    pub manual_override: bool,
    pub auto_peek: bool,
    pub yield_home: Option<Rect>,
    pub dragging: bool,
    pub home: Rect,
    pub last_pointer: Option<(i32, i32, u64)>,
    pub yield_after: u64,
    pub fullscreen_override: bool,
    pub override_layout: Option<AppProfile>,
    pub blocked: bool,
    pub island_location: Option<(f64, f64)>,
    pub context_pid: u32,
    pub smart_anchor: Option<(i32, i32)>,
}
impl Runtime {
    pub fn context_identity(
        &mut self,
        app: Option<String>,
        rect: Option<Rect>,
        fullscreen: bool,
        pid: u32,
    ) {
        if app.is_none() && self.context_pid != pid {
            self.manual_override = false;
            self.override_layout = None;
            self.fullscreen_override = false;
            self.auto_peek = false;
            self.yield_home = None;
        }
        self.context_pid = pid;
        self.context(app, rect, fullscreen);
    }
    pub fn view(
        &self,
        p: &DesktopPreferences,
        width: u32,
        head_only: bool,
        privacy: bool,
    ) -> RuntimeView {
        let profile = (!privacy && p.profiles_enabled && !self.manual_override)
            .then(|| {
                self.active_app
                    .as_ref()
                    .and_then(|id| p.profiles.iter().find(|v| &v.app == id))
            })
            .flatten();
        let source = if self.manual_override {
            self.override_layout.as_ref()
        } else {
            profile
        };
        let observing = !privacy
            && (p.profiles_enabled
                || p.auto_game_mode
                || p.placement == "smart"
                || p.reserve_top
                || p.profiles
                    .iter()
                    .any(|v| p.profiles_enabled && v.placement == "smart"));
        RuntimeView {
            mode: source.map_or_else(|| p.mode.clone(), |v| v.mode.clone()),
            placement: source.map_or_else(|| p.placement.clone(), |v| v.placement.clone()),
            width: source.map_or(
                if p.mode == "floating" {
                    p.floating_size
                } else {
                    width
                },
                |v| v.width,
            ),
            head_only: source.map_or(head_only, |v| v.head_only),
            x: source.map_or(p.x, |v| v.x),
            y: source.map_or(p.y, |v| v.y),
            profile: profile.map(|v| v.app.clone()),
            active_app: if privacy {
                None
            } else {
                self.active_app.clone()
            },
            manual_override: self.manual_override
                && (p.profiles_enabled || self.override_layout.is_some()),
            auto_peek: self.auto_peek,
            reason: if self.blocked {
                "No safe anchor fits: staying at the edge"
            } else if self.auto_peek {
                "Making room for your pointer"
            } else if profile.is_some() {
                "Per-app profile"
            } else if self.manual_override && (p.profiles_enabled || self.override_layout.is_some())
            {
                "Manual override for this app"
            } else {
                "Your saved placement"
            }
            .into(),
            observing,
            game_mode: false,
            gaming: false,
        }
    }
    pub fn context(&mut self, app: Option<String>, rect: Option<Rect>, fullscreen: bool) {
        if app != self.active_app {
            self.manual_override = false;
            self.override_layout = None;
            self.fullscreen_override = false;
            self.auto_peek = false;
            self.yield_home = None;
        }
        self.active_app = app;
        self.foreground = rect;
        self.fullscreen = fullscreen;
    }
    /// A quick pass yields; a slow hover remains available to the shell. A
    /// stationary pointer in the vacated area never triggers a polling loop.
    pub fn pointer(&mut self, x: i32, y: i32, now: u64, scale: f64, enabled: bool) -> bool {
        let previous = self.last_pointer.replace((x, y, now));
        if self.auto_peek {
            if self
                .yield_home
                .is_some_and(|r| !r.contains(x, y, (18. * scale) as i32))
                && now >= self.yield_after
            {
                self.auto_peek = false;
                self.yield_home = None;
                self.yield_after = now + 2200;
                return true;
            }
            return false;
        }
        if !enabled || self.dragging || now < self.yield_after {
            return false;
        }
        if let Some((px, py, t)) = previous {
            let dt = now.saturating_sub(t);
            if dt > 0 && dt < 180 && self.home.contains(x, y, 0) {
                let speed = ((x - px) as f64).hypot((y - py) as f64) * 1000. / dt as f64;
                let from_address_bar = self.chrome_address_bar.is_some_and(|bar| {
                    !bar.editing
                        && !self.home.contains(px, py, 0)
                        && bar.field.contains(px, py, 0)
                        && bar.field.contains(x, y, 0)
                        && bar.field.contains(
                            self.home.x + (self.home.w / 2) as i32,
                            self.home.y + (self.home.h / 2) as i32,
                            0,
                        )
                });
                if from_address_bar || speed > 900. * scale {
                    self.auto_peek = true;
                    self.yield_home = Some(self.home);
                    self.yield_after = now + 1200;
                    return true;
                }
            }
        }
        false
    }
    pub fn manual(&mut self) {
        self.manual_override = true;
        self.override_layout = None;
        self.fullscreen_override = true;
        self.auto_peek = false;
        self.yield_home = None;
        self.blocked = false;
    }
    pub fn override_view(&mut self, v: &RuntimeView, mode: &str) {
        let app = v
            .profile
            .clone()
            .or_else(|| self.override_layout.as_ref().map(|p| p.app.clone()))
            .unwrap_or_default();
        self.manual();
        self.override_layout = Some(AppProfile {
            app,
            mode: mode.into(),
            placement: "free".into(),
            width: v.width,
            head_only: v.head_only,
            x: v.x,
            y: v.y,
            game_mode: false,
        });
    }
}
pub fn floating_position(area: Area, size: (u32, u32), x: f64, y: f64) -> (i32, i32) {
    (
        area.x + (area.width.saturating_sub(size.0) as f64 * unit(x)).round() as i32,
        area.y + (area.height.saturating_sub(size.1) as f64 * unit(y)).round() as i32,
    )
}
pub fn chrome_position(
    area: Area,
    screen_center_x: i32,
    backing: (u32, u32),
    visible_width: u32,
    bar: ChromeAddressBar,
    zones: &[Zone],
) -> Option<(i32, i32)> {
    let field = bar.field;
    if bar.editing || field.w < visible_width || field.h == 0 {
        return None;
    }
    let left = (field.x + (visible_width / 2) as i32).max(area.x + (backing.0 / 2) as i32);
    let right = (field.x + field.w as i32 - visible_width.div_ceil(2) as i32)
        .min(area.x + area.width as i32 - backing.0.div_ceil(2) as i32);
    if left > right {
        return None;
    }
    let center = (
        screen_center_x.clamp(left, right),
        field.y + (field.h / 2) as i32,
    );
    let origin = (
        center.0 - (backing.0 / 2) as i32,
        center.1 - (backing.1 / 2) as i32,
    );
    let work = Rect {
        x: area.x,
        y: area.y,
        w: area.width,
        h: area.height,
    };
    let backing_rect = Rect {
        x: origin.0,
        y: origin.1,
        w: backing.0,
        h: backing.1,
    };
    let visible = Rect {
        x: center.0 - (visible_width / 2) as i32,
        y: origin.1,
        w: visible_width,
        h: backing.1,
    };
    (work.overlap(backing_rect) == u64::from(backing.0) * u64::from(backing.1)
        && zones
            .iter()
            .all(|zone| visible.overlap(zone_rect(area, zone)) == 0))
    .then_some(origin)
}

fn zone_rect(area: Area, zone: &Zone) -> Rect {
    Rect {
        x: area.x + (zone.x * area.width as f64) as i32,
        y: area.y + (zone.y * area.height as f64) as i32,
        w: (zone.width * area.width as f64) as u32,
        h: (zone.height * area.height as f64) as u32,
    }
}

pub fn smart_position(
    area: Area,
    size: (u32, u32),
    desired: (i32, i32),
    zones: &[Zone],
    foreground: Option<Rect>,
    toolbar: Option<Rect>,
    scale: f64,
) -> ((i32, i32), bool) {
    let bounds = |p: (i32, i32)| Rect {
        x: p.0,
        y: p.1,
        w: size.0,
        h: size.1,
    };
    let zones: Vec<_> = zones.iter().map(|zone| zone_rect(area, zone)).collect();
    let mut candidates = vec![
        desired,
        floating_position(area, size, 1., 0.),
        floating_position(area, size, 0., 0.),
        floating_position(area, size, 1., 1.),
        floating_position(area, size, 0., 1.),
        floating_position(area, size, 0.5, 1.),
        floating_position(area, size, 0.5, 0.),
    ];
    if let Some(t) = toolbar {
        candidates.push((
            desired.0,
            (t.y + t.h as i32 + (12. * scale).round() as i32)
                .clamp(area.y, area.y + area.height.saturating_sub(size.1) as i32),
        ));
    }
    let hard = |r: Rect| zones.iter().map(|z| r.overlap(*z)).sum::<u64>();
    let mut best = desired;
    let mut best_score = (u64::MAX, u64::MAX, u64::MAX, u64::MAX);
    for p in candidates {
        let r = bounds(p);
        let score = (
            hard(r),
            foreground.map_or(0, |f| r.overlap(f)),
            toolbar.map_or(0, |f| r.overlap(f)),
            (p.0 as i64 - desired.0 as i64).unsigned_abs()
                + (p.1 as i64 - desired.1 as i64).unsigned_abs(),
        );
        if score < best_score {
            best_score = score;
            best = p
        }
    }
    (best, hard(bounds(best)) > 0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chrome_anchor_uses_screen_center_and_yields_when_editing_or_blocked() {
        let area = Area {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let bar = ChromeAddressBar {
            field: Rect {
                x: 198,
                y: 64,
                w: 1562,
                h: 31,
            },
            editing: false,
        };
        // Physical measurements from Chrome maximized at 125% scaling.
        assert_eq!(
            chrome_position(area, 960, (525, 58), 450, bar, &[]),
            Some((698, 50))
        );
        let editing = ChromeAddressBar {
            editing: true,
            ..bar
        };
        assert_eq!(
            chrome_position(area, 960, (525, 58), 450, editing, &[]),
            None
        );
        let zone = Zone {
            x: 0.4,
            ..Zone::default()
        };
        assert_eq!(
            chrome_position(area, 960, (525, 58), 450, bar, &[zone]),
            None
        );
        let other_display = Area { x: -1920, ..area };
        assert_eq!(
            chrome_position(other_display, -960, (525, 58), 450, bar, &[]),
            None
        );
    }

    #[test]
    fn chrome_anchor_stays_inside_the_address_field_when_the_window_is_off_center() {
        let area = Area {
            x: -1840,
            y: 0,
            width: 1840,
            height: 1040,
        };
        let bar = ChromeAddressBar {
            field: Rect {
                x: -1600,
                y: 64,
                w: 600,
                h: 31,
            },
            editing: false,
        };
        // The screen center is -960. The field ends at -1000, so leave
        // room for the widest compact state on its right edge.
        assert_eq!(
            chrome_position(area, -960, (420, 46), 360, bar, &[]),
            Some((-1390, 56))
        );
    }

    #[test]
    fn floating_size_upgrades_independently_of_the_old_island_size() {
        let mut p: DesktopPreferences = serde_json::from_str("{}").unwrap();
        let r = Runtime::default();
        assert_eq!(r.view(&p, 280, true, false).width, 280);
        p.mode = "floating".into();
        assert_eq!(r.view(&p, 280, true, false).width, 110);
        p.floating_size = 180;
        assert_eq!(r.view(&p, 280, true, false).width, 180);
        p.floating_size = 900;
        assert_eq!(p.validated().floating_size, 280);
    }
    #[test]
    fn island_stays_at_the_saved_anchor_without_an_explicit_toolbar() {
        let a = Area {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        for h in [1040, 1080] {
            let foreground = Rect {
                x: 0,
                y: 0,
                w: 1920,
                h,
            };
            assert_eq!(
                smart_position(a, (420, 46), (750, 12), &[], Some(foreground), None, 1.),
                ((750, 12), false)
            );
        }
        let window = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1040,
        };
        let address_field = Rect {
            x: 100,
            y: 40,
            w: 1600,
            h: 38,
        };
        assert_eq!(
            smart_position(
                a,
                (420, 46),
                (750, 12),
                &[],
                Some(window),
                Some(address_field),
                1.
            ),
            ((750, 90), false)
        );
    }

    #[test]
    fn fullscreen_requires_coverage_of_the_selected_monitor() {
        let monitor = Area {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let covering = Rect {
            x: -1920,
            y: 0,
            w: 1920,
            h: 1080,
        };
        assert!(covering.covers(monitor));
        assert!(!Rect {
            x: -2000,
            ..covering
        }
        .covers(monitor));
        assert!(!Rect { y: -20, ..covering }.covers(monitor));
        assert!(!Rect {
            h: 1040,
            ..covering
        }
        .covers(monitor));
    }
    #[test]
    fn bounds_only_observation_resets_overrides_only_when_the_app_changes() {
        let mut r = Runtime::default();
        r.context_identity(None, None, false, 10);
        r.manual();
        r.context_identity(None, None, false, 10);
        assert!(r.manual_override);
        r.context_identity(None, None, false, 11);
        assert!(!r.manual_override);
        assert!(r.active_app.is_none());
    }
    #[test]
    fn appbar_observation_stops_for_privacy_but_keeps_the_detached_island_aware() {
        let mut p = DesktopPreferences {
            reserve_top: true,
            ..Default::default()
        };
        let r = Runtime::default();
        assert!(r.view(&p, 220, true, false).observing);
        assert!(!r.view(&p, 220, true, true).observing);
        p.mode = "floating".into();
        assert!(r.view(&p, 220, true, false).observing);
    }
    #[test]
    fn profile_manual_drag_preserves_the_original_outfit_setup_and_profile_identity() {
        let p = DesktopPreferences {
            profiles_enabled: true,
            profiles: vec![AppProfile {
                app: "code.exe".into(),
                width: 160,
                head_only: false,
                mode: "floating".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut r = Runtime::default();
        r.context(Some("code.exe".into()), None, false);
        let view = r.view(&p, 280, true, false);
        r.override_view(&view, "floating");
        let manual = r.view(&p, 280, true, false);
        assert_eq!(manual.width, 160);
        assert!(!manual.head_only);
        r.override_view(&manual, "island");
        assert_eq!(r.override_layout.as_ref().unwrap().app, "code.exe");
        r.context(Some("other.exe".into()), None, false);
        assert!(r.override_layout.is_none());
        assert_eq!(r.view(&p, 280, true, false).width, 280);
    }
    #[test]
    fn sanitizes_profiles_zones_and_old_preferences() {
        let old: DesktopPreferences = serde_json::from_str("{}").unwrap();
        assert_eq!(old.mode, "island");
        assert!(!old.profiles_enabled && !old.reserve_top);
        let p:DesktopPreferences=serde_json::from_str(r#"{"profiles":[{"app":" Code.EXE "},{"app":"code.exe"},{"app":"C:\\evil.exe"}],"zones":[{"x":2,"width":2}]}"#).unwrap();
        let p = p.validated();
        assert_eq!(p.profiles.len(), 1);
        assert_eq!(p.profiles[0].app, "code.exe");
        assert!(p.zones[0].x + p.zones[0].width <= 1.);
    }
    #[test]
    fn manual_override_does_not_replace_global_preferences() {
        let mut p = DesktopPreferences {
            profiles_enabled: true,
            ..Default::default()
        };
        p.profiles.push(AppProfile {
            app: "code.exe".into(),
            mode: "floating".into(),
            ..Default::default()
        });
        let mut r = Runtime::default();
        r.context(Some("code.exe".into()), None, false);
        assert_eq!(r.view(&p, 220, true, false).mode, "floating");
        r.manual();
        assert_eq!(r.view(&p, 220, true, false).mode, "island");
        r.context(Some("other.exe".into()), None, false);
        assert!(!r.manual_override);
        assert!(r.view(&p, 220, true, true).active_app.is_none());
    }
    #[test]
    fn quick_pass_yields_once_and_waits_for_pointer_to_leave() {
        let mut r = Runtime {
            home: Rect {
                x: 100,
                y: 0,
                w: 300,
                h: 64,
            },
            ..Default::default()
        };
        assert!(!r.pointer(80, 20, 100, 1., true));
        assert!(r.pointer(120, 20, 110, 1., true));
        assert!(!r.pointer(200, 20, 3000, 1., true));
        assert!(r.pointer(800, 300, 3001, 1., true));
        assert!(!r.auto_peek);
        let mut r = Runtime {
            home: Rect {
                x: 100,
                y: 0,
                w: 300,
                h: 64,
            },
            ..Default::default()
        };
        r.pointer(99, 20, 100, 1., true);
        assert!(!r.pointer(105, 20, 150, 1., true));
    }
    #[test]
    fn address_bar_lets_through_slow_horizontal_entry_but_keeps_slow_hover_from_the_page() {
        let runtime = Runtime {
            home: Rect {
                x: 100,
                y: 38,
                w: 200,
                h: 46,
            },
            chrome_address_bar: Some(ChromeAddressBar {
                field: Rect {
                    x: 30,
                    y: 45,
                    w: 420,
                    h: 34,
                },
                editing: false,
            }),
            ..Default::default()
        };
        let mut across = runtime.clone();
        assert!(!across.pointer(96, 61, 100, 1., true));
        assert!(across.pointer(102, 61, 150, 1., true));
        assert!(across.auto_peek);
        assert!(!across.pointer(105, 61, 2000, 1., true));
        assert!(across.pointer(310, 110, 2010, 1., true));

        let mut from_page = runtime;
        assert!(!from_page.pointer(180, 90, 100, 1., true));
        assert!(!from_page.pointer(180, 72, 150, 1., true));
        assert!(!from_page.auto_peek);
    }

    #[test]
    fn avoids_forbidden_regions_and_clamps_floating_coordinates() {
        let a = Area {
            x: -1920,
            y: 20,
            width: 1920,
            height: 1000,
        };
        let (p, blocked) = smart_position(
            a,
            (300, 300),
            (-1920, 20),
            &[Zone {
                x: 0.,
                y: 0.,
                width: 0.5,
                height: 0.5,
            }],
            None,
            None,
            1.,
        );
        assert!(!blocked);
        assert_ne!(p, (-1920, 20));
        assert_eq!(floating_position(a, (3000, 2000), 5., -2.), (-1920, 20));
        let (_, blocked) = smart_position(
            a,
            (300, 300),
            (-1920, 20),
            &[Zone {
                x: 0.,
                y: 0.,
                width: 1.,
                height: 1.,
            }],
            None,
            None,
            1.,
        );
        assert!(blocked);
    }
}
