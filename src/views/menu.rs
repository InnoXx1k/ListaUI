//! Menus that open after a right click.

use super::notifications::Pause;
use super::{Action, Look, State, Switch, View};
use crate::apps::App;
use crate::bar::{Kind, Widget};
use crate::bin;
use crate::graphics::{Align, FOX, Font, area};
use crate::jump_list::Entry;
use crate::lang::t;
use crate::model::Model;
use crate::settings::{
    BarSpot, DesktopWidget, ISLAND_AT, IslandPlace, Meter, Settings, Side, Tile, Topic,
};
use crate::sound::Output;
use crate::system::Leave;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

const WIDTH: f32 = 260.0;
const EDGE: f32 = 6.0;
const ROW: f32 = 34.0;
const HEADING: f32 = 26.0;
const LINE: f32 = 9.0;
const SIDE_HEIGHT: f32 = 30.0;

/// What the menus offer.
#[derive(Clone, PartialEq)]
pub enum Choice {
    /// Something that the program itself offers.
    Open(Entry),
    Launch(App),
    PinToBar(App),
    UnpinFromBar(App),
    PinToStart(App),
    UnpinFromStart(App),
    NewGroup(App),
    /// Program, path of the group and its name.
    IntoGroup(App, String, String),
    OutOfGroup(App),
    Ungroup(App),
    Rename(App),
    Layouts,
    Edit,
    /// The program turns the profile with this number on.
    Trigger {
        index: usize,
        app: App,
        on: bool,
    },
    FullScreen {
        index: usize,
        on: bool,
    },
    CloseWindows(Vec<HWND>),
    /// Above all other windows, or as usual again.
    OnTop(HWND, bool),
    /// Where the program plays, None follows Windows.
    Output {
        app: String,
        output: Option<Output>,
        used: bool,
    },
    NameOutput(Output),
    HideOutput(Output),
    Pause(Pause),
    /// Stops or allows banners of the program with this path.
    Silence {
        path: String,
        on: bool,
    },
    Leave(Leave),
    Profile {
        index: usize,
        name: String,
        used: bool,
    },
    /// Shows or hides a part of the bar.
    Part {
        switch: Switch,
        on: bool,
    },
    Meter(Meter, bool),
    /// Whether the island shows it.
    Topic(Topic, bool),
    Island(IslandPlace),
    /// Back to its usual place, the same as choosing it again.
    IslandBack(IslandPlace),
    /// Takes a tile off the bar.
    RemoveTile(Tile),
    /// Takes the icon of a background program off the bar.
    UnpinTray(String),
    /// Opens a page or a program of Windows.
    Page {
        symbol: &'static str,
        name: &'static str,
        target: &'static str,
    },
    ShowDesktop,
    ClearShelf,
    /// Asks before it deletes everything.
    EmptyBin,
    ChooseTrayIcons,
    /// Where to show the weather for.
    City,
    Words(bool),
    WriteNotes,
    ChooseDay,
    ChoosePhotos,
    NextPhoto,
    FirstSize(DesktopWidget),
    Align(DesktopWidget, Side),
    WidgetLook(DesktopWidget),
    WidgetSettings,
    HideWidget(DesktopWidget),
    Settings,
    Quit,
}

#[derive(Clone, PartialEq)]
pub enum Row {
    Heading(String),
    Line,
    /// Nine places on the screen, one of them can be in use.
    Sides(DesktopWidget, Option<Side>),
    Choice(Choice),
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Row::Heading(_) => HEADING,
            Row::Line => LINE,
            Row::Sides(..) => 3.0 * SIDE_HEIGHT + 8.0,
            Row::Choice(_) => ROW,
        }
    }
}

