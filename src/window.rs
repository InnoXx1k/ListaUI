//! The one window class shared by bars and panels.

use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const CLASS: PCWSTR = w!("ListaBar");

pub fn already_running() -> bool {
    unsafe { FindWindowW(CLASS, None) }.is_ok()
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

/// Lets Windows move the window as if it was held by its title bar.
/// Returns when the user lets it go.
pub fn start_moving(hwnd: HWND) {
    unsafe {
        let _ = ReleaseCapture();
        let title_bar = WPARAM(HTCAPTION as usize);
        SendMessageW(hwnd, WM_NCLBUTTONDOWN, Some(title_bar), None);
    }
}

/// Input arrives as posted messages and is handled in the main loop.
extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            // Clicking the bar must leave the current window active.
            WM_MOUSEACTIVATE if stays_inactive(hwnd) => LRESULT(MA_NOACTIVATE as isize),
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
