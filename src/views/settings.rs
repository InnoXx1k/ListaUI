//! The settings window: pages on the left, rows of the chosen one or what the
//! user searches for on the right.

use super::{Action, EDGE, GAP, Look, Page, Slide, State, Switch, View, desktop, menu};
use crate::apps::plain;
use crate::graphics::{Align, Area, Font, area, palette};
use crate::keys::Keys;
use crate::lang::{fill, t};
use crate::model::Model;
use crate::settings::{
    DesktopWidget, Dock, Does, Edge, Glide, IslandPlace, Language, Live, Meter, PointerLook,
    Settings, Speed, Theme, Topic,
};
use crate::style::{Style, Typeface};
use crate::update::Update;
use crate::wallpaper::Motif;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

const WIDTH: f32 = 760.0;
const HEIGHT: f32 = 600.0;
const SIDEBAR: f32 = 190.0;
const LEFT: f32 = EDGE + SIDEBAR + 20.0;
const INNER: f32 = WIDTH - LEFT - EDGE - 8.0;
/// Where the rows start, below the heading.
const TOP: f32 = 58.0;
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
    /// Name and what the slider changes.
    Slider(&'static str, Slide),
    Styles(Vec<Style>),
    Buttons(Vec<Choice>),
    Wallpapers(Vec<Motif>),
    Profile {
        index: usize,
        name: String,
        used: bool,
        /// When it turns itself on.
        when: String,
    },
    NewProfile,
    /// What follows is only in the full settings.
    More,
    /// Name, what it does, its keys and whether it waits for new ones.
    Shortcut(String, Does, Option<Keys>, bool),
}

impl Page {
    const ALL: [Page; 10] = [
        Page::Look,
        Page::Wallpapers,
        Page::Bar,
        Page::Notifications,
        Page::Desktop,
        Page::Pointer,
        Page::Profiles,
        Page::Shortcuts,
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
            Page::Pointer => t("Kurzor"),
            Page::Profiles => t("Profily"),
            Page::Shortcuts => t("Zkratky"),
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
            Page::Pointer => "\u{E8B0}",
            Page::Profiles => "\u{E77B}",
            Page::Shortcuts => "\u{E765}",
            Page::System => "\u{E770}",
            Page::About => "\u{E946}",
        }
    }
}

