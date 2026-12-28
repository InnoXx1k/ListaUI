//! Wi-Fi, Bluetooth and the mobile hotspot for the quick settings.
//! Windows answers slowly, so all the talking happens on its own thread.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Networking::Connectivity::NetworkInformation;
use windows::Networking::NetworkOperators::*;
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::{Error, HSTRING, Result};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wireless {
    Wifi,
    Bluetooth,
    Hotspot,
}

/// None for what the computer does not have.
#[derive(Clone, Default, PartialEq)]
pub struct State {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub hotspot: Option<bool>,
    /// Paired Bluetooth devices, the connected ones first.
    pub devices: Vec<Device>,
    /// Why the last change did not work.
    pub error: Option<String>,
}

#[derive(Clone, PartialEq)]
pub struct Device {
    pub name: String,
    pub connected: bool,
}

impl State {
    pub fn of(&self, what: Wireless) -> Option<bool> {
        match what {
            Wireless::Wifi => self.wifi,
            Wireless::Bluetooth => self.bluetooth,
            Wireless::Hotspot => self.hotspot,
        }
    }
}

enum Command {
    Refresh,
    Set(Wireless, bool),
}

pub struct Quick {
    state: Arc<Mutex<State>>,
    commands: Sender<Command>,
}

impl Quick {
    pub fn start() -> Self {
        let state = Arc::new(Mutex::new(State::default()));
        let (commands, received) = channel();
        let shared = state.clone();
        std::thread::spawn(move || work(&shared, &received));
        Self { state, commands }
    }

    pub fn get(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    pub fn refresh(&self) {
        self.send(Command::Refresh);
    }

    /// The new state shows at once and is checked later.
    pub fn set(&self, what: Wireless, on: bool) {
        let mut state = self.state.lock().unwrap();
        let known = match what {
            Wireless::Wifi => &mut state.wifi,
            Wireless::Bluetooth => &mut state.bluetooth,
            Wireless::Hotspot => &mut state.hotspot,
        };
        *known = Some(on);
        self.send(Command::Set(what, on));
    }

    fn send(&self, command: Command) {
        self.commands
            .send(command)
            .expect("the thread runs as long as the bar");
    }
}

fn work(state: &Mutex<State>, commands: &Receiver<Command>) {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
        .ok()
        .expect("a new thread has no other mode");
    while let Ok(command) = commands.recv() {
        let mut error = None;
        for command in std::iter::once(command).chain(commands.try_iter()) {
            if let Command::Set(what, on) = command {
                error = set(what, on).err().map(|error| error.message());
            }
        }
        // What the computer does not have cannot be read either.
        let radio = |kind| radio(kind).and_then(|radio| Ok(radio.State()? == RadioState::On));
        let new = State {
            wifi: radio(RadioKind::WiFi).ok(),
            bluetooth: radio(RadioKind::Bluetooth).ok(),
            hotspot: hotspot().and_then(|hotspot| is_on(&hotspot)).ok(),
            devices: devices().unwrap_or_default(),
            error,
        };
        *state.lock().unwrap() = new;
    }
}

fn set(what: Wireless, on: bool) -> Result<()> {
    match what {
        Wireless::Wifi => set_radio(RadioKind::WiFi, on),
        Wireless::Bluetooth => set_radio(RadioKind::Bluetooth, on),
        Wireless::Hotspot => {
            let hotspot = hotspot()?;
            let result = if on {
                hotspot.StartTetheringAsync()?.join()?
            } else {
                hotspot.StopTetheringAsync()?.join()?
            };
            if result.Status()? != TetheringOperationStatus::Success {
                let text = result.AdditionalErrorMessage()?.to_string_lossy();
                return Err(Error::new(windows::Win32::Foundation::E_FAIL, text));
            }
            Ok(())
        }
    }
}

fn set_radio(kind: RadioKind, on: bool) -> Result<()> {
    if Radio::RequestAccessAsync()?.join()? != RadioAccessStatus::Allowed {
        return Err(Error::from(E_ACCESSDENIED));
    }
    let wanted = if on { RadioState::On } else { RadioState::Off };
    if radio(kind)?.SetStateAsync(wanted)?.join()? != RadioAccessStatus::Allowed {
        return Err(Error::from(E_ACCESSDENIED));
    }
    Ok(())
}

fn radio(kind: RadioKind) -> Result<Radio> {
    for radio in Radio::GetRadiosAsync()?.join()? {
        if radio.Kind()? == kind {
            return Ok(radio);
        }
    }
    Err(Error::empty())
}

/// Shares the connection that is in use now.
fn hotspot() -> Result<NetworkOperatorTetheringManager> {
    let connection = NetworkInformation::GetInternetConnectionProfile()?;
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&connection)
}

fn is_on(hotspot: &NetworkOperatorTetheringManager) -> Result<bool> {
    Ok(hotspot.TetheringOperationalState()? == TetheringOperationalState::On)
}

fn devices() -> Result<Vec<Device>> {
    let classic = |paired| BluetoothDevice::GetDeviceSelectorFromPairingState(paired);
    let low_energy = |paired| BluetoothLEDevice::GetDeviceSelectorFromPairingState(paired);
    let connected = BluetoothConnectionStatus::Connected;
    let in_use = [
        BluetoothDevice::GetDeviceSelectorFromConnectionStatus(connected)?,
        BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(connected)?,
    ];
    let mut connected = Vec::new();
    for selector in in_use {
        connected.extend(names(&selector)?);
    }
    let mut devices: Vec<Device> = Vec::new();
    for selector in [classic(true)?, low_energy(true)?] {
        for name in names(&selector)? {
            // Some devices use both kinds of Bluetooth.
            if !name.is_empty() && !devices.iter().any(|device| device.name == name) {
                devices.push(Device {
                    connected: connected.contains(&name),
                    name,
                });
            }
        }
    }
    devices.sort_by_key(|device| (!device.connected, device.name.to_lowercase()));
    Ok(devices)
}

fn names(selector: &HSTRING) -> Result<Vec<String>> {
    let found = DeviceInformation::FindAllAsyncAqsFilter(selector)?.join()?;
    found
        .into_iter()
        .map(|device| Ok(device.Name()?.to_string_lossy()))
        .collect()
}
