//! Native WLAN discovery and explicit actions from the dock's Wi-Fi panel.
use crate::{
    dock_system::visible_dock,
    windows_dock::{anchored_panel_open, AnchoredPanel},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    ffi::c_void,
    ptr::{addr_of, null, null_mut},
};
use tauri::WebviewWindow;
use windows_sys::Win32::{
    Foundation::{ERROR_ACCESS_DENIED, ERROR_NDIS_DOT11_POWER_STATE_INVALID, HANDLE},
    NetworkManagement::WiFi::{
        dot11_BSS_type_infrastructure, wlan_connection_mode_discovery_unsecure,
        wlan_connection_mode_profile, wlan_interface_state_connected, WlanCloseHandle, WlanConnect,
        WlanDisconnect, WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList,
        WlanOpenHandle, WlanScan, WLAN_AVAILABLE_NETWORK, WLAN_AVAILABLE_NETWORK_CONNECTED,
        WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO,
    },
};

struct Wlan(HANDLE);

impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.0, null());
        }
    }
}

struct WlanBuffer<T>(*mut T);

impl<T> Drop for WlanBuffer<T> {
    fn drop(&mut self) {
        unsafe {
            WlanFreeMemory(self.0.cast::<c_void>());
        }
    }
}

impl Wlan {
    fn open() -> Result<Self, u32> {
        let mut handle = null_mut();
        let mut negotiated = 0;
        let status = unsafe { WlanOpenHandle(2, null(), &mut negotiated, &mut handle) };
        if status != 0 {
            return Err(status);
        }
        Ok(Self(handle))
    }

