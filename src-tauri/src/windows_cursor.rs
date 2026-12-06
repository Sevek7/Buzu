//! Background mouse input for this single-window application. No global hook,
//! worker thread, keyboard capture or stationary cursor polling.
use crate::cursor_gate::{CursorGate, CursorWork};
use std::{mem::size_of, ptr::null_mut, time::Instant};
use tauri::{AppHandle, Emitter};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT},
    Graphics::Gdi::ScreenToClient,
    UI::{
        Input::{
            GetRawInputData, GetRegisteredRawInputDevices, RegisterRawInputDevices, RAWINPUT,
            RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDEV_REMOVE, RID_INPUT,
            RIM_TYPEMOUSE,
        },
        WindowsAndMessaging::{
            GetCursorPos, KillTimer, SetTimer, RI_MOUSE_BUTTON_4_DOWN, RI_MOUSE_BUTTON_5_DOWN,
            RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_DOWN,
        },
    },
};
pub const CURSOR_TIMER: usize = 0x4256;
pub struct CursorSource {
    hwnd: HWND,
    registered: bool,
    companion: bool,
    dock: bool,
    panel_clicks: bool,
    previous: Option<RAWINPUTDEVICE>,
    gate: CursorGate,
    epoch: Instant,
}
impl CursorSource {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            registered: false,
            companion: false,
            dock: false,
            panel_clicks: false,
            previous: None,
            gate: Default::default(),
            epoch: Instant::now(),
        }
    }
    pub fn update(
        &mut self,
        app: &AppHandle,
        companion: bool,
        dock: bool,
        panel_clicks: bool,
    ) -> Result<(), String> {
        self.gate.set_eco(super::eco_active(app));
        self.companion = companion;
        self.dock = dock;
        self.panel_clicks = panel_clicks;
        if !companion && !dock && !panel_clicks {
            self.stop();
            return Ok(());
        }
        if !self.registered {
            // Tao also registers raw input. Borrow ONLY its mouse registration;
            // leave keyboard registration untouched and restore the mouse on stop.
            self.previous = mouse_registration()?;
            let device = RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: 2,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: self.hwnd,
            };
            if unsafe { RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) }
                == 0
            {
                self.previous = None;
                return Err("Cannot enable desktop mouse tracking".into());
            }
            self.registered = true;
            self.gate.activate(true);
        }
        if companion || dock {
            self.sample(app, true);
        }
        Ok(())
    }
    pub fn input(&mut self, app: &AppHandle, input: LPARAM) {
        if self.panel_clicks && button_pressed(input) {
            super::windows_dock::pointer_pressed(app);
        }
        if !self.companion && !self.dock {
            return;
        }
        match self.gate.movement(self.epoch.elapsed().as_millis() as u64) {
            CursorWork::Sample => self.sample(app, false),
            CursorWork::Arm(delay) => {
                if unsafe { SetTimer(self.hwnd, CURSOR_TIMER, delay, None) } == 0 {
                    // Allow the next input to retry if Windows cannot arm a timer.
                    self.gate.timer();
                }
            }
            CursorWork::None => {}
        }
    }
    pub fn timer(&mut self, app: &AppHandle) {
        unsafe {
            KillTimer(self.hwnd, CURSOR_TIMER);
        }
        if self.gate.timer() {
            self.sample(app, false);
        }
    }
    fn sample(&mut self, app: &AppHandle, force: bool) {
        let mut point = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return;
        }
        if self.dock {
            super::windows_dock::pointer(app, point.x, point.y);
        }
        if !self.companion {
            return;
        }
        super::windows_desktop::pointer(app, point.x, point.y);
        let screen = (point.x, point.y);
        if unsafe { ScreenToClient(self.hwnd, &mut point) } == 0 {
            return;
        }
        if self.gate.observed(
            self.epoch.elapsed().as_millis() as u64,
            (point.x, point.y),
            force || super::host(app).desktop.lock().unwrap().dragging,
        ) {
            // Physical CLIENT pixels, possibly negative or beyond the window.
            // The receiving WebView divides by its own DPR, including mixed DPI.
            let _ = app.emit_to(
                "companion",
                "desktop-pointer",
                serde_json::json!({"x":point.x,"y":point.y,"screenX":screen.0,"screenY":screen.1,"sampleTime":self.epoch.elapsed().as_millis() as u64}),
            );
        }
    }
    pub fn stop(&mut self) {
        unsafe {
            KillTimer(self.hwnd, CURSOR_TIMER);
        }
        self.gate.activate(false);
        if self.registered {
            let previous = self.previous.take().unwrap_or(RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: 2,
                dwFlags: RIDEV_REMOVE,
                hwndTarget: null_mut(),
            });
            unsafe {
                RegisterRawInputDevices(&previous, 1, size_of::<RAWINPUTDEVICE>() as u32);
            }
            self.registered = false;
        }
    }
}
fn button_pressed(input: LPARAM) -> bool {
    const DOWN: u32 = RI_MOUSE_LEFT_BUTTON_DOWN
        | RI_MOUSE_RIGHT_BUTTON_DOWN
        | RI_MOUSE_MIDDLE_BUTTON_DOWN
        | RI_MOUSE_BUTTON_4_DOWN
        | RI_MOUSE_BUTTON_5_DOWN;
    let mut buffer = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let read = unsafe {
        GetRawInputData(
            input as _,
            RID_INPUT,
            (&mut buffer as *mut RAWINPUT).cast(),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    read != u32::MAX
        && read >= size_of::<RAWINPUT>() as u32
        && buffer.header.dwType == RIM_TYPEMOUSE
        && u32::from(unsafe { buffer.data.mouse.Anonymous.Anonymous.usButtonFlags }) & DOWN != 0
}
impl Drop for CursorSource {
    fn drop(&mut self) {
        self.stop();
    }
}
fn mouse_registration() -> Result<Option<RAWINPUTDEVICE>, String> {
    let mut count = 0;
    if unsafe {
        GetRegisteredRawInputDevices(null_mut(), &mut count, size_of::<RAWINPUTDEVICE>() as u32)
    } == u32::MAX
        || count > 1024
    {
        return Err("Cannot inspect the application's mouse registration".into());
    }
    if count == 0 {
        return Ok(None);
    }
    let mut devices = vec![
        RAWINPUTDEVICE {
            usUsagePage: 0,
            usUsage: 0,
            dwFlags: 0,
            hwndTarget: null_mut()
        };
        count as usize
    ];
    let read = unsafe {
        GetRegisteredRawInputDevices(
            devices.as_mut_ptr(),
            &mut count,
            size_of::<RAWINPUTDEVICE>() as u32,
        )
    };
    if read == u32::MAX {
        return Err("Cannot inspect the application's mouse registration".into());
    }
    Ok(devices
        .into_iter()
        .take(read as usize)
        .find(|d| d.usUsagePage == 1 && d.usUsage == 2))
}
