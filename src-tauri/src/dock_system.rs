//! Local taskbar indicators and Windows-owned system controls.
use crate::windows_dock::{anchored_panel_open, AnchoredPanel};
use serde::{Deserialize, Serialize};
use std::ptr::{addr_of, null, null_mut};
use std::{ffi::OsStr, path::Path, sync::Mutex};
use tauri::WebviewWindow;
use windows::{
    core::{IUnknown_Vtbl, Interface, GUID, HRESULT, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{
            eConsole, eMultimedia, eRender, AudioSessionStateExpired, ERole,
            Endpoints::IAudioEndpointVolume, IAudioSessionControl2, IAudioSessionManager2,
            IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
            DEVICE_STATE_ACTIVE,
        },
        System::Com::{
            CoCreateInstance, CoTaskMemFree,
            StructuredStorage::{PropVariantClear, PropVariantToStringAlloc},
            CLSCTX_INPROC_SERVER, STGM_READ,
        },
    },
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    NetworkManagement::{
        IpHelper::{
            FreeMibTable, GetIfTable2, IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211, MIB_IF_ROW2,
            MIB_IF_TABLE2,
        },
        Ndis::IfOperStatusUp,
    },
    System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{
        Input::KeyboardAndMouse::{VK_A, VK_CONTROL, VK_LWIN, VK_N, VK_V, VK_X},
        WindowsAndMessaging::IsWindowVisible,
    },
};

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Connection {
    Wifi,
    Ethernet,
    Disconnected,
    Unavailable,
}

fn connection() -> Connection {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = null_mut();
        if GetIfTable2(&mut table) != 0 || table.is_null() {
            return Connection::Unavailable;
        }
        let rows = std::slice::from_raw_parts(
            addr_of!((*table).Table).cast::<MIB_IF_ROW2>(),
            (*table).NumEntries as usize,
        );
        let mut kind = Connection::Disconnected;
        for row in rows {
            // Ignore virtual adapters, such as an inactive Wi-Fi Direct or VPN interface.
            if row.OperStatus != IfOperStatusUp
                || row.InterfaceAndOperStatusFlags._bitfield & 1 == 0
            {
                continue;
            }
            match row.Type {
                IF_TYPE_IEEE80211 => {
                    kind = Connection::Wifi;
                    break;
                }
                IF_TYPE_ETHERNET_CSMACD => kind = Connection::Ethernet,
                _ => {}
            }
        }
        FreeMibTable(table.cast());
        kind
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Status {
    network: Connection,
    battery_percent: Option<u8>,
    charging: bool,
}

#[tauri::command]
pub(crate) async fn dock_system_status(window: WebviewWindow) -> Result<Option<Status>, String> {
    crate::windows_dock::allowed(&window)?;
    let hwnd = window.hwnd().map_err(|error| error.to_string())?;
    if unsafe { IsWindowVisible(hwnd.0 as _) } == 0 {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || {
        crate::windows_dock::allowed(&window)?;
        let mut power = SYSTEM_POWER_STATUS::default();
        let has_battery = unsafe { GetSystemPowerStatus(&mut power) != 0 }
            && power.BatteryFlag != 255
            && power.BatteryFlag & 128 == 0;
        let status = Status {
            network: connection(),
            battery_percent: (has_battery && power.BatteryLifePercent <= 100)
                .then_some(power.BatteryLifePercent),
            charging: has_battery && power.BatteryFlag & 8 != 0,
        };
        crate::windows_dock::allowed(&window)?;
        Ok(Some(status))
    })
    .await
    .map_err(|_| "Windows could not read the dock indicators")?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SystemFlyout {
    QuickSettings,
    SoundOutput,
    SoundSettings,
    LocationSettings,
    Calendar,
    /// The Windows Start button's right-click menu (Win + X).
    PowerUser,
}

#[tauri::command]
pub(crate) fn dock_system_flyout(
    window: WebviewWindow,
    flyout: SystemFlyout,
) -> Result<(), String> {
    visible_dock(&window)?;
    // Shell shortcuts work without making its taskbar visible or clickable.
    let keys: &[u16] = match flyout {
        SystemFlyout::QuickSettings => &[VK_LWIN, VK_A],
        SystemFlyout::SoundOutput => &[VK_LWIN, VK_CONTROL, VK_V],
        SystemFlyout::SoundSettings => {
            return crate::windows_tools::shell_open(OsStr::new("ms-settings:sound"))
                .then_some(())
                .ok_or_else(|| "Windows couldn't open sound settings".into());
        }
        SystemFlyout::LocationSettings => {
            return crate::windows_tools::shell_open(OsStr::new("ms-settings:privacy-location"))
                .then_some(())
                .ok_or_else(|| "Windows couldn't open location settings".into());
        }
        SystemFlyout::Calendar => &[VK_LWIN, VK_N],
        SystemFlyout::PowerUser => &[VK_LWIN, VK_X],
    };
    crate::windows_tools::press_keys(keys)
}

pub(crate) fn visible_dock(window: &WebviewWindow) -> Result<(), String> {
    crate::windows_dock::allowed(window)?;
    let hwnd = window.hwnd().map_err(|error| error.to_string())?;
    if unsafe { IsWindowVisible(hwnd.0 as _) } == 0 {
        return Err("The taskbar is hidden".into());
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub(crate) enum AudioChange {
    Volume(u8),
    Muted(bool),
}

#[derive(Serialize)]
pub(crate) struct AudioStatus {
    endpoint: String,
    name: String,
    volume: u8,
    muted: bool,
}

fn take_string(value: PWSTR) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let text = unsafe { value.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(value.0.cast())) };
    text
}

fn output_name(device: &IMMDevice) -> Option<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let mut value = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        let name = PropVariantToStringAlloc(&value).ok().and_then(take_string);
        let _ = PropVariantClear(&mut value);
        name.filter(|name| !name.trim().is_empty())
    }
}

