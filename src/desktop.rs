//! Widgets on the desktop. As soon as a window opens on their screen they
//! pause: nothing moves there and the content changes only now and then.

use crate::bar::Animated;
use crate::canvas::Canvas;
use crate::graphics::Graphics;
use crate::model::Model;
use crate::screens::Screen;
use crate::settings::{DesktopWidget, Placed, Side};
use crate::views::Action;
use crate::views::desktop::{self, Size, Sizes};
use crate::{system, window, windows_list};
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result};

/// A paused widget gets new content after so many polls: 5 seconds.
const PAUSE: u32 = 25;

pub struct Widget {
    pub hwnd: HWND,
    pub kind: DesktopWidget,
    pub screen: Screen,
    /// None when the user chose the position by hand.
    pub side: Option<Side>,
    canvas: Canvas,
    position: POINT,
    /// Where it was when the user pressed the button of the mouse.
    start: POINT,
    size: Size,
    /// Edges on the screen while they move to the new size, in pixels.
    edges: Option<[Animated; 4]>,
    visible: bool,
    /// Polls since a window opened over the desktop, none while there is none.
    paused: Option<u32>,
    /// The pointer is over it.
    in_use: bool,
    /// Above the desktop, which Windows brings to the front for Win+D.
    pub raised: bool,
    moved: Option<window::Drag>,
    resized: Option<Resize>,
}

impl Widget {
    /// None when there is no screen to put it on.
    pub fn new(
        graphics: Rc<Graphics>,
        screens: &[Screen],
        placed: &Placed,
    ) -> Result<Option<Self>> {
        let chosen = placed.position.and_then(|(x, y)| {
            let holds = |screen: &&Screen| {
                let rect = screen.rect;
                (rect.left..rect.right).contains(&x) && (rect.top..rect.bottom).contains(&y)
            };
            Some((screens.iter().find(holds)?, POINT { x, y }))
        });
        // The first place, also used when the chosen screen is gone.
        let first = screens.first().map(|screen| {
            let (x, y) = desktop::first_place(placed.kind);
            let position = POINT {
                x: screen.rect.left + screen.pixels(x),
                y: screen.rect.top + screen.pixels(y),
            };
            (screen, position)
        });
        let Some((&screen, position)) = chosen.or(first) else {
            return Ok(None);
        };
        let sizes = Sizes::of(placed.kind);
        let hwnd = window::create(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)?;
        let mut canvas = Canvas::new(graphics, hwnd, screen)?;
        canvas.use_look(placed.look);
        Ok(Some(Self {
            hwnd,
            kind: placed.kind,
            side: placed.side,
            screen,
            canvas,
            position,
            start: position,
            size: sizes.limit(placed.size.unwrap_or(sizes.first)),
            edges: None,
            visible: false,
            paused: None,
            in_use: false,
            raised: false,
            moved: None,
            resized: None,
        }))
    }

    /// `windows` are all open windows. In a game the widget is `hidden`.
    pub fn update(
        &mut self,
        windows: &[HWND],
        model: &Model,
        changed: bool,
        hidden: bool,
    ) -> Result<()> {
        if hidden {
            if std::mem::take(&mut self.visible) {
                let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            }
            return Ok(());
        }
        if self.visible {
            self.follow_desktop()?;
        }
        let covered = !self.in_use
            && !self.raised
            && windows.iter().any(|&window| {
                windows_list::covers_desktop(window) && self.screen.contains_window(window)
            });
        let was_paused = self.paused.is_some();
        self.paused = covered.then(|| self.paused.map_or(0, |polls| (polls + 1) % PAUSE));
        let appears = !std::mem::replace(&mut self.visible, true);
        let fresh = match self.paused {
            Some(polls) => polls == PAUSE - 1,
            None => changed || was_paused,
        };
        if appears || fresh {
            self.rebuild(model)?;
        }
        if appears {
            self.canvas.update()?;
            self.canvas.show(Some(self.position), 1.0)?;
            // The open windows stay above it.
            self.put(HWND_BOTTOM)?;
        }
        Ok(())
    }

    fn put(&self, layer: HWND) -> Result<()> {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        unsafe { SetWindowPos(self.hwnd, Some(layer), 0, 0, 0, 0, flags) }
    }

    /// Stays above the desktop while Windows shows it in front of all windows.
    fn follow_desktop(&mut self) -> Result<()> {
        let front = unsafe { GetForegroundWindow() };
        let on_desktop = system::is_desktop(front);
        if !self.raised && on_desktop && system::is_above(front, self.hwnd) {
            self.raised = true;
            self.put(HWND_TOPMOST)?;
        } else if self.raised && !on_desktop && windows_list::process(front) != std::process::id() {
            self.raised = false;
            self.put(HWND_BOTTOM)?;
        }
        Ok(())
    }

    /// The content can move.
    pub fn is_live(&self) -> bool {
        self.visible && self.paused.is_none()
    }

