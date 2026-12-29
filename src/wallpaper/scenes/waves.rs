//! Flowing colours and simple shapes.

use super::*;

/// Dark, middle, light and the shine on top.
const SILKS: [[u32; 4]; 5] = [
    [0x2B0F24, 0x9A3155, 0xF0926B, 0xFFE9C9],
    [0x0B1B33, 0x1F5C8F, 0x7CC0DC, 0xECFBFF],
    [0x1B1630, 0x5B4E7E, 0xB6A5D2, 0xF6E9FF],
    [0x0D211F, 0x2B6B5E, 0x9CCB9E, 0xF6FBDD],
    [0x1A1420, 0x6A4C5C, 0xD6A79A, 0xFFF0E2],
];
/// From the back to the front.
const RIBBONS: [[u32; 6]; 5] = [
    [0x101B4B, 0x27409A, 0x5E5CC9, 0xB05CC4, 0xF0718F, 0xFFB36B],
    [0x06283D, 0x0F5470, 0x1C8C92, 0x57BF9B, 0xB8DE92, 0xF7F0B0],
    [0x2A1038, 0x5F1E5A, 0xA02F66, 0xDC5559, 0xF6904F, 0xFFD27A],
    [0x131A2E, 0x27364F, 0x43597A, 0x7489A6, 0xAABBD0, 0xE3EAF2],
    [0x201335, 0x43287A, 0x7647BB, 0xA878E0, 0xD4AEF3, 0xF8E3FB],
];
const DUNES: [[u32; 4]; 4] = [
    [0xF3CBA0, 0xDD9560, 0x9B5234, 0x3B1C1C],
    [0xEBC7C9, 0xC98A9B, 0x7A4A6B, 0x2B1B38],
    [0xD9DDE6, 0x93A3BC, 0x4F6488, 0x1A2540],
    [0xF6D98D, 0xE0A24A, 0xA4602A, 0x3F2114],
];
const GLOWS: [[u32; 5]; 5] = [
    [0x14143A, 0xE0508C, 0x5A6BEB, 0xF7A35C, 0x35C4C8],
    [0xF4EDE6, 0xF3A9A0, 0xA9C8EF, 0xF7D59A, 0xC9B4EA],
    [0x081F26, 0x1E9E8A, 0x2A62A8, 0xA9DF7E, 0x0D4C66],
    [0x230D1E, 0xD63E4B, 0x7D2A86, 0xF79A4C, 0x3F2A8C],
    [0x101418, 0x3E5A78, 0x7A6E9C, 0xA8B6C6, 0x2B4A52],
];
const PAPERS: [[u32; 2]; 3] = [
    [0xCBDDA6, 0x16352B],
    [0xBFDDC8, 0x103A3C],
    [0xDCE0A2, 0x27401F],
];
/// Background and the stripes from the outer one.
const STRIPES: [[u32; 5]; 4] = [
    [0xF3E3C4, 0x5C2E1F, 0xC2471D, 0xE88D2E, 0xF2C14E],
    [0xF1E6CF, 0x1F4E57, 0x3F8E86, 0xE8A33C, 0xC8472B],
    [0x2F1D18, 0xC2471D, 0xE88D2E, 0xF2C14E, 0xF3E3C4],
    [0xEFE0C2, 0x3B2A4A, 0x8C3B4F, 0xD9673B, 0xEFB04A],
];
/// Upper and lower sky, the sun, the land.
const SUNS: [[u32; 4]; 5] = [
    [0xF7D9C0, 0xF2A98B, 0xE4572E, 0x7C2B3B],
    [0xE6ECEA, 0xBFD4D2, 0xF2A65A, 0x3D6469],
    [0x2B2146, 0x7A3E68, 0xFFB46B, 0x1B1530],
    [0xF4ECD8, 0xE7D3AE, 0xD0493A, 0x4A4740],
    [0x16324A, 0x3E7A8C, 0xFBE3A8, 0x0D2030],
];

