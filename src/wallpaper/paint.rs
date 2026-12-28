//! Colours and random shapes for the wallpapers.

/// Red, green and blue from 0 to 1.
pub type Rgb = [f32; 3];

pub const fn rgb(value: u32) -> Rgb {
    [
        (value >> 16 & 0xFF) as f32 / 255.0,
        (value >> 8 & 0xFF) as f32 / 255.0,
        (value & 0xFF) as f32 / 255.0,
    ]
}

pub fn mix(a: Rgb, b: Rgb, part: f32) -> Rgb {
    std::array::from_fn(|index| a[index] + (b[index] - a[index]) * part)
}

/// Adds light without ever going over white.
pub fn add(color: Rgb, light: Rgb, power: f32) -> Rgb {
    std::array::from_fn(|index| 1.0 - (1.0 - color[index]) * (1.0 - light[index] * power))
}

/// Goes from 0 to 1 between the two limits.
pub fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Random number from 0 to 1 that is always the same for the same input.
pub fn hash(x: i32, y: i32, seed: i32) -> f32 {
    let mut value = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ (seed as u32).wrapping_mul(0xC2B2_AE3D);
    value = (value ^ value >> 15).wrapping_mul(0x2C1B_3C6D);
    value = (value ^ value >> 12).wrapping_mul(0x297A_2D39);
    (value ^ value >> 15) as f32 / u32::MAX as f32
}

/// Random values joined by smooth transitions.
pub fn noise(x: f32, y: f32, seed: i32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let (across, down) = (smooth(0.0, 1.0, x - left), smooth(0.0, 1.0, y - top));
    let corner = |dx, dy| hash(left as i32 + dx, top as i32 + dy, seed);
    let upper = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * across;
    let lower = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * across;
    upper + (lower - upper) * down
}

/// Large shapes with ever smaller details.
pub fn fractal(x: f32, y: f32, seed: i32) -> f32 {
    let mut sum = 0.0;
    let (mut size, mut weight) = (1.0, 0.5);
    for octave in 0..5 {
        sum += noise(x * size, y * size, seed + octave * 101) * weight;
        size *= 2.0;
        weight *= 0.5;
    }
    sum / (1.0 - weight * 2.0)
}
