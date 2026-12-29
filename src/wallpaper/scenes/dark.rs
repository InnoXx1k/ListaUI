//! Mostly black, with a little light.

use super::*;

const LIGHTS: [[u32; 2]; 5] = [
    [0xFFB070, 0xFF5E3A],
    [0x9CC4FF, 0x3A5BFF],
    [0xE8C8FF, 0x8A45E0],
    [0xB8FFE4, 0x1FA58A],
    [0xFFF1D6, 0xC98A4B],
];

impl Scene {
    fn light_colors(&self) -> [Rgb; 2] {
        LIGHTS[(self.random(700) * LIGHTS.len() as f32) as usize].map(rgb)
    }

    // The edge of a planet in front of its star.

    pub(super) fn eclipse(&self, x: f32, y: f32) -> Rgb {
        let [bright, deep] = self.light_colors();
        let radius = self.between(701, 0.26, 0.34);
        let (cx, cy) = (self.between(702, 0.35, 0.65) * self.aspect, 0.50);
        let (dx, dy) = (x - cx, y - cy);
        let away = dx.hypot(dy);
        let turn = dy.atan2(dx) - self.random(703) * std::f32::consts::TAU;
        // The light is the strongest on one side.
        let side = (0.5 + 0.5 * turn.cos()).powi(3);
        let out = (away - radius).max(0.0);
        let mut color = [0.0; 3];
        // Thin rays of the corona do not repeat around the circle.
        let rays = noise(
            dx / away * 7.0 + 20.0,
            dy / away * 7.0 + 20.0,
            self.seed + 704,
        );
        let corona = (-out / (0.030 + 0.10 * side * (0.5 + rays))).exp();
        color = add(color, deep, corona * (0.18 + 0.75 * side));
        color = add(color, bright, (-out / 0.010).exp() * (0.15 + 0.85 * side));
        color = add(color, deep, 0.10 * (-out / 0.35).exp() * side);
        let sky = self.stars(x, y) * smooth(0.02, 0.25, out);
        color = add(color, [1.0; 3], 0.55 * sky);
        mix(color, [0.0; 3], self.cover(away - radius))
    }

    // The Milky Way over a dark horizon.

    pub(super) fn galaxy(&self, x: f32, y: f32) -> Rgb {
        let [bright, deep] = self.light_colors();
        let tilt = if self.random(711) < 0.5 { 0.9 } else { -0.9 };
        let middle = self.between(712, 0.40, 0.60) * self.aspect;
        let length = (1.0f32 + tilt * tilt).sqrt();
        let across = (y - 0.42 - tilt * (x - middle)) / length;
        let along = (x - middle + tilt * (y - 0.42)) / length;
        let bend = fractal(x * 1.8, y * 1.8, self.seed + 713) - 0.5;
        let cloud = fractal(x * 4.5 + bend * 2.0, y * 4.5, self.seed + 714);
        let wide = 0.17 * (1.0 - 0.35 * along.abs().min(1.0));
        let band = (-((across + 0.10 * bend) / wide).powi(2)).exp();
        let mut color = mix(rgb(0x04050B), scale(deep, 0.10), 0.4 + 0.6 * y);
        color = add(color, deep, 0.42 * band * smooth(0.25, 0.80, cloud));
        color = add(
            color,
            bright,
            0.40 * band * band * smooth(0.38, 0.85, cloud),
        );
        // Dust hides the light in the middle.
        let dust = fractal(x * 7.0 + 9.0, y * 7.0 + bend * 3.0, self.seed + 715);
        let lane = (-((across + 0.06 * (cloud - 0.5)) / 0.050).powi(2)).exp();
        color = scale(color, 1.0 - 0.75 * lane * smooth(0.40, 0.62, dust));
        for (zoom, power) in [(1.0, 0.8), (2.3, 0.75), (3.9, 0.55)] {
            let stars = self.stars(x * zoom + zoom, y * zoom);
            color = add(
                color,
                mix([1.0; 3], bright, 0.3),
                stars * power * (0.35 + 0.9 * band),
            );
        }
        for layer in 0..2 {
            let near = layer as f32;
            let rough = fractal(x * (1.4 + near), 3.0, self.seed + 716 + layer);
            let ridge = 0.88 + 0.07 * near - 0.22 * (rough - 0.45);
            let hill = mix(scale(deep, 0.12), [0.004, 0.005, 0.010], 0.3 + 0.7 * near);
            color = add(
                color,
                deep,
                0.10 * (-(y - ridge).abs() / 0.08).exp() * (1.0 - near),
            );
            color = mix(color, hill, self.cover(ridge - y));
        }
        color
    }

