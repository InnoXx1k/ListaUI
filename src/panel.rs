//! The window that opens above a button of the bar.

use crate::bar::{Animated, STRIP_HEIGHT, Widget};
use crate::calendar;
use crate::graphics::{Align, Area, Bitmap, DARK, Font, Graphics, Surface, WHITE, area};
use crate::media::Media;
use crate::screens::Screen;
use crate::status::Status;
use crate::views::{self, Action, Details, Look, View};
use crate::{network, sound, stats, system, window, windows_list};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, POINT, SIZE};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

const RADIUS: f32 = 20.0;
const DISTANCE_FROM_BAR: f32 = 6.0;
const SLIDE: f32 = 14.0;
/// Space for the percentage to the right of a slider.
const NUMBER: f32 = 46.0;

pub struct Panel {
    pub hwnd: HWND,
    pub widget: Widget,
    screen: Screen,
    surface: Surface,
    /// Screen pixel above which the panel is centered.
    middle: i32,
    details: Details,
    view: View,
    icons: HashMap<String, Option<Bitmap>>,
    cover: Option<(Arc<Vec<u8>>, Option<Bitmap>)>,
    hovered: Option<Action>,
    dragged: Option<Action>,
    opening: Animated,
    dirty: bool,
}

impl Panel {
    pub fn open(
        graphics: Rc<Graphics>,
        screen: Screen,
        widget: Widget,
        middle: i32,
        status: &Status,
    ) -> Result<Self> {
        let hwnd = window::create(WINDOW_EX_STYLE(0))?;
        let mut opening = Animated::new(0.0);
        opening.target = 1.0;
        let mut panel = Self {
            hwnd,
            widget,
            screen,
            surface: Surface::new(graphics, hwnd, screen.scale)?,
            middle,
            details: Details::None,
            view: View::default(),
            icons: HashMap::new(),
            cover: None,
            hovered: None,
            dragged: None,
            opening,
            dirty: true,
        };
        match widget {
            Widget::Clock => panel.details = Details::Month(calendar::today().month),
            Widget::Network => network::scan(),
            _ => {}
        }
        panel.reload(status)?;
        panel.animate()?;
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        Ok(panel)
    }

    pub fn middle(&self) -> i32 {
        self.middle
    }

    /// The user went on to work elsewhere.
    pub fn is_abandoned(&self) -> bool {
        unsafe { GetForegroundWindow() != self.hwnd }
    }

    /// Reads the details again and rebuilds the content.
    pub fn reload(&mut self, status: &Status) -> Result<()> {
        // A slider must not jump under the pointer.
        if self.dragged.is_some() {
            return Ok(());
        }
        self.details = match self.widget {
            Widget::Sound => Details::Sound {
                // Empty without a sound device; the panel then says so.
                device: sound::device_name().unwrap_or_default(),
                apps: sound::apps().unwrap_or_default(),
            },
            Widget::Network => Details::Network(network::networks()),
            Widget::System | Widget::Battery => Details::Disk(stats::disk_percent()?),
            Widget::Clock | Widget::Music => self.details.clone(),
        };
        self.load_pictures(status);
        self.rebuild(status)
    }

    pub fn rebuild(&mut self, status: &Status) -> Result<()> {
        if self.dragged.is_some() {
            return Ok(());
        }
        self.view = views::build(self.widget, status, &self.details);
        self.surface.resize(SIZE {
            cx: self.screen.pixels(views::WIDTH),
            cy: self.screen.pixels(self.view.height),
        })?;
        self.dirty = true;
        Ok(())
    }

    /// Pictures that cannot be read are remembered as None and left out.
    fn load_pictures(&mut self, status: &Status) {
        if let Details::Sound { apps, .. } = &self.details {
            let size = self.screen.pixels(28.0);
            for app in apps {
                if !self.icons.contains_key(&app.path) {
                    let icon = windows_list::icon(&app.path, size)
                        .and_then(|icon| self.surface.load_icon(icon));
                    self.icons.insert(app.path.clone(), icon.ok());
                }
            }
        }
        let file = status.track.as_ref().and_then(|track| track.cover.clone());
        if self.cover.as_ref().map(|(file, _)| file) != file.as_ref() {
            self.cover = file.map(|file| {
                let picture = self.surface.load_picture(&file).ok();
                (file, picture)
            });
        }
    }

