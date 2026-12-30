//! The bar on one screen: islands with buttons, and how they move.
//! It lies along any edge of the screen. Positions are in DIPs along that
//! edge from its middle.

use crate::apps::{App, Owner};
use crate::calendar;
use crate::graphics::{Align, Area, Bitmap, Color, Font, Graphics, Surface, area, rgba};
use crate::model::Model;
use crate::screens::Screen;
use crate::settings::{
    BarSpot, DesktopWidget, Dock, Edge, IslandPlace, Meter, Settings, Speed, Tile, Topic,
};
use crate::status::Status;
use crate::taskband::{self, Progress};
use crate::views::Switch;
use crate::views::menu::Choice;
use crate::{dragging, stats, system, tray, views, window, windows_list};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::atomic::{AtomicU8, Ordering};
use windows::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

/// The Windows taskbar is 48 DIPs high and keeps that space reserved
/// even when hidden, so the bar floats inside it.
pub const STRIP_HEIGHT: f32 = 48.0;
const TOP: f32 = 3.0;
const HEIGHT: f32 = 42.0;
const MIDDLE: f32 = STRIP_HEIGHT / 2.0;
const PADDING: f32 = 4.0;
const GAP: f32 = 8.0;
const ICON: f32 = 24.0;
/// Percent of the remaining distance that animations cover in one frame.
static EASING: AtomicU8 = AtomicU8::new(22);

pub fn set_speed(speed: Speed) {
    let percent = match speed {
        Speed::None => 100,
        Speed::Slow => 11,
        Speed::Normal => 22,
        Speed::Fast => 38,
    };
    EASING.store(percent, Ordering::Relaxed);
}

/// How fast everything moves, 1 is the usual speed. None without animations.
pub fn pace() -> Option<f32> {
    match EASING.load(Ordering::Relaxed) {
        100 => None,
        percent => Some(f32::from(percent) / 22.0),
    }
}

/// Buttons that open a panel, and the panels without a button.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Widget {
    System,
    Music,
    /// Only a free place, the island is a window of its own.
    Island,
    /// Wi-Fi, Bluetooth, brightness and more.
    Quick,
    Sound,
    Battery,
    /// Also has the calendar, to-dos and notifications.
    Clock,
    Start,
    Search,
    Weather,
    Timer,
    Clipboard,
    /// Programs running in the background.
    Tray,
    /// Opens from the menu, it has no button.
    Settings,
    /// Appears by itself, for example when the timer ends.
    Notice,
    /// Opens after a right click.
    Menu,
    /// Volume or brightness that has just changed.
    Indicator,
    /// Picture of a window above its button.
    Preview,
    /// Alt+Tab.
    Switcher,
    /// Files put aside.
    Shelf,
    /// The recycle bin.
    Bin,
    /// Who uses the microphone or the camera.
    Privacy,
    /// Language of the keyboard.
    Keyboard,
    /// The end of the bar, shows the desktop.
    Corner,
    /// Lists that open next to a tile of the quick settings.
    Wifi,
    Bluetooth,
    Project,
    Refresh,
    Profiles,
    Layouts,
    ScreenTime,
    /// The most used programs and songs of this year.
    Year,
    /// Load and temperature over a game.
    Overlay,
    /// Old and large files.
    Downloads,
    /// The file selected in Explorer.
    Peek,
    /// Programs in the group with this number.
    Group(u64),
    /// A new name for a program or a group.
    Naming,
    /// Offers to return what was just removed.
    TakeBack,
    /// Everything that can be on the bar and on the desktop.
    Edit,
    /// Settings of a desktop widget, next to it.
    Notes,
    Countdown,
    Look(DesktopWidget),
    /// The colour under the pointer.
    Picker,
    /// The first steps, in a window.
    Guide,
    /// The home panel opened from the bell.
    Notifications,
    /// Notifications that have just come.
    Banner,
    /// What a button does.
    Tip,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// The first of the windows that share the button.
    App(HWND),
    /// A pinned program that is not running; the number stands for its path.
    Pinned(u64),
    /// Icon of a program running in the background.
    Tray(tray::Key),
    Widget(Widget),
    /// A part of the quick settings that has no panel of its own.
    Tile(Tile),
}

/// Width of one meter in the first island.
const METER: f32 = 66.0;
/// Height of one meter in a bar on the side.
const SIDE_METER: f32 = 44.0;

/// Where the text next to a symbol starts, and the space behind it.
const LABEL: f32 = 28.0;
const LABEL_END: f32 = 8.0;

impl Kind {
    /// Space along the bar.
    /// Text next to the symbol; its length decides how long the button is.
    fn label(self, model: &Model) -> Option<(String, Font)> {
        match self {
            Kind::Widget(Widget::Weather) => {
                let report = model.weather.report.as_ref()?;
                Some((format!("{}°", report.temperature), Font::Strong))
            }
            Kind::Widget(Widget::Bin) if model.bin.files > 0 => {
                Some((stats::bytes(model.bin.bytes as f32), Font::Small))
            }
            Kind::Widget(Widget::Battery) => {
                let battery = model.status.battery.as_ref()?;
                Some((format!("{} %", battery.percent), Font::Small))
            }
            _ => None,
        }
    }

    fn length(self, model: &Model, upright: bool) -> f32 {
        let meters = model.settings.meters.len();
        match self {
            Kind::Widget(Widget::Start | Widget::Search) | Kind::App(_) | Kind::Pinned(_) => 40.0,
            Kind::Tray(_) => 32.0,
            Kind::Tile(_) => 34.0,
            Kind::Widget(widget) => match (widget, upright) {
                (Widget::System, false) => meters as f32 * METER,
                (Widget::System, true) => meters as f32 * SIDE_METER,
                (Widget::Weather | Widget::Battery, true) => 46.0,
                (Widget::Timer, false) => 58.0,
                (Widget::Privacy, _) => views::privacy::on_bar(model).len() as f32 * 34.0,
                (Widget::Bin, true) if model.bin.files > 0 => 46.0,
                (Widget::Music, false) => 180.0,
                (Widget::Music, true) => 40.0,
                (Widget::Clock, false) => 80.0,
                (Widget::Clock, true) => 46.0,
                (
                    Widget::Quick
                    | Widget::Bin
                    | Widget::Weather
                    | Widget::Battery
                    | Widget::Sound
                    | Widget::Clipboard
                    | Widget::Shelf
                    | Widget::Keyboard,
                    _,
                ) => 34.0,
                // The rest except the arrow has no button.
                _ => 30.0,
            },
        }
    }

    /// Buttons with the same number share one island.
    fn island(self) -> u8 {
        match self {
            Kind::Widget(Widget::System) => 0,
            Kind::Widget(Widget::Music | Widget::Island) => 1,
            Kind::Widget(Widget::Start | Widget::Search) | Kind::App(_) | Kind::Pinned(_) => 2,
            Kind::Widget(_) | Kind::Tray(_) | Kind::Tile(_) => 3,
        }
    }

    /// Name under which the order of the last island is saved.
    fn name(self, model: &Model) -> String {
        match self {
            Kind::Widget(widget) => format!("{widget:?}"),
            Kind::Tile(tile) => format!("{tile:?}"),
            Kind::Tray(key) => {
                let icon = model.tray.iter().find(|icon| icon.key == key);
                icon.map(|icon| icon.program.clone()).unwrap_or_default()
            }
            Kind::App(_) | Kind::Pinned(_) => String::new(),
        }
    }
}

/// How much of a window behind another one is seen.
const LAYER: f32 = 3.5;

/// Width of the corner that shows the desktop.
const CORNER: f32 = 8.0;

/// Number of a pinned program that stays the same when others are unpinned.
pub fn pin_number(app: &App) -> u64 {
    let mut hasher = DefaultHasher::new();
    app.path.hash(&mut hasher);
    hasher.finish()
}

/// One of the four in a group.
const SMALL_ICON: f32 = 11.5;

const BETWEEN_ISLANDS: f32 = 2.0 * PADDING + GAP;

/// Where the islands start, counted from the middle of the screen: next to
/// each other. Each comes with its number and width.
fn floating(islands: &[(u8, f32)]) -> Vec<f32> {
    let gaps = islands.len().saturating_sub(1) as f32 * BETWEEN_ISLANDS;
    let width = islands.iter().map(|(_, width)| width).sum::<f32>() + gaps;
    let mut x = -width / 2.0;
    let mut starts = Vec::new();
    for (_, width) in islands {
        starts.push(x);
        x += width + BETWEEN_ISLANDS;
    }
    starts
}

/// Number of the dynamic island: in a free space, or a fixed part of a side.
const LOOSE: u8 = 1;
const FIXED: u8 = 4;

