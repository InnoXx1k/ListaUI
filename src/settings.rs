//! What the user chose, kept in `%APPDATA%\ListaUI\settings.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    /// The bar slides away and comes back when the pointer touches the edge.
    pub autohide: bool,
    pub show_system: bool,
    pub show_music: bool,
    /// How the Windows taskbar was set before the bar changed it.
    pub taskbar_autohide: Option<bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            autohide: true,
            show_system: true,
            show_music: true,
            taskbar_autohide: None,
        }
    }
}

impl Settings {
    pub fn load() -> Result<Self> {
        let path = file("settings.json")?;
        if !path.exists() {
            return Ok(Self::default());
        }
        serde_json::from_slice(&std::fs::read(path)?)
            .map_err(|error| Error::new(E_FAIL, format!("Poškozený settings.json: {error}")))
    }

    pub fn save(&self) -> Result<()> {
        let text = serde_json::to_vec_pretty(self).expect("settings are plain data");
        Ok(std::fs::write(file("settings.json")?, text)?)
    }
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
    fn missing_values_use_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"theme":"Light"}"#).unwrap();
        assert_eq!(settings.theme, Theme::Light);
        assert!(settings.autohide);
    }
}
