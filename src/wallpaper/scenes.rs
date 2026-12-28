//! What the wallpapers show. All lengths are in heights of the screen, so
//! nothing is stretched on wide ones.

use super::paint::*;
use super::{Motif, Wallpaper};

/// Colours of an evening sky from the top down, and of its light.
const EVENINGS: [[u32; 4]; 6] = [
    [0x1A1B41, 0x5B3A6E, 0xE8927C, 0xFFD9A0],
    [0x0F2233, 0x2F5D73, 0xF2B880, 0xFFE3B0],
    [0x22162E, 0x7A2F55, 0xF0A05A, 0xFFD08A],
    [0x10183A, 0x3C4F8F, 0xC7A6D8, 0xFFE6D0],
    [0x14261F, 0x3F6B57, 0xE9C98B, 0xFFEBB5],
    [0x2A1A2B, 0x8C4A4A, 0xF5B58A, 0xFFE0B8],
];
/// Light behind windows and in lanterns.
const FIRE: Rgb = rgb(0xFFB84D);

pub struct Scene {
    motif: Motif,
    seed: i32,
    height: f32,
    aspect: f32,
    /// Half of a pixel, for smooth edges.
    edge: f32,
    top: Rgb,
    middle: Rgb,
    horizon: Rgb,
    light: Rgb,
    houses: Vec<House>,
    lanterns: Vec<Lantern>,
    crown: Vec<(f32, f32, f32)>,
}

