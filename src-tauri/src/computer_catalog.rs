//! Local, read-only device facts and Windows launch registrations.
use crate::{chat::time_ms, computer::AppLink};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::BTreeSet, path::PathBuf};

pub(crate) const MAX_AGE: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Scope {
    pub(crate) registered_apps: bool,
    pub(crate) chat_app_tools: bool,
    pub(crate) desktop_actions: bool,
    pub(crate) approved: Vec<AppLink>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Catalog {
    schema_version: u32,
    refreshed_at_ms: u64,
    device: Device,
    chat_tools: &'static [&'static str],
    applications: Vec<Application>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Device {
    os: String,
    architecture: &'static str,
    windows_release: Option<String>,
    windows_build: Option<String>,
    processor: Option<String>,
    logical_processors: Option<u32>,
    #[serde(rename = "installedRamGiB")]
    installed_ram_gib: Option<f64>,
    display_adapters: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Application {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    executable: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    app_user_model_id: Option<String>,
}

impl Catalog {
    pub(crate) fn scan(scope: &Scope) -> Self {
        let mut applications: Vec<Application> = scope
            .approved
            .iter()
            .map(|app| Application {
                name: app.name.clone(),
                executable: Some(PathBuf::from(&app.path)),
                app_user_model_id: None,
            })
            .collect();
        #[cfg(windows)]
        if scope.registered_apps {
            let start = crate::start_apps::desktop_apps();
            let start_targets: BTreeSet<_> = start
                .iter()
                .map(|(_, path)| path.to_string_lossy().to_lowercase())
                .collect();
            let registered = crate::registered_apps::app_paths()
                .into_iter()
                .filter(|(_, path)| {
                    !start_targets.contains(&path.to_string_lossy().to_lowercase())
                });
            applications.extend(
                start
                    .into_iter()
                    .chain(registered)
                    .map(|(name, executable)| Application {
                        name,
                        executable: Some(executable),
                        app_user_model_id: None,
                    }),
            );
            applications.extend(crate::start_apps::packaged_apps().into_iter().map(|app| {
                Application {
                    name: app.name,
                    executable: None,
                    app_user_model_id: Some(app.id),
                }
            }));
        }
        applications.retain(|entry| {
            !entry.name.is_empty()
                && entry.name.len() <= 160
                && !entry.name.chars().any(char::is_control)
        });
        applications.sort_by_cached_key(|entry| entry.name.to_lowercase());
        applications.dedup_by(|a, b| {
            a.name.to_lowercase() == b.name.to_lowercase()
                && a.executable == b.executable
                && a.app_user_model_id == b.app_user_model_id
        });
        Self {
            schema_version: 1,
            refreshed_at_ms: time_ms(),
            device: device(),
            chat_tools: match (scope.chat_app_tools, scope.desktop_actions) {
                (true, true) => &["open_app", "list_apps", "desktop_action"],
                (true, false) => &["open_app", "list_apps"],
                (false, true) => &["desktop_action"],
                (false, false) => &[],
            },
            applications,
        }
    }

    pub(crate) fn app_names(&self) -> Vec<&str> {
        let mut names: Vec<_> = self
            .applications
            .iter()
            .map(|app| app.name.as_str())
            .collect();
        names.dedup_by(|a, b| a.to_lowercase() == b.to_lowercase());
        names
    }

    pub(crate) fn prompt_context(&self, request: &str) -> Value {
        let mut context = json!({
            "refreshedAtMs": self.refreshed_at_ms,
            "device": self.device
        });
        if !self.chat_tools.contains(&"open_app") {
            return context;
        }
        // Provide launch locations only for apps named in this request. Tool
        // calls handle the full list and resolve live Windows registrations.
        let request = request.to_lowercase();
        let matching: Vec<_> = self
            .applications
            .iter()
            .filter(|app| {
                app.name.len() >= 4
                    && request
                        .match_indices(&app.name.to_lowercase())
                        .any(|(start, name)| {
                            !request[..start].ends_with(char::is_alphanumeric)
                                && !request[start + name.len()..].starts_with(char::is_alphanumeric)
                        })
            })
            .take(3)
            .collect();
        if !matching.is_empty() {
            context["matchingAppLocations"] = json!(matching);
        }
        context
    }
}

fn device() -> Device {
    let mut info = Device {
        os: std::env::consts::OS.to_owned(),
        architecture: std::env::consts::ARCH,
        windows_release: None,
        windows_build: None,
        processor: None,
        logical_processors: None,
        installed_ram_gib: None,
        display_adapters: Vec::new(),
    };
    #[cfg(windows)]
    windows_facts(&mut info);
    info
}

#[cfg(windows)]
fn windows_facts(info: &mut Device) {
    use std::ptr;
    use windows_sys::Win32::{
        Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW},
        System::{
            Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY},
            SystemInformation::{
                GetNativeSystemInfo, GetPhysicallyInstalledSystemMemory, SYSTEM_INFO,
            },
        },
    };

    fn registry(key: &str, name: &str) -> Option<String> {
        let key: Vec<u16> = key.encode_utf16().chain(Some(0)).collect();
        let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let mut value = [0u16; 256];
        let mut bytes = std::mem::size_of_val(&value) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
                ptr::null_mut(),
                value.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        (status == 0).then(|| label(&value)).flatten()
    }

    fn label(value: &[u16]) -> Option<String> {
        let length = value
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(value.len());
        let name = String::from_utf16_lossy(&value[..length]).trim().to_owned();
        (!name.is_empty() && !name.chars().any(char::is_control)).then_some(name)
    }

    const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    info.windows_build = registry(VERSION, "CurrentBuildNumber");
    info.windows_release = registry(VERSION, "DisplayVersion");
    if let Some(product) = registry(VERSION, "ProductName") {
        let windows_11 = product.starts_with("Windows 10")
            && info
                .windows_build
                .as_deref()
                .and_then(|build| build.parse::<u32>().ok())
                .is_some_and(|build| build >= 22_000);
        info.os = if windows_11 {
            product.replacen("Windows 10", "Windows 11", 1)
        } else {
            product
        };
    }
    info.processor = registry(
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    );
    let mut system = SYSTEM_INFO::default();
    unsafe { GetNativeSystemInfo(&mut system) };
    info.logical_processors =
        (system.dwNumberOfProcessors > 0).then_some(system.dwNumberOfProcessors);
    let mut memory_kib = 0;
    if unsafe { GetPhysicallyInstalledSystemMemory(&mut memory_kib) } != 0 {
        info.installed_ram_gib = Some(memory_kib as f64 / (1024.0 * 1024.0));
    }
    let mut adapters = BTreeSet::new();
    for index in 0..32 {
        let mut display = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        if unsafe { EnumDisplayDevicesW(ptr::null(), index, &mut display, 0) } == 0 {
            break;
        }
        if let Some(name) = label(&display.DeviceString) {
            adapters.insert(name);
        }
    }
    info.display_adapters = adapters.into_iter().collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_inventory_is_available_without_inflating_every_prompt() {
        let scope = Scope {
            registered_apps: false,
            chat_app_tools: true,
            desktop_actions: false,
            approved: vec![AppLink {
                id: 1,
                name: "Example Editor".into(),
                path: "C:\\Example\\editor.exe".into(),
            }],
        };
        let catalog = Catalog::scan(&scope);
        assert_eq!(catalog.app_names(), vec!["Example Editor"]);
        let ordinary = catalog.prompt_context("How much RAM do I have?");
        assert!(ordinary["device"].is_object());
        assert!(!ordinary.to_string().contains("Example Editor"));
        let related = catalog.prompt_context("Where is Example Editor installed?");
        assert_eq!(related["matchingAppLocations"][0]["name"], "Example Editor");
    }
}
