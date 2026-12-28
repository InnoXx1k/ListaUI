//! The settings window.

use super::{Action, EDGE, GAP, Look, Page, Switch, View};
use crate::graphics::{Align, Font, area};
use crate::settings::{Meter, Settings, Theme};

const SETTINGS_WIDTH: f32 = 640.0;
const SIDEBAR: f32 = 170.0;

pub fn settings(settings: &Settings, page: Page) -> View {
    let mut view = View {
        width: SETTINGS_WIDTH,
        height: 490.0,
        ..Default::default()
    };
    let place = area(EDGE + 8.0, 14.0, SIDEBAR, 30.0);
    view.text(place, "Nastavení", (Font::Strong, Align::Left), 1.0);
    let pages = [
        (Page::Look, "\u{E790}", "Vzhled"),
        (Page::Bar, "\u{E7C4}", "Lišta"),
        (Page::About, "\u{E946}", "O aplikaci"),
    ];
    for (index, (target, symbol, name)) in pages.into_iter().enumerate() {
        let look = Look::Row {
            symbol,
            text: name.into(),
            note: String::new(),
            selected: page == target,
        };
        let place = area(EDGE, 54.0 + index as f32 * 42.0, SIDEBAR, 36.0);
        view.add(place, look, Some(Action::Page(target)));
    }
    let place = area(SETTINGS_WIDTH - 44.0, 12.0, 32.0, 32.0);
    view.button(place, "\u{E711}", Font::Symbol, false, Action::Close);

    let mut rows = Rows { view, top: 14.0 };
    match page {
        Page::Look => {
            rows.heading("Vzhled");
            rows.choices(
                "Motiv",
                &[
                    ("Podle systému", Theme::System),
                    ("Světlý", Theme::Light),
                    ("Tmavý", Theme::Dark),
                ]
                .map(|(name, theme)| (name, Action::SetTheme(theme), settings.theme == theme)),
            );
            rows.note("Barvu zvýraznění lišta přebírá z nastavení Windows.");
        }
        Page::Bar => {
            rows.heading("Lišta");
            let note = "Vyjede po dotyku myší se spodním okrajem";
            rows.switch("Skrývat lištu", note, Switch::Autohide, settings);
            let meters = Meter::ALL.map(|meter| {
                let shown = settings.meters.contains(&meter);
                (meter.name(), Action::ToggleMeter(meter), shown)
            });
            rows.choices("Co ukazuje první ostrůvek", &meters);
            let note = "Jen když něco hraje";
            rows.switch("Hudba", note, Switch::ShowMusic, settings);
            let note = "Předpověď z Open-Meteo.com pro zvolené město";
            rows.switch("Počasí", note, Switch::ShowWeather, settings);
            let note = "Historie zkopírovaných textů, obrázků a souborů";
            rows.switch("Schránka", note, Switch::ShowClipboard, settings);
            let note = "Klávesa Windows otevře náš Start a Windows+V naši schránku";
            rows.switch("Klávesové zkratky", note, Switch::TakeKeys, settings);
        }
        Page::About => {
            rows.heading("O aplikaci");
            rows.note(concat!("ListaUI ", env!("CARGO_PKG_VERSION")));
            rows.note("Otevřený program v Rustu s licencí GPLv3.");
            rows.note("Na internet posílá jen polohu města pro předpověď počasí.");
        }
    }
    rows.view
}

/// Right side of the settings window, filled from the top.
struct Rows {
    view: View,
    top: f32,
}

impl Rows {
    const LEFT: f32 = EDGE + SIDEBAR + 16.0;
    const WIDTH: f32 = SETTINGS_WIDTH - Self::LEFT - EDGE;

    fn next(&mut self, height: f32) -> f32 {
        let top = self.top;
        self.top += height + GAP;
        top
    }

    fn heading(&mut self, text: &str) {
        let top = self.next(30.0);
        let place = area(Self::LEFT, top, 300.0, 30.0);
        self.view.text(place, text, (Font::Title, Align::Left), 1.0);
    }

    fn note(&mut self, text: &str) {
        let top = self.next(20.0);
        let place = area(Self::LEFT + 4.0, top, Self::WIDTH - 8.0, 20.0);
        self.view
            .text(place, text, (Font::Normal, Align::Left), 0.65);
    }

    fn switch(&mut self, name: &str, note: &str, switch: Switch, settings: &Settings) {
        let top = self.next(54.0);
        let action = Some(Action::Toggle(switch));
        let card = area(Self::LEFT, top, Self::WIDTH, 54.0);
        self.view.add(card, Look::Card, action.clone());
        let width = Self::WIDTH - 80.0;
        let place = area(Self::LEFT + 14.0, top + 8.0, width, 20.0);
        self.view
            .text(place, name, (Font::Strong, Align::Left), 1.0);
        let place = area(Self::LEFT + 14.0, top + 28.0, width, 18.0);
        self.view
            .text(place, note, (Font::Small, Align::Left), 0.65);
        let on = *switch.of(&mut settings.clone());
        let place = area(Self::LEFT + Self::WIDTH - 54.0, top + 16.0, 40.0, 22.0);
        self.view.add(place, Look::Switch(on), action);
    }

    fn choices(&mut self, name: &str, choices: &[(&str, Action, bool)]) {
        let top = self.next(84.0);
        let card = area(Self::LEFT, top, Self::WIDTH, 84.0);
        self.view.add(card, Look::Card, None);
        let place = area(Self::LEFT + 14.0, top + 8.0, 200.0, 20.0);
        self.view
            .text(place, name, (Font::Strong, Align::Left), 1.0);
        let count = choices.len() as f32;
        let width = (Self::WIDTH - 28.0 - GAP * (count - 1.0)) / count;
        for (index, (text, action, selected)) in choices.iter().enumerate() {
            let left = Self::LEFT + 14.0 + index as f32 * (width + GAP);
            let look = Look::Button {
                text: text.to_string(),
                font: Font::Normal,
                selected: *selected,
            };
            let place = area(left, top + 38.0, width, 34.0);
            self.view.add(place, look, Some(action.clone()));
        }
    }
}
