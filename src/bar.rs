//! The bar on one screen: islands with buttons, and how they move.
//! Positions are in DIPs from the middle of the screen.

use crate::graphics::{Align, Area, Bitmap, Font, Graphics, Surface, area};
use crate::model::Model;
use crate::network::Connection;
use crate::screens::Screen;
use crate::status::Status;
use crate::{system, window, windows_list};
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, POINT, SIZE};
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
    Network,
    Sound,
    Battery,
    Clock,
    /// Programs running in the background.
    Tray,
    /// Opens from the menu, it has no button.
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Start,
    App(HWND),
    Widget(Widget),
}

impl Kind {
    fn width(self) -> f32 {
        match self {
            Kind::Start | Kind::App(_) => 40.0,
            Kind::Widget(Widget::System) => 132.0,
            Kind::Widget(Widget::Music) => 180.0,
            Kind::Widget(Widget::Network | Widget::Sound) => 34.0,
            Kind::Widget(Widget::Tray | Widget::Settings) => 30.0,
            Kind::Widget(Widget::Battery) => 62.0,
            Kind::Widget(Widget::Clock) => 80.0,
        }
    }

    /// Buttons with the same number share one island.
    fn island(self) -> u8 {
        match self {
            Kind::Widget(Widget::System) => 0,
            Kind::Widget(Widget::Music) => 1,
            Kind::Start | Kind::App(_) => 2,
            Kind::Widget(_) => 3,
        }
    }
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
    icon: Option<Bitmap>,
    letter: String,
    x: Animated,
    opacity: Animated,
    hover: Animated,
    active: Animated,
}

impl Button {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            icon: None,
            letter: String::new(),
            x: Animated::new(0.0),
            opacity: Animated::new(0.0),
            hover: Animated::new(0.0),
            active: Animated::new(0.0),
        }
    }

    fn right(&self) -> f32 {
        self.x.value + self.kind.width()
    }
}

