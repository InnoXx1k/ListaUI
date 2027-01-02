//! The dynamic island: one place for the music, timers, downloads and
//! everything that comes for a moment. It is a window of its own, because it
//! grows out of the bar.

use crate::bar::{self, Bar, STRIP_HEIGHT, Spring};
use crate::canvas::Canvas;
use crate::graphics::Graphics;
use crate::model::Model;
use crate::notifications::Notification;
use crate::screens::Screen;
use crate::settings::{Dock, Edge, IslandPlace, Topic};
use crate::taskband::Progress;
use crate::views::island::{SMALL, dance, large, round, small};
use crate::views::{Action, Look, View};
use crate::windows_list::{self, Window};
use crate::{system, window};
use std::mem::discriminant;
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetCapture, ReleaseCapture, SetCapture, VK_LBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

/// Space between the island and the edge of its bar or of the screen.
const MARGIN: f32 = 3.0;
/// Space between it and the circle with the second thing.
const GAP: f32 = 8.0;

/// Long work of a program.
#[derive(Clone, PartialEq)]
pub struct Download {
    pub window: Window,
    pub name: String,
    /// How much is done, 0 to 1.
    pub value: f32,
}

#[derive(Clone, PartialEq)]
pub enum Shown {
    /// Nothing goes on, so the next event.
    Idle,
    Music,
    Timer,
    /// The computer will turn off.
    Leaving,
    Download(Download),
    /// A window made small in the corner.
    Corner(Window),
    /// The user holds a window over the island.
    Catch,
    // The rest comes only for a moment.
    News(Notification),
    Level {
        symbol: &'static str,
        value: f32,
    },
    Said {
        symbol: &'static str,
        text: String,
    },
    Charger,
    /// Work of this program is finished.
    Done(String),
    TimeUp,
}

impl Shown {
    fn is_same(&self, other: &Shown) -> bool {
        discriminant(self) == discriminant(other)
    }
}

/// What goes on, the same for the islands on all screens.
#[derive(Default)]
pub struct Topics {
    /// The newest first.
    live: Vec<Shown>,
    /// Comes for a moment; with the polls until it goes away and whether all
    /// of it is shown at once.
    flash: Option<(Shown, u32, bool)>,
    /// A window made small, and how large it was.
    pub corner: Option<(HWND, (i32, i32))>,
    /// The user holds a window over the island.
    pub catches: bool,
    song: Option<String>,
    playing: Option<bool>,
    /// Polls until the last change is no longer new.
    fresh: u32,
    plugged_in: Option<bool>,
}

/// How long something stays, in polls: 3 and 4 seconds.
const CHARGER: u32 = 15;
const SONG: u32 = 20;
/// How long a change brings out the island at the top: 4 seconds.
const FRESH: u32 = 20;

impl Topics {
    /// Compares what goes on with the last time.
    pub fn follow(&mut self, model: &Model) {
        let settings = &model.settings;
        let hides = |topic| settings.island_hides.contains(&topic);
        let mut now = Vec::new();
        if model.status.track().is_some() && !hides(Topic::Music) {
            now.push(Shown::Music);
        }
        if model.timer.is_some() && !hides(Topic::Timer) {
            now.push(Shown::Timer);
        }
        if model.planned.is_some() && !hides(Topic::Timer) {
            now.push(Shown::Leaving);
        }
        if !hides(Topic::Download) {
            now.extend(self.download(model).map(Shown::Download));
        }
        let is_open = |window| unsafe { IsWindow(Some(window)) }.as_bool();
        self.corner.take_if(|(window, _)| !is_open(*window));
        if let Some((window, _)) = self.corner {
            now.push(Shown::Corner(windows_list::describe(window)));
        }
        let old = std::mem::take(&mut self.live);
        for known in &old {
            match now.iter().position(|one| one.is_same(known)) {
                Some(index) => self.live.push(now.remove(index)),
                None => self.finished(known),
            }
        }
        let playing = model.status.track().map(|track| track.playing);
        let paused = std::mem::replace(&mut self.playing, playing) != playing;
        let paused = paused && !hides(Topic::Music);
        self.fresh = if !now.is_empty() || self.live.len() < old.len() || paused {
            FRESH
        } else {
            self.fresh.saturating_sub(1)
        };
        // What has just started goes first.
        self.live.splice(0..0, now);
        self.follow_song(model, hides(Topic::Music));
        let plugged_in = model.status.battery.map(|battery| battery.plugged_in);
        if self.plugged_in == Some(false) && plugged_in == Some(true) && !hides(Topic::Charger) {
            self.flash(Shown::Charger, CHARGER);
        }
        self.plugged_in = plugged_in;
        if let Some((_, polls, _)) = &mut self.flash {
            *polls -= 1;
            if *polls == 0 {
                self.flash = None;
            }
        }
    }

