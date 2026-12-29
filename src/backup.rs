//! Everything that the user has set up, in one file for a new computer.

use crate::lang::{fill, t};
use crate::planner::Planner;
use crate::screen_time::ScreenTime;
use crate::settings::{self, Settings};
use serde::{Deserialize, Serialize};
use std::path::Path;
use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

#[derive(Serialize, Deserialize)]
pub struct Backup {
    pub settings: Settings,
    pub planner: Planner,
    pub time: ScreenTime,
    /// Own icons of programs: names of the files and their content.
    icons: Vec<(String, Vec<u8>)>,
}

pub fn save(settings: &Settings, planner: &Planner, time: &ScreenTime, path: &str) -> Result<()> {
    let mut icons = Vec::new();
    for picture in settings
        .custom
        .iter()
        .filter_map(|one| one.picture.as_ref())
    {
        icons.push((name(picture), std::fs::read(picture)?));
    }
    let backup = Backup {
        settings: settings.clone(),
        planner: planner.clone(),
        time: time.clone(),
        icons,
    };
    let text = serde_json::to_vec(&backup).expect("only plain data is saved");
    Ok(std::fs::write(path, text)?)
}

/// The icons are in our folder afterwards, the rest is up to the caller.
pub fn load(path: &str) -> Result<Backup> {
    let backup = serde_json::from_slice(&std::fs::read(path)?);
    let mut backup: Backup = backup.map_err(|error| {
        Error::new(E_FAIL, fill(t("soubor není záloha ListaUI: {}"), &[&error]))
    })?;
    for (icon, content) in &backup.icons {
        // Only the name counts, the file must not get anywhere else.
        std::fs::write(settings::file(&name(icon))?, content)?;
    }
    for custom in &mut backup.settings.custom {
        if let Some(picture) = &mut custom.picture {
            let file = settings::file(&name(picture))?;
            *picture = file.to_string_lossy().into_owned();
        }
    }
    Ok(backup)
}

fn name(path: &str) -> String {
    let name = Path::new(path).file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}
