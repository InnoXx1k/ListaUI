//! A valley with a river between wooded mountains, in summer and in autumn.
//! Unlike the other motifs it is a real landscape: every pixel looks along its
//! own ray until it meets a tree, the ground or the water.

use super::*;

type Vector = [f32; 3];

/// The ground, counted once for the whole picture.
pub struct Land {
    /// Its height and how much the place is wooded.
    ground: Vec<[f32; 2]>,
    /// Direction to the sun as it is seen, and as it lights the trees. The
    /// light from the side shows their shapes better.
    sun: Vector,
    light: Vector,
    autumn: bool,
    /// How strong the sun is.
    power: f32,
}

const COLUMNS: usize = 900;
const ROWS: usize = 640;
/// Distance between two known heights.
const STEP: f32 = 0.08;
const LEFT: f32 = -36.0;
const CAMERA: f32 = 1.75;
/// The tallest tree.
const TALLEST: f32 = 0.31;
const TREE_CELL: f32 = 0.115;

struct Tree {
    /// Of its surface over the ground.
    height: f32,
    /// The same from 0 at the ground to 1 at the top of the tree.
    part: f32,
    /// Random number of the tree, for its colour.
    pick: f32,
}

impl Land {
    fn new(scene: &Scene, daylight: Option<Daylight>, autumn: bool) -> Self {
        let mut ground = vec![[0.0; 2]; COLUMNS * ROWS];
        let threads = std::thread::available_parallelism().map_or(1, |count| count.get());
        let rows = ROWS.div_ceil(threads);
        std::thread::scope(|scope| {
            for (part, places) in ground.chunks_mut(rows * COLUMNS).enumerate() {
                scope.spawn(move || {
                    for (index, place) in places.iter_mut().enumerate() {
                        let x = LEFT + (index % COLUMNS) as f32 * STEP;
                        let z = (part * rows + index / COLUMNS) as f32 * STEP;
                        let height = scene.terrain(x, z);
                        *place = [height, scene.woods(x, z, height)];
                    }
                });
            }
        });
        let side = scene.between(1001, -0.30, 0.02) * scene.aspect;
        let power = match daylight {
            Some(Daylight::Night) => 0.22,
            Some(Daylight::Evening) => 0.75,
            _ => 1.0,
        };
        Self {
            ground,
            sun: unit([side, 0.13, 1.25]),
            light: unit([-0.85, 0.48, 0.30]),
            autumn,
            power,
        }
    }

    fn ground(&self, x: f32, z: f32) -> f32 {
        self.place(x, z)[0]
    }

    fn place(&self, x: f32, z: f32) -> [f32; 2] {
        let column = ((x - LEFT) / STEP).clamp(0.0, (COLUMNS - 2) as f32);
        let row = (z / STEP).clamp(0.0, (ROWS - 2) as f32);
        let (across, down) = (column.fract(), row.fract());
        let index = row as usize * COLUMNS + column as usize;
        std::array::from_fn(|part| {
            let line = |index: usize| {
                let left = self.ground[index][part];
                left + (self.ground[index + 1][part] - left) * across
            };
            let near = line(index);
            near + (line(index + COLUMNS) - near) * down
        })
    }
}

impl Scene {
    /// The motif has its own colours when they do not follow the time.
    pub(super) fn make_valley(&mut self, daylight: Option<Daylight>, autumn: bool) {
        if daylight.is_none() {
            let colors = if autumn {
                [0x5F87A8, 0xC9C6C4, 0xFFDDB0, 0xFFC98A]
            } else {
                [0x5F9CB0, 0xB9D6C6, 0xF8EBC4, 0xFFE3A6]
            };
            [self.top, self.middle, self.horizon, self.light] = colors.map(rgb);
        }
        self.land = Some(Land::new(self, daylight, autumn));
    }

    pub(super) fn valley(&self, x: f32, y: f32) -> Rgb {
        let land = self.land.as_ref().unwrap();
        let ray = unit([x - self.aspect / 2.0, 0.47 - y, 1.25]);
        let color = self.look(land, [0.0, CAMERA, 0.0], ray, true);
        if land.autumn {
            self.hill_with_fox(land, color, x, y)
        } else {
            color
        }
    }

