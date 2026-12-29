//! Draws a view and remembers its pictures. Panels and desktop widgets share it.

use crate::bar::Animated;
use crate::field::Field;
use crate::graphics::{Align, Area, Bitmap, Color, Font, Graphics, Surface, WHITE, area, rgba};
use crate::model::Model;
use crate::screens::Screen;
use crate::settings::{Bars, Edge, Tile, WidgetLook};
use crate::style;
use crate::thumbnail::Thumbnail;
use crate::views::{Action, Item, Look, View};
use crate::wallpaper::Wallpaper;
use crate::{fox, tray, windows_list};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows::core::Result;

const RADIUS: f32 = 20.0;
/// Space for the percentage to the right of a slider.
const NUMBER: f32 = 46.0;
/// Width of the caret and height of the selection.
const CARET: f32 = 1.5;
const LINE: f32 = 20.0;
/// Loading more pictures in one frame would be visible as a stutter.
const PICTURES_PER_FRAME: usize = 3;

pub struct Canvas {
    pub view: View,
    /// Where the items of the view are on the way to their places.
    /// Empty when all have arrived.
    moving: Vec<Moving>,
    /// Items of the previous view that are fading away.
    leaving: Vec<(Item, Moving)>,
    /// Smaller or larger than the view while the window changes its size.
    size: Option<(f32, f32)>,
    /// Of the corners of the window.
    pub radius: f32,
    pub hovered: Option<Action>,
    /// What the user has chosen by the arrows.
    pub focus: Option<Area>,
    /// What the user writes, and how far a long text is moved to the left.
    field: Field,
    shift: f32,
    /// Part of the view that the user holds, and how far it was moved.
    pub lifted: Option<(Area, (f32, f32))>,
    pub dirty: bool,
    screen: Screen,
    surface: Surface,
    /// Pictures that cannot be read are remembered as None and left out.
    icons: HashMap<String, Option<Bitmap>>,
    thumbnails: HashMap<u64, Option<Bitmap>>,
    /// The last picture from the disk.
    photo: Option<(String, Option<Bitmap>)>,
    wallpapers: HashMap<Wallpaper, Bitmap>,
    tray: Vec<(tray::Icon, Option<Bitmap>)>,
    covers: Vec<(Arc<Vec<u8>>, Option<Bitmap>)>,
    hwnd: HWND,
    /// Live pictures of windows and where they are, in pixels.
    windows: Vec<(HWND, Thumbnail, RECT)>,
}

impl Canvas {
    pub fn new(graphics: Rc<Graphics>, hwnd: HWND, screen: Screen) -> Result<Self> {
        Ok(Self {
            view: View::default(),
            moving: Vec::new(),
            leaving: Vec::new(),
            size: None,
            radius: RADIUS,
            hovered: None,
            focus: None,
            field: Field::default(),
            shift: 0.0,
            lifted: None,
            dirty: true,
            screen,
            surface: Surface::new(graphics, hwnd, screen.scale)?,
            icons: HashMap::new(),
            thumbnails: HashMap::new(),
            photo: None,
            wallpapers: HashMap::new(),
            tray: Vec::new(),
            covers: Vec::new(),
            hwnd,
            windows: Vec::new(),
        })
    }

    /// Like `set_view`, but what both views have moves to its new place and
    /// the rest fades in or out.
    pub fn change_view(&mut self, view: View, model: &Model) -> Result<()> {
        let mut old: Vec<(Item, Moving)> = Vec::new();
        let items = std::mem::take(&mut self.view.items);
        let mut moving = std::mem::take(&mut self.moving).into_iter();
        for item in items {
            let place = moving.next().unwrap_or(Moving::at(item.area, 1.0));
            old.push((item, place));
        }
        // What was leaving and is wanted again comes back.
        old.append(&mut self.leaving);
        let moving = view.items.iter().map(|item| {
            let same = old
                .iter()
                .position(|(known, _)| is_same(&known.look, &item.look));
            let mut place = match same {
                Some(index) => old.remove(index).1,
                None => Moving::at(item.area, 0.0),
            };
            place.go_to(item.area, 1.0);
            place
        });
        let moving = moving.collect();
        for (item, place) in &mut old {
            place.go_to(item.area, 0.0);
        }
        self.set_view(view, model)?;
        (self.moving, self.leaving) = (moving, old);
        Ok(())
    }

