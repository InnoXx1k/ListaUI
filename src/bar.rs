//! The bar on one screen: islands with buttons, and how they move.
//! Positions are in DIPs from the middle of the screen.

use crate::apps::{App, Owner};
use crate::graphics::{Align, Area, Bitmap, Font, Graphics, Surface, area};
use crate::model::Model;
use crate::screens::Screen;
use crate::settings::{Meter, Tile};
use crate::status::Status;
use crate::{system, tray, views, window, windows_list};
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

/// Buttons that open a panel.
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
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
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

impl Kind {
    /// The first island is as wide as the number of its `meters`.
    fn width(self, meters: usize) -> f32 {
        match self {
            Kind::Widget(Widget::Start | Widget::Search) | Kind::App(_) | Kind::Pinned(_) => 40.0,
            Kind::Tray(_) => 32.0,
            Kind::Tile(_) => 34.0,
            Kind::Widget(Widget::System) => meters as f32 * METER,
            Kind::Widget(Widget::Weather) => 62.0,
            Kind::Widget(Widget::Timer) => 58.0,
            Kind::Widget(Widget::Music) => 180.0,
            Kind::Widget(Widget::Quick | Widget::Sound | Widget::Clipboard) => 34.0,
            Kind::Widget(Widget::Battery) => 62.0,
            Kind::Widget(Widget::Clock) => 80.0,
            // The rest except the arrow has no button.
            Kind::Widget(_) => 30.0,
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
}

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
    width: f32,
    icon: Option<Bitmap>,
    letter: String,
    /// What the background program shows now; it can change any time.
    picture: Option<Rc<tray::Picture>>,
    x: Animated,
    opacity: Animated,
    hover: Animated,
    active: Animated,
}

impl Button {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            width: 0.0,
            icon: None,
            letter: String::new(),
            picture: None,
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

