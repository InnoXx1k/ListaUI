//! Contents of the desktop widgets. What they show depends on their size.

use super::menu::{Choice, Row};
use super::{Action, EDGE, Look, View, minutes};
use crate::calendar;
use crate::graphics::{Align, Area, Font, area};
use crate::media::Command;
use crate::model::Model;
use crate::planner::Planner;
use crate::settings::{DesktopWidget, Side};
use crate::weather::Report;

const SIDE: f32 = 200.0;
const SPACE: f32 = 12.0;
const SMALL: (Font, Align) = (Font::Small, Align::Center);

pub type Size = (f32, f32);

pub struct Sizes {
    pub smallest: Size,
    /// Before the user changes it.
    pub first: Size,
    pub largest: Size,
}

impl Sizes {
    pub fn of(widget: DesktopWidget) -> Self {
        let (smallest, first, largest) = match widget {
            DesktopWidget::Calendar => ((84.0, 84.0), (SIDE, SIDE), (360.0, 360.0)),
            DesktopWidget::Weather => ((84.0, 60.0), (SIDE, SIDE), (420.0, 360.0)),
            DesktopWidget::Music => ((200.0, 60.0), (2.0 * SIDE + SPACE, 132.0), (480.0, 400.0)),
        };
        Self {
            smallest,
            first,
            largest,
        }
    }

    pub fn limit(&self, (width, height): Size) -> Size {
        (
            width.clamp(self.smallest.0, self.largest.0),
            height.clamp(self.smallest.1, self.largest.1),
        )
    }
}

/// Where the widget is before the user moves it, from the corner of the screen.
pub fn first_place(widget: DesktopWidget) -> (f32, f32) {
    const START: f32 = 24.0;
    match widget {
        DesktopWidget::Calendar => (START, START),
        DesktopWidget::Weather => (START + SIDE + SPACE, START),
        DesktopWidget::Music => (START, START + SIDE + SPACE),
    }
}

/// The menu after a right click.
pub fn menu(widget: DesktopWidget, side: Option<Side>) -> Vec<Row> {
    let city = (widget == DesktopWidget::Weather).then_some(Choice::City);
    let rest = [
        Choice::FirstSize(widget),
        Choice::WidgetSettings,
        Choice::HideWidget(widget),
    ];
    let mut rows = vec![
        Row::Heading("Zarovnat na obrazovce".into()),
        Row::Sides(widget, side),
        Row::Line,
    ];
    rows.extend(city.into_iter().chain(rest).map(Row::Choice));
    rows
}

pub fn build(widget: DesktopWidget, (width, height): Size, model: &Model) -> View {
    let mut view = View {
        width,
        height,
        ..Default::default()
    };
    match widget {
        DesktopWidget::Calendar if width < 180.0 || height < 196.0 => day(&mut view),
        DesktopWidget::Calendar => month(&mut view, &model.planner),
        DesktopWidget::Weather => weather(&mut view, model),
        DesktopWidget::Music => music(&mut view, model),
    }
    view
}

/// The whole width without the edges.
fn line(view: &View, top: f32, height: f32) -> Area {
    area(EDGE, top, view.width - 2.0 * EDGE, height)
}

fn day(view: &mut View) {
    let today = calendar::today();
    let top = view.height / 2.0 - 36.0;
    let mut row = |top, height, text: &str, style, opacity| {
        view.text(line(view, top, height), text, style, opacity);
    };
    row(top, 18.0, today.weekday(), SMALL, 0.7);
    let number = today.day.to_string();
    let style = (Font::Huge, Align::Center);
    row(top + 16.0, 40.0, &number, style, 1.0);
    let month = today.month.name();
    let without_year = month.split(' ').next().unwrap_or(&month);
    row(top + 54.0, 18.0, without_year, SMALL, 0.7);
}

fn month(view: &mut View, planner: &Planner) {
    const ROW: f32 = 24.0;
    let today = calendar::today();
    let month = today.month;
    let place = area(EDGE + 4.0, 10.0, view.width - 32.0, 20.0);
    view.text(place, &month.name(), (Font::Strong, Align::Left), 1.0);
    let column = (view.width - 2.0 * EDGE) / 7.0;
    let cell = |index: i32, top| {
        let left = EDGE + (index % 7) as f32 * column + column / 2.0 - 12.0;
        area(left, top + (index / 7) as f32 * 23.0, 24.0, 22.0)
    };
    for (index, name) in (0..).zip(["P", "Ú", "S", "Č", "P", "S", "N"]) {
        view.text(cell(index, 32.0), name, SMALL, 0.5);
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
            view.text(place, &text, SMALL, opacity);
        }
    }

    // Below the month there is space for what comes next.
    let rows = ((view.height - SIDE - 8.0) / ROW).max(0.0) as usize;
    let coming = planner.events.iter().filter(|event| event.date >= today);
    let mut texts: Vec<String> = coming
        .take(rows)
        .map(|event| format!("{}  {}", event.date.text(), event.text))
        .collect();
    if texts.is_empty() && rows > 0 {
        texts.push("Nic v plánu".into());
    }
    for (index, text) in texts.iter().enumerate() {
        let place = line(view, SIDE + index as f32 * ROW, ROW);
        view.text(place, text, (Font::Small, Align::Left), 0.8);
    }
}

