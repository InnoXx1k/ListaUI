//! Christmas motifs.

use super::*;

/// Colours of lights and glass balls.
const FESTIVE: [u32; 5] = [0xFFC24A, 0xE8483F, 0x3FA66B, 0x4C8DE0, 0xF2E6D0];

impl Scene {
    fn snow_white(&self) -> Rgb {
        mix(self.middle, rgb(0xF2F4FF), 0.72)
    }

    /// Smooth hills covered with snow.
    fn snow_hill(&self, color: Rgb, x: f32, y: f32, ridge: f32, near: f32) -> Rgb {
        let below = y - ridge;
        let shade = mix(self.middle, self.top, 0.45);
        let snow = mix(self.snow_white(), shade, smooth(0.0, 0.40, below) * 0.85);
        let snow = mix(snow, self.horizon, 0.40 * (1.0 - near));
        let drift = fractal(x * 3.0, y * 14.0, self.seed + 200) - 0.5;
        mix(color, scale(snow, 1.0 + 0.10 * drift), self.cover(-below))
    }

    fn forest(&self, color: Rgb, x: f32, y: f32, ground: impl Fn(f32) -> f32, row: Pines) -> Rgb {
        let near = smooth(0.05, 0.40, row.height);
        let tone = mix(scale(self.top, 0.55), self.horizon, 0.25 * (1.0 - near));
        mix(color, tone, self.pines(x, y, ground, row))
    }

    // A decorated tree in the middle of a forest.

