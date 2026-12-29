//! How the fox looks, drawn from simple shapes.

use super::{Does, HEIGHT, Outfit, WIDTH};
use crate::graphics::{Align, Color, Font, Surface, area, rgba};
use windows::core::Result;

const ORANGE: Color = rgba(0xFF9A55, 1.0);
const DARK_ORANGE: Color = rgba(0xE57E3A, 1.0);
const CREAM: Color = rgba(0xFFF1E0, 1.0);
const BROWN: Color = rgba(0x4A2E22, 1.0);
const RED: Color = rgba(0xD8333B, 1.0);
const WHITE: Color = rgba(0xFFFFFF, 1.0);
/// Seen on light and dark.
const VIOLET: Color = rgba(0xA58BFF, 1.0);
const PINK: Color = rgba(0xFF6F91, 1.0);

pub struct Look {
    pub does: Does,
    pub looks_right: bool,
    /// In seconds.
    pub time: f32,
    /// While music plays: 1 on the beat, then down to 0.
    pub beat: Option<f32>,
    pub outfit: Option<Outfit>,
}

/// Turns the picture around when the fox looks to the left.
struct Pen<'a> {
    surface: &'a Surface,
    turned: bool,
    /// Moves everything up.
    jump: f32,
}

type Point = (f32, f32);

impl Pen<'_> {
    fn at(&self, (x, y): Point) -> Point {
        let x = if self.turned { WIDTH - x } else { x };
        (x, y - self.jump)
    }

    fn oval(&self, middle: Point, size: Point, color: Color) {
        self.surface.oval(self.at(middle), size, color);
    }

    fn shape(&self, points: &[Point], color: Color) -> Result<()> {
        let points: Vec<Point> = points.iter().map(|point| self.at(*point)).collect();
        self.surface.polygon(&points, color)
    }

    fn line(&self, points: &[Point], width: f32, color: Color) -> Result<()> {
        let points: Vec<Point> = points.iter().map(|point| self.at(*point)).collect();
        self.surface.line(&points, width, color)
    }
}

pub fn draw(surface: &Surface, look: &Look) -> Result<()> {
    surface.begin((0.0, 0.0))?;
    paint(surface, look)?;
    surface.end()
}

pub fn paint(surface: &Surface, look: &Look) -> Result<()> {
    let jump = match look.does {
        Does::IsHappy => ((look.time * 9.0).sin() * 7.0).max(0.0),
        _ => 0.0,
    };
    let pen = Pen {
        surface,
        turned: !look.looks_right,
        jump,
    };
    match look.does {
        Does::Sleeps => sleeping(&pen, look),
        Does::Walks(_) | Does::Jumps => standing(&pen, look),
        _ => sitting(&pen, look),
    }
}

