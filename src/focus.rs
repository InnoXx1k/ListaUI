//! Do not disturb. Windows has no documented way to turn it on; this is the
//! object that its own settings use.

use crate::apps::text;
use crate::notifications::Notification;
use crate::settings::{self, Settings};
use crate::system;
use std::fs::OpenOptions;
use std::io::Write;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{GUID, HRESULT, IUnknown, PCWSTR, PWSTR, Result, interface, w};

#[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: IUnknown {
    fn profile(&self, profile: *mut PWSTR) -> HRESULT;
    fn set_profile(&self, profile: PCWSTR) -> HRESULT;
}

const QUIET_HOURS: GUID = GUID::from_u128(0xF53321FA_34F8_4B7F_B9A3_361877CB94CF);
const OFF: &str = "Microsoft.QuietHoursProfile.Unrestricted";

pub fn is_on() -> Result<bool> {
    Ok(profile()? != OFF)
}

fn profile() -> Result<String> {
    unsafe {
        let settings: IQuietHoursSettings = CoCreateInstance(&QUIET_HOURS, None, CLSCTX_ALL)?;
        let mut profile = PWSTR::null();
        settings.profile(&mut profile).ok()?;
        text(profile)
    }
}

/// Only for the test version: who has sent something and what Windows said.
pub fn write_down(new: &[Notification], silent: &Result<bool>) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(settings::file("oznameni.txt")?)?;
    for one in new {
        let (time, profile) = (system::time_text(), profile());
        writeln!(file, "{time} {} silent: {silent:?} {profile:?}", one.app)?;
    }
    Ok(())
}

pub fn set(on: bool) -> Result<()> {
    unsafe {
        let settings: IQuietHoursSettings = CoCreateInstance(&QUIET_HOURS, None, CLSCTX_ALL)?;
        let profile = if on {
            // Alarms still ring and show themselves.
            w!("Microsoft.QuietHoursProfile.AlarmsOnly")
        } else {
            w!("Microsoft.QuietHoursProfile.Unrestricted")
        };
        settings.set_profile(profile).ok()
    }
}

/// Goes back to what the user had in Windows.
pub fn give_back(settings: &mut Settings) -> Result<()> {
    if let Some(quiet) = settings.windows_quiet.take() {
        set(quiet)?;
        settings.save()?;
    }
    Ok(())
}
