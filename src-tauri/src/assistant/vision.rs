//! "Explain this" (stage 6C). One still picture, taken only when asked: the
//! window under the pointer or an area the user draws. A short flash shows
//! what was taken. The picture lives in memory for one model request and is
//! never written to disk or chat history.
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Longest side sent to a model. Keeps local vision prompts inside the context.
const MAX_SIDE: u32 = 1024;
const SNIP: &str = "assistant-snip";
const FLASH: &str = "assistant-flash";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct SnipRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// An encoded picture. Its bytes are wiped when it is dropped.
pub(crate) struct Picture(String);
impl Picture {
    pub(crate) fn base64(&self) -> &str {
        &self.0
    }
}
impl Drop for Picture {
    fn drop(&mut self) {
        // NUL bytes keep the String valid UTF-8 while erasing the picture.
        unsafe { self.0.as_mut_vec().fill(0) };
    }
}

/// Box-filters RGB pixels down so the longest side is at most `max`.
pub(crate) fn downscale(width: u32, height: u32, rgb: &[u8], max: u32) -> (u32, u32, Vec<u8>) {
    let longest = width.max(height);
    if longest <= max {
        return (width, height, rgb.to_vec());
    }
    let (w, h) = (
        (u64::from(width) * u64::from(max) / u64::from(longest)).max(1) as u32,
        (u64::from(height) * u64::from(max) / u64::from(longest)).max(1) as u32,
    );
    let mut out = vec![0u8; (w * h * 3) as usize];
    for y in 0..h {
        let (y0, y1) = (
            y * height / h,
            ((y + 1) * height / h).max(y * height / h + 1),
        );
        for x in 0..w {
            let (x0, x1) = (x * width / w, ((x + 1) * width / w).max(x * width / w + 1));
            let mut sum = [0u32; 3];
            for sy in y0..y1.min(height) {
                for sx in x0..x1.min(width) {
                    let i = ((sy * width + sx) * 3) as usize;
                    for c in 0..3 {
                        sum[c] += u32::from(rgb[i + c]);
                    }
                }
            }
            let count = (y1.min(height) - y0) * (x1.min(width) - x0);
            let o = ((y * w + x) * 3) as usize;
            for c in 0..3 {
                out[o + c] = (sum[c] / count.max(1)) as u8;
            }
        }
    }
    (w, h, out)
}
pub(crate) fn encode(width: u32, height: u32, rgb: &[u8]) -> Result<Picture, String> {
    use base64::Engine;
    let mut png = vec![];
    {
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|_| "Cannot prepare the picture")?;
        writer
            .write_image_data(rgb)
            .map_err(|_| "Cannot prepare the picture")?;
    }
    let text = base64::engine::general_purpose::STANDARD.encode(&png);
    png.fill(0);
    Ok(Picture(text))
}

/// The user's message with the picture, in the provider's own format.
pub(crate) fn user_message(provider: &str, text: &str, picture: &Picture) -> Result<Value, String> {
    let data = picture.base64();
    Ok(match provider {
        "local" => json!({"role":"user","content":text,"images":[data]}),
        "anthropic" => json!({"role":"user","content":[
            {"type":"image","source":{"type":"base64","media_type":"image/png","data":data}},
            {"type":"text","text":text}
        ]}),
        "openai" | "compatible" => json!({"role":"user","content":[
            {"type":"text","text":text},
            {"type":"image_url","image_url":{"url":format!("data:image/png;base64,{data}")}}
        ]}),
        _ => {
            return Err(
                "This model provider can't look at pictures. Choose a vision model in AI Models"
                    .into(),
            )
        }
    })
}
/// Whether an Ollama model reports the vision capability.
pub(crate) async fn local_sees(client: &reqwest::Client, endpoint: &str, model: &str) -> bool {
    let request = client
        .post(format!("{}/api/show", endpoint.trim_end_matches('/')))
        .json(&json!({"model":model}))
        .timeout(Duration::from_secs(10))
        .send()
        .await;
    let Ok(response) = request else { return false };
    let Ok(value) = response.json::<Value>().await else {
        return false;
    };
    value["capabilities"]
        .as_array()
        .is_some_and(|c| c.iter().any(|v| v == "vision"))
}
pub(crate) const NO_LOCAL_VISION: &str = "Your local model can't look at pictures. Choose a vision-capable model in AI Models, or select a connected cloud model for chat and use Explain this again";

