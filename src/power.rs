//! The battery saver. Programs cannot turn it on directly, but they can change
//! from how many percent Windows turns it on by itself.

use crate::lang::t;
use crate::settings;
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{E_FAIL, HLOCAL, LocalFree, WIN32_ERROR};
use windows::Win32::System::Power::*;
use windows::core::{Error, GUID, Result};

const FILE: &str = "saver.json";
static GROUP: GUID = GUID::from_u128(0xDE830923_A562_41AF_A086_E3A2C6BAD2DA);
static THRESHOLD: GUID = GUID::from_u128(0xE69653CA_CF7F_4F05_AA73_CB833FA90AD4);

/// The threshold that the user had before.
#[derive(Default, Serialize, Deserialize)]
struct Before(Option<u32>);

pub fn is_saving() -> Result<bool> {
    let status = status()?;
    if status.ACLineStatus == 1 {
        // On the charger the saver is off, so everything returns as it was.
        restore()?;
    }
<<<<<<< HEAD
    Ok(status.SystemStatusFlag == 1)
=======
    // Windows announces the saver late and not in all versions, but it always
    // turns it on below the threshold.
    let below = status.ACLineStatus == 0 && u32::from(status.BatteryLifePercent) <= threshold()?;
    Ok(status.SystemStatusFlag == 1 || below)
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
}

pub fn save(on: bool) -> Result<()> {
    let status = status()?;
    if status.ACLineStatus == 1 {
        return Err(Error::new(E_FAIL, t("spořič funguje jen bez nabíječky")));
    }
    let Before(before) = settings::load(FILE)?;
    let before = match before {
        Some(before) => before,
        None => threshold()?,
    };
    if !on && u32::from(status.BatteryLifePercent) > before {
        return restore();
    }
    settings::save(FILE, &Before(Some(before)))?;
    set_threshold(if on { 100 } else { 0 })
}

fn restore() -> Result<()> {
    let Before(before) = settings::load(FILE)?;
    if let Some(before) = before {
        set_threshold(before)?;
        settings::save(FILE, &Before(None))?;
    }
    Ok(())
}

/// Fails without a battery.
fn status() -> Result<SYSTEM_POWER_STATUS> {
    const NO_BATTERY: u8 = 128;
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status)? };
    if status.BatteryFlag & NO_BATTERY != 0 {
        return Err(Error::empty());
    }
    Ok(status)
}

/// The power plan in use.
fn plan() -> Result<GUID> {
    let mut plan = std::ptr::null_mut();
    unsafe {
        PowerGetActiveScheme(None, &mut plan).ok()?;
        let copy = *plan;
        LocalFree(Some(HLOCAL(plan.cast())));
        Ok(copy)
    }
}

fn threshold() -> Result<u32> {
    let mut value = 0;
    let (plan, group, setting) = (plan()?, Some(&raw const GROUP), Some(&raw const THRESHOLD));
    let result = unsafe { PowerReadDCValueIndex(None, Some(&plan), group, setting, &mut value) };
    WIN32_ERROR(result).ok()?;
    Ok(value)
}

fn set_threshold(percent: u32) -> Result<()> {
    let (plan, group, setting) = (plan()?, Some(&raw const GROUP), Some(&raw const THRESHOLD));
    unsafe {
        let result = PowerWriteDCValueIndex(None, &plan, group, setting, percent);
        WIN32_ERROR(result).ok()?;
        PowerSetActiveScheme(None, Some(&plan)).ok()
    }
}
