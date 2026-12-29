//! A window that opens right next to what the user clicked.

use crate::bar::{self, Animated, Widget};
use crate::battery;
use crate::brightness::Brightness;
use crate::canvas::Canvas;
use crate::clipboard::Content;
use crate::field::Way;
use crate::graphics::Graphics;
use crate::model::Model;
use crate::screens::Screen;
use crate::settings::{Dock, Edge, Tile};
use crate::views::{self, Action, Details, Look, Slide, State};
use crate::{clipboard, network, sound, system, window, windows_list};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

const SLIDE: f32 = 14.0;
/// Space between a panel and what it belongs to.
const GAP: f32 = 6.0;

/// Where a panel opens, in screen pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    /// Next to a button on the bar.
    Bar(RECT),
    /// On the right of something, or on the left when there is no room.
    Beside(RECT),
    /// Above something, or below it when there is no room.
    Above(RECT),
    /// In the middle of the screen.
    Center,
    /// The upper left corner of the screen.
    Corner,
}

impl Place {
    /// Above the pointer.
    pub fn point(POINT { x, y }: POINT) -> Self {
        Place::Above(RECT {
            left: x,
            top: y,
            right: x,
            bottom: y,
        })
    }
}

pub struct Panel {
    pub hwnd: HWND,
    pub widget: Widget,
    pub state: State,
    /// Window that the user worked with before.
    pub previous: HWND,
    pub screen: Screen,
    canvas: Canvas,
    pub place: Place,
    /// Where the bar is.
    dock: Dock,
    dragged: Option<Action>,
    moved: Option<window::Drag>,
    held: Option<Held>,
    /// The user selects text with the mouse.
    selects: bool,
    opening: Animated,
    clicked: Option<Clicked>,
    /// File under the pressed button of the mouse, and where it was pressed.
    pulled: Option<(String, (i32, i32))>,
}

/// A tile that the user is moving.
struct Held {
    tile: Tile,
    start: (i32, i32),
    /// Where on the tile the pointer took it, in DIPs.
    inside: (f32, f32),
    moved: bool,
}

/// How far the pointer goes before a press becomes dragging.
const FIRST_STEP: f32 = 6.0;

/// A program whose icon the user clicked. The panel waits for its window.
struct Clicked {
    at: Instant,
    process: u32,
}

