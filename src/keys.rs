//! Takes over some keys from Windows: the Windows key, Win+V, Alt+Tab and volume.
//!
//! The hook runs on its own thread, because every key press in the system
//! waits for it.

use crate::settings::Settings;
use crate::{peek, pointer, system};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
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
/// Delete closes the chosen window.
pub const SWITCH_CLOSE: u32 = WM_APP + 15;
pub const VOLUME_UP: u32 = WM_APP + 6;
pub const VOLUME_DOWN: u32 = WM_APP + 7;
pub const MUTE: u32 = WM_APP + 8;
/// Windows and a digit, which comes with it.
pub const OPEN_NUMBER: u32 = WM_APP + 10;
/// One of our own shortcuts, its number comes with it.
pub const SHORTCUT: u32 = WM_APP + 11;
/// The keys that the user has chosen for a shortcut; zero when nothing.
pub const RECORDED: u32 = WM_APP + 12;
/// Space over a file in Explorer.
pub const PEEK: u32 = WM_APP + 13;
/// Space or Escape while its preview is open.
pub const PEEK_CLOSE: u32 = WM_APP + 14;
/// Chosen in the menu of the desktop.
pub const ISLAND_BACK: u32 = WM_APP + 16;
/// Comes with the new brightness in percent.
pub const BRIGHTNESS: u32 = WM_APP + 9;

static START: AtomicBool = AtomicBool::new(false);
static SWITCHER: AtomicBool = AtomicBool::new(false);
static VOLUME: AtomicBool = AtomicBool::new(false);
/// The windows to switch between are on the screen.
static SWITCHING: AtomicBool = AtomicBool::new(false);
/// Delete was already handled; holding it repeats it.
static DELETE_HELD: AtomicBool = AtomicBool::new(false);
static PEEK_ON: AtomicBool = AtomicBool::new(false);
/// The preview of a file is on the screen.
static PEEKING: AtomicBool = AtomicBool::new(false);
static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);
/// V was already handled; holding it repeats it.
static V_HELD: AtomicBool = AtomicBool::new(false);
/// Another key was pressed after the Windows key, so it is a shortcut.
static USED: AtomicBool = AtomicBool::new(false);

static SHORTCUTS: Mutex<Vec<Keys>> = Mutex::new(Vec::new());
/// The next keys belong to a new shortcut.
static RECORDING: AtomicBool = AtomicBool::new(false);
/// Key of the shortcut that is still held; holding it repeats it.
static SHORTCUT_HELD: AtomicU32 = AtomicU32::new(0);

/// A key together with those that change its meaning.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Keys {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub windows: bool,
    /// Number that Windows gives to the key.
    pub key: u16,
}

impl Keys {
    pub const fn control_alt(key: VIRTUAL_KEY) -> Self {
        Self {
            control: true,
            alt: true,
            shift: false,
            windows: false,
            key: key.0,
        }
    }

    fn held_with(key: VIRTUAL_KEY) -> Self {
        Self {
            control: is_held(VK_CONTROL),
            alt: is_held(VK_MENU),
            shift: is_held(VK_SHIFT),
            windows: is_held(VK_LWIN) || is_held(VK_RWIN),
            key: key.0,
        }
    }

    /// Letters alone are for writing.
    fn is_shortcut(self) -> bool {
        let function = (VK_F1.0..=VK_F24.0).contains(&self.key);
        self.control || self.alt || self.windows || function
    }

    fn packed(self) -> usize {
        let flags = [self.control, self.alt, self.shift, self.windows];
        let flags = flags.into_iter().enumerate();
        let flags = flags
            .map(|(bit, on)| usize::from(on) << (16 + bit))
            .sum::<usize>();
        flags | self.key as usize
    }

    pub fn unpacked(number: usize) -> Option<Self> {
        let flag = |bit: u32| (number >> (16 + bit)) & 1 == 1;
        (number != 0).then_some(Self {
            control: flag(0),
            alt: flag(1),
            shift: flag(2),
            windows: flag(3),
            key: number as u16,
        })
    }

