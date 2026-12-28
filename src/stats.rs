//! Processor, memory, disk and battery.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::{Result, w};

#[derive(Clone, Copy, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

/// Processor load is the busy share of the time since the last reading.
#[derive(Default)]
pub struct Processor {
    idle: u64,
    total: u64,
}

impl Processor {
    pub fn read_percent(&mut self) -> Result<u8> {
        let (mut idle, mut kernel, mut user) = Default::default();
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user))? };
        // Windows counts idle time as part of kernel time.
        let (idle, total) = (ticks(idle), ticks(kernel) + ticks(user));
        let (idle_passed, passed) = (idle - self.idle, total - self.total);
        (self.idle, self.total) = (idle, total);
        Ok(100 - (idle_passed * 100 / passed.max(1)).min(100) as u8)
    }
}

fn ticks(time: FILETIME) -> u64 {
    (time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64
}

pub fn memory_percent() -> Result<u8> {
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut memory)? };
    Ok(memory.dwMemoryLoad as u8)
}

/// How full the system disk is.
pub fn disk_percent() -> Result<u8> {
    let (mut total, mut free) = (0, 0);
    // The root of the current drive would depend on where the bar was started.
    unsafe { GetDiskFreeSpaceExW(w!("C:\\"), None, Some(&mut total), Some(&mut free))? };
    Ok(((total - free) * 100 / total.max(1)) as u8)
}

/// None on computers without a battery.
pub fn battery() -> Result<Option<Battery>> {
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    let mut power = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut power)? };
    if power.BatteryFlag & NO_BATTERY != 0 || power.BatteryLifePercent == UNKNOWN {
        return Ok(None);
    }
    Ok(Some(Battery {
        percent: power.BatteryLifePercent,
        charging: power.ACLineStatus == 1,
    }))
}
