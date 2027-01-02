//! Paints parts of the pointer into a picture in the memory.

use super::material::{Material, Rgb};
use super::relief::{Place, Relief};

type Point = (f32, f32);

/// The shadow lies this far from the pointer, in DIPs, and is this soft.
const SHADOW: Point = (0.5, 1.5);
const SOFT: f32 = 3.2;
const DARK: f32 = 0.40;
/// A thin one right around it, so that it is seen on white as well.
const CLOSE: f32 = 0.9;
const CLOSE_DARK: f32 = 0.46;
/// How much of its own colour the glass keeps when it bends what is behind it.
const TINT: f32 = 0.62;

/// Where a part is: the first two are the ways of its axes in pixels.
#[derive(Clone, Copy)]
pub struct Spot {
    pub right: Point,
    pub down: Point,
    pub middle: Point,
}

impl Spot {
    /// Turns what was drawn upright and makes it larger, then puts it there.
    pub fn new(middle: Point, scale: f32, angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self {
            right: (cos * scale, sin * scale),
            down: (-sin * scale, cos * scale),
            middle,
        }
    }

    /// Where a place of the part is in the picture.
    pub fn place(&self, (x, y): Point) -> Point {
        (
            self.middle.0 + self.right.0 * x + self.down.0 * y,
            self.middle.1 + self.right.1 * x + self.down.1 * y,
        )
    }

    /// Left, top, right and bottom of this area of the part in the picture.
    pub fn covers(&self, [left, top, right, bottom]: [f32; 4]) -> [f32; 4] {
        let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
        let corners = corners.map(|corner| self.place(corner));
        corners.iter().fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |[left, top, right, bottom], (x, y)| {
                [left.min(*x), top.min(*y), right.max(*x), bottom.max(*y)]
            },
        )
    }

    /// The place of the part that is at this place of the picture.
    fn back(&self, at: Point) -> Point {
        let (x, y) = (at.0 - self.middle.0, at.1 - self.middle.1);
        let (right, down) = (self.right, self.down);
        let size = right.0 * down.1 - right.1 * down.0;
        (
            (x * down.1 - y * down.0) / size,
            (y * right.0 - x * right.1) / size,
        )
    }
}

/// How much of each pixel something covers, up to 255.
pub struct Mask {
    pub covers: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

/// A part of the screen without the pointer.
#[derive(Default)]
pub struct Behind {
    pub pixels: Vec<[u8; 4]>,
    pub left: i32,
    pub top: i32,
    pub width: usize,
    /// Another number for every other picture.
    pub version: u64,
}

impl Behind {
    /// The colour at a place of the screen, or at the nearest known one.
    fn at(&self, (x, y): Point) -> Rgb {
        let height = self.pixels.len() / self.width;
        let inside = |at: f32, from: i32, size: usize| {
            (at - 0.5 - from as f32).clamp(0.0, size as f32 - 1.001)
        };
        let x = inside(x, self.left, self.width);
        let y = inside(y, self.top, height);
        let index = y as usize * self.width + x as usize;
        let (x, y) = (x.fract(), y.fract());
        std::array::from_fn(|color| {
            let one = |index: usize| self.pixels[index][2 - color] as f32 / 255.0;
            let line = |index| one(index) * (1.0 - x) + one(index + 1) * x;
            line(index) * (1.0 - y) + line(index + self.width) * y
        })
    }

    /// How light it is there, from 0 to 1. None when it is not known yet.
    pub fn light(&self, [left, top, right, bottom]: [f32; 4]) -> Option<f32> {
        const PLACES: usize = 8;
        if self.pixels.is_empty() {
            return None;
        }
        let part = |index: usize| (index as f32 + 0.5) / PLACES as f32;
        let places = (0..PLACES * PLACES).map(|index| {
            let (x, y) = (part(index % PLACES), part(index / PLACES));
            let at = (left + (right - left) * x, top + (bottom - top) * y);
            let [red, green, blue] = self.at(at);
            red * 0.30 + green * 0.59 + blue * 0.11
        });
        Some(places.sum::<f32>() / (PLACES * PLACES) as f32)
    }
}

/// Pixels are blue, green, red and opacity, which the colours are already
/// multiplied with.
pub struct Canvas<'a> {
    pub pixels: &'a mut [[u8; 4]],
    /// Pixels in one line of the memory, and the size that is used.
    pub stride: usize,
    pub width: usize,
    pub height: usize,
    /// The place of the screen where the picture starts.
    pub corner: Point,
}

