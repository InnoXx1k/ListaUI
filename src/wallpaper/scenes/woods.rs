//! Quiet places in the woods and mountains.

use super::*;

impl Scene {
    // A deer in a misty forest.

    pub(super) fn deer(&self, x: f32, y: f32) -> Rgb {
        let place = self.between(440, 0.36, 0.64) * self.aspect;
        let mut color = self.sky(x, y, 0.90);
        let glow = (x - place).hypot((y - 0.50) * 0.9);
        color = mix(color, self.fog(), 0.55);
        color = self.low_sun(color, x, y, (place + 0.09, 0.40), 0.052);
        for layer in 0..4 {
            let near = layer as f32 / 3.0;
            let tone = mix(self.fog(), self.dark(), 0.16 + 0.70 * near.powf(1.25));
            // Light comes through between the far trunks.
            let tone = mix(tone, self.light, 0.32 * (1.0 - near) * (-glow / 0.30).exp());
            color = mix(color, tone, self.trunks(x, y, layer, place));
            let ground = self.forest_floor(x, layer);
            color = mix(color, tone, self.cover(ground - y));
            let rough =
                0.65 + 0.7 * (fractal(x * 1.5 + near * 9.0, y * 6.0, self.seed + 441) - 0.4);
            let mist = (-((y - ground + 0.01) / 0.10).powi(2)).exp() * rough * (1.0 - near);
            color = mix(color, self.fog(), 0.65 * mist.clamp(0.0, 1.0));
            if layer == 2 {
                let foot = self.forest_floor(place, 2) + 0.006;
                let mirror = if self.random(442) < 0.5 { 1.0 } else { -1.0 };
                let shape = deer_shape((x - place) * mirror / 0.21, (foot - y) / 0.21) * 0.21;
                color = mix(color, scale(self.dark(), 0.9), self.cover(shape));
            }
        }
        color = add(color, self.light, 0.12 * (-glow / 0.35).exp());
        let floor = self.forest_floor(x, 3) + 0.015;
        let ferns = Blades {
            ground: floor,
            height: 0.060,
            spacing: 0.007,
            salt: 443,
        };
        mix(color, scale(self.top, 0.30), self.grass(x, y, &ferns))
    }

    fn forest_floor(&self, x: f32, layer: i32) -> f32 {
        let near = layer as f32 / 3.0;
        let rough = fractal(x * 1.4, layer as f32 * 3.7, self.seed + 445) - 0.5;
        0.66 + 0.25 * near + 0.09 * rough
    }

    /// Tall trunks that go over the upper edge, with a clearing around `place`.
    fn trunks(&self, x: f32, y: f32, layer: i32, place: f32) -> f32 {
        let near = layer as f32 / 3.0;
        let spacing = 0.075 + 0.17 * near;
        let clearing = [0.03, 0.10, 0.24, 0.52][layer as usize];
        let cell = (x / spacing).floor() as i32;
        let mut covered: f32 = 0.0;
        for cell in cell - 2..=cell + 2 {
            let random = |salt| hash(cell, salt, self.seed + 450 + 11 * layer);
            let foot = (cell as f32 + 0.15 + 0.7 * random(0)) * spacing;
            if random(1) < 0.18 || (foot - place).abs() < clearing {
                continue;
            }
            let ground = self.forest_floor(foot, layer) + 0.01;
            let up = ground - y;
            if up < 0.0 {
                continue;
            }
            let lean = (random(2) - 0.5) * 0.07;
            let wobble = 0.004 * (noise(up * 7.0, cell as f32, self.seed + 451) - 0.5);
            let half = (0.0045 + 0.0165 * near) * (0.65 + 0.7 * random(3));
            let flare = half * (1.0 - 0.38 * up + 1.1 * (-up / 0.022).exp());
            let away = x - foot - lean * up - wobble;
            covered = covered.max(self.cover(away.abs() - flare));
            // A few bare branches.
            for branch in 0..5 {
                let random = |salt| hash(cell * 8 + branch, salt, self.seed + 452 + layer);
                let from = 0.20 + 0.50 * random(0);
                let side = if random(1) < 0.5 { -1.0 } else { 1.0 };
                let length = (0.030 + 0.070 * random(2)) * (0.5 + near);
                let out = away * side;
                if !(0.0..length).contains(&out) {
                    continue;
                }
                let line = from + out * (0.35 + 0.5 * random(3)) + 0.9 * out * out;
                let thick = half * 0.24 * (1.0 - out / length);
                covered = covered.max(self.cover((up - line).abs() * 0.8 - thick));
            }
        }
        covered
    }

