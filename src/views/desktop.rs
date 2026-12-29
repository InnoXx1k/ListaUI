//! Contents of the desktop widgets. What they show depends on their size.

use super::menu::{Choice, Row};
use super::{Action, EDGE, Look, View, lyrics, minutes};
use crate::calendar;
use crate::graphics::{Align, Area, Font, area};
use crate::lang::{fill, is_english, t};
use crate::media::Command;
use crate::model::Model;
use crate::planner::Planner;
use crate::settings::{DesktopWidget, Settings, Side};
use crate::weather::Report;

const SIDE: f32 = 200.0;
const SPACE: f32 = 12.0;
const SMALL: (Font, Align) = (Font::Small, Align::Center);

pub type Size = (f32, f32);

pub struct Sizes {
    pub smallest: Size,
    /// Before the user changes it.
    pub first: Size,
    pub largest: Size,
}

impl Sizes {
    pub fn of(widget: DesktopWidget) -> Self {
        let (smallest, first, largest) = match widget {
            DesktopWidget::Calendar => ((84.0, 84.0), (SIDE, SIDE), (360.0, 360.0)),
            DesktopWidget::Weather => ((84.0, 60.0), (SIDE, SIDE), (420.0, 360.0)),
            DesktopWidget::Music => ((200.0, 60.0), (2.0 * SIDE + SPACE, 132.0), (480.0, 400.0)),
            DesktopWidget::Clock => ((110.0, 60.0), (300.0, 140.0), (560.0, 260.0)),
            DesktopWidget::Notes => ((150.0, 84.0), (SIDE, SIDE), (420.0, 480.0)),
            DesktopWidget::Photos => ((84.0, 84.0), (260.0, SIDE), (720.0, 720.0)),
            DesktopWidget::Countdown => ((84.0, 84.0), (SIDE, 120.0), (360.0, 200.0)),
            DesktopWidget::Visualizer => ((120.0, 60.0), (300.0, 110.0), (720.0, 300.0)),
            DesktopWidget::Devices => ((150.0, 60.0), (SIDE + 40.0, 120.0), (360.0, 360.0)),
        };
        Self {
            smallest,
            first,
            largest,
        }
    }

    pub fn limit(&self, (width, height): Size) -> Size {
        (
            width.clamp(self.smallest.0, self.largest.0),
            height.clamp(self.smallest.1, self.largest.1),
        )
    }
}

/// Where the widget is before the user moves it, from the corner of the screen.
pub fn first_place(widget: DesktopWidget) -> (f32, f32) {
    const START: f32 = 24.0;
    match widget {
        DesktopWidget::Calendar => (START, START),
        DesktopWidget::Weather => (START + SIDE + SPACE, START),
        DesktopWidget::Music => (START, START + SIDE + SPACE),
        DesktopWidget::Clock => (START + 2.0 * (SIDE + SPACE), START),
        DesktopWidget::Photos => (START + 2.0 * (SIDE + SPACE), START + 152.0),
        DesktopWidget::Notes => (START + 2.0 * (SIDE + SPACE) + 312.0, START),
        DesktopWidget::Countdown => (START + 2.0 * (SIDE + SPACE) + 312.0, START + SIDE + SPACE),
        DesktopWidget::Visualizer => (START, START + SIDE + 156.0),
        DesktopWidget::Devices => (START + 312.0, START + SIDE + 156.0),
    }
}

/// Takes the widget away while the user arranges the desktop.
pub fn add_cross(view: &mut View, kind: DesktopWidget) {
    let place = area(view.width - 32.0, 6.0, 26.0, 26.0);
    let hide = Action::ToggleDesktop(kind);
    view.button(place, "\u{E711}", Font::SmallSymbol, true, hide);
}

pub fn name(widget: DesktopWidget) -> &'static str {
    match widget {
        DesktopWidget::Calendar => t("Kalendář"),
        DesktopWidget::Weather => t("Počasí"),
        DesktopWidget::Music => t("Hudba"),
        DesktopWidget::Clock => t("Hodiny"),
        DesktopWidget::Notes => t("Poznámky"),
        DesktopWidget::Photos => t("Fotorámeček"),
        DesktopWidget::Countdown => t("Odpočet"),
        DesktopWidget::Visualizer => t("Vizualizér hudby"),
        DesktopWidget::Devices => t("Baterie zařízení"),
    }
}

