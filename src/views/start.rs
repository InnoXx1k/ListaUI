//! Start: search, pinned and all programs, and ways to turn the computer off.

use super::{Action, Look, State, View};
use crate::apps::{App, search};
use crate::graphics::{Align, Area, Font, area};
use crate::http::encode;
use crate::model::Model;
use crate::system::{Leave, user_name};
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

pub fn start(model: &Model, state: &State, leaving: bool) -> View {
    let mut view = View {
        width: WIDTH,
        height: HEIGHT,
        ..Default::default()
    };
    let place = area(EDGE, EDGE, INNER, 42.0);
    view.input(place, &state.input, "Hledat aplikace, soubory a web");
    if leaving {
        ways_to_leave(&mut view);
    } else if state.input.trim().is_empty() {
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
        ("\u{E713}", Action::Launch("ms-settings:".into())),
        ("\u{E72E}", Action::Leave(Leave::Lock)),
        ("\u{E7E8}", Action::ShowLeaving(!leaving)),
    ];
    for (index, (symbol, action)) in buttons.into_iter().enumerate() {
        let left = WIDTH - EDGE - 118.0 + index as f32 * 40.0;
        let place = area(left, BOTTOM + 10.0, 34.0, 34.0);
        let selected = leaving && index == 2;
        view.button(place, symbol, Font::Symbol, selected, action);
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
    view.input(place, &state.input, "Hledat aplikace, soubory a web");
    if !state.input.trim().is_empty() {
        results(&mut view, model, state);
        return view;
    }
    let mut top = 68.0;
    if !model.recent.is_empty() {
        heading(&mut view, &mut top, "Nedávné");
        for file in &model.recent {
            let place = area(EDGE, top, INNER, ROW - 4.0);
            result(&mut view, place, file, false);
            top += ROW;
        }
    }
    heading(&mut view, &mut top, "Aplikace");
    let rows = ((view.height - top) / CELL_HEIGHT) as usize;
    let apps = model.installed.apps.iter().take(rows * COLUMNS);
    grid(&mut view, apps, top);
    view
}

fn heading(view: &mut View, top: &mut f32, text: &str) {
    let place = area(EDGE + 4.0, *top, INNER, 22.0);
    view.text(place, text, (Font::Small, Align::Left), 0.65);
    *top += 24.0;
}

fn overview(view: &mut View, model: &Model, scroll: usize) {
    let mut top = 68.0;
    let pinned = &model.settings.pinned;
    if !pinned.is_empty() {
        heading(view, &mut top, "Připnuté");
        top = grid(view, pinned.iter().take(2 * COLUMNS), top);
    }
    if !model.recent.is_empty() {
        heading(view, &mut top, "Nedávné");
        for (index, file) in model.recent.iter().enumerate() {
            let left = EDGE + (index % 2) as f32 * INNER / 2.0;
            let row = top + (index / 2) as f32 * 38.0;
            let place = area(left, row, INNER / 2.0 - 6.0, 36.0);
            result(view, place, file, false);
        }
        top += model.recent.len().div_ceil(2) as f32 * 38.0 + 4.0;
    }
    heading(view, &mut top, "Všechny aplikace · pravým klikem připneš");
    let installed = &model.installed;
    let rows = ((BOTTOM - top) / CELL_HEIGHT) as usize;
    view.count = installed.apps.len().div_ceil(COLUMNS);
    view.visible = rows;
    let visible = installed.apps.iter().skip(scroll * COLUMNS);
    grid(view, visible.take(rows * COLUMNS), top);
    let message = match &installed.error {
        Some(error) => format!("Aplikace se nenačetly: {error}"),
        None if installed.apps.is_empty() => "Načítám aplikace…".into(),
        None => return,
    };
    let place = area(EDGE, top, INNER, 40.0);
    view.text(place, &message, (Font::Normal, Align::Center), 0.7);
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

fn result(view: &mut View, place: Area, app: &App, selected: bool) {
    if selected {
        view.add(place, Look::Outline, None);
    }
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

fn results(view: &mut View, model: &Model, state: &State) {
    let text = state.input.trim();
    let found = search(&model.installed.apps, text);
    // Windows searches the files, the browser searches the web.
    let query = encode(text);
    let elsewhere = [
        (
            "\u{E8B7}",
            "Hledat soubory",
            format!("search-ms:query={query}"),
        ),
        (
            "\u{E774}",
            "Hledat na webu",
            format!("https://www.google.com/search?q={query}"),
        ),
    ];
    view.count = found.len() + elsewhere.len();
    view.visible = ROWS;
    let rows = (0..view.count).skip(state.scroll).take(ROWS);
    for (line, index) in rows.enumerate() {
        let place = area(EDGE, 72.0 + line as f32 * ROW, INNER, ROW - 4.0);
        let selected = index == state.selected;
        let target = if let Some(app) = found.get(index) {
            result(view, place, app, selected);
            app.path.clone()
        } else {
            let (symbol, name, target) = &elsewhere[index - found.len()];
            let look = Look::Row {
                symbol,
                text: format!("{name}: {text}"),
                note: String::new(),
                selected: false,
            };
            view.add(place, look, Some(Action::Launch(target.clone())));
            if selected {
                view.add(place, Look::Outline, None);
            }
            target.clone()
        };
        if selected {
            view.keys = vec![(VK_RETURN, false, Action::Launch(target))];
        }
    }
}

fn ways_to_leave(view: &mut View) {
    let ways = [
        ("\u{E708}", "Uspat", Leave::Sleep),
        ("\u{F3B1}", "Odhlásit", Leave::SignOut),
        ("\u{E777}", "Restartovat", Leave::Restart),
        ("\u{E7E8}", "Vypnout", Leave::ShutDown),
    ];
    for (index, (symbol, name, how)) in ways.into_iter().enumerate() {
        let look = Look::Row {
            symbol,
            text: name.into(),
            note: String::new(),
            selected: false,
        };
        let top = BOTTOM - 4.0 * 48.0 + index as f32 * 48.0;
        let place = area(EDGE, top, INNER, 42.0);
        view.add(place, look, Some(Action::Leave(how)));
    }
}