    /// Mountains around a winding river.
    fn terrain(&self, x: f32, z: f32) -> f32 {
        let turn = self.between(1002, 0.0, 6.0);
        let river = 0.9 * (z * 0.33 + turn).sin() * smooth(1.0, 9.0, z) + 0.05 * z;
        let away = (x - river).abs();
        let slopes = smooth(0.35, 5.0 + 0.10 * z, away);
        let big = fractal(x * 0.16 + 40.0, z * 0.16, self.seed + 1003);
        // Sharp crests with smaller ones on their sides.
        let (mut ridges, mut size, mut weight) = (0.0, 0.24, 0.55);
        for octave in 0..5 {
            let (u, v) = (x * size + 0.6 * big, z * size + 0.4 * x * size);
            let crest = 1.0 - (2.0 * noise(u + 9.0, v, self.seed + 1080 + octave) - 1.0).abs();
            ridges += crest * crest * weight;
            size *= 2.1;
            weight *= 0.45;
        }
        let small = fractal(x * 0.9 + 20.0, z * 0.9, self.seed + 1005) - 0.5;
        let tall = 1.0 + 0.17 * z;
        // The end of the valley is closed by the highest ones.
        let end = smooth(26.0, 44.0, z) * 2.6 * (0.4 * big + 0.8 * ridges);
        -0.10
            + slopes * (0.15 + tall * (0.9 * big * big + 0.95 * ridges * big))
            + 0.30 * small * slopes
            + end
    }

    /// Meadows, banks and the highest rocks are free.
    fn woods(&self, x: f32, z: f32, ground: f32) -> f32 {
        let woods = fractal(x * 0.7 + 5.0, z * 0.7, self.seed + 1006);
        smooth(0.36, 0.43, woods) * smooth(0.03, 0.12, ground) * smooth(6.5, 4.0, ground)
    }

