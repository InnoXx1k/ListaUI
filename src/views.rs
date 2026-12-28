//! What each panel contains. A view is a list of items; the panel draws it
//! and uses the same list to find what was clicked.

use crate::bar::{Widget, battery_symbol};
use crate::calendar::{self, Month};
use crate::graphics::{Align, Area, Font, area};
use crate::media::Command;
use crate::model::Model;
use crate::network::{Connection, Network, Networks};
use crate::settings::{Settings, Theme};
use crate::sound::AppVolume;
use crate::status::Status;
use crate::tray;

const WIDTH: f32 = 340.0;
const EDGE: f32 = 12.0;
const INNER: f32 = WIDTH - 2.0 * EDGE;
const GAP: f32 = 8.0;

#[derive(Clone, PartialEq)]
pub enum Action {
    Volume,
    AppVolume(String),
    ToggleMute,
    Connect(String),
    Open(&'static str),
    Notifications,
    Media(Command),
    ChangeMonth(i32),
    Tray(tray::Key),
    Close,
    Page(Page),
    SetTheme(Theme),
    Toggle(Switch),
}

/// Settings that are either on or off.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Switch {
    Autohide,
    ShowSystem,
    ShowMusic,
}

impl Switch {
    pub fn of(self, settings: &mut Settings) -> &mut bool {
        match self {
            Switch::Autohide => &mut settings.autohide,
            Switch::ShowSystem => &mut settings.show_system,
            Switch::ShowMusic => &mut settings.show_music,
        }
    }
}

/// Pages of the settings window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Look,
    Bar,
    About,
}

pub enum Look {
    /// Background that groups other items.
    Card,
    Text {
        text: String,
        font: Font,
        align: Align,
        opacity: f32,
    },
    /// Text on a highlighted background, for buttons and today's date.
    Button {
        text: String,
        font: Font,
        selected: bool,
    },
    Row {
        symbol: &'static str,
        text: String,
        note: String,
        selected: bool,
    },
    /// Thick bar with a symbol inside; `value` is 0 to 1.
    Slider {
        symbol: &'static str,
        value: f32,
    },
    Progress(f32),
    Ring {
        value: f32,
        text: String,
    },
    /// Icon of the program at this path.
    AppIcon(String),
    Cover,
    Switch(bool),
    TrayIcon(tray::Key),
    /// Name of the background program under the pointer.
    TrayHint,
}

pub struct Item {
    pub area: Area,
    pub look: Look,
    pub action: Option<Action>,
}

#[derive(Default)]
pub struct View {
    pub items: Vec<Item>,
    pub width: f32,
    pub height: f32,
}

/// Data that only an open panel needs.
#[derive(Clone, PartialEq)]
pub enum Details {
    None,
    Sound {
        device: String,
        apps: Vec<AppVolume>,
    },
    Network(Networks),
    Disk(u8),
    Month(Month),
    Page(Page),
}

pub fn build(widget: Widget, model: &Model, details: &Details) -> View {
    let status = &model.status;
    let mut view = View {
        width: WIDTH,
        items: Vec::new(),
        height: EDGE,
    };
    match (widget, details) {
        (Widget::Sound, Details::Sound { device, apps }) => sound(&mut view, status, device, apps),
        (Widget::Network, Details::Network(networks)) => network(&mut view, status, networks),
        (Widget::System | Widget::Battery, Details::Disk(disk)) => system(&mut view, status, *disk),
        (Widget::Clock, Details::Month(month)) => clock(&mut view, status, *month),
        (Widget::Music, _) => music(&mut view, status),
        (Widget::Tray, _) => tray_icons(&mut view, &model.tray),
        (Widget::Settings, Details::Page(page)) => return settings(&model.settings, *page),
        _ => unreachable!("{widget:?} got the details of another panel"),
    }
    view.height += EDGE;
    view
}

impl View {
    /// Moves down and returns the top of the new block.
    fn block(&mut self, height: f32) -> f32 {
        let gap = if self.items.is_empty() { 0.0 } else { GAP };
        let top = self.height + gap;
        self.height = top + height;
        top
    }

    fn card(&mut self, height: f32) -> f32 {
        let top = self.block(height);
        self.add(area(EDGE, top, INNER, height), Look::Card, None);
        top
    }

