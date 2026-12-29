//! The colour that stands out in the wallpaper.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;
use windows::Win32::Foundation::{E_OUTOFMEMORY, GENERIC_READ};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, HSTRING, Result};

/// Part of the colour circle, 0 to 1.
pub type Hue = f32;

/// Remembers the last picture, so that it is read only after a change.
#[derive(Default)]
pub struct Tint {
    seen: Option<(PathBuf, SystemTime)>,
    hue: Option<Hue>,
}

impl Tint {
    /// None for a picture without colours or when there is no picture.
    pub fn hue(&mut self) -> Option<Hue> {
        let picture = wallpaper().and_then(|path| {
            let changed = std::fs::metadata(&path).and_then(|data| data.modified());
            Some((path, changed.ok()?))
        });
        if picture != self.seen {
            // A picture that is still being written changes once more.
            self.hue = picture
                .as_ref()
                .and_then(|(path, _)| main_hue(&small_copy(path).ok()?));
            self.seen = picture;
        }
        self.hue
    }
}

/// Remembers the last cover of a song and its colour.
#[derive(Default)]
pub struct CoverTint {
    seen: Option<Arc<Vec<u8>>>,
    hue: Option<Hue>,
}

impl CoverTint {
    /// None for a cover without colours or one that cannot be read.
    pub fn hue(&mut self, cover: &Arc<Vec<u8>>) -> Option<Hue> {
        let known = self.seen.as_ref();
        if known.is_none_or(|known| !Arc::ptr_eq(known, cover)) {
            self.hue = of_picture(cover).ok().flatten();
            self.seen = Some(cover.clone());
        }
        self.hue
    }
}

fn wallpaper() -> Option<PathBuf> {
    let mut buffer = [0u16; 260];
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buffer.len() as u32,
            Some(buffer.as_mut_ptr().cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    let length = buffer.iter().position(|letter| *letter == 0)?;
    (length > 0).then(|| String::from_utf16_lossy(&buffer[..length]).into())
}

fn imaging() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// The main colour of a picture file, such as the cover of a song.
fn of_picture(file: &[u8]) -> Result<Option<Hue>> {
    let imaging = imaging()?;
    let once = WICDecodeMetadataCacheOnDemand;
    unsafe {
        let stream = SHCreateMemStream(Some(file)).ok_or(Error::from(E_OUTOFMEMORY))?;
        let picture = imaging.CreateDecoderFromStream(&stream, std::ptr::null(), once)?;
        Ok(main_hue(&shrink(&imaging, &picture)?))
    }
}

fn small_copy(path: &std::path::Path) -> Result<Vec<[u8; 3]>> {
    let imaging = imaging()?;
    let once = WICDecodeMetadataCacheOnDemand;
    let path = HSTRING::from(path);
    let picture = unsafe { imaging.CreateDecoderFromFilename(&path, None, GENERIC_READ, once)? };
    shrink(&imaging, &picture)
}

/// A few pixels are enough; each is blue, green and red.
fn shrink(imaging: &IWICImagingFactory, decoder: &IWICBitmapDecoder) -> Result<Vec<[u8; 3]>> {
    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 36;
    unsafe {
        let scaler = imaging.CreateBitmapScaler()?;
        let mode = WICBitmapInterpolationModeFant;
        scaler.Initialize(&decoder.GetFrame(0)?, WIDTH, HEIGHT, mode)?;
        let converter = imaging.CreateFormatConverter()?;
        converter.Initialize(
            &scaler,
            &GUID_WICPixelFormat24bppBGR,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut pixels = vec![0; (WIDTH * HEIGHT * 3) as usize];
        converter.CopyPixels(std::ptr::null(), WIDTH * 3, &mut pixels)?;
        Ok(pixels.as_chunks::<3>().0.to_vec())
    }
}

/// Vivid and bright pixels vote for their part of the colour circle.
fn main_hue(pixels: &[[u8; 3]]) -> Option<Hue> {
    const PARTS: usize = 24;
    let mut votes = [0.0f32; PARTS];
    for pixel in pixels {
        let [blue, green, red] = pixel.map(|part| part as f32 / 255.0);
        let most = red.max(green).max(blue);
        let spread = most - red.min(green).min(blue);
        if spread < 0.06 {
            continue;
        }
        let sixth = if most == red {
            ((green - blue) / spread).rem_euclid(6.0)
        } else if most == green {
            (blue - red) / spread + 2.0
        } else {
            (red - green) / spread + 4.0
        };
        let part = (sixth / 6.0 * PARTS as f32) as usize % PARTS;
        votes[part] += spread * spread.max(0.2);
    }
    // Neighbours are nearly the same colour.
    let around = |part: usize| {
        votes[part] + 0.6 * (votes[(part + 1) % PARTS] + votes[(part + PARTS - 1) % PARTS])
    };
    let best = (0..PARTS).max_by(|a, b| around(*a).total_cmp(&around(*b)))?;
    let enough = around(best) > pixels.len() as f32 * 0.002;
    enough.then(|| (best as f32 + 0.5) / PARTS as f32)
}

/// Colour with the given hue; saturation and lightness are 0 to 1.
pub fn color(hue: Hue, saturation: f32, lightness: f32) -> [f32; 3] {
    let reach = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|shift| {
        let place = (shift + hue * 12.0) % 12.0;
        lightness - reach * (place - 3.0).min(9.0 - place).clamp(-1.0, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_strongest_colour() {
        let mut pixels = vec![[40, 40, 40]; 60];
        pixels.extend([[200, 60, 40]; 40]);
        let hue = main_hue(&pixels).unwrap();
        let [red, green, blue] = color(hue, 0.8, 0.5);
        assert!(blue > red && blue > green);
        assert_eq!(main_hue(&[[90, 90, 90]; 100]), None);
    }
}
