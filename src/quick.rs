//! What the quick settings turn on and off, from Wi-Fi to HDR.
//! Windows answers slowly, so all the talking happens on its own thread.

use crate::displays::{self, Projection, Rates};
use crate::{devices, focus, night_light, power, sound, theme};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Networking::Connectivity::NetworkInformation;
use windows::Networking::NetworkOperators::*;
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::{Error, HSTRING, Result};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    Wifi,
    Bluetooth,
    Hotspot,
    Airplane,
    /// Do not disturb.
    Focus,
    NightLight,
    Saver,
    Microphone,
    /// Dark look of Windows and programs.
    Dark,
    Hdr,
}

impl Part {
    const ALL: [Part; 10] = [
        Part::Wifi,
        Part::Bluetooth,
        Part::Hotspot,
        Part::Airplane,
        Part::Focus,
        Part::NightLight,
        Part::Saver,
        Part::Microphone,
        Part::Dark,
        Part::Hdr,
    ];
}

#[derive(Clone, Default, PartialEq)]
pub struct State {
    /// Only parts that the computer has.
    parts: Vec<(Part, bool)>,
    /// Paired Bluetooth devices, the connected ones first.
    pub devices: Vec<Device>,
    /// How many times per second the main screen can draw.
    pub rates: Rates,
    /// How the picture is shared between the screens.
    pub projection: Option<Projection>,
    /// Why the last change did not work.
    pub error: Option<String>,
}

#[derive(Clone, PartialEq)]
pub struct Device {
    pub name: String,
    pub connected: bool,
    /// Percent, None when the device does not tell.
    pub battery: Option<u8>,
}

impl State {
    /// None for what the computer does not have.
    pub fn of(&self, part: Part) -> Option<bool> {
        let mut parts = self.parts.iter();
        parts.find(|(known, _)| *known == part).map(|(_, on)| *on)
    }
}

enum Command {
    Refresh,
    Set(Part, bool),
    SetRate(u32),
    Project(Projection),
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
    pub fn set(&self, part: Part, on: bool) {
        let mut state = self.state.lock().unwrap();
        for (known, is_on) in &mut state.parts {
            if *known == part {
                *is_on = on;
            }
        }
        self.send(Command::Set(part, on));
    }

    pub fn set_rate(&self, rate: u32) {
        self.send(Command::SetRate(rate));
    }

    pub fn project(&self, projection: Projection) {
        self.send(Command::Project(projection));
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
    let mut radios = Radios::default();
<<<<<<< HEAD
=======
    let mut wanted = Wanted::default();
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
    while let Ok(command) = commands.recv() {
        let mut error = None;
        for command in std::iter::once(command).chain(commands.try_iter()) {
            let result = match command {
                Command::Refresh => continue,
<<<<<<< HEAD
                Command::Set(part, on) => set(part, on, &mut radios),
=======
                Command::Set(part, on) => {
                    let result = set(part, on, &mut radios);
                    match result {
                        Ok(()) => wanted.add(part, on),
                        Err(_) => wanted.forget(part),
                    }
                    result
                }
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
                Command::SetRate(rate) => displays::set_rate(rate),
                Command::Project(projection) => displays::project(projection),
            };
            error = result.err().map(|error| error.message());
        }
        // What the computer does not have cannot be read either.
        let parts = Part::ALL.into_iter();
<<<<<<< HEAD
        let parts = parts.filter_map(|part| Some((part, is_on(part).ok()?)));
=======
        let parts = parts.filter_map(|part| Some((part, wanted.check(part, is_on(part).ok()?))));
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        let new = State {
            parts: parts.collect(),
            devices: devices().unwrap_or_default(),
            rates: displays::rates().unwrap_or_default(),
            projection: displays::projection().ok(),
            error,
        };
        *state.lock().unwrap() = new;
    }
}

<<<<<<< HEAD
=======
/// Windows needs a while for some changes and still reports the old state.
/// Until then the tiles show what the user chose.
#[derive(Default)]
struct Wanted(Vec<(Part, bool, Instant)>);

impl Wanted {
    fn add(&mut self, part: Part, on: bool) {
        self.forget(part);
        self.0.push((part, on, Instant::now()));
    }

    fn forget(&mut self, part: Part) {
        self.0.retain(|(known, ..)| *known != part);
    }

