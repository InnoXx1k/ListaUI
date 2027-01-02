//! Our own pointer of the mouse. Windows hides its pointer and a small window
//! follows the mouse instead; clicks still go through to what is under it.
//!
//! It runs on its own thread, because it must move even when the bar is busy.
//! Whenever it is not sure, the pointer of Windows comes back. Windows also
//! shows it by itself when this program ends, even after a crash.

mod badges;
mod behind;
mod bitmap;
mod canvas;
mod drawing;
mod effects;
mod known;
mod label;
mod material;
mod motion;
mod relief;
mod shapes;
mod wheel;

use crate::settings::{Glide, PointerLook};
use crate::style::Palette;
use crate::{screens, system};
use badges::Watch;
use behind::Reader;
use drawing::{Drawing, Picture};
use effects::{Effects, Wanted};
use known::Known;
use motion::{Input, Motion};
use shapes::Shape;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Power::*;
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
    /// Hue, saturation and lightness of the own colour.
    pub own: (f32, f32, f32),
    pub glide: Glide,
    /// How much it glides, 1 is usual.
    pub amount: f32,
    /// Always exactly where the mouse is.
    pub exact: bool,
    pub size: f32,
    pub shake: bool,
    pub badges: bool,
    /// A dot where the mouse is.
    pub dot: bool,
    /// Glass bends what is behind it.
    pub bends: bool,
    pub drops: bool,
    pub clicks: bool,
    /// It breathes at rest and goes away during a video.
    pub calm: bool,
    /// What is left of the timer, in thousandths.
    pub timer: Option<u32>,
    /// Something listens to a muted microphone.
    pub muted: bool,
}