impl Choice {
    /// What the choice removes, so that it can be offered back.
    pub fn removes(&self) -> Option<&'static str> {
        Some(match self {
            Choice::UnpinFromBar(_) | Choice::UnpinFromStart(_) => t("Odepnuto"),
            Choice::UnpinTray(_) | Choice::RemoveTile(_) => t("Odebráno z lišty"),
            Choice::OutOfGroup(_) => t("Vyndáno ze skupiny"),
            Choice::Ungroup(_) => t("Skupina je zrušená"),
            Choice::HideWidget(_) | Choice::HideOutput(_) => t("Skryto"),
            Choice::Part { on: true, .. } => t("Skryto"),
            _ => return None,
        })
    }

    /// Symbol and name; programs and their entries have an icon instead.
    fn look(&self) -> (&str, &str) {
        match self {
            Choice::Open(entry) => ("", &entry.name),
            Choice::Launch(app) => ("", &app.name),
            Choice::PinToBar(_) => ("\u{E718}", t("Připnout na lištu")),
            Choice::UnpinFromBar(_) => ("\u{E77A}", t("Odepnout z lišty")),
            Choice::PinToStart(_) => ("\u{E718}", t("Připnout do Startu")),
            Choice::UnpinFromStart(_) => ("\u{E77A}", t("Odepnout ze Startu")),
            Choice::NewGroup(_) => ("\u{E8F4}", t("Nová skupina")),
            Choice::IntoGroup(_, _, name) => ("\u{E8B7}", name),
            Choice::OutOfGroup(_) => ("\u{E77A}", t("Vyndat ze skupiny")),
            Choice::Ungroup(_) => ("\u{E77A}", t("Zrušit skupinu")),
            Choice::Rename(app) if app.is_group() => ("\u{E70F}", t("Přejmenovat skupinu")),
            Choice::Rename(_) => ("\u{E70F}", t("Vlastní název a ikona")),
            Choice::Layouts => ("\u{F246}", t("Rozložení oken")),
            Choice::Edit => ("\u{E70F}", t("Upravit lištu a plochu")),
            Choice::Trigger { app, on, .. } => (if *on { "\u{E73E}" } else { "" }, &app.name),
            Choice::FullScreen { on, .. } => (
                if *on { "\u{E73E}" } else { "" },
                t("Něco přes celou obrazovku"),
            ),
            Choice::CloseWindows(windows) if windows.len() > 1 => {
                ("\u{E8BB}", t("Zavřít všechna okna"))
            }
            Choice::OnTop(_, true) => ("\u{E840}", t("Držet vždy navrchu")),
            Choice::OnTop(_, false) => ("\u{E77A}", t("Nedržet navrchu")),
            Choice::Output { output, used, .. } => {
                let name = output.as_ref().map(|output| output.name.as_str());
                let symbol = if *used { "\u{E73E}" } else { "" };
                (symbol, name.unwrap_or(t("Podle Windows")))
            }
            Choice::NameOutput(_) => ("\u{E70F}", t("Přejmenovat")),
            Choice::HideOutput(_) => ("\u{ED1A}", t("Skrýt")),
            Choice::CloseWindows(_) => ("\u{E8BB}", t("Zavřít okno")),
            Choice::Pause(pause) => match pause {
                Pause::Hour => ("\u{E916}", t("Na hodinu")),
                Pause::Morning => ("\u{E708}", t("Do rána do 8:00")),
                Pause::Always => ("\u{E7ED}", t("Dokud je nezapnu")),
                Pause::Off => ("\u{EA8F}", t("Zapnout oznámení")),
            },
            Choice::Silence { on: false, .. } => ("\u{E7ED}", t("Nevyskakovat z téhle aplikace")),
            Choice::Silence { on: true, .. } => ("\u{EA8F}", t("Znovu vyskakovat")),
            Choice::Leave(how) => match how {
                Leave::Lock => ("\u{E72E}", t("Zamknout")),
                Leave::Sleep => ("\u{E708}", t("Uspat")),
                Leave::SignOut => ("\u{F3B1}", t("Odhlásit")),
                Leave::Restart => ("\u{E777}", t("Restartovat")),
                Leave::ShutDown => ("\u{E7E8}", t("Vypnout")),
            },
            Choice::Profile { name, used, .. } => (if *used { "\u{E73E}" } else { "" }, name),
            Choice::Part { switch, on } => (
                if *on { "\u{ED1A}" } else { "\u{E890}" },
                part_name(*switch, *on),
            ),
            Choice::Meter(meter, on) => (if *on { "\u{E73E}" } else { "" }, meter.name()),
            Choice::Topic(topic, on) => (if *on { "\u{E73E}" } else { "" }, topic_name(*topic)),
            Choice::Island(IslandPlace::Bar) => ("\u{E74B}", t("Dynamický ostrůvek v liště")),
            Choice::Island(IslandPlace::Top) => ("\u{E74A}", t("Přesunout nahoru na plochu")),
            Choice::IslandBack(_) => ("\u{E7A7}", t("Vrátit ostrůvek na původní místo")),
            Choice::Island(IslandPlace::Off) => ("\u{ED1A}", t("Vypnout ostrůvek")),
            Choice::RemoveTile(_) | Choice::UnpinTray(_) => ("\u{E77A}", t("Odebrat z lišty")),
            Choice::Page { symbol, name, .. } => (symbol, t(name)),
            Choice::ShowDesktop => ("\u{E8FC}", t("Zobrazit plochu")),
            Choice::ClearShelf => ("\u{E74D}", t("Vyprázdnit poličku")),
            Choice::EmptyBin => ("\u{E74D}", t("Vysypat koš")),
            Choice::ChooseTrayIcons => ("\u{E718}", t("Vybrat ikony pro lištu")),
            Choice::Words(on) => (if *on { "\u{E73E}" } else { "" }, t("Čas slovy")),
            Choice::WriteNotes => ("\u{E70F}", t("Upravit poznámky")),
            Choice::ChooseDay => ("\u{E787}", t("Změnit den")),
            Choice::ChoosePhotos => ("\u{E8B7}", t("Vybrat složku")),
            Choice::NextPhoto => ("\u{E72A}", t("Další fotka")),
            Choice::City => ("\u{E707}", t("Změnit město")),
            // Drawn as one of nine places.
            Choice::Align(..) => ("", ""),
            Choice::FirstSize(_) => ("\u{E740}", t("Původní velikost")),
            Choice::WidgetLook(_) => ("\u{E790}", t("Vzhled widgetu")),
            Choice::WidgetSettings => (FOX, t("Nastavení widgetů")),
            Choice::HideWidget(_) => ("\u{ED1A}", t("Skrýt widget")),
            Choice::Settings => (FOX, t("Nastavení ListaUI")),
            Choice::Quit => ("\u{E7E8}", t("Ukončit ListaUI")),
        }
    }
}