    pub fn rebuild(&mut self, model: &Model) -> Result<()> {
        self.canvas.use_look(model.settings.widget_look(self.kind));
        let mut view = desktop::build(self.kind, self.size, model);
        if model.editing {
            desktop::add_cross(&mut view, self.kind);
        }
        self.canvas.set_view(view, model)
    }

    pub fn animate(&mut self) -> Result<()> {
        if !self.visible {
            return Ok(());
        }
        let mut position = self.position;
        if let Some(edges) = &mut self.edges {
            let moves = edges
                .iter_mut()
                .fold(false, |moves, edge| edge.step() | moves);
            let [left, top, right, bottom] = &*edges;
            position = POINT {
                x: left.value.round() as i32,
                y: top.value.round() as i32,
            };
            let length =
                |from: &Animated, to: &Animated| (to.value - from.value) / self.screen.scale;
            let size = (length(left, right), length(top, bottom));
            self.canvas.set_size(moves.then_some(size))?;
            if !moves {
                self.edges = None;
            }
        }
        self.canvas.step();
        if self.canvas.update()? {
            self.canvas.show(Some(position), 1.0)?;
        }
        Ok(())
    }

    /// Width and height on the screen.
    pub fn pixels(&self) -> (i32, i32) {
        let (width, height) = self.size;
        (self.screen.pixels(width), self.screen.pixels(height))
    }

    pub fn place(&self) -> Placement {
        let (width, height) = self.pixels();
        RECT {
            left: self.position.x,
            top: self.position.y,
            right: self.position.x + width,
            bottom: self.position.y + height,
        }
    }

    /// Saves where it is now.
    pub fn remember(&self, desktop: &mut [Placed]) {
        let mut desktop = desktop.iter_mut();
        if let Some(placed) = desktop.find(|placed| placed.kind == self.kind) {
            placed.position = Some((self.position.x, self.position.y));
            placed.size = Some(self.size);
            placed.side = self.side;
        }
    }

    pub fn move_to(&mut self, position: POINT, model: &Model) -> Result<()> {
        if position == self.position {
            return Ok(());
        }
        if !self.visible {
            self.position = position;
            return Ok(());
        }
        self.change(position, self.size, model)
    }

    /// The window and its content move smoothly to the new size.
    fn change(&mut self, position: POINT, size: Size, model: &Model) -> Result<()> {
        let corners = |position: POINT, (width, height): Size| {
            let (left, top) = (position.x, position.y);
            let right = left + self.screen.pixels(width);
            let bottom = top + self.screen.pixels(height);
            [left, top, right, bottom].map(|edge| edge as f32)
        };
        let start = corners(self.position, self.size).map(Animated::new);
        let edges = self.edges.get_or_insert(start);
        for (edge, target) in edges.iter_mut().zip(corners(position, size)) {
            edge.target = target;
        }
        (self.position, self.size) = (position, size);
        let view = desktop::build(self.kind, size, model);
        self.canvas.change_view(view, model)
    }

    pub fn use_first_size(&mut self, model: &Model) -> Result<()> {
        self.change(self.position, Sizes::of(self.kind).first, model)
    }

    pub fn refresh(&mut self) {
        self.canvas.dirty = true;
    }

    pub fn mouse_move(&mut self, point: (i32, i32), model: &Model) -> Result<()> {
        self.in_use = true;
        if let Some(resized) = &self.resized {
            if let Some(cursor) = system::cursor() {
                let (position, size) = resized.follow(cursor, self.kind, self.screen);
                self.change(position, size, model)?;
            }
        } else if let Some(moved) = &self.moved {
            if let Some((x, y)) = moved.follow() {
                self.position = POINT { x, y };
            }
        } else {
            self.canvas.hover(self.canvas.action_at(point));
        }
        Ok(())
    }

    pub fn mouse_leave(&mut self) {
        self.in_use = false;
        self.canvas.hover(None);
    }

    /// The widget can be resized by its edges and moved by any other place
    /// that is not a button.
    pub fn mouse_down(&mut self, point: (i32, i32)) {
        self.start = self.position;
        let edges = self.edges(point);
        if edges != (0, 0) {
            // Without a pointer there was no click.
            if let Some(start) = system::cursor() {
                unsafe { SetCapture(self.hwnd) };
                self.resized = Some(Resize {
                    edges,
                    start,
                    position: self.position,
                    size: self.size,
                });
            }
        } else if self.canvas.action_at(point).is_none() {
            self.moved = Some(window::Drag::start(self.hwnd, point));
        }
    }

    pub fn mouse_up(&mut self, point: (i32, i32)) -> Click {
        let (resized, moved) = (self.resized.take(), self.moved.take());
        if resized.is_some() || moved.is_some() {
            // A widget moved by hand no longer holds on to a side.
            if moved.is_some() && self.position != self.start {
                self.side = None;
            }
            // Fails only if Windows has already taken the pointer back.
            let _ = unsafe { ReleaseCapture() };
            return Click::Placed;
        }
        Click::On(self.canvas.action_at(point))
    }

