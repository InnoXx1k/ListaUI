//! A picture in the memory that Windows can also draw into.

use std::ffi::c_void;
use windows::Win32::Graphics::Gdi::*;
use windows::core::Result;

pub struct Bitmap {
    pub dc: HDC,
    bitmap: HBITMAP,
    pixels: *mut [u8; 4],
    pub width: usize,
    pub height: usize,
}

impl Bitmap {
    pub fn new(width: usize, height: usize) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                // The first line is at the top.
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let mut pixels: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0)?;
            let dc = CreateCompatibleDC(None);
            SelectObject(dc, bitmap.into());
            Ok(Self {
                dc,
                bitmap,
                pixels: pixels.cast(),
                width,
                height,
            })
        }
    }

    /// Blue, green, red and opacity.
    pub fn pixels(&mut self) -> &mut [[u8; 4]] {
        unsafe {
            // What Windows still has to draw comes first.
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.pixels, self.width * self.height)
        }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}
