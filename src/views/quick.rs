//! Quick settings behind the network button of the bar.

use super::{Action, Details, EDGE, GAP, INNER, Look as Item, View};
use crate::bar::{Widget, battery_symbol};
use crate::graphics::{Align, Font, area};
use crate::model::Model;
use crate::network::Connection;
use crate::quick::Wireless;
use crate::settings::Tile;

/// The tiles, or a list that opens by an arrow.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Tiles,
    Wifi,
    Bluetooth,
}

const COLUMNS: usize = 3;
const TILE: f32 = 42.0;

pub fn quick(view: &mut View, model: &Model, details: &Details) {
    let Details::Quick {
        page,
        choosing,
        networks,
    } = details
    else {
        unreachable!("only the quick settings are built here");
    };
    match page {
        Page::Tiles => tiles(view, model, *choosing),
        Page::Wifi => {
            header(view, "Wi-Fi", model.quick.wifi, Wireless::Wifi);
            super::networks(view, networks);
            let settings = Action::Open("ms-settings:network-wifi".into());
            view.buttons(&[("Další nastavení Wi-Fi", settings)]);
        }
        Page::Bluetooth => {
            let state = model.quick.bluetooth;
            header(view, "Bluetooth", state, Wireless::Bluetooth);
            devices(view, model);
            let settings = Action::Open("ms-settings:bluetooth".into());
            view.buttons(&[("Přidat nebo připojit zařízení", settings)]);
        }
    }
}

/// How a tile looks and what it does.
pub struct Look {
    pub symbol: String,
    pub name: String,
    pub on: bool,
    pub action: Action,
    /// What the arrow opens.
    more: Option<Action>,
}

pub fn look(tile: Tile, model: &Model) -> Look {
    let quick = &model.quick;
    let status = &model.status;
    let open = |page: &str| Action::Open(format!("ms-settings:{page}"));
    let plain = |symbol: &str, name: &str, on, action| Look {
        symbol: symbol.into(),
        name: name.into(),
        on,
        action,
        more: None,
    };
    let wireless = |symbol, name, what, page| {
        // Settings explain why the computer cannot do it.
        let action = match quick.of(what) {
            Some(on) => Action::SetWireless(what, !on),
            None => open(page),
        };
        plain(symbol, name, quick.of(what) == Some(true), action)
    };
    match tile {
        Tile::Wifi => Look {
            more: Some(Action::ShowQuick(Page::Wifi)),
            ..wireless("\u{E701}", "Wi-Fi", Wireless::Wifi, "network-wifi")
        },
        Tile::Bluetooth => {
            let device = quick.devices.iter().find(|device| device.connected);
            let name = device.map_or("Bluetooth", |device| &device.name);
            Look {
                more: Some(Action::ShowQuick(Page::Bluetooth)),
                ..wireless("\u{E702}", name, Wireless::Bluetooth, "bluetooth")
            }
        }
        Tile::Hotspot => wireless(
            "\u{E88A}",
            "Hotspot",
            Wireless::Hotspot,
            "network-mobilehotspot",
        ),
        Tile::Sound => {
            let muted = status.volume.is_none_or(|volume| volume.muted);
            let symbol = if muted { "\u{E74F}" } else { "\u{E767}" };
            Look {
                more: Some(Action::ShowPanel(Widget::Sound)),
                ..plain(symbol, "Zvuk", !muted, Action::ToggleMute)
            }
        }
        Tile::Clipboard => {
            let show = Action::ShowPanel(Widget::Clipboard);
            plain("\u{E77F}", "Schránka", false, show)
        }
        Tile::Battery => {
            let percent = status.battery.map_or(0, |battery| battery.percent);
            let show = Action::ShowPanel(Widget::Battery);
            let name = format!("Baterie {percent} %");
            plain(&battery_symbol(percent), &name, false, show)
        }
        Tile::Saver => {
            let on = status.battery.is_some_and(|battery| battery.saving);
            plain("\u{E863}", "Spořič baterie", on, open("batterysaver"))
        }
        Tile::Airplane => {
            let page = open("network-airplanemode");
            plain("\u{E709}", "Letadlo", false, page)
        }
        Tile::NightLight => plain("\u{F08C}", "Noční světlo", false, open("nightlight")),
        Tile::Focus => plain("\u{E708}", "Nerušit", false, open("notifications")),
        Tile::Project => {
            let choose = Action::Launch("DisplaySwitch.exe".into());
            plain("\u{EBC6}", "Promítat", false, choose)
        }
        Tile::Accessibility => {
            let page = open("easeofaccess");
            plain("\u{E776}", "Přístupnost", false, page)
        }
    }
}

/// Without a battery some tiles make no sense.
pub fn is_available(tile: Tile, model: &Model) -> bool {
    !matches!(tile, Tile::Battery | Tile::Saver) || model.status.battery.is_some()
}

