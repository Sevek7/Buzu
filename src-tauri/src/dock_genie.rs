//! A short-lived overlay warps one window image into its taskbar icon.
use crate::{dock_thumbnails::Slot, preferences::TaskbarEdge};
use std::{
    cell::RefCell,
    collections::VecDeque,
    ffi::c_void,
    mem::size_of,
    ptr::{null, null_mut},
    slice,
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
    time::{Duration, Instant},
};
use windows_sys::{
    w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::{
            Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS},
            Gdi::*,
        },
        Storage::Xps::PrintWindow,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};

const CLASS: windows_sys::core::PCWSTR = w!("BuzuGenieFlight");
const MAX_PIXELS: i32 = 9_000_000;
const DURATION: Duration = Duration::from_millis(460);
const MAX_SNAPSHOTS: usize = 3;
const SNAPSHOT_EDGE: i32 = 512;
const FLIGHT_TIMER: usize = 0x425546;
const RENDER_FULL_CONTENT: u32 = 2;
static CAPTURING: AtomicBool = AtomicBool::new(false);
thread_local! {
    static ACTIVE: RefCell<Option<Flight>> = const { RefCell::new(None) };
    static SAVED: RefCell<VecDeque<Snapshot>> = const { RefCell::new(VecDeque::new()) };
}

#[derive(Clone, Copy)]
pub(crate) struct Request {
    hwnd: isize,
    pid: u32,
    window: RECT,
    frame: RECT,
    icon: RECT,
    edge: TaskbarEdge,
}

pub(crate) fn motion_enabled() -> bool {
    let mut enabled = 0i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        ) != 0
            && enabled != 0
    }
}

pub(crate) fn prepare(hwnd: HWND, dock: HWND, slot: Slot, edge: TaskbarEdge) -> Option<Request> {
    let mut window = RECT::default();
    let mut pid = 0;
    let (screen, monitor, icon) = landing(dock, slot)?;
    unsafe {
        if screen != MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL) {
            return None;
        }
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0
            || GetWindowRect(hwnd, &mut window) == 0
            || !valid_size(window.right - window.left, window.bottom - window.top)
        {
            return None;
        }
        let mut frame = window;
        let mut visible = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut visible as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        ) >= 0
        {
            frame = intersect(window, visible);
        }
        frame = intersect(frame, monitor);
        if along_edge(icon, edge).bottom <= along_edge(frame, edge).top
            || !valid_size(frame.right - frame.left, frame.bottom - frame.top)
        {
            return None;
        }
        Some(Request {
            hwnd: hwnd as isize,
            pid,
            window,
            frame,
            icon,
            edge,
        })
    }
}

fn landing(dock: HWND, slot: Slot) -> Option<(HMONITOR, RECT, RECT)> {
    let mut client = RECT::default();
    let mut origin = POINT::default();
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let screen = MonitorFromWindow(dock, MONITOR_DEFAULTTONULL);
        if screen.is_null()
            || GetMonitorInfoW(screen, &mut monitor) == 0
            || GetClientRect(dock, &mut client) == 0
            || !slot.inside(client.right, client.bottom)
            || ClientToScreen(dock, &mut origin) == 0
        {
            return None;
        }
        let mut icon = slot.rect();
        icon.left += origin.x;
        icon.right += origin.x;
        icon.top += origin.y;
        icon.bottom += origin.y;
        icon = intersect(icon, monitor.rcMonitor);
        (icon.right > icon.left && icon.bottom > icon.top).then_some((
            screen,
            monitor.rcMonitor,
            icon,
        ))
    }
}

impl Request {
    pub(crate) fn edge(self) -> TaskbarEdge {
        self.edge
    }

    pub(crate) fn target(self) -> Option<HWND> {
        let hwnd = self.hwnd as HWND;
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        (pid != 0 && pid == self.pid).then_some(hwnd)
    }

    fn can_render(self) -> bool {
        let Some(hwnd) = self.target() else {
            return false;
        };
        let mut bounds = RECT::default();
        unsafe {
            IsIconic(hwnd) == 0
                && allows_preview(hwnd)
                && GetWindowRect(hwnd, &mut bounds) != 0
                && (bounds.left, bounds.top, bounds.right, bounds.bottom)
                    == (
                        self.window.left,
                        self.window.top,
                        self.window.right,
                        self.window.bottom,
                    )
        }
    }
}

