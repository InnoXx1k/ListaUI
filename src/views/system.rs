//! Load of the computer and the programs behind it.

use super::{Action, EDGE, INNER, Look, View};
use crate::battery::Details;
use crate::graphics::{Align, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use crate::settings::Meter;
use crate::stats;
use crate::status::Status;

pub fn meters(view: &mut View, model: &Model, opened: Meter) {
    let load = &model.status.load;
    view.title(t("Systém"), "");
    let top = view.card(96.0);
    let width = INNER / Meter::ALL.len() as f32;
    for (index, meter) in Meter::ALL.into_iter().enumerate() {
        let left = EDGE + index as f32 * width;
        let place = area(left + 3.0, top + 3.0, width - 6.0, 90.0);
        if meter == opened {
            view.add(place, Look::Outline, None);
        }
        let ring = area(left + width / 2.0 - 25.0, top + 12.0, 50.0, 50.0);
        match load.percent(meter) {
            Some(percent) => {
                let look = Look::Ring {
                    value: percent as f32 / 100.0,
                    text: load.text(meter),
                };
                view.add(ring, look, None);
            }
            None => {
                let place = area(left, top + 12.0, width, 50.0);
                view.text(place, &load.text(meter), (Font::Small, Align::Center), 1.0);
            }
        }
        let label = area(left, top + 68.0, width, 18.0);
        view.text(label, meter.name(), (Font::Small, Align::Center), 0.7);
        view.add(place, Look::Hover, Some(Action::ShowMeter(meter)));
    }

    match opened {
        Meter::Processor => view.title(t("Co bere procesor"), t("podíl z celku")),
        Meter::Memory => view.title(t("Co bere paměť"), ""),
        Meter::Graphics => view.title(t("Co bere grafiku"), t("podíl z celku")),
        Meter::Disk => view.title(t("Co pracuje s diskem"), t("čtení a zápis")),
        // Windows tells the traffic of a program only to administrators.
        Meter::Network => {
            view.message(t("Provoz po programech ukáže Správce úloh"));
        }
    }
    if opened != Meter::Network {
        if model.usage.is_empty() {
            view.message(t("Teď nic"));
        }
        for usage in &model.usage {
            let top = view.block(36.0);
            let place = area(EDGE + 6.0, top + 6.0, 24.0, 24.0);
            view.icon(place, &usage.path, &usage.name);
            let place = area(EDGE + 40.0, top + 4.0, INNER - 130.0, 20.0);
            view.text(place, &usage.name, (Font::Normal, Align::Left), 1.0);
            let value = match opened {
                Meter::Memory => stats::bytes(usage.value),
                Meter::Disk => format!("{}/s", stats::bytes(usage.value)),
                _ => format!("{:.1} %", usage.value).replace('.', ","),
            };
            let place = area(EDGE + INNER - 90.0, top + 4.0, 84.0, 20.0);
            view.text(place, &value, (Font::Strong, Align::Right), 1.0);
            let place = area(EDGE + 40.0, top + 28.0, INNER - 46.0, 3.0);
            view.add(place, Look::Progress(usage.share), None);
        }
    }
    view.buttons(&[
        (t("Správce úloh"), Action::Open("taskmgr.exe".into())),
        (t("Co ukazovat"), Action::OpenSettings),
    ]);
}

pub fn battery(view: &mut View, status: &Status, details: &Result<Details, String>) {
    view.title(t("Baterie"), "");
    let Some(battery) = status.battery else {
        return view.message(t("Počítač nemá baterii"));
    };
    let state = match (battery.charging, battery.plugged_in) {
        (true, _) => t("Nabíjí se"),
        (false, true) => t("V zásuvce"),
        (false, false) => t("Na baterii"),
    };
    let known = details.as_ref().copied().unwrap_or_default();
    let time = if battery.charging {
        let minutes = known.minutes_to_full();
        minutes.map(|minutes| fill(t("plná asi za {}"), &[&duration(minutes)]))
    } else {
        let minutes = battery.minutes_left;
        minutes.map(|minutes| fill(t("vydrží asi {}"), &[&duration(minutes)]))
    };
    let top = view.card(74.0);
    let look = Look::Ring {
        value: battery.percent as f32 / 100.0,
        text: format!("{} %", battery.percent),
    };
    view.add(area(EDGE + 12.0, top + 12.0, 50.0, 50.0), look, None);
    let height = if time.is_some() { 26.0 } else { 50.0 };
    let place = area(EDGE + 78.0, top + 12.0, INNER - 90.0, height);
    view.text(place, state, (Font::Strong, Align::Left), 1.0);
    let place = area(EDGE + 78.0, top + 37.0, INNER - 90.0, 22.0);
    view.text(
        place,
        &time.unwrap_or_default(),
        (Font::Normal, Align::Left),
        0.75,
    );

    let mut rows = Vec::new();
    if let Some(power) = known.power.filter(|power| *power != 0) {
        let name = if power > 0 {
            t("Rychlost nabíjení")
        } else {
            t("Spotřeba")
        };
        rows.push((name, format!("{} W", thousands(power.unsigned_abs()))));
    }
    if let (Some(now), Some(full)) = (known.now, known.full) {
        let text = fill(t("{} z {} Wh"), &[&thousands(now), &thousands(full)]);
        rows.push((t("Uložená energie"), text));
    }
    if let (Some(health), Some(new)) = (known.health(), known.new) {
        rows.push((t("Zdraví"), format!("{health} %")));
        rows.push((t("Kapacita nové"), format!("{} Wh", thousands(new))));
    }
    if let Some(cycles) = known.cycles {
        rows.push((t("Počet nabití"), cycles.to_string()));
    }
    if !rows.is_empty() {
        const ROW: f32 = 28.0;
        let top = view.card(rows.len() as f32 * ROW + 12.0);
        for (index, (name, value)) in rows.iter().enumerate() {
            let row = top + 6.0 + index as f32 * ROW;
            let place = area(EDGE + 12.0, row, INNER - 24.0, ROW);
            view.text(place, name, (Font::Normal, Align::Left), 0.75);
            view.text(place, value, (Font::Strong, Align::Right), 1.0);
        }
    }
    if let Err(error) = details {
        view.message(error);
    }
    let power = Action::Open("ms-settings:powersleep".into());
    view.buttons(&[(t("Nastavení napájení"), power)]);
}

/// Milliwatts as watts, or the same for energy.
fn thousands(value: u32) -> String {
    format!("{:.1}", value as f32 / 1000.0).replace('.', ",")
}

fn duration(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}
