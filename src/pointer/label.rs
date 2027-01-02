//! Words on the badge next to the pointer.

use super::bitmap::Bitmap;
use super::canvas::Mask;
use crate::graphics::WHITE;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::{Result, w};
use windows_numerics::Vector2;

/// Height of the letters in DIPs.
const SIZE: f32 = 11.5;

pub struct Writer {
    write: IDWriteFactory,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
}

impl Writer {
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            // The software renderer never loses its device and the text is short.
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            })?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self {
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                brush: target.CreateSolidColorBrush(&WHITE, None)?,
                target,
            })
        }
    }

    /// The text with this many pixels in one DIP.
    pub fn write(&self, text: &str, scale: f32) -> Result<Mask> {
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let format = self.write.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                SIZE * scale,
                w!(""),
            )?;
            let layout = self.write.CreateTextLayout(&text, &format, 1e4, 1e4)?;
            let mut size = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut size)?;
            let (width, height) = (size.width.ceil() as usize, size.height.ceil() as usize);
            let mut bitmap = Bitmap::new(width, height)?;
            let all = RECT {
                right: width as i32,
                bottom: height as i32,
                ..Default::default()
            };
            self.target.BindDC(bitmap.dc, &all)?;
            self.target.BeginDraw();
            self.target.Clear(None);
            self.target.DrawTextLayout(
                Vector2::default(),
                &layout,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
            self.target.EndDraw(None, None)?;
            Ok(Mask {
                covers: bitmap.pixels().iter().map(|pixel| pixel[3]).collect(),
                width,
                height,
            })
        }
    }
}