impl Wish {
    /// Whether it must know what is on the screen under it.
    fn looks_behind(&self) -> bool {
        self.look == PointerLook::Contrast || self.look == PointerLook::Glass && self.bends
    }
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
    effects: Effects,
    watch: Watch,
    reader: Reader,
    /// It is left out of pictures of the screen, so that it does not see itself.
    hidden_from_pictures: bool,
    /// What the user did since the last frame.
    wheel: f32,
    touched: bool,
    /// A program keeps the screen on, as during a video.
    watching: bool,
    /// From 0 to 1.
    seen: f32,
    dark: bool,
    known: Known,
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
            effects: Effects::new(),
            watch: Watch::new(),
            reader: Reader::start(),
            hidden_from_pictures: false,
            wheel: 0.0,
            touched: false,
            watching: false,
            seen: 1.0,
            dark: false,
            known: Known::default(),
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
            let begun = Instant::now();
            let moves = self.step(&wish).unwrap_or_else(|_| {
                self.hide();
                false
            });
            if moves && std::env::var("ZK_TIME").is_ok() {
                use std::io::Write;
                let mut file = std::fs::OpenOptions::new().append(true).create(true).open(std::env::var("ZK_TIME").unwrap()).unwrap();
                let _ = writeln!(file, "{:.2}", begun.elapsed().as_secs_f32() * 1e3);
            }
            if !moves || unsafe { DwmFlush() }.is_err() {
                std::thread::sleep(RESTING);
            }
        }
    }

    fn take_messages(&mut self) {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_INPUT {
                    self.touched = true;
                    self.wheel += wheel::turned(msg.lParam);
                }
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
            wheel: std::mem::take(&mut self.wheel),
            glide: wish.glide,
            exact: wish.exact,
            amount: wish.amount,
            breathes: wish.calm,
            shake: wish.shake,
            scale: self.scale,
        };
        let before = self.motion.at;
        let moved = (
            (place.0 - self.motion.mouse.0) / self.scale,
            (place.1 - self.motion.mouse.1) / self.scale,
        );
        let mut moves = self.motion.step(input, seconds);
        let wanted = Wanted {
            drops: wish.drops,
            clicks: wish.clicks,
        };
        moves |= self
            .effects
            .step(wanted, &input, &self.motion, moved, seconds);
        moves |= self.fade(wish, seconds);
        self.look_behind(wish, shape, scale)?;
        let touched = std::mem::take(&mut self.touched) || input.pressed;
        let badge = self.watch.step(touched, wish.muted, seconds);
        let waits = shape.curl().is_some();
        let behind = self.reader.seen();
        let picture = Picture {
            shape,
            look: wish.look,
            own: wish.own,
            palette: wish.palette,
            badge: badge.filter(|_| wish.badges),
            scale,
            time: if waits {
                self.start.elapsed().as_secs_f32()
            } else {
                0.0
            },
            breath: self.motion.breath(),
            timer: wish.timer,
            opacity: (self.seen * 255.0) as u8,
            dot: wish.dot,
            dark: self.dark,
            behind: behind.version,
        };
        let same = self.last == Some(picture) && before == self.motion.at;
        if moves || !same || !self.visible {
            self.drawing
                .show(self.hwnd, &picture, &self.motion, &self.effects, &behind)?;
            self.last = Some(picture);
        }
        drop(behind);
        self.show()?;
        Ok(moves || waits)
    }

    /// Goes away while a video plays and the mouse rests. Returns whether it
    /// is changing.
    fn fade(&mut self, wish: &Wish, seconds: f32) -> bool {
        const RESTS: f32 = 2.5;
        const TIME: f32 = 0.35;
        let away = wish.calm && self.watching && self.motion.rest > RESTS;
        let goal = if away { 0.0 } else { 1.0 };
        let before = self.seen;
        let step = seconds / TIME;
        self.seen += (goal - self.seen).clamp(-step, step);
        self.seen != before
    }

    /// Lets the screen around the pointer be read when it is needed.
    fn look_behind(&mut self, wish: &Wish, shape: Shape, scale: f32) -> Result<()> {
        /// How much is read around the pointer, and how much it needs itself,
        /// in DIPs. Every reading may hold up the screen, so a large part is
        /// read and used until the pointer leaves it.
        const ROOM: f32 = 300.0;
        const ITSELF: f32 = 50.0;
        let wanted = wish.looks_behind();
        if self.hidden_from_pictures != wanted {
            let affinity = if wanted {
                WDA_EXCLUDEFROMCAPTURE
            } else {
                WDA_NONE
            };
            unsafe { SetWindowDisplayAffinity(self.hwnd, affinity)? };
            self.hidden_from_pictures = wanted;
        }
        if !wanted {
            self.reader.rest();
            return Ok(());
        }
        let around = |room: f32| {
            let (x, y) = self.motion.at;
            RECT {
                left: (x - room) as i32,
                top: (y - room) as i32,
                right: (x + room) as i32,
                bottom: (y + room) as i32,
            }
        };
        let room = ROOM * self.scale;
        let itself = (ITSELF * scale * self.motion.size()).min(room * 0.8);
        self.reader.want_with(around(itself), around(room));
        if wish.look == PointerLook::Contrast {
            let area = drawing::area(shape, &self.motion, scale);
            // Between the two it stays as it was.
            match self.reader.seen().light(area) {
                Some(light) if light < 0.42 => self.dark = true,
                Some(light) if light > 0.58 => self.dark = false,
                _ => {}
            }
        }
        Ok(())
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
            self.watching = screen_is_kept_on()?;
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
        let known = self.shapes.iter().find(|(one, _)| *one == info.hCursor);
        let shape = match known {
            Some((_, shape)) => *shape,
            None => {
                // Programs also have their own shapes, which only they can draw.
                let Some(shape) = self.known.shape(info.hCursor) else {
                    return Ok(None);
                };
                self.shapes.push((info.hCursor, shape));
                shape
            }
        };
        Ok((!self.layers.is_out_of_reach(mouse)).then_some(Seen { mouse, shape }))
    }

    fn show(&mut self) -> Result<()> {
        if !self.visible {
            wheel::listen(self.hwnd, true)?;
            self.visible = true;
            let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNA) };
            self.replace(true);
        }
        if self.layers.is_under_another(self.hwnd) {
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING;
            // Fails only for a window that is gone, and ours is not.
            let _ = unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) };
        }
        Ok(())
    }

    fn hide(&mut self) {
        // Could have failed the last time.
        if self.replaced {
            self.replace(false);
        }
        if self.visible {
            self.visible = false;
            self.last = None;
            self.reader.rest();
            // Fails only when it does not listen.
            let _ = wheel::listen(self.hwnd, false);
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

/// Programs ask for it while a video plays or a call goes on.
fn screen_is_kept_on() -> Result<bool> {
    let mut state = EXECUTION_STATE::default();
    unsafe {
        CallNtPowerInformation(
            SystemExecutionState,
            None,
            0,
            Some((&raw mut state).cast()),
            size_of::<EXECUTION_STATE>() as u32,
        )
        .ok()?;
    }
    Ok(state.contains(ES_DISPLAY_REQUIRED))
}

fn shapes() -> Vec<(HCURSOR, Shape)> {
    let name = |shape| {
        Some(match shape {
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
            // Only programs have the others.
            _ => return None,
        })
    };
    let all = Shape::ALL.into_iter();
    all.filter_map(|shape| Some((unsafe { LoadCursorW(None, name(shape)?) }.ok()?, shape)))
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
