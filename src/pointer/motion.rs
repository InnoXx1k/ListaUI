//! How the pointer moves: it slides after the mouse, turns where it goes,
//! stretches and springs back.

use super::canvas::Spot;
use super::shapes::Shape;
use crate::settings::Glide;

type Point = (f32, f32);

/// At this speed it turns and stretches the most, in DIPs per second.
const FAST: f32 = 2400.0;
/// How much it turns then, in radians.
const TURN: f32 = 0.62;
/// How much longer it gets then along the way, and thinner across.
const LONGER: f32 = 0.20;
const THINNER: f32 = 0.13;
/// The same for a quick turn of the wheel.
const SCROLLED: f32 = 0.34;
const NARROWER: f32 = 0.13;
/// It starts to breathe after this long, in seconds, and gets this much larger.
const RESTS: f32 = 2.0;
const BREATH: f32 = 0.035;
const BREATH_TIME: f32 = 3.8;
/// Size under a pressed button, and the one that a new shape grows from.
const PRESSED: f32 = 0.84;
const NEW_SHAPE: f32 = 0.8;
/// Size when the user looks for it by shaking the mouse, and for how long.
const FOUND: f32 = 3.2;
const FOUND_FOR: f32 = 0.7;

/// A value on a spring. It overshoots when the damping is below 1.
#[derive(Clone, Copy)]
pub struct Swing {
    pub value: f32,
    pub speed: f32,
    /// In radians per second.
    pace: f32,
    damping: f32,
}

impl Swing {
    pub fn new(value: f32, pace: f32, damping: f32) -> Self {
        Self {
            value,
            speed: 0.0,
            pace,
            damping,
        }
    }

    pub fn step(&mut self, target: f32, seconds: f32) {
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

    pub fn rests_at(&self, target: f32) -> bool {
        self.value == target && self.speed == 0.0
    }
}

/// What the user does with the mouse.
#[derive(Clone, Copy)]
pub struct Input {
    /// In pixels.
    pub mouse: Point,
    pub pressed: bool,
    /// How far the wheel turned, in its steps.
    pub wheel: f32,
    pub glide: Glide,
    /// The pointer is always exactly where the mouse is.
    pub exact: bool,
    /// How much it glides, 1 is usual.
    pub amount: f32,
    pub breathes: bool,
    /// Shaking makes the pointer large.
    pub shake: bool,
    /// Pixels in one DIP.
    pub scale: f32,
}

pub struct Motion {
    /// Where the pointer is drawn, in pixels.
    pub at: Point,
    speed: Point,
    pub mouse: Point,
    /// Where it goes and how fast, 1 is the most.
    flow: [Swing; 2],
    press: Swing,
    scroll: Swing,
    /// Seconds since the user did something with the mouse.
    pub rest: f32,
    breathes: bool,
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
            flow: [Swing::new(0.0, 24.0, 0.42); 2],
            press: Swing::new(1.0, 34.0, 0.5),
            scroll: Swing::new(0.0, 19.0, 0.34),
            rest: 0.0,
            breathes: false,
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
        let quiet = moved == (0.0, 0.0) && !input.pressed && input.wheel == 0.0;
        self.rest = if quiet { self.rest + seconds } else { 0.0 };
        self.breathes = input.breathes && input.glide != Glide::None;

        let speed = |moved: f32| moved / input.scale / seconds / FAST;
        let (x, y) = (speed(moved.0), speed(moved.1));
        let most = if input.glide == Glide::None {
            0.0
        } else {
            1.0 / x.hypot(y).max(1.0)
        };
        let (pace, damping) = match input.glide {
            Glide::None | Glide::Crisp => (30.0, 0.72),
            Glide::Smooth => (24.0, 0.42),
            Glide::Liquid => (17.0, 0.30),
        };
        let most = most * input.amount;
        for swing in &mut self.flow {
            (swing.pace, swing.damping) = (pace, damping);
        }
        for (swing, target) in self.flow.iter_mut().zip([x * most, y * most]) {
            swing.step(target, seconds);
        }