pub fn settings(model: &Model, page: Page, state: &State) -> View {
    let mut view = View {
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
        with_more(rows(page, model), model.settings.full_settings)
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

/// A button in place of the rows that not everybody needs, or below them.
fn with_more(mut rows: Vec<Row>, full: bool) -> Vec<Row> {
    let Some(index) = rows.iter().position(|row| matches!(row, Row::More)) else {
        return rows;
    };
    rows.remove(index);
    let name = if full {
        t("Méně možností")
    } else {
        rows.truncate(index);
        t("Další možnosti")
    };
    let toggle = Action::Toggle(Switch::FullSettings);
    rows.push(Row::Buttons(vec![(name.into(), false, toggle)]));
    rows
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
            symbol: target.symbol().into(),
            text: target.name().into(),
            note: String::new(),
            selected: page == target && !searching,
        };
        let place = area(EDGE, TOP + index as f32 * 42.0, SIDEBAR, 36.0);
        view.add(place, look, Some(Action::Page(target)));
    }
    let mut button = |bottom: f32, symbol: &str, text: &str, action| {
        let look = Look::Row {
            symbol: symbol.into(),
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
            let theme =
                |name, theme| choice(name, settings.theme == theme, Action::SetTheme(theme));
            let language = |name, language| {
                let used = settings.language == language;
                choice(name, used, Action::SetLanguage(language))
            };
            let speed =
                |name, speed| choice(name, settings.speed == speed, Action::SetSpeed(speed));
            let mut rows: Vec<Row> = Style::ALL
                .chunks(4)
                .map(|styles| Row::Styles(styles.to_vec()))
                .collect();
            match settings.style {
                Style::Lista => rows.extend([
                    Row::Choices(
                        t("Světlý nebo tmavý"),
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
                ]),
                Style::Own => {
                    let typefaces = Typeface::ALL.map(|typeface| {
                        let used = settings.own_style.typeface == typeface;
                        choice(typeface.name(), used, Action::SetTypeface(typeface))
                    });
                    rows.extend([
                        Row::Slider(t("Barva pozadí"), Slide::Hue),
                        Row::Slider(t("Sytost pozadí"), Slide::Saturation),
                        Row::Slider(t("Světlost pozadí"), Slide::Lightness),
                        Row::Slider(t("Barva tlačítek"), Slide::Accent),
                        Row::Slider(t("Zaoblení rohů"), Slide::Roundness),
                        Row::Slider(t("Krytí pozadí"), Slide::Opacity),
                        Row::Choices(t("Písmo"), typefaces.into()),
                    ]);
                }
                _ => {}
            }
            rows.extend([
                Row::Choices(
                    t("Jazyk"),
                    vec![
                        language(t("Podle systému"), Language::System),
                        language("Čeština", Language::Czech),
                        language("English", Language::English),
                    ],
                ),
                Row::More,
                switch(
                    t("Motiv mění i tapetu"),
                    t("Ke každému motivu patří jedna naše"),
                    Switch::StyleWallpaper,
                ),
                switch(
                    t("Barvy podle písničky"),
                    t("Když hraje hudba, barvu určí její obal"),
                    Switch::CoverColors,
                ),
                Row::Choices(
                    t("Rychlost animací"),
                    vec![
                        speed(t("Žádné"), Speed::None),
                        speed(t("Pomalé"), Speed::Slow),
                        speed(t("Běžné"), Speed::Normal),
                        speed(t("Rychlé"), Speed::Fast),
                    ],
                ),
                Row::Note(
                    t("Vzhled pošleš kamarádům jako soubor, nic osobního v něm není.").into(),
                ),
                Row::Buttons(vec![
                    choice(t("Uložit vzhled"), false, Action::SaveTheme),
                    choice(t("Načíst vzhled"), false, Action::LoadTheme),
                ]),
            ]);
            rows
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
            };
            let island = |name: &str, place| {
                let used = settings.island == place;
                choice(name, used, Action::SetIsland(place))
            };
            let meters = Meter::ALL.map(|meter| {
                let shown = settings.meters.contains(&meter);
                choice(meter.name(), shown, Action::ToggleMeter(meter))
            });
            let mut rows = vec![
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
                Row::Slider(t("Velikost lišty"), Slide::BarSize),
                Row::Choices(
                    t("Dynamický ostrůvek"),
                    vec![
                        island(t("V liště"), IslandPlace::Bar),
                        island(t("Na ploše"), IslandPlace::Top),
                        island(t("Vypnutý"), IslandPlace::Off),
                    ],
                ),
                Row::More,
                switch(
                    t("Okna aplikace pod jednou ikonou"),
                    t("Víc oken je za sebou, klik ukáže jejich náhledy"),
                    Switch::GroupWindows,
                ),
                Row::Choices(t("Co ukazují statistiky"), meters.into()),
                small(&[
                    (t("Statistiky"), Switch::ShowMeters),
                    (t("Hledání"), Switch::ShowSearch),
                    (t("Počasí"), Switch::ShowWeather),
                    (t("Jazyk klávesnice"), Switch::ShowKeyboard),
                    (t("Roh s plochou"), Switch::ShowCorner),
                    (t("Mikrofon a kamera"), Switch::ShowPrivacy),
                    (t("Liška na liště"), Switch::ShowFox),
                    (t("Převleky lišky podle data"), Switch::FoxOutfits),
                    (t("Náhledy oken"), Switch::Previews),
                    (t("Odznaky a průběh"), Switch::Badges),
                    (t("Popisky po najetí"), Switch::Tips),
                ]),
                Row::Note(t("Další tlačítka připneš v rychlém nastavení špendlíkem.").into()),
            ];
            let index = 1 + rows
                .iter()
                .position(|row| matches!(row, Row::More))
                .expect("the page has more rows");
            if settings.island == IslandPlace::Off {
                rows.insert(index, small(&[(t("Přehrávač"), Switch::ShowMusic)]));
            } else {
                let topics = Topic::ALL.map(|topic| {
                    let on = settings.island_shows(topic);
                    choice(menu::topic_name(topic), on, Action::ShowTopic(topic))
                });
                rows.insert(index, Row::Small(topics.into()));
                let note = t("Ostrůvek přetáhneš myší kamkoli po liště i po ploše.");
                rows.insert(index + 1, Row::Note(note.into()));
                let note = t("Když ho na ploše nenajdeš, vrátí ho pravý klik na plochu.");
                rows.insert(index + 2, Row::Note(note.into()));
            }
            rows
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
        }
        Page::Pointer => {
            let mut rows = vec![switch(
                t("Vlastní kurzor myši"),
                t("Místo toho z Windows. Ve hrách zůstává původní"),
                Switch::Pointer,
            )];
            if settings.pointer {
                let looks = PointerLook::ALL.map(|look| {
                    let used = settings.pointer_material == look;
                    choice(look.name(), used, Action::SetPointerLook(look))
                });
                let glide = |name: &str, glide| {
                    let used = settings.pointer_feel == glide;
                    choice(name, used, Action::SetGlide(glide))
                };
                rows.push(Row::Choices(t("Vzhled kurzoru"), looks.into()));
                match settings.pointer_material {
                    PointerLook::Glass => rows.push(switch(
                        t("Sklo ohýbá obraz pod sebou"),
                        t("Pořád čte obrazovku. Na snímcích a nahrávkách kurzor chybí"),
                        Switch::PointerBends,
                    )),
                    PointerLook::Own => rows.extend([
                        Row::Slider(t("Barva"), Slide::PointerHue),
                        Row::Slider(t("Sytost"), Slide::PointerSaturation),
                        Row::Slider(t("Světlost"), Slide::PointerLightness),
                    ]),
                    PointerLook::Contrast => rows.push(Row::Note(
                        t("Sám se přebarví, aby byl vidět. Na snímcích a nahrávkách chybí.").into(),
                    )),
                    _ => {}
                }
                rows.extend([
                    Row::Slider(t("Velikost kurzoru"), Slide::PointerSize),
                    Row::Title(t("Pohyb")),
                    Row::Choices(
                        t("Jak klouže"),
                        vec![
                            glide(t("Svižně"), Glide::Crisp),
                            glide(t("Plynule"), Glide::Smooth),
                            glide(t("Tekutě"), Glide::Liquid),
                        ],
                    ),
                    Row::Slider(t("Jak moc klouže"), Slide::PointerAmount),
                    switch(
                        t("Bez zpoždění"),
                        t("Kurzor je přesně tam, kde je myš, jen se natáčí a pruží"),
                        Switch::PointerExact,
                    ),
                    switch(
                        t("Tečka na přesném místě"),
                        t("Ukazuje, kam klikneš, než kurzor dojede"),
                        Switch::PointerDot,
                    ),
                    switch(
                        t("Kroužek při kliknutí"),
                        t("Rozběhne se z místa, kam klikneš"),
                        Switch::PointerClicks,
                    ),
                    switch(
                        t("Odpadávající kapky"),
                        t("Při rychlém pohybu"),
                        Switch::PointerDrops,
                    ),
                    switch(
                        t("Klid"),
                        t("V klidu kurzor dýchá a při videu zmizí"),
                        Switch::PointerCalm,
                    ),
                    switch(
                        t("Najít zatřesením"),
                        t("Když myší zatřeseš, kurzor se na chvíli zvětší"),
                        Switch::PointerShake,
                    ),
                    Row::Title(t("U kurzoru")),
                    switch(
                        t("Štítky u kurzoru"),
                        t("Zkopírováno, jazyk klávesnice, Caps Lock, ztlumený mikrofon a psaní"),
                        Switch::PointerBadges,
                    ),
                ]);
                if settings.pointer_badges {
                    rows.push(switch(
                        t("Ztlumení v Discordu a podobných"),
                        t("Hledá v nich jen tlačítko ztlumení, když používají mikrofon"),
                        Switch::PointerCalls,
                    ));
                }
                rows.push(switch(
                    t("Odpočet jako kapka"),
                    t("Vedle kurzoru pomalu ubývá voda"),
                    Switch::PointerTimer,
                ));
            }
            rows
        }
        Page::Profiles => {
            let mut rows = vec![
                Row::Note(t("Každý profil má své ikony, widgety a statistiky.").into()),
                Row::Note(t("Hodiny u profilu: vyber, při čem se přepne sám.").into()),
            ];
            let profiles = settings.profiles.iter().enumerate();
            rows.extend(profiles.map(|(index, profile)| Row::Profile {
                index,
                name: profile.name.clone(),
                used: index == settings.profile,
                when: {
                    let full = profile.full_screen.then(|| t("celá obrazovka"));
                    let apps = profile.apps.iter().map(|app| app.name.as_str());
                    full.into_iter().chain(apps).collect::<Vec<_>>().join(", ")
                },
            }));
            if settings.profiles.len() < 6 {
                rows.push(Row::NewProfile);
            }
            rows
        }
        Page::Shortcuts => shortcuts(model),
        Page::System => vec![
            Row::Switch {
                name: t("Spouštět s Windows").into(),
                note: t("Lišta naběhne sama po přihlášení"),
                on: model.autostart,
                action: Action::ToggleAutostart,
            },
            switch(
                t("Klávesové zkratky"),
                t("Klávesa Windows otevře náš Start a Windows+V naši schránku"),
                Switch::TakeKeys,
            ),
            switch(
                t("Herní režim"),
                t("Widgety a animace stojí, když je něco přes celou obrazovku"),
                Switch::GameMode,
            ),
            switch(
                t("Šetřit na baterii"),
                t("Se zapnutým spořičem Windows se nic nehýbe a data se čtou méně často"),
                Switch::SavePower,
            ),
            Row::More,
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
                t("Ukazatel ve hře"),
                t("Vytížení, teplota grafiky a čas v rohu, když je něco přes celou obrazovku"),
                Switch::Overlay,
            ),
            switch(
                t("Náhled mezerníkem"),
                t("V Průzkumníku vyber soubor a zmáčkni mezerník"),
                Switch::Peek,
            ),
            switch(
                t("Čas u obrazovky"),
                t("Počítá čas v aplikacích, nic neopustí tenhle počítač"),
                Switch::ScreenTime,
            ),
        ],
        Page::About => about(model, switch),
    }
}

