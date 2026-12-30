//! Who listens and who watches.

use super::{Action, EDGE, INNER, View};
use crate::graphics::{Align, Font, area};
use crate::lang::t;
use crate::model::Model;
use crate::privacy::Sensor;
use crate::quick::Part;

pub fn symbol(sensor: Sensor) -> &'static str {
    match sensor {
        Sensor::Microphone => "\u{E720}",
        Sensor::Camera => "\u{E722}",
    }
}

/// What the bar shows, and whether something uses it. A muted microphone is
/// there all the time, so that nobody forgets about it.
pub fn on_bar(model: &Model) -> Vec<(&'static str, bool)> {
    let uses = |sensor| model.sensors.iter().any(|one| one.sensor == sensor);
    let mut shown = Vec::new();
    if model.microphone_muted {
        shown.push(("\u{EC54}", false));
    } else if uses(Sensor::Microphone) {
        shown.push((symbol(Sensor::Microphone), true));
    }
    if uses(Sensor::Camera) {
        shown.push((symbol(Sensor::Camera), true));
    }
    shown
}

pub fn privacy(view: &mut View, model: &Model) {
    view.title(t("Mikrofon a kamera"), "");
    if model.sensors.is_empty() {
        view.message(t("Teď je nic nepoužívá"));
    }
    for one in model.sensors.iter().take(6) {
        let top = view.card(44.0);
        let place = area(EDGE + 10.0, top + 9.0, 26.0, 26.0);
        view.icon(place, &one.path, &one.name);
        let place = area(EDGE + 48.0, top, INNER - 98.0, 44.0);
        view.text(place, &one.name, (Font::Normal, Align::Left), 1.0);
        let place = area(EDGE + INNER - 42.0, top, 30.0, 44.0);
        let style = (Font::Symbol, Align::Center);
        view.text(place, symbol(one.sensor), style, 0.9);
    }
    if let Some(on) = model.quick.of(Part::Microphone) {
        let name = if on {
            t("Ztlumit mikrofon")
        } else {
            t("Zapnout mikrofon")
        };
        view.buttons(&[(name, Action::SetPart(Part::Microphone, !on))]);
    }
    let open = |page: &str| Action::Open(format!("ms-settings:privacy-{page}"));
    view.buttons(&[
        (t("Kdo smí mikrofon"), open("microphone")),
        (t("Kdo smí kameru"), open("webcam")),
    ]);
}