    fn add(&mut self, area: Area, look: Look, action: Option<Action>) {
        self.items.push(Item { area, look, action });
    }

    fn text(&mut self, area: Area, text: &str, (font, align): (Font, Align), opacity: f32) {
        let text = text.to_string();
        let look = Look::Text {
            text,
            font,
            align,
            opacity,
        };
        self.add(area, look, None);
    }

    /// Title on the left, note on the right.
    fn title(&mut self, title: &str, note: &str) {
        let top = self.block(22.0);
        let place = area(EDGE + 4.0, top, INNER - 8.0, 22.0);
        self.text(place, title, (Font::Strong, Align::Left), 1.0);
        let place = area(EDGE + 90.0, top, INNER - 94.0, 22.0);
        self.text(place, note, (Font::Small, Align::Right), 0.6);
    }

    fn message(&mut self, text: &str) {
        let top = self.card(40.0);
        let place = area(EDGE + 8.0, top, INNER - 16.0, 40.0);
        self.text(place, text, (Font::Normal, Align::Center), 0.8);
    }

    /// Buttons of the same width next to each other.
    fn buttons(&mut self, buttons: &[(&str, Action)]) {
        let top = self.block(34.0);
        let count = buttons.len() as f32;
        let width = (INNER - GAP * (count - 1.0)) / count;
        for (index, (text, action)) in buttons.iter().enumerate() {
            let left = EDGE + index as f32 * (width + GAP);
            let look = Look::Button {
                text: text.to_string(),
                font: Font::Normal,
                selected: false,
            };
            self.add(area(left, top, width, 34.0), look, Some(action.clone()));
        }
    }
}

fn sound(view: &mut View, status: &Status, device: &str, apps: &[AppVolume]) {
    view.title("Zvuk", device);
    match status.volume {
        Some(volume) => {
            let top = view.block(38.0);
            let look = Look::Slider {
                symbol: if volume.muted { "\u{E74F}" } else { "\u{E767}" },
                value: volume.level,
            };
            view.add(area(EDGE, top, INNER, 38.0), look, Some(Action::Volume));
            let mute = if volume.muted {
                "Zapnout zvuk"
            } else {
                "Ztlumit"
            };
            view.buttons(&[
                (mute, Action::ToggleMute),
                ("Nastavení zvuku", Action::Open("ms-settings:sound")),
            ]);
        }
        None => view.message("Není připojené žádné zvukové zařízení"),
    }
    for app in apps.iter().take(6) {
        let top = view.card(56.0);
        view.add(
            area(EDGE + 12.0, top + 14.0, 28.0, 28.0),
            Look::AppIcon(app.path.clone()),
            None,
        );
        let left = EDGE + 52.0;
        let width = INNER - 64.0;
        let place = area(left, top + 6.0, width, 18.0);
        view.text(place, &app.name, (Font::Normal, Align::Left), 0.9);
        let look = Look::Slider {
            symbol: "",
            value: app.level,
        };
        let action = Action::AppVolume(app.name.clone());
        view.add(area(left, top + 28.0, width, 18.0), look, Some(action));
    }
}

fn network(view: &mut View, status: &Status, networks: &Networks) {
    let state = match status.connection {
        Connection::Wifi => "Připojeno přes Wi-Fi",
        Connection::Cable => "Připojeno kabelem",
        Connection::Offline => "Odpojeno",
    };
    view.title("Síť", state);
    match networks {
        Networks::Found(list) if list.is_empty() => view.message("Hledám sítě…"),
        Networks::Found(list) => {
            for network in list.iter().take(7) {
                network_row(view, network);
            }
        }
        Networks::NoAdapter => view.message("Počítač nemá Wi-Fi"),
        Networks::TurnedOff => view.message("Wi-Fi je vypnutá"),
        Networks::Failed(code) => view.message(&format!("Sítě nejde načíst (chyba {code})")),
        Networks::LocationDenied => {
            view.message("Windows ukáže sítě až po povolení polohy");
            view.buttons(&[(
                "Povolit polohu",
                Action::Open("ms-settings:privacy-location"),
            )]);
        }
    }
    view.buttons(&[
        ("Nastavení sítě", Action::Open("ms-settings:network")),
        ("Bluetooth", Action::Open("ms-settings:bluetooth")),
    ]);
}

