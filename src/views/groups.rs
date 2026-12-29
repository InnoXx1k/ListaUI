//! Groups of programs, own names of programs, window layouts and the list of
//! everything that can be on the bar and on the desktop.

use super::home::{delete_button, write};
use super::{Action, EDGE, INNER, Look, State, Switch, View, desktop, quick};
use crate::apps::App;
use crate::bar;
use crate::graphics::{Align, Area, Font, area};
use crate::lang::t;
use crate::model::Model;
use crate::settings::{DesktopWidget, IslandPlace, Settings, Tile};
use crate::sound::Output;

/// Programs behind one button of the bar.
pub fn group(view: &mut View, model: &Model, number: u64) {
    const COLUMNS: usize = 4;
    const CELL: f32 = INNER / COLUMNS as f32;
    const HEIGHT: f32 = 76.0;
    let mut pins = model.settings.bar_pins.iter();
    let Some(group) = pins.find(|app| bar::pin_number(app) == number) else {
        return view.message(t("Skupina už není"));
    };
    view.title(&group.name, "");
    let rows = group.apps.len().div_ceil(COLUMNS);
    let top = view.block(rows as f32 * HEIGHT);
    for (index, app) in group.apps.iter().enumerate() {
        let left = EDGE + (index % COLUMNS) as f32 * CELL;
        let top = top + (index / COLUMNS) as f32 * HEIGHT;
        let place = area(left + 2.0, top, CELL - 4.0, HEIGHT - 4.0);
        view.add(place, Look::Hover, Some(Action::OpenApp(app.clone())));
        let icon = area(left + CELL / 2.0 - 18.0, top + 9.0, 36.0, 36.0);
        view.icon(icon, &app.path, &app.name);
        let label = area(left + 4.0, top + 49.0, CELL - 8.0, 18.0);
        view.text(label, &app.name, (Font::Small, Align::Center), 0.95);
    }
}

/// The name and the picture of a program or the name of a group.
pub fn naming(view: &mut View, app: &App, state: &State, settings: &Settings) {
    let top = view.block(44.0);
    let place = area(EDGE + 4.0, top, INNER - 8.0, 44.0);
    if app.is_group() {
        view.text(place, t("Název skupiny"), (Font::Strong, Align::Left), 1.0);
    } else {
        view.icon(
            area(EDGE + 4.0, top + 4.0, 36.0, 36.0),
            &app.path,
            &app.name,
        );
        let place = area(EDGE + 52.0, top, INNER - 56.0, 44.0);
        view.text(place, &app.name, (Font::Strong, Align::Left), 1.0);
    }
    write(view, &state.input, t("Nový název"));
    let mut buttons = vec![(t("Uložit název"), Action::Submit)];
    if !app.is_group() {
        buttons.push((t("Vybrat obrázek"), Action::ChoosePicture(app.clone())));
    }
    view.buttons(&buttons);
    if settings.custom.iter().any(|one| one.app.path == app.path) {
        view.buttons(&[(t("Vrátit původní"), Action::ForgetCustom(app.clone()))]);
    }
}

/// The name of speakers or headphones.
pub fn naming_output(view: &mut View, output: &Output, state: &State, settings: &Settings) {
    view.title(t("Název výstupu"), "");
    write(view, &state.input, t("Nový název"));
    view.buttons(&[(t("Uložit název"), Action::Submit)]);
    let mut own = settings.outputs.iter();
    if own.any(|own| own.id == output.id && !own.name.is_empty()) {
        let forget = Action::ForgetOutputName(output.id.clone());
        view.buttons(&[(t("Vrátit původní"), forget)]);
    }
}