fn shortcuts(model: &Model) -> Vec<Row> {
    let settings = &model.settings;
    let row = |name: &str, does: Does| {
        let keys = settings.keys_of(&does);
        let waits = model.recording.as_ref() == Some(&does);
        Row::Shortcut(name.into(), does, keys, waits)
    };
    let mut rows = vec![
        Row::Note(t("Klikni na tlačítko a zmáčkni klávesy. Esc to zruší.").into()),
        row(t("Ztlumit nebo zapnout mikrofon"), Does::Microphone),
        row(t("Držet okno vždy navrchu"), Does::OnTop),
        row(t("Hledání"), Does::Search),
        row(t("Rychlé nastavení"), Does::Quick),
        row(t("Oznámení"), Does::Notifications),
        Row::More,
        row(t("Kapátko"), Does::Picker),
        row(t("Světlý nebo tmavý režim"), Does::Dark),
        row(t("Nerušit"), Does::Quiet),
        row(t("Nastavení ListaUI"), Does::Settings),
        row(t("Ukazatel ve hře"), Does::Overlay),
        row(t("Vlastní kurzor myši"), Does::Pointer),
        row(t("Větší kurzor"), Does::PointerLarger),
        row(t("Menší kurzor"), Does::PointerSmaller),
        row(t("Odpočet na 25 minut"), Does::Timer),
    ];
    if !settings.bar_pins.is_empty() {
        rows.push(Row::Title(t("Připnuté aplikace")));
    }
    let pins = settings.bar_programs();
    rows.extend(pins.map(|app| row(&app.name, Does::Open(app.clone()))));
    rows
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
    rows.push(Row::More);
    rows.push(Row::Note(
        t("Celé nastavení, poznámky a úkoly v jednom souboru, třeba na nový počítač:").into(),
    ));
    rows.push(Row::Buttons(vec![
        (t("Uložit všechno").into(), false, Action::SaveAll),
        (t("Načíst všechno").into(), false, Action::LoadAll),
    ]));
    let year = (t("Rok v ListaUI").into(), false, Action::ShowYear);
    rows.push(Row::Buttons(vec![year]));
    rows.push(Row::Note(
        t("Otevřený program v Rustu s licencí GPLv3.").into(),
    ));
    rows.push(Row::Note(
        t("Připojuje se jen na Open-Meteo, GitHub a kvůli kurzům na ČNB.").into(),
    ));
    rows
}

