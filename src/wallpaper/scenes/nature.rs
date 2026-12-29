//! Mountains, water and the sky.

use super::*;

impl Scene {
    // Mountains above a calm lake.

    pub(super) fn lake(&self, x: f32, y: f32) -> Rgb {
        const SHORE: f32 = 0.62;
        if y < SHORE {
            return self.above_lake(x, y);
        }
        // The surface moves the picture a little, more towards the viewer.
        let below = y - SHORE;
        let ripple = fractal(
            x * 5.0,
            below * 70.0 / (0.25 + below * 2.0),
            self.seed + 801,
        ) - 0.5;
        let up = SHORE - below * 0.92 - 0.006 + ripple * 0.035 * smooth(0.0, 0.25, below);
        let mut color = self.above_lake(x + ripple * 0.02, up.min(SHORE - 0.001));
        color = mix(
            color,
            scale(self.top, 0.8),
            0.25 + 0.30 * smooth(0.0, 0.38, below),
        );
        color = add(color, self.light, 0.10 * smooth(0.15, 0.35, ripple));
        // Mist over the far shore.
        color = mix(color, self.fog(), 0.40 * (-below / 0.020).exp());
        // Stones close to the viewer.
        for index in 0..9 {
            let random = |salt| hash(index, salt, self.seed + 802);
            let cx = random(1) * self.aspect;
            let cy = 0.90 + 0.12 * random(2);
            let size = 0.035 + 0.060 * random(3);
            let rough = 0.35 * (noise(x * 22.0, y * 30.0, self.seed + 803 + index) - 0.5);
            let (dx, dy) = ((x - cx) / size, (y - cy) / (size * 0.42));
            let away = dx.hypot(dy) + rough;
            let lit = smooth(0.5, -0.9, dy + 0.3 * dx);
            let grain = fractal(x * 60.0, y * 60.0, self.seed + 804) - 0.5;
            let stone = scale(mix(self.dark(), self.middle, 0.45 * lit), 1.0 + 0.6 * grain);
            color = mix(color, stone, self.cover((away - 1.0) * size * 0.42));
        }
        color
    }

