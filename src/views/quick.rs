//! Quick settings and the lists that open next to their tiles.

use super::{Action, Details, EDGE, GAP, INNER, Look as Item, State, View};
use crate::bar::{Widget, battery_symbol};
use crate::displays::Projection;
<<<<<<< HEAD
use crate::graphics::{Align, Font, area};
=======
use crate::graphics::{Align, FOX, Font, area};
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
use crate::lang::{fill, t};
use crate::model::Model;
use crate::network::{Connection, Network, Networks};
use crate::quick::Part;
use crate::settings::Tile;
use crate::system::Leave;
<<<<<<< HEAD
use crate::views::minutes;
=======
use crate::views::{PERCENT, minutes, notifications};
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5

/// What clicks on the tiles do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Use,
    /// Choose buttons for the bar.
    PinToBar,
    /// Choose tiles for the quick settings.
    Edit,
}

const TILE: f32 = 42.0;

/// How a tile looks and what it does.
pub struct Look {
    pub symbol: String,
    pub name: String,
    pub on: bool,
    pub action: Action,
    /// What the arrow opens.
    pub more: Option<Widget>,
}

fn plain(symbol: &str, name: &str, on: bool, action: Action) -> Look {
    Look {
        symbol: symbol.into(),
        name: name.into(),
        on,
        action,
        more: None,
    }
}

fn open(page: &str) -> Action {
    Action::Open(format!("ms-settings:{page}"))
}

pub fn look(tile: Tile, model: &Model) -> Look {
    let quick = &model.quick;
    let status = &model.status;
    // The settings explain why the computer cannot do it.
    let part = |symbol, name, part, page| {
        let action = match quick.of(part) {
            Some(on) => Action::SetPart(part, !on),
            None => open(page),
        };
        plain(symbol, name, quick.of(part) == Some(true), action)
    };
    match tile {
        Tile::Wifi => Look {
            more: Some(Widget::Wifi),
            ..part("\u{E701}", "Wi-Fi", Part::Wifi, "network-wifi")
        },
        Tile::Bluetooth => {
            let device = quick.devices.iter().find(|device| device.connected);
            let name = device.map_or("Bluetooth", |device| &device.name);
            Look {
                more: Some(Widget::Bluetooth),
                ..part("\u{E702}", name, Part::Bluetooth, "bluetooth")
            }
        }
        Tile::Hotspot => {
            let page = "network-mobilehotspot";
            part("\u{E88A}", "Hotspot", Part::Hotspot, page)
        }
        Tile::Sound => {
            let muted = status.volume.is_none_or(|volume| volume.muted);
            let symbol = if muted { "\u{E74F}" } else { "\u{E767}" };
            Look {
                more: Some(Widget::Sound),
                ..plain(symbol, t("Zvuk"), !muted, Action::ToggleMute)
            }
        }
        Tile::Clipboard => {
            let show = Action::ShowPanel(Widget::Clipboard);
            plain("\u{E77F}", t("Schránka"), false, show)
        }
        Tile::Battery => {
            let percent = status.battery.map_or(0, |battery| battery.percent);
            let show = Action::ShowPanel(Widget::Battery);
            let name = fill(t("Baterie {} %"), &[&percent]);
            plain(&battery_symbol(percent), &name, false, show)
        }
        Tile::Saver => part("\u{E863}", t("Spořič baterie"), Part::Saver, "batterysaver"),
        Tile::Airplane => {
            let page = "network-airplanemode";
            part("\u{E709}", t("Letadlo"), Part::Airplane, page)
<<<<<<< HEAD
        }
        Tile::NightLight => part(
            "\u{F08C}",
            t("Noční světlo"),
            Part::NightLight,
            "nightlight",
        ),
        Tile::Focus => part("\u{E708}", t("Nerušit"), Part::Focus, "notifications"),
=======
        }
        Tile::NightLight => part(
            "\u{F08C}",
            t("Noční světlo"),
            Part::NightLight,
            "nightlight",
        ),
        // Windows itself stays silent while ours are shown.
        Tile::Focus if model.settings.own_banners => {
            let on = model.settings.is_quiet();
            let name = notifications::quiet_name(model);
            plain("\u{E708}", &name, on, Action::ToggleQuiet)
        }
        Tile::Focus => part("\u{E708}", t("Nerušit"), Part::Focus, "notifications"),
        Tile::Notifications => {
            let symbol = if model.settings.is_quiet() {
                "\u{E7ED}"
            } else {
                "\u{EA8F}"
            };
            let show = Action::ShowPanel(Widget::Notifications);
            plain(symbol, t("Oznámení"), false, show)
        }
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        Tile::Project => {
            let show = Action::ShowPanel(Widget::Project);
            plain("\u{EBC6}", t("Promítat"), false, show)
        }
        Tile::Accessibility => plain("\u{E776}", t("Přístupnost"), false, open("easeofaccess")),
        Tile::Microphone => {
            let on = quick.of(Part::Microphone) == Some(true);
            let symbol = if on { "\u{E720}" } else { "\u{EC54}" };
            part(symbol, t("Mikrofon"), Part::Microphone, "sound")
        }
        Tile::Awake => plain("\u{EC32}", t("Neusínat"), model.awake, Action::ToggleAwake),
        Tile::Dark => part("\u{E793}", t("Tmavý režim"), Part::Dark, "colors"),
        Tile::Screenshot => {
            let cut = Action::Launch("ms-screenclip:".into());
            plain("\u{E722}", t("Výřez"), false, cut)
        }
        Tile::Picker => plain("\u{EF3C}", t("Kapátko"), false, Action::PickColor),
        Tile::Hdr => part("\u{E7F4}", "HDR", Part::Hdr, "display"),
        Tile::Refresh => {
            let name = format!("{} Hz", quick.rates.used);
            let show = Action::ShowPanel(Widget::Refresh);
            plain("\u{E895}", &name, false, show)
        }
        Tile::Game => plain(
            "\u{E7FC}",
            t("Herní režim"),
            model.playing,
            Action::TogglePlaying,
        ),
        Tile::Profile => {
            let settings = &model.settings;
            let name = &settings.profiles[settings.profile].name;
            let show = Action::ShowPanel(Widget::Profiles);
            plain("\u{E77B}", name, false, show)
        }
        Tile::Shuffle => {
            let shuffle = Action::ShuffleWallpapers;
            plain("\u{E8B1}", t("Jiná tapeta"), false, shuffle)
        }
        Tile::Timer => {
            let left = model.timer.as_ref().map(|timer| minutes(timer.left as u32));
            let show = Action::ShowPanel(Widget::Timer);
            let name = left.as_deref().unwrap_or(t("Časovač"));
            plain("\u{E916}", name, left.is_some(), show)
        }
        Tile::Lock => plain("\u{E72E}", t("Zamknout"), false, Action::Leave(Leave::Lock)),
        Tile::Desktop => plain("\u{E8FC}", t("Plocha"), false, Action::ShowDesktop),
    }
}

