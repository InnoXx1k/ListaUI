//! Small things around the pointer: the bead that rolls with the wheel, drops
//! that fall off it and the ring after a click.

use super::canvas::Spot;
use super::drawing::{Fill, Item};
use super::material::Material;
use super::motion::{Input, Motion, Swing};
use super::shapes::{Part, Shape};
use crate::settings::Glide;

type Point = (f32, f32);

/// Seconds that the bead stays after the last turn of the wheel.
const BEAD: f32 = 0.55;
/// The same for a ring and a drop.
const RING: f32 = 0.38;
const DROP: f32 = 0.75;
/// A drop falls off after this way, in DIPs, when the pointer is fast enough.
const BETWEEN: f32 = 52.0;
const FAST: f32 = 0.28;
/// How the drops get faster, in DIPs per second in a second.
const GRAVITY: f32 = 900.0;

struct Drop {
    at: Point,
    speed: Point,
    size: f32,
    age: f32,
}

pub struct Effects {
    bead: Swing,
    bead_for: f32,
    /// How far the bead has turned, in radians, and where it should be.
    turned: Swing,
    turn: f32,
    drops: Vec<Drop>,
    way: f32,
    /// Where the click was and how long ago.
    ring: Option<(Point, f32)>,
    pressed: bool,
}

/// Which of them the user wants.
#[derive(Clone, Copy, PartialEq)]
pub struct Wanted {
    pub drops: bool,
    pub clicks: bool,
}

impl Effects {
    pub fn new() -> Self {
        Self {
            bead: Swing::new(0.0, 22.0, 0.6),
            bead_for: 0.0,
            turned: Swing::new(0.0, 16.0, 0.8),
            turn: 0.0,
            drops: Vec::new(),
            way: 0.0,
            ring: None,
            pressed: false,
        }
    }

    /// One frame. Returns whether anything still moves. `moved` is in DIPs.
    pub fn step(
        &mut self,
        wanted: Wanted,
        input: &Input,
        motion: &Motion,
        moved: Point,
        seconds: f32,
    ) -> bool {
        if input.glide == Glide::None {
            *self = Self::new();
            return false;
        }
        if input.wheel != 0.0 {
            self.bead_for = BEAD;
            self.turn -= input.wheel * 1.4;
        }
        self.bead_for = (self.bead_for - seconds).max(0.0);
        let bead = if self.bead_for > 0.0 { 1.0 } else { 0.0 };
        self.bead.step(bead, seconds);
        self.turned.step(self.turn, seconds);

        if input.pressed && !self.pressed && wanted.clicks {
            self.ring = Some((input.mouse, 0.0));
        }
        self.pressed = input.pressed;
        self.ring = self.ring.map(|(at, age)| (at, age + seconds));
        self.ring = self.ring.filter(|(_, age)| *age < RING);

        for drop in &mut self.drops {
            drop.age += seconds;
            drop.speed.1 += GRAVITY * input.scale * seconds;
            drop.at.0 += drop.speed.0 * seconds;
            drop.at.1 += drop.speed.1 * seconds;
        }
        self.drops.retain(|drop| drop.age < DROP);
        self.fall(wanted.drops, input, motion, moved);

        self.bead_for > 0.0
            || !self.bead.rests_at(0.0)
            || !self.turned.rests_at(self.turn)
            || self.ring.is_some()
            || !self.drops.is_empty()
    }

    fn fall(&mut self, wanted: bool, input: &Input, motion: &Motion, moved: Point) {
        let (x, y) = motion.flow();
        if !wanted || x.hypot(y) < FAST {
            self.way = 0.0;
            return;
        }
        self.way += moved.0.hypot(moved.1);
        if self.way < BETWEEN {
            return;
        }
        self.way = 0.0;
        // Every one a little different.
        let other = (self.drops.len() as f32 * 2.4 + motion.at.0 * 0.37).sin();
        let scale = input.scale;
        self.drops.push(Drop {
            at: (motion.at.0 + 8.0 * scale, motion.at.1 + 15.0 * scale),
            speed: (
                (x * 130.0 + other * 45.0) * scale,
                (y * 90.0 - 60.0 + other * 30.0) * scale,
            ),
            size: 0.58 + other * 0.22,
            age: 0.0,
        });
    }

    /// What lies under the pointer.
    pub fn under(&self, material: Material, scale: f32) -> Vec<Item> {
        let mut items = Vec::new();
        for drop in &self.drops {
            let left = 1.0 - drop.age / DROP;
            let scale = scale * drop.size * left.sqrt();
            items.push(Item {
                part: Part::Bead,
                spot: Spot::new(drop.at, scale, 0.0),
                scale,
                fill: Fill::Solid(material),
            });
        }
        if let Some((at, age)) = self.ring {
            let part = age / RING;
            let scale = scale * (0.35 + 1.25 * (1.0 - (1.0 - part) * (1.0 - part)));
            items.push(Item {
                part: Part::Ring,
                spot: Spot::new(at, scale, 0.0),
                scale,
                fill: Fill::Flat(material.water(), 0.75 * (1.0 - part)),
            });
        }
        items
    }

    /// The bead beside the pointer, with a mark that shows how it rolls.
    pub fn bead(&self, material: Material, shape: Shape, at: Point, scale: f32) -> Vec<Item> {
        let size = self.bead.value;
        if size <= 0.05 {
            return Vec::new();
        }
        let (x, y) = shape.beside();
        // It rolls a little aside and comes back.
        let aside = (self.turned.speed / 9.0).clamp(-6.0, 6.0);
        let at = (at.0 + x * scale, at.1 + (y + aside) * scale);
        let scale = scale * size;
        let mut items = vec![Item {
            part: Part::Bead,
            spot: Spot::new(at, scale, 0.0),
            scale,
            fill: Fill::Solid(material),
        }];
        for half in [0.0, std::f32::consts::PI] {
            let (sin, cos) = (self.turned.value + half).sin_cos();
            // Not seen at the other side.
            if cos > 0.1 {
                items.push(Item {
                    part: Part::Dot,
                    spot: Spot {
                        right: (scale, 0.0),
                        down: (0.0, scale * cos),
                        middle: (at.0, at.1 + 2.6 * sin * scale),
                    },
                    scale: scale * cos,
                    fill: Fill::Flat(material.mark(), 0.8),
                });
            }
        }
        items
    }
}