impl Scene {
    fn choose<const N: usize>(&self, colors: &[[u32; N]]) -> [Rgb; N] {
        colors[(self.random(600) * colors.len() as f32) as usize].map(rgb)
    }

    // A piece of silk with soft folds.

    pub(super) fn silk(&self, x: f32, y: f32) -> Rgb {
        let colors = self.choose(&SILKS);
        let (a, b) = (self.random(601) * 6.0, self.random(602) * 6.0);
        // Every step bends the previous one.
        let (mut u, mut v) = (x * 1.5, y * 1.9);
        for step in 1..4 {
            let size = step as f32;
            let (old_u, old_v) = (u, v);
            u += 0.42 / size * (size * 1.7 * old_v + a + size).sin();
            v += 0.34 / size * (size * 1.9 * old_u + b - size).sin();
        }
        let fold = (4.2 * (u * 0.55 + v)).sin() * 0.5 + 0.5;
        let across = (2.3 * (u - v * 0.4) + a).sin() * 0.5 + 0.5;
        let mut color = mix(colors[0], colors[1], smooth(0.0, 0.65, fold));
        color = mix(
            color,
            colors[2],
            smooth(0.45, 1.0, fold) * (0.35 + 0.65 * across),
        );
        let shine = smooth(0.86, 1.0, fold) * smooth(0.30, 1.0, across);
        color = add(color, colors[3], 0.45 * shine);
        // Threads are seen only up close.
        scale(
            color,
            0.975 + 0.05 * noise(u * 260.0, v * 14.0, self.seed + 603),
        )
    }

    // Wide ribbons over each other.

    pub(super) fn ribbons(&self, x: f32, y: f32) -> Rgb {
        let colors = self.choose(&RIBBONS);
        let across = x / self.aspect;
        let mut color = mix(scale(colors[0], 0.75), colors[1], smooth(0.0, 1.1, y));
        let slope = self.between(611, -0.35, 0.35);
        let phase = self.random(612) * 6.0;
        for (index, tone) in colors.iter().enumerate().skip(1) {
            let layer = index as f32;
            let top = self.ribbon(across, layer, phase) + slope * (across - 0.5);
            let below = y - top;
            // The ribbon in front throws a shadow on this one.
            color = scale(color, 1.0 - 0.34 * (below / 0.075).min(0.0).exp());
            let next = colors[(index + 1).min(5)];
            let body = mix(
                mix(*tone, next, 0.30),
                scale(*tone, 0.62),
                smooth(0.0, 0.42, below),
            );
            let shine =
                (-below.max(0.0) / 0.045).exp() * (0.4 + 0.6 * (3.0 * across + layer).sin().abs());
            let body = add(body, mix(next, [1.0; 3], 0.5), 0.36 * shine);
            color = mix(color, body, self.cover(-below));
        }
        color
    }

    /// Upper edge of a ribbon.
    fn ribbon(&self, across: f32, layer: f32, phase: f32) -> f32 {
        let wave = (across * 3.6 + phase + layer * 0.62).sin();
        let small = (across * 7.9 - phase * 1.7 + layer * 0.95).sin();
        0.02 + 0.155 * layer + 0.115 * wave + 0.040 * small
    }

    // Dunes with a low sun from the side.