    fn interface(&self) -> Result<Option<WLAN_INTERFACE_INFO>, u32> {
        let mut list = null_mut();
        let status = unsafe { WlanEnumInterfaces(self.0, null(), &mut list) };
        if status != 0 {
            return Err(status);
        }
        if list.is_null() {
            return Ok(None);
        }
        let _owned = WlanBuffer(list);
        let interfaces = unsafe {
            std::slice::from_raw_parts(
                addr_of!((*list).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>(),
                (*list).dwNumberOfItems as usize,
            )
        };
        Ok(interfaces
            .iter()
            .find(|row| row.isState == wlan_interface_state_connected)
            .or_else(|| interfaces.first())
            .copied())
    }

    fn networks(
        &self,
        interface: &WLAN_INTERFACE_INFO,
    ) -> Result<Vec<(Network, WLAN_AVAILABLE_NETWORK)>, u32> {
        let mut list = null_mut();
        let status = unsafe {
            WlanGetAvailableNetworkList(self.0, &interface.InterfaceGuid, 0, null(), &mut list)
        };
        if status != 0 {
            return Err(status);
        }
        if list.is_null() {
            return Ok(Vec::new());
        }
        let _owned = WlanBuffer(list);
        let rows = unsafe {
            std::slice::from_raw_parts(
                addr_of!((*list).Network).cast::<WLAN_AVAILABLE_NETWORK>(),
                (*list).dwNumberOfItems.min(256) as usize,
            )
        };
        let mut networks: Vec<_> = rows
            .iter()
            .filter_map(|row| {
                let ssid = row
                    .dot11Ssid
                    .ucSSID
                    .get(..row.dot11Ssid.uSSIDLength as usize)?;
                if row.dot11BssType != dot11_BSS_type_infrastructure || ssid.is_empty() {
                    return None;
                }
                let name: String = String::from_utf8_lossy(ssid)
                    .chars()
                    .filter(|ch| !ch.is_control())
                    .collect();
                if name.trim().is_empty() {
                    return None;
                }
                let connected = row.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0;
                let saved = row.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0
                    && row.strProfileName[0] != 0;
                let secured = row.bSecurityEnabled != 0;
                let mut digest = Sha256::new();
                let guid = interface.InterfaceGuid;
                digest.update(guid.data1.to_le_bytes());
                digest.update(guid.data2.to_le_bytes());
                digest.update(guid.data3.to_le_bytes());
                digest.update(guid.data4);
                digest.update([ssid.len() as u8]);
                digest.update(ssid);
                digest.update([u8::from(secured)]);
                Some((
                    Network {
                        id: format!("{:x}", digest.finalize()),
                        name,
                        connected,
                        saved,
                        secured,
                        signal: row.wlanSignalQuality.min(100) as u8,
                        connectable: row.bNetworkConnectable != 0,
                    },
                    *row,
                ))
            })
            .collect();
        // Windows can return both a profile and a discovery row for the same
        // network. Keep the connected row, then prefer a usable saved profile.
        networks.sort_by_key(|(network, _)| {
            std::cmp::Reverse((
                network.connected,
                network.saved && network.connectable,
                network.connectable,
                network.signal,
            ))
        });
        let mut seen = HashSet::new();
        networks.retain(|(network, _)| seen.insert(network.id.clone()));
        networks.sort_by(|(first, _), (second, _)| {
            second
                .connected
                .cmp(&first.connected)
                .then_with(|| second.signal.cmp(&first.signal))
                .then_with(|| first.name.cmp(&second.name))
        });
        Ok(networks)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Availability {
    Available,
    LocationRequired,
    WifiOff,
    NoAdapter,
    Unavailable,
}

impl From<u32> for Availability {
    fn from(code: u32) -> Self {
        match code {
            ERROR_ACCESS_DENIED => Self::LocationRequired,
            ERROR_NDIS_DOT11_POWER_STATE_INVALID => Self::WifiOff,
            _ => Self::Unavailable,
        }
    }
}

#[derive(Serialize)]
struct Network {
    id: String,
    name: String,
    connected: bool,
    saved: bool,
    secured: bool,
    signal: u8,
    connectable: bool,
}

#[derive(Serialize)]
pub(crate) struct WifiList {
    availability: Availability,
    networks: Vec<Network>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "camelCase")]
pub(crate) enum WifiAction {
    Scan,
    Connect(String),
    Disconnect(String),
}

fn wifi_panel(window: &WebviewWindow) -> Result<(), String> {
    visible_dock(window)?;
    if !anchored_panel_open(window, AnchoredPanel::Wifi) {
        return Err("The Wi-Fi panel is closed".into());
    }
    Ok(())
}

fn read_wifi(window: &WebviewWindow, action: Option<WifiAction>) -> Result<WifiList, String> {
    wifi_panel(window)?;
    let unavailable = |availability| {
        Ok(WifiList {
            availability,
            networks: Vec::new(),
        })
    };
    let wlan = match Wlan::open() {
        Ok(handle) => handle,
        Err(code) => return unavailable(code.into()),
    };
    let interface = match wlan.interface() {
        Ok(Some(interface)) => interface,
        Ok(None) => return unavailable(Availability::NoAdapter),
        Err(code) => return unavailable(code.into()),
    };
    if matches!(action, Some(WifiAction::Scan)) {
        let result = unsafe { WlanScan(wlan.0, &interface.InterfaceGuid, null(), null(), null()) };
        if result != 0 {
            return unavailable(result.into());
        }
    }
    let networks = match wlan.networks(&interface) {
        Ok(networks) => networks,
        Err(code) => return unavailable(code.into()),
    };
    let target = match &action {
        Some(WifiAction::Connect(id) | WifiAction::Disconnect(id)) => Some(id),
        _ => None,
    };
    if let Some(id) = target {
        let (network, row) = networks
            .iter()
            .find(|(network, _)| &network.id == id)
            .ok_or("This network is no longer available")?;
        wifi_panel(window)?;
        let result = if matches!(action, Some(WifiAction::Disconnect(_))) {
            if !network.connected {
                return Err("The active network changed".into());
            }
            unsafe { WlanDisconnect(wlan.0, &interface.InterfaceGuid, null()) }
        } else if network.connected {
            0
        } else {
            if !network.connectable || network.secured && !network.saved {
                return Err("Use Windows Quick Settings to join this network".into());
            }
            let mut ssid = row.dot11Ssid;
            let parameters = WLAN_CONNECTION_PARAMETERS {
                wlanConnectionMode: if network.saved {
                    wlan_connection_mode_profile
                } else {
                    wlan_connection_mode_discovery_unsecure
                },
                strProfile: if network.saved {
                    row.strProfileName.as_ptr()
                } else {
                    null()
                },
                pDot11Ssid: if network.saved { null_mut() } else { &mut ssid },
                dot11BssType: dot11_BSS_type_infrastructure,
                ..Default::default()
            };
            unsafe { WlanConnect(wlan.0, &interface.InterfaceGuid, &parameters, null()) }
        };
        if result != 0 {
            return Err("Windows couldn't change the Wi-Fi connection".into());
        }
    }
    Ok(WifiList {
        availability: Availability::Available,
        networks: networks.into_iter().map(|(network, _)| network).collect(),
    })
}

#[tauri::command]
pub(crate) async fn dock_wifi(
    window: WebviewWindow,
    action: Option<WifiAction>,
) -> Result<WifiList, String> {
    wifi_panel(&window)?;
    tauri::async_runtime::spawn_blocking(move || read_wifi(&window, action))
        .await
        .map_err(|_| "Windows Wi-Fi is unavailable")?
}
