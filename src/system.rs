//! Talking to the rest of Windows: taskbar, clock, keyboard shortcuts, screen.

use crate::screens::Screen;
use crate::settings::{Edge, Settings};
use crate::{desktop_menu, focus};
use std::os::windows::process::CommandExt;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::Power::*;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

fn taskbars() -> Vec<HWND> {
    let mut found = Vec::new();
    for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut previous = None;
        while let Ok(window) = unsafe { FindWindowExW(None, previous, class, None) } {
            if !is_ours(window) {
                found.push(window);
            }
            previous = Some(window);
        }
    }
    found
}

/// The bar has its own hidden window of the same class.
fn is_ours(window: HWND) -> bool {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process == std::process::id()
}

fn own_taskbar() -> Option<HWND> {
    let mut previous = None;
    while let Ok(window) = unsafe { FindWindowExW(None, previous, w!("Shell_TrayWnd"), None) } {
        if is_ours(window) {
            return Some(window);
        }
        previous = Some(window);
    }
    None
}

/// The taskbar of Explorer on the main screen; None while Explorer restarts.
pub fn main_taskbar() -> Option<HWND> {
    taskbars().first().copied()
}

/// Explorer sometimes brings its taskbars back, so this is called repeatedly.
pub fn hide_taskbars() {
    for taskbar in taskbars() {
        unsafe {
            if IsWindowVisible(taskbar).as_bool() {
                let _ = ShowWindow(taskbar, SW_HIDE);
            }
        }
    }
}

/// A taskbar set to hide itself leaves its space to windows and to the bar.
/// The original state is saved first, so that even a killed bar can restore it.
pub fn free_taskbar_space(settings: &mut Settings) -> Result<()> {
    if settings.taskbar_autohide.is_none() {
        settings.taskbar_autohide = Some(taskbar_autohides());
        settings.save()?;
    }
    if !taskbar_autohides() {
        set_taskbar_autohide(true);
    }
    Ok(())
}

/// Returns everything that the bar replaces while it runs.
pub fn restore_windows() {
    // Without readable settings there is nothing to go back to.
    if let Ok(mut settings) = Settings::load() {
        if let Some(autohide) = settings.taskbar_autohide.take() {
            set_taskbar_autohide(autohide);
            let _ = settings.save();
        }
        let _ = focus::give_back(&mut settings);
    }
    // Fails only when it is not there.
    let _ = desktop_menu::remove();
    show_taskbars();
}

pub fn taskbar_autohides() -> bool {
    let mut data = appbar(HWND::default());
    unsafe { appbar_message(ABM_GETSTATE, &mut data) as u32 & ABS_AUTOHIDE != 0 }
}

pub fn set_taskbar_autohide(autohide: bool) {
    let mut data = appbar(main_taskbar().unwrap_or_default());
    data.lParam = LPARAM(if autohide {
        ABS_AUTOHIDE
    } else {
        ABS_ALWAYSONTOP
    } as isize);
    unsafe { appbar_message(ABM_SETSTATE, &mut data) };
}

fn show_taskbars() {
    for taskbar in taskbars() {
        unsafe {
            let _ = ShowWindow(taskbar, SW_SHOWNA);
        }
    }
}

/// Keeps maximized windows off the part of the screen where the bar is.
pub fn reserve_space(bar: HWND, strip: RECT, edge: Edge) {
    let mut data = appbar(bar);
    data.uEdge = match edge {
        Edge::Bottom => ABE_BOTTOM,
        Edge::Top => ABE_TOP,
        Edge::Left => ABE_LEFT,
        Edge::Right => ABE_RIGHT,
    };
    data.rc = strip;
    unsafe {
        appbar_message(ABM_NEW, &mut data);
        appbar_message(ABM_QUERYPOS, &mut data);
        // Windows may move the strip away from another one, but not resize it.
        data.rc = strip;
        appbar_message(ABM_SETPOS, &mut data);
    }
}

pub fn release_space(bar: HWND) {
    unsafe { appbar_message(ABM_REMOVE, &mut appbar(bar)) };
}

/// Windows sends these messages to the first taskbar it finds and shares memory
/// with its process. Ours is in front because of the icons, but only Explorer
/// understands them, so ours steps back for a moment.
unsafe fn appbar_message(message: u32, data: &mut APPBARDATA) -> usize {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    let ours = own_taskbar();
    unsafe {
        // Fails only if the window has just been closed.
        if let Some(ours) = ours {
            let _ = SetWindowPos(ours, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
        }
        let result = SHAppBarMessage(message, data);
        if let Some(ours) = ours {
            let _ = SetWindowPos(ours, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        }
        result
    }
}

fn appbar(bar: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: bar,
        uCallbackMessage: WM_APP,
        ..Default::default()
    }
}

/// True when a game, video or similar covers the whole screen.
pub fn is_covered(screen: &Screen) -> bool {
    unsafe {
        let window = GetForegroundWindow();
        let mut rect = RECT::default();
        if window.is_invalid() || GetWindowRect(window, &mut rect).is_err() {
            return false;
        }
        rect == screen.rect && !is_desktop(window)
    }
}

/// Whether the first window is in front of the other one.
pub fn is_above(window: HWND, other: HWND) -> bool {
    let mut next = Some(window);
    while let Some(window) = next {
        if window == other {
            return true;
        }
        // Fails behind the last one.
        next = unsafe { GetWindow(window, GW_HWNDNEXT) }.ok();
    }
    false
}

pub fn is_desktop(window: HWND) -> bool {
    let mut buffer = [0u16; 64];
    let length = unsafe { GetClassNameW(window, &mut buffer) } as usize;
    let class = String::from_utf16_lossy(&buffer[..length]);
    class == "Progman" || class == "WorkerW"
}

pub fn cursor() -> Option<POINT> {
    let mut cursor = POINT::default();
    // Fails while Windows shows the lock screen or a permission prompt.
    unsafe { GetCursorPos(&mut cursor) }.ok().map(|()| cursor)
}

pub fn contains(rect: &RECT, point: POINT) -> bool {
    (rect.left..rect.right).contains(&point.x) && (rect.top..rect.bottom).contains(&point.y)
}

pub fn time_text() -> String {
    format_with(|buffer| unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOSECONDS,
            None,
            PCWSTR::null(),
            Some(buffer),
        )
    })
}

