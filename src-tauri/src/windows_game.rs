//! A game profile owns one process-exit wait. Foreground events control the
//! optional HUD, while the tray session survives Alt-Tab.
use crate::{
    desktop_policy::{DesktopPreferences, Rect},
    placement::Area,
};
use std::{
    path::Path,
    ptr::null,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};
use tauri::AppHandle;
use windows_sys::Win32::{
    Foundation::{CloseHandle, WAIT_OBJECT_0},
    System::Threading::{
        CreateEventW, OpenProcess, SetEvent, WaitForMultipleObjects, INFINITE, PROCESS_SYNCHRONIZE,
    },
};

struct Cancel(usize);
impl Drop for Cancel {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0 as _);
        }
    }
}
struct Session {
    token: u64,
    pid: u32,
    name: String,
    steam: bool,
    cancel: Arc<Cancel>,
    show_buzu: bool,
    hud_area: Option<(Area, f64)>,
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            SetEvent(self.cancel.0 as _);
        }
    }
}

#[derive(Default)]
pub(crate) struct GameMode {
    next: AtomicU64,
    session: Mutex<Option<Session>>,
}

fn configured(prefs: &DesktopPreferences, name: &str, steam: bool) -> bool {
    (prefs.auto_game_mode && steam)
        || (prefs.profiles_enabled && prefs.profiles.iter().any(|p| p.app == name && p.game_mode))
}

pub(crate) fn steam_game(path: &Path, name: &str) -> bool {
    if matches!(name, "start_protected_game.exe" | "crashpad_handler.exe")
        || name.starts_with("unitycrashhandler")
        || path.components().any(|part| {
            let part = part.as_os_str();
            part.eq_ignore_ascii_case("easyanticheat")
                || part.eq_ignore_ascii_case("steamworks shared")
        })
    {
        return false;
    }
    path.ancestors().skip(2).any(|directory| {
        directory
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("common"))
            && directory
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name.eq_ignore_ascii_case("steamapps"))
    })
}

impl GameMode {
    pub fn hidden(&self, prefs: &DesktopPreferences) -> bool {
        self.session
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|s| !s.show_buzu && configured(prefs, &s.name, s.steam))
    }

    pub fn hud_target(&self) -> Option<(Area, f64, u32)> {
        self.session
            .lock()
            .unwrap()
            .as_ref()
            .filter(|s| !s.show_buzu)
            .and_then(|s| s.hud_area.map(|(area, scale)| (area, scale, s.pid)))
    }

    pub fn show_buzu(&self) {
        if let Some(s) = self.session.lock().unwrap().as_mut() {
            s.show_buzu = true;
            s.hud_area = None;
        }
    }

    pub fn stop(&self) {
        self.session.lock().unwrap().take();
    }

    pub fn validate(&self, prefs: &DesktopPreferences, privacy: bool) {
        let mut session = self.session.lock().unwrap();
        if session
            .as_ref()
            .is_some_and(|s| privacy || !configured(prefs, &s.name, s.steam))
        {
            session.take();
        }
    }

    fn exited(&self, token: u64) -> bool {
        let mut session = self.session.lock().unwrap();
        if session.as_ref().is_some_and(|s| s.token == token) {
            session.take();
            true
        } else {
            false
        }
    }
}

pub(crate) fn game_display(app: &AppHandle, bounds: Rect, maximized: bool) -> Option<(Area, f64)> {
    app.available_monitors().ok()?.iter().find_map(|monitor| {
        let origin = monitor.position();
        let size = monitor.size();
        let area = Area {
            x: origin.x,
            y: origin.y,
            width: size.width,
            height: size.height,
        };
        if bounds.covers(area)
            || maximized
                && bounds.contains(
                    origin.x + (size.width / 2) as i32,
                    origin.y + (size.height / 2) as i32,
                    0,
                )
        {
            Some((area, monitor.scale_factor()))
        } else {
            None
        }
    })
}

pub(crate) fn observe(
    app: &AppHandle,
    pid: u32,
    name: Option<&str>,
    area: Option<(Area, f64)>,
    steam: bool,
) {
    let current = crate::snapshot(app);
    let mode = &crate::host(app).game;
    let area = area
        .filter(|_| name.is_some_and(|name| configured(&current.settings.desktop, name, steam)));
    let mut session = mode.session.lock().unwrap();
    if let Some(s) = session.as_mut() {
        s.hud_area = area.filter(|_| s.pid == pid);
        return;
    }
    let Some((name, area)) = name.zip(area) else {
        return;
    };
    if !current.visible || current.suspended || current.settings.companion.privacy {
        return;
    }
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if process.is_null() {
        return;
    }
    let signal = unsafe { CreateEventW(null(), 1, 0, null()) };
    if signal.is_null() {
        unsafe {
            CloseHandle(process);
        }
        return;
    }
    let token = mode.next.fetch_add(1, Ordering::Relaxed);
    let cancel = Arc::new(Cancel(signal as usize));
    let signal = Arc::clone(&cancel);
    let process = process as usize;
    let app = app.clone();
    if std::thread::Builder::new()
        .name("buzu-game-exit".into())
        .spawn(move || {
            let handles = [process as _, signal.0 as _];
            let result = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) };
            unsafe {
                CloseHandle(process as _);
            }
            if result == WAIT_OBJECT_0 {
                let owner = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if crate::host(&owner).game.exited(token) {
                        {
                            let host = crate::host(&owner);
                            let mut desktop = host.desktop.lock().unwrap();
                            if desktop.context_pid == pid {
                                desktop.context_identity(None, None, false, 0);
                                desktop.chrome_address_bar = None;
                            }
                        }
                        crate::invalidate_surface(&owner);
                        if let Err(error) = crate::place(&owner) {
                            crate::report(&owner, error);
                        }
                        crate::publish(&owner);
                    }
                });
            }
        })
        .is_err()
    {
        unsafe {
            CloseHandle(process as _);
        }
        return;
    }
    *session = Some(Session {
        token,
        pid,
        name: name.into(),
        steam,
        cancel,
        show_buzu: false,
        hud_area: Some(area),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_games_need_no_profile_and_respect_the_automatic_setting() {
        let prefs = DesktopPreferences::default();
        let path = Path::new(r"D:\SteamLibrary\steamapps\common\Rob Run\ROB RUN.exe");
        let steam = steam_game(path, "rob run.exe");
        assert!(configured(&prefs, "rob run.exe", steam));
        let disabled = DesktopPreferences {
            auto_game_mode: false,
            ..prefs
        };
        assert!(!configured(&disabled, "rob run.exe", steam));
    }

    #[test]
    fn steam_game_paths_accept_nested_binaries_but_exclude_clients_and_helpers() {
        assert!(steam_game(
            Path::new(r"E:\SteamLibrary\SteamApps\Common\Game\Binaries\Win64\game.exe"),
            "game.exe",
        ));
        for (path, name) in [
            (r"C:\Steam\steam.exe", "steam.exe"),
            (r"C:\Chrome\Application\chrome.exe", "chrome.exe"),
            (r"C:\Steam\steamapps\common\tool.exe", "tool.exe"),
            (
                r"D:\SteamLibrary\steamapps\common\Rob Run\start_protected_game.exe",
                "start_protected_game.exe",
            ),
            (
                r"D:\SteamLibrary\steamapps\common\Rob Run\EasyAntiCheat\EasyAntiCheat_EOS_Setup.exe",
                "easyanticheat_eos_setup.exe",
            ),
        ] {
            assert!(!steam_game(Path::new(path), name), "{name}");
        }
    }
}
