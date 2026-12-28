//! The window that opens above a button of the bar.

use crate::bar::{Animated, STRIP_HEIGHT, Widget};
use crate::calendar;
use crate::graphics::{Align, Area, Bitmap, Color, Font, Graphics, Surface, area};
use crate::model::Model;
use crate::screens::Screen;
use crate::views::{self, Action, Details, Look, Page, View};
use crate::{network, sound, stats, tray, window, windows_list};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, POINT, SIZE, WPARAM};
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
    tray: Vec<(tray::Icon, Option<Bitmap>)>,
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
        model: &Model,
    ) -> Result<Self> {
        let hwnd = window::create(if widget == Widget::Settings {
            WINDOW_EX_STYLE(0)
        } else {
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW
        })?;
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
            tray: Vec::new(),
            cover: None,
            hovered: None,
            dragged: None,
            opening,
            dirty: true,
        };
        match widget {
            Widget::Clock => panel.details = Details::Month(calendar::today().month),
            Widget::Settings => panel.details = Details::Page(Page::Look),
            Widget::Network => network::scan(),
            _ => {}
        }
        panel.reload(model)?;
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

    /// The bar stays visible under a panel that belongs to it.
    pub fn keeps_bar(&self, screen: &Screen) -> bool {
        !self.is_window() && self.screen == *screen
    }

    /// Settings stay open like a normal window, other panels are only passing.
    fn is_window(&self) -> bool {
        self.widget == Widget::Settings
    }

    /// The user went on to work elsewhere.
    pub fn is_abandoned(&self) -> bool {
        !self.is_window() && unsafe { GetForegroundWindow() != self.hwnd }
    }

    /// Reads the details again and rebuilds the content.
    pub fn reload(&mut self, model: &Model) -> Result<()> {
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
            Widget::Clock | Widget::Music | Widget::Tray | Widget::Settings => self.details.clone(),
        };
        self.rebuild(model)
    }

    pub fn rebuild(&mut self, model: &Model) -> Result<()> {
        if self.dragged.is_some() {
            return Ok(());
        }
        self.load_pictures(model);
        self.view = views::build(self.widget, model, &self.details);
        self.surface.resize(SIZE {
            cx: self.screen.pixels(self.view.width),
            cy: self.screen.pixels(self.view.height),
        })?;
        self.dirty = true;
        Ok(())
    }

    /// Pictures that cannot be read are remembered as None and left out.
    fn load_pictures(&mut self, model: &Model) {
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
        if self.widget == Widget::Tray {
            let old = std::mem::take(&mut self.tray);
            for icon in &model.tray {
                let known = old.iter().find(|(known, _)| known == icon);
                let picture = match known {
                    Some((_, picture)) => picture.clone(),
                    None => icon
                        .picture
                        .as_ref()
                        .and_then(|picture| self.surface.load_handle(picture.0).ok()),
                };
                self.tray.push((icon.clone(), picture));
            }
        }
        let file = model
            .status
            .track
            .as_ref()
            .and_then(|track| track.cover.clone());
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
        // The user may have moved the settings window, so it is placed only once.
        let position = (moving || !self.is_window()).then(|| self.position(1.0 - opening));
        self.surface.show(position, opening)
    }

    /// `hidden` goes from 1 to 0 as the panel slides up into place.
    fn position(&self, hidden: f32) -> POINT {
        let rect = self.screen.rect;
        let margin = self.screen.pixels(8.0);
        let width = self.screen.pixels(self.view.width);
        let slide = self.screen.pixels(SLIDE * hidden);
        if self.is_window() {
            let height = self.screen.pixels(self.view.height);
            return POINT {
                x: (rect.left + rect.right - width) / 2,
                y: (rect.top + rect.bottom - height) / 2 + slide,
            };
        }
        let bottom = STRIP_HEIGHT + DISTANCE_FROM_BAR + self.view.height;
        POINT {
            x: (self.middle - width / 2)
                .min(rect.right - width - margin)
                .max(rect.left + margin),
            y: rect.bottom - self.screen.pixels(bottom) + slide,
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
        match self.action_at(point) {
            Some(action @ (Action::Volume | Action::AppVolume(_))) => {
                unsafe { SetCapture(self.hwnd) };
                self.slide(&action, point);
                self.dragged = Some(action);
            }
            None if self.is_window() => self.start_moving(),
            _ => {}
        }
    }

    /// Lets Windows move the window as if it was held by its title bar.
    fn start_moving(&self) {
        unsafe {
            let _ = ReleaseCapture();
            let title_bar = WPARAM(HTCAPTION as usize);
            SendMessageW(self.hwnd, WM_NCLBUTTONDOWN, Some(title_bar), None);
        }
    }

    /// Returns what the user clicked, for the app to do.
    pub fn mouse_up(&mut self, point: (i32, i32)) -> Option<Action> {
        if self.dragged.take().is_some() {
            unsafe {
                let _ = ReleaseCapture();
            }
            return None;
        }
        self.action_at(point)
    }

    pub fn change_month(&mut self, step: i32) {
        if let Details::Month(month) = self.details {
            self.details = Details::Month(month.plus(step));
        }
    }

    pub fn show_page(&mut self, page: Page) {
        self.details = Details::Page(page);
    }

    /// Redraws the panel in the next frame.
    pub fn refresh(&mut self) {
        self.dirty = true;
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

    pub fn action_at(&self, (x, y): (i32, i32)) -> Option<Action> {
        let (x, y) = (x as f32 / self.screen.scale, y as f32 / self.screen.scale);
        let inside =
            |area: &Area| x >= area.left && x < area.right && y >= area.top && y < area.bottom;
        // Later items are drawn on top of the earlier ones.
        self.view
            .items
            .iter()
            .rev()
            .filter(|item| inside(&item.area))
            .find_map(|item| item.action.clone())
    }

    fn draw(&self) -> Result<()> {
        self.surface.begin(0.0)?;
        let all = area(0.0, 0.0, self.view.width, self.view.height);
        self.surface.glass(all, RADIUS, 1.0);
        for item in &self.view.items {
            let hovered = item.action.is_some() && item.action == self.hovered;
            self.draw_item(&item.look, item.area, hovered)?;
        }
        self.surface.end()
    }

    fn draw_item(&self, look: &Look, place: Area, hovered: bool) -> Result<()> {
        let surface = &self.surface;
        let palette = surface.palette();
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        let button = if hovered { 0.16 } else { 0.08 };
        match look {
            Look::Card => surface.shade(place, 14.0, if hovered { 0.10 } else { 0.06 }),
            Look::Text {
                text,
                font,
                align,
                opacity,
            } => {
                surface.text(text, (*font, *align), place, palette.text, *opacity)?;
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
                let note_width = if note.is_empty() { 0.0 } else { 98.0 };
                let text_place = at(44.0, width - 52.0 - note_width);
                surface.text(text, (Font::Strong, Align::Left), text_place, color, 1.0)?;
                let note_place = at(width - 102.0, 90.0);
                surface.text(note, (Font::Small, Align::Right), note_place, color, 0.7)?;
            }
            Look::Slider { symbol, value } => {
                let radius = height / 2.0;
                let width = width - NUMBER;
                let track = area(place.left, place.top, width, height);
                surface.shade(track, radius, if hovered { 0.18 } else { 0.12 });
                // Never narrower than its round ends.
                let filled = (width * value).max(height);
                let part = area(place.left, place.top, filled, height);
                surface.fill(part, radius, palette.accent, 1.0);
                let symbol_place = area(place.left, place.top, height, height);
                surface.text(
                    symbol,
                    (Font::Symbol, Align::Center),
                    symbol_place,
                    palette.on_accent,
                    1.0,
                )?;
                let text = format!("{} %", (value * 100.0).round());
                let text_place = area(place.right - NUMBER, place.top, NUMBER - 2.0, height);
                surface.text(
                    &text,
                    (Font::Small, Align::Right),
                    text_place,
                    palette.text,
                    0.9,
                )?;
            }
            Look::Progress(value) => {
                surface.shade(place, height / 2.0, 0.15);
                let part = area(place.left, place.top, width * value, height);
                surface.fill(part, height / 2.0, palette.accent, 1.0);
            }
            Look::Ring { value, text } => {
                let center = (place.left + width / 2.0, place.top + height / 2.0);
                surface.ring(center, width / 2.0 - 2.0, *value, 1.0)?;
                surface.text(
                    text,
                    (Font::Strong, Align::Center),
                    place,
                    palette.text,
                    1.0,
                )?;
            }
            Look::AppIcon(path) => match self.icons.get(path) {
                Some(Some(icon)) => surface.picture(icon, place, 1.0),
                _ => {
                    let style = (Font::Symbol, Align::Center);
                    surface.text("\u{E767}", style, place, palette.text, 0.8)?;
                }
            },
            Look::Switch(on) => {
                let radius = height / 2.0;
                let knob = height - 6.0;
                let (left, color) = if *on {
                    surface.fill(place, radius, palette.accent, 1.0);
                    (place.right - knob - 3.0, palette.on_accent)
                } else {
                    surface.shade(place, radius, 0.2);
                    (place.left + 3.0, palette.text)
                };
                let place = area(left, place.top + 3.0, knob, knob);
                surface.fill(place, knob / 2.0, color, 1.0);
            }
            Look::TrayIcon(key) => {
                if hovered {
                    surface.shade(place, 10.0, 0.12);
                }
                match self.tray_icon(*key) {
                    Some((_, Some(picture))) => {
                        let size = 20.0;
                        let left = place.left + (width - size) / 2.0;
                        let top = place.top + (height - size) / 2.0;
                        surface.picture(picture, area(left, top, size, size), 1.0);
                    }
                    Some((icon, None)) => {
                        let letter: String = icon.tip.chars().take(1).collect();
                        let style = (Font::Strong, Align::Center);
                        surface.text(&letter, style, place, palette.text, 1.0)?;
                    }
                    None => {}
                }
            }
            Look::TrayHint => {
                if let Some(Action::Tray(key)) = &self.hovered
                    && let Some((icon, _)) = self.tray_icon(*key)
                {
                    let line = icon.tip.lines().next().unwrap_or_default();
                    let style = (Font::Small, Align::Center);
                    surface.text(line, style, place, palette.text, 0.8)?;
                }
            }
            Look::Cover => match &self.cover {
                Some((_, Some(picture))) => surface.picture(picture, place, 1.0),
                _ => surface.shade(place, 10.0, 0.08),
            },
        }
        Ok(())
    }

    fn tray_icon(&self, key: tray::Key) -> Option<&(tray::Icon, Option<Bitmap>)> {
        self.tray.iter().find(|(icon, _)| icon.key == key)
    }

    /// Fills the background and returns the colour of text on top of it.
    fn background(&self, place: Area, radius: f32, selected: bool, opacity: f32) -> Color {
        let palette = self.surface.palette();
        if selected {
            self.surface.fill(place, radius, palette.accent, 1.0);
            palette.on_accent
        } else {
            self.surface.shade(place, radius, opacity);
            palette.text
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
