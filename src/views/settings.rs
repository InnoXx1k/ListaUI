//! The settings window.

use super::{Action, EDGE, GAP, Look, Page, Switch, View, desktop};
use crate::graphics::{Align, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use crate::settings::{DesktopWidget, Edge, Language, Live, Meter, Settings, Theme};
use crate::update::Update;
use crate::wallpaper::{Daylight, Motif, Wallpaper};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

const SETTINGS_WIDTH: f32 = 640.0;
const SIDEBAR: f32 = 170.0;

pub fn settings(model: &Model, page: Page, input: &str) -> View {
    let settings = &model.settings;
    let mut view = View {
        width: SETTINGS_WIDTH,
        height: 576.0,
        ..Default::default()
    };
    let place = area(EDGE + 8.0, 14.0, SIDEBAR, 30.0);
    view.text(place, t("Nastavení"), (Font::Strong, Align::Left), 1.0);
    let pages = [
        (Page::Look, "\u{E790}", "Vzhled"),
        (Page::Wallpapers, "\u{E91B}", "Tapety"),
        (Page::Bar, "\u{E7C4}", "Lišta"),
        (Page::Desktop, "\u{E7F4}", "Plocha"),
        (Page::Profiles, "\u{E77B}", "Profily"),
        (Page::System, "\u{E770}", "Systém"),
        (Page::About, "\u{E946}", "O aplikaci"),
    ];
    for (index, (target, symbol, name)) in pages.into_iter().enumerate() {
        let look = Look::Row {
            symbol,
            text: t(name).into(),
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
            rows.choices(
                "Jazyk",
                &[
                    ("Podle systému", Language::System),
                    ("Čeština", Language::Czech),
                    ("English", Language::English),
                ]
                .map(|(name, language)| {
                    let used = settings.language == language;
                    (name, Action::SetLanguage(language), used)
                }),
            );
            rows.note("Vzhled si můžeš uložit do souboru a poslat ho kamarádům.");
            rows.note("Nejsou v něm tvoje aplikace, soubory, poznámky ani město.");
            rows.buttons(vec![
                (t("Uložit vzhled").into(), Action::SaveTheme, false),
                (t("Načíst vzhled").into(), Action::LoadTheme, false),
            ]);
        }
        Page::Wallpapers => {
            rows.heading("Tapety");
            rows.wallpapers(settings);
            rows.choices(
                "Pohyb na ploše, zastaví se pod otevřeným oknem",
                &[
                    ("Nic", Live::Off),
                    ("Sníh", Live::Snow),
                    ("Světlušky", Live::Fireflies),
                ]
                .map(|(name, live)| (name, Action::SetLive(live), settings.live == live)),
            );
            let light = (
                t("Světlo podle denní doby"),
                settings.time_of_day,
                Action::ToggleTimeOfDay,
            );
            rows.small_switches(vec![light]);
        }
        Page::Bar => {
            rows.heading("Lišta");
            rows.choices(
                "Kde je",
                &[
                    ("Dole", Edge::Bottom),
                    ("Nahoře", Edge::Top),
                    ("Vlevo", Edge::Left),
                    ("Vpravo", Edge::Right),
                ]
                .map(|(name, edge)| (name, Action::SetEdge(edge), settings.edge == edge)),
            );
            let note = if settings.autohide {
                "Vyjede po dotyku myší s okrajem"
            } else {
                "Teď je z ní stálý pás, okna končí vedle něj"
            };
            rows.switch("Skrývat lištu", note, Switch::Autohide, settings);
            let meters = Meter::ALL.map(|meter| {
                let shown = settings.meters.contains(&meter);
                (meter.name(), Action::ToggleMeter(meter), shown)
            });
            rows.choices("Co ukazují statistiky", &meters);
            let parts = [
                (t("Statistiky"), Switch::ShowMeters),
                (t("Přehrávač"), Switch::ShowMusic),
                (t("Hledání"), Switch::ShowSearch),
                (t("Počasí"), Switch::ShowWeather),
                (t("Jazyk klávesnice"), Switch::ShowKeyboard),
                (t("Roh s plochou"), Switch::ShowCorner),
                (t("Náhledy oken"), Switch::Previews),
                (t("Odznaky a průběh"), Switch::Badges),
            ];
            let parts = parts.map(|(name, switch)| {
                let on = *switch.of(&mut settings.clone());
                (name, on, Action::Toggle(switch))
            });
            rows.small_switches(parts.into());
            rows.note("Další tlačítka připneš v rychlém nastavení špendlíkem.");
        }
        Page::Desktop => {
            rows.heading("Plocha");
            rows.note("Widgety se schovají a zastaví, když otevřeš okno.");
            rows.note("Přetáhneš je myší a velikost změníš za okraj.");
            rows.note("Zarovnání a nastavení je v nabídce po pravém kliku.");
            let widgets = DesktopWidget::ALL.map(|kind| {
                let on = settings.desktop.iter().any(|placed| placed.kind == kind);
                (desktop::name(kind), on, Action::ToggleDesktop(kind))
            });
            rows.small_switches(widgets.into());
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
            rows.text(concat!("ListaUI ", env!("CARGO_PKG_VERSION")));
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
                    let text = fill(t("Nainstalovat verzi {}"), &[&download.version]);
                    rows.buttons(vec![(text, Action::InstallUpdate, true)]);
                }
                Update::NotInstalled => rows.note("Aktualizace jdou jen po instalaci přes setup."),
                Update::Failed(error) => rows.text(&fill(t("Hledání se nepovedlo: {}"), &[error])),
            }
            rows.buttons(vec![(
                t("Ukázat průvodce").into(),
                Action::ShowGuide,
                false,
            )]);
            rows.note("Otevřený program v Rustu s licencí GPLv3.");
            rows.note("Připojuje se jen na Open-Meteo, GitHub a kvůli kurzům na ČNB.");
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

    fn heading(&mut self, text: &'static str) {
        let top = self.next(30.0);
        let place = area(Self::LEFT, top, 300.0, 30.0);
        self.view
            .text(place, t(text), (Font::Title, Align::Left), 1.0);
    }

    fn note(&mut self, text: &'static str) {
        self.text(t(text));
    }

    fn text(&mut self, text: &str) {
        let top = self.next(20.0);
        let place = area(Self::LEFT + 4.0, top, Self::WIDTH - 8.0, 20.0);
        self.view
            .text(place, text, (Font::Normal, Align::Left), 0.65);
    }

    fn switch(
        &mut self,
        name: &'static str,
        note: &'static str,
        switch: Switch,
        settings: &Settings,
    ) {
        let on = *switch.of(&mut settings.clone());
        self.switch_row(name, note, on, Action::Toggle(switch));
    }

    fn switch_row(&mut self, name: &'static str, note: &'static str, on: bool, action: Action) {
        let top = self.next(54.0);
        let action = Some(action);
        let card = area(Self::LEFT, top, Self::WIDTH, 54.0);
        self.view.add(card, Look::Card, action.clone());
        let width = Self::WIDTH - 80.0;
        let place = area(Self::LEFT + 14.0, top + 8.0, width, 20.0);
        self.view
            .text(place, t(name), (Font::Strong, Align::Left), 1.0);
        let place = area(Self::LEFT + 14.0, top + 28.0, width, 18.0);
        self.view
            .text(place, t(note), (Font::Small, Align::Left), 0.65);
        let place = area(Self::LEFT + Self::WIDTH - 54.0, top + 16.0, 40.0, 22.0);
        self.view.add(place, Look::Switch(on), action);
    }

    /// Two in a row, without notes.
    fn small_switches(&mut self, switches: Vec<(&str, bool, Action)>) {
        const HEIGHT: f32 = 40.0;
        let width = (Self::WIDTH - GAP) / 2.0;
        for row in switches.chunks(2) {
            let top = self.next(HEIGHT);
            for (index, (name, on, action)) in row.iter().enumerate() {
                let left = Self::LEFT + index as f32 * (width + GAP);
                let card = area(left, top, width, HEIGHT);
                self.view.add(card, Look::Card, Some(action.clone()));
                let place = area(left + 14.0, top, width - 64.0, HEIGHT);
                let style = (Font::Normal, Align::Left);
                self.view.text(place, name, style, 1.0);
                let place = area(left + width - 48.0, top + 10.0, 36.0, 20.0);
                self.view
                    .add(place, Look::Switch(*on), Some(action.clone()));
            }
        }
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
        self.view.input(place, input, t("Název nového profilu"));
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
                    light: settings.time_of_day.then(Daylight::now),
                };
                let set = Some(Action::SetWallpaper(Some(motif)));
                self.view.add(place, Look::Wallpaper(wallpaper), set);
                if settings.motif == Some(motif) {
                    self.view.add(place, Look::Outline, None);
                }
                let label = area(left + 4.0, top + HEIGHT + 2.0, width, 18.0);
                let style = (Font::Small, Align::Left);
                self.view.text(label, t(motif.name()), style, 0.8);
            }
        }
        let mut buttons = vec![(
            t("Zamíchat tapety").into(),
            Action::ShuffleWallpapers,
            false,
        )];
        if settings.original_wallpaper.is_some() {
            buttons.push((
                t("Vrátit původní").into(),
                Action::SetWallpaper(None),
                false,
            ));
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

    fn choices(&mut self, name: &'static str, choices: &[(&'static str, Action, bool)]) {
        let top = self.next(84.0);
        let card = area(Self::LEFT, top, Self::WIDTH, 84.0);
        self.view.add(card, Look::Card, None);
        let place = area(Self::LEFT + 14.0, top + 8.0, Self::WIDTH - 28.0, 20.0);
        self.view
            .text(place, t(name), (Font::Strong, Align::Left), 1.0);
        let count = choices.len() as f32;
        let width = (Self::WIDTH - 28.0 - GAP * (count - 1.0)) / count;
        for (index, (text, action, selected)) in choices.iter().enumerate() {
            let left = Self::LEFT + 14.0 + index as f32 * (width + GAP);
            let look = Look::Button {
                text: t(text).to_string(),
                font: Font::Normal,
                selected: *selected,
            };
            let place = area(left, top + 38.0, width, 34.0);
            self.view.add(place, look, Some(action.clone()));
        }
    }
}