pub fn topic_name(topic: Topic) -> &'static str {
    match topic {
        Topic::Event => t("Další událost"),
        Topic::Music => t("Hudba"),
        Topic::Timer => t("Časovač"),
        Topic::Download => t("Stahování"),
        Topic::Notification => t("Oznámení"),
        Topic::Volume => t("Hlasitost a jas"),
        Topic::Charger => t("Nabíječka"),
    }
}

/// What a right click on the island offers.
pub fn island_rows(settings: &Settings) -> Vec<Row> {
    let mut rows = vec![Row::Heading(t("Co ukazovat").into())];
    rows.extend(Topic::ALL.map(|topic| {
        let on = settings.island_shows(topic);
        Row::Choice(Choice::Topic(topic, on))
    }));
    rows.push(Row::Line);
    let other = match settings.island {
        IslandPlace::Top => IslandPlace::Bar,
        _ => IslandPlace::Top,
    };
    if (settings.island_spot, settings.island_at) != (BarSpot::USUAL, ISLAND_AT) {
        rows.push(Row::Choice(Choice::IslandBack(settings.island)));
    }
    rows.extend([other, IslandPlace::Off].map(|place| Row::Choice(Choice::Island(place))));
    rows
}

fn part_name(switch: Switch, on: bool) -> &'static str {
    match (switch, on) {
        (Switch::ShowMeters, true) => t("Skrýt statistiky"),
        (Switch::ShowMeters, false) => t("Ukázat statistiky"),
        (Switch::ShowMusic, true) => t("Skrýt přehrávač"),
        (Switch::ShowMusic, false) => t("Ukázat přehrávač"),
        (Switch::ShowSearch, true) => t("Skrýt hledání"),
        (Switch::ShowSearch, false) => t("Ukázat hledání"),
        (Switch::ShowWeather, true) => t("Skrýt počasí"),
        (Switch::ShowWeather, false) => t("Ukázat počasí"),
        (Switch::ShowKeyboard, true) => t("Skrýt jazyk klávesnice"),
        (Switch::ShowKeyboard, false) => t("Ukázat jazyk klávesnice"),
        (Switch::ShowPrivacy, true) => t("Skrýt mikrofon a kameru"),
        (Switch::ShowPrivacy, false) => t("Ukázat mikrofon a kameru"),
        (Switch::ShowFox, true) => t("Schovat lišku"),
        (Switch::ShowFox, false) => t("Ukázat lišku"),
        (Switch::FoxOutfits, true) => t("Svléknout převlek"),
        (Switch::FoxOutfits, false) => t("Převlékat podle data"),
        (Switch::ShowCorner, true) => t("Vypnout roh s plochou"),
        (Switch::ShowCorner, false) => t("Zapnout roh s plochou"),
        // The rest is only in the settings.
        _ => "",
    }
}

