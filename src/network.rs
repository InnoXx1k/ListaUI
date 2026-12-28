//! Network state and the list of Wi-Fi networks.

use std::ptr::null_mut;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::GetNetworkConnectivityHint;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::Networking::WinSock::*;
use windows::core::{GUID, HSTRING, PCWSTR};

#[derive(Clone, Copy, PartialEq)]
pub enum Connection {
    Wifi,
    Cable,
    Offline,
}

#[derive(Clone, PartialEq)]
pub struct Network {
    pub name: String,
    pub signal: u32,
    pub secured: bool,
    pub connected: bool,
    /// Name of the saved profile, if this computer has been connected before.
    pub profile: Option<String>,
}

#[derive(Clone, PartialEq)]
pub enum Networks {
    NoAdapter,
    TurnedOff,
    /// Since 24H2 Windows shows networks only to programs with access to location.
    LocationDenied,
    Failed(u32),
    Found(Vec<Network>),
}

pub fn connection() -> Connection {
    if Wifi::open().is_some_and(|wifi| wifi.connected) {
        return Connection::Wifi;
    }
    let mut hint = NL_NETWORK_CONNECTIVITY_HINT::default();
    let result = unsafe { GetNetworkConnectivityHint(&mut hint) };
    let level = hint.ConnectivityLevel;
    if result != NO_ERROR
        || level == NetworkConnectivityLevelHintNone
        || level == NetworkConnectivityLevelHintUnknown
    {
        Connection::Offline
    } else {
        Connection::Cable
    }
}

/// Asks Windows to look around; new networks show up within a few seconds.
pub fn scan() {
    if let Some(wifi) = Wifi::open() {
        unsafe { WlanScan(wifi.client, &wifi.adapter, None, None, None) };
    }
}

pub fn connect(profile: &str) {
    let Some(wifi) = Wifi::open() else {
        return;
    };
    let profile = HSTRING::from(profile);
    let parameters = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: wlan_connection_mode_profile,
        strProfile: PCWSTR(profile.as_ptr()),
        dot11BssType: dot11_BSS_type_any,
        ..Default::default()
    };
    unsafe { WlanConnect(wifi.client, &wifi.adapter, &parameters, None) };
}

pub fn networks() -> Networks {
    const RADIO_OFF: u32 = 0x8034_2002; // ERROR_NDIS_DOT11_POWER_STATE_INVALID
    let Some(wifi) = Wifi::open() else {
        return Networks::NoAdapter;
    };
    unsafe {
        let mut list = null_mut();
        let result = WlanGetAvailableNetworkList(wifi.client, &wifi.adapter, 0, None, &mut list);
        match WIN32_ERROR(result) {
            NO_ERROR => {}
            ERROR_ACCESS_DENIED => return Networks::LocationDenied,
            WIN32_ERROR(RADIO_OFF) => return Networks::TurnedOff,
            WIN32_ERROR(code) => return Networks::Failed(code),
        }
        let count = (*list).dwNumberOfItems as usize;
        let first = &raw const (*list).Network as *const WLAN_AVAILABLE_NETWORK;
        let found = std::slice::from_raw_parts(first, count)
            .iter()
            .map(network)
            .collect();
        WlanFreeMemory(list as *const _);
        Networks::Found(tidy(found))
    }
}

fn network(item: &WLAN_AVAILABLE_NETWORK) -> Network {
    let name = &item.dot11Ssid.ucSSID[..item.dot11Ssid.uSSIDLength as usize];
    let has_profile = item.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0;
    Network {
        name: String::from_utf8_lossy(name).into_owned(),
        signal: item.wlanSignalQuality,
        secured: item.bSecurityEnabled.as_bool(),
        connected: item.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
        profile: has_profile.then(|| {
            let end = item.strProfileName.iter().position(|&c| c == 0);
            String::from_utf16_lossy(&item.strProfileName[..end.unwrap_or(256)])
        }),
    }
}

/// Best networks first. Windows lists a saved network twice, hidden ones have no name.
fn tidy(mut networks: Vec<Network>) -> Vec<Network> {
    networks.retain(|network| !network.name.is_empty());
    networks.sort_by_key(|network| {
        let rank = (network.connected, network.profile.is_some(), network.signal);
        std::cmp::Reverse(rank)
    });
    let mut seen = std::collections::HashSet::new();
    networks.retain(|network| seen.insert(network.name.clone()));
    networks
}

/// Connection to the Wi-Fi service, for the first adapter.
struct Wifi {
    client: HANDLE,
    adapter: GUID,
    connected: bool,
}

impl Wifi {
    /// None without a Wi-Fi adapter.
    fn open() -> Option<Self> {
        unsafe {
            let (mut version, mut client) = (0, HANDLE::default());
            if WlanOpenHandle(2, None, &mut version, &mut client) != 0 {
                return None;
            }
            let mut wifi = Self {
                client,
                adapter: GUID::zeroed(),
                connected: false,
            };
            let mut list = null_mut();
            if WlanEnumInterfaces(client, None, &mut list) != 0 {
                return None;
            }
            let found = (*list).dwNumberOfItems > 0;
            if found {
                let adapter = &(*list).InterfaceInfo[0];
                wifi.adapter = adapter.InterfaceGuid;
                wifi.connected = adapter.isState == wlan_interface_state_connected;
            }
            WlanFreeMemory(list as *const _);
            found.then_some(wifi)
        }
    }
}

impl Drop for Wifi {
    fn drop(&mut self) {
        unsafe { WlanCloseHandle(self.client, None) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(name: &str, signal: u32, connected: bool, saved: bool) -> Network {
        Network {
            name: name.into(),
            signal,
            secured: true,
            connected,
            profile: saved.then(|| name.into()),
        }
    }

    #[test]
    fn saved_duplicates_and_hidden_networks() {
        let list = tidy(vec![
            network("", 90, false, false),
            network("Strong", 80, false, false),
            network("Home", 50, false, false),
            network("Home", 50, true, true),
        ]);
        let names: Vec<_> = list.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["Home", "Strong"]);
        assert!(list[0].connected && list[0].profile.is_some());
    }
}
