//! What the wallpapers show. All lengths are in heights of the screen, so
//! nothing is stretched on wide ones.

mod dark;
mod forest;
mod lighthouse;
mod nature;
mod pixels;
mod water;
mod waves;
mod woods;

use super::paint::*;
use super::{Daylight, Motif, Sky, Wallpaper};

/// Colours of an evening sky from the top down, and of its light.
const EVENINGS: [[u32; 4]; 6] = [
    [0x1A1B41, 0x5B3A6E, 0xE8927C, 0xFFD9A0],
    [0x0F2233, 0x2F5D73, 0xF2B880, 0xFFE3B0],
    [0x22162E, 0x7A2F55, 0xF0A05A, 0xFFD08A],
    [0x10183A, 0x3C4F8F, 0xC7A6D8, 0xFFE6D0],
    [0x14261F, 0x3F6B57, 0xE9C98B, 0xFFEBB5],
    [0x2A1A2B, 0x8C4A4A, 0xF5B58A, 0xFFE0B8],
];
const MORNINGS: [[u32; 4]; 3] = [
    [0x3D5A80, 0x98A9C9, 0xF7D3BE, 0xFFF0D8],
    [0x47607A, 0xA9B8BF, 0xF9DFB8, 0xFFF3D6],
    [0x4F5482, 0xB79CBF, 0xFBC9B4, 0xFFEAD2],
];
const DAYS: [[u32; 4]; 3] = [
    [0x2E6BA8, 0x77AEDB, 0xDDEDF5, 0xFFFBEA],
    [0x2F7F94, 0x82BFC9, 0xE6F0E4, 0xFFFBE4],
    [0x4470A6, 0x94B4DA, 0xEEE9E6, 0xFFF8E6],
];
const NIGHTS: [[u32; 4]; 3] = [
    [0x070B1C, 0x15213F, 0x33466E, 0xC9D6F2],
    [0x060F17, 0x102C38, 0x2C5560, 0xCFE6E4],
    [0x0D0A1E, 0x241C42, 0x4C4272, 0xD9CFF0],
];
/// Light behind windows and in lanterns.
const FIRE: Rgb = rgb(0xFFB84D);

pub struct Scene {
    motif: Motif,
    weather: Option<Sky>,
    seed: i32,
    height: f32,
    aspect: f32,
    /// Half of a pixel, for smooth edges.
    edge: f32,
    top: Rgb,
    middle: Rgb,
    horizon: Rgb,
    light: Rgb,
    /// How bright the stars are.
    stars_shine: f32,
    lanterns: Vec<Lantern>,
    crown: Vec<(f32, f32, f32)>,
    land: Option<forest::Land>,
}

struct Lantern {
    x: f32,
    y: f32,
    size: f32,
    /// 0 far away, 1 close.
    near: f32,
    lean: f32,
    color: Rgb,
}

impl Scene {
    pub fn new(wallpaper: Wallpaper, width: usize, height: usize) -> Self {
        // Each motif gets its own evening.
        let seed = wallpaper
            .variant
            .wrapping_mul(31)
            .wrapping_add(wallpaper.motif as u32) as i32;
        let random = |salt| hash(salt, 1, seed);
        let (skies, stars_shine): (&[[u32; 4]], f32) = match wallpaper.light {
            Some(Daylight::Morning) => (&MORNINGS, 0.0),
            Some(Daylight::Day) => (&DAYS, 0.0),
            None | Some(Daylight::Evening) => (&EVENINGS, 1.0),
            Some(Daylight::Night) => (&NIGHTS, 1.6),
        };
        let pick = |salt| skies[(random(salt) * skies.len() as f32) as usize];
        // Two skies blended together give many more.
        let (main, other, part) = (pick(1), pick(2), 0.45 * random(3));
        let blend = |index: usize| mix(rgb(main[index]), rgb(other[index]), part);
        let mut scene = Self {
            motif: wallpaper.motif,
            weather: wallpaper.weather,
            seed,
            height: height as f32,
            aspect: width as f32 / height as f32,
            edge: 0.75 / height as f32,
            top: blend(0),
            middle: blend(1),
            horizon: blend(2),
            light: blend(3),
            stars_shine,
            lanterns: Vec::new(),
            crown: Vec::new(),
            land: None,
        };
        match scene.motif {
            Motif::Lanterns => scene.lanterns = scene.all_lanterns(),
            Motif::Meadow => scene.crown = scene.tree_crown(),
            Motif::Forest | Motif::Autumn => {
                scene.make_valley(wallpaper.light, scene.motif == Motif::Autumn);
            }
            _ => {}
        }
        scene
    }