fn wallpapers(settings: &Settings) -> Vec<Row> {
    let mut rows = Vec::new();
    for (name, motifs) in Motif::GROUPS {
        rows.push(Row::Title(t(name)));
        let motifs = motifs.chunks(3);
        rows.extend(motifs.map(|motifs| Row::Wallpapers(motifs.to_vec())));
    }
    let mut buttons = vec![(
        t("Zamíchat tapety").into(),
        false,
        Action::ShuffleWallpapers,
    )];
    if settings.original_wallpaper.is_some() {
        let back = Action::SetWallpaper(None);
        buttons.push((t("Vrátit původní").into(), false, back));
    }
    rows.insert(0, Row::Buttons(buttons));
    let live = |name: &str, live| (name.into(), settings.live == live, Action::SetLive(live));
    rows.push(Row::Choices(
        t("Pohyb na ploše"),
        vec![
            live(t("Nic"), Live::Off),
            live(t("Sníh"), Live::Snow),
            live(t("Světlušky"), Live::Fireflies),
        ],
    ));
    for (name, note, switch) in [
        (
            t("Podle denní doby"),
            t("Světlo na útulných a přírodních tapetách se mění od rána do noci"),
            Switch::TimeOfDay,
        ),
        (
            t("Podle počasí"),
            t("Prší nebo sněží i na nich, město vybereš u počasí"),
            Switch::WeatherWallpaper,
        ),
    ] {
        rows.push(Row::Switch {
            name: name.into(),
            note,
            on: is_on(switch, settings),
            action: Action::Toggle(switch),
        });
    }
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
    const STYLE: f32 = 62.0;

    fn height(&self) -> f32 {
        match self {
            Row::More => 0.0,
            Row::Title(_) => 26.0,
            Row::Note(_) => 20.0,
            Row::Switch { .. } => 54.0,
            Row::Small(switches) => {
                let rows = switches.len().div_ceil(2) as f32;
                rows * (Self::SMALL + GAP) - GAP
            }
            Row::Choices(..) => 84.0,
            Row::Screens(..) => 70.0 + Self::SCREEN,
            Row::Slider(..) => 72.0,
            Row::Styles(_) => Self::STYLE + 20.0,
            Row::Buttons(_) => 34.0,
            Row::Wallpapers(_) => Self::PICTURE + 20.0,
            Row::Profile { .. } | Row::NewProfile | Row::Shortcut(..) => 42.0,
        }
    }

    /// What is left of the row when the user searches; the `whole` page may
    /// have been found by its name.
    fn found(self, whole: bool, has: impl Fn(&str) -> bool) -> Option<Self> {
        let any = |choices: &[Choice]| choices.iter().any(|(name, ..)| has(name));
        let found = match &self {
            Row::Title(_) | Row::Note(_) | Row::More | Row::Profile { .. } | Row::NewProfile => {
                false
            }
            Row::Switch { name, note, .. } => whole || has(name) || has(note),
            Row::Choices(name, choices) => whole || has(name) || any(choices),
            Row::Screens(name, screens) => {
                whole || has(name) || screens.iter().any(|((name, ..), ..)| has(name))
            }
            Row::Slider(name, _) => whole || has(name),
            Row::Shortcut(name, ..) => whole || has(name),
            Row::Styles(styles) => whole || styles.iter().any(|style| has(style.name())),
            Row::Buttons(buttons) => whole || any(buttons),
            Row::Wallpapers(motifs) => whole || motifs.iter().any(|motif| has(t(motif.name()))),
            Row::Small(_) if whole => true,
            Row::Small(switches) => {
                let switches = switches.iter().filter(|(name, ..)| has(name));
                let switches: Vec<Choice> = switches.cloned().collect();
                return (!switches.is_empty()).then_some(Row::Small(switches));
            }
        };
        found.then_some(self)
    }

    fn show(&self, view: &mut View, top: f32, model: &Model, input: &str) {
        let card = area(LEFT, top, INNER, self.height());
        let name = |view: &mut View, text: &str| {
            let place = area(LEFT + 14.0, top + 8.0, INNER - 28.0, 20.0);
            view.text(place, text, (Font::Strong, Align::Left), 1.0);
        };
        match self {
            Row::More => unreachable!("the page has a button instead"),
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
            Row::Slider(text, slide) => {
                view.add(card, Look::Card, None);
                name(view, text);
                let place = area(LEFT + 14.0, top + 34.0, INNER - 28.0, 26.0);
                view.slider(place, *slide, &model.settings);
            }
            Row::Styles(chosen) => styles(view, top, chosen, &model.settings),
            Row::Buttons(buttons) => {
                let width = (INNER - GAP) / 2.0;
                for (index, (text, main, action)) in buttons.iter().enumerate() {
                    let left = LEFT + index as f32 * (width + GAP);
                    let place = area(left, top, width, 34.0);
                    view.button(place, text, Font::Normal, *main, action.clone());
                }
            }
            Row::Wallpapers(motifs) => pictures(view, top, motifs, model),
            Row::Profile {
                index,
                name,
                used,
                when,
            } => profile(view, top, *index, (name, when), *used),
            Row::NewProfile => new_profile(view, top, input),
            Row::Shortcut(name, does, keys, waits) => {
                view.add(card, Look::Card, None);
                let place = area(LEFT + 14.0, top, INNER - 250.0, 42.0);
                view.text(place, name, (Font::Normal, Align::Left), 1.0);
                let text = match keys {
                    _ if *waits => t("Zmáčkni klávesy…").into(),
                    Some(keys) => keys.name(),
                    None => t("Nastavit").into(),
                };
                let record = Action::Record(does.clone());
                let place = area(LEFT + INNER - 222.0, top + 5.0, 176.0, 32.0);
                view.button(place, &text, Font::Normal, *waits, record);
                if keys.is_some() {
                    let place = area(LEFT + INNER - 40.0, top + 5.0, 32.0, 32.0);
                    let forget = Action::ForgetKeys(does.clone());
                    view.button(place, "\u{E711}", Font::SmallSymbol, false, forget);
                }
            }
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

/// Small samples of the styles, four in a row.
fn styles(view: &mut View, top: f32, styles: &[Style], settings: &Settings) {
    let width = (INNER - 3.0 * GAP) / 4.0;
    for (index, &style) in styles.iter().enumerate() {
        let left = LEFT + index as f32 * (width + GAP);
        sample(view, settings, style, area(left, top, width, Row::STYLE));
    }
}

/// One of them with its name below.
pub fn sample(view: &mut View, settings: &Settings, style: Style, place: Area) {
    let chosen = Settings {
        style,
        ..settings.clone()
    };
    // Windows always knows its colours, so nothing is left out here.
    if let Ok(palette) = palette(&chosen, None, None) {
        view.add(place, Look::Style(palette), Some(Action::SetStyle(style)));
    }
    if settings.style == style {
        view.add(place, Look::Outline, None);
    }
    let width = place.right - place.left;
    let label = area(place.left + 4.0, place.bottom + 1.0, width, 18.0);
    view.text(label, style.name(), (Font::Small, Align::Left), 0.8);
}

/// Wallpapers to choose from, three in a row.
fn pictures(view: &mut View, top: f32, motifs: &[Motif], model: &Model) {
    let width = (INNER - 2.0 * GAP) / 3.0;
    for (index, &motif) in motifs.iter().enumerate() {
        let left = LEFT + index as f32 * (width + GAP);
        let place = area(left, top, width, Row::PICTURE);
        let set = Some(Action::SetWallpaper(Some(motif)));
        view.add(place, Look::Wallpaper(model.wallpaper(motif)), set);
        if model.settings.motif == Some(motif) {
            view.add(place, Look::Outline, None);
        }
        let label = area(left + 4.0, top + Row::PICTURE + 2.0, width, 18.0);
        view.text(label, t(motif.name()), (Font::Small, Align::Left), 0.8);
    }
}

fn profile(view: &mut View, top: f32, index: usize, (name, when): (&str, &str), used: bool) {
    let look = Look::Row {
        symbol: if used { "\u{E73E}" } else { "\u{E77B}" }.into(),
        text: name.into(),
        note: when.into(),
        selected: used,
    };
    let width = INNER - if used { 50.0 } else { 100.0 };
    let action = (!used).then_some(Action::UseProfile(index));
    view.add(area(LEFT, top, width, 42.0), look, action);
    let place = area(LEFT + width + GAP, top, 42.0, 42.0);
    let when = Action::ShowTriggers(index);
    view.button(place, "\u{E823}", Font::Symbol, false, when);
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
        let mut settings = Settings::default();
        assert_eq!(Slide::BarSize.set(&mut settings, 1.0), 1.0);
        assert_eq!(settings.bar_size, 1.5);
        Slide::BarSize.set(&mut settings, 0.34);
        assert_eq!(settings.bar_size, 1.0);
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
