use super::{App, Kind};
use std::path::Path;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND},
    System::{
        StationsAndDesktops::{
            CloseDesktop, GetUserObjectInformationW, OpenInputDesktop, DESKTOP_READOBJECTS,
            UOI_NAME,
        },
        SystemInformation::GetTickCount,
        Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    UI::{
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::{
            GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetShellWindow,
            GetWindowThreadProcessId,
        },
    },
};

#[derive(Default)]
pub(super) struct Sampler {
    foreground: Option<(usize, u32)>,
    app: Option<App>,
}

impl Sampler {
    pub(super) fn read(&mut self) -> Option<(u64, Option<App>)> {
        // The normal interactive desktop excludes the lock screen and secure prompts.
        if !interactive_desktop() {
            return None;
        }
        let mut input = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if unsafe { GetLastInputInfo(&mut input) } == 0 {
            return None;
        }
        let idle = u64::from(unsafe { GetTickCount() }.wrapping_sub(input.dwTime));
        let window = unsafe { GetForegroundWindow() };
        let mut pid = 0;
        if !window.is_null() {
            unsafe {
                GetWindowThreadProcessId(window, &mut pid);
            }
        }
        let identity = Some((window as usize, pid));
        if self.foreground != identity {
            self.foreground = identity;
            self.app = resolve(window, pid);
        }
        Some((idle, self.app.clone()))
    }
}

fn interactive_desktop() -> bool {
    unsafe {
        let desktop = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if desktop.is_null() {
            return false;
        }
        let mut name = [0u16; 64];
        let mut size = 0;
        let read = GetUserObjectInformationW(
            desktop,
            UOI_NAME,
            name.as_mut_ptr().cast(),
            std::mem::size_of_val(&name) as u32,
            &mut size,
        );
        CloseDesktop(desktop);
        read != 0
            && name
                .iter()
                .copied()
                .take_while(|ch| *ch != 0)
                .eq("Default".encode_utf16())
    }
}

fn resolve(window: HWND, pid: u32) -> Option<App> {
    if pid == 0
        || pid == std::process::id()
        || window == unsafe { GetShellWindow() }
        || window == unsafe { GetDesktopWindow() }
    {
        return None;
    }
    let mut class = [0u16; 64];
    let size = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) } as usize;
    if [
        "WorkerW",
        "Progman",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
    ]
    .iter()
    .any(|name| class[..size].iter().copied().eq(name.encode_utf16()))
    {
        return None;
    }
    let shell = crate::dock_icons::ShellIcons::enter();
    if let Some(id) = shell
        .as_ref()
        .and_then(|shell| shell.window_app_id(window))
        .filter(|id| crate::start_apps::is_packaged_id(id))
    {
        let name = shell.as_ref()?.package_name(&id).unwrap_or_else(|| {
            id.split('_')
                .next()
                .unwrap_or(&id)
                .split('.')
                .next_back()
                .unwrap_or(&id)
                .to_owned()
        });
        return Some(App {
            key: crate::windows_dock::package_key(&id),
            name: clean_name(&name)?,
            kind: app_kind(&name),
        });
    }
    let image = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let read = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if read == 0 {
            return None;
        }
        String::from_utf16_lossy(&path[..len as usize])
    };
    let path = Path::new(&image);
    let name = path.file_stem()?.to_str()?;
    let lowercase = name.to_ascii_lowercase();
    if matches!(
        lowercase.as_str(),
        "applicationframehost"
            | "searchhost"
            | "searchapp"
            | "startmenuexperiencehost"
            | "shellexperiencehost"
            | "shellhost"
            | "lockapp"
            | "textinputhost"
            | "logonui"
            | "credentialuibroker"
    ) {
        return None;
    }
    Some(App {
        key: crate::windows_dock::executable_key(path),
        name: clean_name(name)?,
        kind: app_kind(name),
    })
}

fn clean_name(name: &str) -> Option<String> {
    let mut text = String::new();
    for ch in name.trim().chars().filter(|ch| !ch.is_control()) {
        if text.len() + ch.len_utf8() > 192 {
            break;
        }
        text.push(ch);
    }
    (!text.is_empty()).then_some(text)
}

fn app_kind(name: &str) -> Kind {
    match name.to_ascii_lowercase().as_str() {
        "acrord32"
        | "acrobat"
        | "sumatrapdf"
        | "foxitpdfreader"
        | "foxitreader"
        | "pdfgear"
        | "adobe acrobat"
        | "adobe acrobat reader"
        | "foxit pdf reader" => Kind::Reader,
        "onenote" | "obsidian" | "notepad" | "notepad++" | "sticky notes" | "microsoft.notes" => {
            Kind::Notes
        }
        "code" | "code - insiders" | "visual studio code" | "codium" | "devenv" | "idea64"
        | "webstorm64" | "pycharm64" => Kind::Development,
        "photoshop" | "illustrator" | "designer" | "affinitydesigner" | "affinityphoto"
        | "krita" | "blender" => Kind::Design,
        _ => Kind::General,
    }
}
