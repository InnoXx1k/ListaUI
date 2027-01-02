//! How the pointer moves: it slides after the mouse, bends and springs back.

use crate::settings::Glide;
use windows_numerics::Matrix3x2;

type Point = (f32, f32);

/// How far the end of the pointer moves aside at most, in parts of its length.
const MOST_BEND: f32 = 0.42;
/// Size under a pressed button, and the one that a new shape grows from.
const PRESSED: f32 = 0.84;
const NEW_SHAPE: f32 = 0.8;
/// Size when the user looks for it by shaking the mouse, and for how long.
const FOUND: f32 = 3.2;
const FOUND_FOR: f32 = 0.7;

/// A value on a spring. It overshoots when the damping is below 1.
#[derive(Clone, Copy)]
struct Swing {
    value: f32,
    speed: f32,
    /// In radians per second.
    pace: f32,
    damping: f32,
}

impl Swing {
    fn new(value: f32, pace: f32, damping: f32) -> Self {
        Self {
            value,
            speed: 0.0,
            pace,
            damping,
        }
    }

    fn step(&mut self, target: f32, seconds: f32) {
        /// Longer steps would not be stable.
        const STEP: f32 = 0.002;
        let steps = (seconds / STEP).ceil().max(1.0);
        let step = seconds / steps;
        for _ in 0..steps as u32 {
            let pull = (target - self.value) * self.pace * self.pace;
            self.speed += (pull - 2.0 * self.damping * self.pace * self.speed) * step;
            self.value += self.speed * step;
        }
        if (target - self.value).abs() < 0.002 && self.speed.abs() < 0.02 {
            (self.value, self.speed) = (target, 0.0);
        }
    }

    fn rests_at(&self, target: f32) -> bool {
        self.value == target && self.speed == 0.0
    }
}

/// What the user does with the mouse.
#[derive(Clone, Copy)]
pub struct Input {
    /// In pixels.
    pub mouse: Point,
    pub pressed: bool,
    pub glide: Glide,
    /// Shaking makes the pointer large.
    pub shake: bool,
    /// Pixels in one DIP.
    pub scale: f32,
}

pub struct Motion {
    /// Where the pointer is drawn, in pixels.
    pub at: Point,
    speed: Point,
    mouse: Point,
    bend: [Swing; 2],
    press: Swing,
    found: Swing,
    shaking: Shaking,
    /// Seconds until the large pointer gets small again.
    found_for: f32,
}

impl Motion {
    pub fn new(at: Point) -> Self {
        Self {
            at,
            speed: (0.0, 0.0),
            mouse: at,
            bend: [Swing::new(0.0, 26.0, 0.42); 2],
            press: Swing::new(1.0, 34.0, 0.5),
            found: Swing::new(1.0, 20.0, 0.7),
            shaking: Shaking::default(),
            found_for: 0.0,
        }
    }

    /// One frame. Returns whether anything still moves.
    pub fn step(&mut self, input: Input, seconds: f32) -> bool {
        let moved = (input.mouse.0 - self.mouse.0, input.mouse.1 - self.mouse.1);
        self.mouse = input.mouse;
        self.follow(input, seconds);

        // The faster the mouse, the more the end stays behind.
        let bend = |moved: f32| {
            let speed = moved / input.scale / seconds;
            let bend = if input.glide == Glide::None {
                0.0
            } else {
                speed / 5200.0
            };
            bend.clamp(-MOST_BEND, MOST_BEND)
        };
        let bend = [bend(moved.0), bend(moved.1)];
        for (swing, target) in self.bend.iter_mut().zip(bend) {
            swing.step(target, seconds);
        }

        let pressed = if input.pressed { PRESSED } else { 1.0 };
        let moves = input.glide != Glide::None;
        if moves {
            self.press.step(pressed, seconds);
        } else {
            (self.press.value, self.press.speed) = (1.0, 0.0);
        }

        let moved = (moved.0 / input.scale, moved.1 / input.scale);
        if self.shaking.follow(moved, seconds) && input.shake && !input.pressed {
            self.found_for = FOUND_FOR;
        }
        self.found_for = (self.found_for - seconds).max(0.0);
        let found = if self.found_for > 0.0 { FOUND } else { 1.0 };
        self.found.step(found, seconds);

        let at_rest = self.at == input.mouse
            && self.bend.iter().all(|swing| swing.rests_at(0.0))
            && self.press.rests_at(if moves { pressed } else { 1.0 })
            && self.found.rests_at(1.0);
        !at_rest
    }

