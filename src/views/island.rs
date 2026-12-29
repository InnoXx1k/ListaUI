//! What the dynamic island shows: small in the bar, large after a click and as
//! a circle next to the first one.

use super::home::ago;
use super::{Action, Look, PERCENT, View, duration, players, players_height};
use crate::bar::battery_symbol;
use crate::calendar;
use crate::graphics::{Align, Area, Font, area};
use crate::island::Shown;
use crate::lang::{fill, t};
use crate::media::Command;
use crate::model::Model;
use crate::planner::Event;
use crate::settings::Bars;
use crate::system::Leave;

/// Height of the small one, the same as of the islands on the bar.
pub const SMALL: f32 = 42.0;
const EDGE: f32 = 16.0;

fn empty(width: f32, height: f32) -> View {
    View {
        width,
        height,
        ..Default::default()
    }
}

/// Only a picture, for a bar on the side and for the second thing.
pub fn round(shown: &Shown, model: &Model) -> View {
    let mut view = empty(SMALL, SMALL);
    let all = area(0.0, 0.0, SMALL, SMALL);
    match shown {
        Shown::Music => view.add(area(8.0, 8.0, 26.0, 26.0), cover(model), None),
        _ => {
            if let Some(value) = share(shown, model) {
                ring(&mut view, area(5.0, 5.0, 32.0, 32.0), value);
            }
            let style = (Font::SmallSymbol, Align::Center);
            view.text(all, &symbol(shown, model), style, 1.0);
        }
    }
    view
}

/// Picture of the first song.
fn cover(model: &Model) -> Look {
    let track = model.status.track();
    Look::Cover(track.and_then(|track| track.cover.clone()))
}

fn ring(view: &mut View, place: Area, value: f32) {
    let text = String::new();
    view.add(place, Look::Ring { value, text }, None);
}

fn symbol(shown: &Shown, model: &Model) -> String {
    match shown {
        Shown::Idle => "\u{E787}",
        Shown::Music => "\u{E8D6}",
        Shown::Timer | Shown::TimeUp => "\u{E916}",
        Shown::Leaving => "\u{E7E8}",
        Shown::Download(_) => "\u{E896}",
        Shown::Corner(_) | Shown::Catch => "\u{E73F}",
        Shown::News(_) => "\u{EA8F}",
        Shown::Level { symbol, .. } | Shown::Said { symbol, .. } => symbol,
        Shown::Done(_) => "\u{E73E}",
        Shown::Charger => {
            let battery = model.status.battery;
            return battery_symbol(battery.map_or(0, |battery| battery.percent));
        }
    }
    .into()
}

/// How much is left of what is counted down, or how much is done.
fn share(shown: &Shown, model: &Model) -> Option<f32> {
    let left = |timer: &crate::planner::Timer| timer.left as f32 / timer.total.as_secs_f32();
    match shown {
        Shown::Timer => model.timer.as_ref().map(left),
        Shown::Leaving => model.planned.as_ref().map(|planned| left(&planned.timer)),
        Shown::Download(download) => Some(download.value),
        _ => None,
    }
}

fn time_left(shown: &Shown, model: &Model) -> String {
    let timer = match shown {
        Shown::Leaving => model.planned.as_ref().map(|planned| &planned.timer),
        _ => model.timer.as_ref(),
    };
    duration(timer.map_or(0, |timer| timer.left as u32))
}

/// The nearest event of today or tomorrow.
fn next_event(model: &Model) -> Option<&Event> {
    let now = (calendar::today(), Some(calendar::minute_of_day()));
    let tomorrow = now.0.next();
    let mut events = model.planner.events.iter();
    events.find(|event| (event.date, event.time) >= now && event.date <= tomorrow)
}

fn when(event: &Event) -> String {
    event.time.map_or(String::new(), |time| {
        format!("{}:{:02}", time / 60, time % 60)
    })
}

/// How the bars next to the song dance, `beat` grows with the time.
pub fn dance(model: &Model, beat: u32) -> Vec<f32> {
    let plays = model.status.track().is_some_and(|one| one.playing);
    let beat = beat as f32;
    [(1.7, 0.0), (2.3, 1.0), (1.3, 2.0), (2.0, 4.0)]
        .map(|(speed, start)| match plays {
            true => 0.55 + 0.45 * (beat * speed * 0.35 + start).sin(),
            false => 0.2,
        })
        .into()
}

