//! Only for the test version: writes down what search and Alt+Tab did, to find
//! two bugs that appear only on some computers.

use crate::apps::{Installed, search};
use crate::panel::Panel;
use crate::{settings, windows_list};
use std::fs::OpenOptions;
use std::io::Write;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsIconic};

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
