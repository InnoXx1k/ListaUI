//! Puts the pointer together and shows it in a small transparent window.

use super::bitmap::Bitmap;
use super::canvas::{Canvas, Spot};
use super::label::Writer;
use super::material::{Material, hex};
use super::motion::Motion;
use super::relief::Relief;
use super::shapes::{Part, Shape};
use crate::lang::t;
use crate::settings::PointerLook;
use crate::style::Palette;
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::Result;

/// Shapes are drawn a little larger than the pointer of Windows is.
const SMALLER: f32 = 0.9;
/// The farthest thing from the place that the pointer points with, in DIPs.
const REACH: f32 = 42.0;
/// The same with a badge.
const REACH_WITH_BADGE: f32 = 112.0;
/// The window changes its size only in these steps.
const SIZE_STEP: usize = 32;
/// Height of a badge and the space beside its text, in DIPs.
const BADGE: f32 = 20.0;
const BESIDE: f32 = 9.5;
/// Turns of the curl in a second.
const TURNS: f32 = 1.05;

#[derive(Clone, Copy, PartialEq)]
pub enum Badge {
    CapsLock,
    Muted,
}

impl Badge {
    fn name(self) -> &'static str {
        match self {
            Badge::CapsLock => "Caps Lock",
            Badge::Muted => t("Ztlumeno"),
        }
    }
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
    /// Seconds, for the curl that turns.
    pub time: f32,
}

impl Picture {
    fn material(&self) -> Material {
        match self.look {
            PointerLook::Glass => Material::Glass,
            PointerLook::Metal => Material::Metal,
            PointerLook::Ink => Material::Ink,
            PointerLook::Clay => Material::Clay(hex(0xFF8A6C)),
            PointerLook::Style => {
                let accent = self.palette.accent;
                Material::Clay([accent.r, accent.g, accent.b])
            }
        }
    }
}

pub struct Drawing {
    writer: Writer,
    reliefs: HashMap<Part, Relief>,
    bitmap: Bitmap,
}

impl Drawing {
    pub fn new() -> Result<Self> {
        Ok(Self {
            writer: Writer::new()?,
            reliefs: HashMap::new(),
            bitmap: Bitmap::new(SIZE_STEP, SIZE_STEP)?,
        })
    }

    /// Counts all shapes ahead, a new one would otherwise stop the motion.
    pub fn prepare(&mut self) {
        if self.reliefs.is_empty() {
            let bodies = Shape::ALL.into_iter().map(Part::Body);
            let parts = bodies.chain([Part::Curl, Part::Question]);
            self.reliefs = parts.map(|part| (part, Relief::new(part))).collect();
        }
    }

    /// Draws the pointer and puts the window where it belongs.
    pub fn show(&mut self, hwnd: HWND, picture: &Picture, motion: &Motion) -> Result<()> {
        let scale = picture.scale * SMALLER * motion.size();
        let badge = picture.shape.badge().zip(picture.badge);
        let reach = if badge.is_some() {
            REACH_WITH_BADGE
        } else {
            REACH
        };
        let side = ((2.0 * reach * scale) as usize / SIZE_STEP + 1) * SIZE_STEP;
        if side != self.bitmap.width {
            self.bitmap = Bitmap::new(side, side)?;
        }
        let half = (side / 2) as i32;
        let corner = |at: f32| at.floor() as i32 - half;
        let part = |at: f32| half as f32 + at - at.floor();
        let (x, y) = motion.at;
        let middle = (part(x), part(y));

        let badge = match badge {
            Some((place, badge)) => {
                // The same size whatever the pointer does.
                let scale = picture.scale;
                let text = self.writer.write(badge.name(), scale)?;
                let width = text.width as f32 / scale + 2.0 * BESIDE;
                let pill = Part::Pill((width * 10.0) as i32, (BADGE * 10.0) as i32);
                let near = self.reliefs.entry(pill);
                near.or_insert_with(|| Relief::new(pill));
                let at = (
                    middle.0 + (place.0 + width / 2.0) * scale,
                    middle.1 + place.1 * scale,
                );
                Some((pill, Spot::new(at, scale, 0.0), scale, text))
            }
            None => None,
        };
        let mut canvas = Canvas {
            pixels: self.bitmap.pixels(),
            side,
        };
        canvas.clear();
        draw(&mut canvas, &self.reliefs, picture, motion, middle, scale);
        if let Some((pill, spot, scale, text)) = badge {
            let material = picture.material().badge();
            canvas.solid(&self.reliefs[&pill], spot, scale, material);
            canvas.text(&text, spot.middle, material.mark());
        }

        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        let place = POINT {
            x: corner(x),
            y: corner(y),
        };
        let size = SIZE {
            cx: side as i32,
            cy: side as i32,
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                None,
                Some(&place),
                Some(&size),
                Some(self.bitmap.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }
}

/// The shape itself and what belongs to it.
fn draw(
    canvas: &mut Canvas,
    reliefs: &HashMap<Part, Relief>,
    picture: &Picture,
    motion: &Motion,
    middle: (f32, f32),
    scale: f32,
) {
    let material = picture.material();
    let shape = picture.shape;
    let spot = motion.spot(shape, middle, scale);
    if shape != Shape::Wait {
        canvas.solid(&reliefs[&Part::Body(shape)], spot, scale, material);
    }
    if shape == Shape::Help {
        let mark = material.mark();
        canvas.flat(&reliefs[&Part::Question], spot, scale, mark);
    }
    if let Some((place, size)) = shape.curl() {
        let angle = (picture.time * TURNS).fract() * std::f32::consts::TAU;
        let scale = scale * size;
        let spot = Spot::new(spot.place(place), scale, angle);
        canvas.solid(&reliefs[&Part::Curl], spot, scale, material);
    }
}
