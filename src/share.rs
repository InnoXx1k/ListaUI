//! The look of the bar in one file that people can send to each other.
//! It contains nothing personal: no programs, files, notes or places.

use crate::lang::{fill, t};
use crate::settings::{DesktopWidget, Edge, Live, Meter, Placed, Settings, Side, Theme, Tile};
use crate::wallpaper::Motif;
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

/// A widget with its size and alignment.
type PlacedWidget = (DesktopWidget, Option<(f32, f32)>, Option<Side>);

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Look {
    theme: Theme,
    wallpaper_colors: bool,
    autohide: bool,
    edge: Edge,
    meters: Vec<Meter>,
    show_music: bool,
    show_weather: bool,
    show_search: bool,
    show_meters: bool,
    tiles: Vec<Tile>,
    quick_tiles: Vec<Tile>,
    motif: Option<Motif>,
    variant: u32,
    time_of_day: bool,
    live: Live,
    clock_in_words: bool,
    /// Positions differ from screen to screen, sides do not.
    desktop: Vec<PlacedWidget>,
}

pub fn save(settings: &Settings, path: &str) -> Result<()> {
    let settings = settings.clone();
    let desktop = settings.desktop.into_iter();
    let look = Look {
        theme: settings.theme,
        wallpaper_colors: settings.wallpaper_colors,
        autohide: settings.autohide,
        edge: settings.edge,
        meters: settings.meters,
        show_music: settings.show_music,
        show_weather: settings.show_weather,
        show_search: settings.show_search,
        show_meters: settings.show_meters,
        tiles: settings.tiles,
        quick_tiles: settings.quick_tiles,
        motif: settings.motif,
        variant: settings.variant,
        time_of_day: settings.time_of_day,
        live: settings.live,
        clock_in_words: settings.clock_in_words,
        desktop: desktop
            .map(|placed| (placed.kind, placed.size, placed.side))
            .collect(),
    };
    let text = serde_json::to_vec_pretty(&look).expect("only plain data is saved");
    Ok(std::fs::write(path, text)?)
}

/// Changes everything except the wallpaper, whose motif is returned.
pub fn load(settings: &mut Settings, path: &str) -> Result<Option<Motif>> {
    let look: Look = serde_json::from_slice(&std::fs::read(path)?).map_err(|error| {
        Error::new(E_FAIL, fill(t("soubor není vzhled ListaUI: {}"), &[&error]))
    })?;
    settings.theme = look.theme;
    settings.wallpaper_colors = look.wallpaper_colors;
    settings.autohide = look.autohide;
    settings.edge = look.edge;
    settings.meters = look.meters;
    settings.show_music = look.show_music;
    settings.show_weather = look.show_weather;
    settings.show_search = look.show_search;
    settings.show_meters = look.show_meters;
    settings.tiles = look.tiles;
    settings.quick_tiles = look.quick_tiles;
    settings.variant = look.variant;
    settings.time_of_day = look.time_of_day;
    settings.live = look.live;
    settings.clock_in_words = look.clock_in_words;
    let desktop = look.desktop.into_iter();
    settings.desktop = desktop
        .map(|(kind, size, side)| Placed {
            kind,
            position: None,
            size,
            side,
        })
        .collect();
    Ok(look.motif)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_look_travels() {
        let path = std::env::temp_dir().join("lista-test.listaui");
        let path = path.to_string_lossy();
        let mut mine = Settings {
            edge: Edge::Left,
            photos: Some("C:\\Secret".into()),
            tray_pins: vec!["C:\\Secret.exe".into()],
            motif: Some(Motif::Lanterns),
            ..Default::default()
        };
        save(&mine, &path).unwrap();
        assert!(!std::fs::read_to_string(&*path).unwrap().contains("Secret"));
        let mut theirs = Settings::default();
        assert_eq!(load(&mut theirs, &path).unwrap(), Some(Motif::Lanterns));
        assert_eq!(theirs.edge, Edge::Left);
        mine.edge = Edge::Bottom;
        std::fs::remove_file(&*path).unwrap();
    }
}
