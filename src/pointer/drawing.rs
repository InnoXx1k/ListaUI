//! Draws the pointer into a small transparent window.

use super::motion::Motion;
use super::shapes::{Outline, Shape, round, vector};
use crate::graphics::{Color, WHITE, rgba};
use crate::settings::PointerLook;
use crate::style::Palette;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ffi::c_void;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::{Interface, Result};
use windows_numerics::Matrix3x2;

/// The farthest thing from the place that the pointer points with, in DIPs.
const REACH: f32 = 42.0;
/// The window changes its size only in these steps.
const SIZE_STEP: i32 = 32;

/// How the chosen look is painted.
#[derive(Clone, Copy, PartialEq)]
struct Paint {
    /// Where the light falls, in the middle and in the shade.
    body: [Color; 3],
    rim: Color,
    rim_width: f32,
    /// Reflection along the upper edge.
    shine: Color,
    opacity: f32,
}

impl Paint {
    fn new(look: PointerLook, palette: &Palette) -> Self {
        let solid = |color: Color| Color { a: 1.0, ..color };
        let plain = Paint {
            body: [WHITE; 3],
            rim: WHITE,
            rim_width: 1.3,
            shine: rgba(0xFFFFFF, 0.0),
            opacity: 1.0,
        };
        match look {
            PointerLook::Style => Paint {
                body: [0.18, 0.0, -0.12].map(|light| shaded(palette.accent, light)),
                rim: solid(palette.background),
                rim_width: 1.5,
                ..plain
            },
            PointerLook::Glass => Paint {
                body: [0xFFFFFF, 0xBFD9F5, 0x86B4EA].map(|color| rgba(color, 1.0)),
                rim: rgba(0x1D3350, 1.0),
                rim_width: 0.9,
                shine: rgba(0xFFFFFF, 1.0),
                opacity: 0.88,
            },
            PointerLook::Metal => Paint {
                body: [0xFDFDFE, 0x8D939E, 0xE4E7EC].map(|color| rgba(color, 1.0)),
                rim: rgba(0x2A2D33, 1.0),
                shine: rgba(0xFFFFFF, 0.9),
                ..plain
            },
            PointerLook::Ink => Paint {
                body: [0x33343B, 0x111114, 0x000000].map(|color| rgba(color, 1.0)),
                ..plain
            },
            PointerLook::Clay => Paint {
                body: [0.30, 0.10, -0.10].map(|light| shaded(palette.accent, light)),
                rim: shaded(palette.accent, -0.55),
                rim_width: 1.1,
                shine: rgba(0xFFFFFF, 0.55),
                ..plain
            },
            PointerLook::Fox => Paint {
                body: [0xFF9A3D, 0xF0761F, 0xD95F12].map(|color| rgba(color, 1.0)),
                rim: rgba(0x4A220C, 1.0),
                ..plain
            },
        }
    }
}