    /// The highest of the trees around the place.
    fn tree_at(&self, land: &Land, x: f32, z: f32, grown: f32) -> Tree {
        let mut best = Tree {
            height: 0.0,
            part: 0.0,
            pick: 0.0,
        };
        if grown < 0.15 {
            return best;
        }
        let (column, row) = (
            (x / TREE_CELL).floor() as i32,
            (z / TREE_CELL).floor() as i32,
        );
        for (column, row) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (column + a, row + b))) {
            let random = |salt| hash(column, row, self.seed + 1010 + salt);
            let dx = x - (column as f32 + random(0)) * TREE_CELL;
            let dz = z - (row as f32 + random(1)) * TREE_CELL;
            let pick = random(3);
            let size = (0.55 + 0.45 * random(2)) * grown;
            // In autumn most of them have round crowns.
            let pine = pick < if land.autumn { 0.22 } else { 0.80 };
            let (tall, wide) = if pine {
                (TALLEST * size, 0.064 * (0.6 + 0.4 * size))
            } else {
                (0.66 * TALLEST * size, 0.088 * (0.5 + 0.5 * size))
            };
            let away = dx.hypot(dz) / wide;
            if away >= 1.0 || tall <= best.height {
                continue;
            }
            let part = if pine {
                // Tiers of branches.
                (1.0 - away) + 0.05 * (away * 26.0 + 6.0 * pick).sin() * away
            } else {
                // Boughs that stand out of the crown.
                let bough = noise(dx * 42.0 + 90.0 * pick, dz * 42.0, self.seed + 1019);
                0.25 + 0.75 * (1.0 - away * away).sqrt() * (0.72 + 0.45 * bough)
            };
            if part * tall > best.height {
                best = Tree {
                    height: part * tall,
                    part,
                    pick,
                };
            }
        }
        best
    }

    fn surface(&self, land: &Land, x: f32, z: f32) -> f32 {
        let [ground, grown] = land.place(x, z);
        let tree = self.tree_at(land, x, z, grown);
        if tree.height == 0.0 {
            return ground;
        }
        let leaves = noise(x * 120.0, z * 120.0, self.seed + 1020) - 0.5;
        ground + tree.height * (1.0 + 0.15 * leaves)
    }

    fn look(&self, land: &Land, from: Vector, ray: Vector, reflects: bool) -> Rgb {
        const FAR: f32 = 48.0;
        let sky = self.air(land, ray);
        let at = |t: f32| std::array::from_fn::<f32, 3, _>(|axis| from[axis] + ray[axis] * t);
        // Where the ray meets the water.
        let water = if ray[1] < 0.0 {
            -from[1] / ray[1]
        } else {
            f32::MAX
        };
        let mut t = if reflects { 1.1 } else { 0.05 };
        let mut before = t;
        let mut hit = false;
        for _ in 0..420 {
            let [x, height, z] = at(t);
            if t > FAR || t > water || (height > 16.0 && ray[1] > 0.0) {
                break;
            }
            let mut over = height - land.ground(x, z) - TALLEST;
            if over < 0.0 {
                over = height - self.surface(land, x, z);
                if over < 0.0 {
                    hit = true;
                    break;
                }
                over *= 0.35;
            } else {
                over = over * 0.25 + 0.01;
            }
            before = t;
            t += over.clamp(0.0022 * t, 1.5);
        }
        if !hit {
            if water > FAR {
                return sky;
            }
            return self.water(land, at(water), water, ray, sky, reflects);
        }
        for _ in 0..5 {
            let middle = (before + t) / 2.0;
            let [x, height, z] = at(middle);
            if height < self.surface(land, x, z) {
                t = middle;
            } else {
                before = middle;
            }
        }
        let color = self.lit_place(land, at(t), t, ray);
        self.haze(land, color, sky, from, ray, t)
    }

    fn lit_place(&self, land: &Land, [x, height, z]: Vector, t: f32, ray: Vector) -> Rgb {
        let [ground, grown] = land.place(x, z);
        let tree = self.tree_at(land, x, z, grown);
        // Smaller details than a pixel would only make noise.
        let step = 0.004 + 0.0012 * t;
        let slope =
            |dx, dz| self.surface(land, x + dx, z + dz) - self.surface(land, x - dx, z - dz);
        let normal = unit([-slope(step, 0.0), 2.0 * step, -slope(0.0, step)]);
        // Shadows of the hills and of the nearest trees.
        let mut shine: f32 = 1.0;
        for index in 1..14 {
            let far = 0.02 * 1.55f32.powi(index);
            let [dx, dy, dz] = land.light.map(|part| part * far);
            let top = if index < 7 {
                self.surface(land, x + dx, z + dz)
            } else {
                land.ground(x + dx, z + dz) + 0.5 * TALLEST
            };
            shine = shine.min(1.0 - (top - height - dy) / (0.25 * far + 0.01));
        }
        let shine = shine.clamp(0.0, 1.0);
        let grass = fractal(x * 24.0, z * 24.0, self.seed + 1021);
        let patch = fractal(x * 1.4, z * 1.4, self.seed + 1022);
        let tone = if tree.height > 0.02 {
            let tones: &[u32] = if land.autumn {
                &[
                    0x2F4A2C, 0x3B5230, 0xC24A17, 0xDB6A1C, 0xE88C22, 0xE9A92F, 0xB43A18, 0xD9791F,
                    0x8F8A2C,
                ]
            } else {
                &[
                    0x1F4A2C, 0x27552F, 0x2E5F33, 0x1B4231, 0x356A35, 0x2A5A3A, 0x4F7F35, 0x6C9440,
                ]
            };
            let place = tree.pick * tones.len() as f32;
            let tone = rgb(tones[place as usize % tones.len()]);
            // Every bunch of leaves is a little different.
            let bunch = fractal(
                x * 60.0 + height * 45.0,
                z * 60.0 - height * 45.0,
                self.seed + 1027,
            );
            scale(tone, (0.80 + 0.45 * place.fract()) * (0.45 + 1.1 * bunch))
        } else {
            let (green, dry) = if land.autumn {
                (rgb(0x9A7B35), rgb(0xC58B3E))
            } else {
                (rgb(0x5F8A3C), rgb(0x8FA64E))
            };
            let meadow = scale(
                mix(green, dry, smooth(0.3, 0.7, patch)),
                0.45 + 0.6 * grass + 0.35 * patch,
            );
            // Rocks high up and stones at the water.
            let cracks = fractal(
                x * 5.0 + height * 9.0,
                z * 5.0 - height * 7.0,
                self.seed + 1028,
            );
            let rock = scale(rgb(0x8A8580), 0.35 + 1.2 * cracks);
            let snow = smooth(5.2, 6.6, height + 2.0 * cracks) * smooth(0.30, 0.75, normal[1]);
            let rock = mix(rock, [0.95, 0.97, 1.0], snow);
            let steep = smooth(0.72, 0.50, normal[1]);
            let bare = smooth(3.8, 5.6, ground + patch) + smooth(0.05, 0.01, ground) + steep;
            mix(meadow, rock, bare.min(1.0))
        };
        let open = if tree.height > 0.02 {
            0.22 + 0.78 * smooth(0.10, 0.95, tree.part)
        } else {
            0.85
        };
        let facing = dot(normal, land.light);
        let direct = smooth(-0.25, 1.0, facing) * shine * land.power;
        // Leaves let some of the light through.
        let through = dot(ray, land.sun).max(0.0).powi(4) * open * shine * land.power;
        let above = 0.5 + 0.5 * normal[1];
        let shade = mix(self.top, self.middle, 0.45);
        std::array::from_fn(|part| {
            let light = 1.95 * direct * self.light[part]
                + 0.60 * through * self.light[part]
                + 0.62 * above * shade[part] * (0.35 + 0.65 * land.power);
            soft(tone[part] * light * open)
        })
    }

    /// Air between the viewer and the place, thicker in the valleys.
    fn haze(&self, land: &Land, color: Rgb, sky: Rgb, from: Vector, ray: Vector, t: f32) -> Rgb {
        const THIN: f32 = 1.6;
        let rise = if ray[1].abs() < 0.001 { 0.001 } else { ray[1] };
        let low = (-from[1] * THIN).exp() * (1.0 - (-t * rise * THIN).exp()) / (rise * THIN);
        let wisps = fractal(
            (from[0] + ray[0] * t) * 0.5,
            (from[2] + ray[2] * t) * 0.5,
            self.seed + 1023,
        );
        let mist = 0.30 * low.max(0.0) * (0.35 + 1.3 * wisps) * smooth(3.0, 9.0, t);
        let part = 1.0 - (-(t * 0.030).powf(1.35) - mist).exp();
        let toward = dot(ray, land.sun).max(0.0).powi(6);
        let air = mix(mix(self.middle, self.horizon, 0.45), sky, 0.35);
        mix(color, mix(air, self.light, 0.40 * toward), part)
    }

    fn water(
        &self,
        land: &Land,
        [x, _, z]: Vector,
        t: f32,
        ray: Vector,
        sky: Rgb,
        reflects: bool,
    ) -> Rgb {
        if !reflects {
            return sky;
        }
        let wave = |salt| fractal(x * 7.0, z * 2.6, self.seed + 1024 + salt) - 0.5;
        let calm = 0.045 / (1.0 + 0.12 * t);
        let normal = unit([wave(0) * calm, 1.0, wave(9) * calm]);
        let into = 2.0 * dot(ray, normal);
        let up = std::array::from_fn(|axis| ray[axis] - normal[axis] * into);
        let mirrored = self.look(land, [x, 0.004, z], unit(up), false);
        let deep = mix(scale(self.top, 0.30), rgb(0x1D3A3C), 0.5);
        let shallow = (1.0 - dot(ray, normal).abs()).powi(3);
        let color = mix(deep, mirrored, 0.30 + 0.62 * shallow);
        self.haze(land, color, sky, [0.0, CAMERA, 0.0], ray, t)
    }

    /// The sky in this direction with the sun and clouds.
    fn air(&self, land: &Land, ray: Vector) -> Rgb {
        let up = ray[1].max(0.0);
        let mut color = mix(self.horizon, self.middle, smooth(0.0, 0.17, up));
        color = mix(color, self.top, smooth(0.10, 0.46, up));
        let (across, along) = (ray[0] / ray[2].max(0.1), up / ray[2].max(0.1));
        if self.stars_shine > 1.0 {
            color = add(color, [1.0; 3], self.stars(across + 3.0, along) * up.sqrt());
        }
        let near = dot(ray, land.sun).max(0.0);
        // Clouds in long rows, with light edges towards the sun.
        let puffs = |lift: f32| {
            let height = along + 0.10 + lift;
            fractal(
                across * 1.1 / height * 0.35 + 9.0,
                1.3 / height,
                self.seed + 1025,
            )
        };
        let cloud = smooth(0.50, 0.74, puffs(0.0)) * smooth(0.02, 0.14, up);
        let lit = smooth(-0.10, 0.12, puffs(0.0) - puffs(-0.012) + 0.02);
        let white = mix(
            self.middle,
            mix(self.light, [1.0; 3], 0.45),
            0.35 + 0.65 * lit,
        );
        color = mix(color, white, 0.70 * cloud);
        color = add(
            color,
            self.light,
            0.42 * near.powi(24) + 0.40 * near.powi(420),
        );
        let disc = smooth(0.99972, 0.99982, near);
        mix(color, mix(self.light, [1.0; 3], 0.75), disc)
    }

    /// Grass at the feet of the viewer, where the fox sits.
    fn hill_with_fox(&self, land: &Land, color: Rgb, x: f32, y: f32) -> Rgb {
        let middle = self.between(1030, 0.66, 0.76) * self.aspect;
        let ridge = |at: f32| {
            let hump = (-((at - middle) / 0.62).powi(2)).exp();
            1.02 - 0.17 * hump - 0.012 * noise(at * 5.0, 0.0, self.seed + 1031)
        };
        if y < 0.55 {
            return color;
        }
        const SIZE: f32 = 0.185;
        let foot = ridge(middle) + 0.012;
        let light = 0.25 + 0.75 * land.power;
        let place = ((x - middle) / SIZE, (foot - y) / SIZE);
        let mut color = self.fox(color, place, SIZE, light);
        const COUNT: i32 = 9;
        for layer in 0..COUNT {
            let near = layer as f32 / (COUNT - 1) as f32;
            let grass = Blades {
                ground: ridge(x) + 0.006 + 0.15 * near.powf(1.2),
                height: 0.022 + 0.045 * near,
                spacing: 0.0034 + 0.0030 * near,
                salt: 1035 + 5 * layer,
            };
            let covered = self.grass(x, y, &grass);
            let tip = smooth(-0.3, 1.0, (grass.ground - y) / grass.height);
            let patch = fractal(x * 9.0, near * 4.0, self.seed + 1090);
            let blade = hash((x / grass.spacing) as i32, layer, self.seed + 1091);
            let tone = mix(rgb(0x7A6A28), rgb(0xD09A3C), 0.6 * patch + 0.4 * blade);
            let tone = scale(tone, (0.35 + 0.75 * tip) * (1.0 - 0.35 * near) * light);
            let tone = add(
                tone,
                self.light,
                0.30 * tip * tip * (1.0 - 0.6 * near) * light,
            );
            color = mix(color, tone, covered);
            color = self.fallen_leaves(color, x, y, grass.ground, layer, light);
        }
        color
    }
}

