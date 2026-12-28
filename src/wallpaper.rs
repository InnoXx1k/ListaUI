//! Our own wallpapers, computed from formulas for any size of the screen.

use crate::settings;
use serde::{Deserialize, Serialize};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::UI::Shell::{DWPOS_FILL, DesktopWallpaper, IDesktopWallpaper};
use windows::core::{HSTRING, PCWSTR, Result};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Wallpaper {
    Aurora,
    Hills,
    Rain,
    Silk,
}

type Rgb = [f32; 3];

impl Wallpaper {
    pub const ALL: [Wallpaper; 4] = [
        Wallpaper::Aurora,
        Wallpaper::Hills,
        Wallpaper::Rain,
        Wallpaper::Silk,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Wallpaper::Aurora => "Polární záře",
            Wallpaper::Hills => "Kopce",
            Wallpaper::Rain => "Déšť na okně",
            Wallpaper::Silk => "Hedvábí",
        }
    }

    /// The picture as a BMP file.
    pub fn render(self, width: usize, height: usize) -> Vec<u8> {
        let mut pixels = vec![0u8; width * height * 4];
        let threads = std::thread::available_parallelism().map_or(1, |count| count.get());
        let rows = height.div_ceil(threads);
        std::thread::scope(|scope| {
            for (part, pixels) in pixels.chunks_mut(rows * width * 4).enumerate() {
                scope.spawn(move || {
                    for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let (x, y) = (index % width, part * rows + index / width);
                        *pixel = self.pixel(x, y, width, height);
                    }
                });
            }
        });
        bmp(&pixels, width, height)
    }

    /// Computing the picture takes a moment, so it happens in the background.
    pub fn use_on_desktop(self, width: usize, height: usize) {
        std::thread::spawn(move || -> Result<()> {
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
            let file = settings::file(&format!("{self:?}.bmp"))?;
            std::fs::write(&file, self.render(width, height))?;
            set(&file.to_string_lossy())
        });
    }

    fn pixel(self, x: usize, y: usize, width: usize, height: usize) -> [u8; 4] {
        // Both coordinates are in heights of the screen, so nothing is stretched.
        let scale = height as f32;
        let (px, py) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
        let aspect = width as f32 / scale;
        let color = match self {
            Wallpaper::Aurora => aurora(px, py),
            Wallpaper::Hills => hills(px, py, aspect),
            Wallpaper::Rain => rain(px, py, aspect),
            Wallpaper::Silk => silk(px, py, aspect),
        };
        // A little noise hides the steps between close colours.
        let noise = hash(x as i32, y as i32, 99) - 0.5;
        let [red, green, blue] =
            color.map(|part| (part.clamp(0.0, 1.0) * 255.0 + noise).round() as u8);
        [blue, green, red, 255]
    }
}

/// Uses a picture on all screens.
pub fn set(path: &str) -> Result<()> {
    unsafe {
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        desktop.SetPosition(DWPOS_FILL)?;
        desktop.SetWallpaper(PCWSTR::null(), &HSTRING::from(path))
    }
}

/// Empty when Windows shows only a colour.
pub fn current() -> Result<String> {
    unsafe {
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let first_screen = desktop.GetMonitorDevicePathAt(0)?;
        let path = desktop.GetWallpaper(first_screen);
        CoTaskMemFree(Some(first_screen.0 as *const _));
        let path = path?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0 as *const _));
        Ok(text?)
    }
}