    // A tent under the stars.

    pub(super) fn tent(&self, x: f32, y: f32) -> Rgb {
        let place = self.between(460, 0.30, 0.70) * self.aspect;
        let mut color = self.night_sky(x, y, 0.86);
        // The Milky Way.
        let tilt = if self.random(461) < 0.5 { 0.55 } else { -0.55 };
        let across = (y - 0.30 - tilt * (x - place)) / (1.0 + tilt * tilt).sqrt();
        let cloud = fractal(x * 3.2, y * 3.2, self.seed + 462);
        let band = (-(across / 0.15).powi(2)).exp() * smooth(0.25, 0.75, cloud);
        let night = if self.stars_shine > 0.5 { 1.0 } else { 0.25 };
        color = add(
            color,
            mix(self.horizon, self.light, 0.4),
            0.30 * band * night,
        );
        let lane = (-((across + 0.03 * (cloud - 0.5)) / 0.035).powi(2)).exp();
        color = mix(color, self.top, 0.30 * lane * smooth(0.45, 0.65, cloud));
        color = add(
            color,
            rgb(0xFFF6E0),
            0.8 * band * night * self.stars(x * 2.1, y * 2.1),
        );
        color = self.misty_hills(color, x, y, 0.79, 0.90);

        let hill = |at: f32| {
            let away = at - place;
            0.845 + 0.10 * away * away - 0.018 * noise(at * 5.0, 0.0, self.seed + 463)
        };
        for (height, salt, spacing, half, tone) in [
            (0.17, 464, 0.050, 0.17, 0.52),
            (0.36, 467, 0.120, 0.40, 1.0),
        ] {
            let row = Pines {
                spacing,
                height,
                chance: 0.86,
                salt,
                gap: Some((place, half)),
            };
            let tone = mix(self.fog(), scale(self.top, 0.62), tone);
            let fire = Lit {
                x: place,
                color: FIRE,
                power: 0.60,
                snow: 0.0,
            };
            color = self.lit_pines(color, x, y, hill, row, (tone, &fire));
        }
        let (dx, up) = (x - place, hill(place) + 0.004 - y);
        let warm = dx.hypot(up - 0.03);
        color = add(color, FIRE, 0.22 * (-warm / 0.13).exp());
        // The ground is lit around the tent.
        let below = y - hill(x);
        let pool = (-(dx / 0.17).powi(2)).exp() * (-below.max(0.0) / 0.035).exp();
        // Tufts catch the light, stones and hollows do not.
        let rough = fractal(x * 26.0, y * 70.0, self.seed + 471) - 0.5;
        let far = (-(dx / 0.42).powi(2)).exp() * (-below.max(0.0) / 0.10).exp();
        let soil = scale(mix(self.dark(), self.middle, 0.10), 1.0 + 1.3 * rough);
        let soil = add(
            soil,
            FIRE,
            0.42 * pool + 0.20 * far * (0.6 + 1.6 * rough).max(0.0),
        );
        color = mix(color, soil, self.cover(-below));
        let grass = Blades {
            ground: hill(x) + 0.004,
            height: 0.018,
            spacing: 0.0045,
            salt: 470,
        };
        color = mix(
            color,
            add(self.dark(), FIRE, 0.25 * pool),
            self.grass(x, y, &grass),
        );

        // A tent seen from the front, a little from the side.
        const HEIGHT: f32 = 0.092;
        let front = (dx.abs() * 0.86 + (up - HEIGHT) * 0.51).max(-up);
        let side = {
            let ridge = HEIGHT - 0.10 * dx.max(0.0);
            let slope = (dx - 0.085) * 0.86 + (up - ridge) * 0.51;
            slope.max(up - ridge).max(-up).max(-dx)
        };
        let cloth = add(
            scale(self.middle, 0.35),
            rgb(0xE8823A),
            0.62 - 2.6 * up.max(0.0),
        );
        // Folds of the cloth and the shadow of the ridge.
        let folds = noise(dx * 60.0 + up * 26.0, up * 9.0, self.seed + 472) - 0.5;
        let cloth = scale(cloth, 1.0 + 0.35 * folds - 0.25 * smooth(0.05, 0.0, dx));
        color = mix(color, cloth, self.cover(side));
        let inside = mix(
            rgb(0xFFDA8A),
            rgb(0xE9853B),
            smooth(0.0, 0.075, dx.hypot(up - 0.028)),
        );
        color = mix(color, inside, self.cover(front));
        // The door is half open.
        let door = (dx.abs() * 0.97 + (up - HEIGHT * 0.86) * 0.24).max(-up);
        color = mix(color, rgb(0xFFEBB4), 0.75 * self.cover(door));
        let seam = (dx.abs() * 0.86 + (up - HEIGHT) * 0.51).abs() - 0.0011;
        color = mix(
            color,
            scale(self.dark(), 1.4),
            0.8 * self.cover(seam.max(-up)),
        );
        let ropes = capsule(dx, up, (0.0, HEIGHT), (-0.115, 0.0), 0.0005).min(capsule(
            dx,
            up,
            (0.085, HEIGHT - 0.0085),
            (0.185, 0.0),
            0.0005,
        ));
        mix(color, self.dark(), 0.7 * self.cover(ropes))
    }