/// What a click on the button on the bar opens.
pub fn panel_of(look: &Look) -> Option<Widget> {
    match look.action {
        Action::ShowPanel(widget) => Some(widget),
        // Muting is on the wheel button, the click opens the volume.
        _ => look.more,
    }
}

/// Without the right hardware some tiles make no sense.
pub fn is_available(tile: Tile, model: &Model) -> bool {
    match tile {
        Tile::Battery | Tile::Saver => model.status.battery.is_some(),
        Tile::Hdr => model.quick.of(Part::Hdr).is_some(),
        Tile::Microphone => model.quick.of(Part::Microphone).is_some(),
        _ => true,
    }
}

pub fn quick(view: &mut View, model: &Model, mode: Mode) {
    let state = match model.status.connection {
        Connection::Wifi => t("Připojeno přes Wi-Fi"),
        Connection::Cable => t("Připojeno kabelem"),
        Connection::Offline => t("Odpojeno"),
    };
    let settings = &model.settings;
    // Smaller tiles, so that all of them fit on small screens.
    let (columns, chosen) = match mode {
        Mode::Use => (3, &settings.quick_tiles),
        Mode::PinToBar => (4, &settings.tiles),
        Mode::Edit => (4, &settings.quick_tiles),
    };
    match mode {
        Mode::Use => view.title(t("Nastavení"), state),
        Mode::PinToBar => view.title(t("Klikni, co má být na liště"), ""),
        Mode::Edit => view.title(t("Klikni, co má být tady v nastavení"), ""),
    }
<<<<<<< HEAD
    let shown = |tile: &Tile| mode != Mode::Use || chosen.contains(tile);
    let tiles: Vec<Tile> = Tile::ALL
=======
    // As the user arranged them, then those that can be added.
    let rest = Tile::ALL.iter().filter(|tile| !chosen.contains(tile));
    let rest = rest.filter(|_| mode != Mode::Use);
    let tiles: Vec<Tile> = match mode {
        Mode::PinToBar => Tile::ALL.to_vec(),
        _ => chosen.iter().chain(rest).copied().collect(),
    };
    let tiles: Vec<Tile> = tiles
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        .into_iter()
        .filter(|tile| is_available(*tile, model) && shown(tile))
        .collect();
    let width = (INNER - GAP * (columns as f32 - 1.0)) / columns as f32;
    for row in tiles.chunks(columns) {
        let top = view.block(TILE + 18.0);
        for (column, &tile) in row.iter().enumerate() {
            let left = EDGE + column as f32 * (width + GAP);
            let mut look = look(tile, model);
            match mode {
                Mode::Use => {}
                Mode::PinToBar => (look.action, look.more) = (Action::PinTile(tile), None),
                Mode::Edit => (look.action, look.more) = (Action::ChooseTile(tile), None),
            }
            one(view, &look, (left, top, width));
<<<<<<< HEAD
=======
            let place = area(left - 2.0, top - 2.0, width + 4.0, TILE + 20.0);
            if mode == Mode::Use || mode == Mode::Edit && chosen.contains(&tile) {
                view.tiles.push((tile, place));
            }
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
            if mode != Mode::Use && chosen.contains(&tile) {
                let place = area(left - 2.0, top - 2.0, width + 4.0, TILE + 4.0);
                view.add(place, Item::Outline, None);
            }
        }
    }
    if let Some(error) = &model.quick.error {
        view.message(&fill(t("Nepovedlo se: {}"), &[error]));
    }
    if mode == Mode::Use {
        if let Some(volume) = model.status.volume {
            let symbol = if volume.muted { "\u{E74F}" } else { "\u{E767}" };
            slider(view, symbol, volume.level, Action::Volume);
        }
        if let Some(percent) = model.brightness {
            let value = percent as f32 / 100.0;
            slider(view, "\u{E706}", value, Action::Brightness);
        }
    }
    let top = view.block(34.0);
    let of = |wanted: Mode| if mode == wanted { Mode::Use } else { wanted };
<<<<<<< HEAD
    let buttons = [
        ("\u{E70F}", Mode::Edit),
        ("\u{E718}", Mode::PinToBar),
        ("\u{E713}", Mode::Use),
    ];
    for (index, (symbol, wanted)) in buttons.into_iter().enumerate() {
        let left = EDGE + INNER - 114.0 + index as f32 * 40.0;
        let action = match wanted {
            Mode::Use => Action::Launch("ms-settings:".into()),
            _ => Action::ChooseTiles(of(wanted)),
        };
        let selected = mode == wanted && mode != Mode::Use;
=======
    let choose = |wanted| (Action::ChooseTiles(of(wanted)), mode == wanted);
    let windows = Action::Launch("ms-settings:".into());
    let buttons = [
        ("\u{E70F}", choose(Mode::Edit)),
        ("\u{E718}", choose(Mode::PinToBar)),
        ("\u{E713}", (windows, false)),
        (FOX, (Action::OpenSettings, false)),
    ];
    for (index, (symbol, (action, selected))) in buttons.into_iter().enumerate() {
        let left = EDGE + INNER - 154.0 + index as f32 * 40.0;
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        let place = area(left, top, 34.0, 34.0);
        view.button(place, symbol, Font::Symbol, selected, action);
    }
    if mode == Mode::Use {
<<<<<<< HEAD
        let place = area(EDGE + 4.0, top, INNER - 124.0, 34.0);
        let hint = t("Tužkou přidáš další dlaždice");
=======
        let place = area(EDGE + 4.0, top, INNER - 160.0, 34.0);
        let hint = t("Dlaždice přesuneš tažením");
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        view.text(place, hint, (Font::Small, Align::Left), 0.55);
    }
}

fn slider(view: &mut View, symbol: &'static str, value: f32, action: Action) {
    let top = view.block(38.0);
    let look = Item::Slider {
        symbol,
        value,
        range: PERCENT,
    };
    view.add(area(EDGE, top, INNER, 38.0), look, Some(action));
}

fn one(view: &mut View, look: &Look, (left, top, width): (f32, f32, f32)) {
    let arrow = if look.more.is_some() { 32.0 } else { 0.0 };
    let place = area(left, top, width - arrow, TILE);
    let action = look.action.clone();
    view.button(place, &look.symbol, Font::Symbol, look.on, action);
    if let Some(more) = look.more {
        let place = area(left + width - arrow + 2.0, top, arrow - 2.0, TILE);
        let (symbol, show) = ("\u{E76C}", Action::ShowPanel(more));
        view.button(place, symbol, Font::SmallSymbol, look.on, show);
    }
    let place = area(left, top + TILE + 1.0, width, 17.0);
    view.text(place, &look.name, (Font::Small, Align::Center), 0.9);
}

/// The name and a switch.
fn header(view: &mut View, name: &str, part: Part, model: &Model) {
    let top = view.block(30.0);
    let place = area(EDGE + 4.0, top, INNER - 60.0, 30.0);
    view.text(place, name, (Font::Strong, Align::Left), 1.0);
    if let Some(on) = model.quick.of(part) {
        let place = area(EDGE + INNER - 44.0, top + 4.0, 40.0, 22.0);
        view.add(place, Item::Switch(on), Some(Action::SetPart(part, !on)));
    }
}

pub fn wifi(view: &mut View, model: &Model, details: &Details) {
    header(view, "Wi-Fi", Part::Wifi, model);
    let Details::Networks(networks) = details else {
        unreachable!("the list of networks has its own details");
    };
    match networks {
        Networks::Found(list) if list.is_empty() => view.message(t("Hledám sítě…")),
        Networks::Found(list) => {
            for network in list.iter().take(7) {
                network_row(view, network);
            }
        }
        Networks::NoAdapter => view.message(t("Počítač nemá Wi-Fi")),
        Networks::TurnedOff => view.message(t("Wi-Fi je vypnutá")),
        Networks::Failed(code) => {
            view.message(&fill(t("Sítě nejde načíst (chyba {})"), &[code]));
        }
        Networks::LocationDenied => {
            view.message(t("Windows ukáže sítě až po povolení polohy"));
            view.buttons(&[(t("Povolit polohu"), open("privacy-location"))]);
        }
    }
    view.buttons(&[(t("Další nastavení Wi-Fi"), open("network-wifi"))]);
}

fn network_row(view: &mut View, network: &Network) {
    let action = match &network.profile {
        _ if network.connected => None,
        Some(profile) => Some(Action::Connect(profile.clone())),
        // A new network may need a password, which Windows asks for itself.
        None => Some(open("network-wifi")),
    };
    let note = match (network.connected, &network.profile) {
        (true, _) => t("Připojeno").into(),
        (false, Some(_)) => fill(t("Uložená · {} %"), &[&network.signal]),
        (false, None) => format!("{} %", network.signal),
    };
    let symbol = if network.secured {
        "\u{E72E}"
    } else {
        "\u{E701}"
    };
    row(view, symbol, &network.name, note, network.connected, action);
}

fn row(
    view: &mut View,
    symbol: &'static str,
    text: &str,
    note: String,
    selected: bool,
    action: Option<Action>,
) {
    let top = view.block(38.0);
    let look = Item::Row {
        symbol,
        text: text.into(),
        note,
        selected,
    };
    view.add(area(EDGE, top, INNER, 38.0), look, action);
}

pub fn bluetooth(view: &mut View, model: &Model) {
    header(view, "Bluetooth", Part::Bluetooth, model);
    match model.quick.of(Part::Bluetooth) {
        None => view.message(t("Počítač nemá Bluetooth")),
        Some(false) => view.message(t("Bluetooth je vypnuté")),
        Some(true) if model.quick.devices.is_empty() => {
            view.message(t("Žádné spárované zařízení"));
        }
        Some(true) => {
            for device in model.quick.devices.iter().take(8) {
                let percent = |percent| format!("{percent} %");
                let note = match (device.battery, device.connected) {
                    (Some(battery), true) => percent(battery),
                    (_, true) => t("Připojeno").into(),
                    (_, false) => String::new(),
                };
                let on = device.connected;
                row(view, "\u{E702}", &device.name, note, on, None);
            }
        }
    }
    view.buttons(&[(t("Přidat nebo připojit zařízení"), open("bluetooth"))]);
}

pub fn project(view: &mut View, model: &Model) {
    view.title(t("Promítat"), "");
    for projection in Projection::ALL {
        let (symbol, name) = match projection {
            Projection::FirstOnly => ("\u{E7F4}", t("Jenom obrazovka počítače")),
            Projection::Duplicate => ("\u{E8C8}", t("Duplikovat")),
            Projection::Extend => ("\u{E740}", t("Rozšířit")),
            Projection::SecondOnly => ("\u{EBC6}", t("Jenom druhá obrazovka")),
        };
        let used = model.quick.projection == Some(projection);
        let choose = (!used).then_some(Action::Project(projection));
        row(view, symbol, name, String::new(), used, choose);
    }
    let cast = Action::Launch("ms-settings-connectabledevices:devicediscovery".into());
    view.buttons(&[
        (t("Bezdrátový displej"), cast),
        (t("Další nastavení"), open("display")),
    ]);
}

pub fn refresh(view: &mut View, model: &Model) {
    view.title(t("Obnovovací frekvence"), "");
    let rates = &model.quick.rates;
    for &rate in rates.all.iter().rev().take(8) {
        let used = rate == rates.used;
        let choose = (!used).then_some(Action::SetRate(rate));
        let name = format!("{rate} Hz");
        row(view, "\u{E895}", &name, String::new(), used, choose);
    }
    view.buttons(&[(t("Další nastavení"), open("display-advanced"))]);
}

pub fn profiles(view: &mut View, model: &Model) {
    view.title(t("Profil"), "");
    let settings = &model.settings;
    for (index, profile) in settings.profiles.iter().enumerate() {
        let used = index == settings.profile;
        let choose = (!used).then_some(Action::UseProfile(index));
        row(view, "\u{E77B}", &profile.name, String::new(), used, choose);
    }
}

/// Files put aside. They can be dragged out again.
pub fn shelf(view: &mut View, model: &Model, state: &State) {
    let files = &model.shelf.files;
    view.title(t("Polička"), "");
    if files.is_empty() {
        view.message(t("Přetáhni sem soubory"));
        return;
    }
    view.count = files.len();
    view.visible = 8;
    for (index, file) in files.iter().enumerate().skip(state.scroll).take(8) {
        let top = view.block(40.0);
        let place = area(EDGE, top, INNER, 40.0);
        view.add(place, Item::Hover, Some(Action::DragOut(file.clone())));
        let name = crate::shelf::name(file);
        view.icon(area(EDGE + 8.0, top + 6.0, 28.0, 28.0), file, name);
        let place = area(EDGE + 46.0, top, INNER - 86.0, 40.0);
        view.text(place, name, (Font::Normal, Align::Left), 1.0);
        let place = area(EDGE + INNER - 32.0, top + 7.0, 26.0, 26.0);
        let remove = Action::TakeFromShelf(index);
        view.button(place, "\u{E711}", Font::SmallSymbol, false, remove);
    }
    view.buttons(&[(t("Vyprázdnit"), Action::ClearShelf)]);
    let top = view.block(18.0);
    let place = area(EDGE, top, INNER, 18.0);
    let hint = t("Klik otevře, přetažením vezmeš soubor jinam");
    view.text(place, hint, (Font::Small, Align::Center), 0.55);
}

/// The colour under the pointer.
pub fn picker(rgb: [u8; 3]) -> View {
    let mut view = View {
        width: 132.0,
        height: 44.0,
        ..Default::default()
    };
    let color = crate::graphics::rgba(u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]), 1.0);
    view.add(area(8.0, 8.0, 28.0, 28.0), Item::Swatch(color), None);
    let place = area(46.0, 0.0, 80.0, 44.0);
    view.text(place, &hex(rgb), (Font::Strong, Align::Left), 1.0);
    view
}

pub fn hex([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}
