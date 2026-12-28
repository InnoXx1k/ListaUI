//! Drawing: Direct2D paints into a bitmap that becomes a transparent window.

use crate::settings::Theme;
use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;
use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

pub type Color = D2D1_COLOR_F;
pub type Area = D2D_RECT_F;
pub type Bitmap = ID2D1Bitmap;

const WHITE: Color = rgba(0xFFFFFF, 1.0);
const DARK: Color = rgba(0x14141A, 1.0);

/// Colours of the light or dark look.
#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Color,
    pub border: Color,
    pub text: Color,
    /// Buttons and cards are the text colour with low opacity.
    pub shade: f32,
    pub accent: Color,
    pub on_accent: Color,
}

impl Palette {
    pub fn read(theme: Theme) -> Result<Self> {
        let windows = UISettings::new()?;
        let light = match theme {
            Theme::Light => true,
            Theme::Dark => false,
            // Windows reports a white background in its light mode.
            Theme::System => windows.GetColorValue(UIColorType::Background)?.R > 128,
        };
        // The shades that Windows itself uses on light and dark surfaces.
        let accent = |kind| Ok::<_, Error>(from_windows(windows.GetColorValue(kind)?));
        Ok(if light {
            Self {
                background: rgba(0xF4F2F8, 0.95),
                border: rgba(0x000000, 0.10),
                text: DARK,
                shade: 0.75,
                accent: accent(UIColorType::AccentDark1)?,
                on_accent: WHITE,
            }
        } else {
            Self {
                background: rgba(0x17171D, 0.93),
                border: rgba(0xFFFFFF, 0.13),
                text: WHITE,
                shade: 1.0,
                accent: accent(UIColorType::AccentLight2)?,
                on_accent: DARK,
            }
        })
    }
}

fn from_windows(color: windows::UI::Color) -> Color {
    Color {
        r: color.R as f32 / 255.0,
        g: color.G as f32 / 255.0,
        b: color.B as f32 / 255.0,
        a: 1.0,
    }
}

const fn rgba(rgb: u32, a: f32) -> Color {
    Color {
        r: (rgb >> 16 & 0xFF) as f32 / 255.0,
        g: (rgb >> 8 & 0xFF) as f32 / 255.0,
        b: (rgb & 0xFF) as f32 / 255.0,
        a,
    }
}

