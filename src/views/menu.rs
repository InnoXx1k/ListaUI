//! Menus that open after a right click.

use super::{Action, Look, State, View};
use crate::apps::App;
use crate::graphics::{Align, Font, area};
use crate::jump_list::Entry;
use crate::settings::DesktopWidget;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

const WIDTH: f32 = 260.0;
const EDGE: f32 = 6.0;
const ROW: f32 = 34.0;
const HEADING: f32 = 26.0;
const LINE: f32 = 9.0;

/// What the menus offer.
#[derive(Clone, PartialEq)]
pub enum Choice {
    /// Something that the program itself offers.
    Open(Entry),
    Launch(App),
    PinToBar(App),
    UnpinFromBar(App),
    PinToStart(App),
    UnpinFromStart(App),
    CloseWindow(HWND),
    /// Where to show the weather for.
    City,
    FirstSize(DesktopWidget),
    WidgetSettings,
    HideWidget(DesktopWidget),
    Settings,
    Quit,
}

#[derive(Clone, PartialEq)]
pub enum Row {
    Heading(String),
    Line,
    Choice(Choice),
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Heading(_) => HEADING,
            Row::Line => LINE,
            Row::Choice(_) => ROW,
        }
    }
}

impl Choice {
    /// Symbol and name; programs and their entries have an icon instead.
    fn look(&self) -> (&str, &str) {
        match self {
            Choice::Open(entry) => ("", &entry.name),
            Choice::Launch(app) => ("", &app.name),
            Choice::PinToBar(_) => ("\u{E718}", "Připnout na lištu"),
            Choice::UnpinFromBar(_) => ("\u{E77A}", "Odepnout z lišty"),
            Choice::PinToStart(_) => ("\u{E718}", "Připnout do Startu"),
            Choice::UnpinFromStart(_) => ("\u{E77A}", "Odepnout ze Startu"),
            Choice::CloseWindow(_) => ("\u{E8BB}", "Zavřít okno"),
            Choice::City => ("\u{E707}", "Změnit město"),
            Choice::FirstSize(_) => ("\u{E740}", "Původní velikost"),
            Choice::WidgetSettings => ("\u{E713}", "Nastavení widgetů"),
            Choice::HideWidget(_) => ("\u{ED1A}", "Skrýt widget"),
            Choice::Settings => ("\u{E713}", "Nastavení"),
            Choice::Quit => ("\u{E7E8}", "Ukončit ListaUI"),
        }
    }
}

pub fn menu(rows: &[Row], state: &State) -> View {
    let choices = rows.iter().filter(|row| matches!(row, Row::Choice(_)));
    // Number zero means that no arrow key was pressed yet.
    let count = choices.count() + 1;
    let mut view = View {
        width: WIDTH,
        height: 2.0 * EDGE + rows.iter().map(Row::height).sum::<f32>(),
        count,
        visible: count,
        ..Default::default()
    };
    let mut top = EDGE;
    let mut number = 0;
    for row in rows {
        match row {
            Row::Heading(name) => {
                let place = area(EDGE + 10.0, top, WIDTH - 2.0 * EDGE - 20.0, HEADING);
                view.text(place, name, (Font::Small, Align::Left), 0.65);
            }
            Row::Line => {
                let place = area(EDGE + 8.0, top + LINE / 2.0, WIDTH - 2.0 * EDGE - 16.0, 1.0);
                view.add(place, Look::Progress(0.0), None);
            }
            Row::Choice(choice) => {
                number += 1;
                one(&mut view, choice, top, state.selected == number);
            }
        }
        top += row.height();
    }
    view
}

fn one(view: &mut View, choice: &Choice, top: f32, selected: bool) {
    let action = Action::Choose(choice.clone());
    let place = area(EDGE, top, WIDTH - 2.0 * EDGE, ROW);
    view.add(place, Look::Hover, Some(action.clone()));
    if selected {
        view.add(place, Look::Outline, None);
        view.keys = vec![(VK_RETURN, false, action)];
    }
    let (symbol, name) = choice.look();
    let icon = area(EDGE + 11.0, top + (ROW - 18.0) / 2.0, 18.0, 18.0);
    match choice {
        Choice::Launch(app) => view.icon(icon, &app.path, &app.name),
        Choice::Open(entry) => {
            let (file, index) = entry.icon.clone();
            view.add(icon, Look::FileIcon { file, index }, None);
        }
        _ => {
            let place = area(EDGE + 6.0, top, 28.0, ROW);
            view.text(place, symbol, (Font::Symbol, Align::Center), 0.9);
        }
    }
    let place = area(EDGE + 40.0, top, WIDTH - 2.0 * EDGE - 48.0, ROW);
    view.text(place, name, (Font::Normal, Align::Left), 1.0);
}
