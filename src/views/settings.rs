//! The settings window.

use super::{Action, EDGE, GAP, Look, Page, Switch, View};
use crate::graphics::{Align, Font, area};
use crate::model::Model;
use crate::settings::{DesktopWidget, Meter, Settings, Theme};
use crate::update::Update;
use crate::wallpaper::{Motif, Wallpaper};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

const SETTINGS_WIDTH: f32 = 640.0;
const SIDEBAR: f32 = 170.0;

pub fn settings(model: &Model, page: Page, input: &str) -> View {
    let settings = &model.settings;
    let mut view = View {
        width: SETTINGS_WIDTH,
        height: 560.0,
        ..Default::default()
    };
    let place = area(EDGE + 8.0, 14.0, SIDEBAR, 30.0);
    view.text(place, "Nastavení", (Font::Strong, Align::Left), 1.0);
    let pages = [
        (Page::Look, "\u{E790}", "Vzhled"),
        (Page::Bar, "\u{E7C4}", "Lišta"),
        (Page::Desktop, "\u{E7F4}", "Plocha"),
        (Page::Profiles, "\u{E77B}", "Profily"),
        (Page::System, "\u{E770}", "Systém"),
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
            let note = "Jinak se drží barvy zvolené ve Windows";
            rows.switch(
                "Barvy podle tapety",
                note,
                Switch::WallpaperColors,
                settings,
            );
            rows.wallpapers(settings);
        }
        Page::Bar => {
            rows.heading("Lišta");
            let note = if settings.autohide {
                "Vyjede po dotyku myší se spodním okrajem"
            } else {
                "Teď je z ní stálý pás, okna končí nad ním"
            };
            rows.switch("Skrývat lištu", note, Switch::Autohide, settings);
            let meters = Meter::ALL.map(|meter| {
                let shown = settings.meters.contains(&meter);
                (meter.name(), Action::ToggleMeter(meter), shown)
            });
            rows.choices("Co ukazuje první ostrůvek", &meters);
            let note = "Tlačítko s lupou vedle Startu";
            rows.switch("Hledání", note, Switch::ShowSearch, settings);
            let note = "Jen když něco hraje";
            rows.switch("Hudba", note, Switch::ShowMusic, settings);
            let note = "Předpověď z Open-Meteo.com pro zvolené město";
            rows.switch("Počasí", note, Switch::ShowWeather, settings);
            rows.note("Další tlačítka připneš v rychlém nastavení špendlíkem.");
            let note = "Po najetí myší na ikonu otevřeného okna";
            rows.switch("Náhledy oken", note, Switch::Previews, settings);
        }
        Page::Desktop => {
            rows.heading("Plocha");
            rows.note("Widgety se schovají a zastaví, když otevřeš okno.");
            rows.note("Přetáhneš je myší a velikost změníš za okraj.");
            rows.note("Zarovnání na obrazovce je v nabídce po pravém kliku.");
            for (kind, name, note) in [
                (DesktopWidget::Calendar, "Kalendář", "Aktuální měsíc"),
                (
                    DesktopWidget::Weather,
                    "Počasí",
                    "Pro město vybrané na liště",
                ),
                (DesktopWidget::Music, "Hudba", "Co hraje, s ovládáním"),
            ] {
                let on = settings.desktop.iter().any(|placed| placed.kind == kind);
                rows.switch_row(name, note, on, Action::ToggleDesktop(kind));
            }
        }
        Page::Profiles => {
            rows.heading("Profily");
            rows.note("Každý má své ikony, widgety a první ostrůvek.");
            rows.note("Přepneš je i pravým klikem na lištu.");
            for (index, profile) in settings.profiles.iter().enumerate() {
                rows.profile(index, &profile.name, index == settings.profile);
            }
            if settings.profiles.len() < 6 {
                rows.new_profile(input);
            }
        }
        Page::System => {
            rows.heading("Systém");
            rows.note("Po vypnutí i po ukončení ListaUI platí zase to z Windows.");
            let note = "Klávesa Windows otevře náš Start a Windows+V naši schránku";
            rows.switch("Klávesové zkratky", note, Switch::TakeKeys, settings);
            let note = "Přepínání oken s náhledy";
            rows.switch("Vlastní Alt+Tab", note, Switch::OwnSwitcher, settings);
            let note = "Místo okénka z Windows";
            let name = "Vlastní ukazatel hlasitosti a jasu";
            rows.switch(name, note, Switch::OwnIndicator, settings);
            let note = "Widgety a animace stojí, když je něco přes celou obrazovku";
            rows.switch("Herní režim", note, Switch::GameMode, settings);
        }
        Page::About => {
            rows.heading("O aplikaci");
            rows.note(concat!("ListaUI ", env!("CARGO_PKG_VERSION")));
            let note = "Lišta naběhne sama po přihlášení";
            let on = model.autostart;
            rows.switch_row("Spouštět s Windows", note, on, Action::ToggleAutostart);
            let note = "Po spuštění a pak jednou denně, instalace až po potvrzení";
            let name = "Hledat aktualizace automaticky";
            rows.switch(name, note, Switch::Update, settings);
            match &model.update {
                Update::Unknown => {}
                Update::Checking => rows.note("Hledám novou verzi…"),
                Update::UpToDate => rows.note("Máš nejnovější verzi."),
                Update::Ready(download) => {
                    let text = format!("Nainstalovat verzi {}", download.version);
                    rows.buttons(vec![(text, Action::InstallUpdate, true)]);
                }
                Update::NotInstalled => rows.note("Aktualizace jdou jen po instalaci přes setup."),
                Update::Failed(error) => rows.note(&format!("Hledání se nepovedlo: {error}")),
            }
            rows.note("Otevřený program v Rustu s licencí GPLv3.");
            rows.note("Připojuje se jen na Open-Meteo kvůli počasí a na GitHub.");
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
        let on = *switch.of(&mut settings.clone());
        self.switch_row(name, note, on, Action::Toggle(switch));
    }

    fn switch_row(&mut self, name: &str, note: &str, on: bool, action: Action) {
        let top = self.next(54.0);
        let action = Some(action);
        let card = area(Self::LEFT, top, Self::WIDTH, 54.0);
        self.view.add(card, Look::Card, action.clone());
        let width = Self::WIDTH - 80.0;
        let place = area(Self::LEFT + 14.0, top + 8.0, width, 20.0);
        self.view
            .text(place, name, (Font::Strong, Align::Left), 1.0);
        let place = area(Self::LEFT + 14.0, top + 28.0, width, 18.0);
        self.view
            .text(place, note, (Font::Small, Align::Left), 0.65);
        let place = area(Self::LEFT + Self::WIDTH - 54.0, top + 16.0, 40.0, 22.0);
        self.view.add(place, Look::Switch(on), action);
    }

    fn profile(&mut self, index: usize, name: &str, used: bool) {
        let top = self.next(42.0);
        let width = Self::WIDTH - if used { 0.0 } else { 50.0 };
        let look = Look::Row {
            symbol: if used { "\u{E73E}" } else { "\u{E77B}" },
            text: name.into(),
            note: String::new(),
            selected: used,
        };
        let place = area(Self::LEFT, top, width, 42.0);
        let action = (!used).then_some(Action::UseProfile(index));
        self.view.add(place, look, action);
        if !used {
            let place = area(Self::LEFT + Self::WIDTH - 42.0, top, 42.0, 42.0);
            let delete = Action::DeleteProfile(index);
            let symbol = "\u{E74D}";
            self.view.button(place, symbol, Font::Symbol, false, delete);
        }
    }

    fn new_profile(&mut self, input: &str) {
        let top = self.next(42.0);
        let place = area(Self::LEFT, top, Self::WIDTH - 50.0, 42.0);
        self.view.input(place, input, "Název nového profilu");
        let place = area(Self::LEFT + Self::WIDTH - 42.0, top, 42.0, 42.0);
        let add = Action::Submit;
        self.view
            .button(place, "\u{E710}", Font::Symbol, false, add.clone());
        self.view.keys = vec![(VK_RETURN, false, add)];
    }

    /// Previews to choose from, three in a row, and the way back.
    fn wallpapers(&mut self, settings: &Settings) {
        const HEIGHT: f32 = 76.0;
        let width = (Self::WIDTH - 2.0 * GAP) / 3.0;
        for row in Motif::ALL.chunks(3) {
            let top = self.next(HEIGHT + 20.0);
            for (index, &motif) in row.iter().enumerate() {
                let left = Self::LEFT + index as f32 * (width + GAP);
                let place = area(left, top, width, HEIGHT);
                let wallpaper = Wallpaper {
                    motif,
                    variant: settings.variant,
                };
                let set = Some(Action::SetWallpaper(Some(motif)));
                self.view.add(place, Look::Wallpaper(wallpaper), set);
                if settings.motif == Some(motif) {
                    self.view.add(place, Look::Outline, None);
                }
                let label = area(left + 4.0, top + HEIGHT + 2.0, width, 18.0);
                let style = (Font::Small, Align::Left);
                self.view.text(label, motif.name(), style, 0.8);
            }
        }
        let mut buttons = vec![("Zamíchat tapety".into(), Action::ShuffleWallpapers, false)];
        if settings.original_wallpaper.is_some() {
            buttons.push(("Vrátit původní".into(), Action::SetWallpaper(None), false));
        }
        self.buttons(buttons);
    }

    /// Two buttons fit next to each other.
    fn buttons(&mut self, buttons: Vec<(String, Action, bool)>) {
        let width = (Self::WIDTH - GAP) / 2.0;
        let top = self.next(34.0);
        for (index, (text, action, selected)) in buttons.into_iter().enumerate() {
            let left = Self::LEFT + index as f32 * (width + GAP);
            let place = area(left, top, width, 34.0);
            self.view
                .button(place, &text, Font::Normal, selected, action);
        }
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
