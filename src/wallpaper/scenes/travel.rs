//! Places to look at from far away.

use super::*;

const STRIPES: [[u32; 2]; 6] = [
    [0xD9553F, 0xF6E3C0],
    [0x2F7F86, 0xF3C66A],
    [0x7A4A8C, 0xF0A9A0],
    [0xE09A3A, 0x8C2F39],
    [0x3C5E9C, 0xF4EDE0],
    [0x4E8A5A, 0xF2D37B],
];

impl Scene {
    /// Hills that fade into mist with distance.
    fn misty_hills(&self, color: Rgb, x: f32, y: f32, first: f32, last: f32) -> Rgb {
        const COUNT: i32 = 5;
        let mut color = color;
        for layer in 0..COUNT {
            let near = layer as f32 / (COUNT - 1) as f32;
            let rough = fractal(x * (1.0 + near) + 8.0, 0.0, self.seed + 300 + layer);
            let ridge = first + (last - first) * near - 0.30 * (rough - 0.45);
            let rock = mix(self.horizon, scale(self.top, 0.75), 0.18 + 0.72 * near);
            let mist = smooth(ridge, ridge + 0.17, y) * 0.75 * (1.0 - 0.6 * near);
            let tone = mix(rock, mix(self.horizon, self.light, 0.55), mist);
            color = mix(color, tone, self.cover(ridge - y));
        }
        color
    }

    // Hot-air balloons.

    pub(super) fn balloons(&self, x: f32, y: f32) -> Rgb {
        let mut color = self.sky(x, y, 0.70);
        let sun = (self.between(310, 0.15, 0.85) * self.aspect, 0.60);
        let distance = (x - sun.0).hypot(y - sun.1);
        color = add(color, self.light, 0.55 * (-distance / 0.22).exp());
        color = mix(
            color,
            mix(self.light, [1.0; 3], 0.5),
            self.cover(distance - 0.045),
        );
        color = self.misty_hills(color, x, y, 0.66, 0.94);
        let count = 7 + (self.random(311) * 5.0) as i32;
        // Distant ones first.
        for index in 0..count {
            let random = |salt| hash(index, salt, self.seed + 312);
            let near = (index as f32 / (count - 1) as f32).powf(1.8);
            let place = (index as f32 * 0.618_034 + self.random(313)).fract();
            let size = 0.018 + 0.090 * near;
            let cx = (0.05 + 0.90 * place) * self.aspect;
            let cy = 0.16 + 0.34 * random(1);
            let colors = STRIPES[(random(2) * STRIPES.len() as f32) as usize];
            let haze = 0.55 * (1.0 - near);
            color = self.balloon(color, (x - cx) / size, (y - cy) / size, size, colors, haze);
        }
        color
    }

    /// The balloon has a radius of about 1.
    fn balloon(&self, color: Rgb, x: f32, y: f32, size: f32, colors: [u32; 2], haze: f32) -> Rgb {
        if x.abs() > 1.2 || !(-1.2..2.2).contains(&y) {
            return color;
        }
        // Round above, narrowing to the opening below.
        let half = if y < 0.0 {
            (1.0 - y * y).max(0.0).sqrt()
        } else {
            1.0 - 0.80 * smooth(0.0, 1.45, y)
        };
        let envelope = (x.abs() - half).max(y - 1.22).max(-1.0 - y);
        let turn = (x / half.max(0.01)).clamp(-1.0, 1.0).asin();
        let stripe = ((turn / std::f32::consts::PI + 0.5) * 8.0).floor() as i32 % 2;
        let mut cloth = rgb(colors[stripe as usize]);
        let band = (y - 0.12).abs() < 0.13;
        if band {
            cloth = rgb(colors[1 - stripe as usize]);
        }
        let side = if self.random(310) < 0.5 { -1.0 } else { 1.0 };
        let lit = 0.62 + 0.42 * smooth(-1.0, 1.0, x * side) - 0.22 * smooth(-0.3, 1.2, y);
        cloth = scale(cloth, lit);
        // Fire inside.
        cloth = add(cloth, FIRE, 0.40 * smooth(0.3, 1.2, y));
        let far = mix(self.horizon, self.middle, 0.35);
        let mut color = mix(color, mix(cloth, far, haze), self.cover(envelope * size));
        let ropes = (x.abs() - 0.17 + 0.03 * (y - 1.2)).abs() - 0.012;
        let ropes = ropes.max(1.20 - y).max(y - 1.62);
        let rope = mix(rgb(0x2B2030), far, haze);
        color = mix(color, rope, self.cover(ropes * size));
        let basket = rounded(x, y - 1.76, 0.19, 0.15, 0.04);
        color = mix(
            color,
            mix(rgb(0x6B4326), far, haze),
            self.cover(basket * size),
        );
        let flame = x.hypot((y - 1.32) * 0.7) - 0.05;
        mix(color, rgb(0xFFE6A0), self.cover(flame * size))
    }