/// The same for a strip across the screen that reaches `half` of its width to
/// both sides: programs in the middle, the clock at the right end. The dynamic
/// island can lie anywhere between them, `share` tells how far to the right.
fn docked(islands: &[(u8, f32)], half: f32, share: f32) -> Vec<f32> {
    let place = |wanted: &[u8]| islands.iter().position(|(one, _)| wanted.contains(one));
    let programs = place(&[2]).expect("Start is always there");
    let after = &islands[programs + 1..];
    let loose_after = after.first().is_some_and(|(one, _)| *one == LOOSE);
    let right = programs + 1 + usize::from(loose_after);
    let length = |islands: &[(u8, f32)]| -> f32 {
        let lengths = islands.iter().map(|(_, width)| width + BETWEEN_ISLANDS);
        lengths.sum()
    };
    // Every island comes with the space in front of it.
    let end = match &islands[right..] {
        [] => half,
        last => half - GAP + BETWEEN_ISLANDS - length(last),
    };
    let mut starts = Vec::new();
    let mut x = GAP - half;
    for (_, width) in &islands[..programs] {
        starts.push(x);
        x += width + BETWEEN_ISLANDS;
    }
    let width = islands[programs].1;
    // Many programs push it out of the middle.
    let start = (-width / 2.0)
        .round()
        .min(end - BETWEEN_ISLANDS - width - length(&islands[programs + 1..right]))
        .max(x);
    if let Some(index) = place(&[LOOSE]).filter(|index| *index < programs) {
        starts[index] += ((start - x).max(0.0) * share).round();
    }
    starts.push(start);
    x = start + width + BETWEEN_ISLANDS;
    if loose_after {
        let room = end - BETWEEN_ISLANDS - x - islands[programs + 1].1;
        starts.push(x + (room.max(0.0) * share).round());
    }
    x = end;
    for (_, width) in &islands[right..] {
        starts.push(x);
        x += width + BETWEEN_ISLANDS;
    }
    starts
}

pub struct Animated {
    pub value: f32,
    pub target: f32,
}

impl Animated {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            target: value,
        }
    }

    /// Skips the rest of the way. Returns true if there was any.
    pub fn finish(&mut self) -> bool {
        let moved = self.value != self.target;
        self.value = self.target;
        moved
    }

    /// Returns true while still moving.
    pub fn step(&mut self) -> bool {
        let distance = self.target - self.value;
        if distance == 0.0 {
            return false;
        }
        if distance.abs() < 0.01 {
            self.value = self.target;
        } else {
            self.value += distance * f32::from(EASING.load(Ordering::Relaxed)) / 100.0;
        }
        true
    }
}

/// Goes to its target a little further and back.
pub struct Spring {
    pub value: f32,
    pub speed: f32,
    pub target: f32,
    /// The smaller, the longer it swings.
    damping: f32,
}

impl Spring {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            speed: 0.0,
            target: value,
            damping: 26.0,
        }
    }

    /// Swings a few times around zero after a push.
    fn pendulum() -> Self {
        Self {
            damping: 9.0,
            ..Self::new(0.0)
        }
    }

    /// One frame. Returns true while it moves.
    pub fn step(&mut self) -> bool {
        const STIFFNESS: f32 = 300.0;
        /// Longer steps would not be stable.
        const STEP: f32 = 0.004;
        let distance = self.target - self.value;
        if distance == 0.0 && self.speed == 0.0 {
            return false;
        }
        let Some(pace) = pace() else {
            (self.value, self.speed) = (self.target, 0.0);
            return true;
        };
        for _ in 0..(4.0 * pace).round() as u32 {
            let force = (self.target - self.value) * STIFFNESS - self.speed * self.damping;
            self.speed += force * STEP;
            self.value += self.speed * STEP;
        }
        if (self.target - self.value).abs() < 0.1 && self.speed.abs() < 2.0 {
            (self.value, self.speed) = (self.target, 0.0);
        }
        true
    }
}

struct Button {
    kind: Kind,
    /// Open windows of the program; empty for all other buttons.
    windows: Vec<HWND>,
    length: f32,
    icon: Option<Bitmap>,
    /// Small icons of the programs in a group.
    group: Vec<Bitmap>,
    letter: String,
    /// What the background program shows now; it can change any time.
    picture: Option<Rc<tray::Picture>>,
    /// Small picture that the program put on its button.
    badge: Option<(Rc<tray::Picture>, Bitmap)>,
    /// Start and length along the bar.
    x: Animated,
    opacity: Animated,
    hover: Animated,
    active: Animated,
    /// How the icon leans after the pointer, in degrees.
    lean: Spring,
    /// The pointer over it has already made it lean.
    pushed: bool,
}

impl Button {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            windows: Vec::new(),
            length: 0.0,
            icon: None,
            group: Vec::new(),
            letter: String::new(),
            picture: None,
            badge: None,
            x: Animated::new(0.0),
            opacity: Animated::new(0.0),
            hover: Animated::new(0.0),
            active: Animated::new(0.0),
            lean: Spring::pendulum(),
            pushed: false,
        }
    }

    fn animated(&mut self) -> [&mut Animated; 4] {
        [
            &mut self.x,
            &mut self.opacity,
            &mut self.hover,
            &mut self.active,
        ]
    }

    fn end(&self) -> f32 {
        self.x.value + self.length
    }

    /// Windows drawn behind the first one. More than two would not be seen.
    fn behind(&self) -> usize {
        self.windows.len().saturating_sub(1).min(2)
    }
}

/// A button of a program and the number of that program, which stays the same
/// when windows come and go.
#[derive(Clone, Copy, PartialEq)]
pub struct Slot {
    pub program: u64,
    pub kind: Kind,
}

/// A button that should be on the bar, with its windows.
type Wanted = (Kind, Vec<HWND>);

/// A button that the user holds.
struct Held {
    kind: Kind,
    /// Where on the bar and on the button the pointer took it.
    start: f32,
    inside: f32,
    moved: bool,
}

pub struct Bar {
    pub hwnd: HWND,
    pub screen: Screen,
    dock: Dock,
    /// The same as in the dock.
    edge: Edge,
    /// Pixels in one DIP of the bar, which grows with its size.
    scale: f32,
    surface: Surface,
    buttons: Vec<Button>,
    /// How much space the dynamic island needs, 0 when it is elsewhere.
    island: f32,
    spot: BarSpot,
    held: Option<Held>,
    /// What the user pressed, a click ends on the same thing.
    pressed: Option<Kind>,
    /// The corner that shows the desktop, None when it is turned off. Its light
    /// under the pointer goes from 0 to 1.
    corner: Option<Animated>,
    /// Button under files that the user is dragging.
    aimed: Option<Kind>,
    /// Where along the bar the pointer was the last time.
    pointer: Option<f32>,
    /// Whose the windows are, and how many times it was checked.
    owners: HashMap<isize, (Owner, u32)>,
    /// The bar slides away when it is not used; otherwise its space is reserved.
    autohide: bool,
    /// 0 when the bar is in place, 1 when it is behind the edge of the screen.
    hiding: Animated,
    /// Frames since the pointer left the bar.
    unused_frames: u32,
    visible: bool,
    dirty: bool,
}

/// The strip of the screen where the bar is, in pixels.
pub fn strip(screen: &Screen, dock: Dock) -> RECT {
    let thickness = screen.pixels(STRIP_HEIGHT * dock.size);
    let mut rect = screen.rect;
    match dock.edge {
        Edge::Bottom => rect.top = rect.bottom - thickness,
        Edge::Top => rect.bottom = rect.top + thickness,
        Edge::Left => rect.right = rect.left + thickness,
        Edge::Right => rect.left = rect.right - thickness,
    }
    rect
}

/// The rest of the screen, a little smaller so that panels do not touch it.
pub fn free_space(screen: &Screen, dock: Dock) -> RECT {
    const MARGIN: f32 = 8.0;
    let (margin, strip) = (screen.pixels(MARGIN), strip(screen, dock));
    let mut rect = RECT {
        left: screen.rect.left + margin,
        top: screen.rect.top + margin,
        right: screen.rect.right - margin,
        bottom: screen.rect.bottom - margin,
    };
    match dock.edge {
        Edge::Bottom => rect.bottom = strip.top - margin,
        Edge::Top => rect.top = strip.bottom + margin,
        Edge::Left => rect.left = strip.right + margin,
        Edge::Right => rect.right = strip.left - margin,
    }
    rect
}

