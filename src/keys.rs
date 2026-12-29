//! Takes over some keys from Windows: the Windows key, Win+V, Alt+Tab and volume.
//!
//! The hook runs on its own thread, because every key press in the system
//! waits for it.

use crate::settings::Settings;
use crate::system;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

/// Messages for the main loop.
pub const OPEN_START: u32 = WM_APP + 1;
pub const OPEN_CLIPBOARD: u32 = WM_APP + 2;
/// Alt+Tab, and the same with Shift.
pub const SWITCH_NEXT: u32 = WM_APP + 3;
pub const SWITCH_BACK: u32 = WM_APP + 4;
pub const SWITCH_CANCEL: u32 = WM_APP + 5;
pub const VOLUME_UP: u32 = WM_APP + 6;
pub const VOLUME_DOWN: u32 = WM_APP + 7;
pub const MUTE: u32 = WM_APP + 8;
/// Windows and a digit, which comes with it.
pub const OPEN_NUMBER: u32 = WM_APP + 10;
/// Comes with the new brightness in percent.
pub const BRIGHTNESS: u32 = WM_APP + 9;

static START: AtomicBool = AtomicBool::new(false);
static SWITCHER: AtomicBool = AtomicBool::new(false);
static VOLUME: AtomicBool = AtomicBool::new(false);
/// The windows to switch between are on the screen.
static SWITCHING: AtomicBool = AtomicBool::new(false);
static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);
/// V was already handled; holding it repeats it.
static V_HELD: AtomicBool = AtomicBool::new(false);
/// Another key was pressed after the Windows key, so it is a shortcut.
static USED: AtomicBool = AtomicBool::new(false);

pub fn enable(settings: &Settings) {
    START.store(settings.take_keys, Relaxed);
    SWITCHER.store(settings.own_switcher, Relaxed);
    VOLUME.store(settings.own_indicator, Relaxed);
}

pub fn set_switching(switching: bool) {
    SWITCHING.store(switching, Relaxed);
}

/// Called from the thread that will receive the messages.
pub fn start() {
    MAIN_THREAD.store(unsafe { GetCurrentThreadId() }, Relaxed);
    std::thread::spawn(|| -> Result<()> {
        unsafe {
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0)
                .expect("cannot watch the keyboard");
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
            UnhookWindowsHookEx(hook)
        }
    });
}

extern "system" fn on_key(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    // Negative codes must be passed on without looking at them.
    if code >= 0 {
        let key = unsafe { &*(data.0 as *const KBDLLHOOKSTRUCT) };
        let is_down = matches!(message.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        // Keys that we send are for Windows.
        let ours = key.dwExtraInfo == system::OUR_INPUT;
        if !ours && takes(VIRTUAL_KEY(key.vkCode as u16), is_down) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, message, data) }
}

/// Returns true when Windows must not see the key.
fn takes(key: VIRTUAL_KEY, is_down: bool) -> bool {
    if is_down && (takes_volume(key) || takes_switching(key)) {
        return true;
    }
    START.load(Relaxed) && takes_start(key, is_down)
}

fn takes_volume(key: VIRTUAL_KEY) -> bool {
    let message = match key {
        VK_VOLUME_UP => VOLUME_UP,
        VK_VOLUME_DOWN => VOLUME_DOWN,
        VK_VOLUME_MUTE => MUTE,
        _ => return false,
    };
    let taken = VOLUME.load(Relaxed);
    if taken {
        tell(message, 0);
    }
    taken
}

fn takes_switching(key: VIRTUAL_KEY) -> bool {
    if key == VK_ESCAPE && SWITCHING.load(Relaxed) {
        tell(SWITCH_CANCEL, 0);
        return true;
    }
    let others = [VK_CONTROL, VK_LWIN, VK_RWIN];
    let taken = key == VK_TAB
        && SWITCHER.load(Relaxed)
        && is_held(VK_MENU)
        && !others.into_iter().any(is_held);
    if taken {
        // A lone Alt would open the menu of the window.
        system::press(&[system::UNUSED_KEY]);
        let back = is_held(VK_SHIFT);
        tell(if back { SWITCH_BACK } else { SWITCH_NEXT }, 0);
    }
    taken
}

fn takes_start(key: VIRTUAL_KEY, is_down: bool) -> bool {
    match (key, is_down) {
        (VK_LWIN | VK_RWIN, true) => {
            // Holding the key repeats it.
            if !is_held(key) {
                USED.store(false, Relaxed);
            }
            false
        }
        (VK_LWIN | VK_RWIN, false) => {
            let alone = !USED.load(Relaxed);
            if alone {
                // Windows opens its Start only after a lone Windows key.
                system::release_after_other_key(key);
                tell(OPEN_START, 0);
            }
            alone
        }
        (_, true) => {
            USED.store(true, Relaxed);
            let taken = key == VK_V && is_with_windows();
            if taken && !V_HELD.swap(true, Relaxed) {
                system::press(&[system::UNUSED_KEY]);
                tell(OPEN_CLIPBOARD, 0);
            }
            let digit = key.0.wrapping_sub(VK_1.0);
            if digit < 9 && is_with_windows() {
                system::press(&[system::UNUSED_KEY]);
                tell(OPEN_NUMBER, digit as usize);
                return true;
            }
            taken
        }
        (VK_V, false) => {
            V_HELD.store(false, Relaxed);
            false
        }
        _ => false,
    }
}

fn is_with_windows() -> bool {
    let others = [VK_SHIFT, VK_CONTROL, VK_MENU];
    (is_held(VK_LWIN) || is_held(VK_RWIN)) && !others.into_iter().any(is_held)
}

/// The state before the key that is being handled.
pub fn is_held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

/// Sends a message to the main loop.
pub fn tell(message: u32, value: usize) {
    let thread = MAIN_THREAD.load(Relaxed);
    unsafe { PostThreadMessageW(thread, message, WPARAM(value), LPARAM(0)) }
        .expect("the main loop is gone");
}
