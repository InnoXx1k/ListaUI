//! Icons of programs running in the background.
//!
//! Programs send their icons to a window of the class `Shell_TrayWnd`. A hidden
//! window of that class in front of the one from Explorer receives them first
//! and passes them on, so Explorer has everything when the bar quits.

use crate::{system, windows_list};
use std::cell::RefCell;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, Result, w};

/// Volume, network and battery have their own buttons on the bar.
const ALREADY_ON_BAR: [GUID; 3] = [
    GUID::from_u128(0x7820ae73_23e3_4229_82c1_e41cb67d5b9c),
    GUID::from_u128(0x7820ae74_23e3_4229_82c1_e41cb67d5b9c),
    GUID::from_u128(0x7820ae75_23e3_4229_82c1_e41cb67d5b9c),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Key {
    window: HWND,
    number: u32,
    guid: GUID,
}

/// Own copy of an icon handle.
#[derive(Debug)]
pub struct Picture(pub HICON);

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

#[derive(Clone)]
pub struct Icon {
    pub key: Key,
    pub tip: String,
    pub picture: Option<Rc<Picture>>,
    /// Path of the program.
    pub program: String,
    /// Screen pixels where the user clicked on it last.
    place: Option<RECT>,
    callback: u32,
    version: u32,
    hidden: bool,
}

impl PartialEq for Icon {
    fn eq(&self, other: &Self) -> bool {
        let picture = |icon: &Self| icon.picture.as_ref().map(Rc::as_ptr);
        self.key == other.key && self.tip == other.tip && picture(self) == picture(other)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Click {
    Left,
    Double,
    Right,
}

/// What `Shell_NotifyIcon` sends. Handles have 32 bits even in 64-bit programs.
#[repr(C)]
#[derive(Clone, Copy)]
struct Message {
    signature: u32,
    command: u32,
    size: u32,
    window: u32,
    number: u32,
    flags: u32,
    callback: u32,
    icon: u32,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid: GUID,
    balloon_icon: u32,
}

/// What `Shell_NotifyIconGetRect` sends.
#[repr(C)]
#[derive(Clone, Copy)]
struct Question {
    signature: u32,
    /// 1 asks for the left upper corner, 2 for the width and height.
    part: u32,
    size: u32,
    padding: u32,
    window: u32,
    number: u32,
    guid: GUID,
}

const SIGNATURE: u32 = 0x3475_3423;

thread_local! {
    static ICONS: RefCell<Vec<Icon>> = const { RefCell::new(Vec::new()) };
}

/// The window that receives the icons.
pub struct Tray(HWND);

impl Tray {
    pub fn new() -> Result<Self> {
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let name = w!("Shell_TrayWnd");
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: name,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(windows::core::Error::from_thread());
            }
            let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(
                style,
                name,
                None,
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance),
                None,
            )?;
            let tray = Self(hwnd);
            tray.stay_first();
            // Asks all programs to send their icons again.
            let created = RegisterWindowMessageW(w!("TaskbarCreated"));
            SendNotifyMessageW(HWND_BROADCAST, created, WPARAM(0), LPARAM(0))?;
            Ok(tray)
        }
    }

    pub fn window(&self) -> HWND {
        self.0
    }

    /// Programs talk to the topmost window of the class.
    pub fn stay_first(&self) {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe {
            let _ = SetWindowPos(self.0, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        }
    }

    /// Visible icons of programs that still run.
    pub fn icons(&self) -> Vec<Icon> {
        ICONS.with_borrow_mut(|icons| {
            icons.retain(|icon| unsafe { IsWindow(Some(icon.key.window)).as_bool() });
            icons
                .iter()
                .filter(|icon| !icon.hidden && !ALREADY_ON_BAR.contains(&icon.key.guid))
                .cloned()
                .collect()
        })
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    const REGISTERED_MESSAGES: u32 = 0xC000;
    match msg {
        WM_COPYDATA => {
            if let Some(answer) = read_message(lparam, ASK_PLACE).and_then(answer) {
                return answer;
            }
            // Explorer first: no icon data may be borrowed while waiting for it.
            let result = forward(msg, wparam, lparam);
            match read_message(lparam, NOTIFY_ICON) {
                Some(message) => {
                    ICONS.with_borrow_mut(|icons| apply(icons, &message));
                    LRESULT(1)
                }
                None => result,
            }
        }
        WM_COMMAND | WM_USER..REGISTERED_MESSAGES => forward(msg, wparam, lparam),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn forward(msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mut result = 0;
    if let Some(taskbar) = system::main_taskbar() {
        unsafe {
            SendMessageTimeoutW(
                taskbar,
                msg,
                wparam,
                lparam,
                SMTO_ABORTIFHUNG,
                1000,
                Some(&mut result),
            )
        };
    }
    LRESULT(result as isize)
}

/// Kinds of messages for the taskbar.
const NOTIFY_ICON: usize = 1;
const ASK_PLACE: usize = 3;

/// All messages about icons begin with the same signature.
fn read_message<T: Copy>(lparam: LPARAM, kind: usize) -> Option<T> {
    unsafe {
        let data = (lparam.0 as *const COPYDATASTRUCT).as_ref()?;
        if data.dwData != kind || (data.cbData as usize) < size_of::<T>() {
            return None;
        }
        let signature = (data.lpData as *const u32).read_unaligned();
        (signature == SIGNATURE).then(|| (data.lpData as *const T).read_unaligned())
    }
}

/// Programs open their windows next to their icon. Explorer would tell them
/// where the icon is on its hidden taskbar.
fn answer(question: Question) -> Option<LRESULT> {
    let key = Key {
        window: HWND(question.window as i32 as isize as _),
        number: question.number,
        guid: question.guid,
    };
    let place = ICONS.with_borrow(|icons| {
        let icon = icons.iter().find(|icon| same(&icon.key, &key));
        icon.and_then(|icon| icon.place)
    })?;
    let (x, y) = match question.part {
        1 => (place.left, place.top),
        2 => (place.right - place.left, place.bottom - place.top),
        _ => return None,
    };
    Some(LRESULT(pack(x as u32, y as u32) as i32 as isize))
}

fn apply(icons: &mut Vec<Icon>, message: &Message) {
    let command = NOTIFY_ICON_MESSAGE(message.command);
    let has = |flag: NOTIFY_ICON_DATA_FLAGS| message.flags & flag.0 != 0;
    let key = Key {
        window: HWND(message.window as i32 as isize as _),
        number: message.number,
        guid: if has(NIF_GUID) {
            message.guid
        } else {
            GUID::zeroed()
        },
    };
    let index = icons.iter().position(|icon| same(&icon.key, &key));
    if command == NIM_DELETE {
        if let Some(index) = index {
            icons.remove(index);
        }
        return;
    }
    if command != NIM_ADD && command != NIM_MODIFY && command != NIM_SETVERSION {
        return;
    }
    let index = index.unwrap_or_else(|| {
        icons.push(Icon {
            key,
            tip: String::new(),
            picture: None,
            program: windows_list::exe_path(key.window).unwrap_or_default(),
            place: None,
            callback: 0,
            version: 0,
            hidden: false,
        });
        icons.len() - 1
    });
    let icon = &mut icons[index];
    if command == NIM_SETVERSION {
        icon.version = message.version;
        return;
    }
    if has(NIF_MESSAGE) {
        icon.callback = message.callback;
    }
    if has(NIF_ICON) {
        let handle = HICON(message.icon as i32 as isize as _);
        icon.picture = unsafe { CopyIcon(handle) }
            .ok()
            .map(|copy| Rc::new(Picture(copy)));
    }
    if has(NIF_TIP) {
        let end = message.tip.iter().position(|&c| c == 0).unwrap_or(128);
        icon.tip = String::from_utf16_lossy(&message.tip[..end]);
    }
    if has(NIF_STATE) && message.state_mask & NIS_HIDDEN.0 != 0 {
        icon.hidden = message.state & NIS_HIDDEN.0 != 0;
    }
}

fn same(a: &Key, b: &Key) -> bool {
    if a.guid != GUID::zeroed() || b.guid != GUID::zeroed() {
        a.guid == b.guid
    } else {
        a.window == b.window && a.number == b.number
    }
}

/// Tells the program about a click the same way Explorer does. `place` is
/// where the icon is on the screen.
pub fn click(key: Key, click: Click, place: Option<RECT>) -> Result<()> {
    let icon = ICONS.with_borrow_mut(|icons| {
        let icon = icons.iter_mut().find(|icon| icon.key == key)?;
        icon.place = place.or(icon.place);
        Some(icon.clone())
    });
    let Some(icon) = icon.filter(|icon| icon.callback != 0) else {
        return Ok(());
    };
    unsafe {
        // The program may bring its menu or window to front.
        let mut process = 0;
        GetWindowThreadProcessId(key.window, Some(&mut process));
        let _ = AllowSetForegroundWindow(process);
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor)?;
        for event in events(click, icon.version) {
            let (wparam, lparam) = if icon.version >= NOTIFYICON_VERSION_4 {
                (
                    pack(cursor.x as u32, cursor.y as u32),
                    pack(event, key.number),
                )
            } else {
                (key.number, event)
            };
            let (wparam, lparam) = (WPARAM(wparam as usize), LPARAM(lparam as isize));
            // Fails only if the program has just ended.
            let _ = SendNotifyMessageW(key.window, icon.callback, wparam, lparam);
        }
    }
    Ok(())
}

fn events(click: Click, version: u32) -> Vec<u32> {
    let (mut events, modern) = match click {
        Click::Left => (vec![WM_LBUTTONDOWN, WM_LBUTTONUP], NIN_SELECT),
        Click::Double => (vec![WM_LBUTTONDBLCLK, WM_LBUTTONUP], NIN_SELECT),
        Click::Right => (vec![WM_RBUTTONDOWN, WM_RBUTTONUP], WM_CONTEXTMENU),
    };
    if version >= NOTIFYICON_VERSION {
        events.push(modern);
    }
    events
}

fn pack(low: u32, high: u32) -> u32 {
    (low & 0xFFFF) | (high << 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows itself asks, so this also checks what we know about the format.
    #[test]
    fn windows_learns_the_place_of_an_icon() {
        let tray = Tray::new().unwrap();
        let place = RECT {
            left: -300,
            top: 1000,
            right: -260,
            bottom: 1040,
        };
        let key = Key {
            window: tray.0,
            number: 7,
            guid: GUID::zeroed(),
        };
        ICONS.with_borrow_mut(|icons| {
            icons.push(Icon {
                key,
                tip: String::new(),
                picture: None,
                program: String::new(),
                place: Some(place),
                callback: 0,
                version: 0,
                hidden: false,
            });
        });
        let icon = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: key.window,
            uID: key.number,
            guidItem: key.guid,
        };
        assert_eq!(unsafe { Shell_NotifyIconGetRect(&icon) }.unwrap(), place);
    }
}