    // Snowy peaks with a light in a hut.

    pub(super) fn peaks(&self, x: f32, y: f32) -> Rgb {
        let mut color = self.moon(self.sky(x, y, 0.72), x, y);
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let ridge = self.mountain(x, layer);
            let below = y - ridge;
            let rock = mix(scale(self.top, 0.80), self.middle, 0.35);
            let snow = mix(mix(self.middle, rgb(0xF4F2FA), 0.50), self.light, 0.20);
            // Snow only on the highest places, its lower edge is ragged.
            let rough = fractal(x * 16.0, 0.0, self.seed + 484 + layer) - 0.5;
            let line = 0.33 + 0.24 * near + 0.13 * rough;
            let white = 1.0 - smooth(line - 0.003, line + 0.003, y);
            // Slopes turned to the light are brighter, gullies stay dark.
            // Only the edge itself shows which way the slope goes.
            let slope =
                (self.mountain(x + 0.004, layer) - ridge) / 0.004 * (-below.max(0.0) / 0.045).exp();
            let grain = self.gullies(x, y, layer);
            let relief = 1.0 + 0.20 * slope.clamp(-1.2, 1.2) + 0.75 * (grain - 0.5);
            let (rock, snow) = (scale(rock, relief), scale(snow, 0.55 + 0.45 * relief));
            let mut tone = mix(rock, snow, white * (1.0 - 0.35 * smooth(0.0, 0.10, below)));
            tone = mix(tone, self.fog(), 0.50 * (1.0 - near));
            let mist = smooth(ridge + 0.08, ridge + 0.34, y);
            tone = mix(tone, self.fog(), 0.88 * mist);
            color = mix(color, tone, self.cover(ridge - y));
        }
        let place = self.between(487, 0.25, 0.75) * self.aspect;
        let hill = |at: f32| {
            let away = (at - place) / self.aspect;
            0.835 + 0.42 * away * away - 0.025 * (noise(at * 4.0, 0.0, self.seed + 488) - 0.5)
        };
        let back = |at: f32| hill(at) - 0.030;
        let far = Pines {
            spacing: 0.036,
            height: 0.12,
            chance: 0.75,
            salt: 489,
            gap: Some((place, 0.10)),
        };
        let windows = Lit {
            x: place,
            color: FIRE,
            power: 0.45,
            snow: 0.55,
        };
        let tone = mix(self.dark(), self.fog(), 0.42);
        color = self.lit_pines(color, x, y, back, far, (tone, &windows));

