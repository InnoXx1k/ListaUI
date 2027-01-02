//! Puts the pointer together and shows it in a small transparent window.

use super::badges::Badge;
use super::bitmap::Bitmap;
use super::canvas::{Behind, Canvas, Mask, Spot};
use super::effects::Effects;
use super::label::Writer;
use super::material::{Material, Rgb, hex};
use super::motion::Motion;
use super::relief::Relief;
use super::shapes::{Part, Shape, Sign};
use crate::settings::PointerLook;
use crate::style::Palette;
use std::collections::HashMap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::Result;

type Point = (f32, f32);

/// Shapes are drawn a little larger than the pointer of Windows is.
const SMALLER: f32 = 0.9;
/// The picture gets larger only in these steps.
const SIZE_STEP: usize = 64;
/// Height of a badge and the space beside its text, in DIPs.
const BADGE: f32 = 20.0;
const BESIDE: f32 = 9.5;
/// Turns of the curl in a second.
const TURNS: f32 = 1.05;
/// The dot is seen when the pointer is this many DIPs away from the mouse.
const AWAY: f32 = 3.0;

/// How one part is painted.
#[derive(Clone, Copy)]
pub enum Fill {
    Solid(Material),
    /// In one colour with this opacity.
    Flat(Rgb, f32),
    /// Up to this level, and how much it leans.
    Water(Rgb, Point),
}

/// A part in its place on the screen.
pub struct Item {
    pub part: Part,
    pub spot: Spot,
    /// Pixels in one DIP of the part.
    pub scale: f32,
    pub fill: Fill,
}

/// Everything that one picture depends on besides the motion.
#[derive(Clone, Copy, PartialEq)]
pub struct Picture {
    pub shape: Shape,
    pub look: PointerLook,
    /// Of clay in the own colour.
    pub own: (f32, f32, f32),
    pub palette: Palette,
    pub badge: Option<Badge>,
    /// Pixels in one DIP, with the size that the user chose.
    pub scale: f32,
    /// Seconds, for the curl that turns.
    pub time: f32,
    pub breath: f32,
    /// How much of the time is left, in thousandths.
    pub timer: Option<u32>,
    pub opacity: u8,
    /// A dot shows where the mouse is.
    pub dot: bool,
    /// The screen under it is dark.
    pub dark: bool,
    /// Which picture of the screen behind is used.
    pub behind: u64,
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
            PointerLook::Own => Material::Clay(colored(self.own)),
            PointerLook::Contrast => Material::Contrast { white: self.dark },
        }
    }
}