#[cfg(windows)]
mod native {
    use super::Rect;
    use std::ptr::null_mut;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, POINT, RECT},
        Graphics::{
            Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS},
            Gdi::{
                BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
                GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
                CAPTUREBLT, DIB_RGB_COLORS, SRCCOPY,
            },
        },
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{
            GetAncestor, GetSystemMetrics, GetWindowTextW, GetWindowThreadProcessId,
            WindowFromPoint, GA_ROOT, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
            SM_YVIRTUALSCREEN,
        },
    };

    fn process_name(pid: u32) -> String {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return String::new();
            }
            let mut buffer = [0u16; 1024];
            let mut size = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut size) != 0;
            CloseHandle(handle);
            if !ok {
                return String::new();
            }
            let path = String::from_utf16_lossy(&buffer[..size as usize]);
            path.rsplit('\\').next().unwrap_or_default().to_lowercase()
        }
    }
    /// The top-level window at a screen point: its bounds, app file name and title.
    pub(crate) fn window_at(x: i32, y: i32) -> Result<(Rect, String, String), String> {
        unsafe {
            let hit = WindowFromPoint(POINT { x, y });
            let window = if hit.is_null() {
                hit
            } else {
                GetAncestor(hit, GA_ROOT)
            };
            if window.is_null() {
                return Err("There's no window under the mouse pointer".into());
            }
            let mut pid = 0;
            GetWindowThreadProcessId(window, &mut pid);
            if pid == std::process::id() {
                return Err("Point at the window you want explained, not at Buzu".into());
            }
            let mut rect = RECT::default();
            if DwmGetWindowAttribute(
                window,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&mut rect as *mut RECT).cast(),
                std::mem::size_of::<RECT>() as u32,
            ) != 0
            {
                return Err("Windows couldn't measure that window".into());
            }
            let mut title = [0u16; 512];
            let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32).max(0);
            Ok((
                Rect {
                    x: rect.left,
                    y: rect.top,
                    width: rect.right - rect.left,
                    height: rect.bottom - rect.top,
                },
                process_name(pid),
                String::from_utf16_lossy(&title[..length as usize]),
            ))
        }
    }
    /// Clips to the virtual screen.
    pub(crate) fn visible(rect: Rect) -> Option<Rect> {
        let (vx, vy, vw, vh) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        let left = rect.x.max(vx);
        let top = rect.y.max(vy);
        let right = (rect.x + rect.width).min(vx + vw);
        let bottom = (rect.y + rect.height).min(vy + vh);
        (right - left >= 16 && bottom - top >= 16).then_some(Rect {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        })
    }
    /// What is on screen inside `rect`, as RGB rows.
    pub(crate) fn grab(rect: Rect) -> Result<Vec<u8>, String> {
        let (w, h) = (rect.width, rect.height);
        if w <= 0 || h <= 0 || w > 16_384 || h > 16_384 {
            return Err("That area is too large".into());
        }
        unsafe {
            let screen = GetDC(null_mut());
            if screen.is_null() {
                return Err("Windows couldn't read the screen".into());
            }
            let memory = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let previous = SelectObject(memory, bitmap);
            let copied = BitBlt(
                memory,
                0,
                0,
                w,
                h,
                screen,
                rect.x,
                rect.y,
                SRCCOPY | CAPTUREBLT,
            ) != 0;
            SelectObject(memory, previous);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bgra = vec![0u8; (w * h * 4) as usize];
            let lines = if copied {
                GetDIBits(
                    memory,
                    bitmap,
                    0,
                    h as u32,
                    bgra.as_mut_ptr().cast(),
                    &mut info,
                    DIB_RGB_COLORS,
                )
            } else {
                0
            };
            DeleteObject(bitmap);
            DeleteDC(memory);
            ReleaseDC(null_mut(), screen);
            if lines != h {
                return Err("Windows couldn't read the screen".into());
            }
            let rgb = bgra
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[2], p[1], p[0]])
                .collect();
            bgra.fill(0);
            Ok(rgb)
        }
    }
}