fn network_row(view: &mut View, network: &Network) {
    let top = view.block(38.0);
    let action = match &network.profile {
        _ if network.connected => None,
        Some(profile) => Some(Action::Connect(profile.clone())),
        // A new network may need a password, which Windows asks for itself.
        None => Some(Action::Open("ms-settings:network-wifi")),
    };
    let note = match (network.connected, &network.profile) {
        (true, _) => "Připojeno".into(),
        (false, Some(_)) => format!("Uložená · {} %", network.signal),
        (false, None) => format!("{} %", network.signal),
    };
    let look = Look::Row {
        symbol: if network.secured {
            "\u{E72E}"
        } else {
            "\u{E701}"
        },
        text: network.name.clone(),
        note,
        selected: network.connected,
    };
    view.add(area(EDGE, top, INNER, 38.0), look, action);
}

fn system(view: &mut View, status: &Status, disk: u8) {
    view.title("Systém", "");
    let top = view.card(104.0);
    let meters = [
        ("Procesor", status.processor),
        ("Paměť", status.memory),
        ("Disk C:", disk),
    ];
    let width = INNER / 3.0;
    for (index, (name, percent)) in meters.into_iter().enumerate() {
        let left = EDGE + index as f32 * width;
        let look = Look::Ring {
            value: percent as f32 / 100.0,
            text: format!("{percent} %"),
        };
        view.add(
            area(left + width / 2.0 - 30.0, top + 12.0, 60.0, 60.0),
            look,
            None,
        );
        let label = area(left, top + 78.0, width, 18.0);
        view.text(label, name, (Font::Small, Align::Center), 0.7);
    }
    if let Some(battery) = status.battery {
        let top = view.card(40.0);
        let place = area(EDGE + 10.0, top, 24.0, 40.0);
        let symbol = battery_symbol(battery.percent);
        view.text(place, &symbol, (Font::Symbol, Align::Center), 1.0);
        let state = if battery.charging {
            "nabíjí se"
        } else {
            "na baterii"
        };
        let text = format!("{} %, {state}", battery.percent);
        let place = area(EDGE + 44.0, top, INNER - 56.0, 40.0);
        view.text(place, &text, (Font::Normal, Align::Left), 0.9);
    }
    view.buttons(&[
        ("Správce úloh", Action::Open("taskmgr.exe")),
        ("Napájení", Action::Open("ms-settings:powersleep")),
    ]);
}

fn clock(view: &mut View, status: &Status, month: Month) {
    let today = calendar::today();
    let top = view.block(70.0);
    let place = area(EDGE + 4.0, top, INNER - 8.0, 46.0);
    view.text(place, &status.time, (Font::Huge, Align::Left), 1.0);
    let place = area(EDGE + 4.0, top + 46.0, INNER - 8.0, 20.0);
    view.text(place, &today.text(), (Font::Normal, Align::Left), 0.7);

    let first = month.first_weekday();
    let weeks = (first + month.days() + 6) / 7;
    let top = view.card(76.0 + weeks as f32 * 32.0);
    let place = area(EDGE + 14.0, top + 8.0, 200.0, 30.0);
    view.text(place, &month.name(), (Font::Strong, Align::Left), 1.0);
    for (symbol, step, left) in [("\u{E76B}", -1, 74.0), ("\u{E76C}", 1, 40.0)] {
        let look = Look::Button {
            text: symbol.into(),
            font: Font::Symbol,
            selected: false,
        };
        let place = area(EDGE + INNER - left, top + 8.0, 30.0, 30.0);
        view.add(place, look, Some(Action::ChangeMonth(step)));
    }

    let column = (INNER - 16.0) / 7.0;
    let left = |weekday: i32| EDGE + 8.0 + weekday as f32 * column;
    for (weekday, name) in (0..).zip(["Po", "Út", "St", "Čt", "Pá", "So", "Ne"]) {
        let place = area(left(weekday), top + 44.0, column, 20.0);
        view.text(place, name, (Font::Small, Align::Center), 0.5);
    }
    for day in 1..=month.days() {
        let cell = first + day - 1;
        let row = top + 68.0 + (cell / 7) as f32 * 32.0;
        if month == today.month && day == today.day {
            let place = area(left(cell % 7) + column / 2.0 - 15.0, row, 30.0, 30.0);
            let look = Look::Button {
                text: day.to_string(),
                font: Font::Strong,
                selected: true,
            };
            view.add(place, look, None);
        } else {
            let opacity = if cell % 7 > 4 { 0.6 } else { 0.95 };
            let place = area(left(cell % 7), row, column, 30.0);
            view.text(
                place,
                &day.to_string(),
                (Font::Normal, Align::Center),
                opacity,
            );
        }
    }
    view.buttons(&[("Oznámení", Action::Notifications)]);
}