    /// "Ctrl + Alt + M"
    pub fn name(self) -> String {
        let mut names = Vec::new();
        for (on, name) in [
            (self.windows, "Win"),
            (self.control, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ] {
            if on {
                names.push(name.to_string());
            }
        }
        names.push(key_name(VIRTUAL_KEY(self.key)));
        names.join(" + ")
    }
}

fn key_name(key: VIRTUAL_KEY) -> String {
    match key.0 {
        0x30..=0x39 | 0x41..=0x5A => char::from(key.0 as u8).into(),
        0x70..=0x87 => format!("F{}", key.0 - VK_F1.0 + 1),
        _ => {
            let mut name = [0u16; 40];
            // From Page Up to Delete the keys are twice on the keyboard.
            let twice = i32::from((0x21..=0x2E).contains(&key.0));
            let length = unsafe {
                let code = MapVirtualKeyW(key.0 as u32, MAPVK_VK_TO_VSC) as i32;
                GetKeyNameTextW(code << 16 | twice << 24, &mut name)
            };
            String::from_utf16_lossy(&name[..length as usize])
        }
    }
}

/// The next keys that the user presses come as `RECORDED`.
pub fn record(on: bool) {
    RECORDING.store(on, Relaxed);
}

pub fn enable(settings: &Settings) {
    let keys = settings.shortcuts.iter().map(|shortcut| shortcut.keys);
    *SHORTCUTS.lock().unwrap() = keys.collect();
    START.store(settings.take_keys, Relaxed);
    SWITCHER.store(settings.own_switcher, Relaxed);
    VOLUME.store(settings.own_indicator, Relaxed);
    PEEK_ON.store(settings.peek, Relaxed);
}

pub fn set_peeking(peeking: bool) {
    PEEKING.store(peeking, Relaxed);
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
        if is_down && is_screenshot(VIRTUAL_KEY(key.vkCode as u16)) {
            pointer::step_aside();
        }
        if !ours && takes(VIRTUAL_KEY(key.vkCode as u16), is_down) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, message, data) }
}

/// Print Screen, or Windows+Shift+S.
fn is_screenshot(key: VIRTUAL_KEY) -> bool {
    let windows = is_held(VK_LWIN) || is_held(VK_RWIN);
    key == VK_SNAPSHOT || key == VK_S && windows && is_held(VK_SHIFT)
}

/// Returns true when Windows must not see the key.
fn takes(key: VIRTUAL_KEY, is_down: bool) -> bool {
    if takes_shortcut(key, is_down) {
        return true;
    }
    if key == VK_DELETE && !is_down {
        DELETE_HELD.store(false, Relaxed);
    }
    if is_down && (takes_volume(key) || takes_switching(key) || takes_peek(key)) {
        return true;
    }
    START.load(Relaxed) && takes_start(key, is_down)
}

fn takes_shortcut(key: VIRTUAL_KEY, is_down: bool) -> bool {
    let number = key.0 as u32;
    if !is_down {
        if SHORTCUT_HELD.load(Relaxed) == number {
            SHORTCUT_HELD.store(0, Relaxed);
        }
        return false;
    }
    if SHORTCUT_HELD.load(Relaxed) == number {
        return true;
    }
    let changes_others = [
        VK_CONTROL,
        VK_LCONTROL,
        VK_RCONTROL,
        VK_MENU,
        VK_LMENU,
        VK_RMENU,
        VK_SHIFT,
        VK_LSHIFT,
        VK_RSHIFT,
        VK_LWIN,
        VK_RWIN,
    ];
    if changes_others.contains(&key) {
        return false;
    }
    let keys = Keys::held_with(key);
    if RECORDING.load(Relaxed) {
        if keys.is_shortcut() || key == VK_ESCAPE {
            RECORDING.store(false, Relaxed);
            let is_new = keys.is_shortcut();
            tell(RECORDED, if is_new { keys.packed() } else { 0 });
        }
    } else {
        let shortcuts = SHORTCUTS.lock().unwrap();
        let Some(index) = shortcuts.iter().position(|known| *known == keys) else {
            return false;
        };
        tell(SHORTCUT, index);
    }
    SHORTCUT_HELD.store(number, Relaxed);
    USED.store(true, Relaxed);
    // A lone Alt would open the menu of the window and a lone Windows key Start.
    system::press(&[system::UNUSED_KEY]);
    true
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
    if key == VK_DELETE && SWITCHING.load(Relaxed) {
        if !DELETE_HELD.swap(true, Relaxed) {
            tell(SWITCH_CLOSE, 0);
        }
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

/// As on a Mac: the space bar shows the selected file and hides it again.
fn takes_peek(key: VIRTUAL_KEY) -> bool {
    let others = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN];
    let wanted = key == VK_SPACE || key == VK_ESCAPE && PEEKING.load(Relaxed);
    if !wanted || !PEEK_ON.load(Relaxed) || others.into_iter().any(is_held) || !peek::is_in_files()
    {
        return false;
    }
    // Holding the key repeats it.
    if !is_held(key) {
        let open = PEEKING.load(Relaxed);
        tell(if open { PEEK_CLOSE } else { PEEK }, 0);
    }
    true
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_survive_the_way_through_a_message() {
        let keys = Keys {
            shift: true,
            ..Keys::control_alt(VK_M)
        };
        assert_eq!(Keys::unpacked(keys.packed()), Some(keys));
        assert_eq!(keys.name(), "Ctrl + Alt + Shift + M");
        assert_eq!(Keys::unpacked(0), None);
    }
}
