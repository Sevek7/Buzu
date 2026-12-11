#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}
pub const PANEL_BASE_HEIGHT: f64 = 360.;
/// Shortest open island: Home fits its content (src/desktop/islandFit.ts).
pub const PANEL_MIN_HEIGHT: f64 = 150.;
pub const PANEL_HEIGHT: f64 = 480.;
pub const ARRIVAL_HEIGHT: f64 = 156.;
pub const COMPACT_HEIGHT: f64 = 46.;
/// Transparent room below and beside the compact island for its soft
/// unseen-notification glow. The window region clips it away (click-through)
/// unless the glow is on.
pub const GLOW_ROOM: f64 = 10.;

#[derive(Clone, Copy)]
pub struct CompactSurface {
    pub width: f64,
    pub height: f64,
    pub radius: f64,
    /// Logical glow padding the window region keeps around the island (0 = none).
    pub glow: f64,
}

impl CompactSurface {
    pub fn idle(detached: bool, rounded: bool) -> Self {
        Self {
            width: if detached { 72. } else { 110. },
            height: 42.,
            radius: if rounded { 15. } else { 24. },
            glow: 0.,
        }
    }

    pub fn bounds(
        self,
        origin: (i32, i32),
        backing: (u32, u32),
        scale: f64,
    ) -> crate::desktop_policy::Rect {
        let w = ((self.width * scale).ceil() as u32).min(backing.0);
        let h = ((self.height * scale).ceil() as u32).min(backing.1);
        crate::desktop_policy::Rect {
            x: origin.0 + ((backing.0 - w) / 2) as i32,
            y: origin.1,
            w,
            h,
        }
    }
}

#[cfg(test)]
#[test]
fn compact_bounds_exclude_transparent_margins_at_scaled_desktop_coordinates() {
    let compact = CompactSurface::idle(true, false);
    let bounds = compact.bounds((-750, 24), (525, 58), 1.25);
    assert_eq!((bounds.x, bounds.y, bounds.w, bounds.h), (-533, 24, 90, 53));
}

/// Uses the ordinary horizontal backing width; only temporary height grows.
pub fn arrival_size(scale: f64, work_width: u32, work_height: u32) -> (u32, u32) {
    (
        ((420.0 * scale).round() as u32).min(work_width),
        ((ARRIVAL_HEIGHT * scale).round() as u32).min(work_height),
    )
}
pub fn arrival_available_height(area: Area, y: i32, height: u32) -> u32 {
    height.min((area.y as i64 + area.height as i64 - y as i64).clamp(1, u32::MAX as i64) as u32)
}
pub fn arrival_settle_position(
    area: Area,
    size: (u32, u32),
    anchor: (i32, i32),
    reserved_top: Option<i32>,
) -> (i32, i32) {
    // An AppBar deliberately lives above the adjusted application work area.
    let top = reserved_top.unwrap_or(area.y);
    (
        anchor
            .0
            .clamp(area.x, area.x + area.width.saturating_sub(size.0) as i32),
        anchor.1.clamp(
            top,
            (area.y + area.height.saturating_sub(size.1) as i32).max(top),
        ),
    )
}
pub fn peek_size(scale: f64, work_width: u32, work_height: u32) -> (u32, u32) {
    (
        ((20.0 * scale).round().max(1.0) as u32).min(work_width),
        ((36.0 * scale).round().max(1.0) as u32).min(work_height),
    )
}
pub fn peek_position(
    area: Area,
    size: (u32, u32),
    scale: f64,
    offset_y: u32,
    edge: &str,
) -> (i32, i32) {
    let y = island_position(area, size, scale, 0, offset_y).1;
    let x = area.x as i64
        + if edge == "left" {
            0
        } else {
            area.width.saturating_sub(size.0) as i64
        };
    (x.clamp(i32::MIN as i64, i32::MAX as i64) as i32, y)
}

pub fn island_size(expanded: bool, scale: f64, work_width: u32, work_height: u32) -> (u32, u32) {
    // Keep the horizontal WebView origin stable. Resizing/recentering its
    // backing surface at close-settle briefly presents the previous frame at
    // the new X before CSS catches up. Only height needs to shrink when idle;
    // the native region clips the visible compact width and lets input through.
    let logical = (
        420.0,
        if expanded {
            PANEL_HEIGHT
        } else {
            COMPACT_HEIGHT + GLOW_ROOM
        },
    );
    (
        ((logical.0 * scale).round() as u32).min(work_width),
        ((logical.1 * scale).round() as u32).min(work_height),
    )
}

pub fn island_position(
    area: Area,
    size: (u32, u32),
    scale: f64,
    offset_x: i32,
    offset_y: u32,
) -> (i32, i32) {
    let left = area.x as i64;
    let top = area.y as i64;
    let max_x = left + area.width.saturating_sub(size.0) as i64;
    let max_y = top + area.height.saturating_sub(size.1) as i64;
    let x =
        left + (area.width as i64 - size.0 as i64) / 2 + (offset_x as f64 * scale).round() as i64;
    let y = top + (offset_y as f64 * scale).round() as i64;
    (
        x.clamp(left, max_x).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
        y.clamp(top, max_y).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
    )
}

pub fn window_size(width: u32, head_only: bool, scale: f64) -> (u32, u32) {
    // Match the existing studio's physical preview aspect ratio. Reserve
    // bounded padding for foreground emotes/glow outside the SVG viewBox.
    let character_height = width as f64 * if head_only { 1.27 } else { 1.6 };
    (
        ((width + 96) as f64 * scale).round() as u32,
        ((character_height + 56.0) * scale).round() as u32,
    )
}

