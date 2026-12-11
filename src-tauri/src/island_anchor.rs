//! While the sole character floats, a second, artwork-free shell keeps its dock
//! visible. No character clock, audio, cursor source or foreground hook lives here.
use crate::{
    desktop_policy::{self, ChromeAddressBar, Rect},
    placement::{self, Area},
    Snapshot,
};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};

pub fn place(
    app: &AppHandle,
    area: Area,
    scale: f64,
    reserved_top: Option<i32>,
    screen_center_x: i32,
) -> Result<(), String> {
    let s = crate::snapshot(app);
    let anchor = app
        .get_webview_window("island")
        .ok_or("Island shell missing")?;
    if s.desktop.mode != "floating" {
        if anchor.is_visible().map_err(|e| e.to_string())? {
            anchor.hide().map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let expanded = crate::host(app)
        .surface_expanded
        .load(std::sync::atomic::Ordering::SeqCst);
    let compact = crate::compact_surface(app, true, s.settings.island.shape == "rounded");
    let size = if s.peeked {
        placement::peek_size(scale, area.width, area.height)
    } else {
        placement::island_size(expanded, scale, area.width, area.height)
    };
    let mut point = if s.peeked {
        placement::peek_position(
            area,
            size,
            scale,
            s.settings.island.offset_y,
            &s.settings.companion.peek_edge,
        )
    } else {
        placement::island_position(
            area,
            size,
            scale,
            s.settings.island.offset_x,
            s.settings.island.offset_y,
        )
    };
    if !s.peeked {
        if let Some(y) = reserved_top {
            point.1 = y + (s.settings.island.offset_y.min(128) as f64 * scale).round() as i32;
        } else if s.desktop.placement == "smart" && !s.settings.desktop.reserve_top {
            let host = crate::host(app);
            let mut runtime = host.desktop.lock().unwrap();
            if expanded || s.expanded {
                if let Some((x, y)) = runtime.smart_anchor {
                    point = (
                        x.clamp(area.x, area.x + area.width.saturating_sub(size.0) as i32),
                        y.clamp(area.y, area.y + area.height.saturating_sub(size.1) as i32),
                    );
                }
            } else {
                if let Some(bar) = browser_anchor(&s, runtime.chrome_address_bar) {
                    if bar.editing {
                        point = desktop_policy::smart_position(
                            area,
                            size,
                            point,
                            &s.settings.desktop.zones,
                            runtime.foreground,
                            Some(bar.field),
                            scale,
                        )
                        .0;
                    } else if let Some(aligned) = desktop_policy::chrome_position(
                        area,
                        screen_center_x,
                        size,
                        (compact.width * scale).ceil() as u32,
                        bar,
                        &s.settings.desktop.zones,
                    ) {
                        point = aligned;
                    }
                }
                runtime.smart_anchor = Some(point);
            }
        }
    }
    if anchor.inner_size().map_err(|e| e.to_string())? != PhysicalSize::new(size.0, size.1) {
        anchor
            .set_size(PhysicalSize::new(size.0, size.1))
            .map_err(|e| e.to_string())?;
    }
    if anchor.outer_position().map_err(|e| e.to_string())?
        != PhysicalPosition::new(point.0, point.1)
    {
        anchor
            .set_position(PhysicalPosition::new(point.0, point.1))
            .map_err(|e| e.to_string())?;
    }
    let compact = if expanded {
        placement::CompactSurface {
            width: 420.,
            height: 64.,
            radius: 24.,
            glow: 0.,
        }
    } else {
        compact
    };
    #[cfg(windows)]
    if s.peeked {
        crate::windows_lifecycle::notch_region(&anchor, &s.settings.companion.peek_edge)?;
    } else {
        crate::windows_lifecycle::surface_region(
            &anchor,
            compact.width,
            if expanded {
                crate::expanded_surface_height(app, true)
            } else {
                compact.height
            },
            compact.radius,
            compact.glow,
        )?;
    }
    let target = (!s.peeked && s.visible).then(|| compact.bounds(point, size, scale));
    *crate::host(app).dock_target.lock().unwrap() = target;
    if let Some(target) = target {
        crate::host(app).desktop.lock().unwrap().home = target;
    }
    if s.visible {
        if !anchor.is_visible().map_err(|e| e.to_string())? {
            anchor.show().map_err(|e| e.to_string())?;
        }
    } else {
        anchor.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn browser_anchor(
    s: &Snapshot,
    bar: Option<ChromeAddressBar>,
) -> Option<ChromeAddressBar> {
    bar.filter(|_| {
        !s.settings.companion.privacy && s.desktop.profile.is_none() && !s.desktop.manual_override
    })
}
pub fn drop_hits(app: &AppHandle, x: i32, y: i32, scale: f64) -> bool {
    inside(*crate::host(app).dock_target.lock().unwrap(), x, y, scale)
}
fn inside(target: Option<Rect>, x: i32, y: i32, scale: f64) -> bool {
    target.is_some_and(|r| r.contains(x, y, (12. * scale) as i32))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drop_accepts_the_visible_island_and_dpi_margin_but_never_a_hidden_dock() {
        let target = Some(Rect {
            x: -1000,
            y: -200,
            w: 450,
            h: 80,
        });
        assert!(inside(target, -800, -160, 1.25));
        assert!(inside(target, -1014, -160, 1.25));
        assert!(!inside(target, -1040, -160, 1.25));
        assert!(!inside(target, -800, 20, 1.25));
        assert!(!inside(None, -800, -160, 1.25));
    }
}
