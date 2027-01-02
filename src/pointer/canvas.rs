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
const CLOSE_DARK: f32 = 0.34;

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
}

/// How much of each pixel something covers, up to 255.
pub struct Mask {
    pub covers: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

/// Pixels are blue, green, red and opacity, which the colours are already
/// multiplied with.
pub struct Canvas<'a> {
    pub pixels: &'a mut [[u8; 4]],
    pub side: usize,
}

impl Canvas<'_> {
    pub fn clear(&mut self) {
        self.pixels.fill([0; 4]);
    }

    /// A part with its shadow. `scale` is the number of pixels in one DIP.
    pub fn solid(&mut self, relief: &Relief, spot: Spot, scale: f32, material: Material) {
        let under = Spot {
            middle: (
                spot.middle.0 + SHADOW.0 * scale,
                spot.middle.1 + SHADOW.1 * scale,
            ),
            ..spot
        };
        self.each(spot, relief.reach, |at, back| {
            let mut place = relief.at(back(at, spot));
            place.distance -= material.grow();
            let covers = covers(place.distance, scale);
            let dark = relief.at(back(at, under)).distance;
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
            let (color, opacity) = material.paint(place);
            let opacity = opacity * covers;
            (color.map(|one| one * opacity), opacity + dark)
        });
    }

    /// A part in one colour.
    pub fn flat(&mut self, relief: &Relief, spot: Spot, scale: f32, color: Rgb) {
        self.each(spot, relief.reach, |at, back| {
            let covers = covers(relief.at(back(at, spot)).distance, scale);
            (color.map(|one| one * covers), covers)
        });
    }

    /// A text in one colour around this place. It must fit into the picture.
    pub fn text(&mut self, text: &Mask, middle: Point, color: Rgb) {
        let corner = |middle: f32, size: usize| (middle - size as f32 / 2.0).round() as usize;
        let left = corner(middle.0, text.width);
        let top = corner(middle.1, text.height);
        for (row, covers) in text.covers.chunks(text.width).enumerate() {
            let start = (top + row) * self.side + left;
            let pixels = &mut self.pixels[start..start + text.width];
            for (pixel, covers) in pixels.iter_mut().zip(covers) {
                let opacity = *covers as f32 / 255.0;
                lay(pixel, color.map(|one| one * opacity), opacity);
            }
        }
    }

    /// Lays new pixels over the old ones.
    fn each(
        &mut self,
        spot: Spot,
        reach: f32,
        paint: impl Fn(Point, fn(Point, Spot) -> Point) -> (Rgb, f32),
    ) {
        let far = |way: fn(Point) -> f32| reach * (way(spot.right).abs() + way(spot.down).abs());
        let from_to = |middle: f32, far: f32| {
            let limit = |at: f32| at.clamp(0.0, self.side as f32) as usize;
            limit(middle - far)..limit(middle + far)
        };
        let columns = from_to(spot.middle.0, far(|way| way.0));
        for y in from_to(spot.middle.1, far(|way| way.1)) {
            for x in columns.clone() {
                let (color, opacity) = paint((x as f32 + 0.5, y as f32 + 0.5), back);
                lay(&mut self.pixels[y * self.side + x], color, opacity);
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

/// The place of the part that is at this place of the picture.
fn back(at: Point, spot: Spot) -> Point {
    let (x, y) = (at.0 - spot.middle.0, at.1 - spot.middle.1);
    let (right, down) = (spot.right, spot.down);
    let size = right.0 * down.1 - right.1 * down.0;
    (
        (x * down.1 - y * down.0) / size,
        (y * right.0 - x * right.1) / size,
    )
}