/// The menu after a right click.
pub fn menu(widget: DesktopWidget, side: Option<Side>, settings: &Settings) -> Vec<Row> {
    let own = match widget {
        DesktopWidget::Weather => vec![Choice::City],
        DesktopWidget::Clock => vec![Choice::Words(settings.clock_in_words)],
        DesktopWidget::Notes => vec![Choice::WriteNotes],
        DesktopWidget::Countdown => vec![Choice::ChooseDay],
        DesktopWidget::Photos => vec![Choice::NextPhoto, Choice::ChoosePhotos],
        _ => Vec::new(),
    };
    let rest = [
        Choice::WidgetLook(widget),
        Choice::FirstSize(widget),
        Choice::WidgetSettings,
        Choice::HideWidget(widget),
    ];
    let mut rows = vec![
        Row::Heading(t("Zarovnat na obrazovce").into()),
        Row::Sides(widget, side),
        Row::Line,
    ];
    rows.extend(own.into_iter().chain(rest).map(Row::Choice));
    rows
}

pub fn build(widget: DesktopWidget, (width, height): Size, model: &Model) -> View {
    let mut view = View {
        width,
        height,
        ..Default::default()
    };
    match widget {
        DesktopWidget::Calendar if width < 180.0 || height < 196.0 => day(&mut view),
        DesktopWidget::Calendar => month(&mut view, &model.planner),
        DesktopWidget::Weather => weather(&mut view, model),
        DesktopWidget::Music => music(&mut view, model),
        DesktopWidget::Clock => clock(&mut view, model),
        DesktopWidget::Notes => notes(&mut view, model),
        DesktopWidget::Photos => photo(&mut view, model),
        DesktopWidget::Countdown => countdown(&mut view, model),
        DesktopWidget::Visualizer => visualizer(&mut view, model),
        DesktopWidget::Devices => devices(&mut view, model),
    }
    view
}

fn clock(view: &mut View, model: &Model) {
    let (width, height) = (view.width, view.height);
    let middle = |font| (font, Align::Center);
    let date = calendar::today().text();
    // The date goes under the time when it fits.
    let (time_height, with_date) = if height >= 100.0 && width >= 180.0 {
        (height - 34.0, true)
    } else {
        (height, false)
    };
    let place = area(EDGE, 4.0, width - 2.0 * EDGE, time_height - 4.0);
    if model.settings.clock_in_words {
        let text = time_in_words(calendar::minute_of_day());
        let font = if width >= 220.0 && height >= 84.0 {
            Font::Words
        } else {
            Font::Title
        };
        view.text(place, &text, middle(font), 1.0);
    } else {
        let large = width >= 260.0 && time_height >= 96.0;
        let font = if large { Font::Clock } else { Font::Huge };
        // AM and PM have no room next to such large numbers.
        let time = model.status.time.split_whitespace().next();
        view.text(place, time.unwrap_or_default(), middle(font), 1.0);
    }
    if with_date {
        let place = line(view, height - 36.0, 20.0);
        view.text(place, &date, middle(Font::Normal), 0.7);
    }
}

/// "tři čtvrtě na devět", "za pět minut půl deváté"
pub fn time_in_words(minute_of_day: u16) -> String {
    let hour = usize::from(minute_of_day / 60 % 12);
    let minute = usize::from(minute_of_day % 60);
    if is_english() {
        const HOURS: [&str; 12] = [
            "twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
            "ten", "eleven",
        ];
        const STEPS: [&str; 12] = [
            "",
            "five past ",
            "ten past ",
            "quarter past ",
            "twenty past ",
            "twenty-five past ",
            "half past ",
            "twenty-five to ",
            "twenty to ",
            "quarter to ",
            "ten to ",
            "five to ",
        ];
        let step = (minute + 2) / 5;
        let hour = if step > 6 { hour + 1 } else { hour };
        return match step % 12 {
            0 => format!("{} o'clock", HOURS[hour % 12]),
            step => format!("{}{}", STEPS[step], HOURS[hour % 12]),
        };
    }
    /// "je ... hodin"
    const WHOLE: [&str; 12] = [
        "dvanáct hodin",
        "jedna hodina",
        "dvě hodiny",
        "tři hodiny",
        "čtyři hodiny",
        "pět hodin",
        "šest hodin",
        "sedm hodin",
        "osm hodin",
        "devět hodin",
        "deset hodin",
        "jedenáct hodin",
    ];
    /// "čtvrt na ..."
    const TO: [&str; 12] = [
        "dvanáct",
        "jednu",
        "dvě",
        "tři",
        "čtyři",
        "pět",
        "šest",
        "sedm",
        "osm",
        "devět",
        "deset",
        "jedenáct",
    ];
    /// "půl ..."
    const HALF: [&str; 12] = [
        "dvanácté",
        "jedné",
        "druhé",
        "třetí",
        "čtvrté",
        "páté",
        "šesté",
        "sedmé",
        "osmé",
        "deváté",
        "desáté",
        "jedenácté",
    ];
    let step = (minute + 2) / 5;
    let next = (hour + 1) % 12;
    let quarter = |quarter: usize| match quarter {
        0 => WHOLE[hour].to_string(),
        1 => format!("čtvrt na {}", TO[next]),
        2 => format!("půl {}", HALF[next]),
        3 => format!("tři čtvrtě na {}", TO[next]),
        _ => WHOLE[next].to_string(),
    };
    match (step / 3, step % 3) {
        (whole, 0) => quarter(whole),
        (whole, 1) => format!("{} a pět minut", quarter(whole)),
        (whole, _) => format!("za pět minut {}", quarter(whole + 1)),
    }
}

