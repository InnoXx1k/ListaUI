//! The look of the bar in one file that people can send to each other.
//! It contains nothing personal: no programs, files, notes or places.

use crate::lang::{fill, t};
use crate::settings::{
    DesktopWidget, Edge, Live, Meter, Placed, PointerLook, Settings, Side, Speed, Theme, Tile,
    WidgetLook,
};
use crate::style::{Own, Style};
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
    /// Files of older versions end here.
    #[serde(flatten)]
    more: More,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
struct More {
    style: Style,
    own_style: Own,
    speed: Speed,
    pointer_material: PointerLook,
    bar_size: f32,
    cover_colors: bool,
    weather_wallpaper: bool,
    /// In the same order as the widgets.
    widget_looks: Vec<WidgetLook>,
}

impl Default for More {
    fn default() -> Self {
        Self::of(&Settings::default())
    }
}

impl More {
    fn of(settings: &Settings) -> Self {
        Self {
            style: settings.style,
            own_style: settings.own_style,
            speed: settings.speed,
            pointer_material: settings.pointer_material,
            bar_size: settings.bar_size,
            cover_colors: settings.cover_colors,
            weather_wallpaper: settings.weather_wallpaper,
            widget_looks: settings.desktop.iter().map(|placed| placed.look).collect(),
        }
    }
}

pub fn save(settings: &Settings, path: &str) -> Result<()> {
    let settings = settings.clone();
    let more = More::of(&settings);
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
        more,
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
    settings.style = look.more.style;
    settings.own_style = look.more.own_style;
    settings.speed = look.more.speed;
    settings.pointer_material = look.more.pointer_material;
    settings.bar_size = look.more.bar_size;
    settings.cover_colors = look.more.cover_colors;
    settings.weather_wallpaper = look.more.weather_wallpaper;
    let looks = look.more.widget_looks.into_iter();
    let looks = looks.chain(std::iter::repeat(WidgetLook::default()));
    let desktop = look.desktop.into_iter().zip(looks);
    settings.desktop = desktop
        .map(|((kind, size, side), look)| Placed {
            kind,
            position: None,
            size,
            side,
            look,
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
        let mine = Settings {
            edge: Edge::Left,
            photos: Some("C:\\Secret".into()),
            tray_pins: vec!["C:\\Secret.exe".into()],
            motif: Some(Motif::Lanterns),
            style: Style::Fox,
            ..Default::default()
        };
        save(&mine, &path).unwrap();
        assert!(!std::fs::read_to_string(&*path).unwrap().contains("Secret"));
        let mut theirs = Settings::default();
        assert_eq!(load(&mut theirs, &path).unwrap(), Some(Motif::Lanterns));
        assert_eq!((theirs.edge, theirs.style), (Edge::Left, Style::Fox));
        std::fs::remove_file(&*path).unwrap();
    }
}