/// A smooth tail from its root over the bend to the tip.
fn tail(pen: &Pen, root: Point, bend: Point, tip: Point, width: f32) -> Result<()> {
    const STEPS: usize = 18;
    let mut left = Vec::new();
    let mut right = Vec::new();
    for step in 0..=STEPS {
        let t = step as f32 / STEPS as f32;
        let mix = |a: f32, b: f32, c: f32| {
            (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c
        };
        let slope = |a: f32, b: f32, c: f32| (1.0 - t) * (b - a) + t * (c - b);
        let (x, y) = (mix(root.0, bend.0, tip.0), mix(root.1, bend.1, tip.1));
        let (dx, dy) = (slope(root.0, bend.0, tip.0), slope(root.1, bend.1, tip.1));
        let length = dx.hypot(dy).max(0.01);
        // Thin at the root, thick behind the middle, sharp at the tip.
        let thick = width * (0.25 + 0.75 * (t * 1.25).min(1.0)) * (1.0 - t.powi(5)).sqrt();
        let (dx, dy) = (dx / length * thick, dy / length * thick);
        left.push((x - dy, y + dx));
        right.push((x + dy, y - dx));
    }
    let outline = |from: usize| -> Vec<Point> {
        let back = right[from..].iter().rev();
        left[from..].iter().chain(back).copied().collect()
    };
    pen.shape(&outline(0), ORANGE)?;
    pen.shape(&outline(12), CREAM)
}

fn standing(pen: &Pen, look: &Look) -> Result<()> {
    let ground = HEIGHT;
    let step = look.time * 11.0;
    let sway = (step * 0.5).sin() * 2.0;
    let bob = (step * 2.0).sin().abs() * 0.8;
    tail(pen, (21.0, 42.0), (8.0, 45.0), (3.0, 27.0 + sway), 5.0)?;
    // The legs of one side go against the others.
    for (x, phase, color) in [
        (25.0, 1.6, DARK_ORANGE),
        (43.0, 3.1, DARK_ORANGE),
        (22.0, 0.0, ORANGE),
        (40.0, 4.7, ORANGE),
    ] {
        let (swing, lift) = if look.does == Does::Jumps {
            // Stretched, the front legs to the front.
            (if x > 32.0 { 6.0 } else { -6.0 }, 3.0)
        } else {
            let turn = step + phase;
            (turn.sin() * 3.6, turn.cos().max(0.0) * 2.0)
        };
        let foot = (x + swing, ground - 2.0 - lift);
        pen.line(&[(x, 46.0), foot], 4.2, color)?;
        let ankle = ((x + foot.0 * 2.0) / 3.0, foot.1 - 3.5);
        pen.line(&[ankle, foot], 4.2, BROWN)?;
    }
    pen.oval((32.0, 42.0 - bob), (14.0, 7.6), ORANGE);
    pen.oval((41.0, 45.0 - bob), (5.5, 4.6), CREAM);
    let nod = look.beat.unwrap_or(0.0) * 3.0;
    head(pen, look, (49.0, 32.0 - bob + nod), 25.0, false)
}

fn sitting(pen: &Pen, look: &Look) -> Result<()> {
    let ground = HEIGHT;
    let wag = match look.does {
        Does::IsHappy => (look.time * 16.0).sin() * 5.0,
        Does::Worries => 0.0,
        _ => match look.beat {
            Some(beat) => 5.0 - beat * 8.0,
            None => (look.time * 1.6).sin() * 2.0,
        },
    };
    let root = (25.0, ground - 5.0);
    tail(pen, root, (8.0, ground - 2.0), (6.0 + wag, 36.0), 5.4)?;
    pen.oval((30.0, ground - 8.5), (9.5, 8.5), ORANGE);
    pen.shape(
        &[
            (24.0, 50.0),
            (31.0, 36.0),
            (43.0, 36.0),
            (45.0, ground - 2.0),
            (30.0, ground - 1.0),
        ],
        ORANGE,
    )?;
    pen.oval((40.0, 45.0), (5.0, 7.5), CREAM);
    for (x, color) in [(38.0, DARK_ORANGE), (42.0, ORANGE)] {
        pen.line(&[(x, 48.0), (x, ground - 2.0)], 4.2, color)?;
        pen.line(&[(x, ground - 6.0), (x + 0.8, ground - 2.0)], 4.2, BROWN)?;
    }
    pen.oval((28.0, ground - 2.2), (6.5, 2.2), BROWN);
    let nod = match look.does {
        Does::Worries => 3.0,
        Does::IsHappy => 0.0,
        _ => match look.beat {
            Some(beat) => beat * 5.0 - 1.0,
            None => (look.time * 1.6).sin() * 0.6,
        },
    };
    // Now and then it blinks.
    let blinks = look.time % 4.0 < 0.15;
    let closed = blinks || look.does == Does::IsHappy;
    head(pen, look, (42.0, 28.0 + nod), 26.0, closed)?;
    match look.does {
        Does::IsHappy => {
            for (index, x) in [14.0, 30.0, 58.0].into_iter().enumerate() {
                let rise = (look.time * 14.0 + index as f32 * 6.0) % 18.0;
                heart(pen, (x, 24.0 - rise), 3.2 - rise * 0.08)?;
            }
        }
        // A drop of sweat.
        Does::Worries => {
            let y = 18.0 + (look.time * 6.0) % 8.0;
            let blue = rgba(0x6CB8FF, 1.0);
            pen.oval((57.0, y), (1.8, 2.6), blue);
        }
        _ if look.beat.is_some() => {
            let rise = (look.time * 5.0) % 14.0;
            let sway = (look.time * 3.0).sin() * 2.0;
            note(pen, (61.0 + sway, 20.0 - rise))?;
        }
        _ => {}
    }
    Ok(())
}

fn sleeping(pen: &Pen, look: &Look) -> Result<()> {
    let ground = HEIGHT;
    let breath = (look.time * 1.5).sin() * 0.7;
    pen.oval(
        (32.0, ground - 8.0 - breath / 2.0),
        (17.0, 8.0 + breath / 2.0),
        ORANGE,
    );
    head(pen, look, (45.0, ground - 9.0), 20.0, true)?;
    // The tail lies in front of it like a blanket.
    let root = (17.0, ground - 7.0);
    tail(pen, root, (22.0, ground + 1.0), (43.0, ground - 3.0), 4.2)?;
    for index in 0..2 {
        let rise = (look.time * 4.0 + index as f32 * 9.0) % 18.0;
        let (x, y) = pen.at((56.0 + rise * 0.35, 38.0 - rise));
        let place = area(x - 6.0, y - 8.0, 12.0, 16.0);
        let opacity = 1.0 - rise / 18.0;
        let style = (Font::Strong, Align::Center);
        pen.surface.text("z", style, place, VIOLET, opacity)?;
    }
    Ok(())
}

/// The same face as in the logo.
fn head(pen: &Pen, look: &Look, middle: Point, size: f32, closed: bool) -> Result<()> {
    let (x, y) = middle;
    let at = |dx: f32, dy: f32| (x + dx * size / 24.0, y + dy * size / 24.0);
    let zoom = size / 24.0;
    if matches!(look.outfit, Some(Outfit::Scarf)) {
        pen.line(
            &[at(-6.0, 8.0), at(0.0, 10.5), at(6.0, 8.0)],
            4.0 * zoom,
            RED,
        )?;
        pen.line(&[at(-4.0, 9.0), at(-6.0, 15.0)], 3.4 * zoom, RED)?;
    }
    // Cream behind the holes for the eyes and the nose would be too bright.
    for (dx, dy) in [(-3.7, -0.2), (3.7, -0.2), (0.0, 6.2)] {
        pen.oval(at(dx, dy), (2.4 * zoom, 2.2 * zoom), BROWN);
    }
    pen.surface.face(pen.at(middle), size, ORANGE)?;
    pen.oval(at(-7.0, 1.6), (1.6 * zoom, 1.0 * zoom), rgba(0xFF7F5A, 0.8));
    pen.oval(at(7.0, 1.6), (1.6 * zoom, 1.0 * zoom), rgba(0xFF7F5A, 0.8));
    if closed {
        for side in [-3.7, 3.7] {
            pen.oval(at(side, -0.2), (1.9 * zoom, 1.9 * zoom), ORANGE);
            let lid = [at(side - 1.6, -0.4), at(side, 0.8), at(side + 1.6, -0.4)];
            pen.line(&lid, 1.2 * zoom, BROWN)?;
        }
    } else {
        for side in [-3.7, 3.7] {
            pen.oval(at(side + 0.5, -0.7), (0.5 * zoom, 0.5 * zoom), WHITE);
        }
    }
    match look.outfit {
        Some(Outfit::Santa) => {
            let hat = [
                at(-7.0, -6.0),
                at(-1.0, -15.0),
                at(9.0, -9.5),
                at(6.5, -6.0),
            ];
            pen.shape(&hat, RED)?;
            pen.line(&[at(-7.0, -5.8), at(7.0, -5.8)], 3.2 * zoom, WHITE)?;
            pen.oval(at(9.5, -8.8), (2.2 * zoom, 2.2 * zoom), WHITE);
        }
        Some(Outfit::Party) => {
            let blue = rgba(0x5B7CFA, 1.0);
            pen.shape(&[at(-5.0, -5.5), at(0.0, -17.0), at(5.0, -5.5)], blue)?;
            pen.line(
                &[at(-3.4, -9.0), at(2.4, -11.0)],
                1.4 * zoom,
                rgba(0xFFD34D, 1.0),
            )?;
            pen.oval(at(0.0, -17.0), (1.9 * zoom, 1.9 * zoom), PINK);
        }
        Some(Outfit::Witch) => {
            let black = rgba(0x3A2A57, 1.0);
            pen.shape(&[at(-5.0, -6.0), at(2.0, -18.0), at(5.0, -6.0)], black)?;
            pen.line(&[at(-9.0, -5.6), at(9.0, -5.6)], 2.4 * zoom, black)?;
            pen.line(
                &[at(-4.4, -7.6), at(4.6, -7.6)],
                1.6 * zoom,
                rgba(0xF2913D, 1.0),
            )?;
        }
        Some(Outfit::Glasses) => {
            let black = rgba(0x1E1E26, 1.0);
            for side in [-3.9, 3.9] {
                pen.oval(at(side, -0.2), (3.3 * zoom, 2.7 * zoom), black);
            }
            pen.line(&[at(-8.0, -1.4), at(8.0, -1.4)], 1.3 * zoom, black)?;
        }
        Some(Outfit::Flower) => {
            for turn in 0..5 {
                let angle = turn as f32 * std::f32::consts::TAU / 5.0;
                let petal = at(7.0 + angle.cos() * 2.1, -6.5 + angle.sin() * 2.1);
                pen.oval(petal, (1.7 * zoom, 1.7 * zoom), PINK);
            }
            pen.oval(at(7.0, -6.5), (1.4 * zoom, 1.4 * zoom), rgba(0xFFD34D, 1.0));
        }
        Some(Outfit::Heart) => heart(pen, at(7.5, -6.5), 3.6 * zoom)?,
        Some(Outfit::Scarf) | None => {}
    }
    Ok(())
}

fn heart(pen: &Pen, (x, y): Point, size: f32) -> Result<()> {
    let half = size * 0.5;
    pen.oval((x - half, y), (size * 0.58, size * 0.58), PINK);
    pen.oval((x + half, y), (size * 0.58, size * 0.58), PINK);
    let tip = [
        (x - size * 1.02, y + size * 0.22),
        (x + size * 1.02, y + size * 0.22),
        (x, y + size * 1.3),
    ];
    pen.shape(&tip, PINK)
}

fn note(pen: &Pen, (x, y): Point) -> Result<()> {
    pen.oval((x, y), (2.2, 1.7), VIOLET);
    pen.line(
        &[(x + 1.8, y), (x + 1.8, y - 7.0), (x + 4.4, y - 5.0)],
        1.1,
        VIOLET,
    )
}
