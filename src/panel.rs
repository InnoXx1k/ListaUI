//! The window that opens above a button of the bar.

use crate::bar::{Animated, STRIP_HEIGHT, Widget};
use crate::battery;
use crate::brightness::Brightness;
use crate::canvas::{Canvas, NUMBER};
use crate::graphics::Graphics;
use crate::model::Model;
use crate::screens::Screen;
use crate::views::{self, Action, Details, Look, State, quick};
use crate::{clipboard, network, sound, system, window, windows_list};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

const DISTANCE_FROM_BAR: f32 = 6.0;
const SLIDE: f32 = 14.0;

pub struct Panel {
    pub hwnd: HWND,
    pub widget: Widget,
    pub state: State,
    /// Window that the user worked with before.
    pub previous: HWND,
    pub screen: Screen,
    canvas: Canvas,
    /// Screen pixel above which the panel is centered.
    middle: i32,
    /// Lowest screen pixel that the panel may cover.
    bottom: i32,
    dragged: Option<Action>,
    moved: Option<window::Drag>,
    opening: Animated,
    clicked: Option<Clicked>,
}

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
        (middle, bottom): (i32, i32),
        details: Details,
        model: &Model,
    ) -> Result<Self> {
        let hwnd = window::create(match widget {
            Widget::Settings => WINDOW_EX_STYLE(0),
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
            middle,
            bottom,
            dragged: None,
            moved: None,
            opening,
            clicked: None,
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

    pub fn middle(&self) -> i32 {
        self.middle
    }

    /// The bar stays visible under a panel that belongs to it.
    pub fn keeps_bar(&self, screen: &Screen) -> bool {
        !self.is_window() && self.screen == *screen
    }

    /// Settings stay open like a normal window, other panels are only passing.
    pub fn is_window(&self) -> bool {
        self.widget == Widget::Settings
    }

    /// Other panels belong to a place on the bar.
    fn is_centered(&self) -> bool {
        self.is_window() || self.widget == Widget::Switcher
    }

    /// The pointer is over the panel.
    pub fn is_pointed_at(&self) -> bool {
        let mut place = RECT::default();
        // Fails only while Windows shows the lock screen.
        let known = unsafe { GetWindowRect(self.hwnd, &mut place) }.is_ok();
        known
            && system::cursor().is_some_and(|cursor| {
                (place.left..place.right).contains(&cursor.x)
                    && (place.top..place.bottom).contains(&cursor.y)
            })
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
        let mut window = RECT::default();
        unsafe { GetWindowRect(self.hwnd, &mut window) }.ok()?;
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
                self.state.details = Details::Sound {
                    // Empty without a sound device; the panel then says so.
                    outputs: sound::outputs().unwrap_or_default(),
                    apps: sound::apps().unwrap_or_default(),
                }
            }
            Widget::Battery => {
                let details = battery::read().map_err(|error| error.message());
                self.state.details = Details::Battery(details);
            }
            Widget::Quick => {
                if let Details::Quick { page, networks, .. } = &mut self.state.details
                    && *page == quick::Page::Wifi
                {
                    *networks = network::networks();
                }
            }
            _ => {}
        }
        self.rebuild(model)
    }

    pub fn rebuild(&mut self, model: &Model) -> Result<()> {
        if self.dragged.is_some() {
            return Ok(());
        }
        let view = views::build(self.widget, model, &self.state);
        self.canvas.set_view(view, model)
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

    /// `hidden` goes from 1 to 0 as the panel slides up into place.
    fn position(&self, hidden: f32) -> POINT {
        let rect = self.screen.rect;
        let margin = self.screen.pixels(8.0);
        let width = self.screen.pixels(self.canvas.view.width);
        let height = self.screen.pixels(self.canvas.view.height);
        let slide = self.screen.pixels(SLIDE * hidden);
        if self.is_centered() {
            return POINT {
                x: (rect.left + rect.right - width) / 2,
                y: (rect.top + rect.bottom - height) / 2 + slide,
            };
        }
        let above = self.bottom - height;
        let top = rect.top + margin;
        POINT {
            x: (self.middle - width / 2)
                .min(rect.right - width - margin)
                .max(rect.left + margin),
            // A menu without space above the pointer opens under it.
            y: slide
                + if self.widget == Widget::Menu
                    && above < top
                    && self.bottom + height < rect.bottom
                {
                    self.bottom
                } else {
                    above.max(top)
                },
        }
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
        self.canvas.hover(self.canvas.action_at(point));
    }

    pub fn mouse_leave(&mut self) {
        self.canvas.hover(None);
    }

    pub fn mouse_down(&mut self, point: (i32, i32), brightness: &Brightness) {
        match self.canvas.action_at(point) {
            Some(action @ (Action::Volume | Action::AppVolume(_) | Action::Brightness)) => {
                unsafe { SetCapture(self.hwnd) };
                self.slide(&action, point, brightness);
                self.dragged = Some(action);
            }
            None if self.is_window() => {
                self.moved = Some(window::Drag::start(self.hwnd, point));
            }
            _ => {}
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
        if self.moved.take().is_some() {
            return None;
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
        let control = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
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
            VK_UP => self.select(-1),
            VK_DOWN => self.select(1),
            VK_V if control && view.takes_text => {
                // Something else than text is ignored.
                if let Ok(text) = clipboard::text() {
                    let line = text.lines().next().unwrap_or_default().to_string();
                    self.type_text(&line);
                }
            }
            _ => {}
        }
        None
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
        if !self.canvas.view.takes_text {
            return;
        }
        if letter == BACKSPACE {
            self.state.input.pop();
            self.type_text("");
        } else if !letter.is_control() {
            self.type_text(letter.encode_utf8(&mut [0; 4]));
        }
    }

    fn type_text(&mut self, text: &str) {
        self.state.input.push_str(text);
        // Different results, so the list starts again from the top.
        self.state.selected = 0;
        self.state.scroll = 0;
    }

    /// Redraws the panel in the next frame.
    pub fn refresh(&mut self) {
        self.canvas.dirty = true;
    }

    /// Moves a slider to the pointer and applies its value.
    fn slide(&mut self, action: &Action, (x, _): (i32, i32), brightness: &Brightness) {
        let x = x as f32 / self.screen.scale;
        for item in &mut self.canvas.view.items {
            if item.action.as_ref() == Some(action)
                && let Look::Slider { value, .. } = &mut item.look
            {
                let width = item.area.right - item.area.left - NUMBER;
                *value = ((x - item.area.left) / width).clamp(0.0, 1.0);
                // Fails only if the device was unplugged just now.
                let _ = match action {
                    Action::AppVolume(name) => sound::set_app_volume(name, *value),
                    Action::Brightness => {
                        // Zero would turn some displays off.
                        *value = value.max(0.01);
                        brightness.set((*value * 100.0).round() as u8);
                        Ok(())
                    }
                    _ => sound::set_volume(*value),
                };
                self.canvas.dirty = true;
            }
        }
    }
}

/// Panels that appear by themselves leave the current window active.
fn takes_focus(widget: Widget) -> bool {
    !matches!(
        widget,
        Widget::Notice | Widget::Indicator | Widget::Preview | Widget::Switcher
    )
}

/// Lowest screen pixel for a panel above the bar.
pub fn above_bar(screen: &Screen) -> i32 {
    screen.rect.bottom - screen.pixels(STRIP_HEIGHT + DISTANCE_FROM_BAR)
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