    pub(super) fn dunes(&self, x: f32, y: f32) -> Rgb {
        let [sky, light, shade, dark] = self.choose(&DUNES);
        let mut color = mix(mix(light, sky, 0.35), sky, smooth(0.0, 0.55, y));
        let (sx, sy) = (self.between(621, 0.55, 0.85) * self.aspect, 0.26);
        let away = (x - sx).hypot(y - sy);
        color = add(color, [1.0, 0.95, 0.85], 0.45 * (-away / 0.20).exp());
        color = mix(color, mix(sky, [1.0; 3], 0.75), self.cover(away - 0.050));
        const COUNT: i32 = 5;
        for layer in 0..COUNT {
            let near = layer as f32 / (COUNT - 1) as f32;
            let size = 1.5 - 0.75 * near;
            let shift = self.random(622 + layer) * 9.0;
            // A crest divides the bright and the dark slope.
            let wave = |at: f32| {
                let part = at * size + shift;
                (part.sin() + 0.45 * (part * 2.1 + shift).sin()) * (0.030 + 0.060 * near)
            };
            let ridge = 0.42 + 0.44 * near.powf(1.15) - wave(x);
            let below = y - ridge;
            let lean = (wave(x + 0.01) - wave(x - 0.01)) / 0.02;
            let crest = below - 0.55 * (x * size * 0.8 + shift).sin().abs() * (0.08 + 0.18 * near);
            let lit = smooth(0.18, -0.22, lean) * smooth(0.14, -0.06, crest);
            let bend = noise(x * 3.0, y * 7.0, self.seed + 628);
            let ripples = (y * 460.0 - 190.0 * y * near + 26.0 * bend).sin() * 0.035 * near;
            let mut sand = mix(
                mix(shade, dark, 0.30 * near),
                light,
                lit * (1.0 - 0.15 * near),
            );
            sand = scale(sand, 1.0 + ripples * (0.4 + lit));
            sand = mix(sand, dark, 0.40 * near * smooth(0.0, 0.40, below));
            sand = mix(sand, sky, 0.62 * (1.0 - near).powi(2));
            color = mix(color, sand, self.cover(-below));
        }
        color
    }

    // Large lights that blend together.

    pub(super) fn glow(&self, x: f32, y: f32) -> Rgb {
        let colors = self.choose(&GLOWS);
        let bend = 0.16 * (y * 3.0 + self.random(631) * 6.0).sin();
        let lift = 0.12 * (x * 2.4 + self.random(632) * 6.0).cos();
        let (x, y) = (x + bend, y + lift);
        let mut color = colors[0];
        for (index, tone) in colors.iter().enumerate().skip(1) {
            let random = |salt| hash(index as i32, salt, self.seed + 633);
            // Each one has its own part of the screen.
            let cx = ((index as f32 - 0.5) / 4.0 + 0.24 * (random(1) - 0.5)) * self.aspect;
            let cy = 0.15 + 0.70 * random(2);
            let size = 0.42 + 0.26 * random(3);
            let away = ((x - cx) / 1.25).hypot(y - cy) / size;
            color = mix(color, *tone, 0.92 * (-away * away * 1.4).exp());
        }
        scale(
            color,
            1.03 - 0.10 * noise(x * 1.7, y * 1.7, self.seed + 634),
        )
    }

    // Layers of cut paper.

    pub(super) fn paper(&self, x: f32, y: f32) -> Rgb {
        let [light, dark] = self.choose(&PAPERS);
        const COUNT: i32 = 7;
        let edge = |layer: i32| {
            let part = layer as f32 / COUNT as f32;
            let shift = self.random(640 + layer) * 6.3;
            let across = x * (1.7 - 0.5 * part);
            0.02 + 0.98 * part
                + (0.075 + 0.03 * part) * (across + shift).sin()
                + 0.030 * (across * 2.3 + shift * 2.0).sin()
        };
        let fibers = fractal(x * 130.0, y * 130.0, self.seed + 648) - 0.5;
        let mut color = light;
        for layer in 0..=COUNT {
            let below = y - edge(layer);
            let part = layer as f32 / COUNT as f32;
            // Paper lies above the one behind it.
            let shadow =
                0.42 * (below.min(0.0) / 0.045).exp() + 0.25 * (below.min(0.0) / 0.012).exp();
            color = scale(color, 1.0 - shadow * smooth(0.02, 0.0, below));
            let sheet = mix(light, dark, 0.10 + 0.90 * part.powf(0.8));
            let sheet = scale(sheet, 1.06 - 0.22 * smooth(0.0, 0.30, below));
            // A thin light edge where it was cut.
            let sheet = add(sheet, [1.0; 3], 0.20 * smooth(0.0030, 0.0008, below));
            color = mix(color, sheet, self.cover(-below));
        }
        scale(color, 1.0 + 0.07 * fibers)
    }

