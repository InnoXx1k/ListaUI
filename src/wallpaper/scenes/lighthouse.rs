//! A lighthouse over the sea.

use super::*;

impl Scene {
    pub(super) fn lighthouse(&self, x: f32, y: f32) -> Rgb {
        const SEA: f32 = 0.70;
        let right = self.random(320) < 0.5;
        // Drawn with the cliff on the right and mirrored if needed.
        let x = if right { x } else { self.aspect - x };
        let tower = self.aspect - self.between(321, 0.32, 0.50);
        let mut color = if y < SEA {
            self.over_sea(x, y, SEA, tower)
        } else {
            let depth = y - SEA;
            let wave = fractal(x * 4.0, depth * 85.0 / (1.0 + depth * 6.0), self.seed + 322) - 0.5;
            let mirrored = self.over_sea(
                x + wave * (0.01 + 0.25 * depth),
                SEA - depth * 0.85,
                SEA,
                tower,
            );
            let water = mix(mirrored, self.top, 0.30 + 0.80 * depth);
            add(water, self.light, 0.22 * smooth(0.12, 0.30, wave))
        };
        // The cliff.
        let from_edge = x - (tower - 0.30);
        let rough = fractal(x * 9.0, y * 5.0, self.seed + 323) - 0.5;
        let top = self.cliff(x, tower);
        let face = from_edge + 0.10 * smooth(top, 0.95, y) + 0.09 * rough;
        let rock = scale(
            self.top,
            0.45 + 0.55 * fractal(x * 14.0, y * 26.0, self.seed + 324),
        );
        let covered = self.cover((top - y).max(-face));
        color = mix(color, rock, covered);
        let grass = mix(scale(self.middle, 0.45), scale(self.top, 0.6), 0.4);
        color = mix(
            color,
            grass,
            covered * smooth(top + 0.030 + 0.02 * rough, top + 0.012, y),
        );
        // Foam at the foot of the cliff.
        let foam = (-((face + 0.012) / 0.012).powi(2)).exp() * smooth(SEA - 0.01, SEA + 0.05, y);
        color = mix(color, rgb(0xF4F0EA), 0.40 * foam);
        self.tower(color, x, y, tower)
    }

    fn cliff(&self, x: f32, tower: f32) -> f32 {
        let rise = smooth(tower - 0.40, tower, x);
        0.70 - 0.10 * rise - 0.02 * noise(x * 5.0, 0.0, self.seed + 325)
    }

    fn over_sea(&self, x: f32, y: f32, sea: f32, tower: f32) -> Rgb {
        let mut color = self.moon(self.sky(x, y, sea), x, y);
        let ridge = sea - 0.12 * (fractal(x * 1.6, 0.0, self.seed + 326) - 0.42).max(0.0);
        let land = mix(self.horizon, self.middle, 0.45);
        color = mix(color, land, self.cover(ridge - y));
        // Two beams from the lamp.
        let (dx, dy) = (x - tower, y - 0.235);
        let tilt = self.between(327, -0.16, 0.10);
        let away = dx.abs();
        let off = (dy - dx * tilt).abs();
        let beam = smooth(0.012 + 0.11 * away, 0.0, off) * (-away / 0.75).exp();
        add(color, rgb(0xFFEBB8), 0.50 * beam)
    }

    fn tower(&self, color: Rgb, x: f32, y: f32, middle: f32) -> Rgb {
        const LAMP: f32 = 0.235;
        let foot = self.cliff(middle, middle) + 0.02;
        let dx = x - middle;
        let up = (foot - y) / (foot - LAMP - 0.03);
        let mut color = color;
        // The house of the keeper.
        let (hx, hy) = (dx - 0.115, foot - y);
        let wall = mix(rgb(0xE9DDCB), self.middle, 0.45);
        color = mix(
            color,
            scale(wall, 0.75),
            self.cover(boxed(hx, hy - 0.03, 0.055, 0.035)),
        );
        let roof = ((hy - 0.115 + hx.abs() * 0.75) * 0.8).max(0.062 - hy);
        color = mix(color, scale(rgb(0x7A2E2A), 0.7), self.cover(roof));
        for at in [-0.026, 0.026] {
            let window = boxed(hx - at, hy - 0.034, 0.009, 0.011);
            color = add(color, FIRE, 0.30 * (-window.max(0.0) / 0.012).exp());
            color = mix(color, FIRE, self.cover(window));
        }
        let half = 0.040 - 0.014 * up;
        let body = (dx.abs() - half).max(up - 1.0).max(-0.02 - up);
        let paint = if (up * 6.0) as i32 % 2 == 0 {
            rgb(0xEFE6D8)
        } else {
            rgb(0xB23A35)
        };
        let shade = 1.0 - 0.55 * smooth(-half, half, dx);
        let paint = mix(scale(paint, shade), self.middle, 0.25);
        color = mix(color, paint, self.cover(body));
        for at in [0.30, 0.62] {
            let window = boxed(dx, (up - at) * 0.33, 0.005, 0.009);
            color = mix(color, FIRE, self.cover(window));
        }
        let metal = scale(self.top, 0.55);
        color = mix(
            color,
            metal,
            self.cover(boxed(dx, y - LAMP - 0.028, 0.036, 0.004)),
        );
        let lamp = dx.hypot(y - LAMP);
        let glass = boxed(dx, y - LAMP, 0.017, 0.024);
        color = mix(color, rgb(0xFFF1C2), self.cover(glass));
        color = add(color, FIRE, 0.85 * (-lamp / 0.045).exp());
        let dome = ((y - LAMP + 0.050) * -0.8 + dx.abs() * 0.9 - 0.004).max(y - LAMP + 0.024);
        color = mix(color, metal, self.cover(dome));
        let rail = boxed(dx.abs() - 0.034, y - LAMP - 0.016, 0.0012, 0.012);
        mix(color, metal, self.cover(rail))
    }
}
