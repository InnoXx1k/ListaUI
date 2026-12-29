//! The recycle bin: how much is in it, and emptying.

use super::{Action, EDGE, INNER, View};
use crate::bar::Widget;
use crate::bin::FOLDER;
use crate::graphics::{Align, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use crate::stats;

/// "12 položek · 1,2 GB"
pub fn note(model: &Model) -> String {
    let content = model.bin;
    if content.files == 0 {
        return t("Prázdný").into();
    }
    let size = stats::bytes(content.bytes as f32);
    fill(t("Položek: {} · {}"), &[&content.files, &size])
}

/// Emptying cannot be taken back, so the user has to be `sure`.
pub fn bin(view: &mut View, model: &Model, sure: bool) {
    let empty = model.bin.files == 0;
    let top = view.card(56.0);
    let place = area(EDGE + 10.0, top, 28.0, 56.0);
    view.text(place, "\u{E74D}", (Font::Symbol, Align::Center), 1.0);
    let line = |offset, height| area(EDGE + 48.0, top + offset, INNER - 60.0, height);
    view.text(line(9.0, 20.0), t("Koš"), (Font::Strong, Align::Left), 1.0);
    view.text(
        line(29.0, 18.0),
        &note(model),
        (Font::Small, Align::Left),
        0.7,
    );
    let top = view.block(34.0);
    let clean = Action::ShowPanel(Widget::Downloads);
    let place = area(EDGE, top, INNER, 34.0);
    view.button(place, t("Uklidit Stažené"), Font::Normal, false, clean);
    let open = (t("Otevřít"), Action::Launch(FOLDER.into()));
    if empty {
        view.buttons(&[open]);
    } else if sure {
        view.message(t("Smazat všechno natrvalo?"));
        view.buttons(&[
            (t("Smazat"), Action::EmptyBin),
            (t("Zrušit"), Action::AskEmptyBin(false)),
        ]);
    } else {
        view.buttons(&[open, (t("Vysypat"), Action::AskEmptyBin(true))]);
    }
}
