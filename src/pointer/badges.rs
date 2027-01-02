//! Words that appear next to the pointer: what was copied, the language of the
//! keyboard, writing and so on. Only that something happened is known, never
//! what was written or copied.

use crate::lang::t;
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// How long they stay, in seconds.
const COPIED: f32 = 1.4;
const KEYBOARD: f32 = 1.8;
const WRITING: f32 = 1.0;
/// A single key is not writing yet.
const KEYS: u32 = 3;

#[derive(Clone, Copy, PartialEq)]
pub enum Badge {
    Copied,
    /// With the number that Windows gives to the language.
    Keyboard(u16),
    CapsLock,
    Muted,
    Writing,
}

impl Badge {
    pub fn name(self) -> String {
        match self {
            Badge::Copied => t("Zkopírováno").into(),
            Badge::Keyboard(language) => short(language),
            Badge::CapsLock => "Caps Lock".into(),
            Badge::Muted => t("Ztlumeno").into(),
            Badge::Writing => t("Píšeš").into(),
        }
    }
}

/// "CS" for the Czech language.
fn short(language: u16) -> String {
    let mut name = [0; 9];
    let length =
        unsafe { GetLocaleInfoW(language as u32, LOCALE_SISO639LANGNAME, Some(&mut name)) };
    let name = String::from_utf16_lossy(&name[..(length as usize).saturating_sub(1)]);
    name.to_uppercase()
}

/// Notices what the badges are about.
pub struct Watch {
    clipboard: u32,
    copied_for: f32,
    language: u16,
    keyboard_for: f32,
    /// When Windows noticed the last key or move.
    input: u32,
    keys: u32,
    writing_for: f32,
}

impl Watch {
    pub fn new() -> Self {
        Self {
            clipboard: unsafe { GetClipboardSequenceNumber() },
            copied_for: 0.0,
            language: language(),
            keyboard_for: 0.0,
            input: last_input(),
            keys: 0,
            writing_for: 0.0,
        }
    }

    /// `touched` is whether the mouse or a touchpad did something meanwhile.
    pub fn step(&mut self, touched: bool, muted: bool, seconds: f32) -> Option<Badge> {
        for left in [
            &mut self.copied_for,
            &mut self.keyboard_for,
            &mut self.writing_for,
        ] {
            *left = (*left - seconds).max(0.0);
        }
        let clipboard = unsafe { GetClipboardSequenceNumber() };
        if self.clipboard != clipboard {
            self.clipboard = clipboard;
            self.copied_for = COPIED;
        }
        let language = language();
        // Windows that belong to the system have none.
        if language != 0 && self.language != language {
            self.language = language;
            self.keyboard_for = KEYBOARD;
        }
        let input = last_input();
        if touched {
            (self.keys, self.writing_for) = (0, 0.0);
        } else if self.input != input {
            self.keys = if self.writes_on(input) {
                self.keys + 1
            } else {
                1
            };
            if self.keys >= KEYS {
                self.writing_for = WRITING;
            }
        }
        self.input = input;

        let caps_lock = unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 == 1;
        let all = [
            (self.copied_for > 0.0, Badge::Copied),
            (self.keyboard_for > 0.0, Badge::Keyboard(self.language)),
            (caps_lock, Badge::CapsLock),
            (muted, Badge::Muted),
            (self.writing_for > 0.0, Badge::Writing),
        ];
        let mut all = all.into_iter();
        all.find(|(on, _)| *on).map(|(_, badge)| badge)
    }

    /// The last key was pressed a moment before this one.
    fn writes_on(&self, input: u32) -> bool {
        const MOMENT: u32 = 1200;
        input.wrapping_sub(self.input) < MOMENT
    }
}

/// Of the keyboard in the window that the user writes into.
fn language() -> u16 {
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        GetKeyboardLayout(thread).0 as usize as u16
    }
}

fn last_input() -> u32 {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // Fails only for a wrong size.
    if unsafe { GetLastInputInfo(&mut last) }.as_bool() {
        last.dwTime
    } else {
        unsafe { GetTickCount64() as u32 }
    }
}
