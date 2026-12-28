//! Live picture of another window, painted by Windows over our own window.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::*;
use windows::core::Result;

pub struct Thumbnail(isize);

impl Thumbnail {
    pub fn new(ours: HWND, shown: HWND) -> Result<Self> {
        Ok(Self(unsafe { DwmRegisterThumbnail(ours, shown)? }))
    }

    /// The whole window in the middle of the area, in pixels of our window.
    pub fn show(&self, area: RECT, opacity: f32) -> Result<()> {
        let size = unsafe { DwmQueryThumbnailSourceSize(self.0)? };
        let flags = DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY;
        let properties = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: flags,
            rcDestination: fit((size.cx, size.cy), area),
            opacity: (opacity * 255.0) as u8,
            fVisible: true.into(),
            ..Default::default()
        };
        unsafe { DwmUpdateThumbnailProperties(self.0, &properties) }
    }
}

impl Drop for Thumbnail {
    fn drop(&mut self) {
        // Fails only if the window has closed already.
        let _ = unsafe { DwmUnregisterThumbnail(self.0) };
    }
}

fn fit((width, height): (i32, i32), area: RECT) -> RECT {
    let (most_width, most_height) = (area.right - area.left, area.bottom - area.top);
    let zoom = (most_width as f32 / width.max(1) as f32)
        .min(most_height as f32 / height.max(1) as f32)
        .min(1.0);
    let width = (width as f32 * zoom).round() as i32;
    let height = (height as f32 * zoom).round() as i32;
    let left = area.left + (most_width - width) / 2;
    let top = area.top + (most_height - height) / 2;
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_shape_of_the_window() {
        let area = RECT {
            left: 10,
            top: 10,
            right: 210,
            bottom: 110,
        };
        let fitted = fit((1000, 1000), area);
        assert_eq!((fitted.left, fitted.right), (60, 160));
        assert_eq!((fitted.top, fitted.bottom), (10, 110));
    }
}