pub fn layouts(view: &mut View, model: &Model, state: &State) {
    view.title(t("Rozložení oken"), "");
    let layouts = &model.settings.layouts;
    if layouts.is_empty() {
        view.message(t("Zatím žádné, ulož si to současné"));
    }
    view.count = layouts.len();
    view.visible = 8;
    for (index, layout) in layouts.iter().enumerate().skip(state.scroll).take(8) {
        let top = view.block(42.0);
        let place = area(EDGE, top, INNER, 42.0);
        let look = Look::Row {
            symbol: "\u{F246}".into(),
            text: layout.name.clone(),
            note: String::new(),
            selected: false,
        };
        view.add(place, look, Some(Action::UseLayout(index)));
        delete_button(view, top, 42.0, Action::DeleteLayout(index));
    }
    write(view, &state.input, t("Název pro současná okna"));
    view.buttons(&[(t("Uložit, jak jsou okna teď"), Action::Submit)]);
}

/// Everything in one place while the user arranges the bar and the desktop.
pub fn edit(view: &mut View, model: &Model) {
    let settings = &model.settings;
    view.title(t("Úpravy"), "");
    let mut parts: Vec<(&str, bool, Action)> = [
        (t("Statistiky"), Switch::ShowMeters),
        (t("Hledání"), Switch::ShowSearch),
        (t("Počasí"), Switch::ShowWeather),
        (t("Klávesnice"), Switch::ShowKeyboard),
        (t("Soukromí"), Switch::ShowPrivacy),
        (t("Liška"), Switch::ShowFox),
        (t("Roh s plochou"), Switch::ShowCorner),
    ]
    .map(|(name, switch)| {
        let on = *switch.of(&mut settings.clone());
        (name, on, Action::Toggle(switch))
    })
    .into();
    if settings.island == IslandPlace::Off {
        let music = Switch::ShowMusic;
        parts.push((t("Hudba"), settings.show_music, Action::Toggle(music)));
    }
    section(view, t("Na liště"), &parts);

    let tiles = Tile::ALL.into_iter();
    let tiles = tiles.filter(|tile| quick::is_available(*tile, model));
    let looks: Vec<_> = tiles
        .map(|tile| (tile, quick::look(tile, model).name))
        .collect();
    let tiles: Vec<_> = looks
        .iter()
        .map(|(tile, name)| {
            let on = settings.tiles.contains(tile);
            (name.as_str(), on, Action::PinTile(*tile))
        })
        .collect();
    section(view, t("Tlačítka na liště"), &tiles);

    let widgets = DesktopWidget::ALL.map(|kind| {
        let on = settings.desktop.iter().any(|placed| placed.kind == kind);
        (desktop::name(kind), on, Action::ToggleDesktop(kind))
    });
    section(view, t("Widgety na ploše"), &widgets);
    let top = view.block(32.0);
    let hint = t("Tažením přesouváš, křížkem skryješ.");
    let place = area(EDGE + 4.0, top, INNER - 8.0, 32.0);
    view.text(place, hint, (Font::Body, Align::Left), 0.65);
    view.buttons(&[(t("Hotovo"), Action::Close)]);
}

fn section(view: &mut View, name: &str, parts: &[(&str, bool, Action)]) {
    const COLUMNS: usize = 3;
    const HEIGHT: f32 = 28.0;
    const SPACE: f32 = 4.0;
    let width = (INNER - SPACE * (COLUMNS as f32 - 1.0)) / COLUMNS as f32;
    let rows = parts.len().div_ceil(COLUMNS) as f32;
    let top = view.block(18.0 + rows * (HEIGHT + SPACE));
    let place = area(EDGE + 4.0, top, INNER, 16.0);
    view.text(place, name, (Font::Small, Align::Left), 0.65);
    for (index, (name, on, action)) in parts.iter().enumerate() {
        let left = EDGE + (index % COLUMNS) as f32 * (width + SPACE);
        let top = top + 18.0 + (index / COLUMNS) as f32 * (HEIGHT + SPACE);
        let place: Area = area(left, top, width, HEIGHT);
        view.button(place, name, Font::Small, *on, action.clone());
    }
}