/// Curtains of light over a dark forest.
fn aurora(x: f32, y: f32) -> Rgb {
    let mut color = mix(rgb(0x050B1C), rgb(0x0C3A42), smooth(0.0, 0.95, y));
    let star = stars(x, y);
    color = add(color, rgb(0xDCEBFF), star * (1.0 - y));
    let curtains = [
        (0.42, 0.13, 1.1, rgb(0x3FE0A8), 0.75, 11),
        (0.60, 0.10, 1.6, rgb(0x35B6D9), 0.60, 23),
        (0.30, 0.12, 0.8, rgb(0x8A63E8), 0.45, 37),
    ];
    for (middle, swing, speed, light, strength, seed) in curtains {
        let edge = middle + swing * (fractal(x * speed, 0.0, seed) * 2.0 - 1.0) * 1.6;
        // Rays of different length and brightness.
        let ray = fractal(x * 14.0, 0.0, seed + 1);
        let fine = noise(x * 70.0, 0.0, seed + 2);
        let above = edge - y;
        let shape = if above > 0.0 {
            (-above / (0.07 + 0.22 * ray)).exp()
        } else {
            (above / 0.018).exp()
        };
        let power = shape * strength * (0.35 + 0.65 * ray) * (0.75 + 0.25 * fine);
        color = add(color, light, power);
        // The lower edge shines almost white.
        let line = (-(above * above) / 0.0006).exp();
        color = add(color, rgb(0xD8FFF0), line * strength * 0.22 * ray);
    }
    for (base, height, spacing, shade, seed) in [
        (0.90, 0.10, 0.030, 0x0A2A30, 5),
        (0.95, 0.15, 0.045, 0x05161B, 6),
        (1.01, 0.20, 0.070, 0x02090C, 7),
    ] {
        let ground = base + 0.03 * (noise(x * 2.0, 0.0, seed) - 0.5);
        if y > ground || is_tree(x, ground - y, height, spacing, seed) {
            color = rgb(shade);
        }
    }
    color
}

/// Whether a point `above` the ground belongs to a pine.
fn is_tree(x: f32, above: f32, height: f32, spacing: f32, seed: i32) -> bool {
    let cell = (x / spacing).floor() as i32;
    // Wide trees reach over to the neighbouring cells.
    (cell - 1..=cell + 1).any(|cell| {
        let random = |salt| hash(cell, salt, seed);
        let height = height * (0.35 + 0.65 * random(1));
        let middle = (cell as f32 + 0.2 + 0.6 * random(2)) * spacing;
        let part = above / height;
        if part > 1.0 {
            return false;
        }
        // Branches get wider down to the next tier, then start again.
        let tier = (part * 9.0).fract();
        let width = 0.20 * height * (1.0 - part) * (0.55 + 0.45 * (1.0 - tier));
        (x - middle).abs() < width.max(0.004 * height)
    })
}

fn stars(x: f32, y: f32) -> f32 {
    const CELL: f32 = 0.022;
    let (column, row) = ((x / CELL).floor() as i32, (y / CELL).floor() as i32);
    if hash(column, row, 40) < 0.72 {
        return 0.0;
    }
    let middle = |index: i32, salt| (index as f32 + 0.2 + 0.6 * hash(column, row, salt)) * CELL;
    let distance = (x - middle(column, 41)).hypot(y - middle(row, 42));
    let size = 0.0006 + 0.0009 * hash(column, row, 43).powi(4);
    (1.0 - smooth(size * 0.5, size * 1.6, distance)) * (0.25 + 0.75 * hash(column, row, 44))
}

/// Misty hills with a low sun.
fn hills(x: f32, y: f32, aspect: f32) -> Rgb {
    let distance = (x - aspect * 0.62).hypot(y - 0.34);
    let mut color = mix(rgb(0x12302B), rgb(0x7FB089), smooth(0.0, 0.85, y));
    color = add(color, rgb(0xF3E6A0), 0.55 * (-distance * 3.6).exp());
    for (radius, light) in [(0.30, 0.05), (0.21, 0.07), (0.14, 0.10)] {
        let inside = 1.0 - smooth(radius - 0.004, radius + 0.004, distance);
        color = add(color, rgb(0xE8F0B0), inside * light);
    }
    let sun = 1.0 - smooth(0.0855, 0.0870, distance);
    color = mix(color, rgb(0xF6EFC0), sun);
    const LAYERS: i32 = 6;
    for layer in 0..LAYERS {
        let near = layer as f32 / (LAYERS - 1) as f32;
        let base = 0.56 + 0.40 * near.powf(1.1);
        let rough = fractal(x * (1.0 + near * 0.6) + layer as f32 * 7.3, 0.0, 60 + layer);
        let ridge = base - (0.42 - 0.16 * near) * (rough - 0.42);
        if y > ridge {
            let slope = mix(rgb(0x5E9474), rgb(0x061613), near.powf(0.75));
            // Mist gathers in the valleys.
            let mist = smooth(0.0, 0.26, y - ridge) * (1.0 - near) * 0.55;
            color = mix(slope, rgb(0xB4D2A6), mist);
            let lit = (-(y - ridge) / 0.012).exp() * (-(x - aspect * 0.62).abs() * 1.8).exp();
            color = add(color, rgb(0xF3E6A0), lit * 0.16 * (1.0 - near));
        }
    }
    color
}