    // Stripes that turn a corner.

    pub(super) fn stripes(&self, x: f32, y: f32) -> Rgb {
        let colors = self.choose(&STRIPES);
        let mirror = self.random(651) < 0.5;
        let x = if mirror { self.aspect - x } else { x };
        const WIDTH: f32 = 0.072;
        // Straight from the left, a round corner, then down.
        let (cx, cy) = (self.between(652, 0.50, 0.66) * self.aspect, 0.86);
        let away = if x < cx {
            cy - y
        } else if y > cy {
            x - cx
        } else {
            (x - cx).hypot(y - cy)
        };
        let inner = self.between(653, 0.14, 0.26);
        let mut color = colors[0];
        for (index, tone) in colors.iter().enumerate().skip(1) {
            let from = inner + (4 - index) as f32 * (WIDTH + 0.006);
            let inside = (away - from - WIDTH / 2.0).abs() - WIDTH / 2.0;
            color = mix(color, *tone, self.cover(inside));
        }
        let (sx, sy) = (0.20 * self.aspect, 0.0);
        let sun = (x - sx).hypot(y - sy) - 0.0;
        for (index, radius) in [0.30, 0.225, 0.15].into_iter().enumerate() {
            color = mix(color, colors[index + 2], self.cover(sun - radius) * 0.95);
        }
        // Printed on rough paper long ago.
        let grain = fractal(x * 160.0, y * 160.0, self.seed + 655) - 0.5;
        let worn = fractal(x * 4.0, y * 4.0, self.seed + 656) - 0.5;
        scale(color, 1.0 + 0.16 * grain + 0.10 * worn)
    }

    // One large sun.

