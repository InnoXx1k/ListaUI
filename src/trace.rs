//! Only for the test version: writes down what search, Alt+Tab and
//! notifications did, to find bugs that appear only on some computers.

use crate::apps::{Installed, search};
use crate::notifications::Notification;
use crate::panel::Panel;
use crate::{focus, settings, windows_list};
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

pub fn write(text: &str) {
    let now = unsafe { GetLocalTime() };
    let time = format!(
        "{}:{:02}:{:02}.{:03}",
        now.wHour, now.wMinute, now.wSecond, now.wMilliseconds
    );
    let file = settings::file("zaznam.txt").and_then(|path| {
        let mut options = OpenOptions::new();
        Ok(options.create(true).append(true).open(path)?)
    });
    // Nobody misses a line of a test.
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{time} {text}");
    }
}

pub fn searched(panel: &Panel, installed: &Installed) {
    let text = &*panel.state.input;
    write(&format!(
        "search {text:?}: {} of {} apps, first row {}, error {:?}",
        search(&installed.apps, text).len(),
        installed.apps.len(),
        panel.state.scroll,
        installed.error
    ));
}

fn describe(window: HWND) -> String {
    let path = windows_list::exe_path(window);
    format!(
        "{:?} {} minimized {} on top {}",
        window.0,
        path.unwrap_or_else(|error| error.to_string()),
        unsafe { IsIconic(window) }.as_bool(),
        windows_list::is_on_top(window)
    )
}

pub fn front() -> String {
    describe(unsafe { GetForegroundWindow() })
}

/// Call before the window is activated.
pub fn switching(window: HWND) {
    write(&format!("alt+tab from {}", front()));
    write(&format!("alt+tab to {}", describe(window)));
    std::thread::spawn(|| {
        for wait in [50, 450] {
            std::thread::sleep(Duration::from_millis(wait));
            write(&format!("alt+tab in front {}", front()));
        }
    });
}

/// The kind of silence that Windows has, whenever it changes.
pub fn follow_profile() {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let profile = format!("{:?}", focus::profile());
    let mut last = LAST.lock().unwrap();
    if *last != profile {
        write(&format!("silence of Windows is now {profile}"));
        *last = profile;
    }
}

/// A new notification, and what then appears on the screen. Titles and texts
/// are left out, they may be private.
pub fn notified(one: &Notification, states: &str) {
    write(&format!(
        "notification {} from {} {}, silence {:?}, before and ours, gaming, reads: {states}",
        one.id,
        one.app,
        one.path,
        focus::profile()
    ));
    std::thread::spawn(|| {
        for wait in [0, 700, 1500] {
            std::thread::sleep(Duration::from_millis(wait));
            let mut windows: Vec<String> = Vec::new();
            // Fails only when the thread has no desktop, and ours has.
            let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut windows as isize)) };
            write(&format!("on the screen: {}", windows.join("; ")));
        }
    });
}

/// Windows above the others that do not belong to us.
extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    let visible = unsafe { IsWindowVisible(window) }.as_bool() && !windows_list::is_cloaked(window);
    let ours = windows_list::process(window) == std::process::id();
    if visible && !ours && windows_list::is_on_top(window) {
        let mut class = [0u16; 64];
        let mut place = RECT::default();
        let length = unsafe {
            // Fails only for a window that has just closed.
            let _ = GetWindowRect(window, &mut place);
            GetClassNameW(window, &mut class)
        };
        let class = String::from_utf16_lossy(&class[..length as usize]);
        let path = windows_list::exe_path(window).unwrap_or_default();
        let program = path.rsplit('\\').next().unwrap_or_default();
        let RECT {
            left,
            top,
            right,
            bottom,
        } = place;
        let text = format!("{program} {class} {left},{top}-{right},{bottom}");
        unsafe { (*(list.0 as *mut Vec<String>)).push(text) };
    }
    true.into()
}