impl Panel {
    pub fn open(
        graphics: Rc<Graphics>,
        screen: Screen,
        widget: Widget,
        place: Place,
        details: Details,
        model: &Model,
    ) -> Result<Self> {
        let hwnd = window::create(match widget {
            Widget::Settings | Widget::Guide => WINDOW_EX_STYLE(0),
            // Clicks go through to what is under it.
            Widget::Tip | Widget::Overlay => {
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT
            }
            _ if !takes_focus(widget) => WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            _ => WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        })?;
        let mut opening = Animated::new(0.0);
        opening.target = 1.0;
        let mut panel = Self {
            hwnd,
            widget,
            state: State::new(details),
            previous: unsafe { GetForegroundWindow() },
            screen,
            canvas: Canvas::new(graphics, hwnd, screen)?,
            place,
            dock: model.settings.dock(),
            dragged: None,
            moved: None,
            held: None,
            selects: false,
            opening,
            clicked: None,
            pulled: None,
        };
        panel.reload(model)?;
        panel.animate()?;
        unsafe {
            if takes_focus(widget) {
                let _ = ShowWindow(hwnd, SW_SHOW);
                system::bring_to_front(hwnd);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOWNA);
            }
        }
        Ok(panel)
    }

    /// The bar stays visible under a panel that belongs to it.
    pub fn keeps_bar(&self, screen: &Screen) -> bool {
        !self.is_window() && self.screen == *screen
    }

    /// Settings stay open like a normal window, other panels are only passing.
    pub fn is_window(&self) -> bool {
        matches!(self.widget, Widget::Settings | Widget::Guide)
    }

    /// The pointer is over the panel.
    pub fn is_pointed_at(&self) -> bool {
        let cursor = system::cursor();
        cursor.is_some_and(|cursor| system::contains(&self.rect(), cursor))
    }

    /// Screen pixels that the panel covers.
    pub fn rect(&self) -> RECT {
        let mut place = RECT::default();
        // Fails only for a window that is gone, and ours is not.
        let _ = unsafe { GetWindowRect(self.hwnd, &mut place) };
        place
    }

    /// The user went on to work elsewhere.
    pub fn is_abandoned(&mut self) -> bool {
        let active = unsafe { GetForegroundWindow() };
        if self.is_window() || active == self.hwnd {
            return false;
        }
        match &mut self.clicked {
            Some(clicked) => clicked.is_over(active),
            None => true,
        }
    }

    /// Stays open as long as the user works with a window of the clicked program.
    pub fn wait_for_program(&mut self) {
        self.clicked = Some(Clicked {
            at: Instant::now(),
            process: 0,
        });
    }

    /// Screen pixels where the action is.
    pub fn place_of(&self, action: &Action) -> Option<RECT> {
        let place = self.canvas.place_of(action)?;
        let window = self.rect();
        Some(RECT {
            left: window.left + place.left,
            top: window.top + place.top,
            right: window.left + place.right,
            bottom: window.top + place.bottom,
        })
    }

    /// Reads the details again and rebuilds the content.
    pub fn reload(&mut self, model: &Model) -> Result<()> {
        // A slider must not jump under the pointer.
        if self.dragged.is_some() {
            return Ok(());
        }
        match self.widget {
            Widget::Sound => {
                // Empty without a sound device; the panel then says so.
                let mut outputs = sound::outputs().unwrap_or_default();
                model.settings.dress(&mut outputs);
                self.state.details = Details::Sound {
                    outputs,
                    apps: sound::apps().unwrap_or_default(),
                    hidden: matches!(self.state.details, Details::Sound { hidden: true, .. }),
                }
            }
            Widget::Battery => {
                let details = battery::read().map_err(|error| error.message());
                self.state.details = Details::Battery(details);
            }
            Widget::Wifi => self.state.details = Details::Networks(network::networks()),
            _ => {}
        }
        self.rebuild(model)
    }

    pub fn rebuild(&mut self, model: &Model) -> Result<()> {
        if self.dragged.is_some() {
            return Ok(());
        }
        let view = views::build(self.widget, model, &self.state);
        self.canvas.set_view(view, model)?;
        self.canvas.follow_field(&self.state.input)
    }

    pub fn animate(&mut self) -> Result<()> {
        let moving = self.opening.step();
        if !self.canvas.update()? && !moving {
            return Ok(());
        }
        let opening = self.opening.value;
        // The user may have moved the settings window, so it is placed only once.
        let position = (moving || !self.is_window()).then(|| self.position(1.0 - opening));
        self.canvas.show(position, opening)
    }

    /// `hidden` goes from 1 to 0 as the panel slides away from the bar.
    fn position(&self, hidden: f32) -> POINT {
        let free = bar::free_space(&self.screen, self.dock);
        let gap = self.screen.pixels(GAP);
        let width = self.screen.pixels(self.canvas.view.width);
        let height = self.screen.pixels(self.canvas.view.height);
        let middle = |from: i32, to: i32, length: i32| (from + to - length) / 2;
        let (x, y) = match self.place {
            Place::Center => {
                let rect = self.screen.rect;
                (
                    middle(rect.left, rect.right, width),
                    middle(rect.top, rect.bottom, height),
                )
            }
            Place::Corner => (self.screen.rect.left, self.screen.rect.top),
            // Pushed out of the bar into the free space below.
            Place::Bar(button) if self.dock.edge.is_upright() => {
                (button.left, middle(button.top, button.bottom, height))
            }
            Place::Bar(button) => (middle(button.left, button.right, width), button.top),
            Place::Beside(rect) => {
                let right = rect.right + gap;
                let fits = right + width <= free.right;
                let left = rect.left - gap - width;
                (if fits { right } else { left }, rect.top)
            }
            Place::Above(rect) => {
                let above = rect.top - gap - height;
                let below = rect.bottom + gap;
                let fits = above >= free.top || below + height > free.bottom;
                let x = middle(rect.left, rect.right, width);
                (x, if fits { above } else { below })
            }
        };
        let slide = self.screen.pixels(SLIDE * hidden);
        let (dx, dy) = match self.dock.edge {
            Edge::Bottom => (0, slide),
            Edge::Top => (0, -slide),
            Edge::Left => (-slide, 0),
            Edge::Right => (slide, 0),
        };
        POINT {
            x: x.min(free.right - width).max(free.left) + dx,
            y: y.min(free.bottom - height).max(free.top) + dy,
        }
    }

    /// Moves the panel to the pointer.
    pub fn follow(&mut self, cursor: POINT) {
        self.place = Place::point(cursor);
        self.canvas.dirty = true;
    }

    pub fn mouse_move(&mut self, point: (i32, i32), brightness: &Brightness) {
        if let Some(action) = self.dragged.clone() {
            self.slide(&action, point, brightness);
            return;
        }
        if let Some(moved) = &self.moved {
            moved.follow();
            return;
        }
        if self.held.is_some() {
            return self.move_tile(point);
        }
        if self.selects {
            return self.put_caret(point, true);
        }
        self.canvas.hover(self.canvas.action_at(point));
    }

    pub fn mouse_leave(&mut self) {
        self.canvas.hover(None);
    }

    pub fn mouse_down(&mut self, point: (i32, i32), brightness: &Brightness) {
        self.canvas.focus = None;
        if self.canvas.is_over_input(point) {
            unsafe { SetCapture(self.hwnd) };
            self.selects = true;
            return self.put_caret(point, is_down(VK_SHIFT));
        }
        if let Some((tile, place)) = self.canvas.tile_at(point) {
            let (x, y) = self.dips(point);
            self.held = Some(Held {
                tile,
                start: point,
                inside: (x - place.left, y - place.top),
                moved: false,
            });
            unsafe { SetCapture(self.hwnd) };
            return;
        }
        match self.canvas.action_at(point) {
            Some(
                action @ (Action::Volume
                | Action::AppVolume(_)
                | Action::Brightness
                | Action::Slide(_)),
            ) => {
                unsafe { SetCapture(self.hwnd) };
                self.slide(&action, point, brightness);
                self.dragged = Some(action);
            }
            Some(Action::DragOut(file)) => self.pulled = Some((file, point)),
            None if self.is_window() => {
                self.moved = Some(window::Drag::start(self.hwnd, point));
            }
            _ => {}
        }
    }

    /// After a double click into the text.
    pub fn select_word(&mut self) {
        if self.stop_selecting() {
            self.state.input.select_word();
            self.canvas.dirty = true;
        }
    }

    /// Returns whether the user was selecting.
    fn stop_selecting(&mut self) -> bool {
        let selects = std::mem::take(&mut self.selects);
        if selects {
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        selects
    }

    fn put_caret(&mut self, point: (i32, i32), selects: bool) {
        if let Ok(place) = self.canvas.place_in_input(point) {
            self.state.input.go_to(place, selects);
        }
    }

    /// The file that the user has just started to drag out of the panel.
    pub fn pulled_out(&mut self, point: (i32, i32)) -> Option<String> {
        let (file, start) = self.pulled.as_ref()?;
        if !self.is_far(*start, point) {
            return None;
        }
        let file = file.clone();
        self.pulled = None;
        Some(file)
    }

    fn is_far(&self, start: (i32, i32), (x, y): (i32, i32)) -> bool {
        let step = self.screen.pixels(FIRST_STEP);
        (x - start.0).abs() >= step || (y - start.1).abs() >= step
    }

    fn dips(&self, (x, y): (i32, i32)) -> (f32, f32) {
        (x as f32 / self.screen.scale, y as f32 / self.screen.scale)
    }

    /// The held tile stays under the pointer.
    fn move_tile(&mut self, point: (i32, i32)) {
        let (x, y) = self.dips(point);
        let Some(held) = &self.held else {
            return;
        };
        if !held.moved && !self.is_far(held.start, point) {
            return;
        }
        let (tile, inside) = (held.tile, held.inside);
        let mut tiles = self.canvas.view.tiles.iter();
        if let Some((_, place)) = tiles.find(|(known, _)| *known == tile) {
            let way = (x - inside.0 - place.left, y - inside.1 - place.top);
            self.canvas.lifted = Some((*place, way));
            self.canvas.dirty = true;
        }
        if let Some(held) = &mut self.held {
            held.moved = true;
        }
    }

    /// The tile that the user moves and the one that is under it.
    pub fn moved_tiles(&self, point: (i32, i32)) -> Option<(Tile, Tile)> {
        let held = self.held.as_ref().filter(|held| held.moved)?;
        let (other, _) = self.canvas.tile_at(point)?;
        (other != held.tile).then_some((held.tile, other))
    }

    /// The setting whose slider the user moves, and where the slider is.
    pub fn slide_of_setting(&self) -> Option<(Slide, f32)> {
        let Some(Action::Slide(slide)) = self.dragged else {
            return None;
        };
        let mut items = self.canvas.view.items.iter();
        items.find_map(|item| match item.look {
            Look::Slider { value, .. } if item.action == self.dragged => Some((slide, value)),
            _ => None,
        })
    }

    /// Explains what is under the pointer, and where that is.
    pub fn tip(&self) -> Option<(Place, String)> {
        let cursor = system::cursor()?;
        let window = self.rect();
        if self.held.is_some() || !system::contains(&window, cursor) {
            return None;
        }
        let point = (cursor.x - window.left, cursor.y - window.top);
        if let Some((tile, place)) = self.canvas.tile_at(point) {
            let pixels = |dips| self.screen.pixels(dips);
            let place = RECT {
                left: window.left + pixels(place.left),
                top: window.top + pixels(place.top),
                right: window.left + pixels(place.right),
                bottom: window.top + pixels(place.bottom),
            };
            return Some((Place::Above(place), views::tips::of_tile(tile).into()));
        }
        let action = self.canvas.action_at(point)?;
        let text = views::tips::of_action(&action)?;
        Some((Place::Above(self.place_of(&action)?), text.into()))
    }

    /// The panel shows something that the quick settings read.
    pub fn shows_quick(&self) -> bool {
        matches!(
            self.widget,
            Widget::Quick | Widget::Wifi | Widget::Bluetooth | Widget::Project | Widget::Refresh
        )
    }

    /// Returns what the user clicked, for the app to do.
    pub fn mouse_up(&mut self, point: (i32, i32)) -> Option<Action> {
        self.pulled = None;
        if self.stop_selecting() {
            return None;
        }
        if self.dragged.take().is_some() {
            unsafe {
                let _ = ReleaseCapture();
            }
            return None;
        }
        if self.moved.take().is_some() {
            return None;
        }
        if let Some(held) = self.held.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            self.canvas.lifted = None;
            self.canvas.dirty = true;
            if held.moved {
                return None;
            }
        }
        self.canvas.action_at(point)
    }

    pub fn action_at(&self, point: (i32, i32)) -> Option<Action> {
        self.canvas.action_at(point)
    }

    /// Positive steps go down.
    pub fn scroll(&mut self, steps: i32) {
        let view = &self.canvas.view;
        let last = view.count.saturating_sub(view.visible);
        let first = self.state.scroll.saturating_add_signed(steps as isize);
        self.state.scroll = first.min(last);
    }

    /// Returns the action of a shortcut, for the app to do.
    pub fn key_down(&mut self, key: VIRTUAL_KEY) -> Option<Action> {
        // The right Alt writes signs and Windows reports it with Control.
        let control = is_down(VK_CONTROL) && !is_down(VK_MENU);
        if key == VK_RETURN
            && let Some(item) = self.canvas.focused()
        {
            return item.action.clone();
        }
        if self.canvas.view.takes_text && self.edit(key, control) {
            return None;
        }
        let view = &self.canvas.view;
        let shortcut = view
            .keys
            .iter()
            .find(|(wanted, with_control, _)| *wanted == key && *with_control == control);
        if let Some((_, _, action)) = shortcut {
            return Some(action.clone());
        }
        match key {
            VK_ESCAPE => return Some(Action::Close),
            VK_UP if view.is_list => self.select(-1),
            VK_DOWN if view.is_list => self.select(1),
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT if !view.is_list => {
                let way = match key {
                    VK_UP => (0.0, -1.0),
                    VK_DOWN => (0.0, 1.0),
                    VK_LEFT => (-1.0, 0.0),
                    _ => (1.0, 0.0),
                };
                if !self.canvas.move_focus(way) && way.0 == 0.0 {
                    self.scroll(way.1 as i32);
                }
            }
            _ => {}
        }
        None
    }

    /// The usual keys of a text field. Returns false when the key is not for it.
    fn edit(&mut self, key: VIRTUAL_KEY, control: bool) -> bool {
        // The arrows choose buttons when there is no text or one is chosen.
        let writes = self.canvas.focus.is_none() && !self.state.input.is_empty();
        let input = &mut self.state.input;
        let way = match key {
            VK_LEFT if control => Way::WordLeft,
            VK_RIGHT if control => Way::WordRight,
            VK_LEFT => Way::Left,
            VK_RIGHT => Way::Right,
            VK_HOME => Way::Start,
            VK_END => Way::End,
            VK_DELETE if writes => {
                let way = if control { Way::WordRight } else { Way::Right };
                let deleted = input.delete(way);
                if deleted {
                    self.start_again();
                }
                return deleted;
            }
            VK_A if control => {
                input.select_all();
                self.canvas.focus = None;
                return true;
            }
            VK_C | VK_X if control => {
                let text = input.selected_text().to_string();
                let copied =
                    !text.is_empty() && clipboard::write(self.hwnd, &Content::Text(text)).is_ok();
                if copied && key == VK_X {
                    input.delete(Way::Left);
                    self.start_again();
                }
                return true;
            }
            VK_V if control => {
                // Something else than text is ignored.
                if let Ok(text) = clipboard::text() {
                    input.write(text.lines().next().unwrap_or_default());
                    self.start_again();
                }
                return true;
            }
            VK_Z | VK_Y if control => {
                if key == VK_Z {
                    input.undo();
                } else {
                    input.redo();
                }
                self.start_again();
                return true;
            }
            _ => return false,
        };
        if writes {
            input.go(way, is_down(VK_SHIFT));
        }
        writes
    }

    /// Moves the slider chosen by the keyboard. Returns the setting that it
    /// changes, or None when no slider is chosen.
    pub fn nudge(
        &mut self,
        key: VIRTUAL_KEY,
        brightness: &Brightness,
    ) -> Option<Option<(Slide, f32)>> {
        const STEP: f32 = 0.05;
        let step = match key {
            VK_LEFT => -STEP,
            VK_RIGHT => STEP,
            _ => return None,
        };
        let item = self.canvas.focused()?;
        let (Look::Slider { value, .. }, Some(action)) = (&item.look, &item.action) else {
            return None;
        };
        let (value, action) = ((value + step).clamp(0.0, 1.0), action.clone());
        self.apply(&action, value, brightness);
        Some(match action {
            Action::Slide(slide) => Some((slide, value)),
            _ => None,
        })
    }

    fn select(&mut self, step: isize) {
        let view = &self.canvas.view;
        let state = &mut self.state;
        let last = view.count.saturating_sub(1);
        state.selected = state.selected.saturating_add_signed(step).min(last);
        let first = (state.selected + 1).saturating_sub(view.visible);
        state.scroll = state.scroll.clamp(first, state.selected);
    }

    pub fn type_letter(&mut self, letter: char) {
        const BACKSPACE: char = '\u{8}';
        const BACKSPACE_WITH_CONTROL: char = '\u{7f}';
        if !self.canvas.view.takes_text {
            return;
        }
        let input = &mut self.state.input;
        match letter {
            BACKSPACE => _ = input.delete(Way::Left),
            BACKSPACE_WITH_CONTROL => _ = input.delete(Way::WordLeft),
            _ if letter.is_control() => return,
            _ => input.write(letter.encode_utf8(&mut [0; 4])),
        }
        self.start_again();
    }

    /// Different text gives different results, the list starts from the top.
    fn start_again(&mut self) {
        self.canvas.focus = None;
        self.state.selected = 0;
        self.state.scroll = 0;
    }

    /// Redraws the panel in the next frame.
    pub fn refresh(&mut self) {
        self.canvas.dirty = true;
    }

    /// Moves a slider to the pointer and applies its value.
    fn slide(&mut self, action: &Action, (x, _): (i32, i32), brightness: &Brightness) {
        let Some(value) = self.canvas.slide_to(action, x) else {
            return;
        };
        self.apply(action, value, brightness);
    }

    fn apply(&self, action: &Action, value: f32, brightness: &Brightness) {
        // Fails only if the device was unplugged just now.
        let _ = match action {
            Action::AppVolume(name) => sound::set_app_volume(name, value),
            Action::Brightness => {
                // Zero would turn some displays off.
                brightness.set((value * 100.0).round().max(1.0) as u8);
                Ok(())
            }
            // The app then changes the setting.
            Action::Slide(_) => Ok(()),
            _ => sound::set_volume(value),
        };
    }
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0 as i32) < 0 }
}

/// Panels that appear by themselves leave the current window active.
fn takes_focus(widget: Widget) -> bool {
    !matches!(
        widget,
        Widget::Notice
            | Widget::Banner
            | Widget::Tip
            | Widget::Indicator
            | Widget::TakeBack
            | Widget::Preview
            | Widget::Switcher
            | Widget::Picker
            | Widget::Overlay
            | Widget::Peek
    )
}

impl Clicked {
    fn is_over(&mut self, active: HWND) -> bool {
        const TIME_TO_OPEN: Duration = Duration::from_secs(2);
        // No window is active for a moment while they change.
        if active.is_invalid() {
            return false;
        }
        let process = windows_list::process(active);
        let pressed = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0;
        if !pressed && self.at.elapsed() < TIME_TO_OPEN {
            self.process = process;
            return false;
        }
        // A click into the main window of the program means that the user went on.
        process != self.process || pressed && windows_list::belongs_on_bar(active)
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
