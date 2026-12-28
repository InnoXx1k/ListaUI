//! Draws a view and remembers its pictures. Panels and desktop widgets share it.

use crate::graphics::{Align, Area, Bitmap, Color, Font, Graphics, Surface, area};
use crate::model::Model;
use crate::screens::Screen;
use crate::views::{Action, Look, View};
use crate::wallpaper::Wallpaper;
use crate::{tray, windows_list};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows::core::Result;

const RADIUS: f32 = 20.0;
/// Space for the percentage to the right of a slider.
pub const NUMBER: f32 = 46.0;
/// Loading more pictures in one frame would be visible as a stutter.
const PICTURES_PER_FRAME: usize = 3;

pub struct Canvas {
    pub view: View,
    pub hovered: Option<Action>,
    pub dirty: bool,
    screen: Screen,
    surface: Surface,
    /// Pictures that cannot be read are remembered as None and left out.
    icons: HashMap<String, Option<Bitmap>>,
    thumbnails: HashMap<u64, Option<Bitmap>>,
    wallpapers: HashMap<Wallpaper, Bitmap>,
    tray: Vec<(tray::Icon, Option<Bitmap>)>,
    cover: Option<(Arc<Vec<u8>>, Option<Bitmap>)>,
}

impl Canvas {
    pub fn new(graphics: Rc<Graphics>, hwnd: HWND, screen: Screen) -> Result<Self> {
        Ok(Self {
            view: View::default(),
            hovered: None,
            dirty: true,
            screen,
            surface: Surface::new(graphics, hwnd, screen.scale)?,
            icons: HashMap::new(),
            thumbnails: HashMap::new(),
            wallpapers: HashMap::new(),
            tray: Vec::new(),
            cover: None,
        })
    }

    pub fn set_view(&mut self, view: View, model: &Model) -> Result<()> {
        self.view = view;
        self.load_tray(model);
        self.load_cover(model);
        self.surface.resize(SIZE {
            cx: self.screen.pixels(self.view.width),
            cy: self.screen.pixels(self.view.height),
        })?;
        self.dirty = true;
        Ok(())
    }