    /// Edges under the point: -1 is left or top, 1 is right or bottom.
    fn edges(&self, (x, y): (i32, i32)) -> (i32, i32) {
        const EDGE: f32 = 6.0;
        const CORNER: f32 = 18.0;
        let side = |at: f32, length: f32, reach: f32| {
            i32::from(at >= length - reach) - i32::from(at < reach)
        };
        let (x, y) = (x as f32 / self.screen.scale, y as f32 / self.screen.scale);
        let (width, height) = self.size;
        let corner = (side(x, width, CORNER), side(y, height, CORNER));
        if corner.0 != 0 && corner.1 != 0 {
            return corner;
        }
        (side(x, width, EDGE), side(y, height, EDGE))
    }

    /// How the pointer looks over the point.
    pub fn pointer(&self, point: (i32, i32)) -> PCWSTR {
        let edges = match &self.resized {
            Some(resized) => resized.edges,
            None if self.moved.is_some() => (0, 0),
            None => self.edges(point),
        };
        match edges {
            (0, 0) => IDC_ARROW,
            (_, 0) => IDC_SIZEWE,
            (0, _) => IDC_SIZENS,
            (x, y) if x == y => IDC_SIZENWSE,
            _ => IDC_SIZENESW,
        }
    }
}

/// Where a widget is on the screen, in pixels.
pub type Placement = RECT;

/// Corner of a widget of this size that holds on to a side of the screen.
/// `free` is the part of the screen without the bar.
/// It moves away from the edge until it covers none of the others.
pub fn aligned(
    (horizontal, vertical): Side,
    (width, height): (i32, i32),
    free: RECT,
    screen: &Screen,
    others: &[Placement],
) -> POINT {
    const MARGIN: f32 = 16.0;
    const SPACE: f32 = 12.0;
    let (margin, space) = (screen.pixels(MARGIN), screen.pixels(SPACE));
    let along = |side: i8, from: i32, to: i32, length: i32| match side {
        -1 => from + margin,
        0 => (from + to - length) / 2,
        _ => to - margin - length,
    };
    let mut place = POINT {
        x: along(horizontal, free.left, free.right, width),
        y: along(vertical, free.top, free.bottom, height),
    };
    // Each step passes one of the others, so none comes twice.
    while let Some(other) = others.iter().find(|other| {
        place.x < other.right + space
            && place.x + width + space > other.left
            && place.y < other.bottom + space
            && place.y + height + space > other.top
    }) {
        place.y = if vertical == 1 {
            other.top - space - height
        } else {
            other.bottom + space
        };
    }
    place
}

/// Resizing in progress, with everything as it was at the start.
struct Resize {
    edges: (i32, i32),
    start: POINT,
    position: POINT,
    size: Size,
}

impl Resize {
    fn follow(&self, cursor: POINT, kind: DesktopWidget, screen: Screen) -> (POINT, Size) {
        let grown = |edge: i32, distance: i32| (edge * distance) as f32 / screen.scale;
        let (width, height) = Sizes::of(kind).limit((
            self.size.0 + grown(self.edges.0, cursor.x - self.start.x),
            self.size.1 + grown(self.edges.1, cursor.y - self.start.y),
        ));
        // The opposite edge stays where it is.
        let moved = |edge: i32, old: f32, new: f32| match edge {
            -1 => screen.pixels(old) - screen.pixels(new),
            _ => 0,
        };
        let position = POINT {
            x: self.position.x + moved(self.edges.0, self.size.0, width),
            y: self.position.y + moved(self.edges.1, self.size.1, height),
        };
        (position, (width, height))
    }
}

/// What the user did with the widget.
pub enum Click {
    /// It was moved or resized.
    Placed,
    On(Option<Action>),
}

impl Drop for Widget {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use windows::Win32::Graphics::Gdi::HMONITOR;

    #[test]
    fn aligned_widgets_do_not_cover_each_other() {
        let screen = Screen {
            monitor: HMONITOR::default(),
            rect: RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            scale: 1.0,
        };
        let free = crate::bar::free_space(&screen, Settings::default().dock());
        let first = aligned((0, -1), (200, 100), free, &screen, &[]);
        assert_eq!((first.x, first.y), (860, 24));
        let other = RECT {
            left: first.x,
            top: first.y,
            right: first.x + 200,
            bottom: first.y + 100,
        };
        let second = aligned((0, -1), (400, 100), free, &screen, &[other]);
        assert_eq!((second.x, second.y), (760, 136));
        let corner = aligned((1, 1), (200, 100), free, &screen, &[other]);
        assert_eq!((corner.x, corner.y), (1696, 908));
    }
}