/// Takes the picture of `rect` and encodes it (≤1024 px), then flashes the area.
#[cfg(windows)]
pub(crate) async fn take(app: &AppHandle, rect: Rect) -> Result<Picture, String> {
    if crate::snapshot(app).settings.companion.privacy {
        return Err("Privacy Shield is on".into());
    }
    let rect = native::visible(rect).ok_or("That area is off screen or too small")?;
    let picture = tauri::async_runtime::spawn_blocking(move || -> Result<Picture, String> {
        let mut rgb = native::grab(rect)?;
        let (w, h, mut small) = downscale(rect.width as u32, rect.height as u32, &rgb, MAX_SIDE);
        rgb.fill(0);
        let picture = encode(w, h, &small);
        small.fill(0);
        picture
    })
    .await
    .map_err(|_| "Taking the picture stopped unexpectedly")??;
    // The frame appears after the picture, so it is never part of it.
    let handle = app.clone();
    tauri::async_runtime::spawn(async move { flash(&handle, rect).await });
    Ok(picture)
}
#[cfg(not(windows))]
pub(crate) async fn take(_: &AppHandle, _: Rect) -> Result<Picture, String> {
    Err("Explain this is Windows-only".into())
}
/// The window under the pointer, unless it is Buzu or on the block list.
pub(crate) fn window_rect(app: &AppHandle, pointer: Option<(i32, i32)>) -> Result<Rect, String> {
    #[cfg(windows)]
    {
        let (x, y) = pointer.ok_or("Point at the window you want explained and ask again")?;
        let (rect, process, title) = native::window_at(x, y)?;
        if app
            .state::<crate::wake::Service>()
            .config()
            .denies(&process, &title)
        {
            return Err("That app is on your privacy block list, so Buzu won't look at it".into());
        }
        Ok(rect)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, pointer);
        Err("Explain this is Windows-only".into())
    }
}