pub fn date_text() -> String {
    format_with(|buffer| unsafe {
        GetDateFormatEx(
            PCWSTR::null(),
            DATE_SHORTDATE,
            None,
            PCWSTR::null(),
            Some(buffer),
            PCWSTR::null(),
        )
    })
}

/// The Windows functions return the length including the closing zero.
fn format_with(format: impl Fn(&mut [u16]) -> i32) -> String {
    let mut buffer = [0u16; 80];
    let length = format(&mut buffer) as usize;
    assert!(length > 0, "Windows did not format the date or time");
    String::from_utf16_lossy(&buffer[..length - 1])
}

/// Opens a settings page (`ms-settings:…`) or a program.
pub fn open(target: &str) {
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(target),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
}

/// Shows the desktop, the second time brings the windows back.
pub fn show_desktop() {
    press(&[VK_LWIN, VK_D]);
}

/// Ends by itself together with the bar.
pub fn keep_awake(awake: bool) {
    let what = if awake {
        ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
    } else {
        ES_CONTINUOUS
    };
    unsafe { SetThreadExecutionState(what) };
}

/// Opens files in a classic program.
pub fn open_in(program: &str, files: &[String]) {
    let files: Vec<String> = files.iter().map(|file| format!("\"{file}\"")).collect();
    unsafe {
        ShellExecuteW(
            None,
            None,
            &HSTRING::from(program),
            &HSTRING::from(files.join(" ")),
            None,
            SW_SHOWNORMAL,
        )
    };
}

pub fn paste() {
    press(&[VK_CONTROL, VK_V]);
}

/// Marks the keys that we send.
pub const OUR_INPUT: usize = 0x4C69_7374;

/// Has no meaning in Windows, but makes the Windows key part of a shortcut.
pub const UNUSED_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// Releases the Windows key without opening the Start of Windows.
pub fn release_after_other_key(key: VIRTUAL_KEY) {
    let none = KEYBD_EVENT_FLAGS(0);
    send(&[
        key_input(UNUSED_KEY, none),
        key_input(UNUSED_KEY, KEYEVENTF_KEYUP),
        key_input(key, KEYEVENTF_KEYUP),
    ]);
}

pub fn press(keys: &[VIRTUAL_KEY]) {
    let down = keys.iter().map(|&key| key_input(key, KEYBD_EVENT_FLAGS(0)));
    let up = keys
        .iter()
        .rev()
        .map(|&key| key_input(key, KEYEVENTF_KEYUP));
    send(&down.chain(up).collect::<Vec<_>>());
}

fn send(inputs: &[INPUT]) {
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
}

/// Windows lets a program come to front only after some input from it,
/// so an empty mouse move is sent first.
pub fn bring_to_front(window: HWND) {
    send(&[INPUT::default()]);
    let _ = unsafe { SetForegroundWindow(window) };
}

/// Windows has its own indicator of brightness and no setting to turn it off.
/// It is a small window above the taskbar in the middle of the main screen.
pub fn hide_windows_indicator() {
    let mut previous = None;
    let class = w!("XamlExplorerHostIslandWindow");
    while let Ok(window) = unsafe { FindWindowExW(None, previous, class, None) } {
        let mut rect = RECT::default();
        unsafe {
            let known = GetWindowRect(window, &mut rect).is_ok();
            // Bigger windows of the same class belong to other parts of Windows.
            let height = rect.bottom - rect.top;
            let scale = GetDpiForWindow(window) as i32;
            if known && (1..120 * scale / 96).contains(&height) {
                let _ = ShowWindow(window, SW_HIDE);
            }
        }
        previous = Some(window);
    }
}

pub fn sound_alert() {
    // Fails only without a sound device.
    let _ = unsafe { MessageBeep(MB_ICONASTERISK) };
}

/// The sound that Windows plays with its own notifications.
pub fn sound_notification() {
    // Fails only without a sound device.
    let _ = unsafe { PlaySoundW(w!("Notification.Default"), None, SND_ALIAS | SND_ASYNC) };
}

pub fn user_name() -> String {
    std::env::var("USERNAME").expect("Windows always sets USERNAME")
}

/// Ways to leave the computer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Leave {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

pub fn leave(how: Leave) -> Result<()> {
    match how {
        Leave::Lock => unsafe { LockWorkStation() },
        Leave::Sleep => {
            // Zeros: sleep, not hibernation, and keep wake-up timers.
            unsafe { SetSuspendState(0, 0, 0) };
            Ok(())
        }
        Leave::SignOut => shutdown(&["/l"]),
        Leave::Restart => shutdown(&["/r", "/t", "0"]),
        Leave::ShutDown => shutdown(&["/s", "/t", "0"]),
    }
}

fn shutdown(arguments: &[&str]) -> Result<()> {
    std::process::Command::new("shutdown.exe")
        .args(arguments)
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()?;
    Ok(())
}

fn key_input(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                dwExtraInfo: OUR_INPUT,
                ..Default::default()
            },
        },
    }
}
