//! Our own wallpapers, computed from formulas for any size of the screen.
//! The same number always gives the same picture, another one a new variant.

mod paint;
mod scenes;

use crate::calendar;
use crate::settings;
use crate::weather::Sky;
use paint::hash;
use scenes::Scene;
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, RandomState};
use std::path::PathBuf;
use std::sync::Mutex;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::UI::Shell::{DWPOS_FILL, DesktopWallpaper, IDesktopWallpaper};
use windows::core::{HSTRING, PCWSTR, Result};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Motif {
    /// The motifs of older versions turn into the new ones.
    #[serde(alias = "Tree", alias = "Village")]
    Deer,
    #[serde(alias = "Ornaments")]
    Tent,
    #[serde(alias = "Window", alias = "Cabin")]
    Peaks,
    #[serde(alias = "Train")]
    Bridge,
    Lanterns,
    Meadow,
    #[serde(alias = "Balloons")]
    Boat,
    Lighthouse,
    #[serde(alias = "City")]
    Lamp,
    Silk,
    Ribbons,
    Dunes,
    Glow,
    Paper,
    Stripes,
    Sun,
    Rings,
    Hills,
    Eclipse,
    Galaxy,
    Smoke,
    Forest,
    Autumn,
    Lake,
    Aurora,
    Sea,
    Clouds,
    Grid,
    Halftone,
    PixelCity,
    PixelHills,
}

impl Motif {
    /// Names of the groups and what belongs there.
    pub const GROUPS: [(&str, &[Motif]); 6] = [
        (
            "Útulné",
            &[
                Motif::Deer,
                Motif::Tent,
                Motif::Peaks,
                Motif::Bridge,
                Motif::Lanterns,
                Motif::Meadow,
                Motif::Boat,
                Motif::Lighthouse,
                Motif::Lamp,
            ],
        ),
        (
            "Vlny a barvy",
            &[
                Motif::Silk,
                Motif::Ribbons,
                Motif::Dunes,
                Motif::Glow,
                Motif::Paper,
                Motif::Stripes,
            ],
        ),
        ("Minimalistické", &[Motif::Sun, Motif::Rings, Motif::Hills]),
        ("Tmavé", &[Motif::Eclipse, Motif::Galaxy, Motif::Smoke]),
        (
            "Příroda",
            &[
                Motif::Forest,
                Motif::Autumn,
                Motif::Lake,
                Motif::Aurora,
                Motif::Sea,
                Motif::Clouds,
            ],
        ),
        (
            "Neon a pixely",
            &[
                Motif::Grid,
                Motif::PixelCity,
                Motif::PixelHills,
                Motif::Halftone,
            ],
        ),
    ];

    /// Those with a real sky follow the time and the weather.
    pub fn has_sky(self) -> bool {
        let groups = [Self::GROUPS[0], Self::GROUPS[4]];
        groups.iter().any(|(_, motifs)| motifs.contains(&self))
    }

