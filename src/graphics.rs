//! Drawing: Direct2D paints into a bitmap that becomes a transparent window.

use crate::settings::{Settings, Theme, WidgetLook};
use crate::style::{self, Palette, Style, Typeface};
use crate::tint::{self, Hue};
use crate::weather::Sky;
use std::cell::{Cell, RefCell};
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
use windows::core::{BOOL, Error, HSTRING, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

pub type Color = D2D1_COLOR_F;
pub type Area = D2D_RECT_F;
pub type Bitmap = ID2D1Bitmap;

pub const WHITE: Color = rgba(0xFFFFFF, 1.0);
const DARK: Color = rgba(0x14141A, 1.0);

/// Colours of the chosen style. The normal one uses those of Windows, or of
/// the wallpaper when its hue is given; the `cover` of a song wins over both.
pub fn palette(settings: &Settings, hue: Option<Hue>, cover: Option<Hue>) -> Result<Palette> {
    let chosen = match settings.style {
        Style::Own => Some(settings.own_style.palette()),
        style => style.palette(),
    };
    let Some(palette) = chosen else {
        let palette = of_windows(settings.theme)?;
        return Ok(match cover.or(hue) {
            Some(hue) => tinted(palette, hue),
            None => palette,
        });
    };
    Ok(match cover {
        Some(hue) => Palette {
            accent: style::accent(hue, palette.light),
            on_accent: if palette.light { WHITE } else { DARK },
            ..palette
        },
        None => palette,
    })
}

fn of_windows(theme: Theme) -> Result<Palette> {
    let windows = UISettings::new()?;
    let light = match theme {
        Theme::Light => true,
        Theme::Dark => false,
        // Windows reports a white background in its light mode.
        Theme::System => windows.GetColorValue(UIColorType::Background)?.R > 128,
    };
    let (background, accent) = if light {
        (rgba(0xF4F2F8, 0.98), UIColorType::AccentDark1)
    } else {
        (rgba(0x17171D, 0.98), UIColorType::AccentLight2)
    };
    Ok(Palette {
        background,
        bottom: background,
        border: if light {
            rgba(0x000000, 0.10)
        } else {
            rgba(0xFFFFFF, 0.13)
        },
        border_width: 1.0,
        text: if light { DARK } else { WHITE },
        shade: if light { 0.75 } else { 1.0 },
        // The shades that Windows itself uses on light and dark surfaces.
        accent: from_windows(windows.GetColorValue(accent)?),
        on_accent: if light { WHITE } else { DARK },
        light,
        roundness: 1.0,
        blocky: false,
        shadow: false,
        typeface: Typeface::System,
    })
}

fn tinted(palette: Palette, hue: Hue) -> Palette {
    let (saturation, lightness) = if palette.light {
        (0.55, 0.945)
    } else {
        (0.30, 0.115)
    };
    let [r, g, b] = tint::color(hue, saturation, lightness);
    let background = Color { r, g, b, a: 0.98 };
    Palette {
        background,
        bottom: background,
        accent: style::accent(hue, palette.light),
        ..palette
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

pub const fn rgba(rgb: u32, a: f32) -> Color {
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
    /// Wrapped text of several lines.
    Body,
    SmallSymbol,
    BigSymbol,
    /// The time on the desktop.
    Clock,
    /// The time in words.
    Words,
}

/// The logo without its name, used like a symbol from the font.
pub const FOX: &str = "\u{F8FF}";
/// Its shapes on a square of 24; the eyes and the nose are holes.
const HEAD: &[(f32, f32)] = &[
    (2.50, 3.27),
    (2.20, 11.77),
    (2.22, 11.99),
    (2.30, 12.19),
    (2.44, 12.37),
    (11.44, 21.27),
    (11.64, 21.41),
    (11.88, 21.49),
    (12.12, 21.49),
    (12.36, 21.41),
    (12.56, 21.27),
    (21.56, 12.37),
    (21.70, 12.19),
    (21.78, 11.99),
    (21.80, 11.77),
    (21.50, 3.27),
    (21.45, 3.03),
    (21.34, 2.82),
    (21.17, 2.65),
    (20.95, 2.54),
    (20.71, 2.50),
    (20.47, 2.53),
    (20.25, 2.64),
    (14.96, 6.20),
    (9.04, 6.20),
    (3.75, 2.64),
    (3.53, 2.53),
    (3.29, 2.50),
    (3.05, 2.54),
    (2.83, 2.65),
    (2.66, 2.82),
    (2.55, 3.03),
];
const NOSE: &[(f32, f32)] = &[
    (9.98, 17.54),
    (11.68, 19.74),
    (11.88, 19.88),
    (12.12, 19.88),
    (12.32, 19.74),
    (14.02, 17.54),
    (14.10, 17.34),
    (14.06, 17.12),
    (13.91, 16.96),
    (13.70, 16.90),
    (10.30, 16.90),
    (10.09, 16.96),
    (9.94, 17.12),
    (9.90, 17.34),
];
const EYES: [(f32, f32); 2] = [(8.3, 11.8), (15.7, 11.8)];
const EYE: f32 = 1.35;

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

impl Align {
    fn for_text(self) -> DWRITE_TEXT_ALIGNMENT {
        match self {
            Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
        }
    }
}

/// Shared by all windows.
pub struct Graphics {
    factory: ID2D1Factory,
    imaging: IWICImagingFactory,
    fonts: RefCell<Fonts>,
    /// The fonts that come with the program.
    own_fonts: IDWriteFontCollection,
    round_ends: ID2D1StrokeStyle,
    fox: ID2D1PathGeometry,
    write: IDWriteFactory,
    palette: Cell<Palette>,
}

impl Graphics {
    pub fn new(palette: Palette) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let own_fonts = own_fonts(&write)?;
            let round = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            Ok(Self {
                round_ends: factory.CreateStrokeStyle(&round, None)?,
                fox: fox(&factory)?,
                factory,
                imaging: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
                fonts: RefCell::new(fonts(&write, &own_fonts, palette.typeface)?),
                own_fonts,
                write,
                palette: Cell::new(palette),
            })
        }
    }

    /// Returns whether it is different from the one used until now.
    pub fn use_palette(&self, palette: Palette) -> Result<bool> {
        let old = self.palette.replace(palette);
        if old.typeface != palette.typeface {
            self.fonts
                .replace(fonts(&self.write, &self.own_fonts, palette.typeface)?);
        }
        Ok(old != palette)
    }

    /// Width of one line with the spaces at its end.
    pub fn width_of(&self, text: &str, font: Font) -> Result<f32> {
        let text: Vec<u16> = text.encode_utf16().collect();
        let format = &self.fonts.borrow()[font as usize];
        let mut size = DWRITE_TEXT_METRICS::default();
        unsafe {
            let layout = self.write.CreateTextLayout(&text, format, 10000.0, 100.0)?;
            layout.GetMetrics(&mut size)?;
        }
        Ok(size.widthIncludingTrailingWhitespace)
    }

    /// Size of the text wrapped to this width.
    pub fn measure(&self, text: &str, font: Font, width: f32) -> Result<(f32, f32)> {
        let text: Vec<u16> = text.encode_utf16().collect();
        let format = &self.fonts.borrow()[font as usize];
        let mut size = DWRITE_TEXT_METRICS::default();
        unsafe {
            let layout = self.write.CreateTextLayout(&text, format, width, 1000.0)?;
            layout.GetMetrics(&mut size)?;
        }
        Ok((size.width.ceil(), size.height.ceil()))
    }
}

fn fox(factory: &ID2D1Factory) -> Result<ID2D1PathGeometry> {
    let eyes = EYES.map(|eye| (0..16).map(move |step| on_circle(eye, EYE, step as f32 / 16.0)));
    let shapes = [HEAD, NOSE].map(|shape| shape.iter().copied().map(vector).collect());
    let shapes: Vec<Vec<Vector2>> = shapes
        .into_iter()
        .chain(eyes.map(Iterator::collect))
        .collect();
    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        // Shapes inside another one become holes.
        sink.SetFillMode(D2D1_FILL_MODE_ALTERNATE);
        for shape in shapes {
            sink.BeginFigure(shape[0], D2D1_FIGURE_BEGIN_FILLED);
            shape[1..].iter().for_each(|point| sink.AddLine(*point));
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        }
        sink.Close()?;
        Ok(path)
    }
}