pub struct Bar {
    pub hwnd: HWND,
    pub screen: Screen,
    surface: Surface,
    buttons: Vec<Button>,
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
    pub fn animate(&mut self, status: &Status, in_use: bool) -> Result<()> {
        self.update_hiding(in_use);
        let mut moving = self.hiding.step();
        for button in &mut self.buttons {
            for value in [
                &mut button.x,
                &mut button.opacity,
                &mut button.hover,
                &mut button.active,
            ] {
                moving |= value.step();
            }
        }
        // Nobody can see changes on a hidden bar, so they cost nothing.
        if moving || (self.dirty && self.hiding.value < 1.0) {
            self.dirty = false;
            self.draw(status)?;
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
        let x = self.center() + button.x.target + kind.width() / 2.0;
        Some(self.screen.rect.left + self.screen.pixels(x))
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
        for kind in self.wanted(&old, windows, model) {
            let button = match old.iter().position(|button| button.kind == kind) {
                Some(index) => old.remove(index),
                None => self.new_button(kind)?,
            };
            self.buttons.push(button);
        }
        self.dirty |= !old.is_empty();
        for button in &mut self.buttons {
            let active =
                matches!(button.kind, Kind::App(window) if windows_list::is_active(window));
            button.active.target = if active { 1.0 } else { 0.0 };
        }
        Ok(())
    }

    /// Windows already on the bar keep their order, new ones go last.
    fn wanted(&self, old: &[Button], windows: &[HWND], model: &Model) -> Vec<Kind> {
        let here: Vec<Kind> = windows
            .iter()
            .filter(|&&window| self.screen.contains_window(window))
            .map(|&window| Kind::App(window))
            .collect();
        let known: Vec<Kind> = old.iter().map(|button| button.kind).collect();

        let Model {
            settings,
            status,
            tray,
        } = model;
        let mut wanted = Vec::new();
        if settings.show_system {
            wanted.push(Kind::Widget(Widget::System));
        }
        if settings.show_music && status.track.is_some() {
            wanted.push(Kind::Widget(Widget::Music));
        }
        wanted.push(Kind::Start);
        wanted.extend(known.iter().filter(|kind| here.contains(kind)));
        wanted.extend(here.iter().filter(|kind| !known.contains(kind)));
        if !tray.is_empty() {
            wanted.push(Kind::Widget(Widget::Tray));
        }
        wanted.push(Kind::Widget(Widget::Network));
        wanted.push(Kind::Widget(Widget::Sound));
        if status.battery.is_some() {
            wanted.push(Kind::Widget(Widget::Battery));
        }
        wanted.push(Kind::Widget(Widget::Clock));
        wanted
    }

    fn new_button(&self, kind: Kind) -> Result<Button> {
        let mut button = Button::new(kind);
        if let Kind::App(window) = kind {
            // Some windows have no readable icon; those show their first letter.
            match windows_list::window_icon(window, self.screen.pixels(ICON)) {
                Ok(icon) => button.icon = Some(self.surface.load_icon(icon)?),
                Err(_) => button.letter = windows_list::title(window).chars().take(1).collect(),
            }
        }
        Ok(button)
    }

    fn layout(&mut self) {
        let mut positions = Vec::new();
        let mut x = 0.0;
        let mut island = None;
        for button in &self.buttons {
            if island.is_some_and(|island| island != button.kind.island()) {
                x += 2.0 * PADDING + GAP;
            }
            island = Some(button.kind.island());
            positions.push(x);
            x += button.kind.width();
        }
        for (button, position) in self.buttons.iter_mut().zip(positions) {
            button.x.target = position - x / 2.0;
            // A new button fades in at its place instead of flying there.
            if button.opacity.target == 0.0 {
                button.opacity.target = 1.0;
                button.x.value = button.x.target;
            }
        }
    }

    fn draw(&self, status: &Status) -> Result<()> {
        self.surface.begin(self.hiding.value * STRIP_HEIGHT)?;
        for island in self
            .buttons
            .chunk_by(|a, b| a.kind.island() == b.kind.island())
        {
            let left = self.center() + island[0].x.value - PADDING;
            let right = self.center() + island[island.len() - 1].right() + PADDING;
            let opacity = island.iter().map(|b| b.opacity.value).fold(0.0, f32::max);
            self.surface
                .glass(area(left, TOP, right - left, HEIGHT), HEIGHT / 2.0, opacity);
            for button in island {
                self.draw_button(button, status)?;
            }
        }
        self.surface.end()?;
        let position = POINT {
            x: self.screen.rect.left,
            y: self.screen.rect.bottom - self.screen.pixels(STRIP_HEIGHT),
        };
        self.surface.show_at(position, 1.0)
    }

    fn draw_button(&self, button: &Button, status: &Status) -> Result<()> {
        let x = self.center() + button.x.value;
        let width = button.kind.width();
        let opacity = button.opacity.value;
        let highlight = opacity * (button.hover.value * 0.10 + button.active.value * 0.08);
        let inside = area(x + 1.0, TOP + 4.0, width - 2.0, HEIGHT - 8.0);
        self.surface.shade(inside, 17.0, highlight);

        match button.kind {
            Kind::Start => self.draw_start(x + width / 2.0, opacity),
            Kind::App(_) => self.draw_app(button, x)?,
            Kind::Widget(Widget::System) => {
                self.draw_meter("CPU", status.processor, x, opacity)?;
                self.draw_meter("RAM", status.memory, x + 66.0, opacity)?;
            }
            Kind::Widget(Widget::Music) => self.draw_music(status, x, opacity)?,
            Kind::Widget(Widget::Network) => {
                self.symbol(connection_symbol(status.connection), x, width, opacity)?;
            }
            Kind::Widget(Widget::Tray) => self.symbol("\u{E70E}", x, width, opacity)?,
            Kind::Widget(Widget::Settings) => self.symbol("\u{E713}", x, width, opacity)?,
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
            }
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
        let center = x + button.kind.width() / 2.0;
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

    fn draw_meter(&self, name: &str, percent: u8, x: f32, opacity: f32) -> Result<()> {
        self.surface
            .ring((x + 17.0, MIDDLE), 9.0, percent as f32 / 100.0, opacity)?;
        let value = area(x + 32.0, 9.0, 34.0, 16.0);
        self.text(
            &format!("{percent} %"),
            (Font::Small, Align::Left),
            value,
            opacity,
        )?;
        let label = area(x + 32.0, 23.0, 34.0, 15.0);
        self.text(name, (Font::Small, Align::Left), label, opacity * 0.6)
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

pub fn connection_symbol(connection: Connection) -> &'static str {
    match connection {
        Connection::Wifi => "\u{E701}",
        Connection::Cable => "\u{E839}",
        Connection::Offline => "\u{E774}",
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