/// Goes towards white, or towards black below zero.
fn shaded(color: Color, light: f32) -> Color {
    let goal = if light > 0.0 { 1.0 } else { 0.0 };
    let part = |part: f32| part + (goal - part) * light.abs();
    Color {
        r: part(color.r),
        g: part(color.g),
        b: part(color.b),
        a: 1.0,
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Badge {
    CapsLock,
    Muted,
}

/// Everything that one picture depends on besides the motion.
#[derive(Clone, Copy, PartialEq)]
pub struct Picture {
    pub shape: Shape,
    pub look: PointerLook,
    pub palette: Palette,
    pub badge: Option<Badge>,
    /// Pixels in one DIP, with the size that the user chose.
    pub scale: f32,
    /// Seconds, for the ring that turns.
    pub time: f32,
}

pub struct Drawing {
    factory: ID2D1Factory,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    lines: ID2D1StrokeStyle,
    outlines: HashMap<Shape, Vec<Outline>>,
    dc: HDC,
    bitmap: HBITMAP,
    /// Width and height of the picture in pixels.
    size: i32,
}

impl Drawing {
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            // The software renderer never loses its device and the picture is small.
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
            Ok(Self {
                lines: round(&factory)?,
                brush: target.CreateSolidColorBrush(&WHITE, None)?,
                factory,
                target,
                outlines: HashMap::new(),
                dc: CreateCompatibleDC(None),
                bitmap: HBITMAP::default(),
                size: 0,
            })
        }
    }

    /// Draws the pointer and puts the window where it belongs.
    pub fn show(&mut self, hwnd: HWND, picture: &Picture, motion: &Motion) -> Result<()> {
        let scale = picture.scale * motion.size();
        let size = (2.0 * REACH * scale).ceil() as i32;
        self.resize((size / SIZE_STEP + 1) * SIZE_STEP)?;
        let half = self.size / 2;
        let corner = |at: f32| at.floor() as i32 - half;
        let part = |at: f32| half as f32 + at - at.floor();
        let (x, y) = motion.at;
        let place = motion.bent(picture.shape.body())
            * Matrix3x2::scale(scale, scale)
            * Matrix3x2::translation(part(x), part(y));
        self.draw(picture, place)?;
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                None,
                Some(&POINT {
                    x: corner(x),
                    y: corner(y),
                }),
                Some(&SIZE {
                    cx: self.size,
                    cy: self.size,
                }),
                Some(self.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }

    fn resize(&mut self, size: i32) -> Result<()> {
        if size == self.size {
            return Ok(());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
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
        }
        self.size = size;
        Ok(())
    }

    fn draw(&mut self, picture: &Picture, place: Matrix3x2) -> Result<()> {
        if let Entry::Vacant(free) = self.outlines.entry(picture.shape) {
            free.insert(picture.shape.outlines(&self.factory)?);
        }
        let all = RECT {
            right: self.size,
            bottom: self.size,
            ..Default::default()
        };
        unsafe {
            self.target.BindDC(self.dc, &all)?;
            self.target.BeginDraw();
            self.target.Clear(None);
            self.target.SetTransform(&place);
        }
        self.draw_shape(picture, place)?;
        unsafe { self.target.EndDraw(None, None) }
    }

    fn draw_shape(&self, picture: &Picture, place: Matrix3x2) -> Result<()> {
        let paint = Paint::new(picture.look, &picture.palette);
        let shape = picture.shape;
        let outlines = &self.outlines[&shape];
        // Soft, because it gets darker towards the pointer.
        let lower = Matrix3x2::translation(0.3, 1.2) * place;
        for (opacity, grow) in [(0.08, 1.5), (0.14, 0.3)] {
            self.faded(opacity, || unsafe {
                self.target.SetTransform(&lower);
                let black = self.colored(rgba(0x000000, 1.0));
                self.paint(outlines, &black, paint.rim_width + grow);
                self.target.SetTransform(&place);
            });
        }
        let body = self.gradient(&paint, shape)?;
        self.faded(paint.opacity, || {
            self.paint(outlines, &self.colored(paint.rim), paint.rim_width);
            self.paint(outlines, &body, 0.0);
        });
        if matches!(shape, Shape::Arrow | Shape::Busy | Shape::Help) {
            if picture.look == PointerLook::Fox {
                self.face();
            }
            self.line(&[(3.6, 2.4), (13.6, 6.5)], 1.1, paint.shine);
        }
        if let Some(middle) = shape.ring() {
            self.ring(middle, picture.time, &paint);
        }
        if let Some((middle, badge)) = shape.badge().zip(picture.badge) {
            self.badge(middle, badge, &paint);
        }
        Ok(())
    }

    /// All parts in one colour; `grow` makes them larger on all sides.
    fn paint(&self, outlines: &[Outline], brush: &ID2D1Brush, grow: f32) {
        for Outline { path, width } in outlines {
            unsafe {
                let width = width.unwrap_or_else(|| {
                    self.target.FillGeometry(path, brush, None);
                    0.0
                });
                let width = width + 2.0 * grow;
                if width > 0.0 {
                    self.target.DrawGeometry(path, brush, width, &self.lines);
                }
            }
        }
    }

    /// What lies over each other inside does not get darker.
    fn faded(&self, opacity: f32, draw: impl FnOnce()) {
        let far = 1e6;
        let layer = D2D1_LAYER_PARAMETERS {
            contentBounds: D2D_RECT_F {
                left: -far,
                top: -far,
                right: far,
                bottom: far,
            },
            maskTransform: Matrix3x2::identity(),
            opacity,
            ..Default::default()
        };
        unsafe { self.target.PushLayer(&layer, None) };
        draw();
        unsafe { self.target.PopLayer() };
    }

    fn colored(&self, color: Color) -> ID2D1Brush {
        unsafe { self.brush.SetColor(&color) };
        self.brush.cast().expect("every brush is a brush")
    }

    fn gradient(&self, paint: &Paint, shape: Shape) -> Result<ID2D1Brush> {
        let (from, to) = shape.light();
        let mut stops = [D2D1_GRADIENT_STOP::default(); 3];
        for (index, stop) in stops.iter_mut().enumerate() {
            stop.position = index as f32 / 2.0;
            stop.color = paint.body[index];
        }
        let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: vector(from),
            endPoint: vector(to),
        };
        unsafe {
            let stops = self.target.CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            self.target
                .CreateLinearGradientBrush(&line, None, &stops)?
                .cast()
        }
    }

    fn dot(&self, (x, y): (f32, f32), radius: f32, color: Color) {
        let circle = D2D1_ELLIPSE {
            point: vector((x, y)),
            radiusX: radius,
            radiusY: radius,
        };
        let brush = self.colored(color);
        unsafe { self.target.FillEllipse(&circle, &brush) };
    }

    fn line(&self, points: &[(f32, f32)], width: f32, color: Color) {
        let brush = self.colored(color);
        for ends in points.windows(2) {
            let (from, to) = (vector(ends[0]), vector(ends[1]));
            unsafe { self.target.DrawLine(from, to, &brush, width, &self.lines) };
        }
    }

    /// The arrow is the head of the fox: its nose points and its ears are
    /// at the other end.
    fn face(&self) {
        let dark = rgba(0x2B1408, 1.0);
        let cream = rgba(0xFFF3E2, 1.0);
        self.line(&[(2.6, 2.6), (5.0, 5.0)], 3.4, cream);
        self.dot((1.5, 1.5), 1.35, dark);
        for side in [|x, y| (x, y), |x, y| (y, x)] {
            self.line(&[side(12.4, 5.9), side(14.6, 6.6)], 1.3, cream);
            self.dot(side(9.4, 6.1), 1.0, dark);
        }
    }

    /// Dots that light up one after another.
    fn ring(&self, (x, y): (f32, f32), time: f32, paint: &Paint) {
        const DOTS: usize = 8;
        const TURNS: f32 = 1.1;
        let radius = if (x, y) == (0.0, 0.0) { 8.0 } else { 5.4 };
        let dot = radius * 0.21;
        let places = (0..DOTS).map(|index| {
            let turn = index as f32 / DOTS as f32;
            let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
            (turn, (x + radius * cos, y + radius * sin))
        });
        for (_, place) in places.clone() {
            self.dot(place, dot + 1.1, paint.rim);
        }
        for (turn, place) in places {
            let a = 1.0 - (time * TURNS - turn).rem_euclid(1.0) * 0.85;
            self.dot(place, dot, Color { a, ..paint.body[1] });
        }
    }

    fn badge(&self, (x, y): (f32, f32), badge: Badge, paint: &Paint) {
        let (rim, color) = (paint.rim, paint.body[1]);
        self.dot((x, y), 7.2, rim);
        self.dot((x, y), 6.2, color);
        let at = |points: &[(f32, f32)]| -> Vec<(f32, f32)> {
            points
                .iter()
                .map(|(to_x, to_y)| (x + to_x, y + to_y))
                .collect()
        };
        match badge {
            Badge::CapsLock => {
                self.line(&at(&[(-2.6, -0.2), (0.0, -3.0), (2.6, -0.2)]), 1.3, rim);
                self.line(&at(&[(0.0, -2.6), (0.0, 1.0)]), 1.3, rim);
                self.line(&at(&[(-2.0, 3.0), (2.0, 3.0)]), 1.3, rim);
            }
            Badge::Muted => {
                self.line(&at(&[(0.0, -2.2), (0.0, 0.2)]), 2.6, rim);
                self.line(&at(&[(0.0, 2.4), (0.0, 3.8)]), 1.1, rim);
                let bow = [(-2.8, 0.2), (-1.6, 2.2), (0.0, 2.7), (1.6, 2.2), (2.8, 0.2)];
                self.line(&at(&bow), 1.0, rim);
                self.line(&at(&[(-3.6, -3.6), (3.6, 3.6)]), 2.4, color);
                self.line(&at(&[(-3.6, -3.6), (3.6, 3.6)]), 1.2, rim);
            }
        }
    }
}

impl Drop for Drawing {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}
