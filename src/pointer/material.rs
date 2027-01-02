//! What the pointer is made of: how the light falls on each place of it.

use super::relief::Place;

/// Red, green and blue from 0 to 1.
pub type Rgb = [f32; 3];

/// The light comes from the left, from above and a little from the front.
const LIGHT: [f32; 3] = [-0.50, -0.62, 0.60];

#[derive(Clone, Copy, PartialEq)]
pub enum Material {
    Glass,
    Metal,
    Ink,
    Clay(Rgb),
    /// Black with a thick white edge, or the other way around.
    Contrast {
        white: bool,
    },
}

impl Material {
    /// How much its line around makes thin parts wider, in DIPs.
    pub fn grow(self) -> f32 {
        match self {
            Material::Ink => 0.55,
            Material::Contrast { .. } => 1.1,
            _ => 0.0,
        }
    }

    /// Colour and opacity of one place inside.
    pub fn paint(self, place: Place) -> (Rgb, f32) {
        let (x, y) = place.steep;
        let length = (x * x + y * y + 1.0).sqrt();
        let normal = [-x / length, -y / length, 1.0 / length];
        let light = (0..3)
            .map(|index| normal[index] * LIGHT[index])
            .sum::<f32>();
        // Towards the viewer after it is reflected.
        let shine = (2.0 * light * normal[2] - LIGHT[2]).max(0.0);
        let depth = -place.distance;
        match self {
            Material::Glass => glass(normal, light, shine, depth),
            Material::Metal => (metal(normal, shine, depth), 1.0),
            Material::Ink => (ink(light, depth), 1.0),
            Material::Clay(color) => (clay(color, light, shine, depth), 1.0),
            Material::Contrast { white } => {
                let inner = smooth(1.5, 1.9, depth);
                let light = if white { inner } else { 1.0 - inner };
                ([light; 3], 1.0)
            }
        }
    }

    /// A badge next to it. Words would not be seen on clear glass.
    pub fn badge(self) -> Self {
        match self {
            Material::Glass => Material::Clay(hex(0xD9DEE6)),
            other => other,
        }
    }

    /// For letters and marks on it.
    pub fn mark(self) -> Rgb {
        match self {
            Material::Glass => hex(0xFFFFFF),
            Material::Metal => hex(0x2A303A),
            Material::Ink => hex(0x3A0F1D),
            Material::Clay(color) => darker(color, 0.28),
            Material::Contrast { white } => [if white { 0.0 } else { 1.0 }; 3],
        }
    }

    /// Of the water in the drop, and of the ring after a click.
    pub fn water(self) -> Rgb {
        match self {
            Material::Glass | Material::Metal => hex(0x4DA3F5),
            Material::Ink => hex(0xB8405C),
            Material::Clay(color) => darker(color, 0.85),
            Material::Contrast { white } => [if white { 0.0 } else { 1.0 }; 3],
        }
    }

    /// How far aside the thing behind glass is seen, in DIPs. Like a lens, it
    /// bends the most at the edge.
    pub fn bend(place: Place) -> (f32, f32) {
        const BEND: f32 = 7.0;
        let (x, y) = place.steep;
        let length = (x * x + y * y + 1.0).sqrt();
        (x / length * BEND, y / length * BEND)
    }
}

/// Clear in the middle, with light caught along the edge.
fn glass(normal: [f32; 3], light: f32, shine: f32, depth: f32) -> (Rgb, f32) {
    let edge = 1.0 - smooth(0.35, 1.5, depth);
    let inner = 1.0 - smooth(0.6, 5.0, depth);
    let away = (-normal[0] * 0.55 - normal[1] * 0.45).max(0.0);
    let body = mix(
        hex(0x383D46),
        hex(0xE2E6EC),
        (0.34 + 0.85 * (light - 0.5)).clamp(0.0, 1.0),
    );
    let caught = (0.34 + 0.9 * away + 0.3 * (light - 0.3).max(0.0)).min(0.9);
    let bright = (edge * caught).max(shine.powi(9) * 0.75);
    let color = mix(body, hex(0xFFFFFF), bright);
    let opacity = 0.56 + 0.20 * inner;
    (color, opacity + (0.94 - opacity) * bright)
}

/// Reflects a bright room with a dark floor.
fn metal(normal: [f32; 3], shine: f32, depth: f32) -> Rgb {
    let up = (-normal[1] * 0.80 - normal[0] * 0.60).clamp(-1.0, 1.0);
    let stops = [
        (-1.0, hex(0xF2F5F9)),
        (-0.78, hex(0xA9B2BF)),
        (-0.50, hex(0x465062)),
        (-0.28, hex(0x8E99A9)),
        (-0.06, hex(0xE6EBF1)),
        (0.45, hex(0xFFFFFF)),
        (0.80, hex(0xD3DAE3)),
        (1.0, hex(0xB4BDCA)),
    ];
    let next = stops
        .iter()
        .position(|(from, _)| *from >= up)
        .unwrap_or(7)
        .max(1);
    let ((from, a), (to, b)) = (stops[next - 1], stops[next]);
    let color = mix(a, b, smooth(from, to, up));
    let edge = 1.0 - smooth(0.1, 0.8, depth);
    let color = mix(color, hex(0xFFFFFF), shine.powi(10) * 0.8);
    mix(color, hex(0x7C8796), edge * 0.45)
}

/// Flat and light with a dark line around.
fn ink(light: f32, depth: f32) -> Rgb {
    let body = mix(hex(0xFBE7E4), hex(0xFFFBFA), smooth(0.25, 0.75, light));
    mix(hex(0x4A1020), body, smooth(0.75, 1.2, depth))
}

/// Soft and round, its edge has the same colour.
fn clay(color: Rgb, light: f32, shine: f32, depth: f32) -> Rgb {
    let (shade, sun) = (darker(color, 0.88), mix(color, hex(0xFFFFFF), 0.42));
    let lit = mix(shade, sun, smooth(0.05, 1.0, light));
    let lit = mix(lit, hex(0xFFFFFF), shine.powi(8) * 0.25);
    mix(darker(color, 0.70), lit, smooth(0.35, 0.95, depth))
}

fn darker(color: Rgb, part: f32) -> Rgb {
    color.map(|one| one * part)
}

fn mix(a: Rgb, b: Rgb, part: f32) -> Rgb {
    std::array::from_fn(|index| a[index] + (b[index] - a[index]) * part)
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

pub fn hex(color: u32) -> Rgb {
    [16, 8, 0].map(|shift| (color >> shift & 0xFF) as f32 / 255.0)
}
