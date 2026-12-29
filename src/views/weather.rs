//! Current weather and the forecast.

use super::{Action, EDGE, GAP, INNER, Look, View};
use crate::graphics::{Align, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use crate::weather::{City, Report};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

pub fn weather(view: &mut View, model: &Model, input: &str) {
    match (&model.settings.city, &model.weather.report) {
        (None, _) => return choose_city(view, model, input),
        (Some(city), Some(report)) => forecast(view, city, report),
        (Some(city), None) if model.weather.error.is_none() => {
            view.title(&city.name, "");
            view.message(t("Stahuju předpověď…"));
        }
        (Some(city), None) => view.title(&city.name, ""),
    }
    if let Some(error) = &model.weather.error {
        view.message(&fill(t("Předpověď se nestáhla: {}"), &[&error]));
    }
    let source = "https://open-meteo.com/".into();
    view.buttons(&[
        (t("Změnit město"), Action::ForgetCity),
        ("Open-Meteo.com", Action::Open(source)),
    ]);
}

fn choose_city(view: &mut View, model: &Model, input: &str) {
    view.title(t("Počasí"), "");
    let top = view.block(36.0);
    view.input(
        area(EDGE, top, INNER, 36.0),
        input,
        t("Napiš město a dej Enter"),
    );
    view.keys = vec![(VK_RETURN, false, Action::Submit)];
    let found = model.weather.found.iter().flatten();
    for city in found.clone() {
        let top = view.block(38.0);
        let look = Look::Row {
            symbol: "\u{E753}".into(),
            text: city.name.clone(),
            note: city.admin1.clone(),
            selected: false,
        };
        let action = Action::ChooseCity(city.clone());
        view.add(area(EDGE, top, INNER, 38.0), look, Some(action));
    }
    if model.weather.found.is_some() && found.count() == 0 {
        view.message(t("Takové město neznám"));
    }
    if let Some(error) = &model.weather.error {
        view.message(&fill(t("Hledání se nepovedlo: {}"), &[&error]));
    }
}

fn forecast(view: &mut View, city: &City, report: &Report) {
    let top = view.block(64.0);
    let place = area(EDGE + 6.0, top + 4.0, 56.0, 56.0);
    view.add(place, Look::Sky(report.sky, report.is_day), None);
    let place = area(EDGE + 74.0, top, 100.0, 64.0);
    let text = format!("{}°", report.temperature);
    view.text(place, &text, (Font::Huge, Align::Left), 1.0);
    let place = area(EDGE + 150.0, top + 10.0, INNER - 158.0, 22.0);
    view.text(place, &city.name, (Font::Strong, Align::Right), 1.0);
    let place = area(EDGE + 150.0, top + 32.0, INNER - 158.0, 20.0);
    view.text(place, report.sky.name(), (Font::Normal, Align::Right), 0.7);

    let top = view.block(20.0);
    let facts = [
        fill(t("Pocitově {}°"), &[&report.feels_like]),
        fill(t("Vítr {} km/h"), &[&report.wind]),
        fill(t("Vlhkost {} %"), &[&report.humidity]),
    ];
    for (fact, align, left) in [
        (&facts[0], Align::Left, 6.0),
        (&facts[1], Align::Center, 0.0),
        (&facts[2], Align::Right, -6.0),
    ] {
        let place = area(EDGE + left, top, INNER, 20.0);
        view.text(place, fact, (Font::Small, align), 0.8);
    }

    let top = view.card(92.0);
    let width = (INNER - 8.0) / report.hours.len() as f32;
    for (index, hour) in report.hours.iter().enumerate() {
        let left = EDGE + 4.0 + index as f32 * width;
        let line = |offset| area(left, top + offset, width, 16.0);
        let center = |font| (font, Align::Center);
        view.text(line(8.0), &hour.time, center(Font::Small), 0.6);
        let place = area(left + width / 2.0 - 10.0, top + 26.0, 20.0, 20.0);
        view.add(place, Look::Sky(hour.sky, hour.is_day), None);
        let text = format!("{}°", hour.temperature);
        view.text(line(50.0), &text, center(Font::Strong), 1.0);
        if hour.rain > 0 {
            let text = format!("{} %", hour.rain);
            view.text(line(68.0), &text, center(Font::Small), 0.6);
        }
    }

    let coldest = report.days.iter().map(|day| day.low).min().unwrap_or(0);
    let hottest = report.days.iter().map(|day| day.high).max().unwrap_or(0);
    let span = (hottest - coldest).max(1) as f32;
    let row = 26.0;
    let top = view.block(report.days.len() as f32 * row) - GAP / 2.0;
    for (index, day) in report.days.iter().enumerate() {
        let top = top + index as f32 * row;
        let at = |left, width| area(EDGE + left, top, width, row);
        let name = if index == 0 {
            t("dnes")
        } else {
            day.date.weekday()
        };
        view.text(at(6.0, 90.0), name, (Font::Normal, Align::Left), 0.9);
        let place = area(EDGE + 98.0, top + 3.0, 20.0, 20.0);
        view.add(place, Look::Sky(day.sky, true), None);
        let low = format!("{}°", day.low);
        view.text(at(124.0, 34.0), &low, (Font::Normal, Align::Right), 0.6);
        let high = format!("{}°", day.high);
        view.text(
            at(INNER - 42.0, 36.0),
            &high,
            (Font::Strong, Align::Right),
            1.0,
        );
        let look = Look::Range {
            from: (day.low - coldest) as f32 / span,
            to: (day.high - coldest) as f32 / span,
        };
        let line = area(EDGE + 168.0, top + row / 2.0 - 2.0, INNER - 212.0, 4.0);
        view.add(line, look, None);
    }
}