fn allows_preview(hwnd: HWND) -> bool {
    let mut affinity = 0;
    unsafe { GetWindowDisplayAffinity(hwnd, &mut affinity) != 0 && affinity == WDA_NONE }
}

fn intersect(a: RECT, b: RECT) -> RECT {
    RECT {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    }
}

fn valid_size(width: i32, height: i32) -> bool {
    width > 0 && height > 0 && width.saturating_mul(height) <= MAX_PIXELS
}

struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u32,
    width: i32,
    height: i32,
}

impl Dib {
    fn new(width: i32, height: i32) -> Option<Self> {
        if !valid_size(width, height) {
            return None;
        }
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let previous = SelectObject(dc, bitmap);
            if previous.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            Some(Self {
                dc,
                bitmap,
                previous,
                pixels: bits.cast(),
                width,
                height,
            })
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        unsafe { slice::from_raw_parts_mut(self.pixels, (self.width * self.height) as usize) }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct CapturePermit;

impl Drop for CapturePermit {
    fn drop(&mut self) {
        CAPTURING.store(false, Ordering::Release);
    }
}

pub(crate) async fn capture(request: Request) -> Option<Vec<u32>> {
    if CAPTURING.swap(true, Ordering::AcqRel) {
        return None;
    }
    let permit = CapturePermit;
    let worker = tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        capture_window(request)
    });
    // PrintWindow can wait on another app. Never hold up minimize or let
    // repeat clicks create additional workers while one is still blocked.
    tokio::time::timeout(Duration::from_millis(100), worker)
        .await
        .ok()?
        .ok()?
}

fn capture_window(request: Request) -> Option<Vec<u32>> {
    if !request.can_render() {
        return None;
    }
    let hwnd = request.target()?;
    let width = request.window.right - request.window.left;
    let height = request.window.bottom - request.window.top;
    let mut image = Dib::new(width, height)?;
    unsafe {
        // Ask the chosen window to render itself, including its nonclient
        // frame. This does not read other windows or the desktop.
        if PrintWindow(hwnd, image.dc, RENDER_FULL_CONTENT) == 0 {
            return None;
        }
        GdiFlush();
    }
    let frame = request.frame;
    let x = (frame.left - request.window.left) as usize;
    let y = (frame.top - request.window.top) as usize;
    let visible_width = (frame.right - frame.left) as usize;
    let visible_height = (frame.bottom - frame.top) as usize;
    let mut pixels = Vec::with_capacity(visible_width * visible_height);
    let printed = image.pixels();
    for row in y..y + visible_height {
        let start = row * width as usize + x;
        pixels.extend(
            printed[start..start + visible_width]
                .iter()
                .map(|pixel| pixel | 0xff00_0000),
        );
    }
    pixels
        .iter()
        .any(|pixel| *pixel != 0xff00_0000)
        .then_some(pixels)
}

struct Image {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
}

struct Snapshot {
    request: Request,
    position: RECT,
    image: Image,
}

impl Image {
    fn preview(&self) -> Image {
        let edge = self.width.max(self.height);
        if edge <= SNAPSHOT_EDGE {
            return Image {
                width: self.width,
                height: self.height,
                pixels: self.pixels.clone(),
            };
        }
        let width = (self.width * SNAPSHOT_EDGE / edge).max(1);
        let height = (self.height * SNAPSHOT_EDGE / edge).max(1);
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            let row = y * self.height / height * self.width;
            pixels.extend((0..width).map(|x| self.pixels[(row + x * self.width / width) as usize]));
        }
        Image {
            width,
            height,
            pixels,
        }
    }
}

fn normal_position(hwnd: HWND) -> Option<RECT> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    (unsafe { GetWindowPlacement(hwnd, &mut placement) } != 0).then_some(placement.rcNormalPosition)
}

fn same_rect(left: RECT, right: RECT) -> bool {
    (left.left, left.top, left.right, left.bottom)
        == (right.left, right.top, right.right, right.bottom)
}

struct Restore {
    foreground: HWND,
    activate: Option<Box<dyn FnOnce()>>,
    arrived: Option<Instant>,
}

struct Flight {
    overlay: HWND,
    image: Dib,
    canvas: Dib,
    request: Request,
    bounds: RECT,
    started: Instant,
    restore: Option<Restore>,
}