    /// Colour of the point given in pixels.
    pub fn color(&self, x: f32, y: f32) -> Rgb {
        let (x, y) = (x / self.height, y / self.height);
        let color = self.motif_color(x, y);
        match self.weather {
            Some(weather) => self.in_weather(color, x, y, weather),
            None => color,
        }
    }

    fn motif_color(&self, x: f32, y: f32) -> Rgb {
        match self.motif {
            Motif::Deer => self.deer(x, y),
            Motif::Tent => self.tent(x, y),
            Motif::Peaks => self.peaks(x, y),
            Motif::Bridge => self.bridge(x, y),
            Motif::Boat => self.boat(x, y),
            Motif::Lighthouse => self.lighthouse(x, y),
            Motif::Lamp => self.lamp(x, y),
            Motif::Lanterns => self.sky_lanterns(x, y),
            Motif::Meadow => self.meadow(x, y),
            Motif::Silk => self.silk(x, y),
            Motif::Ribbons => self.ribbons(x, y),
            Motif::Dunes => self.dunes(x, y),
            Motif::Glow => self.glow(x, y),
            Motif::Paper => self.paper(x, y),
            Motif::Stripes => self.stripes(x, y),
            Motif::Sun => self.big_sun(x, y),
            Motif::Rings => self.rings(x, y),
            Motif::Hills => self.soft_hills(x, y),
            Motif::Eclipse => self.eclipse(x, y),
            Motif::Galaxy => self.galaxy(x, y),
            Motif::Smoke => self.smoke(x, y),
            Motif::Forest | Motif::Autumn => self.valley(x, y),
            Motif::Lake => self.lake(x, y),
            Motif::Aurora => self.aurora(x, y),
            Motif::Sea => self.sea(x, y),
            Motif::Clouds => self.little_clouds(x, y),
            Motif::Grid => self.grid(x, y),
            Motif::Halftone => self.halftone(x, y),
            Motif::PixelCity => self.pixel_city(x, y),
            Motif::PixelHills => self.pixel_hills(x, y),
        }
    }

    /// The same place in a bad weather.
    fn in_weather(&self, color: Rgb, x: f32, y: f32, weather: Sky) -> Rgb {
        let grey = 0.30 * color[0] + 0.55 * color[1] + 0.15 * color[2];
        let dull = |part| mix(color, [grey * 0.94, grey * 0.98, grey * 1.04], part);
        let heavy = fractal(x * 1.6 + 2.0, y * 3.4, self.seed + 900);
        // Low clouds over the upper part.
        let clouds = |color, power: f32| {
            let part = smooth(0.62, 0.05, y) * smooth(0.25, 0.70, heavy) * power;
            mix(color, [grey * 0.55 + 0.20; 3], part)
        };
        match weather {
            Sky::Clear | Sky::Partly => color,
            Sky::Cloudy => clouds(dull(0.40), 0.60),
            Sky::Fog => {
                let part = 0.30 + 0.45 * smooth(0.15, 0.85, y) * (0.5 + heavy);
                mix(dull(0.5), mix(self.fog(), [0.72; 3], 0.45), part.min(0.8))
            }
            Sky::Rain | Sky::Storm => {
                let dark = if weather == Sky::Storm { 0.55 } else { 0.75 };
                let color = scale(clouds(dull(0.55), 0.75), dark);
                add(color, rgb(0xC8D8EA), self.rain(x, y))
            }
            Sky::Snow => {
                let color = mix(clouds(dull(0.45), 0.55), [0.80, 0.84, 0.92], 0.12);
                add(color, [1.0; 3], self.snowflakes(x, y) * 1.4)
            }
        }
    }

    /// Slanted streaks, larger ones are closer.
    fn rain(&self, x: f32, y: f32) -> f32 {
        let mut light: f32 = 0.0;
        for (wide, tall, power, salt) in [(0.008, 0.09, 0.12, 910), (0.019, 0.17, 0.22, 915)] {
            let x = x + y * 0.12;
            let column = (x / wide).floor() as i32;
            let shift = hash(column, 0, self.seed + salt);
            let row = (y / tall + shift).floor() as i32;
            let random = |index| hash(column, row, self.seed + salt + index);
            if random(1) < 0.55 {
                continue;
            }
            let along = (y / tall + shift).fract();
            let away = (x / wide - column as f32 - 0.2 - 0.6 * random(2)).abs() * wide;
            let length = 0.3 + 0.4 * random(3);
            let streak = smooth(0.0, length, along) * (1.0 - smooth(length, length + 0.03, along));
            light = light.max(streak * (1.0 - smooth(0.0004, 0.0013, away)) * power);
        }
        light
    }