/// Center in the selected work area, including monitors left/above primary.
#[cfg(test)]
pub fn top_center(area: Area, size: (u32, u32), scale: f64) -> (i32, i32) {
    let x = area.x as i64 + (area.width.saturating_sub(size.0) / 2) as i64;
    let inset = (12.0 * scale).round() as i64;
    let y = area.y as i64 + inset.min(area.height.saturating_sub(size.1) as i64);
    (
        x.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
        y.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arrival_settles_at_its_anchor_including_inside_a_reserved_top_strip() {
        let area = Area {
            x: -1920,
            y: 88,
            width: 1920,
            height: 952,
        };
        assert_eq!(
            arrival_settle_position(area, (420, 64), (-1170, 12), Some(0)),
            (-1170, 12)
        );
        assert_eq!(
            arrival_settle_position(area, (420, 64), (-1170, 12), None),
            (-1170, 88)
        );
        assert_eq!(
            arrival_settle_position(area, (420, 64), (4000, 4000), None),
            (-420, 976)
        );
    }
    #[test]
    fn arrival_keeps_horizontal_origin_and_fits_below_the_existing_anchor() {
        assert_eq!(arrival_size(1.5, 1920, 1080), (630, 234));
        assert_eq!(arrival_size(2., 500, 160), (500, 160));
        let area = Area {
            x: -1920,
            y: -1080,
            width: 1920,
            height: 1040,
        };
        assert_eq!(arrival_available_height(area, -150, 232), 110);
        assert_eq!(arrival_available_height(area, -1068, 232), 232);
        assert_eq!(
            arrival_size(1.25, 1920, 1080).0,
            island_size(false, 1.25, 1920, 1080).0
        );
    }
    #[test]
    fn peek_tab_stays_inside_selected_work_area_at_mixed_dpi() {
        let a = Area {
            x: -1920,
            y: -1080,
            width: 1920,
            height: 1040,
        };
        let size = peek_size(1.5, a.width, a.height);
        assert_eq!(size, (30, 54));
        assert_eq!(peek_position(a, size, 1.5, 12, "left"), (-1920, -1062));
        assert_eq!(peek_position(a, size, 1.5, 8000, "right"), (-30, -94));
        let tiny = Area {
            x: 40,
            y: 80,
            width: 20,
            height: 50,
        };
        let size = peek_size(2.0, 20, 50);
        assert_eq!(size, (20, 50));
        assert_eq!(peek_position(tiny, size, 2.0, 8000, "right"), (40, 80));
    }
    #[test]
    fn island_bounds_respect_selected_dpi_and_small_work_areas() {
        assert_eq!(island_size(false, 1.25, 1920, 1040), (525, 70));
        assert_eq!(island_size(true, 1.5, 1920, 1040), (630, 720));
        assert_eq!(island_size(true, 2.0, 600, 500), (600, 500));
        let area = Area {
            x: -1920,
            y: -1080,
            width: 1920,
            height: 1040,
        };
        assert_eq!(
            island_position(area, (420, 540), 1.0, 0, 12),
            (-1170, -1068)
        );
        assert_eq!(
            island_position(area, (420, 540), 1.0, -16000, 8000),
            (-1920, -580)
        );
        assert_eq!(
            island_position(area, (420, 540), 1.0, 16000, 0),
            (-420, -1080)
        );
    }
    #[test]
    fn compact_and_expanded_keep_the_same_horizontal_backing_surface() {
        for area in [
            Area {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            },
            Area {
                x: -1920,
                y: -1080,
                width: 1920,
                height: 1040,
            },
            Area {
                x: 80,
                y: 40,
                width: 300,
                height: 180,
            },
        ] {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let compact = island_size(false, scale, area.width, area.height);
                let expanded = island_size(true, scale, area.width, area.height);
                assert_eq!(compact.0, expanded.0);
                assert!(compact.1 <= ((COMPACT_HEIGHT + GLOW_ROOM) * scale).round() as u32);
                for offset in [-16000, 0, 16000] {
                    assert_eq!(
                        island_position(area, compact, scale, offset, 12).0,
                        island_position(area, expanded, scale, offset, 12).0,
                    );
                }
            }
        }
    }
    #[test]
    fn scales_layout_at_native_dpi() {
        assert_eq!(window_size(220, true, 1.0), (316, 335));
        assert_eq!(window_size(220, true, 1.5), (474, 503));
        assert_eq!(window_size(220, false, 1.0), (316, 408));
    }
    #[test]
    fn places_with_negative_origins_and_taskbar_insets() {
        assert_eq!(
            top_center(
                Area {
                    x: -1920,
                    y: -1080,
                    width: 1920,
                    height: 1040
                },
                (252, 250),
                1.0
            ),
            (-1086, -1068)
        );
        assert_eq!(
            top_center(
                Area {
                    x: 80,
                    y: 0,
                    width: 1840,
                    height: 1080
                },
                (252, 250),
                1.5
            ),
            (874, 18)
        );
    }
    #[test]
    fn small_work_area_keeps_controls_at_its_origin() {
        assert_eq!(
            top_center(
                Area {
                    x: -500,
                    y: 50,
                    width: 200,
                    height: 200
                },
                (252, 250),
                2.0
            ),
            (-500, 50)
        );
    }
}