pub fn small(shown: &Shown, model: &Model, beat: u32) -> View {
    let normal = (Font::Normal, Align::Left);
    let strong = (Font::Strong, Align::Left);
    let icon = |view: &mut View| {
        let place = area(8.0, 0.0, 28.0, view.height);
        let style = (Font::Symbol, Align::Center);
        view.text(place, &symbol(shown, model), style, 1.0);
    };
    // A symbol, a text and something at the end.
    let line = |width: f32, text: &str, end: &str| {
        let mut view = empty(width, SMALL);
        icon(&mut view);
        let end_width = if end.is_empty() { 0.0 } else { 44.0 };
        let place = area(42.0, 0.0, width - 56.0 - end_width, SMALL);
        view.text(place, text, normal, 1.0);
        let place = area(width - 14.0 - end_width, 0.0, end_width, SMALL);
        view.text(place, end, (Font::Strong, Align::Right), 1.0);
        view
    };
    match shown {
        Shown::Idle => match next_event(model) {
            Some(event) => line(150.0, &format!("{} {}", event.text, when(event)), ""),
            None => round(shown, model),
        },
        Shown::Music => {
            let mut view = empty(206.0, SMALL);
            view.add(area(8.0, 7.0, 28.0, 28.0), cover(model), None);
            let title = model.status.track().map_or("", |track| &track.title);
            view.text(area(46.0, 0.0, 122.0, SMALL), title, normal, 1.0);
            let bars = Look::Bars(dance(model, beat), Bars::Mirror);
            view.add(area(172.0, 12.0, 20.0, 18.0), bars, None);
            view
        }
        Shown::Timer | Shown::Leaving | Shown::Download(_) => {
            let mut view = round(shown, model);
            view.width = 118.0;
            let text = match shown {
                Shown::Download(download) => percent(download.value),
                _ => time_left(shown, model),
            };
            view.text(area(46.0, 0.0, 62.0, SMALL), &text, strong, 1.0);
            view
        }
        Shown::Corner(window) => {
            let mut view = empty(170.0, SMALL);
            let place = area(10.0, 9.0, 24.0, 24.0);
            view.icon(place, &window.path, &window.title);
            view.text(area(44.0, 0.0, 114.0, SMALL), &window.title, normal, 1.0);
            view
        }
        Shown::Catch => line(230.0, t("Pusť okno, půjde do rohu"), ""),
        Shown::News(one) => {
            let mut view = empty(330.0, 62.0);
            view.icon(area(16.0, 19.0, 24.0, 24.0), &one.path, &one.app);
            view.text(area(52.0, 11.0, 210.0, 20.0), &one.title, strong, 1.0);
            let text = one.text.split_whitespace().collect::<Vec<_>>().join(" ");
            view.text(area(52.0, 31.0, 262.0, 18.0), &text, normal, 0.75);
            let place = area(264.0, 11.0, 50.0, 20.0);
            let time = ago(one.time);
            view.text(place, &time, (Font::Small, Align::Right), 0.6);
            view
        }
        Shown::Level { symbol, value } => {
            let mut view = empty(270.0, SMALL);
            let look = Look::Slider {
                symbol,
                value: *value,
                range: Some(PERCENT),
            };
            // Brightness only shows itself, the volume can be moved.
            let action = symbol_of_volume(symbol).then_some(Action::Volume);
            view.add(area(8.0, 8.0, 254.0, 26.0), look, action);
            view
        }
        Shown::Said { text, .. } => line(270.0, text, ""),
        Shown::Done(name) => line(230.0, &fill(t("{}: hotovo"), &[name]), ""),
        Shown::Charger => {
            let battery = model.status.battery;
            let text = format!("{} %", battery.map_or(0, |battery| battery.percent));
            line(190.0, t("Nabíjí se"), &text)
        }
        Shown::TimeUp => {
            let mut view = empty(300.0, 62.0);
            icon(&mut view);
            view.text(area(48.0, 0.0, 140.0, 62.0), t("Čas vypršel"), strong, 1.0);
            let place = area(198.0, 13.0, 88.0, 36.0);
            view.button(place, t("Hotovo"), Font::Strong, true, Action::Close);
            view
        }
    }
}