    // A lighthouse over the sea.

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

    // A city in the evening.

    pub(super) fn city(&self, x: f32, y: f32) -> Rgb {
        const WATER: f32 = 0.80;
        if y < WATER {
            return self.skyline(x, y, WATER);
        }
        let depth = y - WATER;
        let wave = fractal(x * 7.0, depth * 80.0 / (1.0 + depth * 5.0), self.seed + 340) - 0.5;
        let above = WATER - depth * 1.5;
        // Lights stretch down over the waves.
        let mut mirrored = [0.0; 3];
        for step in 0..5 {
            let part = self.skyline(
                x + wave * (0.008 + 0.10 * depth),
                above - step as f32 * 0.012,
                WATER,
            );
            mirrored = std::array::from_fn(|index| mirrored[index] + part[index] / 5.0);
        }
        let water = mix(mirrored, scale(self.top, 0.8), 0.22 + depth);
        add(water, self.horizon, 0.14 * smooth(0.10, 0.30, wave))
    }

    fn skyline(&self, x: f32, y: f32, ground: f32) -> Rgb {
        let mut color = self.moon(self.sky(x, y, ground), x, y);
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let step = 0.050 + 0.035 * near;
            let shift = self.random(341 + layer) * step;
            let column = ((x + shift) / step).floor() as i32;
            let random = |salt| hash(column, salt, self.seed + 344 + 20 * layer);
            let across = (x + shift).rem_euclid(step) - step / 2.0;
            // The tallest houses stand together.
            let crowd = noise(
                x.mul_add(0.0, column as f32 * step) * 1.6,
                0.0,
                self.seed + 347,
            );
            let height = (0.10 + 0.52 * crowd * random(0)) * (1.0 - 0.45 * near) + 0.05;
            let up = ground - y;
            let half = step * (0.40 + 0.10 * random(1));
            let mut shape = (across.abs() - half).max(up - height);
            // Some have a narrower upper floor or an aerial.
            if random(2) < 0.45 {
                let upper = (across.abs() - half * 0.6).max(up - height - 0.030);
                shape = shape.min(upper);
            }
            if random(3) < 0.30 {
                shape = shape.min((across.abs() - 0.0012).max(up - height - 0.075));
            }
            let far = mix(self.horizon, self.middle, 0.55);
            let mut wall = mix(far, scale(self.top, 0.55), 0.25 + 0.75 * near);
            wall = mix(
                wall,
                self.horizon,
                0.30 * smooth(0.22, 0.0, up) * (1.0 - near),
            );
            let (width, floor) = (0.0095 + 0.003 * near, 0.0140 + 0.004 * near);
            let place = (across / width).floor() as i32;
            let level = (up / floor).floor() as i32;
            let light = hash(column * 64 + place, level, self.seed + 350 + layer);
            let inside = boxed(
                across.rem_euclid(width) - width / 2.0,
                up.rem_euclid(floor) - floor / 2.0,
                width * 0.28,
                floor * 0.30,
            );
            let fits = across.abs() < half - width * 0.6 && up < height - floor * 0.5;
            if fits && light < 0.22 + 0.22 * random(4) {
                let tone = mix(FIRE, rgb(0xFFF0C8), light * 2.2);
                let power = self.cover(inside) * (0.55 + 0.45 * near);
                wall = mix(wall, tone, power);
                wall = add(wall, FIRE, 0.10);
            }
            color = mix(color, wall, self.cover(shape));
        }
        // Street lamps along the river.
        let at = (x / 0.12).round() * 0.12;
        let lamp = (x - at).hypot(y - ground + 0.030);
        let post = boxed(x - at, y - ground + 0.014, 0.0010, 0.016);
        color = mix(color, scale(self.top, 0.3), self.cover(post));
        color = add(color, FIRE, 0.75 * (-lamp / 0.014).exp());
        let bank = ground - 0.006 - y;
        mix(color, scale(self.top, 0.35), self.cover(bank))
    }
}