    /// One frame of the changes. Returns true while something moves.
    pub fn step(&mut self) -> bool {
        let mut moves = false;
        for place in &mut self.moving {
            moves |= place.step();
        }
        self.leaving.retain_mut(|(_, place)| place.step());
        moves |= !self.leaving.is_empty();
        if !moves {
            self.moving.clear();
        }
        self.dirty |= moves;
        moves
    }

    pub fn is_moving(&self) -> bool {
        !self.moving.is_empty() || !self.leaving.is_empty()
    }

    /// Moves the slider to the pointer and returns its value.
    pub fn slide_to(&mut self, action: &Action, x: i32) -> Option<f32> {
        let x = x as f32 / self.screen.scale;
        let mut items = self.view.items.iter_mut();
        items.find_map(|item| match &mut item.look {
            Look::Slider { value, .. } if item.action.as_ref() == Some(action) => {
                let width = item.area.right - item.area.left - NUMBER;
                *value = ((x - item.area.left) / width).clamp(0.0, 1.0);
                self.dirty = true;
                Some(*value)
            }
            _ => None,
        })
    }

    /// How this window differs from the chosen style.
    pub fn use_look(&mut self, look: WidgetLook) {
        self.dirty |= look != self.surface.own;
        self.surface.own = look;
    }

    /// None makes the window as large as the view.
    pub fn set_size(&mut self, size: Option<(f32, f32)>) -> Result<()> {
        self.size = size;
        self.dirty = true;
        self.fit()
    }

    fn fit(&mut self) -> Result<()> {
        let (width, height) = self.size.unwrap_or((self.view.width, self.view.height));
        self.surface.resize(SIZE {
            cx: self.screen.pixels(width),
            cy: self.screen.pixels(height),
        })
    }

    /// The caret stays in sight, a long text moves under it.
    pub fn follow_field(&mut self, field: &Field) -> Result<()> {
        let Some(place) = self.input() else {
            return Ok(());
        };
        let caret = self
            .surface
            .width_of(&field[..field.caret()], Font::Normal)?;
        let whole = self.surface.width_of(field, Font::Normal)?;
        let room = place.right - place.left - CARET;
        self.shift = self.shift.min(caret).max(caret - room);
        self.shift = self.shift.min((whole - room).max(0.0));
        self.field = field.clone();
        self.dirty = true;
        Ok(())
    }

    /// Where the text of the input is.
    fn input(&self) -> Option<Area> {
        let mut items = self.view.items.iter();
        let input = items.find(|item| matches!(item.look, Look::Input { .. }))?;
        Some(text_of_input(input.area))
    }

    pub fn is_over_input(&self, (x, y): (i32, i32)) -> bool {
        let (x, y) = (x as f32 / self.screen.scale, y as f32 / self.screen.scale);
        let mut items = self.view.items.iter();
        items.any(|Item { area, look, .. }| {
            matches!(look, Look::Input { .. })
                && (area.left..area.right).contains(&x)
                && (area.top..area.bottom).contains(&y)
        })
    }

    /// The place between two letters that is the nearest to the pointer.
    pub fn place_in_input(&self, (x, _): (i32, i32)) -> Result<usize> {
        let left = self.input().map_or(0.0, |place| place.left);
        let x = x as f32 / self.screen.scale - left + self.shift;
        let places = self.field.char_indices().map(|(place, _)| place);
        let mut nearest = (f32::MAX, 0);
        for place in places.chain([self.field.len()]) {
            let away = (self.surface.width_of(&self.field[..place], Font::Normal)? - x).abs();
            if away < nearest.0 {
                nearest = (away, place);
            }
        }
        Ok(nearest.1)
    }