/// What a right click on a part of the bar offers for it.
pub fn part_rows(kind: Option<Kind>, model: &Model) -> Vec<Row> {
    let settings = &model.settings;
    let hide = |switch| Choice::Part { switch, on: true };
    let page = |symbol, name, target| Choice::Page {
        symbol,
        name,
        target,
    };
    let sound = [
        page("\u{E9E9}", "Směšovač hlasitosti", "ms-settings:apps-volume"),
        page("\u{E767}", "Nastavení zvuku", "ms-settings:sound"),
        Choice::RemoveTile(Tile::Sound),
    ];
    let choices = match kind {
        Some(Kind::Widget(widget)) => match widget {
            Widget::System => {
                let mut rows = vec![Row::Heading(t("Co ukazovat").into())];
                rows.extend(Meter::ALL.map(|meter| {
                    let shown = settings.meters.contains(&meter);
                    Row::Choice(Choice::Meter(meter, shown))
                }));
                rows.push(Row::Choice(hide(Switch::ShowMeters)));
                return rows;
            }
            Widget::Start => return start_rows(),
            Widget::Music => vec![hide(Switch::ShowMusic)],
            Widget::Search => vec![hide(Switch::ShowSearch)],
            Widget::Weather => vec![Choice::City, hide(Switch::ShowWeather)],
            Widget::Corner => vec![hide(Switch::ShowCorner)],
            Widget::Keyboard => vec![
                page(
                    "\u{E765}",
                    "Nastavení klávesnice",
                    "ms-settings:regionlanguage",
                ),
                hide(Switch::ShowKeyboard),
            ],
            Widget::Sound => sound.into(),
            Widget::Clipboard => vec![Choice::RemoveTile(Tile::Clipboard)],
            Widget::Battery => vec![
                page("\u{E83F}", "Nastavení napájení", "ms-settings:powersleep"),
                Choice::RemoveTile(Tile::Battery),
            ],
            Widget::Tray => vec![Choice::ChooseTrayIcons],
            Widget::Privacy => vec![hide(Switch::ShowPrivacy)],
            Widget::Shelf => vec![Choice::ClearShelf],
            Widget::Bin => {
                let open = page("\u{E8B7}", "Otevřít koš", bin::FOLDER);
                let mut choices = vec![open, Choice::RemoveTile(Tile::Bin)];
                if model.bin.files > 0 {
                    choices.insert(1, Choice::EmptyBin);
                }
                choices
            }
            Widget::Quick => vec![page("\u{E774}", "Nastavení sítě", "ms-settings:network")],
            Widget::Clock => {
                let mut rows = pauses(model);
                rows.push(Row::Line);
                let pages = [
                    page(
                        "\u{E787}",
                        "Nastavení data a času",
                        "ms-settings:dateandtime",
                    ),
                    page(
                        "\u{EA8F}",
                        "Nastavení oznámení",
                        "ms-settings:notifications",
                    ),
                ];
                rows.extend(pages.map(Row::Choice));
                return rows;
            }
            _ => Vec::new(),
        },
        Some(Kind::Tile(tile @ Tile::Notifications)) => {
            let mut rows = pauses(model);
            rows.push(Row::Choice(Choice::RemoveTile(tile)));
            return rows;
        }
        Some(Kind::Tile(tile)) => vec![Choice::RemoveTile(tile)],
        _ => Vec::new(),
    };
    choices.into_iter().map(Row::Choice).collect()
}

/// For how long to stop banners. Those of Windows can only be turned off.
pub fn pauses(model: &Model) -> Vec<Row> {
    if !model.settings.own_banners {
        return Vec::new();
    }
    if model.settings.is_quiet() {
        return vec![Row::Choice(Choice::Pause(Pause::Off))];
    }
    let choices = [Pause::Hour, Pause::Morning, Pause::Always].map(Choice::Pause);
    let mut rows = vec![Row::Heading(t("Pozastavit oznámení").into())];
    rows.extend(choices.map(Row::Choice));
    rows
}