    /// The window that has the most of its work done.
    fn download(&self, model: &Model) -> Option<Download> {
        let running = model
            .marks
            .iter()
            .filter_map(|mark| match mark.progress()? {
                Progress::Running(value) | Progress::Paused(value) => Some((mark.window, value)),
                _ => None,
            });
        let (window, value) = running.max_by(|a, b| a.1.total_cmp(&b.1))?;
        let window = windows_list::describe(window);
        let file = window.path.rsplit('\\').next().unwrap_or_default();
        let mut apps = model.installed.apps.iter();
        let app = apps.find(|app| app.path == window.path || app.exe == window.path);
        let name = app.map_or(file.trim_end_matches(".exe"), |app| &app.name);
        Some(Download {
            name: name.into(),
            window,
            value,
        })
    }

    fn finished(&mut self, known: &Shown) {
        /// Programs often end without telling about the last percents.
        const NEARLY: f32 = 0.9;
        if let Shown::Download(download) = known
            && download.value > NEARLY
        {
            self.flash(Shown::Done(download.name.clone()), CHARGER);
        }
    }

    /// A new song opens the island for a moment.
    fn follow_song(&mut self, model: &Model, hidden: bool) {
        let track = model.status.track();
        let song = track.map(|track| format!("{}\n{}", track.title, track.artist));
        let before = std::mem::replace(&mut self.song, song);
        let plays = track.is_some_and(|track| track.playing);
        if before.is_some() && before != self.song && plays && !hidden {
            self.bring(&Shown::Music);
            if self.flash.is_none() {
                self.flash = Some((Shown::Music, SONG, true));
            }
        }
    }

    /// Brings out the island at the top as if something has changed.
    pub fn refresh(&mut self) {
        self.fresh = FRESH;
    }

    pub fn flash(&mut self, shown: Shown, polls: u32) {
        self.flash = Some((shown, polls, false));
    }

    /// Ends what came for a moment.
    pub fn end_flash(&mut self) {
        self.flash = None;
    }

    /// The notification that is just shown.
    pub fn news(&self) -> Option<&Notification> {
        match &self.flash {
            Some((Shown::News(one), ..)) => Some(one),
            _ => None,
        }
    }

    fn bring(&mut self, shown: &Shown) {
        if let Some(index) = self.live.iter().position(|one| one.is_same(shown)) {
            let one = self.live.remove(index);
            self.live.insert(0, one);
        }
    }

    pub fn bring_second(&mut self) {
        if self.live.len() > 1 {
            self.live.swap(0, 1);
        }
    }

    /// None when there is nothing to show.
    fn first(&self, model: &Model) -> Option<Shown> {
        if self.catches {
            return Some(Shown::Catch);
        }
        let flash = self.flash.as_ref().map(|(shown, ..)| shown);
        let first = flash.or(self.live.first()).cloned();
        let idle = !model.settings.island_hides.contains(&Topic::Event);
        first.or_else(|| idle.then_some(Shown::Idle))
    }

    fn second(&self) -> Option<&Shown> {
        let busy = self.flash.is_some() || self.catches;
        self.live.get(1).filter(|_| !busy)
    }

    fn opens(&self) -> bool {
        self.flash.as_ref().is_some_and(|(_, _, opens)| *opens)
    }
}

/// One window with its picture.
struct Bubble {
    hwnd: HWND,
    canvas: Canvas,
    shown: Option<Shown>,
    large: bool,
    visible: bool,
}