impl Drop for Flight {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.overlay, FLIGHT_TIMER);
            DestroyWindow(self.overlay);
        }
    }
}

fn smooth(value: f32) -> f32 {
    let t = value.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Treat the destination edge as the bottom of the animation's coordinate
// system. Only the strips change direction; their pixels stay upright.
fn along_edge(rect: RECT, edge: TaskbarEdge) -> RECT {
    match edge {
        TaskbarEdge::Bottom => rect,
        TaskbarEdge::Right => RECT {
            left: rect.top,
            right: rect.bottom,
            top: rect.left,
            bottom: rect.right,
        },
        TaskbarEdge::Left => RECT {
            left: rect.top,
            right: rect.bottom,
            top: -rect.right,
            bottom: -rect.left,
        },
    }
}

fn from_edge(rect: RECT, edge: TaskbarEdge) -> RECT {
    match edge {
        TaskbarEdge::Bottom | TaskbarEdge::Right => along_edge(rect, edge),
        TaskbarEdge::Left => RECT {
            left: -rect.bottom,
            right: -rect.top,
            top: rect.left,
            bottom: rect.right,
        },
    }
}

impl Flight {
    fn draw(&mut self, time: f32) -> bool {
        let Request {
            frame, icon, edge, ..
        } = self.request;
        let frame = along_edge(frame, edge);
        let icon = along_edge(icon, edge);
        let bend = smooth(time / 0.49);
        let slide = ((time - 0.12) / 0.88).clamp(0.0, 1.0).powi(2);
        let travel = (icon.bottom - frame.top) as f32 * slide;
        let span = (icon.top - frame.top).max(1) as f32;
        let frame_height = frame.bottom - frame.top;
        let extent = if edge == TaskbarEdge::Bottom {
            self.image.height
        } else {
            self.image.width
        };
        let count = ((frame_height + 9) / 10).clamp(1, 120).min(extent);
        self.canvas.pixels().fill(0);
        for index in 0..count {
            let row = index * frame_height / count;
            let next_row = (index + 1) * frame_height / count;
            let y = frame.top + row + travel.round() as i32;
            let height = (next_row - row).min(icon.bottom - y);
            if height <= 0 {
                break;
            }
            let amount = smooth((y as f32 + height as f32 * 0.5 - frame.top as f32) / span) * bend;
            let left = frame.left + ((icon.left - frame.left) as f32 * amount).round() as i32;
            let right = frame.right + ((icon.right - frame.right) as f32 * amount).round() as i32;
            let source_row = row * extent / frame_height;
            let source_height = ((row + height) * extent / frame_height - source_row).max(1);
            let draw = from_edge(
                RECT {
                    left,
                    right: right.max(left + 1),
                    top: y,
                    bottom: y + height,
                },
                edge,
            );
            let (source_x, source_y, source_width, source_height) = match edge {
                TaskbarEdge::Bottom => (0, source_row, self.image.width, source_height),
                TaskbarEdge::Right => (source_row, 0, source_height, self.image.height),
                TaskbarEdge::Left => (
                    self.image.width - source_row - source_height,
                    0,
                    source_height,
                    self.image.height,
                ),
            };
            unsafe {
                StretchBlt(
                    self.canvas.dc,
                    draw.left - self.bounds.left,
                    draw.top - self.bounds.top,
                    draw.right - draw.left,
                    draw.bottom - draw.top,
                    self.image.dc,
                    source_x,
                    source_y,
                    source_width,
                    source_height,
                    SRCCOPY,
                );
            }
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        unsafe {
            GdiFlush();
            UpdateLayeredWindow(
                self.overlay,
                null_mut(),
                &POINT {
                    x: self.bounds.left,
                    y: self.bounds.top,
                },
                &SIZE {
                    cx: self.canvas.width,
                    cy: self.canvas.height,
                },
                self.canvas.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) != 0
        }
    }
}

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe extern "system" fn tick(hwnd: HWND, _: u32, _: usize, _: u32) {
    let activate = ACTIVE.with_borrow_mut(|current| {
        let flight = current.as_mut().filter(|flight| flight.overlay == hwnd)?;
        let time = flight.started.elapsed().as_secs_f32() / DURATION.as_secs_f32();
        let Some(restore) = flight.restore.as_ref() else {
            if time >= 1.0 || !flight.draw(time) {
                current.take();
            }
            return None;
        };
        if let Some(arrived) = restore.arrived {
            let target = flight.request.target();
            if arrived.elapsed() >= Duration::from_millis(120)
                || (arrived.elapsed() >= Duration::from_millis(32)
                    && target.is_none_or(|target| unsafe { IsIconic(target) == 0 }))
            {
                current.take();
            }
            return None;
        }
        let still_waiting = flight.request.target().is_some_and(|target| unsafe {
            GetForegroundWindow() == restore.foreground
                && IsIconic(target) != 0
                && IsWindowVisible(target) != 0
        });
        if !still_waiting {
            current.take();
            return None;
        }
        if time < 1.0 && flight.draw(1.0 - time) {
            return None;
        }
        if !flight.draw(0.0) {
            let activate = flight.restore.as_mut()?.activate.take();
            current.take();
            return activate;
        }
        let restore = flight.restore.as_mut()?;
        restore.arrived = Some(Instant::now());
        restore.activate.take()
    });
    if let Some(activate) = activate {
        activate();
    }
}

fn overlay(bounds: RECT) -> Option<HWND> {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    unsafe {
        let instance = GetModuleHandleW(null());
        if !*REGISTERED.get_or_init(|| {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(overlay_proc),
                hInstance: instance,
                lpszClassName: CLASS,
                ..Default::default()
            }) != 0
        }) {
            return None;
        }
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            CLASS,
            null(),
            WS_POPUP,
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        (!window.is_null()).then_some(window)
    }
}

