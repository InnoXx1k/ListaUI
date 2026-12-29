//! Window layouts: which programs are open and where.

use crate::apps::{App, Owner};
use crate::{system, windows_list};
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub windows: Vec<Spot>,
}

/// One window of a layout.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Spot {
    pub app: App,
    /// Left, top, right and bottom in pixels of the whole desktop.
    place: [i32; 4],
    maximized: bool,
}

/// Where the window is, None when it is minimized.
pub fn spot(window: HWND, app: App) -> Option<Spot> {
    let mut rect = RECT::default();
    unsafe {
        if IsIconic(window).as_bool() {
            return None;
        }
        GetWindowRect(window, &mut rect).ok()?;
    }
    Some(Spot {
        app,
        place: [rect.left, rect.top, rect.right, rect.bottom],
        maximized: unsafe { IsZoomed(window) }.as_bool(),
    })
}

impl Spot {
    /// Fails for programs that run as administrator.
    fn put(&self, window: HWND) -> Result<()> {
        let [left, top, right, bottom] = self.place;
        unsafe {
            // A maximized window would not move.
            let _ = ShowWindowAsync(window, SW_RESTORE);
            let flags = SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
            let (width, height) = (right - left, bottom - top);
            SetWindowPos(window, Some(HWND_TOP), left, top, width, height, flags)?;
            if self.maximized {
                let _ = ShowWindowAsync(window, SW_MAXIMIZE);
            }
        }
        Ok(())
    }
}

/// How many polls to wait for the windows of started programs: 30 seconds.
const PATIENCE: u32 = 150;
/// New windows often go to their last place first, so ours comes after it.
const DELAY: u32 = 3;

/// A layout that is being opened.
pub struct Arranger {
    waiting: Vec<Spot>,
    /// Windows that already have their place.
    used: Vec<HWND>,
    /// New windows and how many polls they have been open.
    new: Vec<(HWND, Spot, u32)>,
    polls: u32,
}

impl Arranger {
    /// Moves open windows and starts the programs that are missing.
    pub fn start(layout: &Layout, windows: &[(HWND, Owner)], installed: &[App]) -> Result<Self> {
        let mut arranger = Self {
            waiting: Vec::new(),
            used: Vec::new(),
            new: Vec::new(),
            polls: 0,
        };
        for spot in &layout.windows {
            match arranger.unused(spot, windows, installed) {
                Some(window) => {
                    arranger.used.push(window);
                    spot.put(window)?;
                }
                None => arranger.waiting.push(spot.clone()),
            }
        }
        // The other windows of these programs must not be taken for new ones.
        arranger.used = windows.iter().map(|(window, _)| *window).collect();
        for spot in &arranger.waiting {
            system::open(&spot.app.path);
        }
        Ok(arranger)
    }

    fn unused(&self, spot: &Spot, windows: &[(HWND, Owner)], installed: &[App]) -> Option<HWND> {
        let mut windows = windows.iter();
        let window = windows
            .find(|(window, owner)| !self.used.contains(window) && spot.app.owns(owner, installed));
        window.map(|(window, _)| *window)
    }

    /// Returns true when there is nothing more to wait for.
    pub fn follow(&mut self, windows: &[(HWND, Owner)], installed: &[App]) -> Result<bool> {
        self.polls += 1;
        for spot in std::mem::take(&mut self.waiting) {
            match self.unused(&spot, windows, installed) {
                Some(window) => {
                    self.used.push(window);
                    self.new.push((window, spot, 0));
                }
                None => self.waiting.push(spot),
            }
        }
        for (window, spot, age) in &mut self.new {
            *age += 1;
            if *age == DELAY {
                spot.put(*window)?;
            }
        }
        self.new.retain(|(_, _, age)| *age < DELAY);
        Ok(self.new.is_empty() && self.waiting.is_empty() || self.polls > PATIENCE)
    }
}

/// Windows of other programs and whose they are, the top one first.
pub fn others() -> Result<Vec<(HWND, Owner)>> {
    let windows = windows_list::open_windows()?.into_iter();
    let others = windows.filter(|&window| windows_list::process(window) != std::process::id());
    Ok(others
        .map(|window| (window, windows_list::owner(window)))
        .collect())
}