impl Bar {
    pub fn new(graphics: Rc<Graphics>, screen: Screen, settings: &Settings) -> Result<Self> {
        let (dock, autohide) = (settings.dock(), settings.autohide);
        let edge = dock.edge;
        let scale = screen.scale * dock.size;
        let hwnd = window::create(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)?;
        let mut surface = Surface::new(graphics, hwnd, scale)?;
        let rect = strip(&screen, dock);
        surface.resize(SIZE {
            cx: rect.right - rect.left,
            cy: rect.bottom - rect.top,
        })?;
        dragging::accept(hwnd)?;
        if !autohide {
            system::reserve_space(hwnd, rect, edge);
        }
        Ok(Self {
            hwnd,
            screen,
            dock,
            edge,
            scale,
            surface,
            buttons: Vec::new(),
            island: 0.0,
            spot: settings.island_spot,
            held: None,
            pressed: None,
            corner: settings.show_corner.then(|| Animated::new(0.0)),
            aimed: None,
            pointer: None,
            owners: HashMap::new(),
            autohide,
            hiding: Animated::new(0.0),
            unused_frames: 0,
            visible: false,
            dirty: true,
        })
    }

    /// Redraws the bar in the next frame.
    pub fn refresh(&mut self) {
        self.dirty = true;
    }

    /// The others move away from the island as it grows.
    pub fn make_room(&mut self, length: f32) {
        self.island = length;
        let Some(index) = self.island_index() else {
            return;
        };
        if length == 0.0 {
            self.buttons.remove(index);
            self.dirty = true;
        } else {
            self.buttons[index].length = length - 2.0 * PADDING;
        }
        self.layout();
    }

    fn island_index(&self) -> Option<usize> {
        let mut buttons = self.buttons.iter();
        buttons.position(|one| one.kind == Kind::Widget(Widget::Island))
    }

    /// Whether the island held at this point of the screen belongs to the bar.
    /// One that is already there leaves it only when it is pulled away.
    pub fn takes_island(&self, cursor: POINT, is_there: bool) -> bool {
        const PULL: f32 = 24.0;
        let pull = if is_there { self.pixels(PULL) } else { 0 };
        let rect = self.rect();
        let reach = RECT {
            left: rect.left - pull,
            top: rect.top - pull,
            right: rect.right + pull,
            bottom: rect.bottom + pull,
        };
        self.hiding.target == 0.0 && system::contains(&reach, cursor)
    }