    /// Always the same random number for the same `salt`.
    fn random(&self, salt: i32) -> f32 {
        hash(salt, 1, self.seed)
    }

    fn between(&self, salt: i32, from: f32, to: f32) -> f32 {
        from + (to - from) * self.random(salt)
    }

    /// How much of the pixel a shape covers when its edge is this far.
    /// The distance is negative inside.
    fn cover(&self, distance: f32) -> f32 {
        1.0 - smooth(-self.edge, self.edge, distance)
    }

    fn outside(&self, distance: f32) -> f32 {
        1.0 - self.cover(distance)
    }

    fn sky(&self, x: f32, y: f32, horizon: f32) -> Rgb {
        let part = (y / horizon).clamp(0.0, 1.0);
        let mut color = mix(self.top, self.middle, smooth(0.0, 0.62, part));
        color = mix(color, self.horizon, smooth(0.45, 1.0, part));
        color = add(
            color,
            rgb(0xFFF6E0),
            self.stars_shine.min(1.0)
                * self.stars(x, y)
                * (1.0 - part).powf(3.0 - self.stars_shine),
        );
        // Long thin clouds.
        let cloud = fractal(x * 1.3 + 3.0, y * 9.0, self.seed + 5);
        let cloud = smooth(0.52, 0.80, cloud) * smooth(0.15, 0.7, part);
        mix(color, mix(self.horizon, self.light, 0.5), cloud * 0.45)
    }

    fn stars(&self, x: f32, y: f32) -> f32 {
        const CELL: f32 = 0.035;
        let (column, row) = ((x / CELL).floor() as i32, (y / CELL).floor() as i32);
        let random = |salt| hash(column, row, self.seed + salt);
        if random(40) < 0.6 {
            return 0.0;
        }
        let dx = x - (column as f32 + 0.2 + 0.6 * random(41)) * CELL;
        let dy = y - (row as f32 + 0.2 + 0.6 * random(42)) * CELL;
        let size = 0.0007 + 0.0011 * random(43).powi(3);
        (1.0 - smooth(size * 0.4, size * 1.7, dx.hypot(dy))) * (0.3 + 0.7 * random(44))
    }

    fn moon(&self, color: Rgb, x: f32, y: f32) -> Rgb {
        let side = if self.random(10) < 0.5 { 0.10 } else { 0.62 };
        let cx = (side + 0.28 * self.random(11)) * self.aspect;
        let cy = self.between(12, 0.14, 0.27);
        let radius = self.between(13, 0.030, 0.055);
        let distance = (x - cx).hypot(y - cy);
        let color = add(color, self.light, 0.30 * (-distance / 0.13).exp());
        // Part of it hides in a shadow of the same size.
        let shift = radius * self.between(14, 0.35, 1.6);
        let shadow = (x - cx + shift).hypot(y - cy + shift * 0.35);
        let lit = self.cover(distance - radius) * self.outside(shadow - radius);
        mix(color, rgb(0xFFF4DC), lit)
    }

    /// Silhouettes close to the viewer.
    fn dark(&self) -> Rgb {
        scale(self.top, 0.42)
    }

    fn fog(&self) -> Rgb {
        mix(self.horizon, mix(self.middle, self.light, 0.5), 0.45)
    }

    /// The sky of a motif lit by a lamp is darker than the others.
    fn night_sky(&self, x: f32, y: f32, horizon: f32) -> Rgb {
        mix(self.sky(x, y, horizon), scale(self.top, 0.75), 0.42)
    }

    fn low_sun(&self, color: Rgb, x: f32, y: f32, at: (f32, f32), radius: f32) -> Rgb {
        let distance = (x - at.0).hypot(y - at.1);
        let color = add(color, self.light, 0.50 * (-distance / 0.16).exp());
        let sun = mix(self.light, [1.0; 3], 0.45);
        mix(
            color,
            sun,
            1.0 - smooth(radius - 0.002, radius + 0.002, distance),
        )
    }