fn default_output(devices: &IMMDeviceEnumerator) -> Result<IMMDevice, String> {
    unsafe { devices.GetDefaultAudioEndpoint(eRender, eMultimedia) }
        .map_err(|_| "No Windows sound output is available".into())
}

fn output_id(device: &IMMDevice) -> Result<String, String> {
    unsafe { device.GetId() }
        .ok()
        .and_then(take_string)
        .ok_or_else(|| "Windows couldn't identify the sound output".into())
}

fn percent(level: f32) -> u8 {
    (level * 100.0).round().clamp(0.0, 100.0) as u8
}

fn valid_change(change: &AudioChange) -> Result<(), String> {
    if matches!(change, AudioChange::Volume(value) if *value > 100) {
        return Err("Volume must be between 0 and 100".into());
    }
    Ok(())
}

async fn with_audio<T: Send + 'static>(
    window: WebviewWindow,
    check: fn(&WebviewWindow) -> Result<(), String>,
    work: impl FnOnce(&WebviewWindow, &IMMDeviceEnumerator) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    check(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _apartment =
            crate::start_apps::Apartment::enter().ok_or("Windows audio is unavailable")?;
        let devices: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER) }
                .map_err(|_| "Windows audio is unavailable")?;
        check(&window)?;
        work(&window, &devices)
    })
    .await
    .map_err(|_| "Windows audio is unavailable")?
}

static MASTER_VOLUME: Mutex<()> = Mutex::new(());