fn create_flight(request: Request, image: Image) -> Option<Flight> {
    let Request { frame, icon, .. } = request;
    let bounds = RECT {
        left: frame.left.min(icon.left),
        top: frame.top.min(icon.top),
        right: frame.right.max(icon.right),
        bottom: frame.bottom.max(icon.bottom),
    };
    let mut bitmap = Dib::new(image.width, image.height)?;
    bitmap.pixels().copy_from_slice(&image.pixels);
    let canvas = Dib::new(bounds.right - bounds.left, bounds.bottom - bounds.top)?;
    let overlay = overlay(bounds)?;
    let flight = Flight {
        overlay,
        image: bitmap,
        canvas,
        request,
        bounds,
        started: Instant::now(),
        restore: None,
    };
    (unsafe { SetWindowDisplayAffinity(overlay, WDA_EXCLUDEFROMCAPTURE) } != 0).then_some(flight)
}

pub(crate) fn start_minimize(request: Request, pixels: Vec<u32>) -> bool {
    if !request.can_render() {
        return false;
    }
    let image = Image {
        width: request.frame.right - request.frame.left,
        height: request.frame.bottom - request.frame.top,
        pixels,
    };
    let snapshot = request
        .target()
        .and_then(normal_position)
        .map(|position| Snapshot {
            request,
            position,
            image: image.preview(),
        });
    if !start(request, image, None) {
        return false;
    }
    if let Some(snapshot) = snapshot {
        SAVED.with_borrow_mut(|saved| {
            saved.retain(|entry| entry.request.hwnd != request.hwnd);
            if saved.len() == MAX_SNAPSHOTS {
                saved.pop_front();
            }
            saved.push_back(snapshot);
        });
    }
    true
}

pub(crate) fn start_restore(
    target: HWND,
    dock: HWND,
    slot: Slot,
    edge: TaskbarEdge,
    activate: impl FnOnce() + 'static,
) -> bool {
    let Some(Snapshot {
        mut request,
        position,
        image,
    }) = SAVED.with_borrow_mut(|saved| {
        let index = saved
            .iter()
            .position(|entry| entry.request.hwnd == target as isize)?;
        saved.remove(index)
    })
    else {
        return false;
    };
    let Some((screen, monitor, icon)) = landing(dock, slot) else {
        return false;
    };
    if request.edge != edge
        || request.target() != Some(target)
        || unsafe {
            IsIconic(target) == 0 || MonitorFromWindow(target, MONITOR_DEFAULTTONULL) != screen
        }
        || !same_rect(intersect(request.frame, monitor), request.frame)
        || along_edge(icon, edge).bottom <= along_edge(request.frame, edge).top
        || !allows_preview(target)
        || !normal_position(target).is_some_and(|current| same_rect(current, position))
    {
        return false;
    }
    request.icon = icon;
    start(
        request,
        image,
        Some(Restore {
            foreground: unsafe { GetForegroundWindow() },
            activate: Some(Box::new(activate)),
            arrived: None,
        }),
    )
}

