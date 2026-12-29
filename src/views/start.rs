//! Start: search, pinned programs and recent files, and ways to turn the
//! computer off.

use super::search::{self, Found};
use super::{Action, Look, State, Switch, View};
use crate::apps::{App, plain, search};
use crate::calc;
use crate::graphics::{Align, Area, FOX, Font, area};
use crate::http::encode;
use crate::lang::{fill, t};
use crate::model::Model;
use crate::system::{Leave, user_name};
use crate::windows_list::Window;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

const WIDTH: f32 = 500.0;
const HEIGHT: f32 = 600.0;
const EDGE: f32 = 16.0;
const INNER: f32 = WIDTH - 2.0 * EDGE;
const COLUMNS: usize = 5;
const CELL_WIDTH: f32 = INNER / COLUMNS as f32;
const CELL_HEIGHT: f32 = 78.0;
/// Rows with the results of the search.
const ROW: f32 = 40.0;
const ROWS: usize = 11;
const BOTTOM: f32 = HEIGHT - 58.0;

pub fn start(model: &Model, state: &State) -> View {
    let mut view = View {
        width: WIDTH,
        height: HEIGHT,
        ..Default::default()
    };
    let place = area(EDGE, EDGE, INNER, 42.0);
    view.input(place, &state.input, t("Hledat aplikace, soubory a web"));
    if state.input.trim().is_empty() {
        overview(&mut view, model, state.scroll);
    } else {
        results(&mut view, model, state);
    }

    let place = area(EDGE + 4.0, BOTTOM + 11.0, 32.0, 32.0);
    let user = user_name();
    let letter: String = user.chars().take(1).flat_map(char::to_uppercase).collect();
    let account = Action::Launch("ms-settings:yourinfo".into());
    view.button(place, &letter, Font::Strong, true, account);
    let place = area(EDGE + 46.0, BOTTOM + 11.0, 220.0, 32.0);
    view.text(place, &user, (Font::Strong, Align::Left), 1.0);
    let buttons = [
        (FOX, Action::OpenSettings),
        ("\u{E713}", Action::Launch("ms-settings:".into())),
        ("\u{E72E}", Action::Leave(Leave::Lock)),
        ("\u{E7E8}", Action::ShowWaysToLeave),
    ];
    for (index, (symbol, action)) in buttons.into_iter().enumerate() {
        let left = WIDTH - EDGE - 158.0 + index as f32 * 40.0;
        let place = area(left, BOTTOM + 10.0, 34.0, 34.0);
        view.button(place, symbol, Font::Symbol, false, action);
    }
    view
}

/// Only the search, without the rest of Start.
pub fn search_only(model: &Model, state: &State) -> View {
    let mut view = View {
        width: WIDTH,
        height: 72.0 + ROWS as f32 * ROW + EDGE,
        ..Default::default()
    };
    let place = area(EDGE, EDGE, INNER, 42.0);
    view.input(place, &state.input, t("Hledat aplikace, soubory a web"));
    if !state.input.trim().is_empty() {
        results(&mut view, model, state);
        return view;
    }
    let mut top = 68.0;
    if !model.recent.is_empty() {
        recent_heading(&mut view, &mut top, model);
        for file in shown_files(model) {
            let place = area(EDGE, top, INNER, ROW - 4.0);
            result(&mut view, place, file);
            top += ROW;
        }
    }
    pinned(&mut view, model, top);
    view
}

fn heading(view: &mut View, top: &mut f32, text: &str) {
    let place = area(EDGE + 4.0, *top, INNER, 22.0);
    view.text(place, text, (Font::Small, Align::Left), 0.65);
    *top += 24.0;
}

/// Nothing when the user has closed the section.
fn shown_files(model: &Model) -> &[App] {
    if model.settings.show_recent {
        &model.recent
    } else {
        &[]
    }
}

/// The arrow next to it opens and closes the section.
fn recent_heading(view: &mut View, top: &mut f32, model: &Model) {
    let toggle = Action::Toggle(Switch::ShowRecent);
    let place = area(EDGE, *top - 2.0, 92.0, 24.0);
    view.add(place, Look::Hover, Some(toggle));
    let symbol = if model.settings.show_recent {
        "\u{E70D}"
    } else {
        "\u{E76C}"
    };
    let place = area(EDGE + 66.0, *top, 20.0, 22.0);
    view.text(place, symbol, (Font::SmallSymbol, Align::Center), 0.7);
    heading(view, top, t("Nedávné"));
}