    /// Hills that fade into mist with distance.
    fn misty_hills(&self, color: Rgb, x: f32, y: f32, first: f32, last: f32) -> Rgb {
        const COUNT: i32 = 4;
        let mut color = color;
        for layer in 0..COUNT {
            let near = layer as f32 / (COUNT - 1) as f32;
            let rough = fractal(x * (1.0 + near) + 8.0, 0.0, self.seed + 300 + layer);
            let ridge = first + (last - first) * near - 0.26 * (rough - 0.45);
            let rock = mix(self.fog(), scale(self.top, 0.75), 0.16 + 0.55 * near);
            let mist = smooth(ridge, ridge + 0.15, y) * 0.8 * (1.0 - 0.5 * near);
            color = mix(color, mix(rock, self.fog(), mist), self.cover(ridge - y));
        }
        color
    }

    /// A row of pines on the ground at height `ground`.
    fn pines(&self, x: f32, y: f32, ground: impl Fn(f32) -> f32, row: Pines) -> f32 {
        let cell = (x / row.spacing).floor() as i32;
        let mut covered: f32 = 0.0;
        for cell in cell - 1..=cell + 1 {
            let random = |salt| hash(cell, salt, self.seed + row.salt);
            let middle = (cell as f32 + 0.2 + 0.6 * random(2)) * row.spacing;
            if random(3) > row.chance
                || row.gap.is_some_and(|(at, half)| (middle - at).abs() < half)
            {
                continue;
            }
            let height = row.height * (0.5 + 0.5 * random(1));
            let part = (ground(middle) + 0.004 - y) / height;
            if !(0.0..1.0).contains(&part) {
                continue;
            }
            // Branches get wider down to the next tier, then start again.
            let tier = (part * 6.0).fract();
            let half = 0.24 * height * (1.0 - part) * (0.62 + 0.38 * (1.0 - tier));
            covered = covered.max(self.cover((x - middle).abs() - half));
        }
        covered
    }

    /// Pines with single branches, light from one side and shadows between
    /// the tiers.
    fn lit_pines(
        &self,
        color: Rgb,
        x: f32,
        y: f32,
        ground: impl Fn(f32) -> f32,
        row: Pines,
        (tone, lit): (Rgb, &Lit),
    ) -> Rgb {
        let cell = (x / row.spacing).floor() as i32;
        let mut color = color;
        for cell in cell - 1..=cell + 1 {
            let random = |salt| hash(cell, salt, self.seed + row.salt);
            let middle = (cell as f32 + 0.2 + 0.6 * random(2)) * row.spacing;
            if random(3) > row.chance
                || row.gap.is_some_and(|(at, half)| (middle - at).abs() < half)
            {
                continue;
            }
            let height = row.height * (0.5 + 0.5 * random(1));
            let foot = ground(middle) + 0.004;
            let trunk = (x - middle).abs() - 0.020 * height;
            let trunk = trunk.max(y - foot).max(foot - 0.10 * height - y);
            color = mix(color, scale(tone, 0.55), self.cover(trunk));
            // The branches end a little above the ground.
            let part = (foot - 0.05 * height - y) / (0.95 * height);
            let across = x - middle;
            let tiers = 7.0 + 4.0 * random(4);
            // They hang down to the sides and every one is a bit different.
            let hang = across.abs() / height * 1.1;
            let place = (part + hang) * tiers + 0.35 * noise(across / height * 14.0, 0.0, cell);
            let along = 1.0 - place.fract();
            let index = place.floor() as i32 * 2 + i32::from(across > 0.0);
            let ragged = 0.80 + 0.35 * hash(index, cell, self.seed + row.salt + 7);
            let needles = fractal(x * 90.0 / height * 0.25, y * 34.0 / height * 0.25, cell) - 0.5;
            let half = 0.215 * height * (1.0 - part).powf(0.9);
            let half = half * ragged * (0.55 + 0.45 * along) + 0.030 * height * needles;
            if !(-0.02..1.0).contains(&part) || half <= 0.0 {
                continue;
            }
            let covered = self.cover(across.abs() - half);
            if covered == 0.0 {
                continue;
            }
            // Dark under the tier above, light at the ends of the branches.
            let side = if lit.x > middle { 1.0 } else { -1.0 };
            let turned = 0.5 + 0.5 * (across / half * side).clamp(-1.0, 1.0);
            let far = (-(lit.x - middle).abs() / 0.55).exp();
            let relief = 0.55 + 0.55 * along + 0.50 * needles;
            let mut leaf = scale(tone, relief * (0.75 + 0.35 * turned));
            let shine = lit.power * far * turned * turned * smooth(0.2, 1.0, along);
            leaf = add(leaf, lit.color, shine * (0.7 + needles));
            // Snow lies in patches, not on every branch.
            let patch = noise(across / height * 22.0, part * 26.0, cell + 50);
            let white = smooth(0.55, 1.05, 0.55 * along + 0.75 * patch + 0.5 * needles);
            let white = lit.snow * white * (0.35 + 0.65 * turned);
            leaf = mix(leaf, mix(self.middle, [0.90, 0.92, 1.0], 0.55), white);
            color = mix(color, leaf, covered);
        }
        color
    }