fn music(view: &mut View, status: &Status) {
    let Some(track) = &status.track else {
        return view.message("Nic nehraje");
    };
    let top = view.card(124.0);
    let cover = area(EDGE + 12.0, top + 12.0, 100.0, 100.0);
    view.add(cover, Look::Cover, None);
    let left = EDGE + 126.0;
    let width = INNER - 138.0;
    let place = area(left, top + 12.0, width, 20.0);
    view.text(place, &track.title, (Font::Strong, Align::Left), 1.0);
    let place = area(left, top + 32.0, width, 18.0);
    view.text(place, &track.artist, (Font::Small, Align::Left), 0.7);

    // Live streams have no length.
    if track.length > 0 {
        let value = track.position as f32 / track.length as f32;
        view.add(
            area(left, top + 58.0, width, 4.0),
            Look::Progress(value),
            None,
        );
    }
    let play = if track.playing {
        "\u{E769}"
    } else {
        "\u{E768}"
    };
    let buttons = [
        ("\u{E892}", Command::Previous),
        (play, Command::PlayPause),
        ("\u{E893}", Command::Next),
    ];
    for (index, (symbol, command)) in buttons.into_iter().enumerate() {
        let place = area(
            left + width / 2.0 - 59.0 + index as f32 * 42.0,
            top + 76.0,
            34.0,
            34.0,
        );
        let look = Look::Button {
            text: symbol.into(),
            font: Font::Symbol,
            selected: command == Command::PlayPause,
        };
        view.add(place, look, Some(Action::Media(command)));
    }
    if track.length > 0 {
        let row = top + 64.0;
        let start = area(left, row, 50.0, 14.0);
        view.text(
            start,
            &minutes(track.position),
            (Font::Small, Align::Left),
            0.6,
        );
        let end = area(left + width - 50.0, row, 50.0, 14.0);
        view.text(
            end,
            &minutes(track.length),
            (Font::Small, Align::Right),
            0.6,
        );
    }
}

fn minutes(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn tray_icons(view: &mut View, icons: &[tray::Icon]) {
    const COLUMNS: usize = 6;
    const CELL: f32 = INNER / COLUMNS as f32;
    view.title("Na pozadí", "");
    let rows = icons.len().div_ceil(COLUMNS);
    let top = view.card(rows as f32 * CELL);
    for (index, icon) in icons.iter().enumerate() {
        let left = EDGE + (index % COLUMNS) as f32 * CELL;
        let row = top + (index / COLUMNS) as f32 * CELL;
        view.add(
            area(left + 4.0, row + 4.0, CELL - 8.0, CELL - 8.0),
            Look::TrayIcon(icon.key),
            Some(Action::Tray(icon.key)),
        );
    }
    let top = view.block(18.0);
    let place = area(EDGE + 4.0, top, INNER - 8.0, 18.0);
    view.add(place, Look::TrayHint, None);
}

const SETTINGS_WIDTH: f32 = 640.0;
const SIDEBAR: f32 = 170.0;

fn settings(settings: &Settings, page: Page) -> View {
    let mut view = View {
        width: SETTINGS_WIDTH,
        height: 420.0,
        items: Vec::new(),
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
    let close = Look::Button {
        text: "\u{E711}".into(),
        font: Font::Symbol,
        selected: false,
    };
    let place = area(SETTINGS_WIDTH - 44.0, 12.0, 32.0, 32.0);
    view.add(place, close, Some(Action::Close));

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
            let note = "Vytížení počítače";
            rows.switch("Procesor a paměť", note, Switch::ShowSystem, settings);
            let note = "Jen když něco hraje";
            rows.switch("Hudba", note, Switch::ShowMusic, settings);
        }
        Page::About => {
            rows.heading("O aplikaci");
            rows.note(concat!("ListaUI ", env!("CARGO_PKG_VERSION")));
            rows.note("Napsaná v Rustu. Nic neodesílá a systémové soubory nemění.");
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