    pub fn set_view(&mut self, view: View, model: &Model) -> Result<()> {
        self.view = view;
        self.keep_focus();
        self.moving.clear();
        self.leaving.clear();
        self.load_tray(model);
        self.load_covers();
        self.load_windows();
        self.fit()?;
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

    fn load_covers(&mut self) {
        let mut old = std::mem::take(&mut self.covers);
        for item in &self.view.items {
            let Look::Cover(Some(file)) = &item.look else {
                continue;
            };
            let known = old.iter().position(|(known, _)| known == file);
            self.covers.push(match known {
                Some(index) => old.swap_remove(index),
                None => (file.clone(), self.surface.load_picture(file).ok()),
            });
        }
    }

    fn load_windows(&mut self) {
        let mut old = std::mem::take(&mut self.windows);
        for item in &self.view.items {
            let Look::Window(window) = item.look else {
                continue;
            };
            let known = old.iter().position(|(known, ..)| *known == window);
            let thumbnail = match known {
                Some(index) => Ok(old.swap_remove(index).1),
                None => Thumbnail::new(self.hwnd, window),
            };
            // Fails only for a window closed just now.
            if let Ok(thumbnail) = thumbnail {
                let place = pixels(&self.screen, item.area);
                self.windows.push((window, thumbnail, place));
            }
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
                Look::Photo(path) | Look::WholePhoto(path)
                    if self.photo.as_ref().is_none_or(|(known, _)| known != path) =>
                {
                    let picture = windows_list::picture(path)
                        .and_then(|picture| self.surface.load_icon(picture));
                    self.photo = Some((path.clone(), picture.ok()));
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
        for (_, thumbnail, place) in &self.windows {
            // Fails only for a window closed just now.
            let _ = thumbnail.show(*place, opacity);
        }
        self.surface.show(position, opacity)
    }

    pub fn hover(&mut self, action: Option<Action>) {
        self.dirty |= action != self.hovered;
        self.hovered = action;
    }

    /// Everything that the arrows can reach. Of more parts with the same
    /// action only the first one, which is the whole of it.
    fn buttons(&self) -> impl Iterator<Item = &Item> {
        let items = &self.view.items;
        items.iter().enumerate().filter_map(move |(index, item)| {
            let action = item.action.as_ref()?;
            let known = items[..index]
                .iter()
                .any(|other| other.action.as_ref() == Some(action));
            (!known).then_some(item)
        })
    }

    pub fn focused(&self) -> Option<&Item> {
        let focus = self.focus?;
        self.buttons().find(|item| item.area == focus)
    }

    /// Goes to the nearest button in this direction. Returns false when there
    /// is none.
    pub fn move_focus(&mut self, (right, down): (f32, f32)) -> bool {
        let next = match self.focus {
            None => self.buttons().next().map(|item| item.area),
            Some(from) => {
                let (x, y) = middle(from);
                let far = |item: &&Item| {
                    let place = item.area;
                    let (to_x, to_y) = middle(place);
                    let ahead = (to_x - x) * right + (to_y - y) * down;
                    // How much of the way would go to the side.
                    let gap = |a: (f32, f32), b: (f32, f32)| (b.0 - a.1).max(a.0 - b.1).max(0.0);
                    let aside = if right != 0.0 {
                        gap((from.top, from.bottom), (place.top, place.bottom))
                    } else {
                        gap((from.left, from.right), (place.left, place.right))
                    };
                    (ahead > 1.0 && aside <= ahead).then_some((ahead + aside * 8.0, place))
                };
                let found = self.buttons().filter_map(|item| far(&item));
                // In a column only what is right above or below, the rest scrolls.
                let scrolls = self.view.count > self.view.visible && down != 0.0;
                let found = found.filter(|(_, place)| {
                    !scrolls || (place.left < from.right && from.left < place.right)
                });
                let nearest = found.min_by(|a, b| a.0.total_cmp(&b.0));
                nearest.map(|(_, place)| place)
            }
        };
        self.dirty = true;
        let found = next.is_some();
        self.focus = next.or(self.focus);
        found
    }

    /// After a change of the content the nearest button stays chosen.
    fn keep_focus(&mut self) {
        let Some(focus) = self.focus else {
            return;
        };
        let (x, y) = middle(focus);
        let far = |item: &&Item| {
            let (to_x, to_y) = middle(item.area);
            (to_x - x).hypot(to_y - y)
        };
        let nearest = self.buttons().min_by(|a, b| far(a).total_cmp(&far(b)));
        self.focus = nearest.map(|item| item.area);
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

    /// The tile under the point and its place.
    pub fn tile_at(&self, (x, y): (i32, i32)) -> Option<(Tile, Area)> {
        let (x, y) = (x as f32 / self.screen.scale, y as f32 / self.screen.scale);
        let mut tiles = self.view.tiles.iter().copied();
        tiles.find(|(_, place)| {
            (place.left..place.right).contains(&x) && (place.top..place.bottom).contains(&y)
        })
    }

    /// Pixels inside the window where the action is.
    pub fn place_of(&self, action: &Action) -> Option<RECT> {
        let mut items = self.view.items.iter();
        let place = items
            .find(|item| item.action.as_ref() == Some(action))?
            .area;
        Some(pixels(&self.screen, place))
    }

    fn draw(&self) -> Result<()> {
        self.surface.begin((0.0, 0.0))?;
        let (width, height) = self.size.unwrap_or((self.view.width, self.view.height));
        let all = area(0.0, 0.0, width, height);
        self.surface.glass(all, self.radius, 1.0)?;
        for (item, place) in &self.leaving {
            self.draw_moving(item, place)?;
        }
        for (index, item) in self.view.items.iter().enumerate() {
            match self.moving.get(index) {
                Some(place) => self.draw_moving(item, place)?,
                None if self.is_lifted(item) => {}
                None => self.draw_item(&item.look, item.area, self.is_hovered(item))?,
            }
        }
        if let Some(focus) = self.focus {
            self.draw_item(&Look::Outline, focus, false)?;
        }
        // What the user holds is above everything else.
        if let Some((_, (dx, dy))) = self.lifted {
            for item in self.view.items.iter().filter(|item| self.is_lifted(item)) {
                let place = area(
                    item.area.left + dx,
                    item.area.top + dy,
                    item.area.right - item.area.left,
                    item.area.bottom - item.area.top,
                );
                self.draw_item(&item.look, place, true)?;
            }
        }
        self.surface.end()
    }

    fn is_lifted(&self, item: &Item) -> bool {
        self.lifted.is_some_and(|(held, _)| {
            let (x, y) = (
                (item.area.left + item.area.right) / 2.0,
                (item.area.top + item.area.bottom) / 2.0,
            );
            (held.left..held.right).contains(&x) && (held.top..held.bottom).contains(&y)
        })
    }

    fn is_hovered(&self, item: &Item) -> bool {
        item.action.is_some() && item.action == self.hovered
    }

    fn draw_moving(&self, item: &Item, place: &Moving) -> Result<()> {
        self.surface.begin_layer(place.opacity());
        self.draw_item(&item.look, place.area(), self.is_hovered(item))?;
        self.surface.end_layer();
        Ok(())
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
                let radius = (height.min(width) / 2.0).min(14.0);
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
            Look::MiniScreen { dock, autohide } => {
                surface.shade(place, 6.0, 0.12);
                let thickness = if *autohide { 5.0 } else { 6.0 } * dock.size;
                // An island floats, a strip lies along the whole edge.
                let (margin, short) = if *autohide { (2.5, 0.25) } else { (0.0, 0.0) };
                let bar = match dock.edge {
                    Edge::Bottom | Edge::Top => {
                        let top = if dock.edge == Edge::Top {
                            place.top + margin
                        } else {
                            place.bottom - margin - thickness
                        };
                        let left = place.left + width * short;
                        area(left, top, width * (1.0 - 2.0 * short), thickness)
                    }
                    Edge::Left | Edge::Right => {
                        let left = if dock.edge == Edge::Left {
                            place.left + margin
                        } else {
                            place.right - margin - thickness
                        };
                        let top = place.top + height * short;
                        area(left, top, thickness, height * (1.0 - 2.0 * short))
                    }
                };
                surface.fill(bar, 2.5, palette.accent, 1.0);
            }
            Look::Slider {
                value, range: None, ..
            } => {
                let width = width - NUMBER;
                self.rainbow(area(place.left, place.top, width, height), *value);
            }
            Look::Slider {
                symbol,
                value,
                range: Some((from, to)),
            } => {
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
                let text = format!("{} %", (from + (to - from) * value).round());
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
            // Windows paints the picture itself.
            Look::Window(_) => surface.shade(place, 10.0, 0.06),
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
            Look::Photo(_) => match &self.photo {
                Some((_, Some(picture))) => surface.photo(picture, place, RADIUS - 6.0)?,
                _ => surface.shade(place, RADIUS - 6.0, 0.06),
            },
            Look::WholePhoto(_) => {
                if let Some((_, Some(picture))) = &self.photo {
                    surface.whole_picture(picture, place);
                }
            }
            Look::Bars(values, shape) => self.bars(place, values, *shape)?,
            Look::Style(palette) => surface.style_sample(palette, place)?,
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
                let inside = text_of_input(place);
                let style = (Font::Normal, Align::Left);
                let line = |from: f32, to: f32| Area {
                    left: inside.left + from - self.shift,
                    top: place.top + (height - LINE) / 2.0,
                    right: inside.left + to - self.shift,
                    bottom: place.top + (height + LINE) / 2.0,
                };
                let selection = self.field.selection();
                let from = surface.width_of(&self.field[..selection.start], Font::Normal)?;
                let to = surface.width_of(&self.field[..selection.end], Font::Normal)?;
                let caret = surface.width_of(&self.field[..self.field.caret()], Font::Normal)?;
                surface.clipped(inside, || {
                    surface.fill(line(from, to), 3.0, palette.accent, 0.45);
                    let whole = Area {
                        left: inside.left - self.shift,
                        ..inside
                    };
                    surface.text(text, style, whole, palette.text, 1.0)?;
                    surface.fill(line(caret, caret + CARET), 0.0, palette.text, 1.0);
                    Ok(())
                })?;
                if text.is_empty() {
                    let hint_place = Area {
                        left: inside.left + 6.0,
                        ..inside
                    };
                    surface.text(hint, style, hint_place, palette.text, 0.5)?;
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
            Look::Fox(pose) => fox::picture(surface, place, *pose)?,
            Look::Cover(file) => {
                let mut covers = self.covers.iter();
                match covers.find(|(known, _)| Some(known) == file.as_ref()) {
                    Some((_, Some(picture))) => surface.picture(picture, place, 1.0),
                    _ => {
                        surface.shade(place, 10.0, 0.08);
                        let font = (Font::Symbol, Align::Center);
                        surface.text("\u{E8D6}", font, place, palette.text, 0.6)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn tray_icon(&self, key: tray::Key) -> Option<&(tray::Icon, Option<Bitmap>)> {
        self.tray.iter().find(|(icon, _)| icon.key == key)
    }

    /// All the colours next to each other and a knob on the chosen one.
    fn rainbow(&self, place: Area, value: f32) {
        const STEPS: usize = 36;
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        let step = width / STEPS as f32;
        for index in 0..STEPS {
            let color = style::accent(index as f32 / STEPS as f32, false);
            let left = place.left + index as f32 * step;
            // A little wider, so that no gap is seen between them.
            let part = area(left, place.top + height * 0.2, step + 0.5, height * 0.6);
            self.surface.fill(part, 0.0, color, 1.0);
        }
        let left = place.left + (width - 8.0) * value;
        let knob = area(left, place.top, 8.0, height);
        self.surface.fill(knob, 4.0, WHITE, 1.0);
        self.surface.outline(knob, 4.0, rgba(0x000000, 0.35));
    }

    fn bars(&self, place: Area, values: &[f32], shape: Bars) -> Result<()> {
        let surface = &self.surface;
        let accent = surface.palette().accent;
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        let step = width / values.len().max(1) as f32;
        if shape == Bars::Wave {
            return surface.wave(place, values, accent);
        }
        let thick = match shape {
            Bars::Thin => (step * 0.30).max(2.0),
            _ => step * 0.64,
        };
        for (index, value) in values.iter().enumerate() {
            let left = place.left + index as f32 * step + (step - thick) / 2.0;
            let tall = (height * value).max(3.0);
            let radius = (thick / 2.0).min(3.0);
            let opacity = 0.55 + 0.45 * value;
            match shape {
                Bars::Dots => {
                    // As many dots above each other as fit.
                    let size = thick.min(8.0);
                    let count = (tall / (size * 1.4)).ceil() as usize;
                    for dot in 0..count {
                        let top = place.bottom - size - dot as f32 * size * 1.4;
                        let left = left + (thick - size) / 2.0;
                        let dot = area(left, top.max(place.top), size, size);
                        surface.fill(dot, size / 2.0, accent, opacity);
                    }
                }
                Bars::Mirror => {
                    let top = place.top + (height - tall) / 2.0;
                    surface.fill(area(left, top, thick, tall), radius, accent, opacity);
                }
                _ => {
                    let bar = area(left, place.bottom - tall, thick, tall);
                    surface.fill(bar, radius, accent, opacity);
                }
            }
        }
        Ok(())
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

/// Edges of an item and its opacity.
struct Moving([Animated; 5]);

impl Moving {
    fn at(area: Area, opacity: f32) -> Self {
        let values = [area.left, area.top, area.right, area.bottom, opacity];
        Self(values.map(Animated::new))
    }

    fn go_to(&mut self, area: Area, opacity: f32) {
        let targets = [area.left, area.top, area.right, area.bottom, opacity];
        for (value, target) in self.0.iter_mut().zip(targets) {
            value.target = target;
        }
    }

    fn step(&mut self) -> bool {
        // All of them must move, so no short circuit.
        self.0
            .iter_mut()
            .fold(false, |moves, value| value.step() | moves)
    }

    fn area(&self) -> Area {
        let [left, top, right, bottom, _] = &self.0;
        Area {
            left: left.value,
            top: top.value,
            right: right.value,
            bottom: bottom.value,
        }
    }

    fn opacity(&self) -> f32 {
        self.0[4].value
    }
}

/// Whether the user sees the same thing, only elsewhere.
fn is_same(a: &Look, b: &Look) -> bool {
    match (a, b) {
        (
            Look::Text {
                text, font, align, ..
            },
            Look::Text {
                text: other,
                font: other_font,
                align: other_align,
                ..
            },
        ) => (text, font, align) == (other, other_font, other_align),
        (Look::Button { text, .. }, Look::Button { text: other, .. }) => text == other,
        (Look::Sky(sky, is_day), Look::Sky(other, other_is_day)) => {
            (sky, is_day) == (other, other_is_day)
        }
        (Look::Cover(_), Look::Cover(_)) | (Look::Progress(_), Look::Progress(_)) => true,
        _ => false,
    }
}

fn text_of_input(input: Area) -> Area {
    Area {
        left: input.left + 14.0,
        right: input.right - 12.0,
        ..input
    }
}

fn middle(place: Area) -> (f32, f32) {
    (
        (place.left + place.right) / 2.0,
        (place.top + place.bottom) / 2.0,
    )
}

fn pixels(screen: &Screen, place: Area) -> RECT {
    RECT {
        left: screen.pixels(place.left),
        top: screen.pixels(place.top),
        right: screen.pixels(place.right),
        bottom: screen.pixels(place.bottom),
    }
}

/// Name of an icon from a file among the others.
fn key(file: &str, index: i32) -> String {
    format!("{file},{index}")
}
