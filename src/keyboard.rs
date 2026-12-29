//! Language of the keyboard.

use crate::system;
use windows::Win32::Globalization::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

/// Two letters for the window that the user works with, such as "CS".
/// None when there is nothing to switch between.
pub fn language() -> Option<String> {
    unsafe {
        if GetKeyboardLayoutList(None) < 2 {
            return None;
        }
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let layout = GetKeyboardLayout(thread).0 as usize;
        // The lower half is the language, the upper one the arrangement of keys.
        let language = (layout & 0xFFFF) as u32;
        let mut name = [0u16; 85];
        if LCIDToLocaleName(language, Some(&mut name), 0) == 0 {
            return None;
        }
        let mut code = [0u16; 9];
        let name = PCWSTR(name.as_ptr());
        let length = GetLocaleInfoEx(name, LOCALE_SISO639LANGNAME, Some(&mut code));
        let code = String::from_utf16_lossy(&code[..(length as usize).checked_sub(1)?]);
        Some(code.to_uppercase())
    }
}

/// The same as Windows+Space.
pub fn next() {
    system::press(&[VK_LWIN, VK_SPACE]);
}