/// One for each of the Font enum, in the same order.
type Fonts = [IDWriteTextFormat; 11];

/// Fonts that are built into the program, so that they need no installation.
fn own_fonts(write: &IDWriteFactory) -> Result<IDWriteFontCollection> {
    const FILES: [&[u8]; 6] = [
        include_bytes!("../assets/fonts/round.ttf"),
        include_bytes!("../assets/fonts/round-bold.ttf"),
        include_bytes!("../assets/fonts/pixel.ttf"),
        include_bytes!("../assets/fonts/console.ttf"),
        include_bytes!("../assets/fonts/dots.ttf"),
        include_bytes!("../assets/fonts/emoji.ttf"),
    ];
    let write: IDWriteFactory5 = write.cast()?;
    unsafe {
        let loader = write.CreateInMemoryFontFileLoader()?;
        write.RegisterFontFileLoader(&loader)?;
        let builder = write.CreateFontSetBuilder()?;
        for file in FILES {
            let (data, size) = (file.as_ptr().cast(), file.len() as u32);
            let font = loader.CreateInMemoryFontFileReference(&write, data, size, None)?;
            builder.AddFontFile(&font)?;
        }
        let set = builder.CreateFontSet()?;
        write.CreateFontCollectionFromFontSet(&set)?.cast()
    }
}

