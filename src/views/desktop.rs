//! Contents of the desktop widgets.

use super::{Action, EDGE, Look, View, minutes};
use crate::calendar;
use crate::graphics::{Align, Font, area};
use crate::media::Command;
use crate::model::Model;
use crate::settings::DesktopWidget;

const SIDE: f32 = 200.0;
const SPACE: f32 = 12.0;
const WIDE: f32 = 2.0 * SIDE + SPACE;

/// Where the widget is before the user moves it, from the corner of the screen.
pub fn first_place(widget: DesktopWidget) -> (f32, f32) {
    const START: f32 = 24.0;
    match widget {
        DesktopWidget::Calendar => (START, START),
        DesktopWidget::Weather => (START + SIDE + SPACE, START),
        DesktopWidget::Music => (START, START + SIDE + SPACE),
    }
}

pub fn build(widget: DesktopWidget, model: &Model) -> View {
    let mut view = View {
        width: SIDE,
        height: SIDE,
        ..Default::default()
    };
    match widget {
        DesktopWidget::Calendar => month(&mut view),
        DesktopWidget::Weather => weather(&mut view, model),
        DesktopWidget::Music => music(&mut view, model),
    }
    view
}

fn month(view: &mut View) {
    let today = calendar::today();
    let month = today.month;
    let place = area(EDGE + 4.0, 10.0, SIDE - 32.0, 20.0);
    view.text(place, &month.name(), (Font::Strong, Align::Left), 1.0);
    let column = (SIDE - 2.0 * EDGE) / 7.0;
    let cell = |index: i32, top| {
        let left = EDGE + (index % 7) as f32 * column;
        area(left, top + (index / 7) as f32 * 23.0, column, 22.0)
    };
    for (index, name) in (0..).zip(["P", "Ú", "S", "Č", "P", "S", "N"]) {
        view.text(cell(index, 32.0), name, (Font::Small, Align::Center), 0.5);
    }
    let first = month.first_weekday();
    for day in 1..=month.days() {
        let index = first + day - 1;
        let place = cell(index, 53.0);
        let text = day.to_string();
        if day == today.day {
            let look = Look::Button {
                text,
                font: Font::Small,
                selected: true,
            };
            view.add(place, look, None);
        } else {
            let opacity = if index % 7 > 4 { 0.6 } else { 0.95 };
            view.text(place, &text, (Font::Small, Align::Center), opacity);
        }
    }
}

fn weather(view: &mut View, model: &Model) {
    let line = |top, height| area(EDGE + 4.0, top, SIDE - 2.0 * EDGE - 8.0, height);
    let (Some(city), Some(report)) = (&model.settings.city, &model.weather.report) else {
        let text = "Město pro počasí vybereš na liště";
        return view.text(line(14.0, 170.0), text, (Font::Body, Align::Left), 0.7);
    };
    view.text(
        line(10.0, 20.0),
        &city.name,
        (Font::Strong, Align::Left),
        1.0,
    );
    let temperature = format!("{}°", report.temperature);
    view.text(
        line(34.0, 46.0),
        &temperature,
        (Font::Huge, Align::Left),
        1.0,
    );
    let place = area(EDGE + 2.0, 92.0, 48.0, 48.0);
    view.add(place, Look::Sky(report.sky, report.is_day), None);
    let name = report.sky.name();
    view.text(line(146.0, 20.0), name, (Font::Normal, Align::Left), 1.0);
    if let Some(today) = report.days.first() {
        let range = format!("Nejvíc {}°, nejmíň {}°", today.high, today.low);
        view.text(line(166.0, 18.0), &range, (Font::Small, Align::Left), 0.7);
    }
}

fn music(view: &mut View, model: &Model) {
    (view.width, view.height) = (WIDE, 132.0);
    let Some(track) = &model.status.track else {
        let place = area(0.0, 0.0, view.width, view.height);
        return view.text(place, "Nic nehraje", (Font::Normal, Align::Center), 0.7);
    };
    view.add(area(EDGE, EDGE, 60.0, 60.0), Look::Cover, None);
    let left = EDGE + 74.0;
    let width = WIDE - left - EDGE;
    let place = area(left, EDGE + 8.0, width, 22.0);
    view.text(place, &track.title, (Font::Strong, Align::Left), 1.0);
    let place = area(left, EDGE + 30.0, width, 18.0);
    view.text(place, &track.artist, (Font::Normal, Align::Left), 0.7);
    if track.length > 0 {
        let value = track.position as f32 / track.length as f32;
        let place = area(EDGE, 82.0, WIDE - 2.0 * EDGE, 4.0);
        view.add(place, Look::Progress(value), None);
        let row = area(EDGE, 90.0, WIDE - 2.0 * EDGE, 16.0);
        let position = minutes(track.position);
        view.text(row, &position, (Font::Small, Align::Left), 0.6);
        let length = minutes(track.length);
        view.text(row, &length, (Font::Small, Align::Right), 0.6);
    }
    let play = if track.playing {
        "\u{E769}"
    } else {
        "\u{E768}"
    };
    let buttons = [
        ("\u{E892}", Command::Previous),
        (play, Command::PlayPause),
        ("\u{E893}", Command::Next),
    ];
    for (index, (symbol, command)) in buttons.into_iter().enumerate() {
        let place = area(WIDE / 2.0 - 57.0 + index as f32 * 40.0, 92.0, 34.0, 34.0);
        let selected = command == Command::PlayPause;
        view.button(
            place,
            symbol,
            Font::Symbol,
            selected,
            Action::Media(command),
        );
    }
}