    pub fn animate(&mut self) -> Result<()> {
        let moving = self.opening.step();
        if self.dirty {
            self.dirty = false;
            self.draw()?;
        } else if !moving {
            return Ok(());
        }
        let opening = self.opening.value;
        self.surface.show_at(self.position(1.0 - opening), opening)
    }

    /// `hidden` goes from 1 to 0 as the panel slides up into place.
    fn position(&self, hidden: f32) -> POINT {
        let rect = self.screen.rect;
        let margin = self.screen.pixels(8.0);
        let width = self.screen.pixels(views::WIDTH);
        let bottom = STRIP_HEIGHT + DISTANCE_FROM_BAR + self.view.height;
        POINT {
            x: (self.middle - width / 2)
                .min(rect.right - width - margin)
                .max(rect.left + margin),
            y: rect.bottom - self.screen.pixels(bottom - SLIDE * hidden),
        }
    }

    pub fn mouse_move(&mut self, point: (i32, i32)) {
        if let Some(action) = self.dragged.clone() {
            self.slide(&action, point);
            return;
        }
        let hovered = self.action_at(point);
        self.dirty |= hovered != self.hovered;
        self.hovered = hovered;
    }

    pub fn mouse_leave(&mut self) {
        self.dirty |= self.hovered.take().is_some();
    }

    pub fn mouse_down(&mut self, point: (i32, i32)) {
        let action = self.action_at(point);
        if let Some(action @ (Action::Volume | Action::AppVolume(_))) = action {
            unsafe { SetCapture(self.hwnd) };
            self.slide(&action, point);
            self.dragged = Some(action);
        }
    }

    /// Returns true when something changed and the panel should be reloaded.
    pub fn mouse_up(&mut self, point: (i32, i32), media: &Media) -> bool {
        if self.dragged.take().is_some() {
            unsafe {
                let _ = ReleaseCapture();
            }
            return true;
        }
        let Some(action) = self.action_at(point) else {
            return false;
        };
        match action {
            Action::Volume | Action::AppVolume(_) => {}
            Action::ToggleMute => {
                // Fails only if the device was unplugged just now.
                let _ = sound::toggle_mute();
            }
            Action::Connect(profile) => network::connect(&profile),
            Action::Open(target) => system::open(target),
            Action::Notifications => system::open_notifications(),
            Action::Media(command) => media.send(command),
            Action::ChangeMonth(step) => {
                if let Details::Month(month) = self.details {
                    self.details = Details::Month(month.plus(step));
                }
            }
        }
        true
    }

    /// Moves a slider to the pointer and applies its value.
    fn slide(&mut self, action: &Action, (x, _): (i32, i32)) {
        let x = x as f32 / self.screen.scale;
        for item in &mut self.view.items {
            if item.action.as_ref() == Some(action)
                && let Look::Slider { value, .. } = &mut item.look
            {
                let width = item.area.right - item.area.left - NUMBER;
                *value = ((x - item.area.left) / width).clamp(0.0, 1.0);
                // Fails only if the device was unplugged just now.
                let _ = match action {
                    Action::AppVolume(name) => sound::set_app_volume(name, *value),
                    _ => sound::set_volume(*value),
                };
                self.dirty = true;
            }
        }
    }

    fn action_at(&self, (x, y): (i32, i32)) -> Option<Action> {
        let (x, y) = (x as f32 / self.screen.scale, y as f32 / self.screen.scale);
        let inside =
            |area: &Area| x >= area.left && x < area.right && y >= area.top && y < area.bottom;
        self.view
            .items
            .iter()
            .filter(|item| inside(&item.area))
            .find_map(|item| item.action.clone())
    }