fn overlay(app: &AppHandle, label: &str, query: &str) -> Result<WebviewWindow, String> {
    if let Some(old) = app.get_webview_window(label) {
        let _ = old.destroy();
    }
    WebviewWindowBuilder::new(
        app,
        label,
        WebviewUrl::App(format!("snip.html{query}").into()),
    )
    .title("Buzu · Explain this")
    .visible(false)
    .decorations(false)
    .transparent(true)
    .background_color(tauri::window::Color(0, 0, 0, 0))
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .build()
    .map_err(|e| e.to_string())
}
async fn flash(app: &AppHandle, rect: Rect) {
    let Ok(window) = overlay(app, FLASH, "?flash") else {
        return;
    };
    let _ = window.set_ignore_cursor_events(true);
    let _ = window.set_focusable(false);
    let _ = window.set_position(tauri::PhysicalPosition::new(rect.x, rect.y));
    let _ = window.set_size(tauri::PhysicalSize::new(
        rect.width as u32,
        rect.height as u32,
    ));
    let _ = window.show();
    tokio::time::sleep(Duration::from_millis(650)).await;
    let _ = window.destroy();
}
/// Lets the user draw the area on any monitor (Esc cancels). One overlay per
/// monitor, each at that monitor's own position and scale: a single window
/// across monitors with different DPI would get one scale factor and the drawn
/// area would land in the wrong place. The expanded island steps aside while
/// drawing and comes back for the answer.
pub(crate) async fn draw(app: &AppHandle) -> Result<Rect, String> {
    let service = app.state::<super::Service>();
    if crate::snapshot(app).settings.companion.privacy {
        return Err("Privacy Shield is on".into());
    }
    let (sender, receiver) = tokio::sync::oneshot::channel();
    {
        let mut snip = service.snip.lock().unwrap();
        if snip.is_some() {
            return Err("Explain this is already open".into());
        }
        *snip = Some(sender);
    }
    let forget = || drop(service.snip.lock().unwrap().take());
    let cursor = app.cursor_position().ok();
    let mut monitors = app.available_monitors().unwrap_or_default();
    if monitors.is_empty() {
        monitors.extend(app.primary_monitor().ok().flatten());
    }
    if monitors.is_empty() {
        forget();
        return Err("No monitor found".into());
    }
    let expanded = crate::snapshot(app).expanded;
    if expanded {
        let _ = crate::set_panel(app, false, false);
    }
    let multi = if monitors.len() > 1 { "?multi" } else { "" };
    let mut windows = Vec::new();
    let mut focus = None;
    for (index, monitor) in monitors.iter().enumerate() {
        let shown = overlay(app, &format!("{SNIP}-{index}"), multi).and_then(|window| {
            (|| -> tauri::Result<()> {
                window.set_position(*monitor.position())?;
                window.set_size(*monitor.size())?;
                window.show()
            })()
            .map_err(|e| e.to_string())?;
            Ok(window)
        });
        match shown {
            Ok(window) => {
                let (position, size) = (monitor.position(), monitor.size());
                let under_pointer = cursor.is_some_and(|c| {
                    c.x >= position.x as f64
                        && c.y >= position.y as f64
                        && c.x < position.x as f64 + size.width as f64
                        && c.y < position.y as f64 + size.height as f64
                });
                if under_pointer || focus.is_none() {
                    focus = Some(windows.len());
                }
                windows.push(window);
            }
            Err(error) => {
                crate::problem_report::warn("explain", format!("overlay {index}: {error}"))
            }
        }
    }
    if windows.is_empty() {
        forget();
        if expanded {
            let _ = crate::set_panel(app, true, false);
        }
        return Err("Couldn't open the drawing overlay".into());
    }
    if let Some(index) = focus {
        let _ = windows[index].set_focus();
    }
    let answer = tokio::time::timeout(Duration::from_secs(60), receiver).await;
    for window in windows {
        let _ = window.destroy();
    }
    forget();
    // Let the overlays leave the screen before anything reads it.
    tokio::time::sleep(Duration::from_millis(150)).await;
    if expanded {
        // Back after the picture is taken, so the island is not in it.
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(700)).await;
            let _ = crate::set_panel(&handle, true, false);
        });
    }
    match answer {
        Ok(Ok(Some(rect))) => Ok(rect),
        Ok(Ok(None)) => Err("Cancelled".into()),
        _ => Err("No area was chosen".into()),
    }
}
/// The overlay reports the drawn area in its CSS pixels (or None for Esc).
#[tauri::command]
pub(crate) fn assistant_snip_result(
    window: WebviewWindow,
    rect: Option<SnipRect>,
) -> Result<(), String> {
    if !window
        .label()
        .strip_prefix(SNIP)
        .is_some_and(|rest| rest.starts_with('-'))
    {
        return Err("This command belongs to the Explain this overlay".into());
    }
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let origin = window.outer_position().map_err(|e| e.to_string())?;
    let rect = rect
        .filter(|r| {
            r.width.is_finite() && r.height.is_finite() && r.x.is_finite() && r.y.is_finite()
        })
        .map(|r| Rect {
            x: origin.x + (r.x * scale).round() as i32,
            y: origin.y + (r.y * scale).round() as i32,
            width: (r.width * scale).round() as i32,
            height: (r.height * scale).round() as i32,
        })
        .filter(|r| r.width >= 16 && r.height >= 16);
    if let Some(sender) = window
        .app_handle()
        .state::<super::Service>()
        .snip
        .lock()
        .unwrap()
        .take()
    {
        let _ = sender.send(rect);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn downscale_keeps_aspect_and_averages() {
        let rgb: Vec<u8> = (0..4 * 2)
            .flat_map(|i| [if i % 2 == 0 { 0 } else { 200 }, 10, 20])
            .collect();
        let (w, h, out) = downscale(4, 2, &rgb, 2);
        assert_eq!((w, h), (2, 1));
        assert_eq!(&out[..3], &[100, 10, 20]);
        let (w, h, same) = downscale(4, 2, &rgb, 1024);
        assert_eq!((w, h, same.len()), (4, 2, rgb.len()));
        let (w, h, _) = downscale(3000, 1000, &vec![0; 3000 * 1000 * 3], 1024);
        assert_eq!((w, h), (1024, 341));
    }
    #[test]
    fn pictures_encode_as_png_and_fit_each_provider() {
        let picture = encode(2, 1, &[255, 0, 0, 0, 0, 255]).unwrap();
        assert!(picture.base64().starts_with("iVBORw0KGgo"));
        let local = user_message("local", "Explain this", &picture).unwrap();
        assert_eq!(local["images"][0], picture.base64());
        let openai = user_message("openai", "Explain", &picture).unwrap();
        assert!(openai["content"][1]["image_url"]["url"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"));
        let anthropic = user_message("anthropic", "Explain", &picture).unwrap();
        assert_eq!(anthropic["content"][0]["source"]["media_type"], "image/png");
        assert!(user_message("deepseek", "Explain", &picture).is_err());
    }
}