/// Which font draws what the chosen one does not have. Windows gets new smileys
/// only with time; until then those of Unicode 16 and 17 come from our font.
fn fallback(write: &IDWriteFactory, own: &IDWriteFontCollection) -> Result<IDWriteFontFallback> {
    const NEW: [u32; 14] = [
        0x1F6D8, 0x1FA89, 0x1FA8A, 0x1FA8E, 0x1FA8F, 0x1FABE, 0x1FAC6, 0x1FAC8, 0x1FACD, 0x1FADC,
        0x1FADF, 0x1FAE9, 0x1FAEA, 0x1FAEF,
    ];
    let write: IDWriteFactory2 = write.cast()?;
    unsafe {
        let mut missing = Vec::new();
        for letter in NEW {
            if !windows_has(&write, letter)? {
                missing.push(DWRITE_UNICODE_RANGE {
                    first: letter,
                    last: letter,
                });
            }
        }
        let builder = write.CreateFontFallbackBuilder()?;
        if !missing.is_empty() {
            let names = [w!("Lista Emoji").as_ptr()];
            builder.AddMapping(&missing, &names, own, None, None, 1.0)?;
        }
        builder.AddMappings(&write.GetSystemFontFallback()?)?;
        builder.CreateFontFallback()
    }
}

/// Whether the smileys of Windows have this one.
fn windows_has(write: &IDWriteFactory2, letter: u32) -> Result<bool> {
    unsafe {
        let mut fonts = None;
        write.GetSystemFontCollection(&mut fonts, false)?;
        let fonts = fonts.expect("Windows always has fonts");
        let (mut index, mut exists) = (0, BOOL::default());
        fonts.FindFamilyName(w!("Segoe UI Emoji"), &mut index, &mut exists)?;
        if !exists.as_bool() {
            return Ok(false);
        }
        let font = fonts.GetFontFamily(index)?.GetFont(0)?;
        Ok(font.HasCharacter(letter)?.as_bool())
    }
}

fn fonts(write: &IDWriteFactory, own: &IDWriteFontCollection, typeface: Typeface) -> Result<Fonts> {
    const SYSTEM: (&str, &str) = ("Segoe UI Variable Text", "Segoe UI Variable Display");
    // Fonts for small and large text, and how much larger they have to be to
    // look the same size.
    let ((small, large), zoom) = match typeface {
        Typeface::System => (SYSTEM, 1.0),
        Typeface::Round => (("Lista Round", "Lista Round"), 1.0),
        Typeface::Serif => (("Georgia", "Georgia"), 0.97),
        Typeface::Pixel => (("Lista Pixel", "Lista Pixel"), 1.35),
        Typeface::Console => (("Lista Console", "Lista Console"), 1.25),
        Typeface::Dots => ((SYSTEM.0, "Lista Dots"), 1.0),
    };
    let fallback = fallback(write, own)?;
    let one = |family: &str, size: f32, weight| {
        let collection = family.starts_with("Lista").then_some(own);
        let format = font(write, (family, collection), size * zoom, weight)?;
        unsafe {
            format
                .cast::<IDWriteTextFormat1>()?
                .SetFontFallback(&fallback)?
        };
        Ok::<_, Error>(format)
    };
    let symbol = |size| font(write, ("Segoe Fluent Icons", None), size, NORMAL);
    const NORMAL: DWRITE_FONT_WEIGHT = DWRITE_FONT_WEIGHT_NORMAL;
    // Those made of pixels have only one weight.
    let strong = match typeface {
        Typeface::Pixel | Typeface::Console => NORMAL,
        _ => DWRITE_FONT_WEIGHT_SEMI_BOLD,
    };
    let thin = DWRITE_FONT_WEIGHT_SEMI_LIGHT;
    Ok([
        one(small, 11.0, NORMAL)?,
        one(small, 13.0, NORMAL)?,
        one(small, 13.0, strong)?,
        one(large, 20.0, strong)?,
        one(large, 34.0, strong)?,
        symbol(16.0)?,
        wrapped(one(small, 13.0, NORMAL)?)?,
        symbol(11.0)?,
        symbol(30.0)?,
        one(large, 84.0, thin)?,
        middle(wrapped(one(large, 30.0, thin)?)?)?,
    ])
}