    /// Finds the spot for the island whose middle is held at this place, in
    /// pixels of the screen, and lets the others make room for it.
    pub fn move_island(&mut self, middle: i32) -> BarSpot {
        let rect = self.rect();
        let at = self.along((middle - rect.left, middle - rect.top));
        // Without the island the others do not move under the pointer.
        let button = match self.island_index() {
            Some(index) => self.buttons.remove(index),
            None => Button {
                length: self.island - 2.0 * PADDING,
                ..Button::new(Kind::Widget(Widget::Island))
            },
        };
        self.layout();
        let half = button.length / 2.0;
        // In a strip the sides hold on to its ends and the island pushes them.
        let (before, after) = if self.autohide {
            (at, at)
        } else {
            (at - half, at + half)
        };
        let middle = |button: &Button| button.x.target + button.length / 2.0;
        let place = |island| self.buttons.iter().position(|b| b.kind.island() == island);
        let programs = place(2).expect("Start is always there");
        let last = place(3).expect("the clock is always there");
        let start = self.buttons[programs].x.target;
        let end = self.buttons[last - 1].x.target + self.buttons[last - 1].length;
        // How far it is between the lowest and the highest place.
        let share = |from: f32, to: f32| {
            let room = to - from - button.length;
            if room > 0.0 {
                ((at - half - from) / room).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let (index, spot) = if after >= self.buttons[last].x.target - PADDING {
            let passed = self.buttons[last..].iter();
            let passed = passed.take_while(|one| middle(one) < after).count();
            (last + passed, BarSpot::Among)
        } else if at >= (start + end) / 2.0 {
            let to = self.buttons[last].x.target - BETWEEN_ISLANDS;
            (last, BarSpot::Right(share(end + BETWEEN_ISLANDS, to)))
        } else if programs > 0 && before < middle(&self.buttons[0]) {
            (0, BarSpot::First)
        } else {
            let from = match programs {
                0 => GAP - self.center(),
                _ => {
                    let side = &self.buttons[programs - 1];
                    side.x.target + side.length + BETWEEN_ISLANDS
                }
            };
            (
                programs,
                BarSpot::Left(share(from, start - BETWEEN_ISLANDS)),
            )
        };
        self.buttons.insert(index, button);
        self.spot = spot;
        self.dirty = true;
        self.layout();
        spot
    }

    /// The island in a side of the strip is a part of it.
    fn part_of(&self, kind: Kind) -> u8 {
        let fixed = matches!(self.spot, BarSpot::First | BarSpot::Among);
        match kind {
            Kind::Widget(Widget::Island) if fixed => FIXED,
            _ => kind.island(),
        }
    }

    /// Where the buttons start and end on the screen; a strip is as long as the
    /// whole screen.
    pub fn reach(&self) -> (i32, i32) {
        let rect = self.rect();
        if !self.autohide {
            return (rect.left, rect.right);
        }
        let at = |x: f32| rect.left + self.pixels(self.center() + x);
        let start = self.buttons.first().map_or(0.0, |one| one.x.target);
        let end = self
            .buttons
            .last()
            .map_or(0.0, |one| one.x.target + one.length);
        (at(start - PADDING), at(end + PADDING))
    }

    /// The upper edge of what is seen, in pixels.
    pub fn top(&self) -> i32 {
        let above = if self.autohide { TOP } else { 0.0 };
        self.rect().top + self.pixels(above)
    }

    /// How far it is behind the edge, 0 to 1.
    pub fn hidden(&self) -> f32 {
        self.hiding.value
    }

    pub fn update(&mut self, windows: &[HWND], model: &Model, changed: bool) -> Result<()> {
        self.dirty |= changed;
        self.spot = model.settings.island_spot;
        self.update_visibility();
        self.update_buttons(windows, model)?;
        self.layout();
        self.follow_hand();
        Ok(())
    }

    /// One animation frame. The bar does not hide while it is `in_use`.
    pub fn animate(&mut self, model: &Model, in_use: bool) -> Result<()> {
        self.update_hiding(in_use);
        let mut moving = self.hiding.step();
        if let Some(corner) = &mut self.corner {
            moving |= corner.step();
        }
        for button in &mut self.buttons {
            for value in button.animated() {
                moving |= value.step();
            }
            moving |= button.lean.step();
        }
        self.follow_hand();
        self.draw_changes(model, moving)
    }

    /// Shows everything at its final place without any animation.
    pub fn jump(&mut self, model: &Model) -> Result<()> {
        self.update_hiding(false);
        let mut moved = self.hiding.finish();
        for button in &mut self.buttons {
            for value in button.animated() {
                moved |= value.finish();
            }
        }
        self.draw_changes(model, moved)
    }

    fn draw_changes(&mut self, model: &Model, moving: bool) -> Result<()> {
        // Nobody can see changes on a hidden bar, so they cost nothing.
        if moving || (self.dirty && self.hiding.value < 1.0) {
            self.dirty = false;
            self.draw(model)?;
        }
        Ok(())
    }

    fn update_hiding(&mut self, in_use: bool) {
        const FRAMES_BEFORE_HIDING: u32 = 30;
        const EDGE_PIXELS: i32 = 2;
        if !self.autohide {
            return;
        }
        let mut reach = strip(&self.screen, self.dock);
        if self.hiding.target != 0.0 {
            match self.edge {
                Edge::Bottom => reach.top = reach.bottom - EDGE_PIXELS,
                Edge::Top => reach.bottom = reach.top + EDGE_PIXELS,
                Edge::Left => reach.right = reach.left + EDGE_PIXELS,
                Edge::Right => reach.left = reach.right - EDGE_PIXELS,
            }
        }
        let touched = system::cursor().is_some_and(|cursor| system::contains(&reach, cursor));
        let in_use = in_use || self.held.is_some();
        if in_use || touched {
            self.unused_frames = 0;
            self.hiding.target = 0.0;
        } else {
            self.unused_frames += 1;
            if self.unused_frames == FRAMES_BEFORE_HIDING {
                self.hiding.target = 1.0;
            }
        }
    }

    /// The icon under the pointer leans a little the way the pointer goes.
    pub fn hover(&mut self, point: Option<(i32, i32)>) {
        /// In degrees per second.
        const PUSH: f32 = 180.0;
        /// Longer buttons turn less, so that their ends stay on the bar.
        const SHORT: f32 = 56.0;
        let hovered = point.and_then(|point| self.kind_at(point));
        if let Some(corner) = &mut self.corner {
            let on = hovered == Some(Kind::Widget(Widget::Corner));
            corner.target = f32::from(u8::from(on));
        }
        let pointer = point.map(|point| self.along(point));
        let before = std::mem::replace(&mut self.pointer, pointer);
        let way = pointer
            .zip(before)
            .map_or(0.0, |(now, before)| now - before);
        for button in &mut self.buttons {
            let on = hovered == Some(button.kind);
            if on && !button.pushed && way != 0.0 {
                let push = PUSH * (SHORT / button.length).min(1.0);
                button.lean.speed = push.copysign(way);
                button.pushed = true;
            }
            button.pushed &= on;
            button.hover.target = f32::from(u8::from(on));
        }
    }

    /// Shows where the dragged files would go.
    pub fn aim(&mut self, kind: Option<Kind>) {
        self.dirty |= self.aimed != kind;
        self.aimed = kind;
    }

    /// Whether the button at this point changes its place by dragging.
    pub fn press(&mut self, point: (i32, i32)) {
        self.pressed = self.kind_at(point);
        self.held = self.pressed.and_then(|kind| {
            let fixed = [
                Widget::Start,
                Widget::Search,
                Widget::System,
                Widget::Music,
                Widget::Island,
            ];
            if fixed.map(Kind::Widget).contains(&kind) {
                return None;
            }
            let button = self.buttons.iter().find(|button| button.kind == kind)?;
            let start = self.along(point);
            Some(Held {
                kind,
                start,
                inside: start - button.x.value,
                moved: false,
            })
        });
    }

    /// Moves the held button. Returns true when it has changed its place.
    pub fn drag(&mut self, point: (i32, i32)) -> bool {
        const FIRST_STEP: f32 = 6.0;
        let at = self.along(point);
        let Some(held) = &mut self.held else {
            return false;
        };
        if !held.moved && (at - held.start).abs() < FIRST_STEP {
            return false;
        }
        held.moved = true;
        let kind = held.kind;
        self.dirty = true;
        let mut changed = false;
        while let Some(index) = self.buttons.iter().position(|button| button.kind == kind) {
            let group = self.group(kind);
            let passes = |other: usize, after: bool| {
                self.buttons.get(other).is_some_and(|button| {
                    let middle = button.x.target + button.length / 2.0;
                    self.group(button.kind) == group && (at > middle) == after
                })
            };
            let other = if passes(index + 1, true) {
                index + 1
            } else if index > 0 && passes(index - 1, false) {
                index - 1
            } else {
                break;
            };
            self.buttons.swap(index, other);
            self.layout();
            changed = true;
        }
        self.follow_hand();
        changed
    }

    /// Only buttons of the same group change places.
    fn group(&self, kind: Kind) -> u8 {
        match kind {
            // These two stay in front of the programs.
            Kind::Widget(Widget::Start | Widget::Search) => 4,
            // Others can go around the island among them.
            Kind::Widget(Widget::Island) if self.spot == BarSpot::Among => 3,
            _ => kind.island(),
        }
    }

    /// Number of the program: that of its pin, or one made from its name.
    fn program_of(&self, window: HWND, model: &Model) -> u64 {
        let owner = self.owner_of(window);
        let mut pins = model.settings.bar_pins.iter();
        if let Some(pin) = pins.find(|app| app.owns(&owner, &model.installed.apps)) {
            return pin_number(pin);
        }
        let mut hasher = DefaultHasher::new();
        if owner == Owner::default() {
            // Nothing is known about it, so it stays alone.
            (window.0 as isize).hash(&mut hasher);
        } else {
            (owner.path.to_lowercase(), owner.id.to_lowercase()).hash(&mut hasher);
        }
        hasher.finish()
    }

    /// Windows that share the button.
    pub fn windows_of(&self, kind: Kind) -> &[HWND] {
        let mut buttons = self.buttons.iter();
        let button = buttons.find(|button| button.kind == kind);
        button.map_or(&[], |button| &button.windows)
    }

    pub fn is_click(&self, point: (i32, i32)) -> bool {
        self.pressed == self.kind_at(point)
    }

    pub fn is_moving(&self) -> bool {
        self.held.as_ref().is_some_and(|held| held.moved)
    }

    /// The user holds a button without moving it, so it is no click.
    pub fn forget_press(&mut self) {
        self.pressed = None;
    }

    /// Lets the held button go. Returns true if it was moved and not clicked.
    pub fn release(&mut self) -> bool {
        self.held.take().is_some_and(|held| held.moved)
    }

    /// Programs in their order on this bar.
    pub fn slots(&self, model: &Model) -> Vec<Slot> {
        let kinds = self.buttons.iter().map(|button| button.kind);
        let slot = |kind| {
            let program = match kind {
                Kind::App(window) => self.program_of(window, model),
                Kind::Pinned(number) => number,
                _ => return None,
            };
            Some(Slot { program, kind })
        };
        kinds.filter_map(slot).collect()
    }

    /// Names of the buttons in the last island.
    pub fn names(&self, model: &Model) -> Vec<String> {
        let kinds = self.buttons.iter().map(|button| button.kind);
        let last = kinds.filter(|kind| self.group(*kind) == 3);
        last.map(|kind| kind.name(model)).collect()
    }

    /// The held button stays under the pointer.
    fn follow_hand(&mut self) {
        let Some(Held {
            kind,
            inside,
            moved: true,
            ..
        }) = self.held
        else {
            return;
        };
        let Some(cursor) = system::cursor() else {
            return;
        };
        let rect = strip(&self.screen, self.dock);
        let at = self.along((cursor.x - rect.left, cursor.y - rect.top));
        let mut buttons = self.buttons.iter_mut();
        if let Some(button) = buttons.find(|button| button.kind == kind) {
            self.dirty |= button.x.value != at - inside;
            button.x.value = at - inside;
        }
    }

    /// The button under the pointer.
    pub fn hovered(&self) -> Option<Kind> {
        let mut buttons = self.buttons.iter();
        let button = buttons.find(|button| button.hover.target == 1.0);
        button.map(|button| button.kind)
    }

    pub fn kind_at(&self, point: (i32, i32)) -> Option<Kind> {
        let at = self.along(point);
        if self.corner.is_some() && at >= self.center() - CORNER {
            return Some(Kind::Widget(Widget::Corner));
        }
        self.buttons
            .iter()
            .find(|button| at >= button.x.value && at < button.end())
            .map(|button| button.kind)
    }

    pub fn rect(&self) -> RECT {
        strip(&self.screen, self.dock)
    }

    /// The same for a point on the screen.
    pub fn kind_on_screen(&self, (x, y): (i32, i32)) -> Option<Kind> {
        let rect = self.rect();
        self.kind_at((x - rect.left, y - rect.top))
    }

    fn pixels(&self, dips: f32) -> i32 {
        (dips * self.scale).round() as i32
    }

    /// DIPs from the middle of the bar for a point in its window.
    fn along(&self, (x, y): (i32, i32)) -> f32 {
        let pixels = if self.edge.is_upright() { y } else { x };
        pixels as f32 / self.scale - self.center()
    }

    /// Screen pixels of a button, where its panel should open.
    pub fn place_of(&self, kind: Kind) -> Option<RECT> {
        let button = self.buttons.iter().find(|button| button.kind == kind)?;
        let start = self.pixels(self.center() + button.x.target);
        let length = self.pixels(button.length);
        Some(self.part(start, length))
    }

    /// The middle of the bar, for panels without a button.
    pub fn middle(&self) -> RECT {
        self.part(self.pixels(self.center()), 0)
    }

    fn part(&self, start: i32, length: i32) -> RECT {
        let rect = strip(&self.screen, self.dock);
        if self.edge.is_upright() {
            let top = rect.top + start;
            let bottom = top + length;
            RECT {
                top,
                bottom,
                ..rect
            }
        } else {
            let left = rect.left + start;
            let right = left + length;
            RECT {
                left,
                right,
                ..rect
            }
        }
    }

    /// Whole-pixel middle keeps icons and text sharp.
    fn center(&self) -> f32 {
        let rect = self.screen.rect;
        let length = if self.edge.is_upright() {
            rect.bottom - rect.top
        } else {
            rect.right - rect.left
        };
        (length / 2) as f32 / self.scale
    }

    fn update_visibility(&mut self) {
        let visible = !system::is_covered(&self.screen);
        unsafe {
            if visible != self.visible {
                let _ = ShowWindow(self.hwnd, if visible { SW_SHOWNA } else { SW_HIDE });
                self.visible = visible;
            }
            // Other topmost windows could otherwise end up above the bar.
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        }
    }

    fn update_buttons(&mut self, windows: &[HWND], model: &Model) -> Result<()> {
        let mut old = std::mem::take(&mut self.buttons);
        self.find_owners(windows);
        for (kind, windows) in self.wanted(&old, windows, model) {
            // A program keeps its button when the first of its windows closes.
            let same = |button: &Button| {
                button.kind == kind || button.windows.iter().any(|one| windows.contains(one))
            };
            let mut button = match old.iter().position(same) {
                Some(index) => old.remove(index),
                None => self.new_button(kind, model)?,
            };
            self.dirty |= button.windows.len() != windows.len();
            (button.kind, button.windows) = (kind, windows);
            self.buttons.push(button);
        }
        self.dirty |= !old.is_empty();
        for button in &mut self.buttons {
            let active = button.windows.iter().copied().any(windows_list::is_active);
            button.active.target = if active { 1.0 } else { 0.0 };
            button.length = match button.kind {
                Kind::Widget(Widget::Island) => self.island - 2.0 * PADDING,
                kind => match kind.label(model).filter(|_| !self.edge.is_upright()) {
                    Some((text, font)) => {
                        LABEL + self.surface.width_of(&text, font)?.ceil() + LABEL_END
                    }
                    None => kind.length(model, self.edge.is_upright()),
                },
            };
            if !button.windows.is_empty() {
                let mut marks = taskband::marks_of(&model.marks, &button.windows);
                let badge = marks.find_map(|mark| mark.badge.clone());
                let badge = badge.filter(|_| model.settings.badges);
                let known = button
                    .badge
                    .as_ref()
                    .map(|(picture, _)| Rc::as_ptr(picture));
                if known != badge.as_ref().map(Rc::as_ptr) {
                    button.badge = badge.and_then(|picture| {
                        let bitmap = self.surface.load_handle(picture.0).ok()?;
                        Some((picture, bitmap))
                    });
                }
            }
            if let Kind::Tray(key) = button.kind {
                let picture = model.tray.iter().find(|icon| icon.key == key);
                let picture = picture.and_then(|icon| icon.picture.clone());
                if button.picture.as_ref().map(Rc::as_ptr) != picture.as_ref().map(Rc::as_ptr) {
                    // An icon that cannot be read is left out.
                    button.icon = picture
                        .as_ref()
                        .and_then(|picture| self.surface.load_handle(picture.0).ok());
                    button.picture = picture;
                }
            }
        }
        Ok(())
    }

    /// Remembers whose the windows are.
    fn find_owners(&mut self, windows: &[HWND]) {
        // Some programs introduce themselves a moment after opening a window.
        const CHECKS: u32 = 15;
        self.owners
            .retain(|&window, _| windows.iter().any(|known| known.0 as isize == window));
        for &window in windows {
            let (owner, checks) = self.owners.entry(window.0 as isize).or_default();
            if *checks < CHECKS {
                *checks += 1;
                *owner = windows_list::owner(window);
            }
        }
    }

    pub fn owner_of(&self, window: HWND) -> Owner {
        let owner = self.owners.get(&(window.0 as isize));
        owner.map(|(owner, _)| owner.clone()).unwrap_or_default()
    }

    /// Pinned programs go first. Windows already on the bar keep their order,
    /// new ones go last.
    fn wanted(&self, old: &[Button], windows: &[HWND], model: &Model) -> Vec<Wanted> {
        let (settings, status) = (&model.settings, &model.status);
        let mut first = Vec::new();
        let island = |wanted: bool| {
            let kind = (wanted && self.island > 0.0).then_some(Kind::Widget(Widget::Island));
            kind.into_iter()
        };
        first.extend(island(self.spot == BarSpot::First));
        if settings.show_meters && !settings.meters.is_empty() {
            first.push(Kind::Widget(Widget::System));
        }
        first.extend(island(matches!(self.spot, BarSpot::Left(_))));
        if settings.island == IslandPlace::Off && settings.show_music && status.track().is_some() {
            first.push(Kind::Widget(Widget::Music));
        }
        first.push(Kind::Widget(Widget::Start));
        if settings.show_search {
            first.push(Kind::Widget(Widget::Search));
        }

        let mut wanted: Vec<Wanted> = first.into_iter().map(without_windows).collect();
        wanted.extend(self.programs(old, windows, model));
        let after = island(matches!(self.spot, BarSpot::Right(_)));
        let last = last_island(model, island(self.spot == BarSpot::Among));
        wanted.extend(after.chain(last).map(without_windows));
        wanted
    }

    fn programs(&self, old: &[Button], open: &[HWND], model: &Model) -> Vec<Wanted> {
        let settings = &model.settings;
        let known: Vec<HWND> = old.iter().flat_map(|one| one.windows.clone()).collect();
        let new = open.iter().filter(|window| !known.contains(window));
        let known = known.iter().filter(|window| open.contains(window));
        let pins = settings.bar_pins.iter();
        let mut programs: Vec<(u64, Vec<HWND>)> =
            pins.map(|app| (pin_number(app), Vec::new())).collect();
        for &window in known.chain(new) {
            let program = self.program_of(window, model);
            match programs.iter_mut().find(|(number, _)| *number == program) {
                Some((_, windows)) => windows.push(window),
                None => programs.push((program, vec![window])),
            }
        }

        let mut buttons: Vec<(Slot, Vec<HWND>)> = Vec::new();
        for (program, windows) in programs {
            let mut add = |kind, windows| buttons.push((Slot { program, kind }, windows));
            match windows.first() {
                None => add(Kind::Pinned(program), windows),
                Some(&first) if settings.group_windows => add(Kind::App(first), windows),
                Some(_) => {
                    for window in windows {
                        add(Kind::App(window), vec![window]);
                    }
                }
            }
        }
        // As the user arranged them; windows of one program stay together and
        // new programs come last.
        buttons.sort_by_key(|(slot, _)| {
            let place = |same: &dyn Fn(&Slot) -> bool| {
                let place = model.slots.iter().position(same);
                place.unwrap_or(usize::MAX)
            };
            // A program pinned just now stays where its window was.
            let same = |known: &Slot| known.program == slot.program || known.kind == slot.kind;
            let program = place(&same);
            (program, place(&|known| known.kind == slot.kind))
        });
        let buttons = buttons.into_iter();
        buttons.map(|(slot, all)| (slot.kind, all)).collect()
    }

    fn new_button(&self, kind: Kind, model: &Model) -> Result<Button> {
        let mut button = Button::new(kind);
        let (path, name) = match kind {
            Kind::App(window) => {
                let owner = self.owner_of(window);
                let mut customs = model.settings.custom.iter();
                let custom = customs.find(|one| one.app.owns(&owner, &model.installed.apps));
                let path = custom.map_or(owner.path, |one| one.app.path.clone());
                (path, windows_list::title(window))
            }
            Kind::Pinned(number) => {
                let mut pins = model.settings.bar_pins.iter();
                let app = pins.find(|app| pin_number(app) == number);
                let app = app.expect("only pinned programs have such a button");
                if app.is_group() {
                    let size = self.pixels(SMALL_ICON);
                    // A program without an icon is left out.
                    let icons = app.apps.iter().filter_map(|app| {
                        let icon = windows_list::icon(&app.path, size).ok()?;
                        self.surface.load_icon(icon).ok()
                    });
                    button.group = icons.take(4).collect();
                    return Ok(button);
                }
                (app.path.clone(), app.name.clone())
            }
            Kind::Widget(_) | Kind::Tray(_) | Kind::Tile(_) => return Ok(button),
        };
        // Some programs have no readable icon; those show their first letter.
        match windows_list::icon(&path, self.pixels(ICON)) {
            Ok(icon) => button.icon = Some(self.surface.load_icon(icon)?),
            Err(_) => button.letter = name.chars().take(1).collect(),
        }
        Ok(button)
    }

    fn layout(&mut self) {
        let islands: Vec<(u8, f32)> = self
            .buttons
            .chunk_by(|a, b| self.part_of(a.kind) == self.part_of(b.kind))
            .map(|island| {
                let width = island.iter().map(|button| button.length).sum();
                (self.part_of(island[0].kind), width)
            })
            .collect();
        let share = match self.spot {
            BarSpot::Left(share) | BarSpot::Right(share) => share,
            _ => 0.0,
        };
        let starts = if self.autohide {
            floating(&islands)
        } else {
            docked(&islands, self.center(), share)
        };
        let mut positions = Vec::new();
        let islands = self
            .buttons
            .chunk_by(|a, b| self.part_of(a.kind) == self.part_of(b.kind));
        for (island, mut x) in islands.zip(starts) {
            for button in island {
                positions.push(x);
                x += button.length;
            }
        }
        for (button, position) in self.buttons.iter_mut().zip(positions) {
            button.x.target = position;
            // A new button fades in at its place instead of flying there.
            if button.opacity.target == 0.0 {
                button.opacity.target = 1.0;
                button.x.value = button.x.target;
            }
        }
    }

    fn draw(&self, model: &Model) -> Result<()> {
        let hidden = self.hiding.value * STRIP_HEIGHT;
        self.surface.begin(match self.edge {
            Edge::Bottom => (0.0, hidden),
            Edge::Top => (0.0, -hidden),
            Edge::Left => (-hidden, 0.0),
            Edge::Right => (hidden, 0.0),
        })?;
        if !self.autohide {
            // Only the inner edge of the strip is on the screen.
            let length = 2.0 * self.center() + 6.0;
            self.surface.glass(
                match self.edge {
                    Edge::Bottom => area(-2.0, 0.0, length, STRIP_HEIGHT + 2.0),
                    Edge::Top => area(-2.0, -2.0, length, STRIP_HEIGHT + 2.0),
                    Edge::Left => area(-2.0, -2.0, STRIP_HEIGHT + 2.0, length),
                    Edge::Right => area(0.0, -2.0, STRIP_HEIGHT + 2.0, length),
                },
                0.0,
                1.0,
            )?;
        }
        for island in self
            .buttons
            .chunk_by(|a, b| self.part_of(a.kind) == self.part_of(b.kind))
        {
            if island[0].kind == Kind::Widget(Widget::Island) {
                continue;
            }
            if self.autohide {
                let start = island.iter().map(|b| b.x.value).fold(f32::MAX, f32::min);
                let end = island.iter().map(Button::end).fold(f32::MIN, f32::max);
                let opacity = island.iter().map(|b| b.opacity.value).fold(0.0, f32::max);
                let place = self.across(start - PADDING, end - start + 2.0 * PADDING, TOP);
                self.surface.glass(place, HEIGHT / 2.0, opacity)?;
            }
            for button in island {
                self.draw_button(button, model)?;
                if model.editing && self.removal(button.kind, model).is_some() {
                    self.draw_cross(button)?;
                }
            }
        }
        if let Some(corner) = &self.corner {
            let place = self.across(self.center() - CORNER, CORNER, 0.0);
            // Windows gives us clicks only on what is not fully transparent.
            self.surface.shade(place, 0.0, 0.01);
            let line = self.across(self.center() - CORNER, 1.5, TOP + 6.0);
            self.surface.shade(line, 0.75, 0.5 * corner.value);
        }
        self.surface.end()?;
        let rect = strip(&self.screen, self.dock);
        let position = POINT {
            x: rect.left,
            y: rect.top,
        };
        self.surface.show_at(position, 1.0)
    }

    /// Shows that a click takes the button away.
    fn draw_cross(&self, button: &Button) -> Result<()> {
        const SIDE: f32 = 14.0;
        let place = self.across(button.end() - SIDE, SIDE, TOP);
        let place = area(place.left, place.top, SIDE, SIDE);
        self.surface
            .fill(place, SIDE / 2.0, rgba(0xD13438, 1.0), 1.0);
        let style = (Font::SmallSymbol, Align::Center);
        let white = rgba(0xFFFFFF, 1.0);
        self.surface.text("\u{E711}", style, place, white, 1.0)
    }

    /// How the button can be taken off the bar, None when it cannot.
    pub fn removal(&self, kind: Kind, model: &Model) -> Option<Choice> {
        let hide = |switch| Some(Choice::Part { switch, on: true });
        match kind {
            Kind::App(_) | Kind::Pinned(_) => {
                let number = match kind {
                    Kind::App(window) => self.program_of(window, model),
                    Kind::Pinned(number) => number,
                    _ => return None,
                };
                let mut pins = model.settings.bar_pins.iter();
                let app = pins.find(|app| pin_number(app) == number)?.clone();
                Some(if app.is_group() {
                    Choice::Ungroup(app)
                } else {
                    Choice::UnpinFromBar(app)
                })
            }
            Kind::Tray(key) => {
                let icon = model.tray.iter().find(|icon| icon.key == key)?;
                Some(Choice::UnpinTray(icon.program.clone()))
            }
            Kind::Tile(tile) => Some(Choice::RemoveTile(tile)),
            Kind::Widget(widget) => match widget {
                Widget::System => hide(Switch::ShowMeters),
                Widget::Music => hide(Switch::ShowMusic),
                Widget::Search => hide(Switch::ShowSearch),
                Widget::Weather => hide(Switch::ShowWeather),
                Widget::Keyboard => hide(Switch::ShowKeyboard),
                Widget::Clipboard => Some(Choice::RemoveTile(Tile::Clipboard)),
                Widget::Sound => Some(Choice::RemoveTile(Tile::Sound)),
                Widget::Battery => Some(Choice::RemoveTile(Tile::Battery)),
                Widget::Bin => Some(Choice::RemoveTile(Tile::Bin)),
                _ => None,
            },
        }
    }

    /// Part of the bar between its edges, without `margin` on both sides.
    fn across(&self, start: f32, length: f32, margin: f32) -> Area {
        let start = self.center() + start;
        let thickness = STRIP_HEIGHT - 2.0 * margin;
        if self.edge.is_upright() {
            area(margin, start, thickness, length)
        } else {
            area(start, margin, length, thickness)
        }
    }

    fn draw_button(&self, button: &Button, model: &Model) -> Result<()> {
        let opacity = button.opacity.value;
        let aimed = if self.aimed == Some(button.kind) {
            0.16
        } else {
            0.0
        };
        let calls = taskband::marks_of(&model.marks, &button.windows).any(|mark| mark.calls);
        let behind = button.behind();
        for layer in (1..=behind).rev() {
            // Lower and further to the side than the one in front of it.
            let layer = layer as f32;
            let place = self.across(
                button.x.value + 1.0 + layer * LAYER,
                button.length - 2.0 - behind as f32 * LAYER,
                TOP + 4.0 + layer * 2.0,
            );
            self.surface.glass(place, 15.0, opacity)?;
            self.surface.shade(place, 15.0, opacity * 0.10);
        }
        let inside = self.across(
            button.x.value + 1.0,
            button.length - 2.0 - behind as f32 * LAYER,
            TOP + 4.0,
        );
        if behind > 0 {
            self.surface.glass(inside, 17.0, opacity)?;
            self.surface.shade(inside, 17.0, opacity * 0.08);
        }
        if calls {
            let accent = self.surface.palette().accent;
            self.surface.fill(inside, 17.0, accent, 0.35 * opacity);
        }
        let highlight = (button.hover.value * 0.10 + button.active.value * 0.08).max(aimed);
        self.surface.shade(inside, 17.0, opacity * highlight);
        // It stands on the lower edge of the bar.
        let place = self.across(button.x.value, button.length, 0.0);
        let foot = ((place.left + place.right) / 2.0, place.bottom - 6.0);
        self.surface
            .leaned(button.lean.value, foot, || self.draw_content(button, model))
    }

    fn draw_content(&self, button: &Button, model: &Model) -> Result<()> {
        let status = &model.status;
        let opacity = button.opacity.value;
        let behind = button.behind();
        let place = self.across(button.x.value, button.length, 0.0);
        let upright = self.edge.is_upright();
        let (x, y) = (place.left, place.top);
        let (width, height) = (place.right - x, place.bottom - y);
        let middle = (x + width / 2.0, y + height / 2.0);
        let centered = |font| (font, Align::Center);
        match button.kind {
            Kind::Widget(Widget::Start) => self.draw_start(middle, opacity),
            Kind::App(_) | Kind::Pinned(_) => {
                let shift = behind as f32 * LAYER / 2.0;
                let middle = if upright {
                    (middle.0, middle.1 - shift)
                } else {
                    (middle.0 - shift, middle.1)
                };
                self.draw_app(button, middle, model)?;
            }
            Kind::Tray(_) => {
                if let Some(icon) = &button.icon {
                    let place = area(middle.0 - 8.0, middle.1 - 8.0, 16.0, 16.0);
                    self.surface.picture(icon, place, opacity);
                }
            }
            Kind::Tile(tile) => {
                let look = views::quick::look(tile, model);
                if look.on {
                    self.underline(middle, 10.0, self.surface.palette().accent, opacity);
                }
                self.symbol(&look.symbol, place, opacity)?;
                let unread = model.unread();
                if tile == Tile::Notifications && unread > 0 {
                    let badge = area(middle.0 + 1.0, middle.1 - 14.0, 15.0, 15.0);
                    let palette = self.surface.palette();
                    self.surface.fill(badge, 7.5, palette.accent, opacity);
                    let count = unread.min(9).to_string();
                    let style = centered(Font::Small);
                    let color = palette.on_accent;
                    self.surface.text(&count, style, badge, color, opacity)?;
                }
            }
            Kind::Widget(Widget::System) => {
                for (index, &meter) in model.settings.meters.iter().enumerate() {
                    let index = index as f32;
                    if upright {
                        self.draw_side_meter(meter, status, y + index * SIDE_METER, opacity)?;
                    } else {
                        self.draw_meter(meter, status, x + index * METER, opacity)?;
                    }
                }
            }
            Kind::Widget(Widget::Music) if upright => {
                let playing = status.track().is_some_and(|track| track.playing);
                let symbol = if playing { "\u{E769}" } else { "\u{E768}" };
                self.symbol(symbol, place, opacity)?;
            }
            Kind::Widget(Widget::Music) => self.draw_music(status, x, opacity)?,
            Kind::Widget(Widget::Weather) => match &model.weather.report {
                Some(report) => {
                    let text = format!("{}°", report.temperature);
                    let (icon, text_place, style) = if upright {
                        let text = area(x, y + 26.0, width, 16.0);
                        let icon = area(middle.0 - 10.0, y + 5.0, 20.0, 20.0);
                        (icon, text, centered(Font::Small))
                    } else {
                        let text = area(x + LABEL, y, width - LABEL, height);
                        let icon = area(x + 3.0, middle.1 - 11.0, 22.0, 22.0);
                        (icon, text, (Font::Strong, Align::Left))
                    };
                    self.surface.sky(report.sky, report.is_day, icon)?;
                    self.text(&text, style, text_place, opacity)?;
                }
                None => self.symbol("\u{E753}", place, opacity)?,
            },
            Kind::Widget(Widget::Timer) => {
                if let Some(timer) = &model.timer {
                    let text = views::duration(timer.left as u32);
                    self.text(&text, centered(Font::Strong), place, opacity)?;
                }
            }
            Kind::Widget(Widget::Quick) => self.symbol("\u{E9E9}", place, opacity)?,
            Kind::Widget(Widget::Search) => self.symbol("\u{E721}", place, opacity)?,
            Kind::Widget(Widget::Clipboard) => self.symbol("\u{E77F}", place, opacity)?,
            Kind::Widget(Widget::Keyboard) => {
                let code = model.keyboard.as_deref().unwrap_or_default();
                self.text(code, centered(Font::Strong), place, opacity)?;
            }
            Kind::Widget(Widget::Privacy) => {
                for (index, (symbol, used)) in views::privacy::on_bar(model).into_iter().enumerate()
                {
                    let skipped = index as f32 * 34.0;
                    let place = if upright {
                        area(x, y + skipped, width, 34.0)
                    } else {
                        area(x + skipped, y, 34.0, height)
                    };
                    self.symbol(symbol, place, opacity)?;
                    if used {
                        let middle = (
                            (place.left + place.right) / 2.0,
                            (place.top + place.bottom) / 2.0,
                        );
                        self.underline(middle, 10.0, rgba(0xF2913D, 1.0), opacity);
                    }
                }
            }
            Kind::Widget(Widget::Shelf) => self.symbol("\u{E7B8}", place, opacity)?,
            Kind::Widget(Widget::Tray) => {
                // Points away from the edge, where the panel opens.
                let symbol = match self.edge {
                    Edge::Bottom => "\u{E70E}",
                    Edge::Top => "\u{E70D}",
                    Edge::Left => "\u{E76C}",
                    Edge::Right => "\u{E76B}",
                };
                self.symbol(symbol, place, opacity)?;
            }
            Kind::Widget(Widget::Sound) => {
                let muted = status.volume.is_none_or(|volume| volume.muted);
                let symbol = if muted { "\u{E74F}" } else { "\u{E767}" };
                self.symbol(symbol, place, opacity)?;
            }
            Kind::Widget(Widget::Bin) if model.bin.files == 0 => {
                self.symbol("\u{E74D}", place, opacity)?;
            }
            Kind::Widget(Widget::Bin) => {
                if let Some((size, _)) = button.kind.label(model) {
                    self.symbol_and_text("\u{E74D}", &size, place, opacity)?;
                }
            }
            Kind::Widget(Widget::Battery) => {
                if let Some(battery) = status.battery {
                    let text = format!("{} %", battery.percent);
                    let symbol = battery_symbol(battery.percent);
                    self.symbol_and_text(&symbol, &text, place, opacity)?;
                }
            }
            Kind::Widget(Widget::Clock) => {
                let (time, date) = if upright {
                    // The year does not fit on a bar on the side.
                    let today = calendar::today();
                    let date = format!("{}. {}.", today.day, today.month.index + 1);
                    (Font::Small, date)
                } else {
                    (Font::Strong, status.date.clone())
                };
                let place = area(x, middle.1 - 17.0, width, 18.0);
                // Neither does AM or PM.
                let hours = status.time.split_whitespace().next().unwrap_or_default();
                let text = if upright { hours } else { &status.time };
                self.text(text, centered(time), place, opacity)?;
                let place = area(x, middle.1 - 1.0, width, 16.0);
                self.text(&date, centered(Font::Small), place, opacity * 0.7)?;
                if model.unread() > 0 {
                    let dot = area(x + width - 11.0, middle.1 - 15.0, 6.0, 6.0);
                    let accent = self.surface.palette().accent;
                    self.surface.fill(dot, 3.0, accent, opacity);
                }
            }
            // The rest has no button.
            Kind::Widget(_) => {}
        }
        Ok(())
    }

    fn draw_start(&self, (x, y): (f32, f32), opacity: f32) {
        for (dx, dy) in [(-8.5, -8.5), (1.0, -8.5), (-8.5, 1.0), (1.0, 1.0)] {
            let square = area(x + dx, y + dy, 7.5, 7.5);
            self.surface
                .fill(square, 2.5, self.surface.palette().accent, opacity);
        }
    }

    /// A short line under a button; on the side of the screen it stands.
    fn underline(&self, (x, y): (f32, f32), length: f32, color: Color, opacity: f32) {
        const FROM_MIDDLE: f32 = 14.0;
        const WIDTH: f32 = 2.5;
        let line = match self.edge {
            Edge::Bottom | Edge::Top => area(x - length / 2.0, y + FROM_MIDDLE, length, WIDTH),
            Edge::Left => area(x - FROM_MIDDLE - WIDTH, y - length / 2.0, WIDTH, length),
            Edge::Right => area(x + FROM_MIDDLE, y - length / 2.0, WIDTH, length),
        };
        self.surface.fill(line, WIDTH / 2.0, color, opacity);
    }

    fn draw_app(&self, button: &Button, (x, y): (f32, f32), model: &Model) -> Result<()> {
        let opacity = button.opacity.value;
        // One DIP away leaves room for the indicator.
        let (x, y) = match self.edge {
            Edge::Bottom | Edge::Top => (x, y - 1.0),
            Edge::Left => (x + 1.0, y),
            Edge::Right => (x - 1.0, y),
        };
        let place = area(x - ICON / 2.0, y - ICON / 2.0, ICON, ICON);
        if !button.group.is_empty() {
            let card = area(x - 14.0, y - 14.0, 28.0, 28.0);
            self.surface.shade(card, 8.0, 0.12 * opacity);
            for (index, icon) in button.group.iter().enumerate() {
                let left = x - 12.0 + (index % 2) as f32 * 12.5;
                let top = y - 12.0 + (index / 2) as f32 * 12.5;
                let place = area(left, top, SMALL_ICON, SMALL_ICON);
                self.surface.picture(icon, place, opacity);
            }
            return Ok(());
        }
        match &button.icon {
            Some(icon) => self.surface.picture(icon, place, opacity),
            None => self.text(
                &button.letter,
                (Font::Strong, Align::Center),
                place,
                opacity,
            )?,
        }
        if button.windows.is_empty() {
            return Ok(());
        }
        let active = button.active.value;
        let accent = self.surface.palette().accent;
        let mut marks = taskband::marks_of(&model.marks, &button.windows);
        let progress = marks.find_map(taskband::Mark::progress);
        match progress.filter(|_| model.settings.badges) {
            Some(progress) => self.draw_progress(progress, (x, y), opacity),
            None => {
                let opacity = opacity * (0.45 + 0.55 * active);
                self.underline((x, y + 1.0), 4.0 + 10.0 * active, accent, opacity);
            }
        }
        if let Some((_, badge)) = &button.badge {
            let place = area(x + 2.0, y - ICON / 2.0 - 3.0, 14.0, 14.0);
            self.surface.picture(badge, place, opacity);
        }
        Ok(())
    }

    /// What the program says about its download or other long work.
    fn draw_progress(&self, progress: Progress, (x, y): (f32, f32), opacity: f32) {
        const WIDTH: f32 = 28.0;
        let line = |width| area(x - WIDTH / 2.0, y + 14.0, width, 3.5);
        self.surface.shade(line(WIDTH), 1.75, 0.25 * opacity);
        let (color, value) = match progress {
            Progress::Running(value) => (self.surface.palette().accent, value),
            Progress::Paused(value) => (rgba(0xF2B632, 1.0), value),
            Progress::Failed(value) => (rgba(0xE5534B, 1.0), value),
            // Nobody knows how much is left.
            Progress::Unknown => return,
        };
        let filled = line((WIDTH * value).max(3.5));
        self.surface.fill(filled, 1.75, color, opacity);
    }

    /// A ring with its number below.
    fn draw_side_meter(&self, meter: Meter, status: &Status, y: f32, opacity: f32) -> Result<()> {
        let row = |top, height| area(0.0, y + top, STRIP_HEIGHT, height);
        let style = (Font::Small, Align::Center);
        if meter == Meter::Network {
            for (text, top) in status.load.traffic.texts().iter().zip([6.0, 22.0]) {
                self.text(text, style, row(top, 16.0), opacity)?;
            }
            return Ok(());
        }
        if let Some(percent) = status.load.percent(meter) {
            let share = percent as f32 / 100.0;
            let center = (STRIP_HEIGHT / 2.0, y + 14.0);
            self.surface.ring(center, 8.0, share, opacity)?;
        }
        self.text(meter.short_name(), style, row(25.0, 15.0), opacity * 0.7)
    }

    fn draw_meter(&self, meter: Meter, status: &Status, x: f32, opacity: f32) -> Result<()> {
        if meter == Meter::Network {
            for (text, top) in status.load.traffic.texts().iter().zip([8.0, 23.0]) {
                let place = area(x + 6.0, top, METER - 6.0, 16.0);
                self.text(text, (Font::Small, Align::Left), place, opacity)?;
            }
            return Ok(());
        }
        let mut text_left = 8.0;
        // A computer without a graphics driver has nothing to show in the ring.
        if let Some(percent) = status.load.percent(meter) {
            let share = percent as f32 / 100.0;
            self.surface.ring((x + 17.0, MIDDLE), 9.0, share, opacity)?;
            text_left = 32.0;
        }
        let place = |top, height| area(x + text_left, top, METER - text_left, height);
        let style = (Font::Small, Align::Left);
        self.text(&status.load.text(meter), style, place(9.0, 16.0), opacity)?;
        self.text(meter.short_name(), style, place(23.0, 15.0), opacity * 0.6)
    }

    fn draw_music(&self, status: &Status, x: f32, opacity: f32) -> Result<()> {
        let Some(track) = status.track() else {
            return Ok(());
        };
        let symbol = if track.playing {
            "\u{E769}"
        } else {
            "\u{E768}"
        };
        self.symbol(symbol, area(x + 2.0, 0.0, 32.0, STRIP_HEIGHT), opacity)?;
        // Radio and similar have no artist; the title is then in the middle.
        let title_top = if track.artist.is_empty() { 15.0 } else { 7.0 };
        let title = area(x + 36.0, title_top, 134.0, 18.0);
        self.text(&track.title, (Font::Strong, Align::Left), title, opacity)?;
        let artist = area(x + 36.0, 23.0, 134.0, 16.0);
        self.text(
            &track.artist,
            (Font::Small, Align::Left),
            artist,
            opacity * 0.7,
        )
    }

    /// The text is next to the symbol, or below it in a bar on the side.
    fn symbol_and_text(&self, symbol: &str, text: &str, place: Area, opacity: f32) -> Result<()> {
        let (x, y) = (place.left, place.top);
        let (width, height) = (place.right - x, place.bottom - y);
        let (icon, text_place, align) = if self.edge.is_upright() {
            let text = area(x, y + 26.0, width, 16.0);
            (area(x, y + 4.0, width, 24.0), text, Align::Center)
        } else {
            let text = area(x + LABEL, y, width - LABEL, height);
            (area(x, y, 28.0, height), text, Align::Left)
        };
        self.symbol(symbol, icon, opacity)?;
        self.text(text, (Font::Small, align), text_place, opacity)
    }

    fn symbol(&self, symbol: &str, place: Area, opacity: f32) -> Result<()> {
        self.text(symbol, (Font::Symbol, Align::Center), place, opacity)
    }

    fn text(&self, text: &str, style: (Font, Align), place: Area, opacity: f32) -> Result<()> {
        let color = self.surface.palette().text;
        self.surface.text(text, style, place, color, opacity)
    }
}

fn without_windows(kind: Kind) -> Wanted {
    (kind, Vec::new())
}

/// Buttons at the end of the bar, as the user arranged them.
fn last_island(model: &Model, island: impl Iterator<Item = Kind>) -> Vec<Kind> {
    let settings = &model.settings;
    let mut last: Vec<Kind> = island.collect();
    if settings.show_privacy && !views::privacy::on_bar(model).is_empty() {
        last.push(Kind::Widget(Widget::Privacy));
    }
    if model.shelf.is_shown() {
        last.push(Kind::Widget(Widget::Shelf));
    }
    if model.timer.is_some() && !settings.island_shows(Topic::Timer) {
        last.push(Kind::Widget(Widget::Timer));
    }
    if settings.show_weather {
        last.push(Kind::Widget(Widget::Weather));
    }
    if model.keyboard.is_some() && settings.show_keyboard {
        last.push(Kind::Widget(Widget::Keyboard));
    }
    if !model.tray.is_empty() {
        last.push(Kind::Widget(Widget::Tray));
    }
    let pins = &settings.tray_pins;
    let pinned = model
        .tray
        .iter()
        .filter(|icon| pins.contains(&icon.program));
    last.extend(pinned.map(|icon| Kind::Tray(icon.key)));
    let tiles = settings.tiles.iter().copied();
    let tiles = tiles.filter(|tile| views::quick::is_available(*tile, model));
    last.extend(tiles.map(|tile| match tile {
        Tile::Clipboard => Kind::Widget(Widget::Clipboard),
        Tile::Sound => Kind::Widget(Widget::Sound),
        Tile::Battery => Kind::Widget(Widget::Battery),
        Tile::Bin => Kind::Widget(Widget::Bin),
        other => Kind::Tile(other),
    }));
    last.push(Kind::Widget(Widget::Quick));
    last.push(Kind::Widget(Widget::Clock));
    // What the user has not placed yet comes first.
    last.sort_by_key(|kind| {
        let name = kind.name(model);
        let place = settings.bar_order.iter().position(|known| *known == name);
        place.map_or(0, |place| place + 1)
    });
    last
}

impl Drop for Bar {
    fn drop(&mut self) {
        if !self.autohide {
            system::release_space(self.hwnd);
        }
        dragging::refuse(self.hwnd);
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Symbols Battery0 to Battery9 follow each other, Battery10 is elsewhere.
pub fn battery_symbol(percent: u8) -> String {
    let symbol = match percent / 10 {
        10.. => 0xE83F,
        tens => 0xE850 + tens as u32,
    };
    char::from_u32(symbol).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_spreads_the_islands() {
        let islands = [(0, 100.0), (1, 180.0), (2, 200.0), (3, 300.0)];
        let starts = docked(&islands, 960.0, 0.0);
        assert_eq!(starts, [-952.0, -836.0, -100.0, 652.0]);
        // Too many programs start right after the left side.
        let islands = [(0, 100.0), (2, 1800.0), (3, 300.0)];
        assert_eq!(docked(&islands, 960.0, 0.0), [-952.0, -836.0, 652.0]);
    }

    #[test]
    fn island_lies_anywhere_on_the_strip() {
        let left = [(0, 100.0), (1, 180.0), (2, 200.0), (3, 300.0)];
        assert_eq!(docked(&left, 960.0, 1.0)[1], -100.0 - 16.0 - 180.0);
        let right = [(0, 100.0), (2, 200.0), (1, 180.0), (3, 300.0)];
        assert_eq!(docked(&right, 960.0, 0.0)[2], 100.0 + 16.0);
        assert_eq!(docked(&right, 960.0, 1.0)[2], 652.0 - 16.0 - 180.0);
        let among = [(2, 200.0), (3, 100.0), (4, 180.0), (3, 200.0)];
        let starts = docked(&among, 960.0, 0.0);
        assert_eq!(starts, [-100.0, 440.0, 556.0, 752.0]);
    }
}