fn tiles(view: &mut View, model: &Model, choosing: bool) {
    let state = match model.status.connection {
        Connection::Wifi => "Připojeno přes Wi-Fi",
        Connection::Cable => "Připojeno kabelem",
        Connection::Offline => "Odpojeno",
    };
    view.title("Nastavení", state);
    let available: Vec<Tile> = Tile::ALL
        .into_iter()
        .filter(|tile| is_available(*tile, model))
        .collect();
    for row in available.chunks(COLUMNS) {
        let top = view.block(TILE + 20.0);
        for (column, &tile) in row.iter().enumerate() {
            let width = (INNER - GAP * (COLUMNS as f32 - 1.0)) / COLUMNS as f32;
            let left = EDGE + column as f32 * (width + GAP);
            let mut look = look(tile, model);
            if choosing {
                (look.action, look.more) = (Action::PinTile(tile), None);
            }
            one(view, &look, (left, top, width));
            if choosing && model.settings.tiles.contains(&tile) {
                let place = area(left - 2.0, top - 2.0, width + 4.0, TILE + 4.0);
                view.add(place, Item::Outline, None);
            }
        }
    }
    if let Some(error) = &model.quick.error {
        view.message(&format!("Nepovedlo se: {error}"));
    }
    if let Some(volume) = model.status.volume {
        let symbol = if volume.muted { "\u{E74F}" } else { "\u{E767}" };
        slider(view, symbol, volume.level, Action::Volume);
    }
    if let Some(percent) = model.brightness {
        let value = percent as f32 / 100.0;
        slider(view, "\u{E706}", value, Action::Brightness);
    }
    let top = view.block(34.0);
    let place = area(EDGE + 4.0, top, INNER - 90.0, 34.0);
    if choosing {
        let text = "Klikni, co má být na liště";
        view.text(place, text, (Font::Small, Align::Left), 0.8);
    }
    let place = area(EDGE + INNER - 74.0, top, 34.0, 34.0);
    let choose = Action::ChooseTiles(!choosing);
    view.button(place, "\u{E718}", Font::Symbol, choosing, choose);
    let place = area(EDGE + INNER - 34.0, top, 34.0, 34.0);
    let settings = Action::Launch("ms-settings:".into());
    view.button(place, "\u{E713}", Font::Symbol, false, settings);
}

fn slider(view: &mut View, symbol: &'static str, value: f32, action: Action) {
    let top = view.block(38.0);
    let look = Item::Slider { symbol, value };
    view.add(area(EDGE, top, INNER, 38.0), look, Some(action));
}

fn one(view: &mut View, look: &Look, (left, top, width): (f32, f32, f32)) {
    let arrow = if look.more.is_some() { 32.0 } else { 0.0 };
    let place = area(left, top, width - arrow, TILE);
    let action = look.action.clone();
    view.button(place, &look.symbol, Font::Symbol, look.on, action);
    if let Some(more) = &look.more {
        let place = area(left + width - arrow + 2.0, top, arrow - 2.0, TILE);
        let symbol = "\u{E76C}";
        view.button(place, symbol, Font::SmallSymbol, look.on, more.clone());
    }
    let place = area(left, top + TILE + 2.0, width, 18.0);
    view.text(place, &look.name, (Font::Small, Align::Center), 0.9);
}

/// The way back, the name and a switch.
fn header(view: &mut View, name: &str, on: Option<bool>, what: Wireless) {
    let top = view.block(34.0);
    let place = area(EDGE, top, 34.0, 34.0);
    let back = Action::ShowQuick(Page::Tiles);
    view.button(place, "\u{E72B}", Font::Symbol, false, back);
    let place = area(EDGE + 46.0, top, INNER - 100.0, 34.0);
    view.text(place, name, (Font::Strong, Align::Left), 1.0);
    if let Some(on) = on {
        let place = area(EDGE + INNER - 44.0, top + 6.0, 40.0, 22.0);
        let action = Action::SetWireless(what, !on);
        view.add(place, Item::Switch(on), Some(action));
    }
}

fn devices(view: &mut View, model: &Model) {
    match model.quick.bluetooth {
        None => return view.message("Počítač nemá Bluetooth"),
        Some(false) => return view.message("Bluetooth je vypnuté"),
        Some(true) => {}
    }
    if model.quick.devices.is_empty() {
        return view.message("Žádné spárované zařízení");
    }
    for device in model.quick.devices.iter().take(8) {
        let top = view.block(38.0);
        let look = Item::Row {
            symbol: "\u{E702}",
            text: device.name.clone(),
            note: if device.connected { "Připojeno" } else { "" }.into(),
            selected: device.connected,
        };
        view.add(area(EDGE, top, INNER, 38.0), look, None);
    }
}