fn font(
    write: &IDWriteFactory,
    (family, collection): (&str, Option<&IDWriteFontCollection>),
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
) -> Result<IDWriteTextFormat> {
    unsafe {
        let format = write.CreateTextFormat(
            &HSTRING::from(family),
            collection,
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

fn wrapped(format: IDWriteTextFormat) -> Result<IDWriteTextFormat> {
    unsafe {
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
    }
    Ok(format)
}

fn middle(format: IDWriteTextFormat) -> Result<IDWriteTextFormat> {
    unsafe { format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)? };
    Ok(format)
}

/// What one window shows.
pub struct Surface {
    graphics: Rc<Graphics>,
    hwnd: HWND,
    scale: f32,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    dc: HDC,
    bitmap: HBITMAP,
    size: SIZE,
    /// How a desktop widget differs from everything else.
    pub own: WidgetLook,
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
                scale,
                brush: target.CreateSolidColorBrush(&WHITE, None)?,
                target,
                dc: CreateCompatibleDC(None),
                bitmap: HBITMAP::default(),
                size: SIZE::default(),
                own: WidgetLook::default(),
            })
        }
    }

    pub fn palette(&self) -> Palette {
        let mut palette = self.graphics.palette.get();
        if let Some(hue) = self.own.hue {
            palette.accent = style::accent(hue, palette.light);
        }
        let opacity = self.own.opacity;
        for color in [
            &mut palette.background,
            &mut palette.bottom,
            &mut palette.border,
        ] {
            color.a *= opacity;
        }
        // Nobody knows what is behind it, white with a shadow is always seen.
        if opacity < 0.5 {
            palette.shadow = true;
            palette.text = WHITE;
            palette.shade = 1.0;
            palette.light = false;
            palette.bottom = palette.background;
        }
        palette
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

    /// Everything drawn next is moved right and down by `shift` DIPs.
    pub fn begin(&self, (x, y): (f32, f32)) -> Result<()> {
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
            self.target.SetTransform(&Matrix3x2::translation(x, y));
        }
        Ok(())
    }

    /// Everything until `end_layer` is drawn with this opacity.
    pub fn begin_layer(&self, opacity: f32) {
        let everything = area(-1e6, -1e6, 2e6, 2e6);
        let layer = D2D1_LAYER_PARAMETERS {
            contentBounds: everything,
            maskTransform: Matrix3x2::identity(),
            opacity,
            ..Default::default()
        };
        unsafe { self.target.PushLayer(&layer, None) };
    }

    pub fn end_layer(&self) {
        unsafe { self.target.PopLayer() };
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
        let shape = rounded(area, radius * self.palette().roundness);
        unsafe { self.target.FillRoundedRectangle(&shape, &self.brush) };
    }

    /// Always round, in every style.
    fn circle(&self, middle: (f32, f32), radius: f32, color: Color) {
        self.oval(middle, (radius, radius), color);
    }

    pub fn polygon(&self, points: &[(f32, f32)], color: Color) -> Result<()> {
        let points = points.iter().copied().map(vector);
        let shape = self.shape(points, D2D1_FIGURE_END_CLOSED)?;
        self.set_color(color, 1.0);
        unsafe { self.target.FillGeometry(&shape, &self.brush, None) };
        Ok(())
    }

    /// With round ends.
    pub fn line(&self, points: &[(f32, f32)], width: f32, color: Color) -> Result<()> {
        let points = points.iter().copied().map(vector);
        let line = self.shape(points, D2D1_FIGURE_END_OPEN)?;
        self.set_color(color, 1.0);
        let ends = &self.graphics.round_ends;
        unsafe { self.target.DrawGeometry(&line, &self.brush, width, ends) };
        Ok(())
    }

    /// The face from the logo.
    pub fn face(&self, (x, y): (f32, f32), size: f32, color: Color) -> Result<()> {
        // It is drawn on a square of 24.
        let zoom = size / 24.0;
        let place = Matrix3x2::translation(-12.0, -12.0)
            * Matrix3x2::scale(zoom, zoom)
            * Matrix3x2::translation(x, y);
        self.set_color(color, 1.0);
        unsafe {
            let mut before = Matrix3x2::identity();
            self.target.GetTransform(&mut before);
            self.target.SetTransform(&(place * before));
            self.target
                .FillGeometry(&self.graphics.fox, &self.brush, None);
            self.target.SetTransform(&before);
        }
        Ok(())
    }

    /// Width of one line of text.
    pub fn width_of(&self, text: &str, font: Font) -> Result<f32> {
        self.graphics.width_of(text, font)
    }

    /// Only what is inside the area is drawn.
    pub fn clipped(&self, place: Area, draw: impl FnOnce() -> Result<()>) -> Result<()> {
        unsafe {
            self.target
                .PushAxisAlignedClip(&place, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            let result = draw();
            self.target.PopAxisAlignedClip();
            result
        }
    }

    /// Everything that `draw` makes is scaled from its `size` into the area.
    pub fn inside(
        &self,
        place: Area,
        size: (f32, f32),
        draw: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        let zoom = (width / size.0).min(height / size.1);
        let move_there = Matrix3x2::translation(place.left, place.bottom - size.1 * zoom);
        let place = Matrix3x2::scale(zoom, zoom) * move_there;
        unsafe {
            let mut before = Matrix3x2::identity();
            self.target.GetTransform(&mut before);
            self.target.SetTransform(&(place * before));
            let result = draw();
            self.target.SetTransform(&before);
            result
        }
    }

    /// Everything that `draw` makes is turned around the point by the angle.
    pub fn leaned(
        &self,
        degrees: f32,
        (x, y): (f32, f32),
        draw: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        if degrees == 0.0 {
            return draw();
        }
        let turn = Matrix3x2::rotation_around(degrees, Vector2 { x, y });
        unsafe {
            let mut before = Matrix3x2::identity();
            self.target.GetTransform(&mut before);
            self.target.SetTransform(&(turn * before));
            let result = draw();
            self.target.SetTransform(&before);
            result
        }
    }

    pub fn oval(&self, (x, y): (f32, f32), (width, height): (f32, f32), color: Color) {
        self.set_color(color, 1.0);
        let circle = D2D1_ELLIPSE {
            point: Vector2 { x, y },
            radiusX: width,
            radiusY: height,
        };
        unsafe { self.target.FillEllipse(&circle, &self.brush) };
    }

    /// Slightly lighter or darker than what is under it.
    pub fn shade(&self, area: Area, radius: f32, opacity: f32) {
        let palette = self.palette();
        self.fill(area, radius, palette.text, opacity * palette.shade);
        let shorter = (area.right - area.left).min(area.bottom - area.top);
        if palette.blocky && shorter >= 18.0 && opacity > 0.05 {
            self.raise(area, 1.5, opacity);
        }
    }

    /// Light from the upper left corner on the edges of a block.
    fn raise(&self, place: Area, width: f32, opacity: f32) {
        let Area {
            left,
            top,
            right,
            bottom,
        } = place;
        let edge = |left, top, right, bottom, color, power: f32| {
            let edge = Area {
                left,
                top,
                right,
                bottom,
            };
            self.fill(edge, 0.0, color, power * opacity.min(1.0));
        };
        const BLACK: Color = rgba(0x000000, 1.0);
        edge(left, top, right, top + width, WHITE, 0.30);
        edge(left, top + width, left + width, bottom, WHITE, 0.20);
        edge(left, bottom - width, right, bottom, BLACK, 0.45);
        edge(right - width, top, right, bottom - width, BLACK, 0.35);
    }

    /// Goes from the first colour at the top to the second one at the bottom.
    fn gradient(
        &self,
        colors: [Color; 2],
        (top, bottom): (f32, f32),
    ) -> Result<ID2D1LinearGradientBrush> {
        let [from, to] = colors;
        let stops = [(0.0, from), (1.0, to)];
        let stops = stops.map(|(position, color)| D2D1_GRADIENT_STOP { position, color });
        let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: vector((0.0, top)),
            endPoint: vector((0.0, bottom)),
        };
        unsafe {
            let stops = self.target.CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            self.target.CreateLinearGradientBrush(&ends, None, &stops)
        }
    }

    /// Surface with a thin edge: an island or a panel.
    pub fn glass(&self, place: Area, radius: f32, opacity: f32) -> Result<()> {
        let palette = self.palette();
        let radius = radius * palette.roundness;
        // Clicks go through what cannot be seen at all.
        let seen = |color: Color| Color {
            a: color.a.max(0.01) * opacity,
            ..color
        };
        let shape = rounded(place, radius);
        if palette.background == palette.bottom {
            self.set_color(seen(palette.background), 1.0);
            unsafe { self.target.FillRoundedRectangle(&shape, &self.brush) };
        } else {
            let colors = [palette.background, palette.bottom].map(seen);
            let fill = self.gradient(colors, (place.top, place.bottom))?;
            unsafe { self.target.FillRoundedRectangle(&shape, &fill) };
        }
        let half = palette.border_width / 2.0;
        let edge = Area {
            left: place.left + half,
            top: place.top + half,
            right: place.right - half,
            bottom: place.bottom - half,
        };
        unsafe {
            self.set_color(palette.border, opacity);
            self.target.DrawRoundedRectangle(
                &rounded(edge, radius),
                &self.brush,
                palette.border_width,
                None,
            );
        }
        if palette.blocky {
            let inside = Area {
                left: place.left + 2.0,
                top: place.top + 2.0,
                right: place.right - 2.0,
                bottom: place.bottom - 2.0,
            };
            self.raise(inside, 2.0, opacity * self.own.opacity);
        }
        Ok(())
    }

    pub fn text(
        &self,
        text: &str,
        (font, align): (Font, Align),
        area: Area,
        color: Color,
        opacity: f32,
    ) -> Result<()> {
        if text == FOX {
            let size = if font == Font::BigSymbol { 48.0 } else { 20.0 };
            return self.fox(area, size, opacity);
        }
        let palette = self.palette();
        if palette.blocky && matches!(font, Font::Symbol | Font::SmallSymbol | Font::BigSymbol) {
            return self.pixel_symbol(text, (font, align), area, color, opacity);
        }
        if palette.shadow {
            let below = Area {
                top: area.top + 1.0,
                bottom: area.bottom + 1.0,
                ..area
            };
            let plain = D2D1_DRAW_TEXT_OPTIONS_CLIP;
            let black = rgba(0x000000, 1.0);
            self.write(text, (font, align), below, (black, 0.6), plain)?;
        }
        // Smileys have their own colours, as elsewhere in Windows.
        let colourful = D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        self.write(text, (font, align), area, (color, opacity), colourful)
    }

    fn write(
        &self,
        text: &str,
        (font, align): (Font, Align),
        area: Area,
        (color, opacity): (Color, f32),
        options: D2D1_DRAW_TEXT_OPTIONS,
    ) -> Result<()> {
        self.set_color(color, opacity);
        let text: Vec<u16> = text.encode_utf16().collect();
        let format = &self.graphics.fonts.borrow()[font as usize];
        unsafe {
            format.SetTextAlignment(align.for_text())?;
            self.target.DrawText(
                &text,
                format,
                &area,
                &self.brush,
                options,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        Ok(())
    }

    /// A symbol drawn very small and then enlarged without smoothing.
    fn pixel_symbol(
        &self,
        text: &str,
        (font, align): (Font, Align),
        place: Area,
        color: Color,
        opacity: f32,
    ) -> Result<()> {
        /// Pixels of the picture for one DIP.
        const DENSITY: f32 = 0.75;
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        let size = D2D_SIZE_F { width, height };
        let pixels = D2D_SIZE_U {
            width: (width * DENSITY).round().max(1.0) as u32,
            height: (height * DENSITY).round().max(1.0) as u32,
        };
        let format = &self.graphics.fonts.borrow()[font as usize];
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let small = self.target.CreateCompatibleRenderTarget(
                Some(&size),
                Some(&pixels),
                None,
                D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
            )?;
            format.SetTextAlignment(align.for_text())?;
            self.set_color(color, 1.0);
            small.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_ALIASED);
            small.BeginDraw();
            small.Clear(None);
            small.DrawText(
                &text,
                format,
                &area(0.0, 0.0, width, height),
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            small.EndDraw(None, None)?;
            let mode = D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR;
            self.target
                .DrawBitmap(&small.GetBitmap()?, Some(&place), opacity, mode, None);
        }
        Ok(())
    }

    /// The logo without its name: an orange fox on a dark blue square.
    fn fox(&self, place: Area, size: f32, opacity: f32) -> Result<()> {
        // The square has a side of 48, the fox lies on it a little larger.
        const SIDE: f32 = 48.0;
        const ZOOM: f32 = 1.65;
        let left = (place.left + place.right - size) / 2.0;
        let top = (place.top + place.bottom - size) / 2.0;
        let square = Matrix3x2::scale(size / SIDE, size / SIDE) * Matrix3x2::translation(left, top);
        let fox = Matrix3x2::scale(ZOOM, ZOOM) * Matrix3x2::translation(4.2, 3.9);
        let blue = [0x27435C, 0x13222F].map(|color| rgba(color, opacity));
        let blue = self.gradient(blue, (0.0, SIDE))?;
        unsafe {
            let mut before = Matrix3x2::identity();
            self.target.GetTransform(&mut before);
            self.target.SetTransform(&(square * before));
            let radius = 11.0 * self.palette().roundness;
            let edge = rounded(area(0.0, 0.0, SIDE, SIDE), radius);
            self.target.FillRoundedRectangle(&edge, &blue);
            self.set_color(rgba(0xFF9A55, 1.0), opacity);
            self.target.SetTransform(&(fox * square * before));
            self.target
                .FillGeometry(&self.graphics.fox, &self.brush, None);
            self.target.SetTransform(&before);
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
        let turn = value.clamp(0.0, 1.0) / STEPS as f32;
        let points = (0..=STEPS).map(|step| on_circle(center, radius, turn * step as f32));
        let line = self.shape(points, D2D1_FIGURE_END_OPEN)?;
        unsafe {
            self.set_color(self.palette().text, opacity * 0.18);
            self.target.DrawEllipse(&circle, &self.brush, WIDTH, None);

            self.set_color(self.palette().accent, opacity);
            self.target
                .DrawGeometry(&line, &self.brush, WIDTH, &self.graphics.round_ends);
        }
        Ok(())
    }

    fn shape(
        &self,
        points: impl IntoIterator<Item = Vector2>,
        end: D2D1_FIGURE_END,
    ) -> Result<ID2D1PathGeometry> {
        let mut points = points.into_iter();
        let start = points.next().expect("a shape needs points");
        unsafe {
            let path = self.graphics.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            // Only closed shapes are filled.
            sink.BeginFigure(start, D2D1_FIGURE_BEGIN_FILLED);
            points.for_each(|point| sink.AddLine(point));
            sink.EndFigure(end);
            sink.Close()?;
            Ok(path)
        }
    }

    /// Draws the weather into a square area.
    pub fn sky(&self, sky: Sky, is_day: bool, place: Area) -> Result<()> {
        const SUN: Color = rgba(0xFFB52E, 1.0);
        const MOON: Color = rgba(0xB9C4F0, 1.0);
        const RAIN: Color = rgba(0x4C9BFF, 1.0);
        const SNOW: Color = rgba(0x9CC4F5, 1.0);
        let light = self.palette().light;
        let cloud = rgba(if light { 0xA9B4CC } else { 0xDDE3F0 }, 1.0);
        let size = place.right - place.left;
        // Positions and sizes below are parts of the area.
        let at = |x: f32, y: f32| (place.left + x * size, place.top + y * size);
        let circle = |x: f32, y: f32, radius: f32, color: Color| {
            self.circle(at(x, y), radius * size, color);
        };
        let sun = |x: f32, y: f32, radius: f32| -> Result<()> {
            if is_day {
                circle(x, y, radius, SUN);
                return Ok(());
            }
            // Both edges run between the same two tips, the inner one is flatter.
            let (center, radius) = (at(x, y), radius * size);
            let outer = (0..=32).map(|step| on_circle(center, radius, 0.3 + step as f32 * 0.02));
            let tip = on_circle(center, radius, 0.3);
            let other_tip = on_circle(center, radius, 0.94);
            let middle = ((tip.x + other_tip.x) / 2.0, (tip.y + other_tip.y) / 2.0);
            let distance = (tip.x - other_tip.x).hypot(tip.y - other_tip.y) / 2.0;
            let inner = (0..=32).map(|step| on_circle(middle, distance, 0.87 - step as f32 / 64.0));
            let moon = self.shape(outer.chain(inner), D2D1_FIGURE_END_CLOSED)?;
            self.set_color(MOON, 1.0);
            unsafe { self.target.FillGeometry(&moon, &self.brush, None) };
            Ok(())
        };
        let clouds = |top: f32| {
            circle(0.30, top + 0.22, 0.17, cloud);
            circle(0.52, top + 0.14, 0.23, cloud);
            circle(0.74, top + 0.24, 0.15, cloud);
            let (x, y) = at(0.14, top + 0.20);
            self.fill(
                area(x, y, 0.75 * size, 0.19 * size),
                0.095 * size,
                cloud,
                1.0,
            );
        };
        let drops = |color: Color, length: f32| {
            for (x, y) in [(0.32, 0.74), (0.52, 0.80), (0.72, 0.74)] {
                let (x, y) = at(x, y);
                let width = 0.08 * size;
                let drop = area(x - width / 2.0, y, width, (length * size).max(width));
                self.fill(drop, width / 2.0, color, 1.0);
            }
        };
        match sky {
            Sky::Clear => sun(0.5, 0.5, 0.32)?,
            Sky::Partly => {
                sun(0.62, 0.34, 0.24)?;
                clouds(0.42);
            }
            Sky::Cloudy => clouds(0.32),
            Sky::Fog => {
                clouds(0.14);
                for (left, top) in [(0.12, 0.64), (0.24, 0.78)] {
                    let (x, y) = at(left, top);
                    let line = area(x, y, 0.64 * size, 0.07 * size);
                    self.fill(line, 0.035 * size, cloud, 0.7);
                }
            }
            Sky::Rain => {
                clouds(0.18);
                drops(RAIN, 0.17);
            }
            Sky::Snow => {
                clouds(0.18);
                drops(SNOW, 0.0);
            }
            Sky::Storm => {
                clouds(0.14);
                let corners = [
                    (0.56, 0.50),
                    (0.38, 0.76),
                    (0.50, 0.76),
                    (0.44, 0.97),
                    (0.66, 0.68),
                    (0.53, 0.68),
                ];
                let corners = corners.map(|(x, y)| vector(at(x, y)));
                let bolt = self.shape(corners, D2D1_FIGURE_END_CLOSED)?;
                self.set_color(SUN, 1.0);
                unsafe { self.target.FillGeometry(&bolt, &self.brush, None) };
            }
        }
        Ok(())
    }

    pub fn outline(&self, area: Area, radius: f32, color: Color) {
        self.set_color(color, 1.0);
        let shape = rounded(area, radius * self.palette().roundness);
        unsafe {
            self.target
                .DrawRoundedRectangle(&shape, &self.brush, 1.5, None)
        };
    }

    /// A small panel with a button and some text in the colours of a style.
    pub fn style_sample(&self, palette: &Palette, place: Area) -> Result<()> {
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        let paint = |place: Area, radius: f32, color, opacity| {
            self.set_color(color, opacity);
            let shape = rounded(place, radius * palette.roundness);
            unsafe { self.target.FillRoundedRectangle(&shape, &self.brush) };
        };
        let back = area(place.left + 2.0, place.top + 2.0, width - 4.0, height - 4.0);
        paint(back, 10.0, palette.background, 1.0);
        self.set_color(palette.border, 1.0);
        let shape = rounded(back, 10.0 * palette.roundness);
        let line = palette.border_width.max(1.0);
        unsafe {
            self.target
                .DrawRoundedRectangle(&shape, &self.brush, line, None);
        }
        let (left, top) = (back.left + 10.0, back.top + 10.0);
        let button = area(left, top, 26.0, height - 24.0);
        paint(button, 8.0, palette.accent, 1.0);
        let left = left + 34.0;
        paint(area(left, top + 2.0, 40.0, 5.0), 2.5, palette.text, 0.95);
        paint(area(left, top + 12.0, 28.0, 4.0), 2.0, palette.text, 0.5);
        Ok(())
    }

    /// A smooth hill under a line through the values.
    pub fn wave(&self, place: Area, values: &[f32], color: Color) -> Result<()> {
        const STEPS: usize = 8;
        let last = values.len().saturating_sub(1);
        if last == 0 {
            return Ok(());
        }
        let (width, height) = (place.right - place.left, place.bottom - place.top);
        let line = (0..=last * STEPS).map(|step| {
            let (index, part) = (step / STEPS, (step % STEPS) as f32 / STEPS as f32);
            let (from, to) = (values[index], values[(index + 1).min(last)]);
            let soft = part * part * (3.0 - 2.0 * part);
            let value = (from + (to - from) * soft).max(0.03);
            vector((
                place.left + width * step as f32 / (last * STEPS) as f32,
                place.bottom - height * value,
            ))
        });
        let corners = [(place.right, place.bottom), (place.left, place.bottom)];
        let hill = line.clone().chain(corners.map(vector));
        let hill = self.shape(hill, D2D1_FIGURE_END_CLOSED)?;
        let line = self.shape(line, D2D1_FIGURE_END_OPEN)?;
        unsafe {
            self.set_color(color, 0.35);
            self.target.FillGeometry(&hill, &self.brush, None);
            self.set_color(color, 1.0);
            self.target
                .DrawGeometry(&line, &self.brush, 2.0, &self.graphics.round_ends);
        }
        Ok(())
    }

    /// The whole picture in the middle of the area.
    pub fn whole_picture(&self, picture: &Bitmap, place: Area) {
        unsafe {
            let size = picture.GetSize();
            let (width, height) = (place.right - place.left, place.bottom - place.top);
            let zoom = (width / size.width).min(height / size.height).min(1.0);
            let (shown_width, shown_height) = (size.width * zoom, size.height * zoom);
            let target = area(
                place.left + (width - shown_width) / 2.0,
                place.top + (height - shown_height) / 2.0,
                shown_width,
                shown_height,
            );
            let mode = D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
            self.target
                .DrawBitmap(picture, Some(&target), 1.0, mode, None);
        }
    }

    /// Fills the rounded area with the middle of the picture.
    pub fn photo(&self, picture: &Bitmap, place: Area, radius: f32) -> Result<()> {
        unsafe {
            let size = picture.GetSize();
            let (width, height) = (place.right - place.left, place.bottom - place.top);
            let zoom = (width / size.width).max(height / size.height);
            let left = place.left + (width - size.width * zoom) / 2.0;
            let top = place.top + (height - size.height * zoom) / 2.0;
            let look = D2D1_BRUSH_PROPERTIES {
                opacity: 1.0,
                transform: Matrix3x2 {
                    m11: zoom,
                    m22: zoom,
                    ..Matrix3x2::translation(left, top)
                },
            };
            let brush = self.target.CreateBitmapBrush(picture, None, Some(&look))?;
            let shape = rounded(place, radius * self.palette().roundness);
            self.target.FillRoundedRectangle(&shape, &brush);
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
            // Between pixels the picture would be blurred.
            let snap = |dips: f32| (dips * self.scale).round() / self.scale;
            let area = self::area(
                snap(area.left),
                snap(area.top),
                snap(area.right - area.left),
                snap(area.bottom - area.top),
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

    /// Icon from the shell. Takes over the bitmap.
    pub fn load_icon(&self, icon: HBITMAP) -> Result<Bitmap> {
        unsafe {
            let read = |alpha| {
                let imaging = &self.graphics.imaging;
                imaging.CreateBitmapFromHBITMAP(icon, HPALETTE::default(), alpha)
            };
            let mut source = read(WICBitmapUsePremultipliedAlpha);
            // Windows returns either kind and does not say which one it is.
            if let Ok(bitmap) = &source
                && !is_premultiplied(bitmap)?
            {
                source = read(WICBitmapUseAlpha);
            }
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
        self.load(&self.decode(file)?)
    }

    /// Large pictures are made smaller to save memory.
    pub fn load_thumbnail(&self, file: &[u8]) -> Result<Bitmap> {
        const SIDE: u32 = 640;
        let picture = self.decode(file)?;
        unsafe {
            let (mut width, mut height) = (0, 0);
            picture.GetSize(&mut width, &mut height)?;
            let longer = width.max(height);
            if longer <= SIDE {
                return self.load(&picture);
            }
            let scaler = self.graphics.imaging.CreateBitmapScaler()?;
            scaler.Initialize(
                &picture,
                (width * SIDE / longer).max(1),
                (height * SIDE / longer).max(1),
                WICBitmapInterpolationModeFant,
            )?;
            self.load(&scaler.into())
        }
    }

    fn decode(&self, file: &[u8]) -> Result<IWICBitmapSource> {
        unsafe {
            let stream = SHCreateMemStream(Some(file)).ok_or(Error::from(E_OUTOFMEMORY))?;
            let decoder = self.graphics.imaging.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            Ok(decoder.GetFrame(0)?.into())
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

fn vector((x, y): (f32, f32)) -> Vector2 {
    Vector2 { x, y }
}

/// Goes clockwise from the top; a full `turn` is 1.
fn on_circle(center: (f32, f32), radius: f32, turn: f32) -> Vector2 {
    let angle = turn * std::f32::consts::TAU;
    vector((
        center.0 + radius * angle.sin(),
        center.1 - radius * angle.cos(),
    ))
}

fn rounded(rect: Area, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect,
        radiusX: radius,
        radiusY: radius,
    }
}

/// Colours multiplied by alpha are never brighter than the alpha itself.
fn is_premultiplied(bitmap: &IWICBitmap) -> Result<bool> {
    let (mut width, mut height) = (0, 0);
    unsafe {
        bitmap.GetSize(&mut width, &mut height)?;
        let mut pixels = vec![0; (width * height * 4) as usize];
        bitmap.CopyPixels(std::ptr::null(), width * 4, &mut pixels)?;
        Ok(pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[..3].iter().all(|color| *color <= pixel[3])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_smileys_have_a_font() {
        unsafe {
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).unwrap();
            let own = own_fonts(&write).unwrap();
            fonts(&write, &own, Typeface::System).unwrap();
        }
    }
}
