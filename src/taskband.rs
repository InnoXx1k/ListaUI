//! What programs show on their buttons: progress, a small picture and a call
//! for attention.
//!
//! `ITaskbarList3` finds the first window of the class `Shell_TrayWnd` and sends
//! everything to the window in its property `TaskbandHWND`. The messages are not
//! documented. They are passed on, so that Explorer knows them as well.

use crate::system;
use crate::tray::{Picture, Tray};
use std::cell::RefCell;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const PROPERTY: PCWSTR = w!("TaskbandHWND");
const PROGRESS_VALUE: u32 = WM_USER + 0x40;
const PROGRESS_STATE: u32 = WM_USER + 0x41;
const OVERLAY: u32 = WM_USER + 0x4F;
const REGISTERED_MESSAGES: u32 = 0xC000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Progress {
    /// From 0 to 1.
    Running(f32),
    Paused(f32),
    Failed(f32),
    /// Nobody knows how much is left.
    Unknown,
}

/// What one window shows on its button.
#[derive(Clone)]
pub struct Mark {
    window: HWND,
    state: usize,
    value: f32,
    pub badge: Option<Rc<Picture>>,
    /// The program wants the user to look at it.
    pub calls: bool,
}

impl PartialEq for Mark {
    fn eq(&self, other: &Self) -> bool {
        let badge = |mark: &Self| mark.badge.as_ref().map(Rc::as_ptr);
        let rest = |mark: &Self| (mark.window, mark.state, mark.value, mark.calls);
        rest(self) == rest(other) && badge(self) == badge(other)
    }
}

impl Mark {
    pub fn progress(&self) -> Option<Progress> {
        // The numbers of TBPFLAG.
        match self.state {
            1 => Some(Progress::Unknown),
            2 => Some(Progress::Running(self.value)),
            4 => Some(Progress::Failed(self.value)),
            8 => Some(Progress::Paused(self.value)),
            _ => None,
        }
    }
}

thread_local! {
    static MARKS: RefCell<Vec<Mark>> = const { RefCell::new(Vec::new()) };
}

<<<<<<< HEAD
pub fn mark(marks: &[Mark], window: HWND) -> Option<&Mark> {
    marks.iter().find(|mark| mark.window == window)
=======
/// What the windows of one button show.
pub fn marks_of<'a>(marks: &'a [Mark], windows: &'a [HWND]) -> impl Iterator<Item = &'a Mark> {
    marks.iter().filter(|mark| windows.contains(&mark.window))
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
}

/// Marks of the windows that still exist. Looking at a window answers its call.
pub fn marks() -> Vec<Mark> {
    MARKS.with_borrow_mut(|marks| {
        let active = unsafe { GetForegroundWindow() };
        marks.retain(|mark| unsafe { IsWindow(Some(mark.window)) }.as_bool());
        for mark in marks.iter_mut() {
            mark.calls &= mark.window != active;
        }
        marks.clone()
    })
}

fn change(window: HWND, change: impl FnOnce(&mut Mark)) {
    MARKS.with_borrow_mut(|marks| {
        let index = marks.iter().position(|mark| mark.window == window);
        let index = index.unwrap_or_else(|| {
            marks.push(Mark {
                window,
                state: 0,
                value: 0.0,
                badge: None,
                calls: false,
            });
            marks.len() - 1
        });
        change(&mut marks[index]);
    });
}

/// The window that receives the messages.
pub struct Taskband(HWND);

impl Taskband {
    pub fn new(tray: &Tray) -> Result<Self> {
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let name = w!("ListaTaskband");
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: name,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(windows::core::Error::from_thread());
            }
            let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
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
            SetPropW(tray.window(), PROPERTY, Some(HANDLE(hwnd.0)))?;
            // Windows tells about blinking windows this way.
            RegisterShellHookWindow(hwnd).ok()?;
            Ok(Self(hwnd))
        }
    }
}

impl Drop for Taskband {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let window = HWND(wparam.0 as _);
    match msg {
        PROGRESS_VALUE => change(window, |mark| {
            mark.value = lparam.0 as f32 / 0xFFFE as f32;
        }),
        PROGRESS_STATE => change(window, |mark| mark.state = lparam.0 as usize),
        OVERLAY => {
            // The program may destroy its icon right after this message.
            let copy = unsafe { CopyIcon(HICON(lparam.0 as _)) }.ok();
            change(window, |mark| {
                mark.badge = copy.map(|icon| Rc::new(Picture(icon)));
            });
        }
        _ if msg >= REGISTERED_MESSAGES => {
            watch(msg, wparam, lparam);
            return LRESULT(0);
        }
        _ => {}
    }
    if (WM_USER..REGISTERED_MESSAGES).contains(&msg) {
        return forward(msg, wparam, lparam);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Blinking is a shell event with a window in the second parameter.
fn watch(msg: u32, wparam: WPARAM, lparam: LPARAM) {
    /// HSHELL_REDRAW with HSHELL_HIGHBIT.
    const FLASH: usize = 0x8006;
    let hook = unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) };
    if msg == hook && wparam.0 == FLASH {
        change(HWND(lparam.0 as _), |mark| mark.calls = true);
    }
}

fn forward(msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mut result = 0;
    let real = system::main_taskbar().map(|taskbar| unsafe { GetPropW(taskbar, PROPERTY) });
    if let Some(band) = real.filter(|band| !band.is_invalid()) {
        unsafe {
            SendMessageTimeoutW(
                HWND(band.0),
                msg,
                wparam,
                lparam,
                SMTO_ABORTIFHUNG,
                500,
                Some(&mut result),
            )
        };
    }
    LRESULT(result as isize)
}
