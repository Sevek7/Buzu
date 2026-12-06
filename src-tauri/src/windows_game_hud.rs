//! A small native, non-activating HUD. One timer and one counter query
//! exist only while the selected game is in the foreground.
use crate::{
    desktop_policy::{GameMetrics, OverlayPosition},
    placement::Area,
    windows_game_fps::Fps,
    windows_game_thermal::Thermals,
};
use std::{
    cell::Cell,
    collections::HashMap,
    mem::{align_of, size_of},
    ptr::{null, null_mut},
    slice,
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{AppHandle, Manager};
use windows_sys::{
    w,
    Win32::{
        Foundation::{FILETIME, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::{
            LibraryLoader::GetModuleHandleW,
            Performance::*,
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::GetSystemTimes,
        },
        UI::WindowsAndMessaging::*,
    },
};

const CLASS: windows_sys::core::PCWSTR = w!("BuzuGamePerformance");
const COLOR_KEY: u32 = 0xF900F9;
const EDIT_BAR: i32 = 25;
static EDITING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq)]
struct Config {
    area: Area,
    scale: f64,
    pid: Option<u32>,
    metrics: GameMetrics,
    position: Option<OverlayPosition>,
    editing: bool,
}

thread_local! {
    static HUD: Cell<Option<(HWND, Config)>> = const { Cell::new(None) };
}

pub(crate) fn edit(app: &AppHandle) -> Result<(), String> {
    let snapshot = crate::snapshot(app);
    if snapshot.settings.companion.privacy
        || snapshot.suspended
        || !snapshot.settings.desktop.game_performance
        || !snapshot
            .settings
            .desktop
            .game_metrics
            .enabled()
            .into_iter()
            .any(|show| show)
    {
        return Err("Enable the game overlay and select at least one metric first.".into());
    }
    EDITING.store(true, Ordering::SeqCst);
    sync(app);
    Ok(())
}

fn preview_area(app: &AppHandle) -> Option<(Area, f64)> {
    let monitor = app
        .get_webview_window("companion")?
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let position = monitor.position();
    let size = monitor.size();
    Some((
        Area {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        },
        monitor.scale_factor(),
    ))
}

pub(crate) fn sync(app: &AppHandle) {
    let owner = app.clone();
    let _ = app.run_on_main_thread(move || {
        let state = crate::snapshot(&owner);
        let preferences = &state.settings.desktop;
        let enabled = preferences.game_performance
            && !state.settings.companion.privacy
            && !state.suspended
            && preferences
                .game_metrics
                .enabled()
                .into_iter()
                .any(|show| show);
        if !enabled {
            EDITING.store(false, Ordering::SeqCst);
        }
        let editing = EDITING.load(Ordering::SeqCst);
        let active = (enabled && state.desktop.game_mode && !state.paused)
            .then(|| crate::host(&owner).game.hud_target())
            .flatten();
        let target = active
            .map(|(area, scale, pid)| (area, scale, Some(pid)))
            .or_else(|| {
                if editing {
                    preview_area(&owner).map(|(area, scale)| (area, scale, None))
                } else {
                    None
                }
            });
        let placement = target.map(|(area, scale, pid)| Config {
            area,
            scale,
            pid,
            metrics: preferences.game_metrics,
            position: preferences.game_overlay_position,
            editing,
        });
        HUD.with(|hud| unsafe {
            if hud.get().map(|(_, config)| config) == placement {
                return;
            }
            if let Some((window, _)) = hud.take() {
                DestroyWindow(window);
            }
            if let Some(config) = placement {
                if let Some(window) = open(&owner, config) {
                    hud.set(Some((window, config)));
                }
            }
        })
    });
}

pub(crate) fn close() {
    EDITING.store(false, Ordering::SeqCst);
    HUD.with(|hud| {
        if let Some((window, _)) = hud.take() {
            unsafe {
                DestroyWindow(window);
            }
        }
    });
}

struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    buffer: Vec<u64>,
}
impl Gpu {
    unsafe fn open() -> Option<Self> {
        let mut query = null_mut();
        if PdhOpenQueryW(null(), 0, &mut query) != 0 {
            return None;
        }
        let mut counter = null_mut();
        if PdhAddEnglishCounterW(
            query,
            w!(r"\GPU Engine(*)\Utilization Percentage"),
            0,
            &mut counter,
        ) != 0
        {
            PdhCloseQuery(query);
            return None;
        }
        PdhCollectQueryData(query);
        Some(Self {
            query,
            counter,
            buffer: Vec::new(),
        })
    }
    unsafe fn sample(&mut self) -> Option<u8> {
        if PdhCollectQueryData(self.query) != 0 {
            return None;
        }
        let (mut bytes, mut count) = (0u32, 0u32);
        if PdhGetFormattedCounterArrayW(
            self.counter,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut count,
            null_mut(),
        ) != PDH_MORE_DATA
            || bytes > 1024 * 1024
        {
            return None;
        }
        self.buffer
            .resize((bytes as usize).div_ceil(size_of::<u64>()), 0);
        let ptr = self
            .buffer
            .as_mut_ptr()
            .cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, ptr)
            != 0
            || count as usize
                > self.buffer.len() * size_of::<u64>() / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
        {
            return None;
        }
        let start = ptr as usize;
        let end = start + self.buffer.len() * size_of::<u64>();
        let mut engines = HashMap::<String, f64>::new();
        for item in slice::from_raw_parts(ptr, count as usize) {
            if item.FmtValue.CStatus > 1 {
                continue;
            }
            let address = item.szName as usize;
            if address < start || address >= end || !address.is_multiple_of(align_of::<u16>()) {
                continue;
            }
            let data = slice::from_raw_parts(item.szName, (end - address) / size_of::<u16>());
            let Some(length) = data.iter().position(|ch| *ch == 0) else {
                continue;
            };
            let name = String::from_utf16_lossy(&data[..length]);
            let Some((_, engine)) = name.split_once("_luid_") else {
                continue;
            };
            let value = item.FmtValue.Anonymous.doubleValue;
            if value.is_finite() {
                *engines.entry(engine.into()).or_default() += value.max(0.);
            }
        }
        engines.into_values().reduce(f64::max).map(percent)
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

fn percent(value: f64) -> u8 {
    value.round().clamp(0., 100.) as u8
}
fn system_times() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    let ticks =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    (unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0)
        .then(|| (ticks(kernel) + ticks(user), ticks(idle)))
}
fn cpu_percent(before: (u64, u64), after: (u64, u64)) -> Option<u8> {
    let total = after.0.checked_sub(before.0)?;
    let idle = after.1.checked_sub(before.1)?;
    (total > 0).then(|| percent(100. * total.saturating_sub(idle) as f64 / total as f64))
}
fn memory_percent() -> Option<u8> {
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    (unsafe { GlobalMemoryStatusEx(&mut memory) } != 0)
        .then_some(memory.dwMemoryLoad.min(100) as u8)
}

struct Card {
    app: AppHandle,
    config: Config,
    font: HFONT,
    fps: Option<Fps>,
    gpu: Option<Gpu>,
    thermals: Option<Thermals>,
    last_cpu: Option<(u64, u64)>,
    values: [Option<u16>; 6],
}
impl Card {
    unsafe fn update(&mut self) -> bool {
        let now = self.config.metrics.cpu.then(system_times).flatten();
        let temperatures = self
            .thermals
            .as_ref()
            .map(Thermals::latest)
            .unwrap_or_default();
        let new = [
            self.fps.as_ref().and_then(Fps::latest),
            self.last_cpu
                .zip(now)
                .and_then(|(before, after)| cpu_percent(before, after))
                .map(u16::from),
            self.gpu
                .as_mut()
                .and_then(|gpu| gpu.sample())
                .map(u16::from),
            self.config
                .metrics
                .ram
                .then(memory_percent)
                .flatten()
                .map(u16::from),
            temperatures.cpu,
            temperatures.gpu,
        ];
        self.last_cpu = now;
        if self.values == new {
            return false;
        }
        self.values = new;
        true
    }
    fn px(&self, n: i32) -> i32 {
        px(n, self.config.scale)
    }

    unsafe fn paint(&self, dc: HDC, width: i32, height: i32) {
        fill(
            dc,
            RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            },
            COLOR_KEY,
        );
        let original = SelectObject(dc, self.font);
        SetBkMode(dc, TRANSPARENT as i32);
        let edit_height = if self.config.editing { EDIT_BAR } else { 0 };
        if self.config.editing {
            for (label, left, right, background) in
                [("Move", 0, 55, 0x211b20), ("Pin", 61, 108, 0x554027)]
            {
                let box_rect = self.bounds(left, 1, right, 22);
                fill(dc, box_rect, background);
                draw(dc, label, box_rect, 0xf7edf3, DT_CENTER);
            }
        }
        let mut y = edit_height + 1;
        let width = logical_width(self.config.metrics);
        let metrics = [
            ("FPS", ""),
            ("CPU", "%"),
            ("GPU", "%"),
            ("RAM", "%"),
            ("CPU Temp", "°C"),
            ("GPU Temp", "°C"),
        ];
        for (((label, suffix), value), enabled) in metrics
            .into_iter()
            .zip(self.values)
            .zip(self.config.metrics.enabled())
        {
            if !enabled {
                continue;
            }
            let value = value.map_or_else(|| "—".into(), |value| format!("{value}{suffix}"));
            draw_outline(
                dc,
                label,
                self.bounds(3, y, width - 61, y + 16),
                0x8acff9,
                DT_LEFT,
            );
            draw_outline(
                dc,
                &value,
                self.bounds(width - 59, y, width - 4, y + 16),
                0xf7f2fa,
                DT_RIGHT,
            );
            y += 18;
        }
        SelectObject(dc, original);
    }

    fn bounds(&self, left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left: self.px(left),
            top: self.px(top),
            right: self.px(right),
            bottom: self.px(bottom),
        }
    }

    fn pin_hit(&self, x: i32, y: i32) -> bool {
        self.config.editing
            && (self.px(61)..self.px(108)).contains(&x)
            && (self.px(1)..self.px(22)).contains(&y)
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.font);
        }
    }
}

