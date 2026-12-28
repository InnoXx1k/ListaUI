//! Widgets on the desktop. As soon as a window opens on their screen they
//! hide, and a hidden widget does no work at all.

use crate::canvas::Canvas;
use crate::graphics::Graphics;
use crate::model::Model;
use crate::screens::Screen;
use crate::settings::{DesktopWidget, Placed};
use crate::views::Action;
use crate::views::desktop::{self, Size, Sizes};
use crate::{system, window, windows_list};
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result};

pub struct Widget {
    pub hwnd: HWND,
    pub kind: DesktopWidget,
    pub screen: Screen,
    canvas: Canvas,
    position: POINT,
    size: Size,
    visible: bool,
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
        Ok(Some(Self {
            hwnd,
            kind: placed.kind,
            screen,
            canvas: Canvas::new(graphics, hwnd, screen)?,
            position,
            size: sizes.limit(placed.size.unwrap_or(sizes.first)),
            visible: false,
            moved: None,
            resized: None,
        }))
    }

    /// `windows` are all open windows.
    pub fn update(&mut self, windows: &[HWND], model: &Model, changed: bool) -> Result<()> {
        let covered = windows.iter().any(|&window| {
            windows_list::covers_desktop(window) && self.screen.contains_window(window)
        });
        let appears = !covered && !self.visible;
        if covered && self.visible {
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
        self.visible = !covered;
        if appears || (self.visible && changed) {
            self.rebuild(model)?;
        }
        if appears {
            self.canvas.update()?;
            self.canvas.show(Some(self.position), 1.0)?;
            let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNA) };
        }
        Ok(())
    }

    fn rebuild(&mut self, model: &Model) -> Result<()> {
        self.canvas
            .set_view(desktop::build(self.kind, self.size, model), model)
    }

    pub fn animate(&mut self) -> Result<()> {
        if self.visible && self.canvas.update()? {
            self.canvas.show(Some(self.position), 1.0)?;
        }
        Ok(())
    }

    pub fn refresh(&mut self) {
        self.canvas.dirty = true;
    }

    pub fn mouse_move(&mut self, point: (i32, i32), model: &Model) -> Result<()> {
        if let Some(resized) = &self.resized {
            if let Some(cursor) = system::cursor() {
                (self.position, self.size) = resized.follow(cursor, self.kind, self.screen);
                self.rebuild(model)?;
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
        self.canvas.hover(None);
    }

    /// The widget can be resized by its edges and moved by any other place
    /// that is not a button.
    pub fn mouse_down(&mut self, point: (i32, i32)) {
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
        if self.resized.take().is_some() || self.moved.take().is_some() {
            // Fails only if Windows has already taken the pointer back.
            let _ = unsafe { ReleaseCapture() };
            return Click::Placed(Placed {
                kind: self.kind,
                position: Some((self.position.x, self.position.y)),
                size: Some(self.size),
            });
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
    Placed(Placed),
    On(Option<Action>),
}

impl Drop for Widget {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