/// City lights behind a wet window.
fn rain(x: f32, y: f32, aspect: f32) -> Rgb {
    // A drop bends the view and shows the lights upside down.
    if let Some((dx, dy, radius)) = drop_at(x, y) {
        let (across, down) = (dx / radius, dy / radius);
        let distance = across.hypot(down);
        let view = lights(x - dx * 9.0, y - dy * 9.0, aspect);
        let mut color = mix(view, rgb(0x14060F), smooth(0.55, 1.0, distance) * 0.65);
        color = add(color, rgb(0xFFE2C4), 0.10 + 0.10 * down.max(0.0));
        let shine = (across + 0.35).hypot(down + 0.4);
        return add(color, [1.0; 3], (1.0 - smooth(0.05, 0.22, shine)) * 0.75);
    }
    lights(x, y, aspect)
}

/// Distance from the middle of a drop and its radius.
fn drop_at(x: f32, y: f32) -> Option<(f32, f32, f32)> {
    for (cell, chance, seed) in [(0.11, 0.5, 70), (0.047, 0.45, 80), (0.021, 0.3, 90)] {
        let (column, row) = ((x / cell).floor() as i32, (y / cell).floor() as i32);
        let random = |salt| hash(column, row, seed + salt);
        if random(0) > chance {
            continue;
        }
        let radius = cell * (0.06 + 0.13 * random(1).powi(2));
        let dx = x - (column as f32 + 0.2 + 0.6 * random(2)) * cell;
        let dy = y - (row as f32 + 0.2 + 0.6 * random(3)) * cell;
        // Slightly longer than wide, and not quite round.
        let wobble = 1.0 + 0.10 * (dy.atan2(dx) * 2.0 + random(4) * 6.0).sin();
        if dx.hypot(dy * 0.88) < radius * wobble {
            return Some((dx, dy * 0.88, radius * wobble));
        }
    }
    None
}

/// Blurred lights, each a soft disc with a brighter edge.
fn lights(x: f32, y: f32, aspect: f32) -> Rgb {
    let mut color = mix(rgb(0x1B0A20), rgb(0x451530), fractal(x * 0.9, y * 1.2, 50));
    let warm = [0xFF9A3C, 0xFF6B4A, 0xE0407A, 0x8C3BC2, 0xFFC36B];
    for index in 0..46 {
        let random = |salt| hash(index, salt, 51);
        let radius = 0.030 + 0.085 * random(1).powi(2);
        let (cx, cy) = (random(2) * aspect, 0.06 + 0.94 * random(3).sqrt());
        let distance = (x - cx).hypot(y - cy);
        let blur = 0.004 + 0.010 * random(4);
        let disc = 1.0 - smooth(radius - blur, radius + blur, distance);
        if disc > 0.0 {
            let edge = 0.75 + 0.25 * smooth(radius * 0.55, radius * 0.95, distance);
            let light = warm[(random(5) * warm.len() as f32) as usize];
            let power = 0.14 + 0.42 * random(6).powi(2);
            color = add(color, rgb(light), disc * edge * power);
        }
    }
    color
}