impl Bubble {
    /// It stays above the bar, which owns it.
    fn new(graphics: Rc<Graphics>, screen: Screen, bar: HWND) -> Result<Self> {
        let hwnd = window::create(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)?;
        unsafe { SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, bar.0 as isize) };
        Ok(Self {
            hwnd,
            canvas: Canvas::new(graphics, hwnd, screen)?,
            shown: None,
            large: false,
            visible: false,
        })
    }

    /// The same thing only changes its numbers, another one fades in.
    fn set(&mut self, shown: Shown, large: bool, view: View, model: &Model) -> Result<()> {
        let known = self.shown.as_ref();
        let same = known.is_some_and(|known| known.is_same(&shown)) && self.large == large;
        if same && self.canvas.is_moving() {
            return Ok(());
        }
        (self.shown, self.large) = (Some(shown), large);
        if same {
            self.canvas.set_view(view, model)
        } else {
            self.canvas.change_view(view, model)
        }
    }

    fn show(&mut self, visible: bool) {
        if visible != self.visible {
            let how = if visible { SW_SHOWNA } else { SW_HIDE };
            let _ = unsafe { ShowWindow(self.hwnd, how) };
            self.visible = visible;
        }
    }

    fn rect(&self) -> RECT {
        let mut rect = RECT::default();
        if self.visible {
            // Fails only for a window that is gone, and ours is not.
            let _ = unsafe { GetWindowRect(self.hwnd, &mut rect) };
        }
        rect
    }
}