    fn snowflakes(&self, x: f32, y: f32) -> f32 {
        let mut light: f32 = 0.0;
        for (cell, size, power, salt) in [
            (0.045, 0.0016, 0.55, 80),
            (0.085, 0.0032, 0.50, 85),
            (0.200, 0.0075, 0.30, 90),
        ] {
            let (column, row) = ((x / cell).floor() as i32, (y / cell).floor() as i32);
            let random = |index| hash(column, row, self.seed + salt + index);
            let dx = x - (column as f32 + 0.1 + 0.8 * random(0)) * cell;
            let dy = y - (row as f32 + 0.1 + 0.8 * random(1)) * cell;
            let size = size * (0.6 + 0.6 * random(2));
            light = light.max((1.0 - smooth(size * 0.3, size, dx.hypot(dy))) * power);
        }
        light
    }

    // Lanterns in the sky.

    fn all_lanterns(&self) -> Vec<Lantern> {
        let count = 16 + (self.random(100) * 16.0) as i32;
        let slope = self.between(101, -0.30, 0.30);
        let colors = [0xFFB14A, 0xFF9540, 0xFFC76B, 0xFF7F50];
        let mut lanterns: Vec<Lantern> = (0..count)
            .map(|index| {
                let random = |salt| hash(index, salt, self.seed + 102);
                let near = random(1).powf(2.2);
                // Even steps with a little disorder leave no large holes.
                let x = (index as f32 * 0.618_034 + self.random(103)).fract();
                Lantern {
                    x: x * self.aspect,
                    y: 0.08 + 0.62 * random(2) + slope * (x - 0.5) * (1.0 - near),
                    size: 0.012 + 0.062 * near,
                    near,
                    lean: (random(3) - 0.5) * 0.35,
                    color: rgb(colors[(random(4) * colors.len() as f32) as usize]),
                }
            })
            .collect();
        lanterns.sort_by(|a, b| a.near.total_cmp(&b.near));
        lanterns
    }

