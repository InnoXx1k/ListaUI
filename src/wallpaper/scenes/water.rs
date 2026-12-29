//! Quiet places by the water.

use super::*;

impl Scene {
    // A boat with a lantern on a misty lake.

    pub(super) fn boat(&self, x: f32, y: f32) -> Rgb {
        const LAKE: f32 = 0.58;
        let place = self.between(400, 0.34, 0.66) * self.aspect;
        let mut color = if y < LAKE {
            self.lake_shore(x, y, LAKE)
        } else {
            let depth = y - LAKE;
            let wave = fractal(x * 3.0, depth * 60.0 / (1.0 + depth * 7.0), self.seed + 401) - 0.5;
            let bent = x + wave * (0.004 + 0.10 * depth);
            let mirrored = self.lake_shore(bent, LAKE - depth * 0.9, LAKE);
            let water = mix(mirrored, scale(self.top, 0.8), 0.10 + 0.95 * depth);
            add(water, self.light, 0.10 * smooth(0.10, 0.30, wave))
        };
        // Fog lies on the water.
        let drift = 0.6 + 0.8 * (fractal(x * 1.4, y * 7.0, self.seed + 402) - 0.3);
        let fog = (-((y - LAKE - 0.015) / 0.055).powi(2)).exp() * drift;
        color = mix(color, self.fog(), 0.70 * fog.clamp(0.0, 1.0));

        const FLOAT: f32 = 0.735;
        let (dx, dy) = (x - place, y - FLOAT);
        let lamp = (dx - 0.098).hypot(dy + 0.086);
        // The lantern shines on the water below.
        let ripple = 0.010 * (fractal(x * 6.0, y * 110.0, self.seed + 403) - 0.5);
        let away = (dx - 0.098 + ripple * 3.0).abs() / (0.010 + 0.10 * dy.max(0.0));
        let path = (-away.powi(2)).exp() * smooth(0.0, 0.02, dy) * (-dy.max(0.0) / 0.085).exp();
        color = add(color, FIRE, 0.75 * path);
        color = add(color, FIRE, 0.36 * (-lamp / 0.075).exp());
        let shadow = (dx / 0.125).powi(2) + ((dy - 0.022 + ripple) / 0.016).powi(2) - 1.0;
        color = mix(color, self.dark(), 0.55 * (1.0 - smooth(-0.6, 0.6, shadow)));

        let rim = -0.012 - 1.15 * dx * dx - 0.9 * dx.max(0.0).powi(2);
        let keel = 0.016 * (1.0 - (dx / 0.128).powi(2)).max(0.0).sqrt();
        let hull = (rim - dy).max(dy - keel).max(dx.abs() - 0.125);
        let mut wood = self.dark();
        // The edge catches the light.
        wood = add(wood, FIRE, 0.45 * (-lamp / 0.045).exp());
        color = mix(color, wood, self.cover(hull));
        // Somebody sits there and watches the light.
        let person = capsule(dx, dy, (-0.022, -0.018), (-0.016, -0.052), 0.0135)
            .min((dx + 0.012).hypot(dy + 0.078) - 0.0098)
            .min(capsule(dx, dy, (-0.012, -0.050), (0.012, -0.030), 0.0045));
        color = mix(color, self.dark(), self.cover(person));
        let pole = capsule(dx, dy, (0.088, -0.018), (0.090, -0.112), 0.0013).min(capsule(
            dx,
            dy,
            (0.090, -0.111),
            (0.099, -0.106),
            0.0011,
        ));
        color = mix(color, self.dark(), self.cover(pole));
        color = mix(
            color,
            rgb(0xFFEBB0),
            self.cover(rounded(dx - 0.098, dy + 0.089, 0.0052, 0.0085, 0.003)),
        );

        let side = if place > self.aspect / 2.0 {
            x
        } else {
            self.aspect - x
        };
        self.reeds(color, side, y)
    }

    fn lake_shore(&self, x: f32, y: f32, lake: f32) -> Rgb {
        let sun = self.between(404, 0.30, 0.70) * self.aspect;
        let mut color = self.sky(x, y, lake * 1.05);
        color = self.low_sun(color, x, y, (sun, lake - 0.165), 0.030);
        self.misty_hills(color, x, y, lake - 0.075, lake + 0.03)
    }

