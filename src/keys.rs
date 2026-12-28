//! Takes over the Windows key and Win+V from Windows.
//!
//! The hook runs on its own thread, because every key press in the system
//! waits for it.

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

static ENABLED: AtomicBool = AtomicBool::new(false);
static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);
/// V was already handled; holding it repeats it.
static V_HELD: AtomicBool = AtomicBool::new(false);
/// Another key was pressed after the Windows key, so it is a shortcut.
static USED: AtomicBool = AtomicBool::new(false);

pub fn enable(enabled: bool) {
    ENABLED.store(enabled, Relaxed);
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
    if code >= 0 && ENABLED.load(Relaxed) {
        let key = unsafe { &*(data.0 as *const KBDLLHOOKSTRUCT) };
        let is_down = matches!(message.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        // Keys sent by programs, including the ones sent below, are left alone.
        if !key.flags.contains(LLKHF_INJECTED) && takes(VIRTUAL_KEY(key.vkCode as u16), is_down) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, message, data) }
}

/// Returns true when Windows must not see the key.
fn takes(key: VIRTUAL_KEY, is_down: bool) -> bool {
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
                tell(OPEN_START);
            }
            alone
        }
        (_, true) => {
            USED.store(true, Relaxed);
            let taken = key == VK_V && is_windows_v();
            if taken && !V_HELD.swap(true, Relaxed) {
                system::press(&[system::UNUSED_KEY]);
                tell(OPEN_CLIPBOARD);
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

fn is_windows_v() -> bool {
    let others = [VK_SHIFT, VK_CONTROL, VK_MENU];
    (is_held(VK_LWIN) || is_held(VK_RWIN)) && !others.into_iter().any(is_held)
}

/// The state before the key that is being handled.
fn is_held(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

fn tell(message: u32) {
    let thread = MAIN_THREAD.load(Relaxed);
    unsafe { PostThreadMessageW(thread, message, WPARAM(0), LPARAM(0)) }
        .expect("the main loop is gone");
}
