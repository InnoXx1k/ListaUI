//! The bar on one screen: islands with buttons, and how they move.
//! It lies along any edge of the screen. Positions are in DIPs along that
//! edge from its middle.

use crate::apps::{App, Owner};
use crate::calendar;
use crate::graphics::{Align, Area, Bitmap, Color, Font, Graphics, Surface, area, rgba};
use crate::model::Model;
use crate::screens::Screen;
<<<<<<< HEAD
use crate::settings::{Edge, Meter, Settings, Tile};
=======
use crate::settings::{Dock, Edge, Meter, Settings, Tile};
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
use crate::status::Status;
use crate::taskband::{self, Progress};
use crate::{dragging, system, tray, views, window, windows_list};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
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
/// How much of the remaining distance an animation covers in one frame.
const EASING: f32 = 0.22;

/// Buttons that open a panel, and the panels without a button.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Widget {
    System,
    Music,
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
    /// Settings of a desktop widget, next to it.
    Notes,
    Countdown,
    /// The colour under the pointer.
    Picker,
    /// The first steps, in a window.
    Guide,
<<<<<<< HEAD
=======
    /// The home panel opened from the bell.
    Notifications,
    /// Notifications that have just come.
    Banner,
    /// What a button does.
    Tip,
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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

impl Kind {
    /// Space along the bar. The first island grows with the number of `meters`.
    fn length(self, meters: usize, upright: bool) -> f32 {
        match self {
            Kind::Widget(Widget::Start | Widget::Search) | Kind::App(_) | Kind::Pinned(_) => 40.0,
            Kind::Tray(_) => 32.0,
            Kind::Tile(_) => 34.0,
            Kind::Widget(widget) => match (widget, upright) {
                (Widget::System, false) => meters as f32 * METER,
                (Widget::System, true) => meters as f32 * SIDE_METER,
                (Widget::Weather, false) => 62.0,
                (Widget::Weather | Widget::Battery, true) => 46.0,
                (Widget::Timer, false) => 58.0,
                (Widget::Music, false) => 180.0,
                (Widget::Music, true) => 40.0,
                (Widget::Battery, false) => 62.0,
                (Widget::Clock, false) => 80.0,
                (Widget::Clock, true) => 46.0,
                (
                    Widget::Quick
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
            Kind::Widget(Widget::Music) => 1,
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

<<<<<<< HEAD
=======
/// How much of a window behind another one is seen.
const LAYER: f32 = 3.5;

>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
/// Width of the corner that shows the desktop.
const CORNER: f32 = 8.0;

/// Number of a pinned program that stays the same when others are unpinned.
pub fn pin_number(app: &App) -> u64 {
    let mut hasher = DefaultHasher::new();
    app.path.hash(&mut hasher);
    hasher.finish()
}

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

/// The same for a strip across the screen that reaches `half` of its width to
/// both sides: programs in the middle, the clock at the right end.
fn docked(islands: &[(u8, f32)], half: f32) -> Vec<f32> {
    let end = islands
        .iter()
        .find(|(island, _)| *island == 3)
        .map_or(half, |(_, width)| half - GAP - width);
    let mut x = GAP - half;
    let mut starts = Vec::new();
    for (island, width) in islands {
        let start = match island {
            // Many programs push it out of the middle.
            2 => (-width / 2.0)
                .round()
                .min(end - BETWEEN_ISLANDS - width)
                .max(x),
            3 => end,
            _ => x,
        };
        starts.push(start);
        x = start + width + BETWEEN_ISLANDS;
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
            self.value += distance * EASING;
        }
        true
    }
}

struct Button {
    kind: Kind,
<<<<<<< HEAD
=======
    /// Open windows of the program; empty for all other buttons.
    windows: Vec<HWND>,
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
    length: f32,
    icon: Option<Bitmap>,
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
}

impl Button {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
<<<<<<< HEAD
=======
            windows: Vec::new(),
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
            length: 0.0,
            icon: None,
            letter: String::new(),
            picture: None,
            badge: None,
            x: Animated::new(0.0),
            opacity: Animated::new(0.0),
            hover: Animated::new(0.0),
            active: Animated::new(0.0),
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

/// A button of a program and the pinned program it belongs to. Both are the
/// same when the program is not pinned.
#[derive(Clone, Copy, PartialEq)]
pub struct Slot {
    pub program: Kind,
    pub kind: Kind,
}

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
<<<<<<< HEAD
    edge: Edge,
=======
    dock: Dock,
    /// The same as in the dock.
    edge: Edge,
    /// Pixels in one DIP of the bar, which grows with its size.
    scale: f32,
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
    surface: Surface,
    buttons: Vec<Button>,
    held: Option<Held>,
    /// What the user pressed, a click ends on the same thing.
    pressed: Option<Kind>,
    /// The corner that shows the desktop, None when it is turned off. Its light
    /// under the pointer goes from 0 to 1.
    corner: Option<Animated>,
    /// Button under files that the user is dragging.
    aimed: Option<Kind>,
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
<<<<<<< HEAD
pub fn strip(screen: &Screen, edge: Edge) -> RECT {
    let thickness = screen.pixels(STRIP_HEIGHT);
    let mut rect = screen.rect;
    match edge {
=======
pub fn strip(screen: &Screen, dock: Dock) -> RECT {
    let thickness = screen.pixels(STRIP_HEIGHT * dock.size);
    let mut rect = screen.rect;
    match dock.edge {
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        Edge::Bottom => rect.top = rect.bottom - thickness,
        Edge::Top => rect.bottom = rect.top + thickness,
        Edge::Left => rect.right = rect.left + thickness,
        Edge::Right => rect.left = rect.right - thickness,
    }
    rect
}

/// The rest of the screen, a little smaller so that panels do not touch it.
<<<<<<< HEAD
pub fn free_space(screen: &Screen, edge: Edge) -> RECT {
    const MARGIN: f32 = 8.0;
    let (margin, strip) = (screen.pixels(MARGIN), strip(screen, edge));
=======
pub fn free_space(screen: &Screen, dock: Dock) -> RECT {
    const MARGIN: f32 = 8.0;
    let (margin, strip) = (screen.pixels(MARGIN), strip(screen, dock));
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
    let mut rect = RECT {
        left: screen.rect.left + margin,
        top: screen.rect.top + margin,
        right: screen.rect.right - margin,
        bottom: screen.rect.bottom - margin,
    };
<<<<<<< HEAD
    match edge {
=======
    match dock.edge {
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        Edge::Bottom => rect.bottom = strip.top - margin,
        Edge::Top => rect.top = strip.bottom + margin,
        Edge::Left => rect.left = strip.right + margin,
        Edge::Right => rect.right = strip.left - margin,
    }
    rect
}

impl Bar {
    pub fn new(graphics: Rc<Graphics>, screen: Screen, settings: &Settings) -> Result<Self> {
<<<<<<< HEAD
        let (edge, autohide) = (settings.edge, settings.autohide);
        let hwnd = window::create(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)?;
        let mut surface = Surface::new(graphics, hwnd, screen.scale)?;
        let rect = strip(&screen, edge);
=======
        let (dock, autohide) = (settings.dock(), settings.autohide);
        let edge = dock.edge;
        let scale = screen.scale * dock.size;
        let hwnd = window::create(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)?;
        let mut surface = Surface::new(graphics, hwnd, scale)?;
        let rect = strip(&screen, dock);
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
<<<<<<< HEAD
            edge,
=======
            dock,
            edge,
            scale,
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
            surface,
            buttons: Vec::new(),
            held: None,
            pressed: None,
            corner: settings.show_corner.then(|| Animated::new(0.0)),
            aimed: None,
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

    pub fn update(&mut self, windows: &[HWND], model: &Model, changed: bool) -> Result<()> {
        self.dirty |= changed;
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
<<<<<<< HEAD
        let mut reach = strip(&self.screen, self.edge);
=======
        let mut reach = strip(&self.screen, self.dock);
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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

    pub fn hover(&mut self, point: Option<(i32, i32)>) {
        let hovered = point.and_then(|point| self.kind_at(point));
        if let Some(corner) = &mut self.corner {
            let on = hovered == Some(Kind::Widget(Widget::Corner));
            corner.target = f32::from(u8::from(on));
        }
        for button in &mut self.buttons {
            button.hover.target = f32::from(u8::from(hovered == Some(button.kind)));
<<<<<<< HEAD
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
            let fixed = [Widget::Start, Widget::Search, Widget::System, Widget::Music];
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
            _ => kind.island(),
        }
    }

    /// Number of the pinned program that the button belongs to.
    fn pin_of(&self, kind: Kind, model: &Model) -> Option<u64> {
        let mut pins = model.settings.bar_pins.iter();
        match kind {
            Kind::Pinned(number) => Some(number),
            Kind::App(window) => {
                let owner = self.owner_of(window);
                pins.find(|app| app.owns(&owner, &model.installed.apps))
                    .map(pin_number)
            }
            _ => None,
        }
    }

    pub fn is_click(&self, point: (i32, i32)) -> bool {
        self.pressed == self.kind_at(point)
    }

    pub fn is_moving(&self) -> bool {
        self.held.as_ref().is_some_and(|held| held.moved)
    }

    /// Lets the held button go. Returns true if it was moved and not clicked.
    pub fn release(&mut self) -> bool {
        self.held.take().is_some_and(|held| held.moved)
    }

    /// Programs in their order on this bar.
    pub fn slots(&self, model: &Model) -> Vec<Slot> {
        let kinds = self.buttons.iter().map(|button| button.kind);
        let programs = kinds.filter(|kind| matches!(kind, Kind::App(_) | Kind::Pinned(_)));
        let slot = |kind| Slot {
            program: self.pin_of(kind, model).map_or(kind, Kind::Pinned),
            kind,
        };
        programs.map(slot).collect()
    }

    /// Names of the buttons in the last island.
    pub fn names(&self, model: &Model) -> Vec<String> {
        let kinds = self.buttons.iter().map(|button| button.kind);
        let last = kinds.filter(|kind| kind.island() == 3);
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
        let rect = strip(&self.screen, self.edge);
        let at = self.along((cursor.x - rect.left, cursor.y - rect.top));
        let mut buttons = self.buttons.iter_mut();
        if let Some(button) = buttons.find(|button| button.kind == kind) {
            self.dirty |= button.x.value != at - inside;
            button.x.value = at - inside;
=======
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        }
    }

    /// Shows where the dragged files would go.
    pub fn aim(&mut self, kind: Option<Kind>) {
        self.dirty |= self.aimed != kind;
        self.aimed = kind;
    }

<<<<<<< HEAD
=======
    /// Whether the button at this point changes its place by dragging.
    pub fn press(&mut self, point: (i32, i32)) {
        self.pressed = self.kind_at(point);
        self.held = self.pressed.and_then(|kind| {
            let fixed = [Widget::Start, Widget::Search, Widget::System, Widget::Music];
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
        let last = kinds.filter(|kind| kind.island() == 3);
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

>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
<<<<<<< HEAD
        strip(&self.screen, self.edge)
=======
        strip(&self.screen, self.dock)
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
    }

    /// The same for a point on the screen.
    pub fn kind_on_screen(&self, (x, y): (i32, i32)) -> Option<Kind> {
        let rect = self.rect();
        self.kind_at((x - rect.left, y - rect.top))
    }

<<<<<<< HEAD
    /// DIPs from the middle of the bar for a point in its window.
    fn along(&self, (x, y): (i32, i32)) -> f32 {
        let pixels = if self.edge.is_upright() { y } else { x };
        pixels as f32 / self.screen.scale - self.center()
=======
    fn pixels(&self, dips: f32) -> i32 {
        (dips * self.scale).round() as i32
    }

    /// DIPs from the middle of the bar for a point in its window.
    fn along(&self, (x, y): (i32, i32)) -> f32 {
        let pixels = if self.edge.is_upright() { y } else { x };
        pixels as f32 / self.scale - self.center()
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
    }

    /// Screen pixels of a button, where its panel should open.
    pub fn place_of(&self, kind: Kind) -> Option<RECT> {
        let button = self.buttons.iter().find(|button| button.kind == kind)?;
<<<<<<< HEAD
        let start = self.screen.pixels(self.center() + button.x.target);
        let length = self.screen.pixels(button.length);
=======
        let start = self.pixels(self.center() + button.x.target);
        let length = self.pixels(button.length);
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        Some(self.part(start, length))
    }

    /// The middle of the bar, for panels without a button.
    pub fn middle(&self) -> RECT {
<<<<<<< HEAD
        self.part(self.screen.pixels(self.center()), 0)
    }

    fn part(&self, start: i32, length: i32) -> RECT {
        let rect = strip(&self.screen, self.edge);
=======
        self.part(self.pixels(self.center()), 0)
    }

    fn part(&self, start: i32, length: i32) -> RECT {
        let rect = strip(&self.screen, self.dock);
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
<<<<<<< HEAD
        (length / 2) as f32 / self.screen.scale
=======
        (length / 2) as f32 / self.scale
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
<<<<<<< HEAD
        for kind in self.wanted(&old, windows, model) {
            let button = match old.iter().position(|button| button.kind == kind) {
=======
        for (kind, windows) in self.wanted(&old, windows, model) {
            // A program keeps its button when the first of its windows closes.
            let same = |button: &Button| {
                button.kind == kind || button.windows.iter().any(|one| windows.contains(one))
            };
            let mut button = match old.iter().position(same) {
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
            let meters = model.settings.meters.len();
            button.length = button.kind.length(meters, self.edge.is_upright());
<<<<<<< HEAD
            if let Kind::App(window) = button.kind {
                let badge =
                    taskband::mark(&model.marks, window).and_then(|mark| mark.badge.clone());
=======
            if !button.windows.is_empty() {
                let mut marks = taskband::marks_of(&model.marks, &button.windows);
                let badge = marks.find_map(|mark| mark.badge.clone());
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
<<<<<<< HEAD
    fn wanted(&self, old: &[Button], windows: &[HWND], model: &Model) -> Vec<Kind> {
        let open: Vec<Kind> = windows.iter().map(|&window| Kind::App(window)).collect();
        let known: Vec<Kind> = old.iter().map(|button| button.kind).collect();

        let (settings, status) = (&model.settings, &model.status);
        let mut wanted = Vec::new();
        if settings.show_meters && !settings.meters.is_empty() {
            wanted.push(Kind::Widget(Widget::System));
=======
    fn wanted(&self, old: &[Button], windows: &[HWND], model: &Model) -> Vec<Wanted> {
        let (settings, status) = (&model.settings, &model.status);
        let mut first = Vec::new();
        if settings.show_meters && !settings.meters.is_empty() {
            first.push(Kind::Widget(Widget::System));
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        }
        if settings.show_music && status.track.is_some() {
            first.push(Kind::Widget(Widget::Music));
        }
        first.push(Kind::Widget(Widget::Start));
        if settings.show_search {
            first.push(Kind::Widget(Widget::Search));
        }
<<<<<<< HEAD
        let mut windows: Vec<Kind> = known
            .iter()
            .filter(|kind| open.contains(kind))
            .chain(open.iter().filter(|kind| !known.contains(kind)))
            .copied()
            .collect();
        let mut programs = Vec::new();
        for app in &settings.bar_pins {
            let owns = |kind: &mut Kind| {
                matches!(kind, Kind::App(window)
                    if app.owns(&self.owner_of(*window), &model.installed.apps))
            };
            let program = Kind::Pinned(pin_number(app));
            let mut running: Vec<Kind> = windows.extract_if(.., owns).collect();
            if running.is_empty() {
                running.push(program);
            }
            programs.extend(running.into_iter().map(|kind| Slot { program, kind }));
        }
        programs.extend(windows.into_iter().map(|kind| Slot {
            program: kind,
            kind,
        }));
        // As the user arranged them; windows of one program stay together and
        // new programs come last.
        programs.sort_by_key(|slot| {
            let place = |same: &dyn Fn(&Slot) -> bool| {
                let place = model.slots.iter().position(same);
                place.unwrap_or(usize::MAX)
            };
            // A program pinned just now stays where its window was.
            let same = |known: &Slot| known.program == slot.program || known.kind == slot.kind;
            let program = place(&same);
            (program, place(&|known| known.kind == slot.kind))
        });
        wanted.extend(programs.into_iter().map(|slot| slot.kind));
        let mut last = Vec::new();
        if model.shelf.is_shown() {
            last.push(Kind::Widget(Widget::Shelf));
        }
        if model.timer.is_some() {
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
        wanted.append(&mut last);
=======

        let mut wanted: Vec<Wanted> = first.into_iter().map(without_windows).collect();
        wanted.extend(self.programs(old, windows, model));
        wanted.extend(last_island(model).into_iter().map(without_windows));
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
            Kind::App(window) => (self.owner_of(window).path, windows_list::title(window)),
            Kind::Pinned(number) => {
                let mut pins = model.settings.bar_pins.iter();
                let app = pins.find(|app| pin_number(app) == number);
                let app = app.expect("only pinned programs have such a button");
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
        let mut islands: Vec<(u8, f32)> = Vec::new();
        for button in &self.buttons {
            match islands.last_mut() {
                Some((island, width)) if *island == button.kind.island() => *width += button.length,
                _ => islands.push((button.kind.island(), button.length)),
            }
        }
        let starts = if self.autohide {
            floating(&islands)
        } else {
            docked(&islands, self.center())
        };
        let mut positions = Vec::new();
        let islands = self
            .buttons
            .chunk_by(|a, b| a.kind.island() == b.kind.island());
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
            );
        }
        for island in self
            .buttons
            .chunk_by(|a, b| a.kind.island() == b.kind.island())
        {
            if self.autohide {
                let start = island.iter().map(|b| b.x.value).fold(f32::MAX, f32::min);
                let end = island.iter().map(Button::end).fold(f32::MIN, f32::max);
                let opacity = island.iter().map(|b| b.opacity.value).fold(0.0, f32::max);
                let place = self.across(start - PADDING, end - start + 2.0 * PADDING, TOP);
                self.surface.glass(place, HEIGHT / 2.0, opacity);
            }
            for button in island {
                self.draw_button(button, model)?;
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
<<<<<<< HEAD
        let rect = strip(&self.screen, self.edge);
=======
        let rect = strip(&self.screen, self.dock);
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        let position = POINT {
            x: rect.left,
            y: rect.top,
        };
        self.surface.show_at(position, 1.0)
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
        let status = &model.status;
        let opacity = button.opacity.value;
        let aimed = if self.aimed == Some(button.kind) {
            0.16
        } else {
            0.0
        };
<<<<<<< HEAD
        let calls = match button.kind {
            Kind::App(window) => {
                taskband::mark(&model.marks, window).is_some_and(|mark| mark.calls)
            }
            _ => false,
        };
        let inside = self.across(button.x.value + 1.0, button.length - 2.0, TOP + 4.0);
=======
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
            self.surface.glass(place, 15.0, opacity);
            self.surface.shade(place, 15.0, opacity * 0.10);
        }
        let inside = self.across(
            button.x.value + 1.0,
            button.length - 2.0 - behind as f32 * LAYER,
            TOP + 4.0,
        );
        if behind > 0 {
            self.surface.glass(inside, 17.0, opacity);
            self.surface.shade(inside, 17.0, opacity * 0.08);
        }
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        if calls {
            let accent = self.surface.palette().accent;
            self.surface.fill(inside, 17.0, accent, 0.35 * opacity);
        }
        let highlight = (button.hover.value * 0.10 + button.active.value * 0.08).max(aimed);
        self.surface.shade(inside, 17.0, opacity * highlight);

        let place = self.across(button.x.value, button.length, 0.0);
        let upright = self.edge.is_upright();
        let (x, y) = (place.left, place.top);
        let (width, height) = (place.right - x, place.bottom - y);
        let middle = (x + width / 2.0, y + height / 2.0);
        let centered = |font| (font, Align::Center);
        match button.kind {
            Kind::Widget(Widget::Start) => self.draw_start(middle, opacity),
<<<<<<< HEAD
            Kind::App(_) | Kind::Pinned(_) => self.draw_app(button, middle, model)?,
=======
            Kind::App(_) | Kind::Pinned(_) => {
                let shift = behind as f32 * LAYER / 2.0;
                let middle = if upright {
                    (middle.0, middle.1 - shift)
                } else {
                    (middle.0 - shift, middle.1)
                };
                self.draw_app(button, middle, model)?;
            }
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
<<<<<<< HEAD
                }
                self.symbol(&look.symbol, place, opacity)?;
=======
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
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
                let playing = status.track.as_ref().is_some_and(|track| track.playing);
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
                        let text = area(x + 32.0, y, width - 32.0, height);
                        let icon = area(x + 6.0, middle.1 - 11.0, 22.0, 22.0);
                        (icon, text, (Font::Strong, Align::Left))
                    };
                    self.surface.sky(report.sky, report.is_day, icon)?;
                    self.text(&text, style, text_place, opacity)?;
                }
                None => self.symbol("\u{E753}", place, opacity)?,
            },
            Kind::Widget(Widget::Timer) => {
                if let Some(timer) = &model.timer {
                    let text = views::minutes(timer.left as u32);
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
            Kind::Widget(Widget::Battery) => {
                if let Some(battery) = status.battery {
                    let text = format!("{} %", battery.percent);
                    let (icon, text_place, align) = if upright {
                        let text = area(x, y + 26.0, width, 16.0);
                        (area(x, y + 4.0, width, 24.0), text, Align::Center)
                    } else {
                        let text = area(x + 27.0, y, width - 27.0, height);
                        (area(x, y, 28.0, height), text, Align::Left)
                    };
                    self.symbol(&battery_symbol(battery.percent), icon, opacity)?;
                    self.text(&text, (Font::Small, align), text_place, opacity)?;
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
<<<<<<< HEAD
                if !model.notifications.list.is_empty() {
=======
                if model.unread() > 0 {
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
        match &button.icon {
            Some(icon) => self.surface.picture(icon, place, opacity),
            None => self.text(
                &button.letter,
                (Font::Strong, Align::Center),
                place,
                opacity,
            )?,
        }
<<<<<<< HEAD
        let Kind::App(window) = button.kind else {
            return Ok(());
        };
        let active = button.active.value;
        let accent = self.surface.palette().accent;
        let mark = taskband::mark(&model.marks, window);
        let progress = mark.and_then(taskband::Mark::progress);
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
=======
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
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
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
        let Some(track) = &status.track else {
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
fn last_island(model: &Model) -> Vec<Kind> {
    let settings = &model.settings;
    let mut last = Vec::new();
    if model.shelf.is_shown() {
        last.push(Kind::Widget(Widget::Shelf));
    }
    if model.timer.is_some() {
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
        assert_eq!(docked(&islands, 960.0), [-952.0, -836.0, -100.0, 652.0]);
        // Too many programs start right after the left side.
        let islands = [(0, 100.0), (2, 1800.0), (3, 300.0)];
        assert_eq!(docked(&islands, 960.0), [-952.0, -836.0, 652.0]);
    }
}