fn notes(view: &mut View, model: &Model) {
    const ROW: f32 = 24.0;
    let open = Some(Action::OpenWidget(DesktopWidget::Notes));
    let place = line(view, 10.0, 20.0);
    view.text(place, t("Poznámky"), (Font::Strong, Align::Left), 1.0);
    let add = area(view.width - 38.0, 8.0, 26.0, 26.0);
    let look = Look::Button {
        text: "\u{E710}".into(),
        font: Font::SmallSymbol,
        selected: false,
    };
    view.add(add, look, open);
    let rows = ((view.height - 46.0) / ROW) as usize;
    let notes = &model.planner.notes;
    if notes.is_empty() {
        let place = line(view, 38.0, ROW);
        let hint = t("Plusem něco napíšeš");
        return view.text(place, hint, (Font::Normal, Align::Left), 0.55);
    }
    for (index, note) in notes.iter().take(rows).enumerate() {
        let place = line(view, 38.0 + index as f32 * ROW, ROW);
        view.text(place, note, (Font::Normal, Align::Left), 0.9);
    }
}

fn photo(view: &mut View, model: &Model) {
    let all = area(6.0, 6.0, view.width - 12.0, view.height - 12.0);
    match &model.photo {
        Some(path) => view.add(all, Look::Photo(path.clone()), None),
        None => {
            let place = area(
                EDGE,
                view.height / 2.0 - 34.0,
                view.width - 2.0 * EDGE,
                30.0,
            );
            view.text(place, "\u{E91B}", (Font::BigSymbol, Align::Center), 0.6);
            let place = area(
                view.width / 2.0 - 60.0,
                view.height / 2.0 + 4.0,
                120.0,
                32.0,
            );
            let choose = Action::ChoosePhotos;
            let text = t("Vybrat složku");
            view.button(place, text, Font::Normal, false, choose);
        }
    }
}

fn countdown(view: &mut View, model: &Model) {
    let chosen = model.settings.countdown.as_ref();
    let date = chosen.map_or_else(calendar::next_new_year, |countdown| countdown.date);
    let name = match chosen {
        Some(countdown) => countdown.name.as_str(),
        None => t("Nový rok"),
    };
    let days = calendar::today().days_to(date);
    let middle = |font| (font, Align::Center);
    let top = view.height / 2.0 - 36.0;
    let number = days.abs().to_string();
    view.text(line(view, top, 44.0), &number, middle(Font::Huge), 1.0);
    let unit = match days {
        0 => t("je to dnes"),
        1 => t("den do"),
        2..=4 => t("dny do"),
        5.. => t("dní do"),
        _ => t("dní od"),
    };
    view.text(line(view, top + 40.0, 18.0), unit, SMALL, 0.65);
    let place = line(view, top + 56.0, 20.0);
    view.text(place, name, middle(Font::Strong), 0.95);
}

fn visualizer(view: &mut View, model: &Model) {
    let place = area(
        EDGE,
        EDGE,
        view.width - 2.0 * EDGE,
        view.height - 2.0 * EDGE,
    );
    // Flat until something plays.
    let mut bars = model.spectrum.clone();
    bars.resize(crate::spectrum::BANDS, 0.0);
    let look = model.settings.widget_look(DesktopWidget::Visualizer);
    view.add(place, Look::Bars(bars, look.bars), None);
}

