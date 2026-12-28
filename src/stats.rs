//! Processor, memory, graphics, disk, network traffic and battery.

use crate::gpu::{Gpu, Shares};
use crate::settings::Meter;
use std::time::Instant;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::{Result, w};

#[derive(Clone, Copy, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
    pub plugged_in: bool,
    /// The battery saver of Windows is on.
    pub saving: bool,
    /// Until it runs out, as Windows expects. None when plugged in.
    pub minutes_left: Option<u32>,
}

/// Bytes received and sent, per second or in total.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Traffic {
    pub down: u64,
    pub up: u64,
}

impl Traffic {
    pub fn texts(&self) -> [String; 2] {
        [("↓", self.down), ("↑", self.up)]
            .map(|(arrow, value)| format!("{arrow} {}/s", bytes(value as f32)))
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub struct Load {
    pub processor: u8,
    pub memory: u8,
    /// None without a graphics driver.
    pub graphics: Option<u8>,
    /// How full the system disk is.
    pub disk: u8,
    pub traffic: Traffic,
}

impl Load {
    /// Percent; the network has none.
    pub fn percent(&self, meter: Meter) -> Option<u8> {
        match meter {
            Meter::Processor => Some(self.processor),
            Meter::Memory => Some(self.memory),
            Meter::Graphics => self.graphics,
            Meter::Disk => Some(self.disk),
            Meter::Network => None,
        }
    }

    pub fn text(&self, meter: Meter) -> String {
        match (meter, self.percent(meter)) {
            (Meter::Network, _) => self.traffic.texts().join("\n"),
            (_, Some(percent)) => format!("{percent} %"),
            (_, None) => "–".into(),
        }
    }
}

/// "1,2 GB"
pub fn bytes(value: f32) -> String {
    let (value, unit) = match value {
        1e9.. => (value / 1e9, "GB"),
        1e6.. => (value / 1e6, "MB"),
        _ => (value / 1e3, "kB"),
    };
    let digits = if value < 10.0 && unit != "kB" { 1 } else { 0 };
    format!("{value:.digits$} {unit}").replace('.', ",")
}

/// Everything about the load that needs to remember the last reading.
pub struct Loads {
    processor: Processor,
    gpu: Option<Gpu>,
    /// Bytes so far, None before the first reading.
    traffic: Option<(Traffic, Instant)>,
    /// Which programs use the graphics card.
    pub graphics_shares: Shares,
}

impl Loads {
    pub fn new() -> Self {
        Self {
            processor: Processor::default(),
            gpu: Gpu::open(),
            traffic: None,
            graphics_shares: Shares::default(),
        }
    }

    pub fn read(&mut self) -> Result<Load> {
        let graphics = self.gpu.as_mut().map(Gpu::read);
        let (graphics, shares) = graphics.unzip();
        self.graphics_shares = shares.unwrap_or_default();
        Ok(Load {
            processor: self.processor.read_percent()?,
            memory: memory_percent()?,
            graphics,
            disk: disk_percent()?,
            traffic: self.traffic()?,
        })
    }

    fn traffic(&mut self) -> Result<Traffic> {
        let (total, now) = (total_traffic()?, Instant::now());
        let before = self.traffic.replace((total, now));
        Ok(before.map_or(Traffic::default(), |(old, time)| {
            // An unplugged adapter takes its bytes away.
            let speed = |new: u64, old: u64| {
                (new.saturating_sub(old) as f32 / (now - time).as_secs_f32()) as u64
            };
            Traffic {
                down: speed(total.down, old.down),
                up: speed(total.up, old.up),
            }
        }))
    }
}

/// Of all network cards since they were connected.
fn total_traffic() -> Result<Traffic> {
    const HARDWARE: u8 = 1;
    unsafe {
        let mut table = std::ptr::null_mut();
        GetIfTable2(&mut table).ok()?;
        let count = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), count);
        let hardware =
            |row: &&MIB_IF_ROW2| row.InterfaceAndOperStatusFlags._bitfield & HARDWARE != 0;
        let mut total = Traffic::default();
        for row in rows.iter().filter(hardware) {
            total.down += row.InOctets;
            total.up += row.OutOctets;
        }
        FreeMibTable(table as *const _);
        Ok(total)
    }
}

/// Processor load is the busy share of the time since the last reading.
#[derive(Default)]
struct Processor {
    idle: u64,
    total: u64,
}

impl Processor {
    fn read_percent(&mut self) -> Result<u8> {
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

fn memory_percent() -> Result<u8> {
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut memory)? };
    Ok(memory.dwMemoryLoad as u8)
}

/// How full the system disk is.
fn disk_percent() -> Result<u8> {
    let (mut total, mut free) = (0, 0);
    // The root of the current drive would depend on where the bar was started.
    unsafe { GetDiskFreeSpaceExW(w!("C:\\"), None, Some(&mut total), Some(&mut free))? };
    Ok(((total - free) * 100 / total.max(1)) as u8)
}

/// None on computers without a battery.
pub fn battery() -> Result<Option<Battery>> {
    const CHARGING: u8 = 8;
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    let mut power = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut power)? };
    if power.BatteryFlag & NO_BATTERY != 0 || power.BatteryLifePercent == UNKNOWN {
        return Ok(None);
    }
    Ok(Some(Battery {
        percent: power.BatteryLifePercent,
        charging: power.BatteryFlag & CHARGING != 0,
        plugged_in: power.ACLineStatus == 1,
        saving: power.SystemStatusFlag == 1,
        minutes_left: Some(power.BatteryLifeTime)
            .filter(|seconds| *seconds != u32::MAX)
            .map(|seconds| seconds / 60),
    }))
}