fn weather(view: &mut View, model: &Model) {
    let (Some(city), Some(report)) = (&model.settings.city, &model.weather.report) else {
        let all = line(view, 0.0, view.height);
        if view.width < 180.0 || view.height < 80.0 {
            return view.text(all, "–°", (Font::Huge, Align::Center), 0.7);
        }
        let text = "Město pro počasí vybereš pravým kliknutím";
        let place = area(all.left, 14.0, all.right - all.left, view.height - 28.0);
        return view.text(place, text, (Font::Body, Align::Left), 0.7);
    };
    let temperature = format!("{}°", report.temperature);
    let sky = || Look::Sky(report.sky, report.is_day);
    let middle = view.width / 2.0;
    if view.height < 100.0 {
        let top = view.height / 2.0 - 23.0;
        if view.width < 150.0 {
            let style = (Font::Huge, Align::Center);
            return view.text(line(view, top, 46.0), &temperature, style, 1.0);
        }
        view.add(area(middle - 58.0, top, 46.0, 46.0), sky(), None);
        let place = area(middle, top, 80.0, 46.0);
        return view.text(place, &temperature, (Font::Huge, Align::Left), 1.0);
    }
    if view.width < 150.0 {
        let top = view.height.min(140.0) / 2.0 - 46.0;
        view.add(area(middle - 22.0, top, 44.0, 44.0), sky(), None);
        let style = (Font::Huge, Align::Center);
        view.text(line(view, top + 46.0, 46.0), &temperature, style, 1.0);
        return days(view, report, 146.0);
    }

    let left = |font| (font, Align::Left);
    view.text(line(view, 10.0, 20.0), &city.name, left(Font::Strong), 1.0);
    let place = line(view, 32.0, 46.0);
    view.text(place, &temperature, left(Font::Huge), 1.0);
    let place = area(EDGE + 84.0, 31.0, 46.0, 46.0);
    view.add(place, sky(), None);
    let name = report.sky.name();
    view.text(line(view, 78.0, 20.0), name, left(Font::Normal), 1.0);
    if view.width >= 300.0 {
        let facts = [
            format!("Pocitově {}°", report.feels_like),
            format!("Vítr {} km/h", report.wind),
            format!("Vlhkost {} %", report.humidity),
        ];
        for (index, fact) in facts.iter().enumerate() {
            let place = line(view, 30.0 + index as f32 * 20.0, 18.0);
            view.text(place, fact, (Font::Small, Align::Right), 0.8);
        }
    }
    if let Some(today) = report.days.first()
        && view.height >= 120.0
    {
        let range = format!("Nejvíc {}°, nejmíň {}°", today.high, today.low);
        view.text(line(view, 97.0, 18.0), &range, left(Font::Small), 0.7);
    }
    if view.height >= 190.0 {
        hours(view, report, 122.0);
    }
    days(view, report, 196.0);
}

fn hours(view: &mut View, report: &Report, top: f32) {
    let space = view.width - 2.0 * EDGE;
    let count = ((space / 42.0) as usize).min(report.hours.len());
    let width = space / count as f32;
    for (index, hour) in report.hours.iter().take(count).enumerate() {
        let left = EDGE + index as f32 * width;
        view.text(area(left, top, width, 16.0), &hour.time, SMALL, 0.6);
        let place = area(left + width / 2.0 - 11.0, top + 19.0, 22.0, 22.0);
        view.add(place, Look::Sky(hour.sky, hour.is_day), None);
        let text = format!("{}°", hour.temperature);
        let place = area(left, top + 44.0, width, 18.0);
        view.text(place, &text, (Font::Strong, Align::Center), 1.0);
    }
}

