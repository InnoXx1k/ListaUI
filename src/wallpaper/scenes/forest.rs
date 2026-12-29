//! Forests in summer and in autumn.

use super::*;

impl Scene {
    // Rows of pines in the morning mist.

    pub(super) fn forest(&self, x: f32, y: f32) -> Rgb {
        // The evening colours of the sky, but green.
        let green = |color: Rgb, part| mix(color, rgb(0x5E8A5A), part);
        let side = self.between(1001, 0.25, 0.75) * self.aspect;
        let mut color = green(self.sky(x, y, 0.75), 0.35);
        color = self.low_sun(color, x, y, (side, 0.24), 0.040);
        let fog = green(self.fog(), 0.55);
        let sun = Lit {
            x: side,
            color: self.light,
            power: 0.45,
            snow: 0.0,
        };
        const COUNT: i32 = 6;
        for layer in 0..COUNT {
            let near = layer as f32 / (COUNT - 1) as f32;
            let ground = |at: f32| {
                let rough = noise(at * (1.1 + near) + 3.0, 0.0, self.seed + 1002 + layer);
                0.46 + 0.68 * near.powf(1.1) - (0.22 - 0.06 * near) * (rough - 0.4)
            };
            let tone = mix(
                fog,
                mix(rgb(0x173620), self.dark(), 0.20),
                0.18 + 0.82 * near,
            );
            let row = Pines {
                spacing: 0.018 + 0.095 * near * near,
                height: 0.085 + 0.42 * near.powf(1.4),
                chance: 0.94,
                salt: 1010 + 5 * layer,
                gap: None,
            };
            color = self.lit_pines(color, x, y, ground, row, (tone, &sun));
            let below = y - ground(x);
            color = mix(color, scale(tone, 0.75), self.cover(-below));
            // Mist collects in front of each row.
            let rough = fractal(x * 1.8 + 7.0 * near, y * 5.0, self.seed + 1003);
            let mist = smooth(-0.10, 0.06, below) * (0.35 + 0.65 * rough);
            color = mix(color, fog, 0.85 * mist * (1.0 - near).powf(0.8));
        }
        // Rays between the trees.
        let turn = (x - side) / (y - 0.18).max(0.02);
        let rays = smooth(0.45, 0.85, noise(turn * 7.0 + 30.0, 0.0, self.seed + 1004));
        let fade = (-(x - side).hypot(y - 0.24) / 0.42).exp();
        let rays = rays * smooth(0.24, 0.42, y);
        add(color, self.light, 0.26 * rays * fade + 0.12 * fade)
    }

    // A path through an orange forest.