fn devices(view: &mut View, model: &Model) {
    const ROW: f32 = 34.0;
    let devices = model.quick.devices.iter();
    let known = devices.filter_map(|device| Some((device, device.battery?)));
    let known: Vec<_> = known.filter(|(device, _)| device.connected).collect();
    if known.is_empty() {
        let place = area(EDGE, 0.0, view.width - 2.0 * EDGE, view.height);
        let text = t("Žádné zařízení neposílá stav baterie");
        let style = (Font::Small, Align::Center);
        return view.text(place, text, style, 0.65);
    }
    let rows = ((view.height - 16.0) / ROW) as usize;
    for (index, (device, percent)) in known.iter().take(rows.max(1)).enumerate() {
        let top = 10.0 + index as f32 * ROW;
        let place = line(view, top, 18.0);
        view.text(place, &device.name, (Font::Normal, Align::Left), 1.0);
        let text = format!("{percent} %");
        view.text(place, &text, (Font::Small, Align::Right), 0.8);
        let share = f32::from(*percent) / 100.0;
        view.add(line(view, top + 21.0, 4.0), Look::Progress(share), None);
    }
}

/// The whole width without the edges.
fn line(view: &View, top: f32, height: f32) -> Area {
    area(EDGE, top, view.width - 2.0 * EDGE, height)
}

fn day(view: &mut View) {
    let today = calendar::today();
    let top = view.height / 2.0 - 36.0;
    let mut row = |top, height, text: &str, style, opacity| {
        view.text(line(view, top, height), text, style, opacity);
    };
    row(top, 18.0, today.weekday(), SMALL, 0.7);
    let number = today.day.to_string();
    let style = (Font::Huge, Align::Center);
    row(top + 16.0, 40.0, &number, style, 1.0);
    let month = today.month.name();
    let without_year = month.split(' ').next().unwrap_or(&month);
    row(top + 54.0, 18.0, without_year, SMALL, 0.7);
}

fn month(view: &mut View, planner: &Planner) {
    const ROW: f32 = 24.0;
    let today = calendar::today();
    let month = today.month;
    let place = area(EDGE + 4.0, 10.0, view.width - 32.0, 20.0);
    view.text(place, &month.name(), (Font::Strong, Align::Left), 1.0);
    let column = (view.width - 2.0 * EDGE) / 7.0;
    let cell = |index: i32, top| {
        let left = EDGE + (index % 7) as f32 * column + column / 2.0 - 12.0;
        area(left, top + (index / 7) as f32 * 23.0, 24.0, 22.0)
    };
    let days = if is_english() {
        ["M", "T", "W", "T", "F", "S", "S"]
    } else {
        ["P", "Ú", "S", "Č", "P", "S", "N"]
    };
    for (index, name) in (0..).zip(days) {
        view.text(cell(index, 32.0), name, SMALL, 0.5);
    }
    let first = month.first_weekday();
    for day in 1..=month.days() {
        let index = first + day - 1;
        let place = cell(index, 53.0);
        let text = day.to_string();
        if day == today.day {
            let look = Look::Button {
                text,
                font: Font::Small,
                selected: true,
            };
            view.add(place, look, None);
        } else {
            let opacity = if index % 7 > 4 { 0.6 } else { 0.95 };
            view.text(place, &text, SMALL, opacity);
        }
    }

    // Below the month there is space for what comes next.
    let rows = ((view.height - SIDE - 8.0) / ROW).max(0.0) as usize;
    let coming = planner.events.iter().filter(|event| event.date >= today);
    let mut texts: Vec<String> = coming
        .take(rows)
        .map(|event| format!("{}  {}", event.date.text(), event.text))
        .collect();
    if texts.is_empty() && rows > 0 {
        texts.push(t("Nic v plánu").into());
    }
    for (index, text) in texts.iter().enumerate() {
        let place = line(view, SIDE + index as f32 * ROW, ROW);
        view.text(place, text, (Font::Small, Align::Left), 0.8);
    }
}