    fn right(&self) -> f32 {
        self.x.value + self.width
    }
}

pub struct Bar {
    pub hwnd: HWND,
    pub screen: Screen,
    surface: Surface,
    buttons: Vec<Button>,
    /// Whose windows are on this screen, and how many times it was checked.
    owners: HashMap<isize, (Owner, u32)>,
    /// The bar slides away when it is not used; otherwise its space is reserved.
    autohide: bool,
    /// 0 when the bar is in place, 1 when it is below the edge of the screen.
    hiding: Animated,
    /// Frames since the pointer left the bar.
    unused_frames: u32,
    visible: bool,
    dirty: bool,
}

impl Bar {
    pub fn new(graphics: Rc<Graphics>, screen: Screen, autohide: bool) -> Result<Self> {
        let hwnd = window::create(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)?;
        let mut surface = Surface::new(graphics, hwnd, screen.scale)?;
        let height = screen.pixels(STRIP_HEIGHT);
        surface.resize(SIZE {
            cx: screen.rect.right - screen.rect.left,
            cy: height,
        })?;
        if !autohide {
            system::reserve_space(hwnd, &screen, height);
        }
        Ok(Self {
            hwnd,
            screen,
            surface,
            buttons: Vec::new(),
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

    /// `windows` are all open windows, the bar picks those on its screen.
    pub fn update(&mut self, windows: &[HWND], model: &Model, changed: bool) -> Result<()> {
        self.dirty |= changed;
        self.update_visibility();
        self.update_buttons(windows, model)?;
        self.layout();
        Ok(())
    }

    /// One animation frame. The bar does not hide while it is `in_use`.
    pub fn animate(&mut self, model: &Model, in_use: bool) -> Result<()> {
        self.update_hiding(in_use);
        let mut moving = self.hiding.step();
        for button in &mut self.buttons {
            for value in button.animated() {
                moving |= value.step();
            }
        }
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
        let rect = self.screen.rect;
        let reach = if self.hiding.target == 0.0 {
            self.screen.pixels(STRIP_HEIGHT)
        } else {
            EDGE_PIXELS
        };
        let touched = system::cursor().is_some_and(|cursor| {
            let across = cursor.x >= rect.left && cursor.x < rect.right;
            across && cursor.y < rect.bottom && cursor.y >= rect.bottom - reach
        });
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

    pub fn hover(&mut self, pixel_x: Option<i32>) {
        let hovered = pixel_x.and_then(|x| self.kind_at(x));
        for button in &mut self.buttons {
            button.hover.target = if hovered == Some(button.kind) {
                1.0
            } else {
                0.0
            };
        }
    }

    /// The window whose button is under the pointer.
    pub fn hovered_window(&self) -> Option<HWND> {
        self.buttons.iter().find_map(|button| match button.kind {
            Kind::App(window) if button.hover.target == 1.0 => Some(window),
            _ => None,
        })
    }

    pub fn kind_at(&self, pixel_x: i32) -> Option<Kind> {
        let x = pixel_x as f32 / self.screen.scale - self.center();
        self.buttons
            .iter()
            .find(|button| x >= button.x.value && x < button.right())
            .map(|button| button.kind)
    }

    /// Middle of a button in screen pixels, where its panel should open.
    pub fn middle_of(&self, kind: Kind) -> Option<i32> {
        let button = self.buttons.iter().find(|button| button.kind == kind)?;
        let x = self.center() + button.x.target + button.width / 2.0;
        Some(self.screen.rect.left + self.screen.pixels(x))
    }

    /// Screen pixels of a button.
    pub fn place_of(&self, kind: Kind) -> Option<RECT> {
        let button = self.buttons.iter().find(|button| button.kind == kind)?;
        let rect = self.screen.rect;
        let left = rect.left + self.screen.pixels(self.center() + button.x.target);
        Some(RECT {
            left,
            top: rect.bottom - self.screen.pixels(STRIP_HEIGHT),
            right: left + self.screen.pixels(button.width),
            bottom: rect.bottom,
        })
    }

    /// Whole-pixel middle keeps icons and text sharp.
    fn center(&self) -> f32 {
        let width = self.screen.rect.right - self.screen.rect.left;
        (width / 2) as f32 / self.screen.scale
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
        let on_screen = windows.iter().copied();
        let here: Vec<HWND> = on_screen
            .filter(|&window| self.screen.contains_window(window))
            .collect();
        self.find_owners(&here);
        for kind in self.wanted(&old, &here, model) {
            let button = match old.iter().position(|button| button.kind == kind) {
                Some(index) => old.remove(index),
                None => self.new_button(kind, model)?,
            };
            self.buttons.push(button);
        }
        self.dirty |= !old.is_empty();
        for button in &mut self.buttons {
            let active =
                matches!(button.kind, Kind::App(window) if windows_list::is_active(window));
            button.active.target = if active { 1.0 } else { 0.0 };
            button.width = button.kind.width(model.settings.meters.len());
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

    /// Remembers whose windows are on this screen.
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
    fn wanted(&self, old: &[Button], here: &[HWND], model: &Model) -> Vec<Kind> {
        let here: Vec<Kind> = here.iter().map(|&window| Kind::App(window)).collect();
        let known: Vec<Kind> = old.iter().map(|button| button.kind).collect();

        let (settings, status) = (&model.settings, &model.status);
        let mut wanted = Vec::new();
        if !settings.meters.is_empty() {
            wanted.push(Kind::Widget(Widget::System));
        }
        if settings.show_music && status.track.is_some() {
            wanted.push(Kind::Widget(Widget::Music));
        }
        wanted.push(Kind::Widget(Widget::Start));
        if settings.show_search {
            wanted.push(Kind::Widget(Widget::Search));
        }
        let mut windows: Vec<Kind> = known
            .iter()
            .filter(|kind| here.contains(kind))
            .chain(here.iter().filter(|kind| !known.contains(kind)))
            .copied()
            .collect();
        for app in &settings.bar_pins {
            let owns = |kind: &mut Kind| {
                matches!(kind, Kind::App(window)
                    if app.owns(&self.owner_of(*window), &model.installed.apps))
            };
            let mut running: Vec<Kind> = windows.extract_if(.., owns).collect();
            if running.is_empty() {
                running.push(Kind::Pinned(pin_number(app)));
            }
            wanted.append(&mut running);
        }
        wanted.append(&mut windows);
        if model.timer.is_some() {
            wanted.push(Kind::Widget(Widget::Timer));
        }
        if settings.show_weather {
            wanted.push(Kind::Widget(Widget::Weather));
        }
        if !model.tray.is_empty() {
            wanted.push(Kind::Widget(Widget::Tray));
        }
        let pins = &settings.tray_pins;
        let pinned = model
            .tray
            .iter()
            .filter(|icon| pins.contains(&icon.program));
        wanted.extend(pinned.map(|icon| Kind::Tray(icon.key)));
        let tiles = settings.tiles.iter().copied();
        let tiles = tiles.filter(|tile| views::quick::is_available(*tile, model));
        wanted.extend(tiles.map(|tile| match tile {
            Tile::Clipboard => Kind::Widget(Widget::Clipboard),
            Tile::Sound => Kind::Widget(Widget::Sound),
            Tile::Battery => Kind::Widget(Widget::Battery),
            other => Kind::Tile(other),
        }));
        wanted.push(Kind::Widget(Widget::Quick));
        wanted.push(Kind::Widget(Widget::Clock));
        wanted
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
        match windows_list::icon(&path, self.screen.pixels(ICON)) {
            Ok(icon) => button.icon = Some(self.surface.load_icon(icon)?),
            Err(_) => button.letter = name.chars().take(1).collect(),
        }
        Ok(button)
    }

    fn layout(&mut self) {
        let mut islands: Vec<(u8, f32)> = Vec::new();
        for button in &self.buttons {
            match islands.last_mut() {
                Some((island, width)) if *island == button.kind.island() => *width += button.width,
                _ => islands.push((button.kind.island(), button.width)),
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
                x += button.width;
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
        self.surface.begin(self.hiding.value * STRIP_HEIGHT)?;
        if !self.autohide {
            // Only the upper edge of the strip is on the screen.
            let width = 2.0 * self.center();
            let strip = area(-2.0, 0.0, width + 6.0, STRIP_HEIGHT + 2.0);
            self.surface.glass(strip, 0.0, 1.0);
        }
        for island in self
            .buttons
            .chunk_by(|a, b| a.kind.island() == b.kind.island())
        {
            if self.autohide {
                let left = self.center() + island[0].x.value - PADDING;
                let right = self.center() + island[island.len() - 1].right() + PADDING;
                let opacity = island.iter().map(|b| b.opacity.value).fold(0.0, f32::max);
                let place = area(left, TOP, right - left, HEIGHT);
                self.surface.glass(place, HEIGHT / 2.0, opacity);
            }
            for button in island {
                self.draw_button(button, model)?;
            }
        }
        self.surface.end()?;
        let position = POINT {
            x: self.screen.rect.left,
            y: self.screen.rect.bottom - self.screen.pixels(STRIP_HEIGHT),
        };
        self.surface.show_at(position, 1.0)
    }

    fn draw_button(&self, button: &Button, model: &Model) -> Result<()> {
        let status = &model.status;
        let x = self.center() + button.x.value;
        let width = button.width;
        let opacity = button.opacity.value;
        let highlight = opacity * (button.hover.value * 0.10 + button.active.value * 0.08);
        let inside = area(x + 1.0, TOP + 4.0, width - 2.0, HEIGHT - 8.0);
        self.surface.shade(inside, 17.0, highlight);

        match button.kind {
            Kind::Widget(Widget::Start) => self.draw_start(x + width / 2.0, opacity),
            Kind::App(_) | Kind::Pinned(_) => self.draw_app(button, x)?,
            Kind::Tray(_) => {
                if let Some(icon) = &button.icon {
                    let place = area(x + width / 2.0 - 8.0, MIDDLE - 8.0, 16.0, 16.0);
                    self.surface.picture(icon, place, opacity);
                }
            }
            Kind::Tile(tile) => {
                let look = views::quick::look(tile, model);
                let accent = self.surface.palette().accent;
                if look.on {
                    let line = area(x + width / 2.0 - 5.0, 38.0, 10.0, 2.5);
                    self.surface.fill(line, 1.25, accent, opacity);
                }
                self.symbol(&look.symbol, x, width, opacity)?;
            }
            Kind::Widget(Widget::System) => {
                for (index, &meter) in model.settings.meters.iter().enumerate() {
                    self.draw_meter(meter, status, x + index as f32 * METER, opacity)?;
                }
            }
            Kind::Widget(Widget::Music) => self.draw_music(status, x, opacity)?,
            Kind::Widget(Widget::Quick) => self.symbol("\u{E9E9}", x, width, opacity)?,
            Kind::Widget(Widget::Weather) => {
                let icon = area(x + 6.0, MIDDLE - 11.0, 22.0, 22.0);
                match &model.weather.report {
                    Some(report) => {
                        self.surface.sky(report.sky, report.is_day, icon)?;
                        let place = area(x + 32.0, 0.0, width - 32.0, STRIP_HEIGHT);
                        let text = format!("{}°", report.temperature);
                        self.text(&text, (Font::Strong, Align::Left), place, opacity)?;
                    }
                    None => self.symbol("\u{E753}", x, width, opacity)?,
                }
            }
            Kind::Widget(Widget::Timer) => {
                if let Some(timer) = &model.timer {
                    let place = area(x, 0.0, width, STRIP_HEIGHT);
                    let text = views::minutes(timer.left as u32);
                    self.text(&text, (Font::Strong, Align::Center), place, opacity)?;
                }
            }
            Kind::Widget(Widget::Search) => self.symbol("\u{E721}", x, width, opacity)?,
            Kind::Widget(Widget::Clipboard) => self.symbol("\u{E77F}", x, width, opacity)?,
            Kind::Widget(Widget::Tray) => self.symbol("\u{E70E}", x, width, opacity)?,
            Kind::Widget(Widget::Sound) => {
                let muted = status.volume.is_none_or(|volume| volume.muted);
                let symbol = if muted { "\u{E74F}" } else { "\u{E767}" };
                self.symbol(symbol, x, width, opacity)?;
            }
            Kind::Widget(Widget::Battery) => {
                if let Some(battery) = status.battery {
                    self.symbol(&battery_symbol(battery.percent), x, 28.0, opacity)?;
                    let text = format!("{} %", battery.percent);
                    let place = area(x + 27.0, 0.0, width - 27.0, STRIP_HEIGHT);
                    self.text(&text, (Font::Small, Align::Left), place, opacity)?;
                }
            }
            Kind::Widget(Widget::Clock) => {
                let center = |font| (font, Align::Center);
                let time = area(x, 7.0, width, 18.0);
                self.text(&status.time, center(Font::Strong), time, opacity)?;
                let date = area(x, 23.0, width, 16.0);
                self.text(&status.date, center(Font::Small), date, opacity * 0.7)?;
                if !model.notifications.list.is_empty() {
                    let dot = area(x + width - 11.0, 9.0, 6.0, 6.0);
                    let accent = self.surface.palette().accent;
                    self.surface.fill(dot, 3.0, accent, opacity);
                }
            }
            // The rest has no button.
            Kind::Widget(_) => {}
        }
        Ok(())
    }

    fn draw_start(&self, center: f32, opacity: f32) {
        for (dx, dy) in [(-8.5, -8.5), (1.0, -8.5), (-8.5, 1.0), (1.0, 1.0)] {
            let square = area(center + dx, MIDDLE + dy, 7.5, 7.5);
            self.surface
                .fill(square, 2.5, self.surface.palette().accent, opacity);
        }
    }

    fn draw_app(&self, button: &Button, x: f32) -> Result<()> {
        let opacity = button.opacity.value;
        let center = x + button.width / 2.0;
        // One DIP up leaves room for the indicator.
        let place = area(center - ICON / 2.0, MIDDLE - ICON / 2.0 - 1.0, ICON, ICON);
        match &button.icon {
            Some(icon) => self.surface.picture(icon, place, opacity),
            None => self.text(
                &button.letter,
                (Font::Strong, Align::Center),
                place,
                opacity,
            )?,
        }
        if matches!(button.kind, Kind::Pinned(_)) {
            return Ok(());
        }
        let active = button.active.value;
        let line = 4.0 + 10.0 * active;
        self.surface.fill(
            area(center - line / 2.0, 38.0, line, 2.5),
            1.25,
            self.surface.palette().accent,
            opacity * (0.45 + 0.55 * active),
        );
        Ok(())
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
        self.symbol(symbol, x + 2.0, 32.0, opacity)?;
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

    fn symbol(&self, symbol: &str, x: f32, width: f32, opacity: f32) -> Result<()> {
        let place = area(x, 0.0, width, STRIP_HEIGHT);
        self.text(symbol, (Font::Symbol, Align::Center), place, opacity)
    }

    fn text(&self, text: &str, style: (Font, Align), place: Area, opacity: f32) -> Result<()> {
        let color = self.surface.palette().text;
        self.surface.text(text, style, place, color, opacity)
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        if !self.autohide {
            system::release_space(self.hwnd);
        }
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
