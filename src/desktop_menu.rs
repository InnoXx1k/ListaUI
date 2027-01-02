//! Our line in the menu of the desktop, there only while the bar runs. Windows
//! 11 shows it under "Show more options": its first menu takes only programs
//! from a signed package.

use crate::keys;
use crate::lang::t;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, PostThreadMessageW};
use windows::core::{HSTRING, PCWSTR, Result, w};

const KEY: PCWSTR = w!("Software\\Classes\\DesktopBackground\\Shell\\ListaUI");
const COMMAND: PCWSTR = w!("Software\\Classes\\DesktopBackground\\Shell\\ListaUI\\command");
/// Windows starts the program once more with this argument.
const ISLAND_BACK: &str = "--island-back";

/// Also changes the language of the line.
pub fn add() -> Result<()> {
    let path = std::env::current_exe()?;
    let path = path.display();
    write(KEY, w!("MUIVerb"), t("Vrátit ostrůvek"))?;
    write(KEY, w!("Icon"), &format!("\"{path}\""))?;
    write(
        COMMAND,
        PCWSTR::null(),
        &format!("\"{path}\" {ISLAND_BACK}"),
    )
}

pub fn remove() -> Result<()> {
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, KEY) }.ok()
}

fn write(key: PCWSTR, name: PCWSTR, text: &str) -> Result<()> {
    let text = HSTRING::from(text);
    // Two bytes for each letter and for the closing zero.
    let size = (text.len() as u32 + 1) * 2;
    let data = Some(text.as_ptr() as *const _);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, data, size) }.ok()
}

pub fn was_chosen() -> bool {
    std::env::args().nth(1).as_deref() == Some(ISLAND_BACK)
}

/// Tells the running bar about it. Fails when none runs.
pub fn pass_on() -> Result<()> {
    let bar = crate::window::running()?;
    unsafe {
        let thread = GetWindowThreadProcessId(bar, None);
        PostThreadMessageW(thread, keys::ISLAND_BACK, WPARAM(0), LPARAM(0))
    }
}