impl Scene {
    /// Some leaves lie in the grass in front of the row.
    fn fallen_leaves(
        &self,
        color: Rgb,
        x: f32,
        y: f32,
        ground: f32,
        layer: i32,
        light: f32,
    ) -> Rgb {
        const CELL: f32 = 0.055;
        let column = (x / CELL).floor() as i32;
        let random = |salt| hash(column, layer, self.seed + 1100 + salt);
        if random(0) > 0.45 {
            return color;
        }
        let dx = x - (column as f32 + 0.25 + 0.5 * random(1)) * CELL;
        let dy = y - ground + 0.030 * random(2) - 0.006;
        let size = 0.0050 + 0.0006 * layer as f32;
        let turn = 0.8 + 1.5 * random(3);
        let across = dx * turn.cos() + dy * turn.sin();
        let along = dy * turn.cos() - dx * turn.sin();
        // Two arcs that meet at both ends.
        let shape = (across.abs() + size * 0.75).hypot(along) - size * 1.25;
        let tone = mix(rgb(0xC8481C), rgb(0xF0B040), random(4));
        let half = if across > 0.0 { 1.0 } else { 0.78 };
        mix(color, scale(tone, half * light), self.cover(shape))
    }
}

/// The brightest places keep their colour.
fn soft(value: f32) -> f32 {
    1.0 - (-1.35 * value).exp()
}

fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(vector: Vector) -> Vector {
    let length = dot(vector, vector).sqrt();
    vector.map(|part| part / length)
}

/// Distance from a line that is thicker at one end.
fn taper(at: (f32, f32), from: (f32, f32, f32), to: (f32, f32, f32)) -> f32 {
    let (ax, ay) = (at.0 - from.0, at.1 - from.1);
    let (bx, by) = (to.0 - from.0, to.1 - from.1);
    let along = ((ax * bx + ay * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    (ax - bx * along).hypot(ay - by * along) - from.2 - (to.2 - from.2) * along
}

/// Joins two shapes without a corner between them.
fn joined(a: f32, b: f32, round: f32) -> f32 {
    let part = (0.5 + 0.5 * (b - a) / round).clamp(0.0, 1.0);
    b + (a - b) * part - round * part * (1.0 - part)
}

impl Scene {
    /// Sitting and looking to the left; the place is in heights of the fox
    /// from its feet up.
    fn fox(&self, color: Rgb, (x, y): (f32, f32), size: f32, light: f32) -> Rgb {
        if !(-0.6..1.2).contains(&x) || !(-0.2..1.25).contains(&y) {
            return color;
        }
        // The fur makes all edges a little rough.
        let fur = 0.020 * (fractal(x * 26.0 + y * 9.0, y * 22.0, self.seed + 1060) - 0.5);
        let at = (x, y);
        let tail = [
            ((0.30, 0.10, 0.06), (0.52, 0.07, 0.095)),
            ((0.52, 0.07, 0.095), (0.72, 0.16, 0.105)),
            ((0.72, 0.16, 0.105), (0.84, 0.38, 0.015)),
        ];
        let tail = tail.iter().map(|(from, to)| taper(at, *from, *to));
        let tail = tail.fold(f32::MAX, |a, b| joined(a, b, 0.04)) + fur;
        let back = taper(at, (0.19, 0.20, 0.205), (0.02, 0.60, 0.115));
        let chest = taper(at, (-0.03, 0.62, 0.10), (0.02, 0.34, 0.12));
        let head = taper(at, (-0.03, 0.80, 0.108), (-0.09, 0.785, 0.088));
        let nose = taper(at, (-0.10, 0.775, 0.070), (-0.255, 0.735, 0.022));
        let body = joined(joined(back, chest, 0.08), head, 0.07);
        let body = joined(body, nose, 0.035) + fur;
        let leg = |shift: f32| {
            let upper = taper(
                at,
                (-0.02 + shift, 0.42, 0.070),
                (-0.055 + shift, 0.05, 0.034),
            );
            let paw = taper(
                at,
                (-0.055 + shift, 0.025, 0.034),
                (-0.105 + shift, 0.018, 0.027),
            );
            joined(upper, paw, 0.02)
        };
        let hind = taper(at, (0.20, 0.028, 0.040), (0.02, 0.020, 0.030));
        let ear =
            |shift: f32, lean: f32| taper(at, (shift, 0.875, 0.052), (shift + lean, 1.03, 0.006));
        let orange = rgb(0xD9682A);
        let cream = rgb(0xF6E3CB);
        let dark = rgb(0x3A2119);
        let mut result = color;
        let mut paint = |shape: f32, tone: Rgb, round: f32, rim: f32| {
            let covered = self.cover(shape * size);
            if covered == 0.0 {
                return;
            }
            // Rounded towards the edges, the light comes from the left.
            let hair = fractal(x * 40.0 + y * 25.0, y * 60.0, self.seed + 1061) - 0.5;
            let edge = smooth(-0.10, 0.0, shape);
            let side = smooth(0.45, -0.25, x - round);
            let shade = 0.62 + 0.40 * side - 0.18 * edge + 0.28 * hair;
            let rim = rim * smooth(-0.030, -0.004, shape) * (0.25 + 0.75 * side);
            let tone = scale(tone, shade * light);
            let tone = add(tone, self.light, 0.55 * rim * light);
            result = mix(result, tone, covered);
        };
        let tip = smooth(0.80, 0.90, x + fur + 0.8 * (y - 0.12));
        paint(tail, mix(orange, scale(cream, 1.15), tip), 0.75, 1.0);
        paint(ear(0.035, 0.035), scale(dark, 1.2), 0.0, 0.4);
        paint(leg(0.075) + fur, scale(dark, 1.1), 0.0, 0.4);
        // White under the chin, on the cheek and on the chest.
        let line = -0.02 - 0.10 * smooth(0.60, 0.30, y);
        let front = smooth(0.03, -0.02, x - line + 2.0 * fur) * smooth(0.30, 0.42, y);
        let front = front * smooth(0.74, 0.69, y);
        let cheek = smooth(0.765, 0.735, y + 0.25 * (x + 0.10) + fur) * smooth(0.02, -0.04, x);
        let white = (front + cheek * smooth(0.62, 0.68, y)).min(1.0);
        paint(body, mix(orange, cream, white), 0.0, 1.0);
        paint(hind + fur, scale(orange, 0.85), 0.0, 0.0);
        let low = smooth(0.30, 0.18, y);
        paint(leg(0.0) + fur, mix(orange, dark, low), 0.0, 0.0);
        paint(ear(-0.055, -0.015), orange, 0.0, 1.0);
        let inside = ear(-0.062, -0.013) + 0.028;
        paint(inside, scale(cream, 0.75), 0.0, 0.0);
        let tip = ear(-0.055, -0.015).max(0.975 - y);
        paint(tip, dark, 0.0, 0.4);
        let eye = (x + 0.118).hypot((y - 0.812) * 1.4) - 0.0150;
        paint(eye, scale(dark, 0.5), 0.0, 0.0);
        let snout = (x + 0.268).hypot(y - 0.745) - 0.020;
        paint(snout, scale(dark, 0.6), 0.0, 0.0);
        result
    }
}