/// Wide ribbons of shiny cloth lying over each other.
fn silk(x: f32, y: f32, aspect: f32) -> Rgb {
    let across = x / aspect;
    let mut color = mix(
        rgb(0x070B26),
        rgb(0x1B2A6E),
        smooth(1.1, 0.0, y + across * 0.3),
    );
    // Height at both sides, bend, phase and colours of each ribbon.
    let ribbons = [
        (0.16, 0.52, 0.13, 0.4, 0x2C46B8, 0x8FB2FF),
        (0.74, 0.18, 0.12, 2.1, 0x4A37B4, 0xC4A6FF),
        (0.50, 0.86, 0.10, 3.6, 0x8A3C9E, 0xFFB3CC),
        (1.02, 0.58, 0.09, 5.2, 0xC2566E, 0xFFD2A8),
    ];
    for (left, right, bend, phase, body, light) in ribbons {
        let wave =
            |at: f32| bend * (at * 4.2 + phase).sin() + bend * 0.35 * (at * 7.7 - phase).sin();
        let edge = left + (right - left) * smooth(-0.1, 1.1, across) + wave(across);
        let below = y - edge;
        if below < -0.0012 {
            // The ribbon throws a shadow on what is behind it.
            color = mix(color, rgb(0x04051A), (below / 0.07).exp() * 0.55);
            continue;
        }
        // Folds follow the edge and spread out further from it.
        let spread = below * (1.0 + 0.8 * (across * 3.0 + phase).sin());
        let fold = (spread * 13.0 + phase * 2.0 + across * 2.0).cos() * 0.5 + 0.5;
        let fine = (spread * 46.0 + across * 5.0 + phase).sin() * 0.5 + 0.5;
        let shine = (0.45 * fold.powi(2) + 0.08 * fine) * (-below * 1.5).exp();
        let mut cloth = mix(
            mix(rgb(body), rgb(0x0A0A2C), smooth(0.0, 0.62, below)),
            rgb(light),
            shine,
        );
        cloth = add(cloth, rgb(light), (-below / 0.005).exp() * 0.55);
        color = mix(color, cloth, smooth(-0.0012, 0.0012, below));
    }
    color
}

const fn rgb(value: u32) -> Rgb {
    [
        (value >> 16 & 0xFF) as f32 / 255.0,
        (value >> 8 & 0xFF) as f32 / 255.0,
        (value & 0xFF) as f32 / 255.0,
    ]
}

fn mix(a: Rgb, b: Rgb, part: f32) -> Rgb {
    std::array::from_fn(|index| a[index] + (b[index] - a[index]) * part)
}

/// Adds light without ever going over white.
fn add(color: Rgb, light: Rgb, power: f32) -> Rgb {
    std::array::from_fn(|index| 1.0 - (1.0 - color[index]) * (1.0 - light[index] * power))
}

/// Goes from 0 to 1 between the two limits.
fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Random number from 0 to 1 that is always the same for the same input.
fn hash(x: i32, y: i32, seed: i32) -> f32 {
    let mut value = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ (seed as u32).wrapping_mul(0xC2B2_AE3D);
    value = (value ^ value >> 15).wrapping_mul(0x2C1B_3C6D);
    value = (value ^ value >> 12).wrapping_mul(0x297A_2D39);
    (value ^ value >> 15) as f32 / u32::MAX as f32
}

/// Random values joined by smooth transitions.
fn noise(x: f32, y: f32, seed: i32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let (across, down) = (smooth(0.0, 1.0, x - left), smooth(0.0, 1.0, y - top));
    let corner = |dx, dy| hash(left as i32 + dx, top as i32 + dy, seed);
    let upper = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * across;
    let lower = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * across;
    upper + (lower - upper) * down
}

/// Large shapes with ever smaller details.
fn fractal(x: f32, y: f32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let (mut size, mut weight) = (1.0, 0.5);
    for octave in 0..5 {
        sum += noise(x * size, y * size, seed + octave * 101) * weight;
        size *= 2.0;
        weight *= 0.5;
    }
    sum / (1.0 - weight * 2.0)
}

fn bmp(pixels: &[u8], width: usize, height: usize) -> Vec<u8> {
    const HEADERS: u32 = 14 + 40;
    let mut file = Vec::with_capacity(HEADERS as usize + pixels.len());
    file.extend(b"BM");
    file.extend((HEADERS + pixels.len() as u32).to_le_bytes());
    file.extend(0u32.to_le_bytes());
    file.extend(HEADERS.to_le_bytes());
    file.extend(40u32.to_le_bytes());
    file.extend((width as i32).to_le_bytes());
    // Negative height means that rows go from the top.
    file.extend((-(height as i32)).to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(32u16.to_le_bytes());
    file.extend([0; 24]);
    file.extend(pixels);
    file
}