fn symbol_of_volume(symbol: &str) -> bool {
    matches!(symbol, "\u{E767}" | "\u{E74F}")
}

fn percent(value: f32) -> String {
    format!("{} %", (value * 100.0) as u32)
}

/// None for what has nothing more to say.
pub fn large(shown: &Shown, model: &Model, beat: u32) -> Option<View> {
    const WIDTH: f32 = 340.0;
    const INNER: f32 = WIDTH - 2.0 * EDGE;
    let strong = (Font::Strong, Align::Left);
    let normal = (Font::Normal, Align::Left);
    let head = |height: f32, icon: Option<(&str, &str)>, title: &str, note: &str| {
        let mut view = empty(WIDTH, height);
        let place = area(EDGE, EDGE + 4.0, 32.0, 32.0);
        match icon {
            Some((path, name)) => view.icon(place, path, name),
            None => {
                let style = (Font::Symbol, Align::Center);
                view.text(place, &symbol(shown, model), style, 1.0);
            }
        }
        let line = |top, height| area(EDGE + 46.0, top, INNER - 46.0, height);
        view.text(line(EDGE, 22.0), title, strong, 1.0);
        view.text(
            line(EDGE + 21.0, 18.0),
            note,
            (Font::Small, Align::Left),
            0.7,
        );
        view
    };
    // The first one is what the user most likely wants.
    let buttons = |view: &mut View, buttons: &[(&str, Action)], first: bool| {
        let count = buttons.len() as f32;
        let width = (INNER - 8.0 * (count - 1.0)) / count;
        let top = view.height - EDGE - 36.0;
        for (index, (text, action)) in buttons.iter().enumerate() {
            let left = EDGE + index as f32 * (width + 8.0);
            let place = area(left, top, width, 36.0);
            let font = Font::Normal;
            view.button(place, text, font, first && index == 0, action.clone());
        }
    };
    Some(match shown {
        Shown::Idle => {
            let event = next_event(model);
            let (title, note) = match event {
                Some(event) => {
                    let today = event.date == calendar::today();
                    let day = if today { t("Dnes") } else { t("Zítra") };
                    (event.text.as_str(), format!("{day} {}", when(event)))
                }
                None => (t("Nic v plánu"), t("Ani dnes, ani zítra").into()),
            };
            let mut view = head(152.0, None, title, note.trim());
            let place = area(EDGE, 68.0, INNER, 20.0);
            view.text(place, t("Spustit časovač"), (Font::Small, Align::Left), 0.7);
            let names = [5, 10, 25].map(|time| (format!("{time} min"), Action::Timer(time)));
            let names = names
                .each_ref()
                .map(|(name, action)| (name.as_str(), action.clone()));
            buttons(&mut view, &names, false);
            view
        }
        Shown::Music => {
            let track = model.status.track()?;
            if model.status.tracks.len() > 1 {
                let height = players_height(&model.status);
                let mut view = empty(360.0, height + 2.0 * EDGE - 8.0);
                players(&mut view, model, (EDGE, EDGE - 4.0), 360.0 - 2.0 * EDGE);
                return Some(view);
            }
            let mut view = empty(360.0, 176.0);
            view.add(
                area(EDGE, EDGE, 68.0, 68.0),
                Look::Cover(track.cover.clone()),
                None,
            );
            let place = area(98.0, 24.0, 206.0, 24.0);
            view.text(place, &track.title, strong, 1.0);
            view.text(area(98.0, 48.0, 206.0, 20.0), &track.artist, normal, 0.7);
            let bars = Look::Bars(dance(model, beat), Bars::Mirror);
            view.add(area(322.0, 40.0, 22.0, 20.0), bars, None);
            // Live streams have no length.
            if track.length > 0 {
                let value = track.position as f32 / track.length as f32;
                view.add(area(EDGE, 96.0, 328.0, 4.0), Look::Progress(value), None);
                let ends = [(track.position, Align::Left), (track.length, Align::Right)];
                for (time, align) in ends {
                    let place = area(EDGE, 104.0, 328.0, 16.0);
                    view.text(place, &duration(time), (Font::Small, align), 0.6);
                }
            }
            let play = if track.playing {
                "\u{E769}"
            } else {
                "\u{E768}"
            };
            let commands = [
                ("\u{E892}", Command::Previous),
                (play, Command::PlayPause),
                ("\u{E893}", Command::Next),
            ];
            for (index, (symbol, command)) in commands.into_iter().enumerate() {
                let place = area(108.0 + index as f32 * 52.0, 118.0, 40.0, 40.0);
                let main = command == Command::PlayPause;
                let action = Action::Media(track.player.clone(), command);
                view.button(place, symbol, Font::Symbol, main, action);
            }
            view
        }
        Shown::Timer => {
            let timer = model.timer.as_ref()?;
            let (title, change) = if timer.is_paused() {
                (t("Pozastaveno"), t("Pokračovat"))
            } else {
                (t("Časovač"), t("Pozastavit"))
            };
            let mut view = count(title, shown, model, INNER);
            let choices = [
                (change, Action::PauseTimer),
                (t("+1 min"), Action::AddMinute),
                (t("Zrušit"), Action::StopTimer),
            ];
            buttons(&mut view, &choices, true);
            view
        }
        Shown::Leaving => {
            let title = match model.planned.as_ref()?.how {
                Leave::ShutDown => t("Počítač se vypne"),
                Leave::Restart => t("Počítač se restartuje"),
                Leave::SignOut => t("Odhlášení"),
                Leave::Sleep | Leave::Lock => t("Počítač se uspí"),
            };
            let mut view = count(title, shown, model, INNER);
            let choices = [
                (t("Zrušit"), Action::CancelLeaving),
                (t("Hned"), Action::LeaveNow),
            ];
            buttons(&mut view, &choices, true);
            view
        }
        Shown::Download(download) => {
            let window = &download.window;
            let icon = Some((window.path.as_str(), download.name.as_str()));
            let mut view = head(152.0, icon, &download.name, &window.title);
            let line = area(EDGE, 74.0, INNER - 56.0, 8.0);
            view.add(line, Look::Progress(download.value), None);
            let place = area(EDGE + INNER - 50.0, 66.0, 50.0, 24.0);
            let text = percent(download.value);
            view.text(place, &text, (Font::Strong, Align::Right), 1.0);
            let show = Action::ShowWindow(window.hwnd);
            buttons(&mut view, &[(t("Ukázat okno"), show)], false);
            view
        }
        Shown::Corner(window) => {
            let icon = Some((window.path.as_str(), window.title.as_str()));
            let mut view = head(120.0, icon, &window.title, t("Zmenšené v rohu"));
            let choices = [
                (t("Vrátit"), Action::LeaveCorner),
                (t("Zavřít okno"), Action::CloseWindow(window.hwnd)),
            ];
            buttons(&mut view, &choices, true);
            view
        }
        Shown::News(one) => {
            let from = format!("{} · {}", one.app, ago(one.time));
            let icon = Some((one.path.as_str(), one.app.as_str()));
            let mut view = head(190.0, icon, &one.title, &from);
            let place = area(EDGE, 66.0, INNER, 66.0);
            view.text(place, &one.text, (Font::Body, Align::Left), 0.9);
            let choices = [
                (t("Otevřít"), Action::OpenNotification(one.id)),
                (t("Zavřít"), Action::HideBanner(one.id)),
            ];
            buttons(&mut view, &choices, true);
            view
        }
        _ => return None,
    })
}

/// Large time and a ring that gets shorter.
fn count(title: &str, shown: &Shown, model: &Model, inner: f32) -> View {
    let mut view = empty(inner + 2.0 * EDGE, 156.0);
    let place = area(EDGE, 12.0, 220.0, 18.0);
    view.text(place, title, (Font::Small, Align::Left), 0.7);
    let place = area(EDGE, 32.0, 220.0, 56.0);
    let left = time_left(shown, model);
    view.text(place, &left, (Font::Huge, Align::Left), 1.0);
    if let Some(value) = share(shown, model) {
        ring(
            &mut view,
            area(EDGE + inner - 64.0, 20.0, 60.0, 60.0),
            value,
        );
    }
    view
}