fn start(request: Request, image: Image, restore: Option<Restore>) -> bool {
    cancel();
    let Some(mut flight) = create_flight(request, image) else {
        return false;
    };
    let first = if restore.is_some() { 1.0 } else { 0.0 };
    flight.restore = restore;
    if !flight.draw(first) || unsafe { SetTimer(flight.overlay, FLIGHT_TIMER, 15, Some(tick)) } == 0
    {
        return false;
    }
    unsafe { ShowWindow(flight.overlay, SW_SHOWNOACTIVATE) };
    flight.started = Instant::now();
    ACTIVE.with_borrow_mut(|current| {
        *current = Some(flight);
    });
    true
}

pub(crate) fn forget(target: HWND) {
    SAVED.with_borrow_mut(|saved| saved.retain(|entry| entry.request.hwnd != target as isize));
}

pub(crate) fn clear() {
    cancel();
    SAVED.with_borrow_mut(VecDeque::clear);
}

pub(crate) fn cancel() {
    ACTIVE.with_borrow_mut(|current| {
        current.take();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_pixels_bend_toward_the_icon_and_the_overlay_is_destroyed() {
        let frame = RECT {
            left: 100,
            top: 100,
            right: 200,
            bottom: 160,
        };
        let icon = RECT {
            left: 235,
            top: 240,
            right: 255,
            bottom: 260,
        };
        let request = Request {
            hwnd: 0,
            pid: 0,
            window: frame,
            frame,
            icon,
            edge: TaskbarEdge::Bottom,
        };
        let pixel = 0xff32_cd89;
        let image = Image {
            width: 100,
            height: 60,
            pixels: vec![pixel; 6000],
        };
        let mut flight = create_flight(request, image).unwrap();
        let overlay = flight.overlay;
        assert!(flight.draw(0.0));
        assert_eq!(flight.canvas.pixels()[50], pixel);
        assert_eq!(flight.canvas.pixels()[110], 0);

        assert!(flight.draw(0.72));
        let stride = flight.canvas.width as usize;
        let upper = 76 * stride;
        let lower = 125 * stride;
        let count = |row: &[u32]| row.iter().filter(|value| **value != 0).count();
        assert!(count(&flight.canvas.pixels()[upper..upper + stride]) > 50);
        assert!(count(&flight.canvas.pixels()[lower..lower + stride]) < 50);
        assert_ne!(count(&flight.canvas.pixels()[lower..lower + stride]), 0);

        assert!(flight.draw(1.0));
        assert_eq!(count(flight.canvas.pixels()), 0);
        assert!(flight.draw(0.0));
        assert_eq!(flight.canvas.pixels()[50], pixel);

        drop(flight);
        assert_eq!(unsafe { IsWindow(overlay) }, 0);
    }

    #[test]
    fn side_flights_keep_window_pixels_upright() {
        let frame = RECT {
            left: -110,
            top: 100,
            right: -40,
            bottom: 150,
        };
        for (edge, x) in [(TaskbarEdge::Left, -170), (TaskbarEdge::Right, 0)] {
            let icon = RECT {
                left: x,
                top: 180,
                right: x + 20,
                bottom: 200,
            };
            let request = Request {
                hwnd: 0,
                pid: 0,
                window: frame,
                frame,
                icon,
                edge,
            };
            let image = Image {
                width: 70,
                height: 50,
                pixels: (0..3500).map(|p| p | 0xff00_0000).collect(),
            };
            let mut flight = create_flight(request, image).unwrap();
            let offset = (frame.left - flight.bounds.left) as usize;
            let stride = flight.canvas.width as usize;
            assert!(flight.draw(0.0));
            assert_eq!(flight.canvas.pixels()[offset], 0xff00_0000);
            assert_eq!(flight.canvas.pixels()[offset + 69], 0xff00_0045);
            assert_eq!(flight.canvas.pixels()[offset + stride], 0xff00_0046);
            assert!(flight.draw(1.0));
            assert!(flight.canvas.pixels().iter().all(|pixel| *pixel == 0));
        }
    }
}
