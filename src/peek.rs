//! The file that is selected in Explorer or on the desktop, for its preview.

use crate::apps::text;
use std::path::Path;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, IDispatch, IServiceProvider};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, Result};

/// What the preview shows.
#[derive(Clone, PartialEq, Debug)]
pub struct File {
    pub path: String,
    pub name: String,
    /// None for a folder.
    pub bytes: Option<u64>,
    /// The beginning of a text; other files have a picture.
    pub text: Option<String>,
}

/// The user moves in a list of files: not in the address, not in a new name.
pub fn is_in_files() -> bool {
    unsafe {
        let window = GetForegroundWindow();
        if !matches!(
            class(window).as_str(),
            "CabinetWClass" | "Progman" | "WorkerW"
        ) {
            return false;
        }
        let mut thread = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let number = GetWindowThreadProcessId(window, None);
        if GetGUIThreadInfo(number, &mut thread).is_err() {
            return false;
        }
        let focus = thread.hwndFocus;
        let in_list = matches!(class(focus).as_str(), "DirectUIHWND" | "SysListView32");
        // The panes around the files are DirectUIHWND too.
        in_list && GetParent(focus).is_ok_and(|parent| class(parent) == "SHELLDLL_DefView")
    }
}

fn class(window: HWND) -> String {
    let mut buffer = [0u16; 64];
    let length = unsafe { GetClassNameW(window, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length])
}

/// The first selected file of the active window.
pub fn selected() -> Result<File> {
    unsafe {
        let view: IFolderView2 = view()?.cast()?;
        let item = view.GetSelection(false)?.GetItemAt(0)?;
        let path = text(item.GetDisplayName(SIGDN_FILESYSPATH)?)?;
        let name = text(item.GetDisplayName(SIGDN_NORMALDISPLAY)?)?;
        let details = std::fs::metadata(&path)?;
        let bytes = (!details.is_dir()).then_some(details.len());
        let words = bytes.and_then(|_| beginning(Path::new(&path)));
        Ok(File {
            path,
            name,
            bytes,
            text: words,
        })
    }
}

/// The list of files in the active window.
unsafe fn view() -> Result<IShellView> {
    unsafe {
        let active = GetForegroundWindow();
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        if class(active) != "CabinetWClass" {
            let (none, mut window) = (VARIANT::default(), 0);
            let options = SWFO_NEEDDISPATCH;
            let desktop = windows.FindWindowSW(&none, &none, SWC_DESKTOP, &mut window, options)?;
            return list_of(&desktop);
        }
        for index in 0..windows.Count()? {
            let Ok(one) = windows.Item(&VARIANT::from(index)) else {
                // It has been closed just now.
                continue;
            };
            let window: IWebBrowserApp = one.cast()?;
            if window.HWND()?.0 as usize != active.0 as usize {
                continue;
            }
            // Tabs share the window, only one of them is visible.
            let list = list_of(&one)?;
            if IsWindowVisible(list.GetWindow()?).as_bool() {
                return Ok(list);
            }
        }
    }
    Err(windows::core::Error::empty())
}

unsafe fn list_of(window: &IDispatch) -> Result<IShellView> {
    unsafe {
        let services: IServiceProvider = window.cast()?;
        let browser: IShellBrowser = services.QueryService(&SID_STopLevelBrowser)?;
        browser.QueryActiveShellView()
    }
}

/// None for a file that is not a text.
fn beginning(path: &Path) -> Option<String> {
    use std::io::Read;
    const BYTES: u64 = 6000;
    const LINES: usize = 26;
    const LETTERS: usize = 96;
    let mut start = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(BYTES)
        .read_to_end(&mut start)
        .ok()?;
    if start.is_empty() || start.contains(&0) || start.starts_with(b"%PDF") {
        return None;
    }
    let words = match std::str::from_utf8(&start) {
        Ok(words) => words,
        // The end may be in the middle of a letter.
        Err(error) if start.len() - error.valid_up_to() < 4 => {
            std::str::from_utf8(&start[..error.valid_up_to()]).ok()?
        }
        Err(_) => return None,
    };
    let lines = words.trim_start_matches('\u{FEFF}').lines().take(LINES);
    let lines = lines.map(|line| {
        let line = line.replace('\t', "    ");
        line.chars().take(LETTERS).collect::<String>()
    });
    Some(lines.collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_texts_from_other_files() {
        let path = std::env::temp_dir().join("lista-peek.txt");
        std::fs::write(&path, "první\n\tdruhý").unwrap();
        assert_eq!(beginning(&path).unwrap(), "první\n    druhý");
        std::fs::write(&path, [0x89, b'P', 0, 1]).unwrap();
        assert_eq!(beginning(&path), None);
        std::fs::remove_file(&path).unwrap();
    }
}
