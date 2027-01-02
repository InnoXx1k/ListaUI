//! The one window class shared by bars and panels.

use crate::system;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const CLASS: PCWSTR = w!("ListaBar");

/// A window of the bar that already runs.
pub fn running() -> Result<HWND> {
    unsafe { FindWindowW(CLASS, None) }
}

pub fn register_class() -> Result<()> {
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: GetModuleHandleW(None)?.into(),
            // Tray icons need double clicks.
            style: CS_DBLCLKS,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        Ok(())
    }
}

/// A transparent window. Its size and position come from its surface.
pub fn create(extra_style: WINDOW_EX_STYLE) -> Result<HWND> {
    unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | extra_style,
            CLASS,
            w!("ListaUI"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )
    }
}

/// Moving a window by holding it anywhere. Windows can do that as well, but
/// the whole program would stand still until the user lets the window go.
pub struct Drag {
    hwnd: HWND,
    /// Where the pointer holds the window, from its corner.
    held_at: (i32, i32),
}

impl Drag {
    pub fn start(hwnd: HWND, held_at: (i32, i32)) -> Self {
        unsafe { SetCapture(hwnd) };
        Self { hwnd, held_at }
    }

    /// Moves the window to the pointer and returns its new corner.
    pub fn follow(&self) -> Option<(i32, i32)> {
        let cursor = system::cursor()?;
        let (x, y) = (cursor.x - self.held_at.0, cursor.y - self.held_at.1);
        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        unsafe { SetWindowPos(self.hwnd, None, x, y, 0, 0, flags) }.ok()?;
        Some((x, y))
    }
}

impl Drop for Drag {
    fn drop(&mut self) {
        // Fails only if Windows has already taken the pointer back.
        let _ = unsafe { ReleaseCapture() };
    }
}

/// Changes the look of the pointer over our windows.
pub fn point_with(shape: PCWSTR) {
    // Fails only for a shape that Windows does not have.
    if let Ok(cursor) = unsafe { LoadCursorW(None, shape) } {
        unsafe { SetCursor(Some(cursor)) };
    }
}

/// Input arrives as posted messages and is handled in the main loop.
extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            // Clicking the bar must leave the current window active.
            WM_MOUSEACTIVATE if stays_inactive(hwnd) => LRESULT(MA_NOACTIVATE as isize),
            // The main loop chooses the pointer, see `point_with`.
            WM_SETCURSOR if lparam.0 as u32 & 0xFFFF == HTCLIENT => LRESULT(1),
            WM_CLOSE => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// The bar, notices and desktop widgets.
fn stays_inactive(hwnd: HWND) -> bool {
    let style = WINDOW_EX_STYLE(unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32);
    style.contains(WS_EX_NOACTIVATE)
}
