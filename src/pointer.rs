//! Our own pointer of the mouse. Windows hides its pointer and a small window
//! follows the mouse instead; clicks still go through to what is under it.
//!
//! It runs on its own thread, because it must move even when the bar is busy.
//! Whenever it is not sure, the pointer of Windows comes back. Windows also
//! shows it by itself when this program ends, even after a crash.

mod bitmap;
mod canvas;
mod drawing;
mod label;
mod material;
mod motion;
mod relief;
mod shapes;

use crate::settings::{Glide, PointerLook};
use crate::style::Palette;
use crate::{screens, system};
use drawing::{Badge, Drawing, Picture};
use motion::{Input, Motion};
use shapes::Shape;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Magnification::{MagInitialize, MagShowSystemCursor};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Error, Result, s, w};

/// How often the mouse is checked while nothing moves.
const RESTING: Duration = Duration::from_millis(8);
/// The same while our pointer is turned off.
const OFF: Duration = Duration::from_millis(200);
/// How often slower changes are checked: monitors, games and shapes.
const LOOK_AROUND: Duration = Duration::from_millis(250);
/// How long it is gone when the user takes a picture of the screen.
const ASIDE_MS: u64 = 600;

/// The time since the start of Windows when it may come back.
static ASIDE_UNTIL: AtomicU64 = AtomicU64::new(0);

/// What the pointer should be like.
#[derive(Clone, Copy, PartialEq)]
pub struct Wish {
    pub on: bool,
    pub look: PointerLook,
    pub palette: Palette,
    pub glide: Glide,
    pub size: f32,
    pub shake: bool,
    pub badges: bool,
    /// Something listens to a muted microphone.
    pub muted: bool,
}

pub struct Pointer(Arc<Mutex<Option<Wish>>>);

impl Pointer {
    pub fn start() -> Self {
        let wish = Arc::new(Mutex::new(None));
        let shared = wish.clone();
        std::thread::spawn(move || {
            let hand = Hand::new().expect("cannot create the pointer");
            hand.follow(&shared);
        });
        Self(wish)
    }

    pub fn wish(&self, wish: Wish) {
        *self.0.lock().unwrap() = Some(wish);
    }
}

/// Goes away for a moment, so that it is not in a picture of the screen.
pub fn step_aside() {
    let now = unsafe { GetTickCount64() };
    ASIDE_UNTIL.store(now + ASIDE_MS, Relaxed);
    // One frame to notice it and one without the pointer.
    for _ in 0..2 {
        // Fails only without a screen to wait for.
        let _ = unsafe { DwmFlush() };
    }
}

fn is_aside() -> bool {
    unsafe { GetTickCount64() < ASIDE_UNTIL.load(Relaxed) }
}

/// What Windows shows now.
struct Seen {
    mouse: POINT,
    shape: Shape,
}

struct Hand {
    hwnd: HWND,
    layers: Layers,
    drawing: Drawing,
    motion: Motion,
    /// What Windows calls the shapes.
    shapes: Vec<(HCURSOR, Shape)>,
    last: Option<Picture>,
    visible: bool,
    /// The pointer of Windows is hidden.
    replaced: bool,
    /// A game or a video covers the screen with the mouse.
    covered: bool,
    /// Pixels in one DIP where the mouse is.
    scale: f32,
    looked: Instant,
    frame: Instant,
    start: Instant,
}

impl Hand {
    fn new() -> Result<Self> {
        if !unsafe { MagInitialize() }.as_bool() {
            return Err(Error::from_thread());
        }
        let now = Instant::now();
        Ok(Self {
            hwnd: window()?,
            layers: Layers::new()?,
            drawing: Drawing::new()?,
            motion: Motion::new((0.0, 0.0)),
            shapes: shapes(),
            last: None,
            visible: false,
            replaced: false,
            covered: false,
            scale: 1.0,
            looked: now - LOOK_AROUND,
            frame: now,
            start: now,
        })
    }

    fn follow(mut self, shared: &Mutex<Option<Wish>>) -> ! {
        loop {
            self.take_messages();
            let wish = *shared.lock().unwrap();
            let Some(wish) = wish.filter(|wish| wish.on) else {
                self.hide();
                std::thread::sleep(OFF);
                continue;
            };
            // Fails while Windows shows the lock screen or a permission
            // prompt; its own pointer is there until the next try.
            let moves = self.step(&wish).unwrap_or_else(|_| {
                self.hide();
                false
            });
            if !moves || unsafe { DwmFlush() }.is_err() {
                std::thread::sleep(RESTING);
            }
        }
    }

    fn take_messages(&self) {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }

    /// One frame. Returns whether the next one will be different.
    fn step(&mut self, wish: &Wish) -> Result<bool> {
        /// After a longer pause it goes on as if nothing has happened.
        const LONGEST: f32 = 0.05;
        let seconds = self.frame.elapsed().as_secs_f32().clamp(0.001, LONGEST);
        self.frame = Instant::now();
        let seen = self.look()?;
        let Some(Seen { mouse, shape }) = seen.filter(|_| !is_aside()) else {
            self.hide();
            return Ok(false);
        };
        let place = (mouse.x as f32, mouse.y as f32);
        self.drawing.prepare();
        if !self.visible {
            self.motion.jump(place);
        }
        if self.last.is_some_and(|last| last.shape != shape) {
            self.motion.change_shape();
        }
        let scale = self.scale * wish.size;
        let input = Input {
            mouse: place,
            pressed: is_down(VK_LBUTTON) || is_down(VK_RBUTTON),
            glide: wish.glide,
            shake: wish.shake,
            scale: self.scale,
        };
        let before = self.motion.at;
        let moves = self.motion.step(input, seconds);
        let waits = shape.curl().is_some();
        let picture = Picture {
            shape,
            look: wish.look,
            palette: wish.palette,
            badge: wish.badges.then(|| badge(wish.muted)).flatten(),
            scale,
            time: if waits {
                self.start.elapsed().as_secs_f32()
            } else {
                0.0
            },
        };
        let same = self.last == Some(picture) && before == self.motion.at;
        if moves || !same || !self.visible {
            self.drawing.show(self.hwnd, &picture, &self.motion)?;
            self.last = Some(picture);
        }
        self.show();
        Ok(moves || waits)
    }