    fn above_lake(&self, x: f32, y: f32) -> Rgb {
        let side = self.between(805, 0.30, 0.70) * self.aspect;
        let mut color = self.low_sun(self.sky(x, y, 0.62), x, y, (side, 0.30), 0.036);
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let height = |at: f32| {
                let mut height = 0.0;
                let (mut size, mut weight) = (0.95 + 0.6 * near, 0.60);
                for octave in 0..6 {
                    let value = noise(at * size + 5.0, 0.0, self.seed + 806 + 10 * layer + octave);
                    height += (1.0 - (2.0 * value - 1.0).abs()) * weight;
                    size *= 2.1;
                    weight *= 0.44;
                }
                0.58 + 0.10 * near - (0.62 - 0.32 * near) * (height * 0.95).powi(3)
            };
            let ridge = height(x);
            let below = y - ridge;
            // Only the edge itself shows which way the slope goes.
            let slope = (height(x + 0.004) - ridge) / 0.004 * (-below.max(0.0) / 0.045).exp();
            let toward = if x < side { -1.0 } else { 1.0 };
            let grain = self.gullies(x, y, layer);
            let lit =
                (0.5 + 0.5 * (slope * toward).clamp(-1.0, 1.0)) * (0.55 + 0.9 * (grain - 0.2));
            let rock = mix(scale(self.top, 0.70), self.middle, 0.25 + 0.45 * lit);
            let snow = mix(mix(self.middle, [0.95; 3], 0.45), self.light, 0.45 * lit);
            let white = smooth(0.02, -0.02, y - 0.33 - 0.10 * near - 0.30 * (grain - 0.5))
                * smooth(0.25, 0.45, grain + 0.2 * lit);
            let tone = mix(rock, snow, white);
            let far = 0.55 * (1.0 - near) + 0.45 * smooth(0.02, 0.26, below);
            color = mix(
                color,
                mix(tone, self.fog(), far.min(0.85)),
                self.cover(-below),
            );
        }
        // A forest on the shore.
        let row = Pines {
            spacing: 0.016,
            height: 0.085,
            chance: 0.95,
            salt: 850,
            gap: None,
        };
        let sun = Lit {
            x: side,
            color: self.light,
            power: 0.35,
            snow: 0.0,
        };
        let foot = |at: f32| 0.625 - 0.05 * noise(at * 1.6, 0.0, self.seed + 851);
        let tone = mix(scale(self.top, 0.55), self.fog(), 0.16);
        color = self.lit_pines(color, x, y, foot, row, (tone, &sun));
        mix(color, scale(tone, 0.7), self.cover(foot(x) - y))
    }

    // Northern lights over snowy hills.

    pub(super) fn aurora(&self, x: f32, y: f32) -> Rgb {
        let night = mix(rgb(0x050B1E), rgb(0x10314A), smooth(0.0, 0.85, y));
        let mut color = add(night, rgb(0xFFF6E0), 0.9 * self.stars(x, y));
        let colors = if self.random(861) < 0.6 {
            [0x4DF0A0, 0x2BC4C9, 0x9A5CF0]
        } else {
            [0x57E3D0, 0x5B7BF5, 0xE05CC0]
        }
        .map(rgb);
        for band in 0..3 {
            let random = |salt| hash(band, salt, self.seed + 862);
            // Lower edge of a curtain that winds across the sky.
            let part = x * (0.9 + 0.5 * random(1)) + random(2) * 9.0;
            let fold = part + 0.22 * (part * 2.7).sin();
            let edge = 0.36 + 0.13 * band as f32 + 0.085 * fold.sin() + 0.035 * (fold * 2.6).sin();
            let up = edge - y;
            let rays = fractal(fold * 9.0, 0.0, self.seed + 863 + band);
            let fine = noise(fold * 60.0, y * 1.5, self.seed + 866 + band);
            let tall = 0.10 + 0.34 * rays;
            let shape = smooth(-0.012, 0.012, up) * (-up.max(0.0) / tall).exp();
            let power = shape * (0.25 + 0.9 * smooth(0.25, 0.75, rays)) * (0.75 + 0.4 * fine);
            let tone = mix(colors[0], colors[1], smooth(0.0, 0.14, up));
            let tone = mix(tone, colors[2], smooth(0.10, 0.36, up));
            color = add(color, tone, (0.72 - 0.15 * band as f32) * power);
        }
        let glow = mix(colors[0], colors[1], 0.4);
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let shape = |at: f32| {
                let rough = fractal(at * (1.6 - 0.5 * near), 2.0, self.seed + 870 + layer);
                0.74 + 0.10 * near - 0.26 * (rough - 0.45)
            };
            let ridge = shape(x);
            let below = y - ridge;
            let slope = (shape(x + 0.006) - ridge) / 0.006;
            let grain = fractal(x * 9.0, y * 26.0, self.seed + 873) - 0.5;
            let snow = mix(
                rgb(0x0C1A33),
                rgb(0x3F5F86),
                0.45 + 0.35 * slope.clamp(-1.0, 1.0),
            );
            let snow = scale(snow, 1.0 + 0.5 * grain - 0.35 * near);
            let snow = add(snow, glow, 0.22 * (-below.max(0.0) / 0.12).exp());
            color = mix(color, snow, self.cover(-below));
        }
        let row = Pines {
            spacing: 0.075,
            height: 0.26,
            chance: 0.72,
            salt: 875,
            gap: Some((0.5 * self.aspect, 0.42)),
        };
        let light = Lit {
            x: 0.5 * self.aspect,
            color: glow,
            power: 0.22,
            snow: 0.65,
        };
        self.lit_pines(color, x, y, |_| 0.985, row, (rgb(0x081325), &light))
    }

    // Waves rolling to a beach, seen from above.

    pub(super) fn sea(&self, x: f32, y: f32) -> Rgb {
        let (deep, shallow) = if self.random(881) < 0.5 {
            (rgb(0x0B4F6C), rgb(0x4FC4C0))
        } else {
            (rgb(0x123F73), rgb(0x57B6D6))
        };
        let sand = mix(rgb(0xE9CFA3), self.light, 0.25);
        let slope = self.between(882, -0.16, 0.16);
        // Distance to the beach at the bottom.
        let bend =
            0.07 * (x * 2.1 + self.random(883) * 6.0).sin() + slope * (x - 0.5 * self.aspect);
        let shore = 0.78 + bend - y + 0.030 * (fractal(x * 5.0, y * 5.0, self.seed + 884) - 0.5);
        let grain = fractal(x * 150.0, y * 150.0, self.seed + 885) - 0.5;
        let soft = fractal(x * 6.0, y * 12.0, self.seed + 886) - 0.5;
        let wet = smooth(-0.10, 0.0, shore);
        let mut color = scale(
            mix(sand, scale(sand, 0.72), wet),
            1.0 + 0.16 * grain + 0.10 * soft,
        );
        let water = mix(shallow, deep, smooth(0.0, 0.62, shore + 0.10 * soft));
        // Light bent by the surface makes a net on the bottom.
        let net = |zoom: f32, salt| {
            let bend = 0.4 * noise(x * zoom * 0.7, y * zoom * 0.7, self.seed + salt + 1);
            1.0 - (2.0 * noise(x * zoom + bend, y * zoom - bend, self.seed + salt) - 1.0).abs()
        };
        let net = (net(17.0, 887) * net(23.0, 889)).powi(5);
        let water = add(
            water,
            [0.9, 1.0, 0.95],
            0.35 * net * smooth(0.65, 0.05, shore),
        );
        let water = scale(water, 1.0 + 0.22 * soft);
        color = mix(color, water, smooth(-0.004, 0.035, shore));
        for index in 0..4 {
            let at = [0.0, 0.085, 0.215, 0.40][index];
            let rough = fractal(x * 7.0, index as f32 * 5.0, self.seed + 891) - 0.5;
            let away = shore - at - 0.05 * rough * (1.0 + at);
            // Bubbles stay behind the front of the wave.
            let foam = fractal(x * 48.0, y * 48.0, self.seed + 892);
            let trail =
                smooth(0.0, 0.004, away) * (-away.max(0.0) / (0.022 + 0.012 * index as f32)).exp();
            let white = trail * smooth(0.55 - 0.35 * trail, 0.62, foam + 0.25 * trail);
            let front = smooth(0.0065, 0.001, (away - 0.003).abs());
            let power = (1.0 - 0.20 * index as f32) * (white + 0.75 * front).min(1.0);
            color = scale(
                color,
                1.0 - 0.16 * smooth(-0.022, 0.0, away) * smooth(0.002, 0.0, away),
            );
            color = mix(color, [0.97, 0.99, 0.98], power * 0.92);
        }
        // The same picture in another part of the day.
        let day = mix(mix(self.top, self.light, 0.75), [1.0; 3], 0.45);
        std::array::from_fn(|part| color[part] * day[part])
    }

    // Small clouds in pastel colours.

    pub(super) fn little_clouds(&self, x: f32, y: f32) -> Rgb {
        const SKIES: [[u32; 3]; 4] = [
            [0xB9C9F5, 0xE9CDEB, 0xFFDDD6],
            [0xA9DCE6, 0xD5DDF6, 0xFBD9EA],
            [0xC7BDF0, 0xF2C4DC, 0xFFE3C2],
            [0xAFCBF2, 0xD9E6F5, 0xFFF0DA],
        ];
        let sky = SKIES[(self.random(895) * 4.0) as usize].map(rgb);
        let mut color = mix(sky[0], sky[1], smooth(0.0, 0.55, y));
        color = mix(color, sky[2], smooth(0.45, 1.0, y));
        for layer in 0..4 {
            let near = layer as f32 / 3.0;
            let cell = 0.42 + 0.30 * near;
            let shift = self.random(896 + layer) * 5.0;
            let line = 0.18 + 0.24 * layer as f32;
            for column in 0..=(self.aspect / cell) as i32 + 2 {
                let random = |salt| hash(column, salt, self.seed + 900 + 20 * layer);
                if random(0) < 0.30 {
                    continue;
                }
                let cx = (column as f32 - 0.5 + 0.6 * random(1)) * cell - shift % cell;
                let cy = line + 0.12 * (random(2) - 0.5);
                let size = cell * (0.16 + 0.11 * random(3));
                let (dx, dy) = ((x - cx) / size, (y - cy) / size);
                if dx.abs() > 2.6 || !(-1.8..1.0).contains(&dy) {
                    continue;
                }
                // Balls on a flat bottom.
                let mut shape = f32::MAX;
                let mut top = 0.0;
                for ball in 0..6 {
                    let at = ball as f32 / 5.0 * 3.0 - 1.5;
                    let radius = (0.85 - 0.30 * at.abs() / 1.5) * (0.65 + 0.45 * random(4 + ball));
                    let away = (dx - at).hypot(dy + radius * 0.35) - radius;
                    if away < shape {
                        (shape, top) = (away, (dy + radius * 0.35) / radius);
                    }
                }
                let shape = shape.max(dy - 0.42 + 0.06 * (dx * 3.0).cos());
                let body = mix(
                    [1.0; 3],
                    mix(sky[0], sky[1], 0.45),
                    smooth(-0.7, 1.1, top + 0.5 * dy),
                );
                let body = mix(body, color, 0.45 * (1.0 - near));
                let soft = 0.035 + 0.05 * (1.0 - near);
                color = scale(color, 1.0 - 0.05 * smooth(0.5, 0.0, shape) * near);
                color = mix(color, body, smooth(soft, -soft, shape));
            }
        }
        color
    }
}