impl Drop for Bubble {
    fn drop(&mut self) {
        // It may have gone together with the bar.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// The user holds the island to take it elsewhere.
struct Carried {
    start: POINT,
    /// Where on it the pointer is, as parts of its size.
    inside: (f32, f32),
    moved: bool,
}

/// The island on one screen.
pub struct Island {
    /// Its scale is that of the bar.
    pub screen: Screen,
    dock: Dock,
    place: IslandPlace,
    /// Where on the desktop it is, see the settings.
    at: (f32, f32),
    main: Bubble,
    second: Bubble,
    open: bool,
    width: Spring,
    height: Spring,
    /// Middle of the place on the bar along its edge, in pixels.
    middle: Spring,
    /// How much of the second circle is seen.
    beside: Spring,
    /// 1 when it has no reason to be seen: on the bar it then goes with it.
    hidden: Spring,
    /// How far the bar is behind the edge. The desktop has no such edge, so 1.
    bar_hidden: f32,
    placed: bool,
    /// There is something to show and no program covers the screen.
    present: bool,
    /// Frames since the island at the top was needed, and those that the
    /// pointer spent on its place while it was hidden.
    unused: u32,
    touched: u32,
    /// The user holds the slider of the volume.
    dragged: bool,
    carried: Option<Carried>,
    pressed: Option<Option<Action>>,
    beat: u32,
    last: Option<(POINT, POINT, f32, f32)>,
}

impl Island {
    pub fn new(graphics: &Rc<Graphics>, bar: &Bar, model: &Model) -> Result<Self> {
        let dock = model.settings.dock();
        let screen = Screen {
            scale: bar.screen.scale * dock.size,
            ..bar.screen
        };
        Ok(Self {
            screen,
            dock,
            place: model.settings.island,
            at: model.settings.island_at,
            main: Bubble::new(graphics.clone(), screen, bar.hwnd)?,
            second: Bubble::new(graphics.clone(), screen, bar.hwnd)?,
            open: false,
            width: Spring::new(SMALL),
            height: Spring::new(SMALL),
            middle: Spring::new(0.0),
            beside: Spring::new(0.0),
            hidden: Spring::new(0.0),
            bar_hidden: bar.hidden(),
            placed: false,
            present: false,
            unused: 0,
            touched: 0,
            dragged: false,
            carried: None,
            pressed: None,
            beat: 0,
            last: None,
        })
    }

    pub fn owns(&self, hwnd: HWND) -> bool {
        self.main.hwnd == hwnd || self.second.hwnd == hwnd
    }

    pub fn is_second(&self, hwnd: HWND) -> bool {
        self.second.hwnd == hwnd
    }

    /// It can show something, even when it is hidden just now.
    pub fn is_present(&self) -> bool {
        self.present
    }

    pub fn is_pointed_at(&self) -> bool {
        let cursor = system::cursor();
        cursor.is_some_and(|cursor| system::contains(&self.main.rect(), cursor))
    }

    /// A window held over it would fall into it; it need not be so exact.
    pub fn is_near(&self, cursor: POINT) -> bool {
        const REACH: f32 = 24.0;
        let reach = self.screen.pixels(REACH);
        let rect = self.own_place();
        let near = RECT {
            left: rect.left - reach,
            top: rect.top - reach,
            right: rect.right + reach,
            bottom: rect.bottom + reach,
        };
        self.present && system::contains(&near, cursor)
    }

    /// Where it is or would be.
    fn own_place(&self) -> RECT {
        let (POINT { x, y }, _) = self.positions();
        RECT {
            left: x,
            top: y,
            right: x + self.screen.pixels(self.width.value),
            bottom: y + self.screen.pixels(self.height.value),
        }
    }

    /// On the desktop it hides until something changes or the pointer comes
    /// for it: to the edge of the screen next to it, or for longer to its place.
    fn rests(&mut self, comes: bool) -> bool {
        /// Frames before it hides.
        const WAIT: u32 = 45;
        /// Just passing the edge does not count: 0.1 seconds.
        const TOUCH: u32 = 6;
        /// 0.6 seconds, the user works in the windows there.
        const LONG_TOUCH: u32 = 36;
        let hidden = self.hidden.target != 0.0;
        let place = self.own_place();
        let edge = self.nearest_edge();
        let zone = edge.unwrap_or(place);
        let touches = system::cursor().is_some_and(|cursor| {
            system::contains(&zone, cursor) || (!hidden && system::contains(&place, cursor))
        });
        let enough = if edge.is_some() { TOUCH } else { LONG_TOUCH };
        self.touched = if touches { self.touched + 1 } else { 0 };
        if comes || (touches && !hidden) || self.touched >= enough {
            self.unused = 0;
        } else {
            self.unused = self.unused.saturating_add(1);
        }
        self.unused >= WAIT
    }

    /// The edge of the screen next to the island, None when it lies elsewhere
    /// or when the bar is there.
    fn nearest_edge(&self) -> Option<RECT> {
        const PIXELS: i32 = 3;
        let (place, rect) = (self.own_place(), self.screen.rect);
        let edges = [
            (Edge::Top, self.at.1 == 0.0),
            (Edge::Bottom, self.at.1 == 1.0),
            (Edge::Left, self.at.0 == 0.0),
            (Edge::Right, self.at.0 == 1.0),
        ];
        let mut edges = edges.into_iter();
        let (edge, _) = edges.find(|(edge, near)| *near && *edge != self.dock.edge)?;
        Some(match edge {
            Edge::Top => RECT {
                top: rect.top,
                bottom: rect.top + PIXELS,
                ..place
            },
            Edge::Bottom => RECT {
                top: rect.bottom - PIXELS,
                bottom: rect.bottom,
                ..place
            },
            Edge::Left => RECT {
                left: rect.left,
                right: rect.left + PIXELS,
                ..place
            },
            Edge::Right => RECT {
                left: rect.right - PIXELS,
                right: rect.right,
                ..place
            },
        })
    }

    /// The bar must not hide under it.
    pub fn holds_bar(&self) -> bool {
        self.place == IslandPlace::Bar
            && self.present
            && (self.open || self.carried.is_some() || self.is_pointed_at())
    }

    /// Whether the bar on the side leaves space only for a circle.
    fn is_narrow(&self) -> bool {
        self.place == IslandPlace::Bar && self.dock.edge.is_upright()
    }

    fn build(&mut self, topics: &Topics, model: &Model) -> Result<bool> {
        let Some(shown) = topics.first(model) else {
            self.main.shown = None;
            return Ok(false);
        };
        let grown = (self.open || topics.opens()).then(|| large(&shown, model, self.beat));
        let grown = grown.flatten();
        self.open &= grown.is_some();
        let narrow = self.is_narrow() && topics.flash.is_none() && !topics.catches;
        let is_large = grown.is_some();
        let view = match grown {
            Some(view) => view,
            None if narrow => round(&shown, model),
            None => small(&shown, model, self.beat),
        };
        (self.width.target, self.height.target) = (view.width, view.height);
        if !self.dragged {
            self.main.set(shown, is_large, view, model)?;
        }
        let second = topics.second();
        self.beside.target = f32::from(u8::from(second.is_some()));
        if let Some(second) = second {
            let view = round(second, model);
            self.second.set(second.clone(), false, view, model)?;
        }
        Ok(true)
    }

    /// Returns how long it should be on the bar, 0 when it is not there.
    pub fn update(&mut self, topics: &Topics, model: &Model, covered: bool) -> Result<f32> {
        self.place = model.settings.island;
        if self.carried.is_none() {
            self.at = model.settings.island_at;
        }
        let shown = self.build(topics, model)?;
        self.present = shown && !covered;
        if self.place != IslandPlace::Bar || !shown {
            return Ok(0.0);
        }
        let own = if self.dock.edge.is_upright() {
            self.height.target
        } else {
            self.width.target
        };
        Ok(own + self.beside.target * (SMALL + GAP))
    }

    /// One frame. `slot` is its place on the bar in pixels, `hidden` how far
    /// the bar is behind the edge.
    pub fn animate(
        &mut self,
        slot: Option<RECT>,
        hidden: f32,
        topics: &Topics,
        model: &Model,
        gaming: bool,
    ) -> Result<()> {
        if !self.present {
            self.main.show(false);
            self.second.show(false);
            self.last = None;
            return Ok(());
        }
        if !gaming {
            self.dance(model);
        }
        if let Some(slot) = slot {
            self.middle.target = if self.dock.edge.is_upright() {
                (slot.top + slot.bottom) as f32 / 2.0
            } else {
                (slot.left + slot.right) as f32 / 2.0
            };
            if !std::mem::replace(&mut self.placed, true) {
                self.middle.value = self.middle.target;
            }
        }
        // Another window has taken the pointer, the button may be up by now.
        if unsafe { GetCapture() } != self.main.hwnd {
            self.carried = None;
        }
        // What has just come is seen even when the bar is hidden.
        let comes = self.open || self.carried.is_some() || topics.flash.is_some() || topics.catches;
        let at_top = self.place == IslandPlace::Top;
        let rests = !at_top || self.rests(comes || topics.fresh > 0);
        self.hidden.target = f32::from(u8::from(rests && !comes));
        self.bar_hidden = if at_top { 1.0 } else { hidden };
        let mut moves = false;
        for spring in [&mut self.width, &mut self.height] {
            moves |= spring.step();
        }
        if moves {
            let size = (self.width.value.max(SMALL), self.height.value.max(SMALL));
            self.main.canvas.radius = (size.1 / 2.0).min(26.0);
            self.main.canvas.set_size(Some(size))?;
        }
        if !self.carried.as_ref().is_some_and(|one| one.moved) {
            self.middle.step();
        }
        self.beside.step();
        self.hidden.step();
        self.main.canvas.step();
        self.second.canvas.step();
        let changed = self.main.canvas.update()?;
        // Until there is a second thing its window has no size.
        let second_changed = self.second.shown.is_some() && self.second.canvas.update()?;
        let beside = self.beside.value.clamp(0.0, 1.0);
        let (main, second) = self.positions();
        let opacity = if at_top {
            (1.0 - self.hidden.value).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let place = Some((main, second, beside, opacity));
        if changed || second_changed || place != self.last {
            self.last = place;
            self.main.canvas.show(Some(main), opacity)?;
            self.main.show(opacity > 0.02);
            self.second.show(beside * opacity > 0.02);
            if self.second.visible {
                self.second.canvas.show(Some(second), beside * opacity)?;
            }
        }
        Ok(())
    }

    /// The bars next to the song move while it plays.
    fn dance(&mut self, model: &Model) {
        const FRAMES: u32 = 5;
        self.beat = self.beat.wrapping_add(1);
        let plays = model.status.track().is_some_and(|one| one.playing);
        let music = self.main.shown == Some(Shown::Music);
        if music && plays && self.beat.is_multiple_of(FRAMES) && !self.main.canvas.is_moving() {
            let values = dance(model, self.beat);
            for item in &mut self.main.canvas.view.items {
                if let Look::Bars(old, _) = &mut item.look {
                    old.clone_from(&values);
                    self.main.canvas.dirty = true;
                }
            }
        }
    }

    /// Corners of both windows in pixels.
    fn positions(&self) -> (POINT, POINT) {
        let screen = &self.screen;
        let rect = screen.rect;
        let pixels = |dips: f32| screen.pixels(dips);
        let (width, height) = (
            pixels(self.width.value.max(SMALL)),
            pixels(self.height.value.max(SMALL)),
        );
        let small = pixels(SMALL);
        let way = pixels((SMALL + GAP) * self.beside.value.max(0.0));
        let hidden = pixels(STRIP_HEIGHT * self.hidden.value * self.bar_hidden);
        let margin = pixels(MARGIN);
        if self.place == IslandPlace::Top {
            let free = self.free_space();
            let part = |from, to, share: f32| from + ((to - from) as f32 * share).round() as i32;
            let x = part(free.left, free.right - width - way, self.at.0);
            let y = part(free.top, free.bottom - height, self.at.1);
            // It fades away going a little to its edge.
            const RISE: f32 = 14.0;
            let rise = pixels(RISE * self.hidden.value);
            let y = if self.at.1 > 0.5 { y + rise } else { y - rise };
            let second = x + width - small + way;
            return (POINT { x, y }, POINT { x: second, y });
        }
        let middle = self.middle.value.round() as i32;
        if self.dock.edge.is_upright() {
            let y = (middle - (height + way) / 2)
                .min(rect.bottom - margin - height - way)
                .max(rect.top + margin);
            let second = y + height - small + way;
            return if self.dock.edge == Edge::Left {
                let x = rect.left + margin - hidden;
                (POINT { x, y }, POINT { x, y: second })
            } else {
                let x = rect.right - margin + hidden;
                (
                    POINT { x: x - width, y },
                    POINT {
                        x: x - small,
                        y: second,
                    },
                )
            };
        }
        let x = (middle - (width + way) / 2)
            .min(rect.right - margin - width - way)
            .max(rect.left + margin);
        let second = x + width - small + way;
        if self.dock.edge == Edge::Top {
            let y = rect.top + margin - hidden;
            (POINT { x, y }, POINT { x: second, y })
        } else {
            let y = rect.bottom - margin + hidden;
            (
                POINT { x, y: y - height },
                POINT {
                    x: second,
                    y: y - small,
                },
            )
        }
    }

    /// Where it can be on the desktop. Its scale already has the size of the bar.
    fn free_space(&self) -> RECT {
        let dock = Dock {
            size: 1.0,
            ..self.dock
        };
        bar::free_space(&self.screen, dock)
    }

    /// Returns true when the user takes the island elsewhere.
    pub fn is_carried(&mut self) -> bool {
        const FIRST_STEP: f32 = 6.0;
        let step = self.screen.pixels(FIRST_STEP);
        let (Some(carried), Some(cursor)) = (&mut self.carried, system::cursor()) else {
            return false;
        };
        let (x, y) = (cursor.x - carried.start.x, cursor.y - carried.start.y);
        carried.moved |= x.abs().max(y.abs()) >= step;
        carried.moved
    }

    /// The corner of the held island and its size together with the circle.
    fn carried_to(&self, cursor: POINT) -> (POINT, (i32, i32)) {
        let inside = self.carried.as_ref().map_or((0.5, 0.5), |one| one.inside);
        let length = |spring: &Spring| self.screen.pixels(spring.value.max(SMALL));
        let (width, height) = (length(&self.width), length(&self.height));
        let corner = POINT {
            x: cursor.x - (width as f32 * inside.0) as i32,
            y: cursor.y - (height as f32 * inside.1) as i32,
        };
        let way = self
            .screen
            .pixels((SMALL + GAP) * self.beside.value.max(0.0));
        let size = if self.place == IslandPlace::Bar && self.dock.edge.is_upright() {
            (width, height + way)
        } else {
            (width + way, height)
        };
        (corner, size)
    }

    /// Follows the pointer over the desktop. Edges and the middle attract it.
    pub fn carry_on_desktop(&mut self, cursor: POINT) -> (f32, f32) {
        const NEAR: f32 = 12.0;
        let near = self.screen.pixels(NEAR);
        let (corner, (width, height)) = self.carried_to(cursor);
        let free = self.free_space();
        let share = |at: i32, room: i32, middle: bool| {
            if at < near || room <= 0 {
                0.0
            } else if at > room - near {
                1.0
            } else if middle && (at - room / 2).abs() < near {
                0.5
            } else {
                at as f32 / room as f32
            }
        };
        self.at = (
            share(corner.x - free.left, free.right - free.left - width, true),
            share(corner.y - free.top, free.bottom - free.top - height, false),
        );
        self.at
    }

    /// Follows the pointer along the bar. Returns the middle of the island.
    pub fn carry_on_bar(&mut self, cursor: POINT) -> i32 {
        let (corner, (width, height)) = self.carried_to(cursor);
        let middle = if self.dock.edge.is_upright() {
            corner.y + height / 2
        } else {
            corner.x + width / 2
        };
        (self.middle.value, self.middle.speed) = (middle as f32, 0.0);
        self.placed = true;
        middle
    }

    pub fn refresh(&mut self) {
        self.main.canvas.dirty = true;
        self.second.canvas.dirty = true;
    }

    /// Where it is, for its menu.
    pub fn rect(&self) -> RECT {
        self.main.rect()
    }

    /// A click elsewhere makes it small again.
    pub fn close_when_left(&mut self) -> bool {
        // Also a click that has already ended since the last frame.
        let pressed = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } != 0;
        let left = self.open && pressed && !self.is_pointed_at();
        if left {
            self.open = false;
        }
        left
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn mouse_move(&mut self, point: (i32, i32)) -> Option<f32> {
        if self.dragged {
            return self.main.canvas.slide_to(&Action::Volume, point.0);
        }
        let action = self.main.canvas.action_at(point);
        self.main.canvas.hover(action);
        None
    }

    pub fn mouse_leave(&mut self) {
        self.main.canvas.hover(None);
    }

    /// Returns the volume when the user has pressed its slider.
    pub fn mouse_down(&mut self, point: (i32, i32)) -> Option<f32> {
        let action = self.main.canvas.action_at(point);
        self.dragged = action == Some(Action::Volume);
        self.pressed = Some(action);
        unsafe { SetCapture(self.main.hwnd) };
        if !self.dragged {
            let rect = self.main.rect();
            let part = |at: i32, from: i32, to: i32| (at - from) as f32 / (to - from).max(1) as f32;
            self.carried = system::cursor().map(|start| Carried {
                start,
                inside: (
                    part(start.x, rect.left, rect.right),
                    part(start.y, rect.top, rect.bottom),
                ),
                moved: false,
            });
            return None;
        }
        self.main.canvas.slide_to(&Action::Volume, point.0)
    }

    /// Lets the island go. Returns true if it was moved and not clicked.
    pub fn release(&mut self) -> bool {
        // Fails only if Windows has already taken the pointer back.
        let _ = unsafe { ReleaseCapture() };
        self.carried.take().is_some_and(|carried| carried.moved)
    }

    /// Returns what the user clicked; a click elsewhere opens or closes it.
    pub fn mouse_up(&mut self, point: (i32, i32)) -> Option<Action> {
        if std::mem::take(&mut self.dragged) {
            return None;
        }
        let action = self.main.canvas.action_at(point);
        if self.pressed.take()? != action {
            return None;
        }
        if action.is_none() {
            self.open = !self.main.large;
        }
        action
    }

    /// It stays as long as the user points at it.
    pub fn keep(&self, topics: &mut Topics) {
        /// 1 second.
        const LEAST: u32 = 5;
        if (self.open || self.is_pointed_at())
            && let Some((_, polls, _)) = &mut topics.flash
        {
            *polls = (*polls).max(LEAST);
        }
    }
}

/// The window that the user is moving just now.
pub fn moved_window() -> Option<HWND> {
    if unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } >= 0 {
        return None;
    }
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetGUIThreadInfo(0, &mut info) }.ok()?;
    let moves = info.flags.contains(GUI_INMOVESIZE) && !info.hwndMoveSize.is_invalid();
    moves.then_some(info.hwndMoveSize)
}

/// Makes the window small in the corner of the screen, above all others.
/// Returns how large it was.
pub fn put_in_corner(window: HWND, free: RECT) -> Result<(i32, i32)> {
    /// Part of the width of the screen.
    const SHARE: i32 = 4;
    let mut rect = RECT::default();
    unsafe {
        // Dropping it at the edge of the screen may have made it large.
        let _ = ShowWindow(window, SW_RESTORE);
        GetWindowRect(window, &mut rect)?;
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        let small = (free.right - free.left) / SHARE;
        let tall = small * height / width.max(1);
        SetWindowPos(
            window,
            Some(HWND_TOPMOST),
            free.right - small,
            free.bottom - tall,
            small,
            tall,
            SWP_NOACTIVATE,
        )?;
        // Some windows do not get so small, those are still in the corner.
        let mut real = RECT::default();
        GetWindowRect(window, &mut real)?;
        let (x, y) = (
            free.right - (real.right - real.left),
            free.bottom - (real.bottom - real.top),
        );
        SetWindowPos(
            window,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )?;
        Ok((width, height))
    }
}

/// Back to its size, in the middle of the screen.
pub fn take_from_corner(window: HWND, (width, height): (i32, i32), free: RECT) -> Result<()> {
    let x = (free.left + free.right - width) / 2;
    let y = (free.top + free.bottom - height) / 2;
    unsafe {
        SetWindowPos(
            window,
            Some(HWND_NOTOPMOST),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE,
        )?;
    }
    windows_list::activate(window);
    Ok(())
}
