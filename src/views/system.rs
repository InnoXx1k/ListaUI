//! Load of the computer and the programs behind it.

use super::{Action, EDGE, INNER, Look, View};
use crate::bar::battery_symbol;
use crate::graphics::{Align, Font, area};
use crate::model::Model;
use crate::settings::Meter;
use crate::stats;
use crate::status::Status;

pub fn meters(view: &mut View, model: &Model, opened: Meter) {
    let load = &model.status.load;
    view.title("Systém", "");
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
        Meter::Processor => view.title("Co bere procesor", "podíl z celku"),
        Meter::Memory => view.title("Co bere paměť", ""),
        Meter::Graphics => view.title("Co bere grafiku", "podíl z celku"),
        Meter::Disk => view.title("Co pracuje s diskem", "čtení a zápis"),
        // Windows tells the traffic of a program only to administrators.
        Meter::Download => {
            view.message("Stahování po programech ukáže Správce úloh");
        }
    }
    if opened != Meter::Download {
        if model.usage.is_empty() {
            view.message("Teď nic");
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
        ("Správce úloh", Action::Open("taskmgr.exe".into())),
        ("Co ukazovat", Action::OpenSettings),
    ]);
}

pub fn battery(view: &mut View, status: &Status) {
    view.title("Baterie", "");
    match status.battery {
        Some(battery) => {
            let top = view.card(44.0);
            let place = area(EDGE + 10.0, top, 24.0, 44.0);
            let symbol = battery_symbol(battery.percent);
            view.text(place, &symbol, (Font::Symbol, Align::Center), 1.0);
            let state = if battery.charging {
                "nabíjí se"
            } else {
                "na baterii"
            };
            let text = format!("{} %, {state}", battery.percent);
            let place = area(EDGE + 44.0, top, INNER - 56.0, 44.0);
            view.text(place, &text, (Font::Normal, Align::Left), 0.9);
        }
        None => view.message("Počítač nemá baterii"),
    }
    let power = Action::Open("ms-settings:powersleep".into());
    view.buttons(&[("Nastavení napájení", power)]);
}