pub const fn area(left: f32, top: f32, width: f32, height: f32) -> Area {
    Area {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Font {
    Small,
    Normal,
    Strong,
    Title,
    Huge,
    Symbol,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Shared by all windows.
pub struct Graphics {
    factory: ID2D1Factory,
    imaging: IWICImagingFactory,
    fonts: [IDWriteTextFormat; 6],
    round_ends: ID2D1StrokeStyle,
    pub palette: Cell<Palette>,
}

impl Graphics {
    pub fn new(palette: Palette) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let text = w!("Segoe UI Variable Text");
            let display = w!("Segoe UI Variable Display");
            let symbols = w!("Segoe Fluent Icons");
            let round = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            Ok(Self {
                round_ends: factory.CreateStrokeStyle(&round, None)?,
                factory,
                imaging: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
                // In the order of the Font enum.
                fonts: [
                    font(&write, text, 11.0, DWRITE_FONT_WEIGHT_NORMAL)?,
                    font(&write, text, 13.0, DWRITE_FONT_WEIGHT_NORMAL)?,
                    font(&write, text, 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
                    font(&write, display, 20.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
                    font(&write, display, 34.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
                    font(&write, symbols, 16.0, DWRITE_FONT_WEIGHT_NORMAL)?,
                ],
                palette: Cell::new(palette),
            })
        }
    }
}

fn font(
    write: &IDWriteFactory,
    family: PCWSTR,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
) -> Result<IDWriteTextFormat> {
    unsafe {
        let format = write.CreateTextFormat(
            family,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!(""),
        )?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let trimming = DWRITE_TRIMMING {
            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
            ..Default::default()
        };
        format.SetTrimming(&trimming, &write.CreateEllipsisTrimmingSign(&format)?)?;
        Ok(format)
    }
}

/// What one window shows.
pub struct Surface {
    graphics: Rc<Graphics>,
    hwnd: HWND,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    dc: HDC,
    bitmap: HBITMAP,
    size: SIZE,
}

impl Surface {
    pub fn new(graphics: Rc<Graphics>, hwnd: HWND, scale: f32) -> Result<Self> {
        unsafe {
            // The software renderer never loses its device and the windows are small.
            let target = graphics
                .factory
                .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                    r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    ..Default::default()
                })?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            target.SetDpi(96.0 * scale, 96.0 * scale);
            Ok(Self {
                graphics,
                hwnd,
                brush: target.CreateSolidColorBrush(&WHITE, None)?,
                target,
                dc: CreateCompatibleDC(None),
                bitmap: HBITMAP::default(),
                size: SIZE::default(),
            })
        }
    }

    pub fn palette(&self) -> Palette {
        self.graphics.palette.get()
    }

    /// Size in pixels.
    pub fn resize(&mut self, size: SIZE) -> Result<()> {
        if size == self.size {
            return Ok(());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.cx,
                biHeight: -size.cy,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let mut pixels: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0)?;
            SelectObject(self.dc, bitmap.into());
            let _ = DeleteObject(self.bitmap.into());
            self.bitmap = bitmap;
            self.size = size;
        }
        Ok(())
    }

    /// Everything drawn next is moved down by `shift` DIPs.
    pub fn begin(&self, shift: f32) -> Result<()> {
        let all = RECT {
            left: 0,
            top: 0,
            right: self.size.cx,
            bottom: self.size.cy,
        };
        unsafe {
            self.target.BindDC(self.dc, &all)?;
            self.target.BeginDraw();
            self.target.Clear(None);
            self.target
                .SetTransform(&Matrix3x2::translation(0.0, shift));
        }
        Ok(())
    }

    pub fn end(&self) -> Result<()> {
        unsafe { self.target.EndDraw(None, None) }
    }

    /// Puts the last drawn picture on the screen.
    pub fn show_at(&self, position: POINT, opacity: f32) -> Result<()> {
        self.show(Some(position), opacity)
    }

    /// Without a position the window stays where it is.
    pub fn show(&self, position: Option<POINT>, opacity: f32) -> Result<()> {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: (opacity * 255.0) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                None,
                position.as_ref().map(std::ptr::from_ref),
                Some(&self.size),
                Some(self.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }

    pub fn fill(&self, area: Area, radius: f32, color: Color, opacity: f32) {
        self.set_color(color, opacity);
        unsafe {
            self.target
                .FillRoundedRectangle(&rounded(area, radius), &self.brush)
        };
    }

    /// Slightly lighter or darker than what is under it.
    pub fn shade(&self, area: Area, radius: f32, opacity: f32) {
        let palette = self.palette();
        self.fill(area, radius, palette.text, opacity * palette.shade);
    }

    /// Surface with a thin edge: an island or a panel.
    pub fn glass(&self, area: Area, radius: f32, opacity: f32) {
        self.fill(area, radius, self.palette().background, opacity);
        let edge = Area {
            left: area.left + 0.5,
            top: area.top + 0.5,
            right: area.right - 0.5,
            bottom: area.bottom - 0.5,
        };
        self.set_color(self.palette().border, opacity);
        unsafe {
            self.target
                .DrawRoundedRectangle(&rounded(edge, radius), &self.brush, 1.0, None)
        };
    }

    pub fn text(
        &self,
        text: &str,
        (font, align): (Font, Align),
        area: Area,
        color: Color,
        opacity: f32,
    ) -> Result<()> {
        self.set_color(color, opacity);
        let text: Vec<u16> = text.encode_utf16().collect();
        let format = &self.graphics.fonts[font as usize];
        unsafe {
            format.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            self.target.DrawText(
                &text,
                format,
                &area,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        Ok(())
    }

    /// A circle filled clockwise from the top; `value` is 0 to 1.
    pub fn ring(&self, center: (f32, f32), radius: f32, value: f32, opacity: f32) -> Result<()> {
        const WIDTH: f32 = 2.5;
        let middle = Vector2 {
            x: center.0,
            y: center.1,
        };
        let circle = D2D1_ELLIPSE {
            point: middle,
            radiusX: radius,
            radiusY: radius,
        };
        const STEPS: u32 = 64;
        let point = |step: u32| {
            let angle = value.clamp(0.0, 1.0) * std::f32::consts::TAU * step as f32 / STEPS as f32;
            Vector2 {
                x: center.0 + radius * angle.sin(),
                y: center.1 - radius * angle.cos(),
            }
        };
        unsafe {
            self.set_color(self.palette().text, opacity * 0.18);
            self.target.DrawEllipse(&circle, &self.brush, WIDTH, None);

            let path = self.graphics.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(point(0), D2D1_FIGURE_BEGIN_HOLLOW);
            for step in 1..=STEPS {
                sink.AddLine(point(step));
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            self.set_color(self.palette().accent, opacity);
            self.target
                .DrawGeometry(&path, &self.brush, WIDTH, &self.graphics.round_ends);
        }
        Ok(())
    }

    /// Fills the area with the middle of the picture.
    pub fn picture(&self, picture: &Bitmap, area: Area, opacity: f32) {
        unsafe {
            let size = picture.GetSize();
            let side = size.width.min(size.height);
            let source = self::area(
                (size.width - side) / 2.0,
                (size.height - side) / 2.0,
                side,
                side,
            );
            self.target.DrawBitmap(
                picture,
                Some(&area),
                opacity,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                Some(&source),
            );
        }
    }

    pub fn load_icon(&self, icon: HBITMAP) -> Result<Bitmap> {
        unsafe {
            let source = self.graphics.imaging.CreateBitmapFromHBITMAP(
                icon,
                HPALETTE::default(),
                WICBitmapUsePremultipliedAlpha,
            );
            let _ = DeleteObject(icon.into());
            self.load(&source?.into())
        }
    }

    /// Small icon given as a handle, which stays with the caller.
    pub fn load_handle(&self, icon: HICON) -> Result<Bitmap> {
        unsafe { self.load(&self.graphics.imaging.CreateBitmapFromHICON(icon)?.into()) }
    }

    /// Decodes a picture file, such as an album cover.
    pub fn load_picture(&self, file: &[u8]) -> Result<Bitmap> {
        unsafe {
            let stream = SHCreateMemStream(Some(file)).ok_or(Error::from(E_OUTOFMEMORY))?;
            let decoder = self.graphics.imaging.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            self.load(&decoder.GetFrame(0)?.into())
        }
    }

    fn load(&self, source: &IWICBitmapSource) -> Result<Bitmap> {
        unsafe {
            let converter = self.graphics.imaging.CreateFormatConverter()?;
            converter.Initialize(
                source,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            self.target.CreateBitmapFromWicBitmap(&converter, None)
        }
    }

    fn set_color(&self, color: Color, opacity: f32) {
        unsafe {
            self.brush.SetColor(&color);
            self.brush.SetOpacity(opacity);
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

fn rounded(rect: Area, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect,
        radiusX: radius,
        radiusY: radius,
    }
}
