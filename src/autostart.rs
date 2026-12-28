//! Starting together with Windows. The installer turns it on.

use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

const KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("ListaUI");

pub fn is_on() -> bool {
    let user = HKEY_CURRENT_USER;
    unsafe { RegGetValueW(user, KEY, NAME, RRF_RT_REG_SZ, None, None, None) }.is_ok()
}

pub fn set(on: bool) -> Result<()> {
    if !on {
        return unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, NAME) }.ok();
    }
    let path = std::env::current_exe()?;
    let command = HSTRING::from(format!("\"{}\"", path.display()));
    // Two bytes for each letter and for the closing zero.
    let size = (command.len() as u32 + 1) * 2;
    let data = Some(command.as_ptr() as *const _);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, KEY, NAME, REG_SZ.0, data, size) }.ok()
}
