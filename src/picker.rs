//! Takes the colour of any pixel on the screen.

use crate::bar::Widget;
use crate::graphics::Graphics;
use crate::model::Model;
use crate::panel::{Panel, Place};
use crate::views::Details;
use crate::{pointer, screens, system, window};
use std::rc::Rc;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, Result};

pub struct Picker {
    /// Lies over all screens and takes the click.
    pub hwnd: HWND,
    panel: Panel,
    /// Picture of the screens from before that.
    picture: Picture,
    /// Left upper corner of all screens.
    origin: POINT,
    last: Option<POINT>,
}

struct Picture(HDC, HBITMAP);

impl Picker {
    pub fn open(graphics: Rc<Graphics>, model: &Model) -> Result<Self> {
        let screens = screens::all();
        let cursor = system::cursor().ok_or_else(Error::empty)?;
        let screen = screens
            .iter()
            .find(|screen| system::contains(&screen.rect, cursor));
        let screen = *screen.ok_or_else(Error::empty)?;
        let rects = screens.iter().map(|screen| screen.rect);
        let all = rects.reduce(|a, b| RECT {
            left: a.left.min(b.left),
            top: a.top.min(b.top),
            right: a.right.max(b.right),
            bottom: a.bottom.max(b.bottom),
        });
        let all = all.ok_or_else(Error::empty)?;
        unsafe {
            // The closed panel and our pointer must not be in the picture.
            pointer::step_aside();
            DwmFlush()?;
            let picture = Picture::take(all)?;
            let hwnd = window::create(WS_EX_TOPMOST | WS_EX_TOOLWINDOW)?;
            // Nobody sees it, but Windows gives it the clicks.
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA)?;
            let (width, height) = (all.right - all.left, all.bottom - all.top);
            let flags = SWP_SHOWWINDOW;
            SetWindowPos(hwnd, None, all.left, all.top, width, height, flags)?;
            system::bring_to_front(hwnd);
            let color = Details::Color([0; 3]);
            let place = Place::point(cursor);
            Ok(Self {
                hwnd,
                panel: Panel::open(graphics, screen, Widget::Picker, place, color, model)?,
                picture,
                origin: POINT {
                    x: all.left,
                    y: all.top,
                },
                last: None,
            })
        }
    }

    pub fn follow(&mut self, model: &Model) -> Result<()> {
        window::point_with(IDC_CROSS);
        let cursor = system::cursor();
        if cursor.is_some() && cursor != self.last {
            self.last = cursor;
            self.panel.state.details = Details::Color(self.color());
            self.panel.rebuild(model)?;
        }
        if let Some(cursor) = cursor {
            self.panel.follow(cursor);
        }
        self.panel.animate()
    }

    /// Red, green and blue under the pointer.
    pub fn color(&self) -> [u8; 3] {
        let POINT { x, y } = self.last.unwrap_or(self.origin);
        let (x, y) = (x - self.origin.x, y - self.origin.y);
        let color = unsafe { GetPixel(self.picture.0, x, y) }.0;
        [color as u8, (color >> 8) as u8, (color >> 16) as u8]
    }
}

impl Drop for Picker {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

impl Picture {
    unsafe fn take(all: RECT) -> Result<Self> {
        let (width, height) = (all.right - all.left, all.bottom - all.top);
        unsafe {
            let screen = GetDC(None);
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let memory = CreateCompatibleDC(Some(screen));
            SelectObject(memory, bitmap.into());
            let result = BitBlt(
                memory,
                0,
                0,
                width,
                height,
                Some(screen),
                all.left,
                all.top,
                SRCCOPY,
            );
            ReleaseDC(None, screen);
            let picture = Self(memory, bitmap);
            result.map(|()| picture)
        }
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.0);
            let _ = DeleteObject(self.1.into());
        }
    }
}
