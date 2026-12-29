//! Connected monitors.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::core::BOOL;

#[derive(Clone, Copy, PartialEq)]
pub struct Screen {
    pub monitor: HMONITOR,
    pub rect: RECT,
    pub scale: f32,
}

impl Screen {
    pub fn pixels(&self, dips: f32) -> i32 {
        (dips * self.scale).round() as i32
    }

    /// Width and height in DIPs.
    pub fn size(&self) -> (f32, f32) {
        let length = |from, to| (to - from) as f32 / self.scale;
        let rect = self.rect;
        (length(rect.left, rect.right), length(rect.top, rect.bottom))
    }

    pub fn contains_window(&self, window: HWND) -> bool {
        unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) == self.monitor }
    }
}

pub fn all() -> Vec<Screen> {
    let mut screens: Vec<Screen> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&raw mut screens as isize));
    }
    screens
}

extern "system" fn collect(monitor: HMONITOR, _: HDC, rect: *mut RECT, list: LPARAM) -> BOOL {
    unsafe {
        let (mut dpi, mut dpi_y) = (0, 0);
        // Fails only for a monitor unplugged just now; the next poll sorts it out.
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y).is_ok() {
            (*(list.0 as *mut Vec<Screen>)).push(Screen {
                monitor,
                rect: *rect,
                scale: dpi as f32 / 96.0,
            });
        }
    }
    true.into()
}