    /// Catches up with the mouse without going past it.
    fn follow(&mut self, input: Input, seconds: f32) {
        let pace = match input.glide {
            Glide::None | Glide::Exact => {
                (self.at, self.speed) = (input.mouse, (0.0, 0.0));
                return;
            }
            // What the user drags must not run away from the pointer.
            _ if input.pressed => 220.0,
            Glide::Smooth => 95.0,
            Glide::Liquid => 42.0,
        };
        // The exact motion of a critically damped spring, for any time step.
        let fade = f32::exp(-pace * seconds);
        let one = |at: f32, speed: f32, mouse: f32| {
            let away = at - mouse;
            let push = speed + pace * away;
            let at = mouse + (away + push * seconds) * fade;
            (at, (speed - pace * push * seconds) * fade)
        };
        let (x, speed_x) = one(self.at.0, self.speed.0, input.mouse.0);
        let (y, speed_y) = one(self.at.1, self.speed.1, input.mouse.1);
        let near = |a: f32, b: f32| (a - b).abs() < 0.1;
        if near(x, input.mouse.0) && near(y, input.mouse.1) {
            (self.at, self.speed) = (input.mouse, (0.0, 0.0));
        } else {
            (self.at, self.speed) = ((x, y), (speed_x, speed_y));
        }
    }

    /// Goes to the mouse at once, after it was somewhere else.
    pub fn jump(&mut self, mouse: Point) {
        *self = Self::new(mouse);
    }

    /// A new shape grows a little.
    pub fn change_shape(&mut self) {
        self.press.value = self.press.value.min(NEW_SHAPE);
    }

    pub fn size(&self) -> f32 {
        self.press.value * self.found.value
    }

    /// Bends the pointer whose body goes this way from the place that it
    /// points with; that place does not move.
    pub fn bent(&self, (x, y): Point) -> Matrix3x2 {
        let [to_x, to_y] = self.bend.map(|swing| -swing.value);
        Matrix3x2 {
            m11: 1.0 + to_x * x,
            m12: to_y * x,
            m21: to_x * y,
            m22: 1.0 + to_y * y,
            m31: 0.0,
            m32: 0.0,
        }
    }
}

/// Quick moves from side to side.
#[derive(Default)]
struct Shaking {
    /// How far the mouse went since the last turn, in DIPs.
    way: f32,
    /// How many seconds ago it turned.
    turns: Vec<f32>,
}

impl Shaking {
    fn follow(&mut self, (x, _): Point, seconds: f32) -> bool {
        const TURNS: usize = 4;
        const WITHIN: f32 = 0.9;
        /// Shorter moves are only a trembling hand.
        const LONG: f32 = 70.0;
        self.turns.iter_mut().for_each(|ago| *ago += seconds);
        self.turns.retain(|ago| *ago < WITHIN);
        if x * self.way < 0.0 {
            if self.way.abs() > LONG {
                self.turns.push(0.0);
            }
            self.way = 0.0;
        }
        self.way += x;
        self.turns.len() >= TURNS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn input(x: f32, glide: Glide) -> Input {
        Input {
            mouse: (x, 0.0),
            pressed: false,
            glide,
            shake: true,
            scale: 1.0,
        }
    }

    #[test]
    fn arrives_exactly_and_stops() {
        for glide in [Glide::None, Glide::Exact, Glide::Smooth, Glide::Liquid] {
            let mut motion = Motion::new((0.0, 0.0));
            let mut frames = 0;
            while motion.step(input(500.0, glide), FRAME) {
                assert!((0.0..=500.0).contains(&motion.at.0), "{glide:?}");
                frames += 1;
                assert!(frames < 120, "{glide:?} never stops");
            }
            assert_eq!(motion.at, (500.0, 0.0));
            assert_eq!(motion.size(), 1.0);
        }
    }

    #[test]
    fn exact_ones_have_no_delay() {
        let mut motion = Motion::new((0.0, 0.0));
        motion.step(input(300.0, Glide::Exact), FRAME);
        assert_eq!(motion.at.0, 300.0);
        motion.step(input(0.0, Glide::Smooth), FRAME);
        assert!(motion.at.0 > 0.0);
    }

    #[test]
    fn bending_keeps_the_tip() {
        let mut motion = Motion::new((0.0, 0.0));
        for frame in 1..5 {
            motion.step(input(frame as f32 * 60.0, Glide::Smooth), FRAME);
        }
        let bent = motion.bent((0.7, 0.7));
        assert_eq!((bent.m31, bent.m32), (0.0, 0.0));
        // The body stays behind a mouse that goes to the right.
        assert!(bent.m11 < 1.0);
    }

    #[test]
    fn only_shaking_makes_it_large() {
        let mut motion = Motion::new((0.0, 0.0));
        for frame in 0..60 {
            motion.step(input(frame as f32 * 30.0, Glide::Smooth), FRAME);
        }
        assert!(motion.size() < 1.1);
        for frame in 0..60 {
            let side = if frame / 6 % 2 == 0 {
                frame % 6
            } else {
                6 - frame % 6
            };
            motion.step(input(side as f32 * 40.0, Glide::Smooth), FRAME);
        }
        assert!(motion.size() > 2.0);
    }
}
