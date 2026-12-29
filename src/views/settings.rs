//! The settings window: pages on the left, rows of the chosen one or what the
//! user searches for on the right.

<<<<<<< HEAD
use super::{Action, EDGE, GAP, Look, Page, Switch, View, desktop};
use crate::graphics::{Align, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use crate::settings::{DesktopWidget, Edge, Language, Live, Meter, Settings, Theme};
=======
use super::{Action, EDGE, GAP, Look, Page, State, Switch, View, desktop};
use crate::apps::plain;
use crate::graphics::{Align, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use crate::settings::{DesktopWidget, Dock, Edge, Language, Live, Meter, Settings, Theme};
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
use crate::update::Update;
use crate::wallpaper::{Daylight, Motif, Wallpaper};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

const WIDTH: f32 = 760.0;
const HEIGHT: f32 = 600.0;
const SIDEBAR: f32 = 190.0;
const LEFT: f32 = EDGE + SIDEBAR + 20.0;
const INNER: f32 = WIDTH - LEFT - EDGE - 8.0;
/// Where the rows start, below the heading.
const TOP: f32 = 58.0;
/// Percents of the smallest and the largest bar.
const SIZES: (f32, f32) = (75.0, 150.0);

/// Size of the bar for a slider that goes from 0 to 1, in steps of 5 %.
pub fn bar_size(value: f32) -> f32 {
    let percent = SIZES.0 + (SIZES.1 - SIZES.0) * value;
    (percent / 5.0).round() * 5.0 / 100.0
}

pub fn slider_value(size: f32) -> f32 {
    (size * 100.0 - SIZES.0) / (SIZES.1 - SIZES.0)
}

/// Name, whether it is on, and what a click does.
type Choice = (String, bool, Action);

enum Row {
    /// Name of the page above what was found on it.
    Title(&'static str),
    Note(String),
    Switch {
        name: String,
        note: &'static str,
        on: bool,
        action: Action,
    },
    /// Two next to each other, without notes.
    Small(Vec<Choice>),
    /// One of them is used.
    Choices(&'static str, Vec<Choice>),
    /// The same with a small picture of the screen.
    Screens(&'static str, Vec<(Choice, Dock, bool)>),
    Size(f32),
    Buttons(Vec<Choice>),
    Wallpapers(Vec<Motif>),
    Profile {
        index: usize,
        name: String,
        used: bool,
    },
    NewProfile,
}

impl Page {
    const ALL: [Page; 8] = [
        Page::Look,
        Page::Wallpapers,
        Page::Bar,
        Page::Notifications,
        Page::Desktop,
        Page::Profiles,
        Page::System,
        Page::About,
    ];

    fn name(self) -> &'static str {
        match self {
            Page::Look => t("Vzhled"),
            Page::Wallpapers => t("Tapety"),
            Page::Bar => t("Lišta"),
            Page::Notifications => t("Oznámení"),
            Page::Desktop => t("Plocha"),
            Page::Profiles => t("Profily"),
            Page::System => t("Systém"),
            Page::About => t("O aplikaci"),
        }
    }

    fn symbol(self) -> &'static str {
        match self {
            Page::Look => "\u{E790}",
            Page::Wallpapers => "\u{E91B}",
            Page::Bar => "\u{E7C4}",
            Page::Notifications => "\u{EA8F}",
            Page::Desktop => "\u{E7F4}",
            Page::Profiles => "\u{E77B}",
            Page::System => "\u{E770}",
            Page::About => "\u{E946}",
        }
    }
}

pub fn settings(model: &Model, page: Page, state: &State) -> View {
    let mut view = View {
<<<<<<< HEAD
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
=======
        width: WIDTH,
        height: HEIGHT,
        ..Default::default()
    };
    // Names of new profiles are written on their page.
    let searching = page != Page::Profiles && !state.input.is_empty();
    sidebar(&mut view, model, page, searching);
    if page != Page::Profiles {
        let place = area(EDGE, 14.0, SIDEBAR, 36.0);
        view.input(place, &state.input, t("Hledat v nastavení"));
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
    }
    let title = if searching {
        t("Hledání")
    } else {
        page.name()
    };
    let place = area(LEFT, 14.0, INNER - 40.0, 34.0);
    view.text(place, title, (Font::Title, Align::Left), 1.0);
    let place = area(WIDTH - 44.0, 12.0, 32.0, 32.0);
    view.button(place, "\u{E711}", Font::Symbol, false, Action::Close);

    let mut rows = if searching {
        search(model, &state.input)
    } else {
        rows(page, model)
    };
    if rows.is_empty() {
        rows.push(Row::Note(t("Nic takového tu není").into()));
    }
    view.count = rows.len();
    view.visible = last_page(&rows);
    let mut top = TOP;
    for row in rows.iter().skip(state.scroll) {
        if top + row.height() > HEIGHT - EDGE {
            break;
        }
        row.show(&mut view, top, model, &state.input);
        top += row.height() + GAP;
    }
    if view.visible < view.count {
        let length = HEIGHT - TOP - EDGE;
        let part = |rows: usize| length * rows as f32 / view.count as f32;
        let thumb = part(view.visible).max(30.0);
        let last = (view.count - view.visible) as f32;
        let from = TOP + (length - thumb) * state.scroll as f32 / last;
        view.add(area(WIDTH - 11.0, from, 4.0, thumb), Look::Card, None);
    }
    view
}

/// How many rows from the end fit into the window.
fn last_page(rows: &[Row]) -> usize {
    let mut free = HEIGHT - TOP - EDGE;
    let fits = |row: &&Row| {
        free -= row.height() + GAP;
        free + GAP >= 0.0
    };
    rows.iter().rev().take_while(fits).count()
}

fn sidebar(view: &mut View, model: &Model, page: Page, searching: bool) {
    for (index, target) in Page::ALL.into_iter().enumerate() {
        let look = Look::Row {
            symbol: target.symbol(),
            text: target.name().into(),
            note: String::new(),
            selected: page == target && !searching,
        };
        let place = area(EDGE, TOP + index as f32 * 42.0, SIDEBAR, 36.0);
        view.add(place, look, Some(Action::Page(target)));
    }
    let mut button = |bottom: f32, symbol, text: &str, action| {
        let look = Look::Row {
            symbol,
            text: text.into(),
            note: String::new(),
            selected: false,
        };
        let place = area(EDGE, HEIGHT - EDGE - bottom, SIDEBAR, 36.0);
        view.add(place, look, Some(action));
    };
    button(36.0, "\u{E777}", t("Výchozí"), Action::ResetSettings);
    if model.can_undo {
        button(78.0, "\u{E7A7}", t("Vrátit změnu"), Action::Undo);
    }
}

/// Rows of all pages with the text in their names, whatever the accents.
fn search(model: &Model, text: &str) -> Vec<Row> {
    let text = plain(text.trim());
    let has = |name: &str| plain(name).contains(&text);
    let mut found = Vec::new();
    for page in Page::ALL {
        let whole = has(page.name());
        let rows = rows(page, model).into_iter();
        let mut rows: Vec<Row> = rows.filter_map(|row| row.found(whole, has)).collect();
        if !rows.is_empty() {
            found.push(Row::Title(page.name()));
            found.append(&mut rows);
        }
    }
    found
}

fn rows(page: Page, model: &Model) -> Vec<Row> {
    let settings = &model.settings;
    let switch = |name: &'static str, note, switch| Row::Switch {
        name: name.into(),
        note,
        on: is_on(switch, settings),
        action: Action::Toggle(switch),
    };
    let small = |switches: &[(&'static str, Switch)]| {
        let one = |(name, switch): &(&str, Switch)| {
            let on = is_on(*switch, settings);
            (name.to_string(), on, Action::Toggle(*switch))
        };
        Row::Small(switches.iter().map(one).collect())
    };
    let choice = |name: &str, used, action| (name.to_string(), used, action);
    match page {
        Page::Look => {
<<<<<<< HEAD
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
                t("Podle denní doby"),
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
=======
            let theme =
                |name, theme| choice(name, settings.theme == theme, Action::SetTheme(theme));
            let language = |name, language| {
                let used = settings.language == language;
                choice(name, used, Action::SetLanguage(language))
            };
            vec![
                Row::Choices(
                    t("Motiv"),
                    vec![
                        theme(t("Podle systému"), Theme::System),
                        theme(t("Světlý"), Theme::Light),
                        theme(t("Tmavý"), Theme::Dark),
                    ],
                ),
                switch(
                    t("Barvy podle tapety"),
                    t("Jinak platí barvy z Windows"),
                    Switch::WallpaperColors,
                ),
                Row::Choices(
                    t("Jazyk"),
                    vec![
                        language(t("Podle systému"), Language::System),
                        language("Čeština", Language::Czech),
                        language("English", Language::English),
                    ],
                ),
                Row::Note(
                    t("Vzhled pošleš kamarádům jako soubor, nic osobního v něm není.").into(),
                ),
                Row::Buttons(vec![
                    choice(t("Uložit vzhled"), false, Action::SaveTheme),
                    choice(t("Načíst vzhled"), false, Action::LoadTheme),
                ]),
            ]
        }
        Page::Wallpapers => wallpapers(settings),
        Page::Bar => {
            let dock = settings.dock();
            let edge = |name: &str, edge| {
                let used = settings.edge == edge;
                let place = Dock { edge, ..dock };
                let action = Action::SetEdge(edge);
                (choice(name, used, action), place, settings.autohide)
            };
            // A click on the used one changes nothing.
            let style = |name: &str, autohide| {
                let used = settings.autohide == autohide;
                let action = if used {
                    Action::Page(Page::Bar)
                } else {
                    Action::Toggle(Switch::Autohide)
                };
                (choice(name, used, action), dock, autohide)
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
            };
            let meters = Meter::ALL.map(|meter| {
                let shown = settings.meters.contains(&meter);
                choice(meter.name(), shown, Action::ToggleMeter(meter))
            });
<<<<<<< HEAD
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
=======
            vec![
                Row::Screens(
                    t("Kde lišta je"),
                    vec![
                        edge(t("Dole"), Edge::Bottom),
                        edge(t("Nahoře"), Edge::Top),
                        edge(t("Vlevo"), Edge::Left),
                        edge(t("Vpravo"), Edge::Right),
                    ],
                ),
                Row::Screens(
                    t("Styl lišty"),
                    vec![
                        style(t("Ostrůvky, samy se schovají"), true),
                        style(t("Stálý pás, okna končí vedle"), false),
                    ],
                ),
                Row::Size(settings.bar_size),
                switch(
                    t("Okna aplikace pod jednou ikonou"),
                    t("Víc oken je za sebou, klik ukáže jejich náhledy"),
                    Switch::GroupWindows,
                ),
                Row::Choices(t("Co ukazují statistiky"), meters.into()),
                small(&[
                    (t("Statistiky"), Switch::ShowMeters),
                    (t("Přehrávač"), Switch::ShowMusic),
                    (t("Hledání"), Switch::ShowSearch),
                    (t("Počasí"), Switch::ShowWeather),
                    (t("Jazyk klávesnice"), Switch::ShowKeyboard),
                    (t("Roh s plochou"), Switch::ShowCorner),
                    (t("Náhledy oken"), Switch::Previews),
                    (t("Odznaky a průběh"), Switch::Badges),
                    (t("Popisky po najetí"), Switch::Tips),
                ]),
                Row::Note(t("Další tlačítka připneš v rychlém nastavení špendlíkem.").into()),
            ]
        }
        Page::Notifications => {
            let mut rows = vec![switch(
                t("Oznámení v našem vzhledu"),
                t("Místo těch z Windows, po ukončení se vrátí"),
                Switch::OwnBanners,
            )];
            if settings.own_banners {
                rows.push(switch(
                    t("Zvuk oznámení"),
                    t("Stejný jako ve Windows"),
                    Switch::BannerSound,
                ));
                rows.push(Row::Switch {
                    name: t("Nerušit").into(),
                    note: t("Nic nevyskočí, jen čeká v seznamu u hodin"),
                    on: settings.is_quiet(),
                    action: Action::ToggleQuiet,
                });
                let silent = settings.silent_apps.iter().map(|path| Row::Switch {
                    name: name_of(path, model),
                    note: t("Ztlumená aplikace, zapnutím ji vrátíš"),
                    on: false,
                    action: Action::AllowApp(path.clone()),
                });
                rows.extend(silent);
                rows.push(Row::Note(
                    t("Aplikaci ztlumíš pravým klikem na její oznámení.").into(),
                ));
            }
            rows
        }
        Page::Desktop => {
            let widgets = DesktopWidget::ALL.map(|kind| {
                let on = settings.desktop.iter().any(|placed| placed.kind == kind);
                choice(desktop::name(kind), on, Action::ToggleDesktop(kind))
            });
            vec![
                Row::Small(widgets.into()),
                Row::Note(t("Přetáhneš je myší, velikost změníš za okraj.").into()),
                Row::Note(t("Další nastavení je pod pravým klikem na widget.").into()),
            ]
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        }
        Page::Profiles => {
            let mut rows = vec![Row::Note(
                t("Každý profil má své ikony, widgety a statistiky.").into(),
            )];
            let profiles = settings.profiles.iter().enumerate();
            rows.extend(profiles.map(|(index, profile)| Row::Profile {
                index,
                name: profile.name.clone(),
                used: index == settings.profile,
            }));
            if settings.profiles.len() < 6 {
                rows.push(Row::NewProfile);
            }
            rows
        }
<<<<<<< HEAD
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
=======
        Page::System => vec![
            switch(
                t("Klávesové zkratky"),
                t("Klávesa Windows otevře náš Start a Windows+V naši schránku"),
                Switch::TakeKeys,
            ),
            switch(
                t("Vlastní Alt+Tab"),
                t("Přepínání oken s náhledy"),
                Switch::OwnSwitcher,
            ),
            switch(
                t("Vlastní ukazatel hlasitosti a jasu"),
                t("Místo okénka z Windows"),
                Switch::OwnIndicator,
            ),
            switch(
                t("Herní režim"),
                t("Widgety a animace stojí, když je něco přes celou obrazovku"),
                Switch::GameMode,
            ),
            Row::Switch {
                name: t("Spouštět s Windows").into(),
                note: t("Lišta naběhne sama po přihlášení"),
                on: model.autostart,
                action: Action::ToggleAutostart,
            },
        ],
        Page::About => about(model, switch),
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
    }
}

fn about(model: &Model, switch: impl Fn(&'static str, &'static str, Switch) -> Row) -> Vec<Row> {
    let mut rows = vec![
        Row::Note(concat!("ListaUI ", env!("CARGO_PKG_VERSION")).into()),
        switch(
            t("Hledat aktualizace automaticky"),
            t("Jednou denně, instalace až po potvrzení"),
            Switch::Update,
        ),
    ];
    let state = match &model.update {
        Update::Unknown => None,
        Update::Checking => Some(t("Hledám novou verzi…").into()),
        Update::UpToDate => Some(t("Máš nejnovější verzi.").into()),
        Update::Ready(download) => {
            let text = fill(t("Nainstalovat verzi {}"), &[&download.version]);
            rows.push(Row::Buttons(vec![(text, true, Action::InstallUpdate)]));
            None
        }
        Update::NotInstalled => Some(t("Aktualizace jdou jen po instalaci přes setup.").into()),
        Update::Failed(error) => Some(fill(t("Hledání se nepovedlo: {}"), &[error])),
    };
    rows.extend(state.map(Row::Note));
    rows.push(Row::Buttons(vec![
        (t("Ukázat průvodce").into(), false, Action::ShowGuide),
        (t("Nahlásit chybu").into(), false, Action::ReportBug),
    ]));
    rows.push(Row::Note(
        t("Otevřený program v Rustu s licencí GPLv3.").into(),
    ));
    rows.push(Row::Note(
        t("Připojuje se jen na Open-Meteo, GitHub a kvůli kurzům na ČNB.").into(),
    ));
    rows
}

fn wallpapers(settings: &Settings) -> Vec<Row> {
    let mut rows: Vec<Row> = Motif::ALL
        .chunks(3)
        .map(|motifs| Row::Wallpapers(motifs.to_vec()))
        .collect();
    let mut buttons = vec![(
        t("Zamíchat tapety").into(),
        false,
        Action::ShuffleWallpapers,
    )];
    if settings.original_wallpaper.is_some() {
        let back = Action::SetWallpaper(None);
        buttons.push((t("Vrátit původní").into(), false, back));
    }
    rows.push(Row::Buttons(buttons));
    let live = |name: &str, live| (name.into(), settings.live == live, Action::SetLive(live));
    rows.push(Row::Choices(
        t("Pohyb na ploše"),
        vec![
            live(t("Nic"), Live::Off),
            live(t("Sníh"), Live::Snow),
            live(t("Světlušky"), Live::Fireflies),
        ],
    ));
    rows.push(Row::Switch {
        name: t("Podle denní doby").into(),
        note: t("Světlo na tapetě se mění od rána do noci"),
        on: settings.time_of_day,
        action: Action::ToggleTimeOfDay,
    });
    rows
}

fn is_on(switch: Switch, settings: &Settings) -> bool {
    *switch.of(&mut settings.clone())
}

fn name_of(path: &str, model: &Model) -> String {
    let mut apps = model.installed.apps.iter();
    let app = apps.find(|app| app.path == path);
    app.map_or(path, |app| &app.name).into()
}

impl Row {
    const SMALL: f32 = 40.0;
    const PICTURE: f32 = 76.0;
    const SCREEN: f32 = 54.0;

    fn height(&self) -> f32 {
        match self {
            Row::Title(_) => 26.0,
            Row::Note(_) => 20.0,
            Row::Switch { .. } => 54.0,
            Row::Small(switches) => {
                let rows = switches.len().div_ceil(2) as f32;
                rows * (Self::SMALL + GAP) - GAP
            }
            Row::Choices(..) => 84.0,
            Row::Screens(..) => 70.0 + Self::SCREEN,
            Row::Size(_) => 76.0,
            Row::Buttons(_) => 34.0,
            Row::Wallpapers(_) => Self::PICTURE + 20.0,
            Row::Profile { .. } | Row::NewProfile => 42.0,
        }
    }

<<<<<<< HEAD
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
=======
    /// What is left of the row when the user searches; the `whole` page may
    /// have been found by its name.
    fn found(self, whole: bool, has: impl Fn(&str) -> bool) -> Option<Self> {
        let any = |choices: &[Choice]| choices.iter().any(|(name, ..)| has(name));
        let found = match &self {
            Row::Title(_) | Row::Note(_) | Row::Profile { .. } | Row::NewProfile => false,
            Row::Switch { name, note, .. } => whole || has(name) || has(note),
            Row::Choices(name, choices) => whole || has(name) || any(choices),
            Row::Screens(name, screens) => {
                whole || has(name) || screens.iter().any(|((name, ..), ..)| has(name))
            }
            Row::Size(_) => whole || has(t("Velikost lišty")),
            Row::Buttons(buttons) => whole || any(buttons),
            Row::Wallpapers(motifs) => whole || motifs.iter().any(|motif| has(t(motif.name()))),
            Row::Small(_) if whole => true,
            Row::Small(switches) => {
                let switches = switches.iter().filter(|(name, ..)| has(name));
                let switches: Vec<Choice> = switches.cloned().collect();
                return (!switches.is_empty()).then_some(Row::Small(switches));
            }
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        };
        found.then_some(self)
    }

<<<<<<< HEAD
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
=======
    fn show(&self, view: &mut View, top: f32, model: &Model, input: &str) {
        let card = area(LEFT, top, INNER, self.height());
        let name = |view: &mut View, text: &str| {
            let place = area(LEFT + 14.0, top + 8.0, INNER - 28.0, 20.0);
            view.text(place, text, (Font::Strong, Align::Left), 1.0);
        };
        match self {
            Row::Title(text) => view.text(card, text, (Font::Strong, Align::Left), 0.7),
            Row::Note(text) => {
                let place = area(LEFT + 4.0, top, INNER - 8.0, 20.0);
                view.text(place, text, (Font::Normal, Align::Left), 0.65);
            }
            Row::Switch {
                name: text,
                note,
                on,
                action,
            } => {
                view.add(card, Look::Card, Some(action.clone()));
                name(view, text);
                let place = area(LEFT + 14.0, top + 28.0, INNER - 80.0, 18.0);
                view.text(place, note, (Font::Small, Align::Left), 0.65);
                let place = area(LEFT + INNER - 54.0, top + 16.0, 40.0, 22.0);
                view.add(place, Look::Switch(*on), Some(action.clone()));
            }
            Row::Small(switches) => small_switches(view, top, switches),
            Row::Choices(text, choices) => {
                view.add(card, Look::Card, None);
                name(view, text);
                for (index, (text, used, action)) in choices.iter().enumerate() {
                    let (left, width) = column(index, choices.len());
                    let place = area(left, top + 38.0, width, 34.0);
                    view.button(place, text, Font::Normal, *used, action.clone());
                }
            }
            Row::Screens(text, screens) => {
                view.add(card, Look::Card, None);
                name(view, text);
                for (index, ((text, used, action), dock, autohide)) in screens.iter().enumerate() {
                    let (left, width) = column(index, screens.len());
                    let place = area(left, top + 34.0, width, Self::SCREEN + 28.0);
                    view.add(place, Look::Hover, Some(action.clone()));
                    let look = Look::MiniScreen {
                        dock: *dock,
                        autohide: *autohide,
                    };
                    let middle = left + width / 2.0;
                    view.add(
                        area(middle - 48.0, top + 38.0, 96.0, Self::SCREEN),
                        look,
                        None,
                    );
                    if *used {
                        view.add(place, Look::Outline, None);
                    }
                    let place = area(left, top + 40.0 + Self::SCREEN, width, 18.0);
                    view.text(place, text, (Font::Small, Align::Center), 0.9);
                }
            }
            Row::Size(size) => {
                view.add(card, Look::Card, None);
                name(view, t("Velikost lišty"));
                let look = Look::Slider {
                    symbol: "",
                    value: slider_value(*size),
                    range: SIZES,
                };
                let place = area(LEFT + 14.0, top + 32.0, INNER - 28.0, 34.0);
                view.add(place, look, Some(Action::BarSize));
            }
            Row::Buttons(buttons) => {
                let width = (INNER - GAP) / 2.0;
                for (index, (text, main, action)) in buttons.iter().enumerate() {
                    let left = LEFT + index as f32 * (width + GAP);
                    let place = area(left, top, width, 34.0);
                    view.button(place, text, Font::Normal, *main, action.clone());
                }
            }
            Row::Wallpapers(motifs) => pictures(view, top, motifs, &model.settings),
            Row::Profile { index, name, used } => profile(view, top, *index, name, *used),
            Row::NewProfile => new_profile(view, top, input),
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        }
    }
}

/// Left side and width of one of the buttons on a card.
fn column(index: usize, count: usize) -> (f32, f32) {
    let width = (INNER - 28.0 - GAP * (count as f32 - 1.0)) / count as f32;
    (LEFT + 14.0 + index as f32 * (width + GAP), width)
}

fn small_switches(view: &mut View, top: f32, switches: &[Choice]) {
    let width = (INNER - GAP) / 2.0;
    for (index, (name, on, action)) in switches.iter().enumerate() {
        let left = LEFT + (index % 2) as f32 * (width + GAP);
        let top = top + (index / 2) as f32 * (Row::SMALL + GAP);
        let card = area(left, top, width, Row::SMALL);
        view.add(card, Look::Card, Some(action.clone()));
        let place = area(left + 14.0, top, width - 64.0, Row::SMALL);
        view.text(place, name, (Font::Normal, Align::Left), 1.0);
        let place = area(left + width - 48.0, top + 10.0, 36.0, 20.0);
        view.add(place, Look::Switch(*on), Some(action.clone()));
    }
}

/// Wallpapers to choose from, three in a row.
fn pictures(view: &mut View, top: f32, motifs: &[Motif], settings: &Settings) {
    let width = (INNER - 2.0 * GAP) / 3.0;
    for (index, &motif) in motifs.iter().enumerate() {
        let left = LEFT + index as f32 * (width + GAP);
        let place = area(left, top, width, Row::PICTURE);
        let wallpaper = Wallpaper {
            motif,
            variant: settings.variant,
            light: settings.time_of_day.then(Daylight::now),
        };
        let set = Some(Action::SetWallpaper(Some(motif)));
        view.add(place, Look::Wallpaper(wallpaper), set);
        if settings.motif == Some(motif) {
            view.add(place, Look::Outline, None);
        }
        let label = area(left + 4.0, top + Row::PICTURE + 2.0, width, 18.0);
        view.text(label, t(motif.name()), (Font::Small, Align::Left), 0.8);
    }
}

fn profile(view: &mut View, top: f32, index: usize, name: &str, used: bool) {
    let look = Look::Row {
        symbol: if used { "\u{E73E}" } else { "\u{E77B}" },
        text: name.into(),
        note: String::new(),
        selected: used,
    };
    let width = INNER - if used { 0.0 } else { 50.0 };
    let action = (!used).then_some(Action::UseProfile(index));
    view.add(area(LEFT, top, width, 42.0), look, action);
    if !used {
        let place = area(LEFT + INNER - 42.0, top, 42.0, 42.0);
        let delete = Action::DeleteProfile(index);
        view.button(place, "\u{E74D}", Font::Symbol, false, delete);
    }
}

fn new_profile(view: &mut View, top: f32, input: &str) {
    let place = area(LEFT, top, INNER - 50.0, 42.0);
    view.input(place, input, t("Název nového profilu"));
    let place = area(LEFT + INNER - 42.0, top, 42.0, 42.0);
    view.button(place, "\u{E710}", Font::Symbol, false, Action::Submit);
    view.keys = vec![(VK_RETURN, false, Action::Submit)];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_go_in_steps() {
        assert_eq!((bar_size(0.0), bar_size(1.0)), (0.75, 1.5));
        assert_eq!(bar_size(slider_value(1.0)), 1.0);
        assert_eq!(bar_size(slider_value(1.0) + 0.01), 1.0);
    }

    #[test]
    fn the_end_of_a_long_page_is_reachable() {
        let rows = |count| (0..count).map(|_| Row::Note(String::new())).collect();
        let few: Vec<Row> = rows(3);
        assert_eq!(last_page(&few), 3);
        let many: Vec<Row> = rows(100);
        let shown = last_page(&many) as f32;
        assert!(shown * (20.0 + GAP) - GAP <= HEIGHT - TOP - EDGE);
    }

    #[test]
    fn search_keeps_only_what_fits() {
        let one = |name: &str| (name.to_string(), false, Action::Close);
        let row = Row::Small(vec![one("Hledání"), one("Počasí")]);
        let has = |name: &str| plain(name).contains("poc");
        let Some(Row::Small(found)) = row.found(false, has) else {
            panic!("the weather was not found");
        };
        assert!(found == [one("Počasí")]);
        assert!(Row::Note("Počasí".into()).found(true, has).is_none());
    }
}