    fn draw(&self) -> Result<()> {
        self.surface.begin()?;
        let all = area(0.0, 0.0, views::WIDTH, self.view.height);
        self.surface.glass(all, RADIUS, 1.0);
        for item in &self.view.items {
            let hovered = item.action.is_some() && item.action == self.hovered;
            self.draw_item(&item.look, item.area, hovered)?;
        }
        self.surface.end()
    }

    fn draw_item(&self, look: &Look, place: Area, hovered: bool) -> Result<()> {
        let surface = &self.surface;
        let accent = surface.accent();
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        let button = if hovered { 0.16 } else { 0.08 };
        match look {
            Look::Card => surface.fill(place, 14.0, WHITE, 0.06),
            Look::Text {
                text,
                font,
                align,
                opacity,
            } => {
                surface.text(text, (*font, *align), place, WHITE, *opacity)?;
            }
            Look::Button {
                text,
                font,
                selected,
            } => {
                let radius = (height / 2.0).min(17.0);
                let color = self.background(place, radius, *selected, button);
                surface.text(text, (*font, Align::Center), place, color, 1.0)?;
            }
            Look::Row {
                symbol,
                text,
                note,
                selected,
            } => {
                let color = self.background(place, 12.0, *selected, button);
                let at = |left, width| area(place.left + left, place.top, width, height);
                let symbol_place = at(8.0, 28.0);
                surface.text(
                    symbol,
                    (Font::Symbol, Align::Center),
                    symbol_place,
                    color,
                    0.9,
                )?;
                let text_place = at(44.0, width - 150.0);
                surface.text(text, (Font::Strong, Align::Left), text_place, color, 1.0)?;
                let note_place = at(width - 102.0, 90.0);
                surface.text(note, (Font::Small, Align::Right), note_place, color, 0.7)?;
            }
            Look::Slider { symbol, value } => {
                let radius = height / 2.0;
                let width = width - NUMBER;
                let track = area(place.left, place.top, width, height);
                surface.fill(track, radius, WHITE, if hovered { 0.18 } else { 0.12 });
                // Never narrower than its round ends.
                let filled = (width * value).max(height);
                let part = area(place.left, place.top, filled, height);
                surface.fill(part, radius, accent, 1.0);
                let symbol_place = area(place.left, place.top, height, height);
                surface.text(
                    symbol,
                    (Font::Symbol, Align::Center),
                    symbol_place,
                    DARK,
                    1.0,
                )?;
                let text = format!("{} %", (value * 100.0).round());
                let text_place = area(place.right - NUMBER, place.top, NUMBER - 2.0, height);
                surface.text(&text, (Font::Small, Align::Right), text_place, WHITE, 0.9)?;
            }
            Look::Progress(value) => {
                surface.fill(place, height / 2.0, WHITE, 0.15);
                let part = area(place.left, place.top, width * value, height);
                surface.fill(part, height / 2.0, accent, 1.0);
            }
            Look::Ring { value, text } => {
                let center = (place.left + width / 2.0, place.top + height / 2.0);
                surface.ring(center, width / 2.0 - 2.0, *value, 1.0)?;
                surface.text(text, (Font::Strong, Align::Center), place, WHITE, 1.0)?;
            }
            Look::AppIcon(path) => match self.icons.get(path) {
                Some(Some(icon)) => surface.picture(icon, place, 1.0),
                _ => {
                    let style = (Font::Symbol, Align::Center);
                    surface.text("\u{E767}", style, place, WHITE, 0.8)?;
                }
            },
            Look::Cover => match &self.cover {
                Some((_, Some(picture))) => surface.picture(picture, place, 1.0),
                _ => surface.fill(place, 10.0, WHITE, 0.08),
            },
        }
        Ok(())
    }

    /// Fills the background and returns the colour of text on top of it.
    fn background(
        &self,
        place: Area,
        radius: f32,
        selected: bool,
        opacity: f32,
    ) -> crate::graphics::Color {
        if selected {
            self.surface.fill(place, radius, self.surface.accent(), 1.0);
            DARK
        } else {
            self.surface.fill(place, radius, WHITE, opacity);
            WHITE
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