    /// Reeds in the left corner.
    fn reeds(&self, color: Rgb, x: f32, y: f32) -> Rgb {
        let mut covered: f32 = 0.0;
        for index in 0..34 {
            let random = |salt| hash(index, salt, self.seed + 405);
            let foot = -0.02 + 0.36 * random(0).powf(1.7);
            let height = (0.13 + 0.25 * random(1)) * (1.15 - foot * 1.9);
            let up = (1.01 - y) / height;
            if !(0.0..1.06).contains(&up) {
                continue;
            }
            let bend = (random(2) - 0.30) * 0.10 * up * up;
            let away = x - foot - bend;
            covered = covered.max(self.cover(away.abs() - 0.0019 * (1.25 - up)));
            if random(3) < 0.45 {
                let head = rounded(away, (up - 0.88) * height, 0.0042, 0.019, 0.0042);
                covered = covered.max(self.cover(head));
            }
        }
        mix(color, scale(self.top, 0.32), covered)
    }

    // A bridge that disappears in the fog.

    pub(super) fn bridge(&self, x: f32, y: f32) -> Rgb {
        const DECK: f32 = 0.60;
        let x = if self.random(420) < 0.5 {
            x
        } else {
            self.aspect - x
        };
        let sun = self.between(421, 0.52, 0.72) * self.aspect;
        let mut color = self.sky(x, y, 0.80);
        color = self.low_sun(color, x, y, (sun, 0.47), 0.042);
        color = self.misty_hills(color, x, y, 0.60, 0.86);

        // The farther along, the smaller and paler.
        let start = 0.16 * self.aspect;
        let mut shape = f32::MAX;
        let mut far: f32 = 0.0;
        let deck = DECK + 0.045 * smooth(0.0, self.aspect, x);
        let towers = [start, start + 0.62, start + 1.10, start + 1.47];
        let heights = [0.36, 0.285, 0.225, 0.175];
        for (index, (&at, &height)) in towers.iter().zip(&heights).enumerate() {
            let size = height / 0.36;
            let foot = DECK + 0.045 * smooth(0.0, self.aspect, at);
            let (dx, up) = (x - at, foot - y);
            let legs = ((dx.abs() - 0.017 * size).abs() - 0.0045 * size)
                .max(up - height)
                .max(-0.30 - up);
            let beams = [0.97, 0.62, 0.28]
                .map(|part| boxed(dx, up - part * height, 0.020 * size, 0.0050 * size));
            let tower = beams.into_iter().fold(legs, f32::min);
            shape = shape.min(tower);
            // The cable hangs down to the middle between two towers.
            if let Some((&next, &next_height)) = towers.get(index + 1).zip(heights.get(index + 1))
                && (at..next).contains(&x)
            {
                let part = (x - at) / (next - at);
                let line = height + (next_height - height) * part;
                let hang = line * (1.0 - 3.55 * part * (1.0 - part));
                let cable = (deck - y - hang).abs() * 0.75 - 0.0019 * size;
                let step = (next - at) / 22.0;
                let rope = ((x - at + step / 2.0).rem_euclid(step) - step / 2.0).abs() - 0.0007;
                let ropes = rope.max(deck - y - hang).max(y - deck);
                shape = shape.min(cable).min(ropes);
                far = (index as f32 + part) / 3.0;
            }
        }
        if x < start {
            let part = (start - x) / start;
            let hang = heights[0] * (1.0 - part).powf(1.35) + 0.006;
            shape = shape.min((deck - y - hang).abs() * 0.7 - 0.0021);
        } else if x >= towers[3] {
            far = 1.0;
            let hang = heights[3] * (1.0 - (x - towers[3]) / 0.30).max(0.0).powf(1.35);
            shape = shape.min((deck - y - hang).abs() * 0.7 - 0.0010);
        }
        let thick = 0.0085 - 0.0045 * far;
        shape = shape.min((y - deck).abs() - thick);
        let haze = 0.10 + 0.72 * smooth(0.0, 1.0, far);
        color = mix(color, mix(self.dark(), self.fog(), haze), self.cover(shape));

        // Fog swallows everything below.
        let rough = fractal(x * 1.6, y * 5.0, self.seed + 422) - 0.5;
        let deep = smooth(DECK + 0.02, DECK + 0.21, y + 0.13 * rough);
        color = mix(
            color,
            mix(self.fog(), self.middle, smooth(0.66, 1.05, y) * 0.75),
            0.94 * deep,
        );
        // The bank with trees, where the bridge begins.
        let bank = |at: f32| {
            0.70 + 0.62 * (at / self.aspect) + 0.05 * fractal(at * 5.0, 0.0, self.seed + 423)
        };
        let trees = Pines {
            spacing: 0.050,
            height: 0.21,
            chance: 0.85,
            salt: 424,
            gap: None,
        };
        color = mix(color, self.dark(), self.pines(x, y, bank, trees));
        mix(color, self.dark(), self.cover(bank(x) - y))
    }
}