    // Smoke lit by one colour.

    pub(super) fn smoke(&self, x: f32, y: f32) -> Rgb {
        let [bright, deep] = self.light_colors();
        let shift = self.random(721) * 20.0;
        let (a, b) = (x * 1.1 + shift, y * 1.4 + shift);
        let u = fractal(a, b, self.seed + 722);
        let v = fractal(a + 5.2, b + 1.3, self.seed + 723);
        let w = fractal(a + 2.6 * u, b + 2.6 * v, self.seed + 724);
        // Thin veils where the values turn back.
        let veil = 1.0 - (2.0 * w - 1.0).abs() * 2.4;
        let veil = veil.clamp(0.0, 1.0).powi(3);
        let light = (-(x / self.aspect - self.random(725)).powi(2) * 3.0).exp();
        let mut color = scale(deep, 0.03 + 0.16 * smooth(0.3, 0.7, w) * light);
        color = add(color, deep, 0.55 * veil * light);
        add(
            color,
            bright,
            0.40 * veil * veil * light * smooth(0.40, 0.70, u),
        )
    }

    // A road of light into a night city.

    pub(super) fn grid(&self, x: f32, y: f32) -> Rgb {
        const HORIZON: f32 = 0.60;
        let middle = 0.5 * self.aspect;
        let (pink, blue) = (rgb(0xFF3DA5), rgb(0x22D3F5));
        let mut color = mix(rgb(0x080414), rgb(0x3A0F52), smooth(0.10, HORIZON, y));
        color = add(
            color,
            rgb(0xEBD9FF),
            0.7 * self.stars(x, y) * smooth(0.5, 0.1, y),
        );
        // The sun is cut into strips.
        let (dx, dy) = (x - middle, y - 0.42);
        let away = dx.hypot(dy);
        color = add(color, pink, 0.40 * (-(away - 0.21).max(0.0) / 0.10).exp());
        let gap = 0.030 * smooth(-0.02, 0.21, dy);
        let strip = (dy / 0.036).rem_euclid(1.0) * 0.036;
        let open = if dy > -0.02 {
            self.cover(gap - strip)
        } else {
            1.0
        };
        let sun = mix(rgb(0xFFD35C), pink, smooth(-0.20, 0.14, dy));
        color = mix(color, sun, self.cover(away - 0.21) * open);
        for layer in 0..2 {
            let near = layer as f32;
            let size = 5.0 + 3.0 * near;
            let shape = noise(x * size + 40.0 * near, 0.0, self.seed + 731);
            let shape = (shape * 0.7 + 0.3 * noise(x * size * 3.0, 0.0, self.seed + 732)).abs();
            let valley = smooth(0.10, 0.75, dx.abs());
            let ridge = HORIZON - (0.05 + (0.26 - 0.10 * near) * shape) * valley;
            let edge = (y - ridge).abs();
            let line = if near > 0.5 { blue } else { pink };
            color = mix(
                color,
                mix(rgb(0x1A0833), rgb(0x0A0418), near),
                self.cover(ridge - y),
            );
            color = add(
                color,
                line,
                0.9 * smooth(0.0022, 0.0004, edge) + 0.22 * (-edge / 0.010).exp(),
            );
        }
        if y > HORIZON {
            // Lines on the ground meet at the horizon.
            let deep = 0.085 / (y - HORIZON + 0.002);
            let lane = dx * deep * 9.0;
            let row = deep * 5.0;
            let line = |value: f32, width: f32| {
                let away = (value - value.round()).abs();
                (1.0 - smooth(width * 0.4, width, away)) + 0.30 * (-away / 0.10).exp()
            };
            let blur = 0.0035 * deep;
            let sides = line(lane, 0.022 + blur * 9.0);
            let steps = line(row, 0.030 + blur * 26.0 * deep);
            let fade = smooth(0.0, 0.10, y - HORIZON);
            color = mix(rgb(0x14062B), rgb(0x07030F), smooth(HORIZON, 1.0, y));
            color = add(color, blue, 0.75 * (sides.max(steps)).min(1.0) * fade);
            let mirror = (-(dx / 0.22).powi(2)).exp() * (1.0 - fade * 0.7);
            color = add(color, pink, 0.45 * mirror);
        }
        add(color, pink, 0.55 * (-(y - HORIZON).abs() / 0.012).exp())
    }
}