/// Voice device control (blocking): changes the default output's volume with
/// `level` (current percent → new percent) and/or its mute state. Setting a
/// level above zero also unmutes. Returns the new percent and mute state.
pub(crate) fn voice_volume(
    level: Option<&dyn Fn(u8) -> u8>,
    mute: Option<bool>,
) -> Result<(u8, bool), String> {
    let _apartment = crate::start_apps::Apartment::enter().ok_or("Windows audio is unavailable")?;
    let devices: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER) }
            .map_err(|_| "Windows audio is unavailable")?;
    let _volume_update = MASTER_VOLUME.lock().unwrap();
    let volume = endpoint_volume(&default_output(&devices)?)?;
    let read = || -> Result<u8, String> {
        unsafe { volume.GetMasterVolumeLevelScalar() }
            .map(percent)
            .map_err(|_| "Windows couldn't read the volume".into())
    };
    let mut mute = mute;
    if let Some(level) = level {
        let target = level(read()?).min(100);
        unsafe { volume.SetMasterVolumeLevelScalar(f32::from(target) / 100.0, null()) }
            .map_err(|_| "Windows couldn't change the sound output volume")?;
        if target > 0 && mute.is_none() {
            mute = Some(false);
        }
    }
    if let Some(mute) = mute {
        unsafe { volume.SetMute(mute, null()) }
            .map_err(|_| "Windows couldn't change the mute state")?;
    }
    let muted = unsafe { volume.GetMute() }
        .map_err(|_| "Windows couldn't read the mute state")?
        .as_bool();
    Ok((read()?, muted))
}

fn endpoint_volume(device: &IMMDevice) -> Result<IAudioEndpointVolume, String> {
    unsafe { device.Activate(CLSCTX_INPROC_SERVER, None) }
        .map_err(|_| "Windows couldn't access this sound output".into())
}