    fn sky_lanterns(&self, x: f32, y: f32) -> Rgb {
        let mut color = self.sky(x, y, 0.95);
        // Later in the evening than the other pictures.
        color = mix(color, scale(self.top, 0.8), 0.45);
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let rough = fractal(x * (1.0 + near) + 4.0, 0.0, self.seed + 110 + layer);
            let ridge = 0.80 + 0.09 * near - 0.24 * (rough - 0.45);
            let hill = mix(self.middle, scale(self.top, 0.45), 0.45 + 0.55 * near);
            let mut ground = mix(hill, self.horizon, 0.18 * (1.0 - near));
            // Windows of a sleeping town.
            const CELL: f32 = 0.020;
            let (column, row) = ((x / CELL).floor() as i32, (y / CELL).floor() as i32);
            let random = |salt| hash(column, row, self.seed + 120 + salt + 10 * layer);
            let crowd = smooth(0.50, 0.72, noise(x * 3.0, 0.0, self.seed + 119 + layer));
            if layer < 2 && y - ridge > 0.012 && random(0) < 0.30 * crowd {
                let dx = x - (column as f32 + 0.3 + 0.4 * random(1)) * CELL;
                let dy = y - (row as f32 + 0.3 + 0.4 * random(2)) * CELL;
                let window = (1.0 - smooth(0.0010, 0.0028, dx.hypot(dy))) * 0.9;
                ground = add(ground, FIRE, window + 0.25 * (-dx.hypot(dy) / 0.004).exp());
            }
            color = mix(color, ground, self.cover(ridge - y));
        }
        for lantern in &self.lanterns {
            color = self.lantern(color, x, y, lantern);
        }
        color
    }

    fn lantern(&self, color: Rgb, x: f32, y: f32, lantern: &Lantern) -> Rgb {
        let size = lantern.size;
        let (dx, dy) = ((x - lantern.x) / size, (y - lantern.y) / size);
        let distance = dx.hypot(dy);
        if distance > 7.0 {
            return color;
        }
        let strength = 0.55 + 0.45 * lantern.near;
        let halo = 0.42 * strength * ((-distance / 1.5).exp() - (-7.0f32 / 1.5).exp());
        let color = add(color, lantern.color, halo);
        // Turned a little by the wind.
        let (across, down) = (dx - dy * lantern.lean, dy + dx * lantern.lean);
        // Paper bag: round at the top, narrower at the bottom.
        let half = 0.62 - 0.16 * smooth(-0.2, 1.0, down);
        let paper = rounded(across, down, half, 0.88, 0.30);
        let inside = smooth(1.0, -0.8, down);
        let mut light = mix(rgb(0xFFF3C4), lantern.color, smooth(0.0, 0.75, inside));
        light = mix(light, scale(lantern.color, 0.62), smooth(0.65, 1.0, inside));
        // Thin ribs of the frame.
        let rib = smooth(
            0.05,
            0.0,
            ((across / half * 1.5).fract().abs() - 0.5).abs() * 0.8,
        );
        light = scale(light, 1.0 - 0.12 * rib);
        let rim = rounded(across, down - 0.86, half * 0.92, 0.055, 0.03);
        let color = mix(color, light, self.cover(paper * size) * strength);
        mix(
            color,
            scale(lantern.color, 0.35),
            self.cover(rim * size) * strength,
        )
    }

    // Meadow with an old tree.

    /// Balls of leaves: their middles and radii.
    fn tree_crown(&self) -> Vec<(f32, f32, f32)> {
        let size = self.between(131, 0.85, 1.10);
        let middle = self.tree_x();
        let count = 13;
        (0..count)
            .map(|index| {
                let random = |salt| hash(index, salt, self.seed + 132);
                let angle = index as f32 / count as f32 * std::f32::consts::TAU;
                let away = 0.6 + 0.4 * random(1);
                let x = middle + size * 0.21 * away * angle.cos();
                let y = 0.44 + size * 0.115 * away * angle.sin();
                (x, y, size * (0.075 + 0.045 * random(2)))
            })
            .chain([(middle, 0.43, size * 0.15)])
            .collect()
    }

    fn tree_x(&self) -> f32 {
        let side = if self.random(133) < 0.5 { 0.14 } else { 0.62 };
        (side + 0.24 * self.random(134)) * self.aspect
    }

    fn meadow_ridge(&self, x: f32) -> f32 {
        let hump = (-((x - self.tree_x()) / 0.55).powi(2)).exp();
        0.80 - 0.055 * hump - 0.03 * noise(x * 2.0, 0.0, self.seed + 135)
    }

    fn meadow(&self, x: f32, y: f32) -> Rgb {
        let mut color = self.moon(self.sky(x, y, 0.80), x, y);
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let rough = noise(x * (1.3 + near) + 7.0, 0.0, self.seed + 136 + layer);
            let ridge = 0.64 + 0.08 * near - 0.12 * (rough - 0.5);
            let hill = mix(self.horizon, self.middle, 0.30 + 0.45 * near);
            // Mist lies between the hills.
            let mist = smooth(ridge, ridge + 0.13, y) * 0.55;
            let hill = mix(hill, mix(self.horizon, self.light, 0.4), mist);
            color = mix(color, hill, self.cover(ridge - y));
        }
        let dark = scale(self.top, 0.50);
        color = mix(color, dark, self.tree(x, y));
        let ridge = self.meadow_ridge(x);
        let ground = mix(scale(self.middle, 0.42), dark, smooth(0.0, 0.10, y - ridge));
        color = mix(color, ground, self.cover(ridge - y));
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let grass = Blades {
                ground: self.meadow_ridge(x) + 0.02 + 0.19 * near,
                height: 0.030 + 0.13 * near,
                spacing: 0.006 + 0.005 * near,
                salt: 140 + 5 * layer,
            };
            let tone = mix(scale(self.middle, 0.40), scale(self.top, 0.28), near);
            color = mix(color, tone, self.grass(x, y, &grass));
            color = self.fireflies(color, x, y, layer);
        }
        color
    }

    fn tree(&self, x: f32, y: f32) -> f32 {
        let middle = self.tree_x();
        let foot = self.meadow_ridge(middle) + 0.02;
        if (x - middle).abs() > 0.45 || y > foot {
            return 0.0;
        }
        // The trunk gets wider at the ground.
        let up = foot - y;
        let bend = 0.012 * (up * 14.0 + self.random(137) * 6.0).sin();
        let half = 0.013 + 0.030 * (-up / 0.035).exp();
        let trunk = ((x - middle - bend).abs() - half).max(0.42 - y);
        // Leaves make the edge of the crown rough.
        let leaves = 0.030 * (fractal(x * 26.0, y * 26.0, self.seed + 138) - 0.5);
        let crown = self
            .crown
            .iter()
            .map(|(cx, cy, radius)| (x - cx).hypot((y - cy) * 1.1) - radius)
            .fold(f32::MAX, f32::min);
        self.cover(trunk.min(crown + leaves))
    }

    fn grass(&self, x: f32, y: f32, grass: &Blades) -> f32 {
        if y > grass.ground {
            return 1.0;
        }
        let mut covered: f32 = 0.0;
        let cell = (x / grass.spacing).floor() as i32;
        for cell in cell - 5..=cell + 5 {
            let random = |salt| hash(cell, salt, self.seed + grass.salt);
            let height = grass.height * (0.35 + 0.65 * random(1));
            let part = (grass.ground - y) / height;
            if part > 1.0 {
                continue;
            }
            let lean = (random(2) - 0.35) * height * 0.55 * part * part;
            let middle = (cell as f32 + random(3)) * grass.spacing + lean;
            let half = grass.spacing * 0.42 * (1.0 - part);
            covered = covered.max(self.cover((x - middle).abs() - half));
        }
        covered
    }

    fn fireflies(&self, color: Rgb, x: f32, y: f32, layer: i32) -> Rgb {
        let cell = 0.11 + 0.05 * layer as f32;
        let (column, row) = ((x / cell).floor() as i32, (y / cell).floor() as i32);
        let mut color = color;
        for (column, row) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (column + a, row + b))) {
            let random = |salt| hash(column, row, self.seed + 160 + 7 * layer + salt);
            let cy = (row as f32 + random(1)) * cell;
            // They stay low over the grass.
            if random(0) > 0.50 * smooth(0.52, 0.80, cy) {
                continue;
            }
            let distance = (x - (column as f32 + random(2)) * cell).hypot(y - cy);
            let size = 0.0016 + 0.0016 * random(3) + 0.0008 * layer as f32;
            let power = 0.45 + 0.55 * random(4);
            color = add(
                color,
                rgb(0xFFE07A),
                0.50 * power * (-distance / (size * 4.5)).exp(),
            );
            let spark = 1.0 - smooth(size * 0.5, size, distance);
            color = mix(color, rgb(0xFFF7C8), spark * power);
        }
        color
    }
}