    /// None when the pointer of Windows, or none at all, should be seen.
    fn look(&mut self) -> Result<Option<Seen>> {
        let mut info = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        unsafe { GetCursorInfo(&mut info)? };
        let mouse = info.ptScreenPos;
        if self.looked.elapsed() >= LOOK_AROUND {
            self.looked = Instant::now();
            self.shapes = shapes();
            let monitor = unsafe { MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST) };
            let screens = screens::all();
            if let Some(screen) = screens.iter().find(|one| one.monitor == monitor) {
                self.scale = screen.scale;
                self.covered = system::is_covered(screen);
            }
            if self.visible {
                // Another program may have brought it back.
                self.replace(true);
            }
        }
        // Programs hide it while the user writes, fingers and pens as well.
        if info.flags != CURSOR_SHOWING || self.covered {
            return Ok(None);
        }
        let mut shapes = self.shapes.iter();
        // Programs also have their own shapes, which only they can draw.
        let Some((_, shape)) = shapes.find(|(known, _)| *known == info.hCursor) else {
            return Ok(None);
        };
        Ok((!self.layers.is_out_of_reach(mouse)).then_some(Seen {
            mouse,
            shape: *shape,
        }))
    }

    fn show(&mut self) {
        if !self.visible {
            self.visible = true;
            let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNA) };
            self.replace(true);
        }
        if self.layers.is_under_another(self.hwnd) {
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING;
            // Fails only for a window that is gone, and ours is not.
            let _ = unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) };
        }
    }

    fn hide(&mut self) {
        // Could have failed the last time.
        if self.replaced {
            self.replace(false);
        }
        if self.visible {
            self.visible = false;
            self.last = None;
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
    }

    /// Hides the pointer of Windows or returns it. Fails only while Windows
    /// shows a permission prompt or the lock screen, and is tried again.
    fn replace(&mut self, replaced: bool) {
        if unsafe { MagShowSystemCursor(!replaced) }.as_bool() {
            self.replaced = replaced;
        }
    }
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

fn badge(muted: bool) -> Option<Badge> {
    let caps_lock = unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 == 1;
    if caps_lock {
        Some(Badge::CapsLock)
    } else {
        muted.then_some(Badge::Muted)
    }
}

fn shapes() -> Vec<(HCURSOR, Shape)> {
    let name = |shape| match shape {
        Shape::Arrow => IDC_ARROW,
        Shape::Hand => IDC_HAND,
        Shape::Text => IDC_IBEAM,
        Shape::Wait => IDC_WAIT,
        Shape::Busy => IDC_APPSTARTING,
        Shape::Cross => IDC_CROSS,
        Shape::Horizontal => IDC_SIZEWE,
        Shape::Vertical => IDC_SIZENS,
        Shape::Falling => IDC_SIZENWSE,
        Shape::Rising => IDC_SIZENESW,
        Shape::Move => IDC_SIZEALL,
        Shape::No => IDC_NO,
        Shape::Help => IDC_HELP,
        Shape::Up => IDC_UPARROW,
    };
    let all = Shape::ALL.into_iter();
    // Windows has all of them.
    all.filter_map(|shape| Some((unsafe { LoadCursorW(None, name(shape)) }.ok()?, shape)))
        .collect()
}

/// Tells the layer of a window.
type GetBand = unsafe extern "system" fn(HWND, *mut u32) -> BOOL;

/// Parts of Windows such as its Start menu lie above all ordinary windows.
/// Windows has no described way to find them.
struct Layers(GetBand);

impl Layers {
    fn new() -> Result<Self> {
        unsafe {
            let library = GetModuleHandleW(w!("user32.dll"))?;
            let get =
                GetProcAddress(library, s!("GetWindowBand")).ok_or_else(Error::from_thread)?;
            Ok(Self(std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                GetBand,
            >(get)))
        }
    }

    /// Whether the window is in the same layer as ours.
    fn is_ordinary(&self, window: HWND) -> bool {
        const DESKTOP: u32 = 1;
        let mut band = 0;
        // Fails for a window closed just now.
        !unsafe { self.0(window, &mut band) }.as_bool() || band == DESKTOP
    }

    /// Our pointer would be under the window there.
    fn is_out_of_reach(&self, mouse: POINT) -> bool {
        let window = unsafe { GetAncestor(WindowFromPoint(mouse), GA_ROOT) };
        !window.is_invalid() && !self.is_ordinary(window)
    }

    /// Menus and tips open above it.
    fn is_under_another(&self, ours: HWND) -> bool {
        let mut window = ours;
        // Fails in front of the first one.
        while let Ok(above) = unsafe { GetWindow(window, GW_HWNDPREV) } {
            if unsafe { IsWindowVisible(above) }.as_bool() && self.is_ordinary(above) {
                return true;
            }
            window = above;
        }
        false
    }
}

fn window() -> Result<HWND> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let name = w!("ListaPointer");
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: name,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(Error::from_thread());
        }
        let style =
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        CreateWindowExW(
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
        )
    }
}

extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
