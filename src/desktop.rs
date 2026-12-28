//! Widgets on the desktop. As soon as a window opens on their screen they
//! hide, and a hidden widget does no work at all.

use crate::canvas::Canvas;
use crate::graphics::Graphics;
use crate::model::Model;
use crate::screens::Screen;
use crate::settings::{DesktopWidget, Placed};
use crate::views::{self, Action};
use crate::{window, windows_list};
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

pub struct Widget {
    pub hwnd: HWND,
    pub kind: DesktopWidget,
    screen: Screen,
    canvas: Canvas,
    position: POINT,
    visible: bool,
    moved: Option<window::Drag>,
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
            let (x, y) = views::desktop::first_place(placed.kind);
            let position = POINT {
                x: screen.rect.left + screen.pixels(x),
                y: screen.rect.top + screen.pixels(y),
            };
            (screen, position)
        });
        let Some((&screen, position)) = chosen.or(first) else {
            return Ok(None);
        };
        let hwnd = window::create(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)?;
        Ok(Some(Self {
            hwnd,
            kind: placed.kind,
            screen,
            canvas: Canvas::new(graphics, hwnd, screen)?,
            position,
            visible: false,
            moved: None,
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
            .set_view(views::desktop::build(self.kind, model), model)
    }

    pub fn animate(&mut self) -> Result<()> {
        if self.visible && self.canvas.update()? {
            self.canvas.show(None, 1.0)?;
        }
        Ok(())
    }

    pub fn refresh(&mut self) {
        self.canvas.dirty = true;
    }

    pub fn mouse_move(&mut self, point: (i32, i32)) {
        match &self.moved {
            Some(moved) => {
                if let Some((x, y)) = moved.follow() {
                    self.position = POINT { x, y };
                }
            }
            None => self.canvas.hover(self.canvas.action_at(point)),
        }
    }

    pub fn mouse_leave(&mut self) {
        self.canvas.hover(None);
    }

    /// The widget can be dragged by any place that is not a button.
    pub fn mouse_down(&mut self, point: (i32, i32)) {
        if self.canvas.action_at(point).is_none() {
            self.moved = Some(window::Drag::start(self.hwnd, point));
        }
    }

    pub fn mouse_up(&mut self, point: (i32, i32)) -> Click {
        match self.moved.take() {
            Some(_) => Click::Moved((self.position.x, self.position.y)),
            None => Click::On(self.canvas.action_at(point)),
        }
    }
}

/// What the user did with the widget.
pub enum Click {
    Moved((i32, i32)),
    On(Option<Action>),
}

impl Drop for Widget {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
