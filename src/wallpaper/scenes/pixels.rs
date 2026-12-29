//! Pictures made of large pixels. Everything is counted in them.

use super::*;

/// Height of the picture in pixels.
const ROWS: f32 = 180.0;

impl Scene {
    /// Column and row of the pixel, and the number of columns.
    fn pixel(&self, x: f32, y: f32) -> (i32, i32, i32) {
        let columns = (self.aspect * ROWS).ceil() as i32;
        ((x * ROWS) as i32, (y * ROWS) as i32, columns)
    }

    // A city by the water in the evening.

    pub(super) fn pixel_city(&self, x: f32, y: f32) -> Rgb {
        const SHORE: i32 = 128;
        let (column, row, columns) = self.pixel(x, y);
        if row < SHORE {
            return self.city_above(column, row, columns);
        }
        // The water repeats the city in broken lines.
        let below = row - SHORE;
        let shift = hash(row, 1, self.seed + 1101) * (2.0 + below as f32 * 0.12);
        let shift = if (row + column / 9) % 3 == 0 {
            shift as i32
        } else {
            0
        };
        let mirror = (SHORE - 1 - below * 2).max(0);
        let color = self.city_above(column + shift, mirror, columns);
        let color = mix(color, rgb(0x4A1766), 0.42);
        let spark = hash(column / 5, row, self.seed + 1102) > 0.965;
        if spark {
            mix(color, rgb(0xFFB3D1), 0.6)
        } else {
            color
        }
    }

    fn city_above(&self, column: i32, row: i32, columns: i32) -> Rgb {
        const SKY: [u32; 8] = [
            0x2A1052, 0x43176B, 0x6A1F80, 0x992C8B, 0xC94090, 0xEE6393, 0xFF8E9B, 0xFFBDA6,
        ];
        // Bands of the sky meet in a checkered pattern.
        let level = row as f32 / 128.0 * 7.6;
        let odd = (column + row) % 2 == 0;
        let level = level + if odd { 0.25 } else { -0.25 };
        let mut color = rgb(SKY[(level.max(0.0) as usize).min(7)]);
        if row < 60 && hash(column, row, self.seed + 1103) > 0.9965 {
            color = rgb(0xFFE3F2);
        }
        let middle = (columns as f32 * self.between(1104, 0.35, 0.65)) as i32;
        let (dx, dy) = (column - middle, row - 82);
        if dx * dx + dy * dy < 34 * 34 {
            // The lower part of the sun is cut by lines.
            let cut = dy > 2 && (dy - 2) % 8 < dy / 8;
            if !cut {
                color = mix(rgb(0xFFF1A8), rgb(0xFF7AA0), (dy + 34) as f32 / 68.0);
            }
        }
        // Clouds of a few rows.
        for index in 0..7 {
            let random = |salt| hash(index, salt, self.seed + 1105);
            let left = (random(1) * columns as f32) as i32 - 20;
            let top = 16 + (random(2) * 62.0) as i32;
            for (line, (from, length)) in [(12, 18), (5, 38), (0, 52)].into_iter().enumerate() {
                let start = left + from + (random(3 + line as i32) * 6.0) as i32;
                let rows = top + line as i32 * 2..top + line as i32 * 2 + 2;
                if rows.contains(&row) && (start..start + length).contains(&column) {
                    color = mix(color, rgb(0xFFD0DC), 0.55);
                }
            }
        }
        for layer in 0..3 {
            if let Some(tone) = self.house(column, row, layer) {
                color = tone;
            }
        }
        color
    }

    /// Colour of a building of this layer, if there is one.
    fn house(&self, column: i32, row: i32, layer: i32) -> Option<Rgb> {
        const WALLS: [u32; 3] = [0xA63D8F, 0x5F1F78, 0x2A0F4A];
        const SHADES: [u32; 3] = [0x8E3185, 0x4B1768, 0x1D0A38];
        let wide = 15 + 6 * layer;
        let place = column + 7 * layer;
        let lot = place.div_euclid(wide);
        let inside = place.rem_euclid(wide);
        let random = |salt| hash(lot, salt, self.seed + 1120 + 10 * layer);
        let width = wide - (random(1) * 4.0) as i32;
        if inside >= width {
            return None;
        }
        let tall = 20.0 + 52.0 * random(2).powf(1.4) + 7.0 * (2 - layer) as f32;
        let top = 128 - tall as i32;
        // Some have a mast or a step on the roof.
        let mast = random(3) > 0.6 && inside == width / 2 && row >= top - 9;
        let step = random(4) > 0.5 && (3..width - 3).contains(&inside) && row >= top - 4;
        if row < top && !mast && !step {
            return None;
        }
        if mast && row == top - 9 {
            return Some(rgb(0xFF4D6D));
        }
        let wall = if inside >= width - 3 { SHADES } else { WALLS }[layer as usize];
        let window = row > top + 2
            && (row - top) % 5 < 3
            && (row - top) % 5 > 0
            && inside % 4 > 1
            && inside < width - 3;
        let lit = hash(
            lot * 40 + inside / 4,
            (row - top) / 5,
            self.seed + 1150 + layer,
        );
        if window && lit > 0.52 {
            let lights = [0xFFE08A, 0x5FF0F2, 0xFFA3D0];
            let color = rgb(lights[(lit * 97.0) as usize % 3]);
            return Some(mix(color, rgb(wall), 0.45 - 0.2 * layer as f32));
        }
        // The setting sun on the roof.
        let edge = row == top && !mast;
        Some(if edge {
            mix(rgb(wall), rgb(0xFFB0C0), 0.55)
        } else {
            rgb(wall)
        })
    }