/// The same as Windows+X.
fn start_rows() -> Vec<Row> {
    let pages = [
        (
            "\u{E71D}",
            "Nainstalované aplikace",
            "ms-settings:appsfeatures",
        ),
        ("\u{E945}", "Možnosti napájení", "ms-settings:powersleep"),
        ("\u{E770}", "O systému", "ms-settings:about"),
        ("\u{E772}", "Správce zařízení", "devmgmt.msc"),
        ("\u{EDA2}", "Správa disků", "diskmgmt.msc"),
        ("\u{E756}", "Terminál", "powershell.exe"),
        ("\u{E8B7}", "Průzkumník souborů", "explorer.exe"),
        ("\u{E713}", "Nastavení Windows", "ms-settings:"),
    ];
    let pages = pages.map(|(symbol, name, target)| {
        Row::Choice(Choice::Page {
            symbol,
            name,
            target,
        })
    });
    let ways = [Leave::Sleep, Leave::Restart, Leave::ShutDown];
    let ways = ways.map(|way| Row::Choice(Choice::Leave(way)));
    pages.into_iter().chain([Row::Line]).chain(ways).collect()
}

pub fn menu(rows: &[Row], state: &State) -> View {
    let choices = rows.iter().filter(|row| matches!(row, Row::Choice(_)));
    // Number zero means that no arrow key was pressed yet.
    let count = choices.count() + 1;
    let mut view = View {
        width: WIDTH,
        height: 2.0 * EDGE + rows.iter().map(Row::height).sum::<f32>(),
        count,
        visible: count,
        is_list: true,
        ..Default::default()
    };
    let mut top = EDGE;
    let mut number = 0;
    for row in rows {
        match row {
            Row::Heading(name) => {
                let place = area(EDGE + 10.0, top, WIDTH - 2.0 * EDGE - 20.0, HEADING);
                view.text(place, name, (Font::Small, Align::Left), 0.65);
            }
            Row::Line => {
                let place = area(EDGE + 8.0, top + LINE / 2.0, WIDTH - 2.0 * EDGE - 16.0, 1.0);
                view.add(place, Look::Progress(0.0), None);
            }
            Row::Sides(widget, used) => sides(&mut view, *widget, *used, top + 2.0),
            Row::Choice(choice) => {
                number += 1;
                one(&mut view, choice, top, state.selected == number);
            }
        }
        top += row.height();
    }
    view
}

/// A small screen with nine places.
fn sides(view: &mut View, widget: DesktopWidget, used: Option<Side>, top: f32) {
    const COLUMN: f32 = (WIDTH - 2.0 * EDGE - 16.0) / 3.0;
    for (row, vertical) in (0..).zip([-1, 0, 1]) {
        for (column, horizontal) in (0..).zip([-1, 0, 1]) {
            let side = (horizontal, vertical);
            let left = EDGE + 8.0 + column as f32 * COLUMN;
            let top = top + row as f32 * SIDE_HEIGHT;
            let place = area(left + 2.0, top + 2.0, COLUMN - 4.0, SIDE_HEIGHT - 4.0);
            let choose = Action::Choose(Choice::Align(widget, side));
            view.button(place, "", Font::Small, used == Some(side), choose);
            // A short line shows where in the place the widget would be.
            let mark = area(
                left + COLUMN / 2.0 - 7.0 + horizontal as f32 * (COLUMN / 2.0 - 16.0),
                top + SIDE_HEIGHT / 2.0 - 2.0 + vertical as f32 * 7.0,
                14.0,
                4.0,
            );
            if used != Some(side) {
                view.add(mark, Look::Progress(1.0), None);
            }
        }
    }
}

fn one(view: &mut View, choice: &Choice, top: f32, selected: bool) {
    let action = Action::Choose(choice.clone());
    let place = area(EDGE, top, WIDTH - 2.0 * EDGE, ROW);
    view.add(place, Look::Hover, Some(action.clone()));
    if selected {
        view.add(place, Look::Outline, None);
        view.keys = vec![(VK_RETURN, false, action)];
    }
    let (symbol, name) = choice.look();
    let icon = area(EDGE + 11.0, top + (ROW - 18.0) / 2.0, 18.0, 18.0);
    match choice {
        Choice::Launch(app) => view.icon(icon, &app.path, &app.name),
        Choice::Open(entry) => {
            let (file, index) = entry.icon.clone();
            view.add(icon, Look::FileIcon { file, index }, None);
        }
        _ => {
            let place = area(EDGE + 6.0, top, 28.0, ROW);
            view.text(place, symbol, (Font::Symbol, Align::Center), 0.9);
        }
    }
    let place = area(EDGE + 40.0, top, WIDTH - 2.0 * EDGE - 48.0, ROW);
    view.text(place, name, (Font::Normal, Align::Left), 1.0);
}
