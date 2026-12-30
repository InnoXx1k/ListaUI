//! Open application windows: listing, icons, switching.

use crate::apps::{APPS_FOLDER, Owner, text};
use crate::{custom, system, tray};
use std::ffi::c_void;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Error, GUID, HRESULT, HSTRING, IUnknown, PWSTR, Result, interface};

pub fn open_windows() -> Result<Vec<HWND>> {
    let mut windows: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(collect), LPARAM(&raw mut windows as isize))? };
    Ok(windows)
}

extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    if belongs_on_bar(window) {
        unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
    }
    true.into()
}

/// Same rules as the Windows taskbar, plus skipping cloaked windows
/// (suspended apps and other virtual desktops).
pub fn belongs_on_bar(window: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(window).as_bool() || is_cloaked(window) {
            return false;
        }
        let style = WINDOW_EX_STYLE(GetWindowLongPtrW(window, GWL_EXSTYLE) as u32);
        if style.contains(WS_EX_APPWINDOW) {
            return true;
        }
        let has_owner = GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
        !has_owner && !style.contains(WS_EX_TOOLWINDOW) && !style.contains(WS_EX_NOACTIVATE)
    }
}

pub fn is_cloaked(window: HWND) -> bool {
    let mut cloaked = 0u32;
    let result = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            &raw mut cloaked as *mut _,
            size_of::<u32>() as u32,
        )
    };
    result.is_ok() && cloaked != 0
}

pub fn title(window: HWND) -> String {
    let mut buffer = [0u16; 256];
    let length = unsafe { GetWindowTextW(window, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length])
}

/// A minimized window can stay in the foreground, but it is not active.
pub fn is_active(window: HWND) -> bool {
    unsafe { window == GetForegroundWindow() && !IsIconic(window).as_bool() }
}

/// A window as the user knows it.
#[derive(Clone, PartialEq)]
pub struct Window {
    pub hwnd: HWND,
    pub title: String,
    /// Where its icon is.
    pub path: String,
    pub minimized: bool,
}

pub fn describe(hwnd: HWND) -> Window {
    Window {
        hwnd,
        title: title(hwnd),
        path: owner(hwnd).path,
        minimized: unsafe { IsIconic(hwnd) }.as_bool(),
    }
}

pub fn activate(window: HWND) {
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindowAsync(window, SW_RESTORE);
        }
    }
    system::bring_to_front(window);
}

pub fn is_on_top(window: HWND) -> bool {
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32;
    WINDOW_EX_STYLE(style).contains(WS_EX_TOPMOST)
}

/// Fails for programs that run as administrator.
pub fn keep_on_top(window: HWND, on: bool) -> Result<()> {
    let place = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe { SetWindowPos(window, Some(place), 0, 0, 0, 0, flags) }
}

/// Clicking the active window minimizes it, any other window comes to front.
pub fn toggle(window: HWND) {
    if is_active(window) {
        let _ = unsafe { ShowWindowAsync(window, SW_MINIMIZE) };
    } else {
        activate(window);
    }
}

/// Our own windows, such as the settings, leave the desktop widgets in place.
pub fn covers_desktop(window: HWND) -> bool {
    process(window) != std::process::id() && !unsafe { IsIconic(window) }.as_bool()
}

/// Where the windows are, without those that are minimized.
pub fn places(windows: &[HWND]) -> Vec<RECT> {
    let open = windows
        .iter()
        .filter(|window| !unsafe { IsIconic(**window) }.as_bool());
    open.filter_map(|window| {
        let mut place = RECT::default();
        // Fails only if the window has just closed itself.
        unsafe { GetWindowRect(*window, &mut place) }
            .ok()
            .map(|()| place)
    })
    .collect()
}

/// Number of the process that the window belongs to.
pub fn process(window: HWND) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

pub fn close(window: HWND) {
    // Fails only if the window has just closed itself.
    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

/// Icon of a program or Store app. The caller owns the returned bitmap.
pub fn icon(path: &str, size: i32) -> Result<HBITMAP> {
    if let Some(picture) = custom::icon(path) {
        return Ok(picture);
    }
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY)
    }
}

/// Icon with this number in a program or a library.
pub fn icon_in_file(file: &str, index: i32, size: i32) -> Result<tray::Picture> {
    let mut icon = HICON::default();
    unsafe {
        let file = HSTRING::from(file);
        SHDefExtractIconW(&file, index, 0, Some(&mut icon), None, size as u32).ok()?;
    }
    if icon.is_invalid() {
        return Err(Error::from(E_FAIL));
    }
    Ok(tray::Picture(icon))
}

/// Finds out whose window it is, the same way as the Windows taskbar.
pub fn owner(window: HWND) -> Owner {
    // Empty for a program that Windows does not know.
    let id = app_id(window).unwrap_or_default();
    let mut buffer = [0u16; 64];
    let length = unsafe { GetClassNameW(window, &mut buffer) } as usize;
    // Store apps share one host process, so its file would say nothing.
    let path = if String::from_utf16_lossy(&buffer[..length]) == "ApplicationFrameWindow" {
        format!("{APPS_FOLDER}{id}")
    } else {
        // Empty for a program that hides its path; it still has its button.
        exe_path(window).unwrap_or_default()
    };
    Owner { path, id }
}

/// Not documented, but Explorer groups windows by it. Only the methods up to
/// the one we need are declared.
#[interface("DE25675A-72DE-44B4-9373-05170450C140")]
unsafe trait IApplicationResolver: IUnknown {
    fn id_for_shortcut(&self) -> HRESULT;
    fn id_for_shortcut_object(&self) -> HRESULT;
    fn id_for_window(
        &self,
        window: HWND,
        id: *mut PWSTR,
        pinning_prevented: *mut c_void,
        explicit: *mut c_void,
        embedded: *mut c_void,
    ) -> HRESULT;
}

const RESOLVER: GUID = GUID::from_u128(0x660B90C8_73A9_4B58_8CAE_355B7F55341B);

fn app_id(window: HWND) -> Result<String> {
    let none = std::ptr::null_mut();
    unsafe {
        let resolver: IApplicationResolver =
            CoCreateInstance(&RESOLVER, None, CLSCTX_INPROC_SERVER)?;
        let mut id = PWSTR::null();
        resolver
            .id_for_window(window, &mut id, none, none, none)
            .ok()?;
        text(id)
    }
}

pub fn exe_path(window: HWND) -> Result<String> {
    unsafe {
        let mut process_id = 0;
        GetWindowThreadProcessId(window, Some(&mut process_id));
        process_path(process_id)
    }
}

pub fn process_path(process_id: u32) -> Result<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id)?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        );
        CloseHandle(process)?;
        result?;
        Ok(String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

/// None for programs that are not from the Store.
pub fn package_family(process_id: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id).ok()?;
        let mut buffer = [0u16; 128];
        let mut length = buffer.len() as u32;
        let name = PWSTR(buffer.as_mut_ptr());
        let result = GetPackageFamilyName(process, &mut length, Some(name));
        let _ = CloseHandle(process);
        result.ok().ok()?;
        name.to_string().ok()
    }
}

/// A picture from the disk, turned the right way and not too large.
pub fn picture(path: &str) -> Result<HBITMAP> {
    const SIDE: i32 = 900;
    unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let size = SIZE { cx: SIDE, cy: SIDE };
        item.GetImage(size, SIIGBF_RESIZETOFIT)
    }
}