    pub fn name(self) -> &'static str {
        match self {
            Motif::Deer => "Jelen v mlze",
            Motif::Tent => "Stan pod hvězdami",
            Motif::Peaks => "Chata v horách",
            Motif::Bridge => "Most v mlze",
            Motif::Lanterns => "Lampiony",
            Motif::Meadow => "Světlušky",
            Motif::Boat => "Loďka na jezeře",
            Motif::Lighthouse => "Maják",
            Motif::Lamp => "Lampa ve sněhu",
            Motif::Silk => "Hedvábí",
            Motif::Ribbons => "Stuhy",
            Motif::Dunes => "Duny",
            Motif::Glow => "Záře",
            Motif::Paper => "Papírové vlny",
            Motif::Stripes => "Retro pruhy",
            Motif::Sun => "Slunce",
            Motif::Rings => "Kamenná zahrada",
            Motif::Hills => "Kopce",
            Motif::Eclipse => "Zatmění",
            Motif::Galaxy => "Mléčná dráha",
            Motif::Smoke => "Kouř",
            Motif::Forest => "Les",
            Motif::Autumn => "Podzimní les",
            Motif::Lake => "Horské jezero",
            Motif::Aurora => "Polární záře",
            Motif::Sea => "Moře",
            Motif::Clouds => "Obláčky",
            Motif::Grid => "Neonová mřížka",
            Motif::Halftone => "Tečky",
            Motif::PixelCity => "Pixelové město",
            Motif::PixelHills => "Pixelová krajina",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Daylight {
    Morning,
    Day,
    Evening,
    Night,
}

impl Daylight {
    pub fn now() -> Self {
        match calendar::minute_of_day() / 60 {
            6..9 => Daylight::Morning,
            9..16 => Daylight::Day,
            16..21 => Daylight::Evening,
            _ => Daylight::Night,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Wallpaper {
    pub motif: Motif,
    /// Decides about colours, shapes and their places.
    pub variant: u32,
    /// None keeps the light that the motif was drawn for.
    pub light: Option<Daylight>,
    /// None keeps the sky clear.
    pub weather: Option<Sky>,
}

/// The one that was chosen last.
static WANTED: Mutex<Option<Wallpaper>> = Mutex::new(None);
/// Only one picture is being saved at a time.
static SAVING: Mutex<()> = Mutex::new(());

pub fn random_variant() -> u32 {
    RandomState::new().hash_one(0) as u32
}

impl Wallpaper {
    /// The picture as a BMP file.
    pub fn render(self, width: usize, height: usize) -> Vec<u8> {
        let mut pixels = vec![0u8; width * height * 4];
        let threads = std::thread::available_parallelism().map_or(1, |count| count.get());
        let rows = height.div_ceil(threads);
        let scene = Scene::new(self, width, height);
        std::thread::scope(|scope| {
            for (part, pixels) in pixels.chunks_mut(rows * width * 4).enumerate() {
                let scene = &scene;
                scope.spawn(move || {
                    for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        *pixel = pixel_of(scene, index % width, part * rows + index / width);
                    }
                });
            }
        });
        bmp(&pixels, width, height)
    }

    fn file(self) -> Result<PathBuf> {
        let light = self
            .light
            .map_or(String::new(), |light| format!("-{light:?}"));
        let weather = self
            .weather
            .map_or(String::new(), |sky| format!("-{sky:?}"));
        // The number goes up when the motifs are drawn in another way.
        let name = format!("4-{:?}-{}{light}{weather}.bmp", self.motif, self.variant);
        settings::file(&name)
    }

    /// The desktop shows another picture of ours.
    pub fn is_outdated(self) -> Result<bool> {
        let (ours, used) = (self.file()?, PathBuf::from(current()?));
        Ok(used != ours && used.parent() == ours.parent())
    }

    /// Computing the picture takes a moment, so it happens in the background.
    pub fn use_on_desktop(self, width: usize, height: usize) {
        *WANTED.lock().unwrap() = Some(self);
        std::thread::spawn(move || -> Result<()> {
            let _saving = SAVING.lock().unwrap();
            // The user has shuffled again in the meantime.
            if *WANTED.lock().unwrap() != Some(self) {
                return Ok(());
            }
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
            let file = self.file()?;
            std::fs::write(&file, self.render(width, height))?;
            set(&file.to_string_lossy())?;
            remove_others(&file)
        });
    }
}

/// Deletes our previous pictures.
fn remove_others(used: &std::path::Path) -> Result<()> {
    for entry in std::fs::read_dir(used.with_file_name(""))? {
        let path = entry?.path();
        if path != used && path.extension().is_some_and(|extension| extension == "bmp") {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

fn pixel_of(scene: &Scene, x: usize, y: usize) -> [u8; 4] {
    let color = scene.color(x as f32 + 0.5, y as f32 + 0.5);
    // A little noise hides the steps between close colours.
    let noise = hash(x as i32, y as i32, 99) - 0.5;
    let [red, green, blue] = color.map(|part| (part.clamp(0.0, 1.0) * 255.0 + noise).round() as u8);
    [blue, green, red, 255]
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
