//! Details that a battery tells about itself.

use crate::lang::{fill, t};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Foundation::{CloseHandle, E_FAIL, GENERIC_READ, HANDLE};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Power::*;
use windows::core::{Error, HSTRING, PCWSTR, Result};

/// All batteries of the computer together. Not every battery tells everything.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Details {
    /// Energy in mWh: now, when full, and when the battery was new.
    pub now: Option<u32>,
    pub full: Option<u32>,
    pub new: Option<u32>,
    /// Power in mW, positive when charging.
    pub power: Option<i32>,
    /// How many times it was charged.
    pub cycles: Option<u32>,
}

impl Details {
    /// How much of the original capacity is left. A fresh battery can hold
    /// a little more than it promises.
    pub fn health(&self) -> Option<u32> {
        let (full, new) = (self.full? as u64, self.new? as u64);
        Some((full * 100 / new).min(100) as u32)
    }

    /// Minutes until fully charged at the current speed.
    pub fn minutes_to_full(&self) -> Option<u32> {
        let power = self.power.filter(|power| *power > 0)? as u64;
        let missing = self.full?.checked_sub(self.now?)? as u64;
        Some((missing * 60 / power) as u32)
    }

    fn with(self, other: Self) -> Self {
        fn sum<T: std::ops::Add<Output = T>>(a: Option<T>, b: Option<T>) -> Option<T> {
            Some(a? + b?)
        }
        Self {
            now: sum(self.now, other.now),
            full: sum(self.full, other.full),
            new: sum(self.new, other.new),
            power: sum(self.power, other.power),
            cycles: self.cycles.max(other.cycles),
        }
    }
}

pub fn read() -> Result<Details> {
    let mut batteries = Vec::new();
    for path in paths()? {
        let device = unsafe {
            CreateFileW(
                &HSTRING::from(path),
                GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )?
        };
        let details = details(device);
        unsafe { CloseHandle(device)? };
        batteries.extend(details?);
    }
    batteries
        .into_iter()
        .reduce(Details::with)
        .ok_or_else(|| Error::new(E_FAIL, t("Baterie o sobě nic neříká")))
}

/// Devices that Windows lists as batteries.
fn paths() -> Result<Vec<String>> {
    let check = |result: CONFIGRET| match result {
        CR_SUCCESS => Ok(()),
        error => Err(Error::new(
            E_FAIL,
            fill(t("Chyba zařízení {}"), &[&error.0]),
        )),
    };
    let present = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    let mut length = 0;
    let mut buffer;
    unsafe {
        let class = &GUID_DEVICE_BATTERY;
        check(CM_Get_Device_Interface_List_SizeW(
            &mut length,
            class,
            PCWSTR::null(),
            present,
        ))?;
        buffer = vec![0u16; length as usize];
        check(CM_Get_Device_Interface_ListW(
            class,
            PCWSTR::null(),
            &mut buffer,
            present,
        ))?;
    }
    Ok(buffer
        .split(|letter| *letter == 0)
        .filter(|path| !path.is_empty())
        .map(String::from_utf16_lossy)
        .collect())
}

/// None for an empty slot and for batteries that do not run the computer.
fn details(device: HANDLE) -> Result<Option<Details>> {
    let wait = 0u32;
    // Fails when the battery is taken out.
    let Ok(tag) = ask::<_, u32>(device, IOCTL_BATTERY_QUERY_TAG, &wait) else {
        return Ok(None);
    };
    let query = BATTERY_QUERY_INFORMATION {
        BatteryTag: tag,
        InformationLevel: BatteryInformation,
        AtRate: 0,
    };
    let about: BATTERY_INFORMATION = ask(device, IOCTL_BATTERY_QUERY_INFORMATION, &query)?;
    if about.Capabilities & BATTERY_SYSTEM_BATTERY == 0 {
        return Ok(None);
    }
    let query = BATTERY_WAIT_STATUS {
        BatteryTag: tag,
        ..Default::default()
    };
    let status: BATTERY_STATUS = ask(device, IOCTL_BATTERY_QUERY_STATUS, &query)?;
    Ok(Some(known(&about, &status)))
}

/// Leaves out what the battery does not know.
fn known(about: &BATTERY_INFORMATION, status: &BATTERY_STATUS) -> Details {
    let cycles = Some(about.CycleCount).filter(|cycles| *cycles > 0);
    // Such a battery has its own units instead of watts.
    if about.Capabilities & BATTERY_CAPACITY_RELATIVE != 0 {
        return Details {
            cycles,
            ..Default::default()
        };
    }
    let energy =
        |value: u32| Some(value).filter(|value| *value != 0 && *value != BATTERY_UNKNOWN_CAPACITY);
    Details {
        now: energy(status.Capacity),
        full: energy(about.FullChargedCapacity),
        new: energy(about.DesignedCapacity),
        power: Some(status.Rate).filter(|rate| *rate as u32 != BATTERY_UNKNOWN_RATE),
        cycles,
    }
}

fn ask<Q, A: Default>(device: HANDLE, code: u32, question: &Q) -> Result<A> {
    let mut answer = A::default();
    let mut length = 0;
    unsafe {
        DeviceIoControl(
            device,
            code,
            Some(&raw const *question as *const _),
            size_of::<Q>() as u32,
            Some(&raw mut answer as *mut _),
            size_of::<A>() as u32,
            Some(&mut length),
            None,
        )?;
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_values_are_left_out() {
        let about = BATTERY_INFORMATION {
            DesignedCapacity: 50_000,
            FullChargedCapacity: 40_000,
            ..Default::default()
        };
        let mut status = BATTERY_STATUS {
            Capacity: 30_000,
            Rate: 20_000,
            ..Default::default()
        };
        let battery = known(&about, &status);
        assert_eq!(battery.health(), Some(80));
        assert_eq!(battery.minutes_to_full(), Some(30));
        assert_eq!(battery.cycles, None);

        status.Rate = BATTERY_UNKNOWN_RATE as i32;
        status.Capacity = BATTERY_UNKNOWN_CAPACITY;
        let battery = known(&about, &status);
        assert_eq!((battery.power, battery.now), (None, None));
        assert_eq!(battery.minutes_to_full(), None);
    }
}