        let pressed = if input.pressed { PRESSED } else { 1.0 };
        let moves = input.glide != Glide::None;
        if moves {
            self.press.step(pressed, seconds);
            self.scroll.speed += input.wheel * 15.0;
            self.scroll.step(0.0, seconds);
            self.scroll.value = self.scroll.value.clamp(-1.0, 1.0);
        } else {
            (self.scroll.value, self.scroll.speed) = (0.0, 0.0);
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
            && self.flow.iter().all(|swing| swing.rests_at(0.0))
            && self.scroll.rests_at(0.0)
            && self.press.rests_at(if moves { pressed } else { 1.0 })
            && self.found.rests_at(1.0);
        !at_rest
    }

    /// Catches up with the mouse without going past it.
    fn follow(&mut self, input: Input, seconds: f32) {
        if input.exact || input.glide == Glide::None || input.amount == 0.0 {
            (self.at, self.speed) = (input.mouse, (0.0, 0.0));
            return;
        }
        let pace = match input.glide {
            // What the user drags must not run away from the pointer.
            _ if input.pressed => 220.0,
            Glide::None | Glide::Crisp => 150.0,
            Glide::Smooth => 85.0,
            Glide::Liquid => 44.0,
        };
        let pace = pace / input.amount;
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

    /// How much larger the breath makes it. Small steps, so that it is not
    /// drawn more often than is seen.
    pub fn breath(&self) -> f32 {
        const STEPS: f32 = 40.0;
        if !self.breathes || self.rest < RESTS {
            return 1.0;
        }
        let part = (self.rest - RESTS) / BREATH_TIME;
        let wave = (1.0 - (part * std::f32::consts::TAU).cos()) / 2.0;
        1.0 + (wave * STEPS).round() / STEPS * BREATH
    }

    /// How far it is from the mouse, in pixels.
    pub fn away(&self) -> f32 {
        (self.at.0 - self.mouse.0).hypot(self.at.1 - self.mouse.1)
    }

    /// Which way it goes and how fast, 1 is the most.
    pub fn flow(&self) -> Point {
        (self.flow[0].value, self.flow[1].value)
    }

    /// How the shape lies when it points to this place, which does not move.
    pub fn spot(&self, shape: Shape, middle: Point, scale: f32) -> Spot {
        let (x, y) = self.flow();
        let scroll = self.scroll.value.abs();
        let higher = |(to_x, to_y): Point| {
            (
                to_x * (1.0 - NARROWER * scroll),
                to_y * (1.0 + SCROLLED * scroll),
            )
        };
        let direction = shape.direction();
        // Nothing when it already points there or right back.
        let aside = direction.map_or(0.0, |way| way.cos() * y - way.sin() * x);
        let turned = Spot::new(middle, scale, aside * TURN);
        let fast = x.hypot(y);
        let stretched = |(to_x, to_y): Point| {
            if direction.is_none() || fast == 0.0 {
                return (to_x, to_y);
            }
            let along = (to_x * x + to_y * y) / fast * (LONGER + THINNER);
            let rest = 1.0 - THINNER * fast;
            (to_x * rest + along * x, to_y * rest + along * y)
        };
        Spot {
            right: higher(stretched(turned.right)),
            down: higher(stretched(turned.down)),
            middle,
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
            wheel: 0.0,
            glide,
            exact: false,
            amount: 1.0,
            breathes: true,
            shake: true,
            scale: 1.0,
        }
    }

    #[test]
    fn arrives_exactly_and_stops() {
        for glide in [Glide::None, Glide::Crisp, Glide::Smooth, Glide::Liquid] {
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
        let exact = Input {
            exact: true,
            ..input(300.0, Glide::Liquid)
        };
        motion.step(exact, FRAME);
        assert_eq!(motion.at.0, 300.0);
        motion.step(input(0.0, Glide::Smooth), FRAME);
        assert!(motion.at.0 > 0.0);
    }

    #[test]
    fn turns_and_stretches_where_it_goes() {
        let mut motion = Motion::new((0.0, 0.0));
        for frame in 1..8 {
            motion.step(input(frame as f32 * 60.0, Glide::Smooth), FRAME);
        }
        let spot = motion.spot(Shape::Arrow, (5.0, 5.0), 1.0);
        assert_eq!(spot.place((0.0, 0.0)), (5.0, 5.0));
        // The lower end stays behind a mouse that goes to the right.
        assert!(spot.down.0 < -0.2);
        let plain = motion.spot(Shape::Move, (5.0, 5.0), 1.0);
        assert_eq!(plain.down, (0.0, 1.0));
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