/// Light that falls on trees.
struct Lit {
    /// Where it comes from.
    x: f32,
    color: Rgb,
    power: f32,
    /// How much snow lies on the branches.
    snow: f32,
}

/// A row of grass.
struct Blades {
    /// Where it grows from.
    ground: f32,
    height: f32,
    spacing: f32,
    salt: i32,
}

struct Pines {
    spacing: f32,
    height: f32,
    /// How many of the places have a tree.
    chance: f32,
    salt: i32,
    /// Middle and half of the width of a place without trees.
    gap: Option<(f32, f32)>,
}

/// Distance from the edge of a rectangle around the origin, negative inside.
fn boxed(x: f32, y: f32, half_width: f32, half_height: f32) -> f32 {
    let (dx, dy) = (x.abs() - half_width, y.abs() - half_height);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
}

fn rounded(x: f32, y: f32, half_width: f32, half_height: f32, radius: f32) -> f32 {
    boxed(x, y, half_width - radius, half_height - radius) - radius
}

/// Distance from a thick line with round ends.
fn capsule(x: f32, y: f32, from: (f32, f32), to: (f32, f32), radius: f32) -> f32 {
    let (ax, ay) = (x - from.0, y - from.1);
    let (bx, by) = (to.0 - from.0, to.1 - from.1);
    let along = ((ax * bx + ay * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    (ax - bx * along).hypot(ay - by * along) - radius
}

fn scale(color: Rgb, by: f32) -> Rgb {
    color.map(|part| part * by)
}