    pub(super) fn christmas_tree(&self, x: f32, y: f32) -> Rgb {
        let middle = self.between(201, 0.32, 0.68) * self.aspect;
        let height = self.between(202, 0.52, 0.62);
        let foot = 0.80;
        let mut color = self.moon(self.sky(x, y, 0.72), x, y);
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let ridge = |x: f32| {
                let wave = noise(x * 1.4 + 5.0, 0.0, self.seed + 203 + layer);
                0.62 + 0.09 * near - 0.08 * (wave - 0.5)
            };
            let row = Pines {
                spacing: 0.045 + 0.05 * near,
                height: 0.16 + 0.24 * near,
                chance: 0.85,
                salt: 206 + layer,
                gap: Some((middle, 0.10 + 0.22 * near)),
            };
            color = self.forest(color, x, y, ridge, row);
            color = self.snow_hill(color, x, y, ridge(x), near);
        }
        // Its light falls on the snow and into the air.
        let (dx, dy) = (x - middle, y - foot);
        let pool = (dx / 0.42).hypot(dy / 0.10);
        if y > 0.66 {
            color = add(color, FIRE, 0.38 * (-pool).exp());
        }
        let halo = (dx / 0.30).hypot((y - foot + height * 0.45) / 0.36);
        color = add(color, FIRE, 0.26 * (-halo * halo).exp());
        color = self.decorated(color, dx, foot - y, height);
        add(color, [1.0; 3], self.snowflakes(x, y))
    }

    /// `up` is the height over the ground.
    fn decorated(&self, color: Rgb, across: f32, up: f32, height: f32) -> Rgb {
        const TIERS: f32 = 7.0;
        let mut color = color;
        let trunk = boxed(across, up - 0.02, 0.016, 0.035);
        color = mix(color, rgb(0x2A1B16), self.cover(trunk));
        let part = 1.0 - (up - 0.045) / (height - 0.045);
        let half_at = |part: f32| 0.34 * height * part.clamp(0.0, 1.0).powf(0.92);
        if (0.0..1.03).contains(&part) {
            let tier = (part * TIERS).fract();
            let ragged = 0.012 * (fractal(across * 40.0, up * 40.0, self.seed + 210) - 0.5);
            let half = half_at(part) * (0.74 + 0.30 * tier) + ragged;
            let covered = self.cover(across.abs() - half) * smooth(1.03, 1.0, part);
            let round = (across / half.max(0.001)).abs();
            let needles = fractal(across * 60.0, up * 34.0, self.seed + 211);
            let mut green = mix(rgb(0x1F4A38), rgb(0x0B211C), 0.25 + 0.75 * tier.min(1.0));
            green = scale(green, 0.65 + 0.7 * needles);
            // Snow stays on the ends of the branches.
            let snow = smooth(0.62, 0.95, tier + 0.35 * round + 0.35 * (needles - 0.5));
            green = mix(green, self.snow_white(), 0.55 * snow);
            color = mix(color, green, covered);
        }
        // Lights lie on lines that hang between the sides.
        let rows = 11.0;
        let row = (part * rows).floor();
        for row in [row - 1.0, row, row + 1.0] {
            if !(1.0..rows).contains(&row) {
                continue;
            }
            let half = half_at(row / rows) * 0.92;
            let count = (half / 0.021).round().max(1.0);
            let step = 2.0 * half / count;
            let near = ((across + half) / step).round();
            for index in [near - 1.0, near, near + 1.0] {
                if !(0.0..=count).contains(&index) {
                    continue;
                }
                let at = -half + index * step;
                let sag = 0.35 * (1.0 - (at / half).powi(2)) + 0.18 * (index * 2.4).sin();
                let light_up = height - 0.0 - ((row + sag) / rows) * (height - 0.045);
                let distance = (across - at).hypot(up - light_up);
                let random = |salt| hash(row as i32, index as i32, self.seed + salt);
                let tone = rgb(FESTIVE[(random(212) * FESTIVE.len() as f32) as usize]);
                let power = 0.6 + 0.4 * random(213);
                color = add(color, tone, 0.75 * power * (-distance / 0.0075).exp());
                let bulb = 1.0 - smooth(0.0022, 0.0042, distance);
                color = mix(color, mix(tone, [1.0; 3], 0.55), bulb * power);
            }
        }
        // The star on the top.
        let (dx, dy) = (across, up - height - 0.012);
        let distance = dx.hypot(dy);
        color = add(color, FIRE, 0.85 * (-distance / 0.035).exp());
        let star = star(dx, dy, 0.030);
        mix(color, rgb(0xFFF0B8), self.cover(star))
    }

    // Glass balls in front of blurred lights.

    pub(super) fn ornaments(&self, x: f32, y: f32) -> Rgb {
        let dark = scale(mix(self.top, self.middle, 0.35), 0.75);
        let mut color = mix(dark, scale(self.middle, 0.9), smooth(0.2, 1.1, y));
        for layer in 0..3 {
            let cell = 0.17 + 0.09 * layer as f32;
            let (column, row) = ((x / cell).floor() as i32, (y / cell).floor() as i32);
            for (column, row) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (column + a, row + b)))
            {
                let random = |salt| hash(column, row, self.seed + 220 + 9 * layer + salt);
                if random(0) < 0.38 {
                    continue;
                }
                let dx = x - (column as f32 + random(1)) * cell;
                let dy = y - (row as f32 + random(2)) * cell;
                let radius = cell * (0.20 + 0.22 * random(3));
                let distance = dx.hypot(dy);
                let tone = mix(
                    rgb(FESTIVE[(random(4) * FESTIVE.len() as f32) as usize]),
                    self.light,
                    0.35,
                );
                // Blurred lights are a little brighter at the edge.
                let disc = smooth(radius, radius * 0.90, distance);
                let ring = 0.75 + 0.45 * smooth(radius * 0.6, radius, distance);
                color = add(color, tone, disc * ring * (0.10 + 0.22 * random(5)));
            }
        }
        let count = 6 + (self.random(221) * 3.0) as i32;
        let step = self.aspect / count as f32;
        for index in 0..count {
            let random = |salt| hash(index, salt, self.seed + 222);
            let cx = (index as f32 + 0.30 + 0.40 * random(0)) * step;
            let radius = 0.052 + 0.045 * random(1);
            let cy = 0.30 + 0.40 * random(2);
            let tone = rgb(FESTIVE[(random(3) * FESTIVE.len() as f32) as usize]);
            let thread = ((x - cx).abs() - 0.0011).max(y - cy + radius);
            color = mix(color, scale(self.light, 0.75), self.cover(thread) * 0.8);
            color = self.ball(
                color,
                (x - cx) / radius,
                (y - cy) / radius,
                radius,
                tone,
                random(4),
            );
        }
        self.branch(color, x, y)
    }

    /// The ball has radius 1 around the origin.
    fn ball(&self, color: Rgb, x: f32, y: f32, radius: f32, tone: Rgb, pattern: f32) -> Rgb {
        let distance = x.hypot(y);
        if distance > 2.2 {
            return color;
        }
        let mut color = add(
            color,
            tone,
            0.16 * (-(distance - 1.0).max(0.0) / 0.30).exp(),
        );
        let cap = rounded(x, y + 1.06, 0.17, 0.12, 0.04);
        color = mix(color, rgb(0xC9A25A), self.cover(cap * radius));
        // Light comes from the left upper corner.
        let lit = smooth(1.5, 0.0, (x + 0.38).hypot(y + 0.42));
        let mut glass = mix(scale(tone, 0.22), tone, lit);
        let depth = (1.0 - (x * x + y * y).min(1.0)).sqrt();
        let along = (x / (depth + 0.45)).atan();
        let band = if pattern < 0.33 {
            smooth(0.06, 0.03, (y - 0.10 * (along * 9.0).sin()).abs())
                + smooth(0.05, 0.03, (y.abs() - 0.32).abs())
        } else if pattern < 0.66 {
            smooth(
                0.10,
                0.06,
                ((along * 3.2).fract() - 0.5).abs() * depth.max(0.2),
            )
        } else {
            0.0
        };
        glass = mix(
            glass,
            scale(rgb(0xFFF3D6), 0.35 + 0.65 * lit),
            band.min(1.0) * 0.75,
        );
        // Light from behind shines through the lower edge.
        glass = add(
            glass,
            tone,
            0.45 * smooth(0.75, 1.0, distance) * smooth(-0.2, 0.9, y),
        );
        let shine = (-((x + 0.40) / 0.17).powi(2) - ((y + 0.46) / 0.12).powi(2)).exp();
        glass = add(glass, [1.0; 3], 0.85 * shine);
        mix(color, glass, self.cover((distance - 1.0) * radius))
    }

    /// Spruce branches along the upper edge.
    fn branch(&self, color: Rgb, x: f32, y: f32) -> Rgb {
        let mut color = color;
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let wave = noise(x * 2.2 + 3.0, 0.0, self.seed + 230 + layer);
            let axis = 0.015 + 0.045 * near + 0.075 * (wave - 0.4);
            const SPACING: f32 = 0.0042;
            let cell = (x / SPACING).floor() as i32;
            let mut covered: f32 = 0.0;
            for cell in cell - 14..=cell + 14 {
                let random = |salt| hash(cell, salt, self.seed + 233 + layer);
                let length = 0.055 + 0.055 * random(0);
                let down = (y - axis) / length;
                if !(0.0..1.0).contains(&down) {
                    continue;
                }
                let lean = (random(1) - 0.5) * 0.095 * down;
                let at = (cell as f32 + random(2)) * SPACING + lean;
                covered = covered.max(self.cover((x - at).abs() - 0.0016 * (1.0 - down * 0.8)));
            }
            covered = covered.max(self.cover(y - axis));
            let green = mix(rgb(0x0C211B), rgb(0x2F6A4C), 0.25 + 0.6 * near);
            color = mix(color, mix(green, self.top, 0.25), covered);
        }
        color
    }

    // Evening at home behind a window.

    pub(super) fn window(&self, x: f32, y: f32) -> Rgb {
        const TOP: f32 = 0.09;
        const SILL: f32 = 0.76;
        let middle = self.between(240, 0.40, 0.60) * self.aspect;
        let half = 0.56;
        let dx = x - middle;
        // The wall is lit by candles.
        let candles = [
            (middle - half * self.between(241, 0.45, 0.80), 0.115),
            (middle - half * self.between(241, 0.45, 0.80) + 0.085, 0.075),
        ];
        let wall = mix(rgb(0x3B241D), scale(self.middle, 0.45), 0.30);
        let wood = rgb(0x6A4128);
        let grain = 0.88 + 0.24 * fractal(x * 3.0, y * 60.0, self.seed + 242);
        let mut color = scale(
            wall,
            0.72 + 0.20 * fractal(x * 7.0, y * 7.0, self.seed + 243),
        );
        let opening = boxed(dx, y - (TOP + SILL) / 2.0, half, (SILL - TOP) / 2.0);
        let frame = scale(wood, grain);
        color = mix(color, scale(frame, 0.85), self.cover(opening - 0.035));
        if opening < 0.01 {
            let mut outside = self.winter_garden(x, y);
            // Frost grows from the corners.
            let frost = fractal(x * 16.0, y * 16.0, self.seed + 244) * 0.10;
            let corner = (half - dx.abs()).min(0.30) + (SILL - y).min(0.30);
            let ice = smooth(0.13, 0.02, corner - frost * 1.4) * 0.75;
            outside = mix(outside, self.snow_white(), ice);
            color = mix(color, outside, self.cover(opening));
        }
        let bars = (dx.abs() - 0.011).min((dx.abs() - half * 0.5 - 0.0).abs() - 0.0075);
        let bars = bars.min((y - 0.36).abs() - 0.009).max(opening);
        color = mix(color, scale(frame, 0.95), self.cover(bars));
        // Curtains.
        let reach = dx.abs() - half;
        let folds = 0.5 + 0.5 * (dx * 95.0 + 5.0 * noise(dx * 9.0, y * 2.0, self.seed + 245)).sin();
        let cloth = mix(scale(self.middle, 0.55), rgb(0x8C2F2B), 0.60);
        let cloth = scale(cloth, 0.45 + 0.60 * folds);
        let curtain = (-reach - 0.05 - 0.05 * smooth(0.65, 0.05, y)).max(reach - 0.17);
        color = mix(color, cloth, self.cover(curtain.max(0.035 - y)));
        // The sill and what stands on it.
        let sill = boxed(dx, y - SILL - 0.016, half + 0.20, 0.018);
        color = mix(color, scale(wood, 1.25 * grain), self.cover(sill));
        let under = smooth(SILL + 0.10, SILL + 0.034, y) * 0.5;
        if sill > 0.0 && y > SILL {
            color = scale(
                color,
                1.0 - under * smooth(half + 0.25, half + 0.15, dx.abs()),
            );
        }
        color = self.mug(
            color,
            x - middle - half * self.between(246, 0.35, 0.70),
            SILL - y,
        );
        for (cx, height) in candles {
            color = self.candle(color, x - cx, SILL - y, height);
        }
        self.string_lights(color, dx, y, half)
    }

    /// What can be seen through the window.
    fn winter_garden(&self, x: f32, y: f32) -> Rgb {
        let mut color = self.moon(self.sky(x, y, 0.62), x, y);
        for layer in 0..2 {
            let near = layer as f32;
            let ridge = |x: f32| {
                let wave = noise(x * 1.8 + 2.0, 0.0, self.seed + 250 + layer);
                0.55 + 0.10 * near - 0.08 * (wave - 0.5)
            };
            let row = Pines {
                spacing: 0.055 + 0.075 * near,
                height: 0.14 + 0.20 * near,
                chance: 0.70,
                salt: 252 + layer,
                gap: None,
            };
            color = self.forest(color, x, y, ridge, row);
            color = self.snow_hill(color, x, y, ridge(x), 0.5 + 0.5 * near);
        }
        add(color, [1.0; 3], self.snowflakes(x, y))
    }

    fn candle(&self, color: Rgb, x: f32, up: f32, height: f32) -> Rgb {
        const HALF: f32 = 0.019;
        let flame_up = up - height - 0.026;
        let distance = x.hypot(flame_up);
        let mut color = add(color, FIRE, 0.62 * (-distance / 0.10).exp());
        let wax = rounded(x, up - height / 2.0, HALF, height / 2.0, 0.005);
        let glow = smooth(0.0, 1.0, up / height);
        let tone = mix(rgb(0xB9793F), rgb(0xFFE2AE), glow * glow);
        let tone = scale(tone, 1.0 - 0.30 * smooth(0.0, 1.0, x / HALF));
        color = mix(color, tone, self.cover(wax));
        let wick = boxed(x, up - height - 0.006, 0.0011, 0.007);
        color = mix(color, rgb(0x2B1A12), self.cover(wick));
        // The flame narrows to its tip.
        let tip = smooth(-0.016, 0.034, flame_up);
        let half = 0.0085 * (1.0 - tip).powf(0.7) * smooth(-0.017, -0.008, flame_up);
        let inside = (x / half.max(0.0005)).abs();
        let tone = mix(
            rgb(0xFFF9DC),
            rgb(0xFFB03B),
            smooth(0.2, 1.0, inside.max(tip)),
        );
        mix(
            color,
            tone,
            self.cover(x.abs() - half) * f32::from(half > 0.0006),
        )
    }

    fn mug(&self, color: Rgb, x: f32, up: f32) -> Rgb {
        let tone = mix(rgb(0xC9473B), self.middle, 0.25);
        let handle = ((x - 0.044).hypot((up - 0.036) * 0.95) - 0.019).abs() - 0.0048;
        let body = rounded(x, up - 0.036, 0.037, 0.036, 0.010);
        let shade = 1.0 - 0.45 * smooth(-0.035, 0.040, x);
        let mut color = mix(color, scale(tone, 0.70), self.cover(handle));
        color = mix(color, scale(tone, shade), self.cover(body));
        let band = body.max((up - 0.036).abs() - 0.006 - 0.004 * (x * 320.0).sin());
        color = mix(color, scale(rgb(0xFFF1DC), shade), self.cover(band));
        // Steam.
        let over = up - 0.075;
        if !(0.0..0.20).contains(&over) {
            return color;
        }
        let wave = 0.012 * (over * 46.0 + self.random(247) * 6.0).sin();
        let part = (x - wave) / (0.007 + 0.07 * over);
        let power = 0.30 * (-part * part).exp() * smooth(0.20, 0.04, over);
        mix(color, [0.95; 3], power)
    }

    /// Lights that hang over the window.
    fn string_lights(&self, color: Rgb, x: f32, y: f32, half: f32) -> Rgb {
        const STEP: f32 = 0.062;
        let line = |x: f32| {
            let part = (x / (half * 0.5)).fract().abs();
            0.055 + 0.17 * part * (1.0 - part)
        };
        if x.abs() > half + 0.12 {
            return color;
        }
        let wire = (y - line(x)).abs() - 0.0012;
        let mut color = mix(color, rgb(0x16120F), self.cover(wire));
        let near = (x / STEP).round() as i32;
        for index in near - 1..=near + 1 {
            let at = index as f32 * STEP;
            let distance = (x - at).hypot((y - line(at) - 0.010) * 0.8);
            let pick = hash(index, 0, self.seed + 248);
            let tone = rgb(FESTIVE[(pick * FESTIVE.len() as f32) as usize]);
            color = add(color, tone, 0.60 * (-distance / 0.017).exp());
            let bulb = self.cover(distance - 0.0066);
            color = mix(color, mix(tone, [1.0; 3], 0.45), bulb);
        }
        color
    }

    // A night train on a bridge.

    pub(super) fn train(&self, x: f32, y: f32) -> Rgb {
        const DECK: f32 = 0.545;
        let mut color = self.moon(self.sky(x, y, 0.66), x, y);
        for layer in 0..2 {
            let near = layer as f32;
            let ridge = |x: f32| {
                let wave = fractal(x * (0.9 + near * 0.5) + 4.0, 0.0, self.seed + 260 + layer);
                0.56 + 0.10 * near - 0.34 * (1.0 - 0.45 * near) * (wave - 0.42)
            };
            let row = Pines {
                spacing: 0.028 + 0.015 * near,
                height: 0.055 + 0.05 * near,
                chance: 0.6,
                salt: 262 + layer,
                gap: None,
            };
            color = self.forest(color, x, y, ridge, row);
            color = self.snow_hill(color, x, y, ridge(x), 0.3 + 0.3 * near);
        }
        // Everything is drawn as going to the right and may be mirrored.
        let left = self.random(264) < 0.5;
        let along = if left { self.aspect - x } else { x };
        let front = self.between(265, 0.72, 0.90) * self.aspect;
        color = self.steam(color, along, y, front, DECK);
        color = self.bridge(color, x, y, DECK);
        color = self.engine_and_cars(color, along - front, DECK - y);
        let ridge = |x: f32| 0.88 - 0.08 * (noise(x * 1.7, 0.0, self.seed + 266) - 0.5);
        let row = Pines {
            spacing: 0.13,
            height: 0.34,
            chance: 0.62,
            salt: 267,
            gap: None,
        };
        color = self.forest(color, x, y, ridge, row);
        color = self.snow_hill(color, x, y, ridge(x), 1.0);
        add(color, [1.0; 3], self.snowflakes(x, y))
    }

    fn bridge(&self, color: Rgb, x: f32, y: f32, deck: f32) -> Rgb {
        const ARCH: f32 = 0.20;
        if y < deck {
            return color;
        }
        let across = (x / ARCH + self.random(268)).rem_euclid(1.0) - 0.5;
        let across = across * ARCH;
        let half = ARCH / 2.0 - 0.020;
        let spring = deck + 0.045 + half;
        // An arch above, straight pillars below.
        let hole = if y < spring {
            across.hypot(y - spring) - half
        } else {
            across.abs() - half
        };
        let stone = mix(scale(self.top, 0.70), self.middle, 0.30);
        let bricks = 0.85 + 0.30 * noise(x * 70.0, y * 110.0, self.seed + 269);
        let lit = 1.0 + 0.5 * smooth(deck + 0.05, deck, y);
        let covered = self.cover(-hole);
        let color = mix(color, scale(stone, bricks * lit), covered);
        let snow = self.cover(y - deck - 0.009);
        mix(color, self.snow_white(), snow)
    }

    fn steam(&self, color: Rgb, along: f32, y: f32, front: f32, deck: f32) -> Rgb {
        let back = front - 0.052 - along;
        if back < -0.02 {
            return color;
        }
        let middle = deck - 0.105 - 0.12 * (1.0 - (-back.max(0.0) / 0.28).exp());
        let width = 0.010 + 0.055 * (1.0 - (-back.max(0.0) / 0.35).exp());
        let puffs = fractal(along * 13.0, y * 13.0, self.seed + 270);
        let part = (y - middle + 0.05 * (puffs - 0.5)) / width;
        let power = (-part * part).exp() * (-back.max(0.0) / 0.75).exp();
        let power = power * smooth(-0.02, 0.0, back) * (0.45 + 0.75 * puffs);
        mix(
            color,
            mix(self.light, [1.0; 3], 0.45),
            (power * 0.80).min(1.0),
        )
    }

    /// The front of the engine is at zero, cars follow to the left.
    fn engine_and_cars(&self, color: Rgb, x: f32, up: f32) -> Rgb {
        if !(-0.02..0.16).contains(&up) || x > 0.45 {
            return color;
        }
        let body = mix(rgb(0x14141C), self.top, 0.30);
        let mut color = color;
        // The lamp lights the way.
        if x > -0.01 {
            let cone = (up - 0.042).abs() - 0.012 - 0.12 * x.max(0.0);
            let beam = smooth(0.02, -0.03, cone) * (-x.max(0.0) / 0.16).exp();
            color = add(color, FIRE, 0.50 * beam);
        }
        let wheel = |at: f32, radius: f32| (x - at).hypot(up - radius) - radius;
        let mut shape = rounded(x + 0.082, up - 0.047, 0.076, 0.021, 0.014);
        shape = shape.min(boxed(x + 0.186, up - 0.060, 0.034, 0.042));
        shape = shape.min(boxed(x + 0.186, up - 0.104, 0.041, 0.004));
        shape = shape.min(boxed(x + 0.040, up - 0.080, 0.009, 0.022));
        shape = shape.min(boxed(x + 0.040, up - 0.102, 0.013, 0.004));
        shape = shape.min(rounded(x + 0.098, up - 0.072, 0.013, 0.011, 0.008));
        shape = shape.min(boxed(x + 0.108, up - 0.020, 0.106, 0.007));
        for at in [-0.030, -0.052] {
            shape = shape.min(wheel(at, 0.0105));
        }
        for at in [-0.092, -0.128, -0.164] {
            shape = shape.min(wheel(at, 0.0165));
        }
        color = mix(color, body, self.cover(shape));
        let cabin = boxed(x + 0.186, up - 0.076, 0.017, 0.013);
        color = mix(color, FIRE, self.cover(cabin));
        let lamp = (x + 0.004).hypot(up - 0.048);
        color = add(color, FIRE, 0.9 * (-lamp / 0.014).exp());
        color = mix(color, rgb(0xFFF6D8), self.cover(lamp - 0.0055));

        const CAR: f32 = 0.262;
        let behind = -0.232 - x;
        if behind < 0.0 {
            return color;
        }
        let at = behind.rem_euclid(CAR) - CAR / 2.0;
        let paint = mix(rgb(0x5C2230), self.top, 0.30);
        let mut car = rounded(at, up - 0.056, CAR / 2.0 - 0.006, 0.038, 0.008);
        for offset in [-0.090, -0.064, 0.064, 0.090] {
            car = car.min((at - offset).hypot(up - 0.0105) - 0.0105);
        }
        car = car.min(boxed(at, up - 0.020, CAR / 2.0, 0.002));
        color = mix(color, scale(paint, 0.8 + 3.0 * up), self.cover(car));
        let roof = rounded(at, up - 0.094, CAR / 2.0 - 0.004, 0.006, 0.005);
        color = mix(color, self.snow_white(), self.cover(roof));
        // Windows light up the snow under them.
        let window = (at + CAR / 2.0) / (CAR / 7.0);
        let place = (window.fract() - 0.5) * CAR / 7.0;
        let glass = rounded(place, up - 0.062, 0.0125, 0.0145, 0.003);
        let light = mix(FIRE, rgb(0xFFE9B0), 0.45 * smooth(0.045, 0.075, up));
        color = add(color, FIRE, 0.22 * (-glass.max(0.0) / 0.010).exp());
        mix(color, light, self.cover(glass))
    }
}

/// Distance from a star with five points of this size.
fn star(x: f32, y: f32, size: f32) -> f32 {
    let fifth = std::f32::consts::TAU / 5.0;
    let angle = x.atan2(y).rem_euclid(fifth) - fifth / 2.0;
    // From the middle of a gap between two points to one of them.
    let turned = fifth / 2.0 - angle.abs();
    let distance = x.hypot(y);
    let (px, py) = (distance * turned.cos(), distance * turned.sin());
    // The edge goes from the point to the inner corner.
    let (ix, iy) = (
        size * 0.45 * (fifth / 2.0).cos(),
        size * 0.45 * (fifth / 2.0).sin(),
    );
    let (ex, ey) = (ix - size, iy);
    ((px - size) * ey - py * ex) / ex.hypot(ey)
}