/// The next days, as many as fit under `top`.
fn days(view: &mut View, report: &Report, top: f32) {
    const ROW: f32 = 25.0;
    let count = ((view.height - top - 8.0) / ROW).max(0.0) as usize;
    let narrow = view.width < 150.0;
    for (index, day) in report.days.iter().skip(1).take(count).enumerate() {
        let place = line(view, top + index as f32 * ROW, ROW);
        let name = day.date.weekday();
        let name: String = name.chars().take(if narrow { 2 } else { 20 }).collect();
        view.text(place, &name, (Font::Small, Align::Left), 0.8);
        let text = if narrow {
            format!("{}°", day.high)
        } else {
            let icon = area(view.width - EDGE - 86.0, place.top + 2.0, 20.0, 20.0);
            view.add(icon, Look::Sky(day.sky, true), None);
            format!("{}° / {}°", day.high, day.low)
        };
        view.text(place, &text, (Font::Small, Align::Right), 0.9);
    }
}

fn music(view: &mut View, model: &Model) {
    let (width, height) = (view.width, view.height);
    let Some(track) = &model.status.track else {
        let place = area(0.0, 0.0, width, height);
        return view.text(place, "Nic nehraje", (Font::Normal, Align::Center), 0.7);
    };
    let play = if track.playing {
        "\u{E769}"
    } else {
        "\u{E768}"
    };
    let play = (play, Command::PlayPause);
    let all = [
        ("\u{E892}", Command::Previous),
        play,
        ("\u{E893}", Command::Next),
    ];
    let mut names = |place: Area, align| {
        let width = place.right - place.left;
        let title = area(place.left, place.top, width, 22.0);
        view.text(title, &track.title, (Font::Strong, align), 1.0);
        let artist = area(place.left, place.top + 21.0, width, 18.0);
        view.text(artist, &track.artist, (Font::Normal, align), 0.7);
    };

    // One row: the picture, what plays and the buttons.
    if height < 126.0 {
        let cover = height - 20.0;
        let buttons = if width < 320.0 { &all[1..2] } else { &all[..] };
        let end = width - EDGE - buttons.len() as f32 * 40.0;
        let left = 10.0 + cover + 10.0;
        let place = area(left, height / 2.0 - 20.0, end - left, 40.0);
        names(place, Align::Left);
        view.add(area(10.0, 10.0, cover, cover), Look::Cover, None);
        return controls(view, buttons, end + 6.0, height / 2.0 - 17.0);
    }

    // The rest is measured from the bottom, the picture takes what is left.
    let line_top = height - 50.0;
    if height < 240.0 {
        let cover = (line_top - 22.0).min(width / 3.0);
        let left = EDGE + cover + 14.0;
        let top = EDGE + cover / 2.0 - 20.0;
        names(area(left, top, width - left - EDGE, 40.0), Align::Left);
        view.add(area(EDGE, EDGE, cover, cover), Look::Cover, None);
    } else {
        let cover = (line_top - 70.0).min(width - 2.0 * EDGE);
        let top = (line_top - 54.0 - cover) / 2.0 + 4.0;
        let place = area(EDGE, top + cover + 6.0, width - 2.0 * EDGE, 40.0);
        names(place, Align::Center);
        let place = area((width - cover) / 2.0, top, cover, cover);
        view.add(place, Look::Cover, None);
    }
    if track.length > 0 {
        let value = track.position as f32 / track.length as f32;
        view.add(line(view, line_top, 4.0), Look::Progress(value), None);
        let row = line(view, line_top + 8.0, 16.0);
        let position = minutes(track.position);
        view.text(row, &position, (Font::Small, Align::Left), 0.6);
        let length = minutes(track.length);
        view.text(row, &length, (Font::Small, Align::Right), 0.6);
    }
    controls(view, &all, width / 2.0 - 57.0, height - 40.0);
}

fn controls(view: &mut View, buttons: &[(&str, Command)], left: f32, top: f32) {
    for (index, &(symbol, command)) in buttons.iter().enumerate() {
        let place = area(left + index as f32 * 40.0, top, 34.0, 34.0);
        let selected = command == Command::PlayPause;
        let action = Action::Media(command);
        view.button(place, symbol, Font::Symbol, selected, action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_stay_in_limits() {
        for widget in [
            DesktopWidget::Calendar,
            DesktopWidget::Weather,
            DesktopWidget::Music,
        ] {
            let sizes = Sizes::of(widget);
            assert_eq!(sizes.limit(sizes.first), sizes.first);
            assert_eq!(sizes.limit((0.0, 9999.0)).0, sizes.smallest.0);
            assert_eq!(sizes.limit((0.0, 9999.0)).1, sizes.largest.1);
        }
    }
}