fn px(value: i32, scale: f64) -> i32 {
    (f64::from(value) * scale).round() as i32
}

fn logical_width(metrics: GameMetrics) -> i32 {
    if metrics.cpu_temp || metrics.gpu_temp {
        136
    } else {
        108
    }
}

fn pinned_size(config: Config) -> (i32, i32) {
    let lines = config
        .metrics
        .enabled()
        .into_iter()
        .filter(|enabled| *enabled)
        .count() as i32;
    (
        px(logical_width(config.metrics), config.scale).min(config.area.width as i32),
        px(lines * 18 + 3, config.scale).min(config.area.height as i32),
    )
}

unsafe fn fill(dc: HDC, bounds: RECT, color: u32) {
    let brush = CreateSolidBrush(color);
    if !brush.is_null() {
        FillRect(dc, &bounds, brush);
        DeleteObject(brush);
    }
}

unsafe fn draw(dc: HDC, text: &str, mut bounds: RECT, color: u32, align: DRAW_TEXT_FORMAT) {
    let wide: Vec<_> = text.encode_utf16().collect();
    SetTextColor(dc, color);
    DrawTextW(
        dc,
        wide.as_ptr(),
        wide.len() as i32,
        &mut bounds,
        align | DT_SINGLELINE | DT_NOPREFIX | DT_VCENTER,
    );
}

unsafe fn draw_outline(dc: HDC, text: &str, bounds: RECT, color: u32, align: DRAW_TEXT_FORMAT) {
    for (x, y) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        draw(
            dc,
            text,
            RECT {
                left: bounds.left + x,
                right: bounds.right + x,
                top: bounds.top + y,
                bottom: bounds.bottom + y,
            },
            0x151416,
            align,
        );
    }
    draw(dc, text, bounds, color, align);
}

unsafe fn open(app: &AppHandle, config: Config) -> Option<HWND> {
    let area = config.area;
    let scale = config.scale;
    let instance = GetModuleHandleW(null());
    RegisterClassW(&WNDCLASSW {
        hInstance: instance,
        lpszClassName: CLASS,
        lpfnWndProc: Some(window_proc),
        ..Default::default()
    });
    let (width, pinned_height) = pinned_size(config);
    let height = (pinned_height
        + if config.editing {
            px(EDIT_BAR, scale)
        } else {
            0
        })
    .min(area.height as i32);
    let x_space = (area.width as i32 - width).max(0);
    let y_space = (area.height as i32 - pinned_height).max(0);
    let position = config.position.unwrap_or(OverlayPosition {
        x: (1. - f64::from(px(14, scale)) / f64::from(x_space.max(1))).clamp(0., 1.),
        y: 0.25,
    });
    let x = area.x + (position.x * f64::from(x_space)).round() as i32;
    let y = area.y
        + ((position.y * f64::from(y_space)).round() as i32)
            .min((area.height as i32 - height).max(0));
    let interaction = if config.editing { 0 } else { WS_EX_TRANSPARENT };
    let window = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | interaction,
        CLASS,
        w!("Buzu Game Overlay"),
        WS_POPUP,
        x,
        y,
        width,
        height,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if window.is_null() {
        return None;
    }
    // Chroma key pixels are fully transparent. Solid glyph pixels and a dark
    // outline stay readable without a tinted edge from ClearType.
    let font = CreateFontW(
        -px(14, scale),
        0,
        0,
        0,
        FW_SEMIBOLD as i32,
        0,
        0,
        0,
        u32::from(DEFAULT_CHARSET),
        0,
        0,
        u32::from(NONANTIALIASED_QUALITY),
        0,
        w!("Segoe UI"),
    );
    if font.is_null() {
        DestroyWindow(window);
        return None;
    }
    let metrics = config.metrics;
    let card = Box::new(Card {
        app: app.clone(),
        config,
        font,
        fps: config
            .pid
            .filter(|_| metrics.fps)
            .and_then(|pid| Fps::start(app, pid)),
        gpu: if metrics.gpu { Gpu::open() } else { None },
        thermals: config
            .pid
            .and_then(|_| Thermals::start(metrics.cpu_temp, metrics.gpu_temp)),
        last_cpu: metrics.cpu.then(system_times).flatten(),
        values: [
            None,
            None,
            None,
            metrics.ram.then(memory_percent).flatten().map(u16::from),
            None,
            None,
        ],
    });
    SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(card) as isize);
    if SetLayeredWindowAttributes(window, COLOR_KEY, 0, LWA_COLORKEY) == 0
        || SetTimer(window, 1, 1000, None) == 0
    {
        DestroyWindow(window);
        return None;
    }
    ShowWindow(window, SW_SHOWNOACTIVATE);
    Some(window)
}

