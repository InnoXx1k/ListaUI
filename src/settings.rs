//! What the user chose, kept in `%APPDATA%\ListaUI\settings.json`.

use crate::apps::App;
use crate::wallpaper::Motif;
use crate::weather::City;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

const FILE: &str = "settings.json";

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Theme {
    System,
    Light,
    Dark,
}

/// What the first island of the bar can show.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Meter {
    Processor,
    Memory,
    Graphics,
    Disk,
    /// Called Download before version 0.0.5.
    #[serde(alias = "Download")]
    Network,
}

impl Meter {
    pub const ALL: [Meter; 5] = [
        Meter::Processor,
        Meter::Memory,
        Meter::Graphics,
        Meter::Disk,
        Meter::Network,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Meter::Processor => "Procesor",
            Meter::Memory => "Paměť",
            Meter::Graphics => "Grafika",
            Meter::Disk => "Disk",
            Meter::Network => "Síť",
        }
    }

    /// Fits under the number on the bar.
    pub fn short_name(self) -> &'static str {
        match self {
            Meter::Processor => "CPU",
            Meter::Memory => "RAM",
            Meter::Graphics => "GPU",
            Meter::Disk => "Disk",
            Meter::Network => "Síť",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum DesktopWidget {
    Calendar,
    Weather,
    Music,
}

/// A widget that the user put on the desktop.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Placed {
    pub kind: DesktopWidget,
    /// Pixels of the whole desktop; None until the user moves it.
    pub position: Option<(i32, i32)>,
    /// None until the user changes it.
    pub size: Option<(f32, f32)>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    /// The bar slides away and comes back when the pointer touches the edge.
    pub autohide: bool,
    pub meters: Vec<Meter>,
    pub show_music: bool,
    pub show_weather: bool,
    pub show_search: bool,
    pub show_clipboard: bool,
    /// The Windows key opens our Start and Win+V our clipboard.
    pub take_keys: bool,
    /// Where to show the weather for.
    pub city: Option<City>,
    /// Programs pinned in Start.
    pub pinned: Vec<App>,
    /// Programs pinned to the bar.
    pub bar_pins: Vec<App>,
    /// Whether the pins of the Windows taskbar were already taken over.
    pub took_pins: bool,
    /// New versions install themselves.
    pub update: bool,
    pub desktop: Vec<Placed>,
    /// Programs whose background icons are on the bar.
    pub tray_pins: Vec<String>,
    /// Our wallpaper that is in use.
    pub motif: Option<Motif>,
    /// Random number that the wallpapers are made from.
    pub variant: u32,
    /// Picture to go back to.
    pub original_wallpaper: Option<String>,
    /// How the Windows taskbar was set before the bar changed it.
    pub taskbar_autohide: Option<bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            autohide: true,
            meters: vec![Meter::Processor, Meter::Memory],
            show_music: true,
            show_weather: true,
            show_search: true,
            show_clipboard: true,
            take_keys: true,
            city: None,
            pinned: Vec::new(),
            bar_pins: Vec::new(),
            took_pins: false,
            update: true,
            desktop: Vec::new(),
            tray_pins: Vec::new(),
            motif: None,
            variant: 1_888_712,
            original_wallpaper: None,
            taskbar_autohide: None,
        }
    }
}

impl Settings {
    pub fn load() -> Result<Self> {
        load(FILE)
    }

    pub fn save(&self) -> Result<()> {
        save(FILE, self)
    }
}

/// Reads a file from the folder of the bar; a missing one gives the defaults.
pub fn load<T: Default + DeserializeOwned>(name: &str) -> Result<T> {
    let path = file(name)?;
    if !path.exists() {
        return Ok(T::default());
    }
    serde_json::from_slice(&std::fs::read(path)?)
        .map_err(|error| Error::new(E_FAIL, format!("Poškozený {name}: {error}")))
}

pub fn save<T: Serialize>(name: &str, data: &T) -> Result<()> {
    let text = serde_json::to_vec_pretty(data).expect("only plain data is saved");
    Ok(std::fs::write(file(name)?, text)?)
}

/// Path of a file in the folder of the bar.
pub fn file(name: &str) -> Result<PathBuf> {
    let folder =
        std::env::var_os("APPDATA").ok_or_else(|| Error::new(E_FAIL, "Chybí proměnná APPDATA"))?;
    let folder = PathBuf::from(folder).join("ListaUI");
    std::fs::create_dir_all(&folder)?;
    Ok(folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_name_of_a_meter_still_works() {
        let settings: Settings = serde_json::from_str(r#"{"meters":["Download"]}"#).unwrap();
        assert_eq!(settings.meters, [Meter::Network]);
    }

    #[test]
    fn missing_values_use_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"theme":"Light"}"#).unwrap();
        assert_eq!(settings.theme, Theme::Light);
        assert!(settings.autohide);
    }
}