    fn load_tray(&mut self, model: &Model) {
        let shown = |look: &Look| matches!(look, Look::TrayIcon(_));
        if !self.view.items.iter().any(|item| shown(&item.look)) {
            return;
        }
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

    fn load_cover(&mut self, model: &Model) {
        let track = model.status.track.as_ref();
        let file = track.and_then(|track| track.cover.clone());
        if self.cover.as_ref().map(|(file, _)| file) != file.as_ref() {
            self.cover = file.map(|file| {
                let picture = self.surface.load_picture(&file).ok();
                (file, picture)
            });
        }
    }

    /// Icons and thumbnails appear one after another, a few in each frame.
    fn load_next_pictures(&mut self) -> Result<()> {
        let mut left = PICTURES_PER_FRAME;
        for item in &self.view.items {
            let width = self.screen.pixels(item.area.right - item.area.left);
            match &item.look {
                Look::AppIcon { path, .. } if !self.icons.contains_key(path) => {
                    let icon = windows_list::icon(path, width)
                        .and_then(|icon| self.surface.load_icon(icon));
                    self.icons.insert(path.clone(), icon.ok());
                }
                Look::FileIcon { file, index } if !self.icons.contains_key(&key(file, *index)) => {
                    let icon = windows_list::icon_in_file(file, *index, width)
                        .and_then(|icon| self.surface.load_handle(icon.0));
                    self.icons.insert(key(file, *index), icon.ok());
                }
                Look::Thumbnail { id, bmp, .. } if !self.thumbnails.contains_key(id) => {
                    let picture = self.surface.load_thumbnail(bmp.bytes());
                    self.thumbnails.insert(*id, picture.ok());
                }
                Look::Wallpaper(one) if !self.wallpapers.contains_key(one) => {
                    let height = self.screen.pixels(item.area.bottom - item.area.top);
                    let bmp = one.render(width as usize, height as usize);
                    let picture = self.surface.load_picture(&bmp)?;
                    // Another variant replaces the previous one.
                    self.wallpapers.retain(|old, _| old.motif != one.motif);
                    self.wallpapers.insert(*one, picture);
                }
                _ => continue,
            }
            self.dirty = true;
            left -= 1;
            if left == 0 {
                break;
            }
        }
        Ok(())
    }

    /// Draws the changes. Returns true if there were any.
    pub fn update(&mut self) -> Result<bool> {
        let changed = std::mem::take(&mut self.dirty);
        if changed {
            self.draw()?;
        }
        self.load_next_pictures()?;
        Ok(changed)
    }

    pub fn show(&self, position: Option<POINT>, opacity: f32) -> Result<()> {
        self.surface.show(position, opacity)
    }

    pub fn hover(&mut self, action: Option<Action>) {
        self.dirty |= action != self.hovered;
        self.hovered = action;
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

    /// Pixels inside the window where the action is.
    pub fn place_of(&self, action: &Action) -> Option<RECT> {
        let mut items = self.view.items.iter();
        let place = items
            .find(|item| item.action.as_ref() == Some(action))?
            .area;
        Some(RECT {
            left: self.screen.pixels(place.left),
            top: self.screen.pixels(place.top),
            right: self.screen.pixels(place.right),
            bottom: self.screen.pixels(place.bottom),
        })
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
            Look::AppIcon { path, name } => match self.icons.get(path) {
                Some(Some(icon)) => surface.picture(icon, place, 1.0),
                // Nothing yet, so that the letter does not flash before the icon.
                None => {}
                Some(None) => {
                    surface.shade(place, 8.0, 0.1);
                    let letter: String = name.chars().take(1).collect();
                    let style = (Font::Strong, Align::Center);
                    surface.text(&letter, style, place, palette.text, 0.8)?;
                }
            },
            Look::FileIcon { file, index } => {
                if let Some(Some(icon)) = self.icons.get(&key(file, *index)) {
                    surface.picture(icon, place, 1.0);
                }
            }
            Look::Thumbnail { id, whole, .. } => {
                if let Some(Some(picture)) = self.thumbnails.get(id) {
                    if *whole {
                        surface.whole_picture(picture, place);
                    } else {
                        surface.picture(picture, place, 1.0);
                    }
                }
            }
            Look::Wallpaper(one) => {
                if let Some(picture) = self.wallpapers.get(one) {
                    surface.whole_picture(picture, place);
                }
            }
            Look::Swatch(color) => surface.fill(place, 10.0, *color, 1.0),
            Look::Sky(sky, is_day) => surface.sky(*sky, *is_day, place)?,
            Look::Hover if hovered => surface.shade(place, 12.0, 0.08),
            Look::Hover => {}
            Look::Outline => surface.outline(place, 12.0, palette.accent),
            Look::Range { from, to } => {
                surface.shade(place, height / 2.0, 0.12);
                let left = place.left + width * from;
                let part = area(left, place.top, (width * (to - from)).max(height), height);
                surface.fill(part, height / 2.0, palette.accent, 1.0);
            }
            Look::Input { text, hint } => {
                surface.shade(place, (height / 2.0).min(14.0), 0.08);
                let inside = |left| area(place.left + left, place.top, width - left - 12.0, height);
                let style = (Font::Normal, Align::Left);
                // The end of a long text is what the user is writing.
                let hidden = text.chars().count().saturating_sub((width / 8.0) as usize);
                let visible: String = text.chars().skip(hidden).collect();
                surface.text(
                    &format!("{visible}|"),
                    style,
                    inside(14.0),
                    palette.text,
                    1.0,
                )?;
                if text.is_empty() {
                    surface.text(hint, style, inside(20.0), palette.text, 0.5)?;
                }
            }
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

/// Name of an icon from a file among the others.
fn key(file: &str, index: i32) -> String {
    format!("{file},{index}")
}