struct House {
    x: f32,
    ground: f32,
    size: f32,
    /// Which hill it stands on.
    layer: i32,
    wide: f32,
    windows: i32,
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
        let pick = |salt| EVENINGS[(random(salt) * EVENINGS.len() as f32) as usize];
        // Two evenings blended together give many more.
        let (main, other, part) = (pick(1), pick(2), 0.45 * random(3));
        let blend = |index: usize| mix(rgb(main[index]), rgb(other[index]), part);
        let mut scene = Self {
            motif: wallpaper.motif,
            seed,
            height: height as f32,
            aspect: width as f32 / height as f32,
            edge: 0.75 / height as f32,
            top: blend(0),
            middle: blend(1),
            horizon: blend(2),
            light: blend(3),
            houses: Vec::new(),
            lanterns: Vec::new(),
            crown: Vec::new(),
        };
        match scene.motif {
            Motif::Cabin => scene.houses = vec![scene.cabin_house()],
            Motif::Village => scene.houses = scene.village_houses(),
            Motif::Lanterns => scene.lanterns = scene.all_lanterns(),
            Motif::Meadow => scene.crown = scene.tree_crown(),
        }
        scene
    }

    /// Colour of the point given in pixels.
    pub fn color(&self, x: f32, y: f32) -> Rgb {
        let (x, y) = (x / self.height, y / self.height);
        match self.motif {
            Motif::Cabin => self.cabin(x, y),
            Motif::Village => self.village(x, y),
            Motif::Lanterns => self.sky_lanterns(x, y),
            Motif::Meadow => self.meadow(x, y),
        }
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
            self.stars(x, y) * (1.0 - part).powi(2),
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

    /// Draws the house, its lights and the snow on its roof.
    fn house(
        &self,
        color: Rgb,
        x: f32,
        y: f32,
        house: &House,
        walls: Rgb,
        snow: Option<Rgb>,
    ) -> Rgb {
        let size = house.size;
        let (across, up) = ((x - house.x) / size, (house.ground - y) / size);
        let half = house.wide / 2.0;
        let shape = |distance: f32| self.cover(distance * size);
        if across.abs() > half + 0.6 || !(-0.6..2.2).contains(&up) {
            return color;
        }
        let mut color = color;
        // Chimney.
        let chimney = boxed(across - half * 0.5, up - 0.95, 0.055, 0.22);
        color = mix(color, scale(walls, 0.6), shape(chimney));
        // Walls go a little under the ground, which is not flat.
        let body = boxed(across, up - 0.22, half, 0.38);
        let planks = 0.93 + 0.07 * ((up * 26.0).sin() * 0.5 + 0.5);
        color = mix(color, scale(walls, planks), shape(body));
        let windows = house.windows;
        for index in 0..windows {
            let step = house.wide / windows as f32;
            let at = -half + step * (index as f32 + 0.5);
            let window = boxed(across - at, up - 0.31, 0.10, 0.12);
            let glass = mix(
                FIRE,
                rgb(0xFFF0C0),
                smooth(0.16, 0.0, (across - at).hypot(up - 0.27)),
            );
            color = mix(color, glass, shape(window));
            let cross = (across - at).abs().min((up - 0.32).abs()) - 0.009;
            color = mix(color, scale(walls, 0.7), shape(cross.max(window)));
        }
        // Gable roof that reaches over the walls.
        let slope = 0.95;
        let line = |lift: f32| (up - 0.58 - lift) + (across.abs() - half - 0.10) * slope;
        let roof = (line(0.0) / (1.0 + slope * slope).sqrt()).max(0.55 - up);
        color = mix(color, scale(walls, 0.55), shape(roof));
        let attic = across.hypot(up - 0.58 - half * 0.42) - 0.075;
        color = mix(color, FIRE, shape(attic) * 0.95);
        if let Some(snow) = snow {
            let cap = (line(0.075) / (1.0 + slope * slope).sqrt()).max(-roof - 0.02);
            color = mix(color, snow, shape(cap.max(0.53 - up)));
        }
        color
    }

    /// Warm light around the windows.
    fn glow(&self, color: Rgb, x: f32, y: f32, house: &House) -> Rgb {
        let distance = (x - house.x).hypot((y - house.ground + 0.25 * house.size) * 1.3);
        add(color, FIRE, 0.42 * (-distance / (house.size * 0.85)).exp())
    }

    fn smoke(&self, color: Rgb, x: f32, y: f32, house: &House) -> Rgb {
        let up = (house.ground - 1.15 * house.size - y) / house.size;
        if up < 0.0 {
            return color;
        }
        let wind = self.between(16, -0.5, 0.5);
        let wave = 0.10 * (up * 3.1 + self.random(17) * 6.0).sin() * up.min(1.0);
        let middle = house.x + house.size * (house.wide * 0.25 + wave + wind * up * up * 0.25);
        let width = house.size * (0.035 + 0.09 * up);
        let part = (x - middle) / width;
        let puffs = 0.5 + 0.5 * fractal(x * 22.0, y * 22.0, self.seed + 18);
        let power = (-part * part).exp() * (-up * 0.55).exp() * puffs * 0.42;
        mix(color, mix(self.horizon, [1.0; 3], 0.45), power)
    }

    // Cabin by the lake.

    fn shore(&self) -> f32 {
        self.between(20, 0.60, 0.70)
    }

    fn cabin_house(&self) -> House {
        House {
            x: self.between(21, 0.22, 0.78) * self.aspect,
            ground: self.shore() - 0.018,
            size: self.between(22, 0.12, 0.17),
            layer: 0,
            wide: self.between(23, 1.0, 1.5),
            windows: 2 + (self.random(24) * 1.6) as i32,
        }
    }

    fn cabin(&self, x: f32, y: f32) -> Rgb {
        let shore = self.shore();
        let mut color = if y < shore {
            self.lakeside(x, y)
        } else {
            // The lake mirrors the other shore, more restless closer to us.
            let depth = y - shore;
            let wave = fractal(x * 5.0, depth * 90.0 / (1.0 + depth * 5.0), self.seed + 25) - 0.5;
            let mirrored = self.lakeside(x + wave * (0.006 + 0.12 * depth), shore - depth * 0.92);
            let water = mix(mirrored, self.top, 0.22 + 0.55 * depth);
            add(water, self.horizon, 0.10 * smooth(0.10, 0.32, wave))
        };
        // Reeds in the corners close to us.
        let side = if self.random(26) < 0.5 {
            x
        } else {
            self.aspect - x
        };
        let other = self.aspect - side;
        let tall = 0.34 * (-side / 0.30).exp() + 0.20 * (-other / 0.22).exp();
        color = mix(color, scale(self.top, 0.35), self.reeds(x, y, tall));
        color
    }

    fn lakeside(&self, x: f32, y: f32) -> Rgb {
        let shore = self.shore();
        let house = &self.houses[0];
        let mut color = self.moon(self.sky(x, y, shore), x, y);
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let rough = fractal(x * (1.1 + near) + 9.0, 0.0, self.seed + 27 + layer);
            let tall = self.between(30 + layer, 0.26, 0.40) * (1.0 - 0.55 * near);
            let ridge = shore + 0.02 - tall * (rough * 1.25 - 0.10).max(0.05);
            let rock = mix(self.horizon, scale(self.top, 0.8), 0.42 + 0.40 * near);
            // Haze over the water.
            let haze = smooth(ridge, shore + 0.02, y) * 0.35 * (1.0 - near * 0.6);
            color = mix(color, mix(rock, self.horizon, haze), self.cover(ridge - y));
        }
        color = self.smoke(color, x, y, house);
        let bank = |x: f32| shore - 0.012 - 0.022 * noise(x * 3.0, 0.0, self.seed + 33);
        let forest = scale(self.top, 0.62);
        let row = Pines {
            spacing: 0.052,
            height: 0.20,
            chance: 0.75,
            salt: 34,
            gap: Some((house.x, house.size * 0.85)),
        };
        color = mix(color, forest, self.pines(x, y, bank, row));
        color = self.glow(color, x, y, house);
        color = self.house(color, x, y, house, rgb(0x3A2420), None);
        let grass = mix(
            scale(self.top, 0.45),
            FIRE,
            0.30 * (-(x - house.x).abs() / 0.10).exp(),
        );
        mix(color, grass, self.cover(bank(x) - y))
    }

    fn reeds(&self, x: f32, y: f32, tall: f32) -> f32 {
        const SPACING: f32 = 0.011;
        let mut covered: f32 = 0.0;
        let cell = (x / SPACING).floor() as i32;
        for cell in cell - 5..=cell + 5 {
            let random = |salt| hash(cell, salt, self.seed + 35);
            let height = tall * (0.35 + 0.65 * random(1));
            let part = (1.0 - y) / height.max(0.001);
            if !(0.0..1.0).contains(&part) {
                continue;
            }
            let lean = (random(2) - 0.5) * 0.09 * part * part;
            let middle = (cell as f32 + random(3)) * SPACING + lean;
            let mut half = 0.0022 * (1.0 - part);
            // Some carry a brown head.
            if random(4) < 0.3 && (0.80..0.95).contains(&part) {
                half = 0.0042;
            }
            covered = covered.max(self.cover((x - middle).abs() - half));
        }
        covered
    }

    // Village under snow.

    fn snow_ridge(&self, x: f32, layer: i32) -> f32 {
        let base = [0.58, 0.70, 0.86][layer as usize];
        let bend = self.between(50 + layer, 0.8, 1.6);
        let wave = noise(
            x * bend + self.random(53 + layer) * 20.0,
            0.0,
            self.seed + 56 + layer,
        );
        base - 0.17 * (wave - 0.5)
    }

    fn village_houses(&self) -> Vec<House> {
        let mut houses = Vec::new();
        for (layer, count, size) in [(1, 5, 0.075), (2, 3, 0.125)] {
            let count = count + (self.random(60 + layer) * 3.0) as i32;
            let step = self.aspect / count as f32;
            for index in 0..count {
                let random = |salt| hash(index, salt + 10 * layer, self.seed + 61);
                // Empty places let the hills rest.
                if random(0) < 0.18 {
                    continue;
                }
                let x = (index as f32 + 0.25 + 0.5 * random(1)) * step;
                houses.push(House {
                    x,
                    ground: self.snow_ridge(x, layer) + 0.012,
                    size: size * (0.8 + 0.4 * random(2)),
                    layer,
                    wide: 0.85 + 0.6 * random(3),
                    windows: 1 + (random(4) * 2.0) as i32,
                });
            }
        }
        houses
    }

    fn village(&self, x: f32, y: f32) -> Rgb {
        let mut color = self.moon(self.sky(x, y, 0.62), x, y);
        let white = mix(self.middle, rgb(0xF2F4FF), 0.70);
        for layer in 0..3 {
            let near = layer as f32 / 2.0;
            let ridge = |x: f32| self.snow_ridge(x, layer);
            let row = Pines {
                spacing: 0.030 + 0.045 * near,
                height: 0.055 + 0.11 * near,
                chance: 0.42,
                salt: 70 + layer,
                gap: None,
            };
            let forest = mix(scale(self.top, 0.75), self.horizon, 0.30 * (1.0 - near));
            color = mix(color, forest, self.pines(x, y, ridge, row));
            let here = self.houses.iter().filter(|house| house.layer == layer);
            for house in here.clone() {
                color = self.smoke(color, x, y, house);
                color = self.glow(color, x, y, house);
                let walls = [0x4A2F2A, 0x5A3B2C, 0x3C2A33];
                let walls = rgb(walls[(house.wide * 100.0) as usize % walls.len()]);
                color = self.house(color, x, y, house, walls, Some(white));
            }
            let below = y - ridge(x);
            let shade = mix(self.middle, self.top, 0.35);
            let mut snow = mix(white, shade, smooth(0.0, 0.34, below) * 0.80);
            snow = mix(snow, self.horizon, 0.40 * (1.0 - near));
            // Light from the windows falls on the snow.
            for house in here {
                let distance = ((x - house.x) / 1.3).hypot((y - house.ground) * 2.6);
                snow = mix(snow, FIRE, 0.55 * (-distance / (house.size * 0.45)).exp());
            }
            color = mix(color, snow, self.cover(-below));
        }
        add(color, [1.0; 3], self.snowflakes(x, y))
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

fn scale(color: Rgb, by: f32) -> Rgb {
    color.map(|part| part * by)
}