fn overview(view: &mut View, model: &Model, scroll: usize) {
    let mut top = 68.0;
    let pinned_rows = model.settings.pinned.len().div_ceil(COLUMNS);
    let recent = shown_files(model).len().div_ceil(2) as f32 * 38.0 + 28.0;
    let space = BOTTOM - top - 24.0 - if model.recent.is_empty() { 0.0 } else { recent };
    view.visible = (space / CELL_HEIGHT) as usize;
    view.count = pinned_rows;
    let skipped = scroll.min(pinned_rows.saturating_sub(view.visible));
    top = pinned_grid(view, model, top, skipped, view.visible);
    if !model.recent.is_empty() {
        recent_heading(view, &mut top, model);
        for (index, file) in shown_files(model).iter().enumerate() {
            let left = EDGE + (index % 2) as f32 * INNER / 2.0;
            let row = top + (index / 2) as f32 * 38.0;
            let place = area(left, row, INNER / 2.0 - 6.0, 36.0);
            result(view, place, file);
        }
    }
}

/// Without pins, tells how to add them.
fn pinned(view: &mut View, model: &Model, top: f32) {
    let rows = ((view.height - top - 24.0) / CELL_HEIGHT) as usize;
    pinned_grid(view, model, top, 0, rows);
}

fn pinned_grid(view: &mut View, model: &Model, top: f32, skipped: usize, rows: usize) -> f32 {
    let mut top = top;
    heading(view, &mut top, t("Připnuté"));
    let pinned = &model.settings.pinned;
    if pinned.is_empty() {
        let place = area(EDGE, top, INNER, 72.0);
        view.add(place, Look::Card, None);
        let place = area(EDGE + 16.0, top + 14.0, INNER - 32.0, 50.0);
        let hint = t(
            "Napiš název aplikace a špendlíkem u výsledku ji sem připneš. Hledání umí i počítat: zkus 15 % z 200 nebo 100 eur.",
        );
        view.text(place, hint, (Font::Body, Align::Left), 0.75);
        return top + 80.0;
    }
    let shown = pinned.iter().skip(skipped * COLUMNS).take(rows * COLUMNS);
    grid(view, shown, top)
}

/// Returns where the grid ends.
fn grid<'a>(view: &mut View, apps: impl Iterator<Item = &'a App>, top: f32) -> f32 {
    let mut bottom = top;
    for (index, app) in apps.enumerate() {
        let left = EDGE + (index % COLUMNS) as f32 * CELL_WIDTH;
        let row = top + (index / COLUMNS) as f32 * CELL_HEIGHT;
        let place = area(left + 2.0, row, CELL_WIDTH - 4.0, CELL_HEIGHT - 4.0);
        launcher(view, place, &app.path);
        let icon = area(left + CELL_WIDTH / 2.0 - 18.0, row + 9.0, 36.0, 36.0);
        view.icon(icon, &app.path, &app.name);
        let label = area(left + 4.0, row + 50.0, CELL_WIDTH - 8.0, 18.0);
        view.text(label, &app.name, (Font::Small, Align::Center), 0.95);
        bottom = row + CELL_HEIGHT;
    }
    bottom
}

/// Invisible until the pointer comes over it.
fn launcher(view: &mut View, place: Area, path: &str) {
    view.add(place, Look::Hover, Some(Action::Launch(path.to_string())));
}

fn result(view: &mut View, place: Area, app: &App) {
    launcher(view, place, &app.path);
    let icon = area(place.left + 8.0, place.top + 6.0, 24.0, 24.0);
    view.icon(icon, &app.path, &app.name);
    let width = place.right - place.left - 48.0;
    let text = area(
        place.left + 42.0,
        place.top,
        width,
        place.bottom - place.top,
    );
    view.text(text, &app.name, (Font::Normal, Align::Left), 1.0);
}