        let (dx, up) = (x - place, hill(place) + 0.004 - y);
        color = add(color, FIRE, 0.25 * (-dx.hypot(up - 0.02) / 0.09).exp());
        // Smoke rises from the chimney.
        let height = (up - 0.098).max(0.0);
        let sway = 0.24 * height + 0.020 * (noise(height * 9.0, 1.0, self.seed + 490) - 0.5);
        let smoke = (-((dx - 0.024 - sway) / (0.003 + 0.09 * height)).powi(2)).exp();
        color = mix(
            color,
            self.fog(),
            0.5 * smoke * smooth(0.098, 0.106, up) * (-height / 0.10).exp(),
        );
        let wood = self.dark();
        color = mix(
            color,
            wood,
            self.cover(boxed(dx - 0.024, up - 0.082, 0.0055, 0.018)),
        );
        // Logs lit by the windows.
        let log = ((up / 0.0065).fract() - 0.5).abs() * 2.0;
        let near = (-((dx + 0.003).abs() - 0.021).abs() / 0.020).exp();
        let logs = scale(
            add(mix(wood, rgb(0x5A3A24), 0.55), FIRE, 0.18 * near),
            1.25 - 0.7 * log,
        );
        color = mix(color, logs, self.cover(boxed(dx, up - 0.022, 0.050, 0.024)));
        let snow = mix(self.middle, rgb(0xF4F2FA), 0.55);
        let roof = ((up - 0.090) * 0.82 + dx.abs() * 0.57)
            .max(0.036 - up)
            .max(dx.abs() - 0.066);
        color = mix(color, wood, self.cover(roof));
        let cap = ((up - 0.090) * 0.82 + dx.abs() * 0.57).abs() - 0.0052;
        let shadow = 1.0 - 0.35 * smooth(-0.01, 0.03, dx);
        color = mix(
            color,
            scale(snow, shadow),
            self.cover(cap.max(dx.abs() - 0.066).max(0.036 - up)),
        );
        for at in [-0.024, 0.018] {
            let pane = boxed(dx - at, up - 0.024, 0.0085, 0.0085);
            color = add(color, FIRE, 0.5 * (-pane.max(0.0) / 0.010).exp());
            color = mix(color, rgb(0xFFD987), self.cover(pane));
            let cross = (dx - at).abs().min((up - 0.024).abs()) - 0.0007;
            color = mix(color, wood, self.cover(cross.max(pane)));
        }
        let below = y - hill(x);
        let shade = mix(self.middle, self.top, 0.55);
        let ground = mix(mix(snow, shade, 0.35), shade, smooth(0.0, 0.17, below));
        // Drifts and the blue shadows between them.
        let drift = fractal(x * 4.0 + 3.0, y * 22.0, self.seed + 494) - 0.5;
        let grain = fractal(x * 60.0, y * 140.0, self.seed + 493) - 0.5;
        let ground = scale(ground, 1.0 + 0.55 * drift + 0.12 * grain);
        // Steps lead to the door.
        let path = dx - 0.05 * (below * 16.0).sin() * below.sqrt();
        let step = ((below.max(0.0).sqrt() * 34.0).fract() - 0.5).abs();
        let print = (path.abs() - 0.0035 - 0.03 * below).max(0.0) * 260.0 + step * 2.2;
        let ground = mix(
            ground,
            shade,
            0.55 * smooth(1.0, 0.4, print) * smooth(0.004, 0.02, below),
        );
        let pool = (-(dx / 0.075).powi(2)).exp() * (-below.max(0.0) / 0.030).exp();
        color = mix(color, add(ground, FIRE, 0.55 * pool), self.cover(-below));
        let front = |at: f32| hill(at) + 0.13;
        let trees = Pines {
            spacing: 0.110,
            height: 0.36,
            chance: 0.80,
            salt: 492,
            gap: Some((place, 0.38)),
        };
        let tone = scale(self.top, 0.60);
        self.lit_pines(color, x, y, front, trees, (tone, &windows))
    }

    /// Hollows that run down the slopes, 0 to 1.
    pub(super) fn gullies(&self, x: f32, y: f32, layer: i32) -> f32 {
        let bend = fractal(x * 6.0, y * 6.0, self.seed + 480 + layer) - 0.5;
        let across = x * 13.0 + bend * 5.0;
        let ridges = 1.0 - (2.0 * noise(across, y * 5.0 + bend, self.seed + 481) - 1.0).abs();
        let small = fractal(x * 34.0, y * 26.0, self.seed + 482);
        0.62 * ridges + 0.38 * small
    }

    /// Sharp ridges.
    fn mountain(&self, x: f32, layer: i32) -> f32 {
        let near = layer as f32 / 2.0;
        let mut height = 0.0;
        let (mut size, mut weight) = (1.05 + 0.5 * near, 0.60);
        for octave in 0..6 {
            let value = noise(x * size + 5.0, 0.0, self.seed + 495 + 10 * layer + octave);
            height += (1.0 - (2.0 * value - 1.0).abs()) * weight;
            size *= 2.1;
            weight *= 0.42;
        }
        0.58 + 0.24 * near - 0.36 * height
    }

    // A street lamp in falling snow.

    pub(super) fn lamp(&self, x: f32, y: f32) -> Rgb {
        let place = self.between(500, 0.33, 0.67) * self.aspect;
        const HEAD: f32 = 0.42;
        let mut color = self.night_sky(x, y, 1.05);
        color = mix(color, self.fog(), 0.16);
        let ground = |at: f32| 0.835 + 0.020 * (noise(at * 2.0, 0.0, self.seed + 501) - 0.5);
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let row = Pines {
                spacing: 0.075 + 0.055 * near,
                height: 0.24 + 0.24 * near,
                chance: 0.88,
                salt: 502 + 5 * layer,
                gap: Some((place, 0.10 + 0.27 * near)),
            };
            let foot = |at: f32| ground(at) - 0.035 * (1.0 - near);
            let tone = mix(self.fog(), self.dark(), 0.42 + 0.46 * near);
            let lamp = Lit {
                x: place,
                color: rgb(0xFFC873),
                power: 0.30 + 0.35 * near,
                snow: 0.35 + 0.45 * near,
            };
            color = self.lit_pines(color, x, y, foot, row, (tone, &lamp));
            let mist = smooth(0.52, 0.80, y) * 0.24 * (1.0 - near);
            color = mix(color, self.fog(), mist);
        }
        let below = y - ground(x);
        let shade = mix(self.middle, self.top, 0.62);
        let snow = mix(
            mix(self.middle, rgb(0xE6E9FA), 0.42),
            shade,
            0.42 + 0.45 * smooth(0.0, 0.17, below),
        );
        let drift = fractal(x * 3.0, y * 16.0, self.seed + 516) - 0.5;
        let grain = fractal(x * 70.0, y * 170.0, self.seed + 517) - 0.5;
        // Long shadows of the post and the bench fall towards the viewer.
        let snow = scale(snow, 1.0 + 0.50 * drift + 0.12 * grain);
        color = mix(color, snow, self.cover(-below));

        let (dx, dy) = (x - place, y - HEAD);
        let lamp = dx.hypot(dy);
        // The light falls in a cone and makes a pool on the snow.
        let wide = 0.030 + 0.52 * dy.max(0.0);
        let cone = smooth(1.0, 0.0, dx.abs() / wide)
            * smooth(-0.005, 0.03, dy)
            * (-dy.max(0.0) / 0.42).exp();
        color = add(color, FIRE, 0.30 * cone * self.outside(-below));
        let pool = (-(dx / 0.26).powi(2) - ((below - 0.028) / 0.058).powi(2)).exp();
        color = add(color, rgb(0xFFC873), 0.60 * pool * self.cover(-below));
        color = add(
            color,
            FIRE,
            0.55 * (-lamp / 0.060).exp() + 0.20 * (-lamp / 0.22).exp(),
        );

        // Its post and a bench with snow on it.
        let foot = ground(place) + 0.030;
        let up = foot - y;
        let dark = self.dark();
        let post = (dx.abs() - 0.0042 - 0.0070 * (-up / 0.035).exp())
            .max(-up)
            .max(HEAD + 0.022 - y);
        color = mix(color, dark, self.cover(post));
        let ring = boxed(dx, dy - 0.045, 0.0085, 0.0028).min(boxed(dx, dy - 0.022, 0.0110, 0.0025));
        color = mix(color, dark, self.cover(ring));
        let glass = (dx.abs() - 0.0125 + 0.18 * dy).max(dy.abs() - 0.020);
        color = mix(color, rgb(0xFFF2C4), self.cover(glass));
        let frame = ((dx.abs() - 0.0125 + 0.18 * dy).abs() - 0.0012).max(dy.abs() - 0.021);
        color = mix(color, dark, self.cover(frame));
        let hat = (dx.abs() * 0.55 + (-dy - 0.036) * 0.84).max(dy + 0.019);
        color = mix(color, dark, self.cover(hat));
        let white = add(rgb(0xDDE2F6), FIRE, 0.2);
        let cap = ((dx.abs() * 0.55 + (-dy - 0.036) * 0.84).abs() - 0.0022).max(dy + 0.022);
        color = mix(color, white, self.cover(cap));

        let side = if place > self.aspect / 2.0 { -1.0 } else { 1.0 };
        let (bx, by) = ((dx * side) - 0.135, up);
        let mut bench = boxed(bx, by - 0.036, 0.070, 0.0030);
        for (at, half) in [(0.055, 0.0034), (0.068, 0.0034)] {
            bench = bench.min(boxed(bx, by - at, 0.070, half));
        }
        for at in [-0.056, 0.056] {
            bench = bench.min(boxed(bx - at, by - 0.036, 0.0024, 0.037));
        }
        let ground_shadow = boxed(bx - 0.02 - 0.5 * -by.min(0.0), by + 0.014, 0.080, 0.010);
        color = mix(color, scale(color, 0.45), smooth(0.012, 0.0, ground_shadow));
        // The side turned to the lamp shines.
        let planks = add(dark, rgb(0xFFC873), 0.45 * smooth(0.03, -0.07, bx));
        color = mix(color, planks, self.cover(bench));
        for (at, half) in [(0.0745, 0.0032), (0.0418, 0.0030)] {
            color = mix(
                color,
                scale(white, 0.80),
                self.cover(rounded(bx, by - at, 0.071, half, 0.003)),
            );
        }
        // Flakes shine near the lamp.
        let flakes = self.snowflakes(x, y);
        color = add(
            color,
            rgb(0xFFF4DE),
            flakes * (0.38 + 0.9 * (-lamp / 0.20).exp()).min(1.0),
        );
        color
    }
}