fn weather(view: &mut View, model: &Model) {
    let (Some(city), Some(report)) = (&model.settings.city, &model.weather.report) else {
        let all = line(view, 0.0, view.height);
        if view.width < 180.0 || view.height < 80.0 {
            return view.text(all, "–°", (Font::Huge, Align::Center), 0.7);
        }
        let text = t("Město pro počasí vybereš pravým kliknutím");
        let place = area(all.left, 14.0, all.right - all.left, view.height - 28.0);
        return view.text(place, text, (Font::Body, Align::Left), 0.7);
    };
    let temperature = format!("{}°", report.temperature);
    let sky = || Look::Sky(report.sky, report.is_day);
    let middle = view.width / 2.0;
    if view.height < 100.0 {
        let top = view.height / 2.0 - 23.0;
        if view.width < 150.0 {
            let style = (Font::Huge, Align::Center);
            return view.text(line(view, top, 46.0), &temperature, style, 1.0);
        }
        view.add(area(middle - 58.0, top, 46.0, 46.0), sky(), None);
        let place = area(middle, top, 80.0, 46.0);
        return view.text(place, &temperature, (Font::Huge, Align::Left), 1.0);
    }
    if view.width < 150.0 {
        let top = view.height.min(140.0) / 2.0 - 46.0;
        view.add(area(middle - 22.0, top, 44.0, 44.0), sky(), None);
        let style = (Font::Huge, Align::Center);
        view.text(line(view, top + 46.0, 46.0), &temperature, style, 1.0);
        return days(view, report, 146.0);
    }

    let left = |font| (font, Align::Left);
    view.text(line(view, 10.0, 20.0), &city.name, left(Font::Strong), 1.0);
    let place = line(view, 32.0, 46.0);
    view.text(place, &temperature, left(Font::Huge), 1.0);
    let place = area(EDGE + 84.0, 31.0, 46.0, 46.0);
    view.add(place, sky(), None);
    let name = report.sky.name();
    view.text(line(view, 78.0, 20.0), name, left(Font::Normal), 1.0);
    if view.width >= 300.0 {
        let facts = [
            fill(t("Pocitově {}°"), &[&report.feels_like]),
            fill(t("Vítr {} km/h"), &[&report.wind]),
            fill(t("Vlhkost {} %"), &[&report.humidity]),
        ];
        for (index, fact) in facts.iter().enumerate() {
            let place = line(view, 30.0 + index as f32 * 20.0, 18.0);
            view.text(place, fact, (Font::Small, Align::Right), 0.8);
        }
    }
    if let Some(today) = report.days.first()
        && view.height >= 120.0
    {
        let range = fill(t("Nejvíc {}°, nejmíň {}°"), &[&today.high, &today.low]);
        view.text(line(view, 97.0, 18.0), &range, left(Font::Small), 0.7);
    }
    if view.height >= 190.0 {
        hours(view, report, 122.0);
    }
    days(view, report, 196.0);
}

fn hours(view: &mut View, report: &Report, top: f32) {
    let space = view.width - 2.0 * EDGE;
    let count = ((space / 42.0) as usize).min(report.hours.len());
    let width = space / count as f32;
    for (index, hour) in report.hours.iter().take(count).enumerate() {
        let left = EDGE + index as f32 * width;
        view.text(area(left, top, width, 16.0), &hour.time, SMALL, 0.6);
        let place = area(left + width / 2.0 - 11.0, top + 19.0, 22.0, 22.0);
        view.add(place, Look::Sky(hour.sky, hour.is_day), None);
        let text = format!("{}°", hour.temperature);
        let place = area(left, top + 44.0, width, 18.0);
        view.text(place, &text, (Font::Strong, Align::Center), 1.0);
    }
}

/// The next days, as many as fit under `top`.
fn days(view: &mut View, report: &Report, top: f32) {
    const ROW: f32 = 25.0;
    let count = ((view.height - top - 8.0) / ROW).max(0.0) as usize;
    let narrow = view.width < 150.0;
    for (index, day) in report.days.iter().skip(1).take(count).enumerate() {
        let place = line(view, top + index as f32 * ROW, ROW);
        let name = day.date.weekday();
        let name: String = name.chars().take(if narrow { 2 } else { 20 }).collect();
        view.text(place, &name, (Font::Small, Align::Left), 0.8);
        let text = if narrow {
            format!("{}°", day.high)
        } else {
            let icon = area(view.width - EDGE - 86.0, place.top + 2.0, 20.0, 20.0);
            view.add(icon, Look::Sky(day.sky, true), None);
            format!("{}° / {}°", day.high, day.low)
        };
        view.text(place, &text, (Font::Small, Align::Right), 0.9);
    }
}

