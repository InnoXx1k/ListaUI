//! Light and dark look of Windows and of programs.

use crate::registry;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
const PROGRAMS: PCWSTR = w!("AppsUseLightTheme");
const WINDOWS: PCWSTR = w!("SystemUsesLightTheme");

pub fn is_dark() -> Result<bool> {
    Ok(registry::read_number(KEY, PROGRAMS)? == 0)
}

pub fn set_dark(dark: bool) -> Result<()> {
    for name in [PROGRAMS, WINDOWS] {
        registry::write_number(KEY, name, u32::from(!dark))?;
    }
    // Programs repaint themselves after this message.
    let area = w!("ImmersiveColorSet");
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(area.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            None,
        )
    };
    Ok(())
}