    pub(super) fn autumn(&self, x: f32, y: f32) -> Rgb {
        let path = self.between(1021, 0.42, 0.58) * self.aspect;
        let cream = mix(rgb(0xFFE9C8), self.light, 0.25);
        let far = mix(rgb(0xF2B277), self.horizon, 0.20);
        let glow = (x - path).hypot((y - 0.46) * 1.1);
        let mut color = mix(far, cream, (-glow / 0.38).exp());
        const COUNT: i32 = 5;
        for layer in 0..COUNT {
            let near = layer as f32 / (COUNT - 1) as f32;
            let ground = 0.60 + 0.17 * near + 0.02 * noise(x * 3.0, near * 9.0, self.seed + 1022);
            // Trunks, further from the path the closer they are.
            let spacing = 0.055 + 0.23 * near;
            let clear = 0.045 + 0.42 * near.powf(1.2);
            let bark = mix(
                mix(rgb(0xC98A5A), cream, 0.25),
                rgb(0x2E1710),
                near.powf(0.7),
            );
            let cell = (x / spacing).floor() as i32;
            for cell in cell - 1..=cell + 1 {
                let random = |salt| hash(cell, salt, self.seed + 1030 + 9 * layer);
                let foot = (cell as f32 + 0.2 + 0.6 * random(1)) * spacing;
                if (foot - path).abs() < clear || y > ground + 0.012 {
                    continue;
                }
                let up = ground + 0.012 - y;
                let lean = (random(2) - 0.5) * 0.08 * up;
                let half = (0.0040 + 0.0190 * near) * (0.7 + 0.6 * random(3));
                let half = half * (1.0 - 0.4 * up + 0.9 * (-up / 0.025).exp());
                let away = x - foot - lean - 0.006 * (up * 9.0 + 6.0 * random(4)).sin();
                let round = (away / half).clamp(-1.0, 1.0);
                let toward = if foot > path { -round } else { round };
                let rough = fractal(away / half * 2.2, y * 24.0, cell) - 0.5;
                let lit = scale(bark, 0.70 + 0.65 * rough);
                let lit = add(lit, cream, 0.50 * smooth(0.2, 1.0, toward));
                color = mix(color, lit, self.cover(away.abs() - half));
            }
            // Leaves in clumps, thin over the path.
            let crown = 0.42 - 0.15 * near + 0.20 * near * smooth(0.0, 1.0, (x - path).abs());
            let size = 3.4 - 1.5 * near;
            let clump = fractal(
                x * size + 11.0 * near,
                y * size * 1.2,
                self.seed + 1023 + layer,
            );
            let edge = clump - 0.40 - 0.75 * (y - crown).max(-0.30);
            let edge = edge - 0.30 * (-((x - path) / (0.10 + 0.25 * near)).powi(2)).exp();
            let leaf = 120.0 - 62.0 * near;
            let (tone, shape) = self.leaves(x, y, leaf, layer);
            let mut foliage = mix(tone, far, 0.62 * (1.0 - near));
            let shade = fractal(x * size * 2.3, y * size * 2.3 + 0.35, self.seed + 1024) - 0.5;
            foliage = scale(foliage, (1.0 - 0.38 * near) * (1.0 + 1.1 * shade));
            foliage = add(foliage, cream, 0.42 * (-glow / 0.30).exp());
            color = mix(
                color,
                foliage,
                smooth(0.0, 0.05, edge + 0.10 * (shape - 0.5)),
            );
            // Fallen leaves on the ground.
            let below = y - ground;
            let (tone, _) = self.leaves(x, y * 2.4, leaf * 1.3, layer + 20);
            let floor = scale(mix(tone, rgb(0x8A3F1B), 0.35), 0.95 - 0.35 * near);
            let floor = mix(floor, far, 0.50 * (1.0 - near));
            let wide = 0.030 + 0.95 * (y - 0.60).max(0.0).powf(1.15);
            let bend = path + 0.10 * ((y - 0.60) * 9.0).sin() * smooth(0.60, 1.0, y);
            let way = smooth(wide * 1.12, wide * 0.80, (x - bend).abs() + 0.05 * (shade));
            let floor = mix(floor, mix(rgb(0xD9A06B), cream, 0.25), 0.62 * way);
            let floor = add(floor, cream, 0.38 * (-glow / 0.24).exp());
            color = mix(color, floor, self.cover(-below));
        }
        // Rays of the low sun.
        let turn = (x - path) / (y + 0.15);
        let rays = smooth(0.40, 0.90, noise(turn * 9.0 + 30.0, 0.0, self.seed + 1025));
        color = add(color, cream, 0.22 * rays * (-glow / 0.40).exp());
        self.falling_leaves(color, x, y)
    }

    /// Colour of the leaf at this place and how close its middle is.
    fn leaves(&self, x: f32, y: f32, size: f32, salt: i32) -> (Rgb, f32) {
        const COLORS: [u32; 6] = [0xE2711D, 0xF2A03D, 0xC8451B, 0xF6C453, 0xA8341A, 0xE88A2A];
        let (u, v) = (x * size, y * size);
        let (column, row) = (u.floor() as i32, v.floor() as i32);
        let mut best = (f32::MAX, 0.0);
        for (column, row) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (column + a, row + b))) {
            let random = |index| hash(column, row, self.seed + 1040 + 7 * salt + index);
            let (dx, dy) = (u - column as f32 - random(0), v - row as f32 - random(1));
            // Turned ovals.
            let turn = random(2) * 3.1;
            let across = dx * turn.cos() + dy * turn.sin();
            let along = dy * turn.cos() - dx * turn.sin();
            let away = (across * 1.7).hypot(along);
            if away < best.0 {
                best = (away, random(3));
            }
        }
        let (away, pick) = best;
        let color = rgb(COLORS[(pick * COLORS.len() as f32) as usize % COLORS.len()]);
        (
            scale(color, 1.10 - 0.45 * away.min(1.0)),
            1.0 - away.min(1.0),
        )
    }

    fn falling_leaves(&self, color: Rgb, x: f32, y: f32) -> Rgb {
        const CELL: f32 = 0.16;
        let (column, row) = ((x / CELL).floor() as i32, (y / CELL).floor() as i32);
        let random = |salt| hash(column, row, self.seed + 1090 + salt);
        if random(0) > 0.42 {
            return color;
        }
        let dx = x - (column as f32 + 0.2 + 0.6 * random(1)) * CELL;
        let dy = y - (row as f32 + 0.2 + 0.6 * random(2)) * CELL;
        let turn = random(3) * 3.1;
        let across = dx * turn.cos() + dy * turn.sin();
        let along = dy * turn.cos() - dx * turn.sin();
        let size = 0.006 + 0.007 * random(4);
        // Two arcs that meet at both ends.
        let shape = (across.abs() + size * 0.75).hypot(along) - size * 1.25;
        let tone = mix(rgb(0xD9541E), rgb(0xF6C453), random(5));
        let vein = 1.0 - 0.35 * smooth(0.0009, 0.0002, across.abs());
        mix(color, scale(tone, vein), 0.95 * self.cover(shape))
    }
}