    fn check(&mut self, part: Part, on: bool) -> bool {
        const LONGEST: Duration = Duration::from_secs(8);
        let known = self.0.iter().find(|(known, ..)| *known == part);
        match known.copied() {
            Some((_, wanted, since)) if wanted != on && since.elapsed() < LONGEST => wanted,
            Some(_) => {
                self.forget(part);
                on
            }
            None => on,
        }
    }
}

>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
fn is_on(part: Part) -> Result<bool> {
    match part {
        Part::Wifi => is_radio_on(&radio(RadioKind::WiFi)?),
        Part::Bluetooth => is_radio_on(&radio(RadioKind::Bluetooth)?),
        Part::Hotspot => {
            Ok(hotspot()?.TetheringOperationalState()? == TetheringOperationalState::On)
        }
        Part::Airplane => {
            let radios = radios()?;
            if radios.is_empty() {
                return Err(Error::empty());
            }
            for radio in &radios {
                if is_radio_on(radio)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Part::Focus => focus::is_on(),
        Part::NightLight => night_light::is_on(),
        Part::Saver => power::is_saving(),
        Part::Microphone => sound::is_microphone_on(),
        Part::Dark => theme::is_dark(),
        Part::Hdr => displays::is_hdr(),
    }
}

fn set(part: Part, on: bool, before: &mut Radios) -> Result<()> {
    match part {
        Part::Wifi => set_radio(&radio(RadioKind::WiFi)?, on),
        Part::Bluetooth => set_radio(&radio(RadioKind::Bluetooth)?, on),
        Part::Hotspot => {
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
        Part::Airplane => before.set_airplane(on),
        Part::Focus => focus::set(on),
        Part::NightLight => night_light::set(on),
        Part::Saver => power::save(on),
        Part::Microphone => sound::set_microphone(on),
        Part::Dark => theme::set_dark(on),
        Part::Hdr => displays::set_hdr(on),
    }
}

/// Names of the radios that were on before the airplane mode.
#[derive(Default)]
struct Radios(Vec<HSTRING>);

impl Radios {
    /// Windows offers no airplane mode to programs, only its radios one by one.
    fn set_airplane(&mut self, on: bool) -> Result<()> {
        let radios = radios()?;
        if on {
            self.0.clear();
            for radio in &radios {
                if is_radio_on(radio)? {
                    self.0.push(radio.Name()?);
                    set_radio(radio, false)?;
                }
            }
            return Ok(());
        }
        for radio in &radios {
            // Without that memory all of them come back.
            if self.0.is_empty() || self.0.contains(&radio.Name()?) {
                set_radio(radio, true)?;
            }
        }
        Ok(())
    }
}

fn set_radio(radio: &Radio, on: bool) -> Result<()> {
    if Radio::RequestAccessAsync()?.join()? != RadioAccessStatus::Allowed {
        return Err(Error::from(E_ACCESSDENIED));
    }
    let wanted = if on { RadioState::On } else { RadioState::Off };
    if radio.SetStateAsync(wanted)?.join()? != RadioAccessStatus::Allowed {
        return Err(Error::from(E_ACCESSDENIED));
    }
    Ok(())
}

fn radios() -> Result<Vec<Radio>> {
    Ok(Radio::GetRadiosAsync()?.join()?.into_iter().collect())
}

fn is_radio_on(radio: &Radio) -> Result<bool> {
    Ok(radio.State()? == RadioState::On)
}

fn radio(kind: RadioKind) -> Result<Radio> {
    for radio in radios()? {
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
    let batteries = devices::batteries()?;
    let mut devices: Vec<Device> = Vec::new();
    for selector in [classic(true)?, low_energy(true)?] {
        for name in names(&selector)? {
            // Some devices use both kinds of Bluetooth.
            if !name.is_empty() && !devices.iter().any(|device| device.name == name) {
                devices.push(Device {
                    connected: connected.contains(&name),
                    battery: batteries
                        .iter()
                        .find(|(known, _)| *known == name)
                        .map(|(_, percent)| *percent),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_state_waits_for_windows() {
        let mut wanted = Wanted::default();
        wanted.add(Part::Saver, true);
        assert!(wanted.check(Part::Saver, false));
        assert!(!wanted.check(Part::Wifi, false));
        // Windows has confirmed it, so later changes come from Windows.
        assert!(wanted.check(Part::Saver, true));
        assert!(!wanted.check(Part::Saver, false));
    }
}