/// A standing deer looking to the right, 1 high up to the tips of the antlers.
fn deer_shape(x: f32, up: f32) -> f32 {
    if x.abs() > 0.8 || !(-0.1..1.15).contains(&up) {
        return 1.0;
    }
    let part = |from, to, radius| capsule(x, up, from, to, radius);
    let taper = |from: (f32, f32), to: (f32, f32), start: f32, end: f32| {
        let along = ((x - from.0) * (to.0 - from.0) + (up - from.1) * (to.1 - from.1))
            / ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2));
        part(from, to, start + (end - start) * along.clamp(0.0, 1.0))
    };
    let shapes = [
        // Body, a little higher at the shoulder.
        taper((-0.24, 0.475), (0.12, 0.485), 0.088, 0.100),
        taper((-0.27, 0.455), (-0.20, 0.42), 0.075, 0.070),
        // Neck and head.
        taper((0.14, 0.51), (0.285, 0.70), 0.083, 0.043),
        taper((0.285, 0.715), (0.405, 0.672), 0.040, 0.019),
        taper((0.262, 0.735), (0.200, 0.775), 0.017, 0.006),
        // Legs.
        taper((0.15, 0.44), (0.165, 0.215), 0.042, 0.017),
        taper((0.165, 0.215), (0.155, 0.0), 0.016, 0.012),
        taper((0.085, 0.42), (0.070, 0.21), 0.040, 0.016),
        taper((0.070, 0.21), (0.085, 0.01), 0.015, 0.011),
        taper((-0.27, 0.43), (-0.325, 0.235), 0.060, 0.018),
        taper((-0.325, 0.235), (-0.295, 0.0), 0.017, 0.012),
        taper((-0.205, 0.41), (-0.235, 0.225), 0.052, 0.017),
        taper((-0.235, 0.225), (-0.205, 0.01), 0.016, 0.011),
        // Tail.
        taper((-0.335, 0.49), (-0.375, 0.415), 0.022, 0.010),
        // Antlers.
        taper((0.275, 0.745), (0.215, 0.86), 0.011, 0.009),
        taper((0.215, 0.86), (0.265, 1.00), 0.009, 0.005),
        taper((0.228, 0.835), (0.300, 0.885), 0.008, 0.004),
        taper((0.222, 0.895), (0.165, 0.975), 0.008, 0.004),
        taper((0.297, 0.745), (0.330, 0.855), 0.010, 0.008),
        taper((0.330, 0.855), (0.400, 0.985), 0.008, 0.004),
        taper((0.325, 0.835), (0.395, 0.865), 0.007, 0.004),
        taper((0.348, 0.890), (0.335, 0.975), 0.007, 0.004),
    ];
    // Joins without sharp corners.
    let sum: f32 = shapes[..5].iter().map(|shape| (-shape * 55.0).exp()).sum();
    shapes[5..].iter().copied().fold(-sum.ln() / 55.0, f32::min)
}