fn point(param: LPARAM) -> POINT {
    POINT {
        x: (param as u16 as i16) as i32,
        y: ((param >> 16) as u16 as i16) as i32,
    }
}

unsafe fn pin(window: HWND, app: AppHandle, config: Config) {
    let mut bounds = RECT::default();
    if GetWindowRect(window, &mut bounds) == 0 {
        return;
    }
    let area = config.area;
    let (width, height) = pinned_size(config);
    let normalize =
        |offset: i32, travel: i32| (f64::from(offset) / f64::from(travel.max(1))).clamp(0., 1.);
    let mut settings = crate::snapshot(&app).settings;
    settings.desktop.game_overlay_position = Some(OverlayPosition {
        x: normalize(bounds.left - area.x, area.width as i32 - width),
        y: normalize(bounds.top - area.y, area.height as i32 - height),
    });
    EDITING.store(false, Ordering::SeqCst);
    if let Err(error) = crate::apply_settings(&app, settings) {
        crate::report(&app, error);
        sync(&app);
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let card = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Card;
    match message {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_NCHITTEST if !card.is_null() => {
            let card = &*card;
            let mut cursor = point(lparam);
            ScreenToClient(window, &mut cursor);
            if card.pin_hit(cursor.x, cursor.y) {
                return HTCLIENT as LRESULT;
            }
            if card.config.editing
                && (0..card.px(55)).contains(&cursor.x)
                && (card.px(1)..card.px(22)).contains(&cursor.y)
            {
                return HTCAPTION as LRESULT;
            }
            return HTTRANSPARENT as LRESULT;
        }
        WM_MOVING if !card.is_null() && lparam != 0 => {
            let rect = &mut *(lparam as *mut RECT);
            let area = (*card).config.area;
            let width = rect.right - rect.left;
            let height = rect.bottom - rect.top;
            rect.left = rect
                .left
                .clamp(area.x, area.x + (area.width as i32 - width).max(0));
            rect.top = rect
                .top
                .clamp(area.y, area.y + (area.height as i32 - height).max(0));
            rect.right = rect.left + width;
            rect.bottom = rect.top + height;
            return 1;
        }
        WM_LBUTTONUP if !card.is_null() => {
            let card = &*card;
            let clicked = point(lparam);
            if card.pin_hit(clicked.x, clicked.y) {
                // Applying settings synchronously destroys this window and its Card.
                pin(window, card.app.clone(), card.config);
            }
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_TIMER if !card.is_null() => {
            if (*card).update() {
                InvalidateRect(window, null(), 0);
            }
            return 0;
        }
        WM_PAINT if !card.is_null() => {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(window, &mut paint);
            let mut bounds = RECT::default();
            if !dc.is_null() && GetClientRect(window, &mut bounds) != 0 {
                (*card).paint(dc, bounds.right, bounds.bottom);
            }
            EndPaint(window, &paint);
            return 0;
        }
        WM_NCDESTROY if !card.is_null() => {
            KillTimer(window, 1);
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            drop(Box::from_raw(card));
        }
        _ => {}
    }
    DefWindowProcW(window, message, wparam, lparam)
}

#[cfg(test)]
mod tests {
    #[test]
    fn cpu_reports_delta_utilization_and_rejects_invalid_intervals() {
        assert_eq!(super::cpu_percent((1000, 300), (1100, 325)), Some(75));
        assert_eq!(super::cpu_percent((1000, 300), (1000, 300)), None);
        assert_eq!(super::cpu_percent((1000, 300), (900, 300)), None);
    }
}