impl Canvas<'_> {
    pub fn clear(&mut self) {
        let lines = self.pixels.chunks_mut(self.stride).take(self.height);
        lines.for_each(|line| line[..self.width].fill([0; 4]));
    }

    /// A part with its shadow. `scale` is the number of pixels in one DIP.
    /// Glass bends what is `behind` when it is known.
    pub fn solid(
        &mut self,
        relief: &Relief,
        spot: Spot,
        scale: f32,
        material: Material,
        behind: Option<&Behind>,
    ) {
        let behind = behind.filter(|seen| material == Material::Glass && !seen.pixels.is_empty());
        let under = Spot {
            middle: (
                spot.middle.0 + SHADOW.0 * scale,
                spot.middle.1 + SHADOW.1 * scale,
            ),
            ..spot
        };
        self.each(spot, relief.area, |at| {
            let mut place = relief.at(spot.back(at));
            place.distance -= material.grow();
            let covers = covers(place.distance, scale);
            let dark = relief.at(under.back(at)).distance;
            let dark = (1.0 - (dark / SOFT + 0.5)).clamp(0.0, 1.0);
            let dark = dark * dark * (3.0 - 2.0 * dark) * DARK;
            let close = (1.0 - place.distance / CLOSE).clamp(0.0, 1.0) * CLOSE_DARK;
            let dark = (dark + close * (1.0 - dark)) * (1.0 - covers);
            if covers == 0.0 {
                return ([0.0; 3], dark);
            }
            // The light stays where it is when the pointer turns.
            let (x, y) = place.steep;
            let turned = |way: fn(Point) -> f32| (way(spot.right) * x + way(spot.down) * y) / scale;
            let place = Place {
                steep: (turned(|way| way.0), turned(|way| way.1)),
                ..place
            };
            let (mut color, mut opacity) = material.paint(place);
            if let Some(behind) = behind {
                let (x, y) = Material::bend(place);
                let back = behind.at((at.0 + x * scale, at.1 + y * scale));
                // Light on the glass stays as strong as it was.
                let own = opacity * (TINT + (1.0 - TINT) * opacity * opacity);
                color = std::array::from_fn(|one| back[one] + (color[one] - back[one]) * own);
                opacity = 1.0;
            }
            let opacity = opacity * covers;
            (color.map(|one| one * opacity), opacity + dark)
        });
    }

    /// A part in one colour.
    pub fn flat(&mut self, relief: &Relief, spot: Spot, scale: f32, color: Rgb, opacity: f32) {
        self.each(spot, relief.area, |at| {
            let covers = covers(relief.at(spot.back(at)).distance, scale) * opacity;
            (color.map(|one| one * covers), covers)
        });
    }

    /// Water in the part, whose surface is at `level` in the middle and leans.
    pub fn water(
        &mut self,
        relief: &Relief,
        spot: Spot,
        scale: f32,
        color: Rgb,
        (level, leans): Point,
    ) {
        /// How thick the sides around it are.
        const SIDES: f32 = 1.2;
        self.each(spot, relief.area, |at| {
            let (x, y) = spot.back(at);
            let above = level + leans * x - y;
            let distance = relief.at((x, y)).distance + SIDES;
            let covers = covers(distance.max(above), scale) * 0.92;
            // Lighter at the surface.
            let light = (1.0 + above / 2.5).clamp(0.0, 1.0) * 0.35;
            (
                color.map(|one| (one + (1.0 - one) * light) * covers),
                covers,
            )
        });
    }

    /// A text in one colour around this place. It must fit into the picture.
    pub fn text(&mut self, text: &Mask, middle: Point, color: Rgb) {
        let start = |middle: f32, corner: f32, size: usize| {
            (middle - corner - size as f32 / 2.0).round() as usize
        };
        let left = start(middle.0, self.corner.0, text.width);
        let top = start(middle.1, self.corner.1, text.height);
        for (row, covers) in text.covers.chunks(text.width).enumerate() {
            let start = (top + row) * self.stride + left;
            let pixels = &mut self.pixels[start..start + text.width];
            for (pixel, covers) in pixels.iter_mut().zip(covers) {
                let opacity = *covers as f32 / 255.0;
                lay(pixel, color.map(|one| one * opacity), opacity);
            }
        }
    }

    /// Lays new pixels over the old ones.
    fn each(&mut self, spot: Spot, area: [f32; 4], paint: impl Fn(Point) -> (Rgb, f32)) {
        let [left, top, right, bottom] = spot.covers(area);
        let limit = |at: f32, corner: f32, size: usize| (at - corner).clamp(0.0, size as f32);
        let columns = |at: f32| limit(at, self.corner.0, self.width) as usize;
        let rows = |at: f32| limit(at, self.corner.1, self.height) as usize;
        for y in rows(top)..rows(bottom.ceil()) {
            for x in columns(left)..columns(right.ceil()) {
                let at = (
                    x as f32 + 0.5 + self.corner.0,
                    y as f32 + 0.5 + self.corner.1,
                );
                let (color, opacity) = paint(at);
                lay(&mut self.pixels[y * self.stride + x], color, opacity);
            }
        }
    }
}

/// Lays a colour, already multiplied with its opacity, over the pixel.
fn lay(pixel: &mut [u8; 4], color: Rgb, opacity: f32) {
    if opacity == 0.0 {
        return;
    }
    let rest = 1.0 - opacity;
    let over = |new: f32, old: u8| (new * 255.0 + old as f32 * rest).round() as u8;
    let [blue, green, red, old] = *pixel;
    *pixel = [
        over(color[2], blue),
        over(color[1], green),
        over(color[0], red),
        over(opacity, old),
    ];
}

/// How much of a pixel lies inside.
fn covers(distance: f32, scale: f32) -> f32 {
    (0.5 - distance * scale).clamp(0.0, 1.0)
}
