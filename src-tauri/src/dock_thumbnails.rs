//! DWM owns the preview pixels. Buzu only registers the visible card slots.
use serde::Deserialize;
use std::collections::BTreeMap;
use windows_sys::Win32::{
    Foundation::{HWND, RECT, SIZE},
    Graphics::Dwm::{
        DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail,
        DwmUpdateThumbnailProperties, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION,
        DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
    },
};

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
pub(crate) struct Slot {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Slot {
    pub(crate) fn rect(self) -> RECT {
        RECT {
            left: self.x,
            top: self.y,
            right: self.x.saturating_add(self.width),
            bottom: self.y.saturating_add(self.height),
        }
    }

    pub(crate) fn inside(self, width: i32, height: i32) -> bool {
        self.x >= 0
            && self.y >= 0
            && self.width > 0
            && self.height > 0
            && self.x.saturating_add(self.width) <= width
            && self.y.saturating_add(self.height) <= height
    }

    fn fit(self, size: SIZE) -> RECT {
        let scale = (f64::from(self.width) / f64::from(size.cx))
            .min(f64::from(self.height) / f64::from(size.cy));
        let width = (f64::from(size.cx) * scale).round().max(1.0) as i32;
        let height = (f64::from(size.cy) * scale).round().max(1.0) as i32;
        let left = self.x + (self.width - width) / 2;
        let top = self.y + (self.height - height) / 2;
        RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }
}

pub(crate) struct Thumbnail {
    handle: isize,
    placed: Option<(Slot, i32, i32)>,
}

impl Thumbnail {
    fn new(destination: HWND, source: HWND) -> Option<Self> {
        let mut handle = 0;
        if unsafe { DwmRegisterThumbnail(destination, source, &mut handle) } < 0 {
            return None;
        }
        Some(Self {
            handle,
            placed: None,
        })
    }

    fn place(&mut self, slot: Slot) -> bool {
        let mut size = SIZE::default();
        if unsafe { DwmQueryThumbnailSourceSize(self.handle, &mut size) } < 0
            || size.cx <= 0
            || size.cy <= 0
        {
            return false;
        }
        let placed = (slot, size.cx, size.cy);
        if self.placed == Some(placed) {
            return true;
        }
        let properties = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: slot.fit(size),
            fVisible: 1,
            fSourceClientAreaOnly: 1,
            ..Default::default()
        };
        if unsafe { DwmUpdateThumbnailProperties(self.handle, &properties) } < 0 {
            return false;
        }
        self.placed = Some(placed);
        true
    }
}

impl Drop for Thumbnail {
    fn drop(&mut self) {
        unsafe { DwmUnregisterThumbnail(self.handle) };
    }
}

pub(crate) fn show(
    destination: HWND,
    active: &mut BTreeMap<String, Thumbnail>,
    slots: impl IntoIterator<Item = (String, HWND, Slot)>,
) -> Vec<String> {
    let mut previous = std::mem::take(active);
    for (id, source, slot) in slots {
        if let Some(mut thumbnail) = previous
            .remove(&id)
            .or_else(|| Thumbnail::new(destination, source))
        {
            if thumbnail.place(slot) {
                active.insert(id, thumbnail);
            }
        }
    }
    active.keys().cloned().collect()
}