fn music(view: &mut View, model: &Model) {
    let (width, height) = (view.width, view.height);
    let Some(track) = &model.status.track else {
        let place = area(0.0, 0.0, width, height);
        return view.text(place, t("Nic nehraje"), (Font::Normal, Align::Center), 0.7);
    };
    let play = if track.playing {
        "\u{E769}"
    } else {
        "\u{E768}"
    };
    let play = (play, Command::PlayPause);
    let all = [
        ("\u{E892}", Command::Previous),
        play,
        ("\u{E893}", Command::Next),
    ];
    let mut names = |place: Area, align| {
        let width = place.right - place.left;
        let title = area(place.left, place.top, width, 22.0);
        view.text(title, &track.title, (Font::Strong, align), 1.0);
        let artist = area(place.left, place.top + 21.0, width, 18.0);
        view.text(artist, &track.artist, (Font::Normal, align), 0.7);
    };

    // One row: the picture, what plays and the buttons.
    if height < 126.0 {
        let cover = height - 20.0;
        let buttons = if width < 320.0 { &all[1..2] } else { &all[..] };
        let end = width - EDGE - buttons.len() as f32 * 40.0;
        let left = 10.0 + cover + 10.0;
        let place = area(left, height / 2.0 - 20.0, end - left, 40.0);
        names(place, Align::Left);
        view.add(area(10.0, 10.0, cover, cover), Look::Cover, None);
        return controls(view, buttons, end + 6.0, height / 2.0 - 17.0);
    }

    // The rest is measured from the bottom, the picture takes what is left.
    let line_top = height - 50.0;
    let words = model.lyrics.as_deref().filter(|_| height >= 240.0);
    if height < 240.0 || words.is_some() {
        let most = if words.is_some() { 60.0 } else { width / 3.0 };
        let cover = (line_top - 22.0).min(most);
        let left = EDGE + cover + 14.0;
        let top = EDGE + cover / 2.0 - 20.0;
        names(area(left, top, width - left - EDGE, 40.0), Align::Left);
        view.add(area(EDGE, EDGE, cover, cover), Look::Cover, None);
        if let Some(words) = words {
            let top = EDGE + cover + 10.0;
            let place = area(EDGE, top, width - 2.0 * EDGE, line_top - 8.0 - top);
            lyrics(view, words, track.position, place);
        }
    } else {
        let cover = (line_top - 70.0).min(width - 2.0 * EDGE);
        let top = (line_top - 54.0 - cover) / 2.0 + 4.0;
        let place = area(EDGE, top + cover + 6.0, width - 2.0 * EDGE, 40.0);
        names(place, Align::Center);
        let place = area((width - cover) / 2.0, top, cover, cover);
        view.add(place, Look::Cover, None);
    }
    if track.length > 0 {
        let value = track.position as f32 / track.length as f32;
        view.add(line(view, line_top, 4.0), Look::Progress(value), None);
        let row = line(view, line_top + 8.0, 16.0);
        let position = minutes(track.position);
        view.text(row, &position, (Font::Small, Align::Left), 0.6);
        let length = minutes(track.length);
        view.text(row, &length, (Font::Small, Align::Right), 0.6);
    }
    controls(view, &all, width / 2.0 - 57.0, height - 40.0);
}

fn controls(view: &mut View, buttons: &[(&str, Command)], left: f32, top: f32) {
    for (index, &(symbol, command)) in buttons.iter().enumerate() {
        let place = area(left + index as f32 * 40.0, top, 34.0, 34.0);
        let selected = command == Command::PlayPause;
        let action = Action::Media(command);
        view.button(place, symbol, Font::Symbol, selected, action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_the_time() {
        let at = |hours: u16, minutes: u16| time_in_words(hours * 60 + minutes);
        assert_eq!(at(8, 30), "půl deváté");
        assert_eq!(at(20, 45), "tři čtvrtě na devět");
        assert_eq!(at(8, 25), "za pět minut půl deváté");
        assert_eq!(at(0, 0), "dvanáct hodin");
        assert_eq!(at(12, 58), "jedna hodina");
        assert_eq!(at(11, 51), "tři čtvrtě na dvanáct a pět minut");
    }

    #[test]
    fn sizes_stay_in_limits() {
        for widget in DesktopWidget::ALL {
            let sizes = Sizes::of(widget);
            assert_eq!(sizes.limit(sizes.first), sizes.first);
            assert_eq!(sizes.limit((0.0, 9999.0)).0, sizes.smallest.0);
            assert_eq!(sizes.limit((0.0, 9999.0)).1, sizes.largest.1);
        }
    }
}