/// One line of what was found.
enum Line<'a> {
    App(&'a App),
    Window(&'a Window),
    Other(Found),
    /// Says that the rates of currencies are on their way.
    Waiting(String),
}

fn results(view: &mut View, model: &Model, state: &State) {
    if let Some(error) = &model.installed.error {
        let place = area(EDGE, view.height - 88.0, INNER, 24.0);
        let text = fill(t("Aplikace se nenačetly: {}"), &[error]);
        view.text(place, &text, (Font::Small, Align::Center), 0.7);
    }
    let lines = lines(state.input.trim(), model);
    view.count = lines.len();
    view.visible = ROWS;
    view.is_list = true;
    let shown = lines.iter().enumerate().skip(state.scroll).take(ROWS);
    for (row, (index, line)) in shown.enumerate() {
        let place = area(EDGE, 72.0 + row as f32 * ROW, INNER, ROW - 4.0);
        let action = one_line(view, model, place, line);
        if index == state.selected {
            view.add(place, Look::Outline, None);
            view.keys = action
                .map(|action| (VK_RETURN, false, action))
                .into_iter()
                .collect();
        }
    }
}

/// Everything that fits the text, the best first.
fn lines<'a>(text: &str, model: &'a Model) -> Vec<Line<'a>> {
    const FIRST_APPS: usize = 5;
    const WINDOWS: usize = 3;
    let mut lines = Vec::new();
    match calc::answer(text, &model.rates) {
        Some(answer) => lines.push(Line::Other(Found {
            symbol: "\u{E8EF}".into(),
            text: format!("= {answer}"),
            note: t("Enter zkopíruje").into(),
            action: Action::CopyText(answer),
        })),
        None if calc::needs_rates(text) => lines.push(Line::Waiting(match &model.rates.error {
            Some(error) => fill(t("Kurzy se nenačetly: {}"), &[error]),
            None => t("Načítám kurzy ČNB…").into(),
        })),
        None => {}
    }
    lines.extend(search::orders(text, model).into_iter().map(Line::Other));
    let mut apps = search(&model.installed.apps, text).into_iter();
    lines.extend(apps.by_ref().take(FIRST_APPS).map(Line::App));
    let wanted = plain(text);
    let windows = model.windows.iter();
    let windows = windows.filter(|window| plain(&window.title).contains(&wanted));
    lines.extend(windows.take(WINDOWS).map(Line::Window));
    // An order to turn a tile on or off already shows it.
    for found in search::tiles(text, model)
        .into_iter()
        .chain(search::pages(text))
        .chain(search::copied(text, model))
    {
        lines.push(Line::Other(found));
    }
    lines.extend(apps.map(Line::App));
    // Windows searches the files, the browser searches the web.
    let query = encode(text);
    let elsewhere = [
        (
            "\u{E8B7}",
            t("Hledat soubory"),
            format!("search-ms:query={query}"),
        ),
        (
            "\u{E774}",
            t("Hledat na webu"),
            format!("https://www.google.com/search?q={query}"),
        ),
    ];
    lines.extend(elsewhere.map(|(symbol, name, target)| {
        Line::Other(Found {
            symbol: symbol.into(),
            text: format!("{name}: {text}"),
            note: String::new(),
            action: Action::Launch(target),
        })
    }));
    lines
}

/// Returns what a click on the line does.
fn one_line(view: &mut View, model: &Model, place: Area, line: &Line) -> Option<Action> {
    let row = |symbol: &str, text: &str, note: &str| Look::Row {
        symbol: symbol.into(),
        text: text.into(),
        note: note.into(),
        selected: false,
    };
    match line {
        Line::App(app) => {
            result(view, place, app);
            let pinned = model.settings.pinned.contains(app);
            let pin = Action::PinApp((*app).clone());
            let symbol = if pinned { "\u{E77A}" } else { "\u{E718}" };
            let place = area(place.right - 34.0, place.top + 4.0, 28.0, 28.0);
            view.button(place, symbol, Font::SmallSymbol, false, pin);
            Some(Action::Launch(app.path.clone()))
        }
        Line::Window(window) => {
            let show = Action::ShowWindow(window.hwnd);
            view.add(place, Look::Hover, Some(show.clone()));
            let icon = area(place.left + 8.0, place.top + 6.0, 24.0, 24.0);
            view.icon(icon, &window.path, &window.title);
            let width = place.right - place.left;
            let text = area(place.left + 42.0, place.top, width - 150.0, ROW - 4.0);
            view.text(text, &window.title, (Font::Normal, Align::Left), 1.0);
            let note = area(place.right - 104.0, place.top, 94.0, ROW - 4.0);
            view.text(note, t("Otevřené okno"), (Font::Small, Align::Right), 0.6);
            Some(show)
        }
        Line::Other(found) => {
            let look = row(&found.symbol, &found.text, &found.note);
            view.add(place, look, Some(found.action.clone()));
            Some(found.action.clone())
        }
        Line::Waiting(text) => {
            view.add(place, row("\u{E8EF}", text, ""), None);
            None
        }
    }
}