/// Hue, saturation and lightness from 0 to 1.
fn colored((hue, saturation, lightness): (f32, f32, f32)) -> Rgb {
    let strong = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|shift| {
        let part = (shift + hue * 12.0).rem_euclid(12.0);
        lightness - strong * (part - 3.0).min(9.0 - part).clamp(-1.0, 1.0)
    })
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
            let signs = [Sign::Question, Sign::Plus, Sign::Minus, Sign::Link];
            let parts = bodies.chain(signs.map(Part::Sign)).chain([
                Part::Curl,
                Part::Coin,
                Part::Bead,
                Part::Dot,
                Part::Ring,
                Part::Drop,
            ]);
            self.reliefs = parts.map(|part| (part, Relief::new(part))).collect();
        }
    }

    /// Draws the pointer and puts the window where it belongs.
    pub fn show(
        &mut self,
        hwnd: HWND,
        picture: &Picture,
        motion: &Motion,
        effects: &Effects,
        behind: &Behind,
    ) -> Result<()> {
        let mut items = items(picture, motion, effects);
        let text = match picture.shape.badge().zip(picture.badge) {
            Some((place, badge)) => Some(self.badge(picture, motion, place, badge, &mut items)?),
            None => None,
        };
        let all = items.iter().fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |[left, top, right, bottom], item| {
                let one = item.spot.covers(self.reliefs[&item.part].area);
                [
                    left.min(one[0]),
                    top.min(one[1]),
                    right.max(one[2]),
                    bottom.max(one[3]),
                ]
            },
        );
        let (left, top) = (all[0].floor(), all[1].floor());
        let width = (all[2] - left).ceil() as usize + 1;
        let height = (all[3] - top).ceil() as usize + 1;
        if width > self.bitmap.width || height > self.bitmap.height {
            let larger = |new: usize, old: usize| new.next_multiple_of(SIZE_STEP).max(old);
            self.bitmap = Bitmap::new(
                larger(width, self.bitmap.width),
                larger(height, self.bitmap.height),
            )?;
        }

        let mut canvas = Canvas {
            stride: self.bitmap.width,
            pixels: self.bitmap.pixels(),
            width,
            height,
            corner: (left, top),
        };
        canvas.clear();
        for item in &items {
            let relief = &self.reliefs[&item.part];
            let (spot, scale) = (item.spot, item.scale);
            match item.fill {
                Fill::Solid(material) => {
                    canvas.solid(relief, spot, scale, material, Some(behind));
                }
                Fill::Flat(color, opacity) => canvas.flat(relief, spot, scale, color, opacity),
                Fill::Water(color, surface) => canvas.water(relief, spot, scale, color, surface),
            }
        }
        if let Some((text, middle, color)) = text {
            canvas.text(&text, middle, color);
        }

        if let Ok(folder) = std::env::var("ZK_DUMP") {
            static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if n % 7 == 0 && n < 7 * 400 && !behind.pixels.is_empty() {
                let rows = behind.pixels.len() / behind.width;
                let mut out = format!("P6 {} {} 255\n", behind.width, rows).into_bytes();
                let stride = self.bitmap.width;
                let px = self.bitmap.pixels();
                for (i, b) in behind.pixels.iter().enumerate() {
                    let x = (i % behind.width) as i32 + behind.left - left as i32;
                    let y = (i / behind.width) as i32 + behind.top - top as i32;
                    let p = if x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height { px[y as usize * stride + x as usize] } else { [0; 4] };
                    let a = 255 - p[3] as u32;
                    for k in [2, 1, 0] { out.push((p[k] as u32 + b[k] as u32 * a / 255).min(255) as u8); }
                }
                let _ = std::fs::write(format!("{folder}/f{:04}.ppm", n / 7), out);
            }
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: picture.opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        let place = POINT {
            x: left as i32,
            y: top as i32,
        };
        let size = SIZE {
            cx: width as i32,
            cy: height as i32,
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

    /// Adds the badge and returns its text with the place and colour.
    fn badge(
        &mut self,
        picture: &Picture,
        motion: &Motion,
        place: Point,
        badge: Badge,
        items: &mut Vec<Item>,
    ) -> Result<(Mask, Point, Rgb)> {
        // The same size whatever the pointer does.
        let scale = picture.scale;
        let text = self.writer.write(&badge.name(), scale)?;
        let width = text.width as f32 / scale + 2.0 * BESIDE;
        let pill = Part::Pill((width * 10.0) as i32, (BADGE * 10.0) as i32);
        let near = self.reliefs.entry(pill);
        near.or_insert_with(|| Relief::new(pill));
        let (x, y) = motion.at;
        let at = (x + (place.0 + width / 2.0) * scale, y + place.1 * scale);
        let material = picture.material().badge();
        items.push(Item {
            part: pill,
            spot: Spot::new(at, scale, 0.0),
            scale,
            fill: Fill::Solid(material),
        });
        Ok((text, at, material.mark()))
    }
}

/// The place that the pointer itself takes on the screen.
pub fn area(shape: Shape, motion: &Motion, scale: f32) -> [f32; 4] {
    let area = match shape {
        Shape::Arrow | Shape::Busy | Shape::Help | Shape::Copy | Shape::Link => {
            [0.0, 0.0, 20.0, 24.0]
        }
        Shape::Hand | Shape::Up => [-5.0, 0.0, 12.0, 24.0],
        _ => [-10.0, -10.0, 10.0, 10.0],
    };
    let scale = scale * SMALLER * motion.size();
    Spot::new(motion.at, scale, 0.0).covers(area)
}

/// All parts of the picture but the badge, from the lowest one.
fn items(picture: &Picture, motion: &Motion, effects: &Effects) -> Vec<Item> {
    let material = picture.material();
    let shape = picture.shape;
    let small = picture.scale * SMALLER;
    let scale = small * motion.size() * picture.breath;
    let spot = motion.spot(shape, motion.at, scale);
    let solid = |part, spot, scale| Item {
        part,
        spot,
        scale,
        fill: Fill::Solid(material),
    };

    let mut items = effects.under(material, small);
    if shape != Shape::Wait {
        items.push(solid(Part::Body(shape), spot, scale));
    }
    if let Some(place) = shape.coin() {
        let spot = Spot {
            middle: spot.place(place),
            ..spot
        };
        items.push(solid(Part::Coin, spot, scale));
    }
    if let Some((sign, place)) = shape.sign() {
        items.push(Item {
            part: Part::Sign(sign),
            spot: Spot {
                middle: spot.place(place),
                ..spot
            },
            scale,
            fill: Fill::Flat(material.mark(), 1.0),
        });
    }
    if let Some((place, size)) = shape.curl() {
        let angle = (picture.time * TURNS).fract() * std::f32::consts::TAU;
        let scale = scale * size;
        let spot = Spot::new(spot.place(place), scale, angle);
        items.push(solid(Part::Curl, spot, scale));
    }
    items.append(&mut effects.bead(material, shape, motion.at, small));
    if let Some(left) = picture.timer {
        items.extend(drop_of_time(left, shape, motion, small, material));
    }
    if picture.dot && motion.away() > AWAY * picture.scale {
        for (size, color) in [(2.9, hex(0x15181D)), (2.0, hex(0xFFFFFF))] {
            let scale = small * size;
            items.push(Item {
                part: Part::Dot,
                spot: Spot::new(motion.mouse, scale, 0.0),
                scale,
                fill: Fill::Flat(color, 1.0),
            });
        }
    }
    items
}

/// The drop that slowly empties while the time runs.
fn drop_of_time(
    left: u32,
    shape: Shape,
    motion: &Motion,
    scale: f32,
    material: Material,
) -> [Item; 2] {
    const TOP: f32 = -7.0;
    const BOTTOM: f32 = 8.2;
    let (x, y) = shape.beside();
    let at = (
        motion.at.0 + (x + 8.0) * scale,
        motion.at.1 + (y - 6.0) * scale,
    );
    let level = BOTTOM + (TOP - BOTTOM) * left as f32 / 1000.0;
    let (leans, _) = motion.flow();
    let spot = Spot::new(at, scale, 0.0);
    let item = |fill| Item {
        part: Part::Drop,
        spot,
        scale,
        fill,
    };
    [
        item(Fill::Solid(material.badge())),
        item(Fill::Water(material.water(), (level, leans * 0.5))),
    ]
}