    // Green hills made of blocks.

    pub(super) fn pixel_hills(&self, x: f32, y: f32) -> Rgb {
        const SKY: [u32; 6] = [0x4FA3E0, 0x63B2E6, 0x7CC2EC, 0x98D1F0, 0xB6DFF3, 0xD3ECF5];
        let (column, row, columns) = self.pixel(x, y);
        let level = row as f32 / 105.0 * 5.8 + if (column + row) % 2 == 0 { 0.2 } else { -0.2 };
        let mut color = rgb(SKY[(level.max(0.0) as usize).min(5)]);
        let sun = (columns as f32 * self.between(1201, 0.15, 0.85)) as i32;
        let away = (column - sun).abs().max((row - 26).abs());
        if away < 13 {
            color = rgb(if away < 10 { 0xFFF6C9 } else { 0xFFE48A });
        }
        for index in 0..6 {
            let random = |salt| hash(index, salt, self.seed + 1202);
            let left = ((index as f32 + random(1)) / 6.0 * columns as f32) as i32 - 24;
            let top = 18 + (random(2) * 40.0) as i32;
            for (line, (from, length)) in [(12, 24), (4, 44), (0, 56)].into_iter().enumerate() {
                let line = line as i32;
                let rows = top + line * 4..top + line * 4 + 4;
                if rows.contains(&row) && (left + from..left + from + length).contains(&column) {
                    color = rgb(if line == 2 { 0xDCE9F2 } else { 0xFFFFFF });
                }
            }
        }
        for layer in 0..3 {
            color = self.block_hill(color, column, row, layer);
        }
        color
    }

    fn block_hill(&self, color: Rgb, column: i32, row: i32, layer: i32) -> Rgb {
        /// Grass, its light edge, soil and stone.
        const TONES: [[u32; 4]; 3] = [
            [0x86BE96, 0x9ACDA5, 0x86BE96, 0x7FB58F],
            [0x5DA85A, 0x77C06B, 0x8A6A4A, 0x7C8086],
            [0x4C9A3F, 0x6DBB50, 0x7A5536, 0x6B6E75],
        ];
        // Blocks closer to the viewer are larger.
        let size = [6, 8, 12][layer as usize];
        let height = |block: i32| {
            let rough = fractal(
                block as f32 * size as f32 / 62.0,
                0.0,
                self.seed + 1210 + layer,
            );
            let top = [88.0, 112.0, 142.0][layer as usize] - (rough - 0.45) * 90.0;
            (top as i32).div_euclid(size) * size
        };
        let block = column.div_euclid(size);
        let top = height(block);
        let [grass, edge, soil, stone] = TONES[layer as usize].map(rgb);
        let mut color = color;
        // A tree on some of the blocks.
        for at in block - 2..=block + 2 {
            if layer == 0 || hash(at, 3, self.seed + 1220 + layer) < 0.80 {
                continue;
            }
            let foot = height(at);
            let (across, up) = (block - at, (foot - 1 - row).div_euclid(size));
            let crown = (2..=3).contains(&up) && across.abs() <= 1 || up == 4 && across == 0;
            if crown && row < foot {
                let shade = 0.82 + 0.30 * hash(block, up, self.seed + 1221);
                let spot = hash(column / 2, row / 2, self.seed + 1222) > 0.75;
                color = scale(rgb(0x3E8A3A), if spot { shade * 0.82 } else { shade });
            } else if across == 0 && (0..2).contains(&up) && row < foot {
                let line = column.rem_euclid(size) % 4 == 0;
                color = rgb(if line { 0x5E3F26 } else { 0x7A5434 });
            }
        }
        if row < top {
            return color;
        }
        let depth = (row - top).div_euclid(size);
        // The lower edge of the grass is uneven.
        let teeth = 3 + (hash(column / 2, 5, self.seed + 1223) * 3.0) as i32;
        let below = row - top;
        let tone = if below < 2 {
            edge
        } else if below < teeth + size / 4 {
            grass
        } else if depth < 3 {
            soil
        } else {
            stone
        };
        let spot = hash(column / 2, row / 2, self.seed + 1224 + layer);
        let shade = match spot {
            spot if spot > 0.86 => 1.10,
            spot if spot < 0.16 => 0.88,
            _ => 1.0,
        };
        // Thin lines between the blocks.
        let line = below > teeth && (column.rem_euclid(size) == 0 || below % size == 0);
        let power = if layer == 0 { 0.35 } else { 1.0 };
        let shade = if line { shade * 0.84 } else { shade };
        scale(tone, 1.0 + (shade - 1.0) * power)
    }
}