#[tauri::command]
pub(crate) async fn dock_audio(
    window: WebviewWindow,
    endpoint: Option<String>,
    change: Option<AudioChange>,
) -> Result<AudioStatus, String> {
    if let Some(change) = &change {
        valid_change(change)?;
    }
    with_audio(window, sound_panel, move |window, devices| {
        let _volume_update = change.as_ref().map(|_| MASTER_VOLUME.lock().unwrap());
        let device = default_output(devices)?;
        let current = output_id(&device)?;
        let volume = endpoint_volume(&device)?;
        sound_panel(window)?;
        if let Some(change) = change {
            if endpoint.as_deref() != Some(current.as_str()) {
                return Err(
                    "The active sound output changed. Try again on the current device.".into(),
                );
            }
            unsafe {
                match change {
                    AudioChange::Volume(value) => {
                        volume.SetMasterVolumeLevelScalar(f32::from(value) / 100.0, null())
                    }
                    AudioChange::Muted(value) => volume.SetMute(value, null()),
                }
            }
            .map_err(|_| "Windows couldn't change the sound output volume")?;
        }
        let level = unsafe { volume.GetMasterVolumeLevelScalar() }
            .map_err(|_| "Windows couldn't read the volume")?;
        let muted = unsafe { volume.GetMute() }
            .map_err(|_| "Windows couldn't read the mute state")?
            .as_bool();
        Ok(AudioStatus {
            endpoint: current,
            name: output_name(&device).unwrap_or_else(|| "Default output".into()),
            volume: percent(level),
            muted,
        })
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct VolumeFeedback {
    endpoint: String,
    volume: u8,
    muted: bool,
}

#[tauri::command]
pub(crate) async fn dock_audio_adjust(
    window: WebviewWindow,
    delta: i16,
) -> Result<VolumeFeedback, String> {
    if delta == 0 || !(-30..=30).contains(&delta) {
        return Err("Volume adjustment must be between −30 and 30".into());
    }
    with_audio(window, visible_dock, move |window, devices| {
        let _volume_update = MASTER_VOLUME.lock().unwrap();
        visible_dock(window)?;
        let device = default_output(devices)?;
        let endpoint = output_id(&device)?;
        let volume = endpoint_volume(&device)?;
        let current = unsafe { volume.GetMasterVolumeLevelScalar() }
            .map_err(|_| "Windows couldn't read the volume")?;
        let level = (current + f32::from(delta) / 100.0).clamp(0.0, 1.0);
        if current != level {
            unsafe { volume.SetMasterVolumeLevelScalar(level, null()) }
                .map_err(|_| "Windows couldn't change the sound output volume")?;
        }
        let level = unsafe { volume.GetMasterVolumeLevelScalar() }
            .map_err(|_| "Windows couldn't read the volume")?;
        let muted = unsafe { volume.GetMute() }
            .map_err(|_| "Windows couldn't read the mute state")?
            .as_bool();
        Ok(VolumeFeedback {
            endpoint,
            volume: percent(level),
            muted,
        })
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct AudioOutput {
    id: String,
    name: String,
    selected: bool,
}

fn outputs(devices: &IMMDeviceEnumerator) -> Result<Vec<AudioOutput>, String> {
    let active = default_output(devices)
        .and_then(|device| output_id(&device))
        .ok();
    let devices = unsafe { devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }
        .map_err(|_| "Windows couldn't list sound outputs")?;
    let count = unsafe { devices.GetCount() }.map_err(|_| "Windows couldn't list sound outputs")?;
    let mut list: Vec<_> = (0..count)
        .filter_map(|index| {
            let device = unsafe { devices.Item(index) }.ok()?;
            let id = output_id(&device).ok()?;
            let selected = active.as_ref() == Some(&id);
            let name = output_name(&device).unwrap_or_else(|| "Sound output".into());
            Some(AudioOutput { id, name, selected })
        })
        .collect();
    list.sort_by(|first, second| {
        second
            .selected
            .cmp(&first.selected)
            .then_with(|| first.name.cmp(&second.name))
    });
    Ok(list)
}

// Windows exposes this COM ABI to its audio picker. Keep only the playback
// setter and leave a Shell fallback for systems that lack this interface.
windows::core::imp::define_interface!(
    PolicyConfig,
    PolicyConfigVtable,
    0xf8679f50_850a_41cf_9c72_430f290290c8
);
#[repr(C)]
pub struct PolicyConfigVtable {
    base: IUnknown_Vtbl,
    reserved: [usize; 10],
    set_default: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT,
}
const POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

fn switch_output(
    window: &WebviewWindow,
    devices: &IMMDeviceEnumerator,
    id: &str,
) -> Result<(), String> {
    let policy: PolicyConfig =
        unsafe { CoCreateInstance(&POLICY_CONFIG_CLIENT, None, CLSCTX_INPROC_SERVER) }.map_err(
            |_| "Windows couldn't switch outputs here. Open the Windows picker to select one.",
        )?;
    let old_console = unsafe { devices.GetDefaultAudioEndpoint(eRender, eConsole) }
        .ok()
        .and_then(|device| output_id(&device).ok());
    let set = |target: &str, role| unsafe {
        let target = HSTRING::from(target);
        (policy.vtable().set_default)(policy.as_raw(), PCWSTR(target.as_ptr()), role).ok()
    };
    sound_panel(window)?;
    let failure = "Windows couldn't switch outputs here. Open the Windows picker to select one.";
    set(id, eConsole).map_err(|_| failure)?;
    if set(id, eMultimedia).is_err() {
        if let Some(old_console) = old_console {
            let _ = set(&old_console, eConsole);
        }
        return Err(failure.into());
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn dock_audio_outputs(
    window: WebviewWindow,
    select: Option<String>,
) -> Result<Vec<AudioOutput>, String> {
    with_audio(window, sound_panel, move |window, devices| {
        let list = outputs(devices)?;
        let Some(id) = select else { return Ok(list) };
        let target = list
            .iter()
            .find(|output| output.id == id)
            .ok_or("This sound output is disconnected")?;
        if target.selected {
            return Ok(list);
        }
        switch_output(window, devices, &id)?;
        let updated = outputs(devices)?;
        if !updated
            .iter()
            .any(|output| output.selected && output.id == id)
        {
            return Err(
                "Windows hasn't confirmed the new output. Check the Windows picker.".into(),
            );
        }
        Ok(updated)
    })
    .await
}

#[derive(Deserialize)]
pub(crate) struct MixerChange {
    endpoint: String,
    session: String,
    change: AudioChange,
}

#[derive(Serialize)]
pub(crate) struct AudioMixer {
    endpoint: String,
    sessions: Vec<AudioSession>,
}

#[derive(Serialize)]
struct AudioSession {
    id: String,
    name: String,
    volume: u8,
    muted: bool,
}

fn process_name(pid: u32) -> Option<String> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut path = [0; 1024];
    let mut len = path.len() as u32;
    let ok = unsafe {
        let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        ok != 0
    };
    if !ok {
        return None;
    }
    Path::new(&String::from_utf16_lossy(&path[..len as usize]))
        .file_stem()?
        .to_str()
        .map(str::to_owned)
}

fn session_name(session: &IAudioSessionControl2) -> String {
    if unsafe { session.IsSystemSoundsSession() } == HRESULT(0) {
        return "System sounds".into();
    }
    let display = unsafe { session.GetDisplayName() }
        .ok()
        .and_then(take_string)
        .filter(|text| !text.trim().is_empty() && !text.starts_with('@'));
    display
        .or_else(|| {
            unsafe { session.GetProcessId() }
                .ok()
                .and_then(process_name)
        })
        .unwrap_or_else(|| "Audio session".into())
}

#[tauri::command]
pub(crate) async fn dock_audio_mixer(
    window: WebviewWindow,
    update: Option<MixerChange>,
) -> Result<AudioMixer, String> {
    if let Some(update) = &update {
        valid_change(&update.change)?;
    }
    with_audio(window, sound_panel, move |window, devices| {
        let device = default_output(devices)?;
        let endpoint = output_id(&device)?;
        if update
            .as_ref()
            .is_some_and(|update| update.endpoint != endpoint)
        {
            return Err("The active sound output changed. Try again on the current device.".into());
        }
        let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_INPROC_SERVER, None) }
            .map_err(|_| "Windows couldn't access this output's mixer")?;
        let list = unsafe { manager.GetSessionEnumerator() }
            .map_err(|_| "Windows couldn't load the volume mixer")?;
        let count =
            unsafe { list.GetCount() }.map_err(|_| "Windows couldn't load the volume mixer")?;
        let mut applied = false;
        let mut sessions = Vec::new();
        for index in 0..count {
            let Some((session, id, volume)) = (|| {
                let session = unsafe { list.GetSession(index) }.ok()?;
                if unsafe { session.GetState() }.ok()? == AudioSessionStateExpired {
                    return None;
                }
                let session = session.cast::<IAudioSessionControl2>().ok()?;
                let id = unsafe { session.GetSessionInstanceIdentifier() }
                    .ok()
                    .and_then(take_string)?;
                let volume = session.cast::<ISimpleAudioVolume>().ok()?;
                Some((session, id, volume))
            })() else {
                continue;
            };
            if let Some(update) = update.as_ref().filter(|update| update.session == id) {
                sound_panel(window)?;
                unsafe {
                    match update.change {
                        AudioChange::Volume(value) => {
                            volume.SetMasterVolume(f32::from(value) / 100.0, null())
                        }
                        AudioChange::Muted(value) => volume.SetMute(value, null()),
                    }
                }
                .map_err(|_| "Windows couldn't change this app's volume")?;
                applied = true;
            }
            if let (Ok(level), Ok(muted)) = unsafe { (volume.GetMasterVolume(), volume.GetMute()) }
            {
                sessions.push(AudioSession {
                    id,
                    name: session_name(&session),
                    volume: percent(level),
                    muted: muted.as_bool(),
                });
            }
        }
        if update.is_some() && !applied {
            return Err("This app's audio session has ended".into());
        }
        sessions.sort_by(|first, second| {
            first
                .name
                .cmp(&second.name)
                .then_with(|| first.id.cmp(&second.id))
        });
        Ok(AudioMixer { endpoint, sessions })
    })
    .await
}

fn sound_panel(window: &WebviewWindow) -> Result<(), String> {
    visible_dock(window)?;
    if !anchored_panel_open(window, AnchoredPanel::Sound) {
        return Err("The sound panel is closed".into());
    }
    Ok(())
}