    pub(super) fn big_sun(&self, x: f32, y: f32) -> Rgb {
        let [upper, lower, sun, land] = self.choose(&SUNS);
        let sky = |y: f32| mix(upper, lower, smooth(0.0, 0.78, y));
        let (cx, cy) = (self.between(661, 0.32, 0.68) * self.aspect, 0.47);
        let radius = self.between(662, 0.17, 0.23);
        let away = (x - cx).hypot(y - cy);
        let mut color = add(sky(y), sun, 0.22 * (-(away - radius).max(0.0) / 0.12).exp());
        let disc = mix(
            sun,
            mix(sun, lower, 0.55),
            smooth(cy - radius, cy + radius, y),
        );
        color = mix(color, disc, self.cover(away - radius));
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let shift = self.random(663 + layer) * 6.0;
            let ridge = 0.68 + 0.13 * near
                - 0.045 * (x * (2.2 - 0.6 * near) + shift).sin()
                - 0.018 * (x * 5.1 + shift).sin();
            let below = y - ridge;
            let tone = mix(mix(lower, land, 0.45), land, near);
            let tone = mix(tone, lower, 0.35 * (1.0 - near) * smooth(0.0, 0.16, below));
            color = mix(color, tone, self.cover(-below));
        }
        color
    }

    // Circles in the sand of a stone garden.

    pub(super) fn rings(&self, x: f32, y: f32) -> Rgb {
        let [light, tone, accent, dark] = self.choose(&SUNS);
        let base = mix(light, tone, 0.35 + 0.35 * y);
        let mut near = f32::MAX;
        let mut stone = (0.0, 0.0, f32::MAX, 0.0, 0);
        for index in 0..3 {
            let random = |salt| hash(index, salt, self.seed + 671);
            let cx = ((index as f32 + 0.25 + 0.5 * random(1)) / 3.0) * self.aspect;
            let cy = 0.22 + 0.56 * random(2);
            let radius = 0.055 + 0.055 * random(3);
            let away = (x - cx).hypot(y - cy);
            if away - radius < near {
                near = away - radius;
                stone = (x - cx, y - cy, away, radius, index);
            }
        }
        let (dx, dy, away, radius, index) = stone;
        // Raked lines, bright on the side of the light.
        let line = (near.max(0.0) / 0.020 * std::f32::consts::TAU).cos();
        let toward = (dx + dy) / away.max(0.001) * 0.7;
        let fade = (-near.max(0.0) / 0.55).exp();
        let grain = fractal(x * 180.0, y * 180.0, self.seed + 675) - 0.5;
        let mut color = scale(base, 1.0 + 0.10 * line * toward * fade + 0.10 * grain);
        let shadow = (x - (x - dx) - 0.022).hypot(dy - 0.026) - radius;
        color = scale(color, 1.0 - 0.45 * smooth(0.030, -0.01, shadow));
        let body = if index == 1 {
            accent
        } else {
            mix(dark, tone, 0.25)
        };
        let ball =
            1.0 + 0.55 * smooth(0.9, -0.9, (dx + dy) / radius) - 0.45 * (away / radius).powi(3);
        let rough = fractal(dx * 40.0, dy * 40.0, self.seed + 676 + index) - 0.5;
        mix(
            color,
            scale(body, ball * (1.0 + 0.35 * rough)),
            self.cover(near),
        )
    }

    // Soft hills with nothing on them.

    pub(super) fn soft_hills(&self, x: f32, y: f32) -> Rgb {
        let [upper, lower, sun, land] = self.choose(&SUNS);
        let mut color = mix(upper, mix(lower, sun, 0.25), smooth(0.05, 0.62, y));
        const COUNT: i32 = 6;
        for layer in 0..COUNT {
            let near = layer as f32 / (COUNT - 1) as f32;
            let rough = noise(x * (0.9 + 0.5 * near) + 3.0, 0.0, self.seed + 681 + layer);
            let ridge = 0.44 + 0.46 * near - 0.24 * (rough - 0.4);
            let below = y - ridge;
            let tone = mix(mix(lower, sun, 0.18), land, 0.15 + 0.85 * near);
            let mist = smooth(0.0, 0.17, below) * 0.55 * (1.0 - 0.8 * near);
            let tone = add(
                mix(tone, lower, mist),
                sun,
                0.16 * (-below.max(0.0) / 0.02).exp(),
            );
            color = mix(color, tone, self.cover(-below));
        }
        color
    }

    // Dots of a printed picture and one that is red.

    pub(super) fn halftone(&self, x: f32, y: f32) -> Rgb {
        const CELL: f32 = 0.0175;
        let (cx, cy) = (self.between(691, 0.36, 0.64) * self.aspect, 0.50);
        let place = |value: f32| ((value / CELL).floor() + 0.5) * CELL;
        let (px, py) = (place(x), place(y));
        const RADIUS: f32 = 0.33;
        let (dx, dy) = ((px - cx) / RADIUS, (py - cy) / RADIUS);
        let away = dx.hypot(dy);
        // A ball lit from the upper left corner over waves of small dots.
        let bright = if away < 1.0 {
            let depth = (1.0 - away * away).sqrt();
            (0.10 + 0.95 * (-0.50 * dx - 0.55 * dy + 0.62 * depth)).clamp(0.05, 1.0)
        } else {
            let wave = (px * 4.0 + 3.0 * (py * 3.0 + self.random(692) * 6.0).sin()).sin();
            0.10 + 0.07 * wave
        };
        let dot = (x - px).hypot(y - py) - CELL * 0.46 * bright.sqrt();
        let mut color = mix(rgb(0x090909), rgb(0x141414), y);
        color = mix(
            color,
            scale([0.96; 3], 0.45 + 0.55 * bright),
            self.cover(dot),
        );
        let (rx, ry) = (
            place(cx + 0.72 * RADIUS * 1.55),
            place(cy - 0.62 * RADIUS * 1.35),
        );
        let red = (x - rx).hypot(y - ry);
        color = add(color, rgb(0xE5202B), 0.35 * (-red / 0.05).exp());
        mix(color, rgb(0xE5202B), self.cover(red - 0.026))
    }
}
