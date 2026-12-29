//! Screen time, the year in ListaUI, the overlay for games and old downloads.

use super::{Action, EDGE, INNER, Look, View};
use crate::calendar::{self, SHORT_DAYS};
use crate::fox::Pose;
use crate::graphics::{Align, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use crate::peek::File;
use crate::screen_time::{Spent, longest};
use crate::settings::Bars;
use crate::stats;

/// "2 h 5 min"
fn duration(seconds: u32) -> String {
    match (seconds / 3600, seconds / 60 % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

pub fn screen_time(view: &mut View, model: &Model) {
    let today = calendar::today();
    let days = &model.time.days;
    let day = days.last().filter(|day| day.date == today);
    let total = day.map_or(0, |day| day.total());
    view.title(t("Čas u obrazovky"), &duration(total));
    let top = view.card(96.0);
    let longest_day = days.iter().map(|day| day.total()).max().unwrap_or(0).max(1);
    // Every day has its column, also those when the computer was off.
    let totals: Vec<u32> = (0..7)
        .rev()
        .map(|ago| {
            let mut days = days.iter();
            let day = days.find(|day| day.date.days_to(today) == ago);
            day.map_or(0, |day| day.total())
        })
        .collect();
    let width = INNER / 7.0;
    for (index, total) in totals.into_iter().enumerate() {
        let left = EDGE + index as f32 * width;
        let share = total as f32 / longest_day as f32;
        let height = (share * 50.0).max(2.0);
        let place = area(left + width / 2.0 - 9.0, top + 66.0 - height, 18.0, height);
        let look = Look::Bars(vec![1.0], Bars::Wide);
        view.add(place, look, None);
        let ago = 6 - index as i32;
        let name = SHORT_DAYS[(today.weekday_index() - ago).rem_euclid(7) as usize];
        let place = area(left, top + 72.0, width, 16.0);
        view.text(place, t(name), (Font::Small, Align::Center), 0.6);
    }
    match day {
        Some(day) => list(view, &longest(&day.programs, 8), true),
        None => view.message(t("Dnes zatím nic")),
    }
    let top = view.block(16.0);
    let place = area(EDGE, top, INNER, 16.0);
    let note = t("Zůstává jen v tomhle počítači");
    view.text(place, note, (Font::Small, Align::Center), 0.55);
}

fn list(view: &mut View, all: &[&Spent], programs: bool) {
    let most = all.first().map_or(1, |spent| spent.seconds.max(1));
    for spent in all {
        let top = view.block(34.0);
        let left = if programs {
            let place = area(EDGE + 6.0, top + 5.0, 24.0, 24.0);
            view.icon(place, &spent.detail, &spent.name);
            EDGE + 40.0
        } else {
            EDGE + 6.0
        };
        let width = EDGE + INNER - left - 6.0;
        let name = if programs || spent.detail.is_empty() {
            spent.name.clone()
        } else {
            format!("{} · {}", spent.name, spent.detail)
        };
        let place = area(left, top + 3.0, width - 84.0, 20.0);
        view.text(place, &name, (Font::Normal, Align::Left), 1.0);
        let place = area(left + width - 84.0, top + 3.0, 84.0, 20.0);
        let time = duration(spent.seconds);
        view.text(place, &time, (Font::Strong, Align::Right), 1.0);
        let place = area(left, top + 27.0, width, 3.0);
        let share = spent.seconds as f32 / most as f32;
        view.add(place, Look::Progress(share), None);
    }
}

/// What the user did the most this year.
pub fn year(view: &mut View, model: &Model) {
    let Some(year) = model.time.years.last() else {
        return view.message(t("Zatím tu nic není, vrať se později"));
    };
    let top = view.block(74.0);
    view.add(area(EDGE, top, 86.0, 72.0), Look::Fox(Pose::IsHappy), None);
    let line = |offset, height| area(EDGE + 98.0, top + offset, INNER - 100.0, height);
    let title = fill(t("Tvůj rok {}"), &[&year.year]);
    view.text(line(8.0, 34.0), &title, (Font::Title, Align::Left), 1.0);
    let total = year.programs.iter().map(|spent| spent.seconds).sum();
    let text = fill(t("{} s ListaUI"), &[&duration(total)]);
    view.text(line(42.0, 20.0), &text, (Font::Normal, Align::Left), 0.75);
    if !year.programs.is_empty() {
        view.title(t("Nejvíc používané"), "");
        list(view, &longest(&year.programs, 5), true);
    }
    if !year.songs.is_empty() {
        view.title(t("Nejvíc hrálo"), "");
        list(view, &longest(&year.songs, 5), false);
    }
    let strokes = fill(t("Pohlazení lišky: {}"), &[&year.strokes]);
    view.message(&strokes);
}

/// A small strip in the corner of a game.
pub fn overlay(model: &Model) -> View {
    const CELL: f32 = 58.0;
    let load = &model.status.load;
    let mut cells = vec![(model.status.time.clone(), "")];
    cells.push((format!("{} %", load.processor), "CPU"));
    cells.extend(load.graphics.map(|load| (format!("{load} %"), "GPU")));
    let degrees = model.temperature;
    cells.extend(degrees.map(|degrees| (format!("{degrees} °C"), "GPU")));
    cells.push((format!("{} %", load.memory), "RAM"));
    let mut view = View {
        width: cells.len() as f32 * CELL + 16.0,
        height: 40.0,
        ..Default::default()
    };
    for (index, (value, name)) in cells.iter().enumerate() {
        let left = 8.0 + index as f32 * CELL;
        let top = if name.is_empty() { 11.0 } else { 4.0 };
        let place = area(left, top, CELL, 18.0);
        view.text(place, value, (Font::Strong, Align::Center), 1.0);
        let place = area(left, 20.0, CELL, 15.0);
        view.text(place, name, (Font::Small, Align::Center), 0.65);
    }
    view
}

/// Old and large files, `chosen` of them would go to the bin.
pub fn downloads(view: &mut View, model: &Model, chosen: &[String], scroll: usize) {
    const ROWS: usize = 9;
    view.title(t("Úklid Stažených"), t("staré a velké soubory"));
    let Some(files) = &model.downloads else {
        return view.message(t("Procházím složku…"));
    };
    if files.is_empty() {
        return view.message(t("Čisto, není co uklízet"));
    }
    view.count = files.len();
    view.visible = ROWS;
    for file in files.iter().skip(scroll).take(ROWS) {
        let top = view.block(38.0);
        let place = area(EDGE, top, INNER, 38.0);
        let action = Action::ChooseDownload(file.path.clone());
        view.add(place, Look::Hover, Some(action.clone()));
        view.icon(
            area(EDGE + 6.0, top + 7.0, 24.0, 24.0),
            &file.path,
            &file.name,
        );
        let place = area(EDGE + 38.0, top + 2.0, INNER - 90.0, 19.0);
        view.text(place, &file.name, (Font::Normal, Align::Left), 1.0);
        let size = stats::bytes(file.bytes as f32);
        let note = fill(t("{}, {} dní"), &[&size, &file.age]);
        let place = area(EDGE + 38.0, top + 20.0, INNER - 90.0, 15.0);
        view.text(place, &note, (Font::Small, Align::Left), 0.6);
        let place = area(EDGE + INNER - 44.0, top + 9.0, 36.0, 20.0);
        let on = chosen.contains(&file.path);
        view.add(place, Look::Switch(on), Some(action));
    }
    let marked = files.iter().filter(|file| chosen.contains(&file.path));
    let bytes: u64 = marked.map(|file| file.bytes).sum();
    if chosen.is_empty() {
        view.message(t("Vyber, co už nepotřebuješ"));
    } else {
        let size = stats::bytes(bytes as f32);
        let text = fill(t("Přesunout do koše: {} · {}"), &[&chosen.len(), &size]);
        view.buttons(&[(&text, Action::BinDownloads)]);
    }
}

/// The file selected in Explorer.
pub fn peek(file: &File) -> View {
    const WIDTH: f32 = 720.0;
    const HEIGHT: f32 = 560.0;
    let mut view = View {
        width: WIDTH,
        height: HEIGHT,
        ..Default::default()
    };
    let icon = area(18.0, 14.0, 24.0, 24.0);
    view.icon(icon, &file.path, &file.name);
    let place = area(52.0, 12.0, WIDTH - 200.0, 28.0);
    view.text(place, &file.name, (Font::Strong, Align::Left), 1.0);
    let size = file.bytes.map(|bytes| stats::bytes(bytes as f32));
    let size = size.unwrap_or_else(|| t("složka").into());
    let place = area(WIDTH - 148.0, 12.0, 130.0, 28.0);
    view.text(place, &size, (Font::Small, Align::Right), 0.65);
    let place = area(18.0, 52.0, WIDTH - 36.0, HEIGHT - 70.0);
    match &file.text {
        Some(text) => {
            view.add(place, Look::Card, None);
            let inside = area(32.0, 62.0, WIDTH - 64.0, HEIGHT - 90.0);
            view.text(inside, text, (Font::Body, Align::Left), 0.95);
        }
        None => view.add(place, Look::WholePhoto(file.path.clone()), None),
    }
    view
}
