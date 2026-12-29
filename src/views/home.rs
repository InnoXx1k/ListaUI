//! Opens above the clock: date, timer, calendar, to-dos and notifications.

use super::{Action, Details, EDGE, INNER, Look, State, Tab, View, minutes, notifications};
use crate::calendar::{self, Date, Month};
use crate::clipboard::now;
use crate::graphics::{Align, Area, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

pub fn home(view: &mut View, model: &Model, state: &State) {
    let Details::Home {
        tab,
        month,
        day,
        minutes,
        ..
    } = state.details
    else {
        unreachable!("the home panel has its own details");
    };
    let top = view.block(52.0);
    let greeting = match calendar::minute_of_day() / 60 {
        5..9 => t("Dobré ráno"),
        9..12 => t("Dobré dopoledne"),
        12..18 => t("Dobré odpoledne"),
        _ => t("Dobrý večer"),
    };
    let place = area(EDGE + 4.0, top + 2.0, 220.0, 28.0);
    view.text(place, greeting, (Font::Title, Align::Left), 1.0);
    let place = area(EDGE + 4.0, top + 30.0, 220.0, 20.0);
    let date = calendar::today().text();
    view.text(place, &date, (Font::Normal, Align::Left), 0.7);
    let place = area(EDGE + 150.0, top, INNER - 154.0, 52.0);
    let time = &model.status.time;
    view.text(place, time, (Font::Huge, Align::Right), 1.0);

    timer(view, model, minutes);

    let top = view.block(34.0);
    let count = model.notifications.list.len();
    let todos = model.planner.todos.iter().filter(|todo| !todo.done);
    let name = |name: &str, count: usize| match count {
        0 => name.to_string(),
        _ => format!("{name} {count}"),
    };
    let tabs = [
<<<<<<< HEAD
        (Tab::Notifications, name(t("Oznámení"), notifications.len())),
=======
        (Tab::Notifications, name(t("Oznámení"), count)),
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
        (Tab::Calendar, t("Kalendář").to_string()),
        (Tab::Todos, name(t("Úkoly"), todos.count())),
    ];
    let tabs = tabs.map(|(target, name)| (name, Action::ShowTab(target), tab == target));
    view.tabs(area(EDGE, top, INNER, 34.0), &tabs);

    match tab {
        Tab::Calendar => {
            calendar(view, model, month, day);
            events(view, model, day, &state.input);
        }
        Tab::Todos => todo_list(view, model, state),
        Tab::Notifications => notifications::list(view, model, state),
    }
}

fn timer(view: &mut View, model: &Model, length: u32) {
    let top = view.card(46.0);
    let button = |left, width| area(EDGE + left, top + 7.0, width, 32.0);
    if let Some(timer) = &model.timer {
        let total = timer.total.as_secs() as f32;
        let ring = Look::Ring {
            value: timer.left as f32 / total,
            text: String::new(),
        };
        view.add(area(EDGE + 10.0, top + 10.0, 26.0, 26.0), ring, None);
        let place = area(EDGE + 48.0, top, 140.0, 46.0);
        let left = minutes(timer.left as u32);
        view.text(place, &left, (Font::Title, Align::Left), 1.0);
        let place = button(INNER - 97.0, 90.0);
        view.button(place, t("Zrušit"), Font::Normal, false, Action::StopTimer);
        return;
    }
    let less = Action::ChangeMinutes(-5);
    view.button(button(7.0, 32.0), "–", Font::Strong, false, less);
    let place = area(EDGE + 42.0, top, 66.0, 46.0);
    let text = format!("{length} min");
    view.text(place, &text, (Font::Strong, Align::Center), 1.0);
    let more = Action::ChangeMinutes(5);
    view.button(button(111.0, 32.0), "+", Font::Strong, false, more);
    let place = button(INNER - 127.0, 120.0);
    view.button(
        place,
        t("Soustředění"),
        Font::Strong,
        true,
        Action::StartTimer,
    );
}

fn calendar(view: &mut View, model: &Model, month: Month, selected: Date) {
    let today = calendar::today();
    month_grid(view, month, |view, day, place| {
        if day == selected {
            view.add(place, Look::Outline, None);
        }
        let show = Action::ShowDay(day);
        let text = day.day.to_string();
        if day == today {
            view.button(place, &text, Font::Strong, true, show);
        } else {
            let look = Look::Text {
                text,
                font: Font::Normal,
                align: Align::Center,
                opacity: if day.is_weekend() { 0.6 } else { 0.95 },
            };
            view.add(place, look, Some(show));
        }
        if model.planner.events.iter().any(|event| event.date == day) {
            let middle = (place.left + place.right) / 2.0;
            let dot = area(middle - 2.0, place.top + 25.0, 4.0, 4.0);
            view.add(dot, Look::Progress(1.0), None);
        }
    });
}

/// One month with arrows; `draw` adds each day to its place.
pub fn month_grid(view: &mut View, month: Month, mut draw: impl FnMut(&mut View, Date, Area)) {
    let first = month.first_weekday();
    let weeks = (first + month.days() + 6) / 7;
    let top = view.card(76.0 + weeks as f32 * 32.0);
    let place = area(EDGE + 14.0, top + 8.0, 200.0, 30.0);
    view.text(place, &month.name(), (Font::Strong, Align::Left), 1.0);
    for (symbol, step, left) in [("\u{E76B}", -1, 74.0), ("\u{E76C}", 1, 40.0)] {
        let place = area(EDGE + INNER - left, top + 8.0, 30.0, 30.0);
        let change = Action::ChangeMonth(step);
        view.button(place, symbol, Font::Symbol, false, change);
    }
    let column = (INNER - 16.0) / 7.0;
    let left = |weekday: i32| EDGE + 8.0 + weekday as f32 * column;
    for (weekday, name) in (0..).zip(["Po", "Út", "St", "Čt", "Pá", "So", "Ne"]) {
        let place = area(left(weekday), top + 44.0, column, 20.0);
        view.text(place, t(name), (Font::Small, Align::Center), 0.5);
    }
    for number in 1..=month.days() {
        let cell = first + number - 1;
        let row = top + 68.0 + (cell / 7) as f32 * 32.0;
        let middle = left(cell % 7) + column / 2.0;
        let place = area(middle - 15.0, row, 30.0, 30.0);
        draw(view, Date { month, day: number }, place);
    }
}

fn events(view: &mut View, model: &Model, day: Date, input: &str) {
    let events = model.planner.events.iter().enumerate();
    for (index, event) in events.filter(|(_, event)| event.date == day).take(4) {
        let top = view.card(34.0);
        let time = event.time.map_or(String::new(), |time| {
            format!("{}:{:02}", time / 60, time % 60)
        });
        let place = area(EDGE + 12.0, top, 44.0, 34.0);
        view.text(place, &time, (Font::Strong, Align::Left), 0.9);
        let place = area(EDGE + 58.0, top, INNER - 98.0, 34.0);
        view.text(place, &event.text, (Font::Normal, Align::Left), 1.0);
        delete_button(view, top, 34.0, Action::DeleteEvent(index));
    }
    let hint = t("Přidat k vybranému dni: oběd 13:00");
    write(view, input, hint);
}

fn todo_list(view: &mut View, model: &Model, state: &State) {
    let todos = &model.planner.todos;
    if todos.is_empty() {
        view.message(t("Žádné úkoly"));
    }
    view.count = todos.len();
    view.visible = 8;
    let visible = todos.iter().enumerate().skip(state.scroll).take(8);
    for (index, todo) in visible {
        let top = view.block(38.0);
        let look = Look::Row {
            symbol: if todo.done { "\u{E73E}" } else { "\u{E739}" },
            text: todo.text.clone(),
            note: String::new(),
            selected: false,
        };
        let place = area(EDGE, top, INNER, 38.0);
        view.add(place, look, Some(Action::ToggleTodo(index)));
        delete_button(view, top, 38.0, Action::DeleteTodo(index));
    }
    write(view, &state.input, t("Přidat úkol"));
}

pub fn write(view: &mut View, input: &str, hint: &'static str) {
    let top = view.block(36.0);
    view.input(area(EDGE, top, INNER, 36.0), input, hint);
    view.keys = vec![(VK_RETURN, false, Action::Submit)];
}

pub fn delete_button(view: &mut View, top: f32, height: f32, action: Action) {
    let place = area(EDGE + INNER - 32.0, top + height / 2.0 - 13.0, 26.0, 26.0);
    view.button(place, "\u{E711}", Font::SmallSymbol, false, action);
}

<<<<<<< HEAD
fn notification_list(view: &mut View, model: &Model, state: &State) {
    let notifications = &model.notifications;
    if notifications.denied {
        view.message(t("Windows nedovolil číst oznámení"));
        let page = Action::Open("ms-settings:privacy-notifications".into());
        view.buttons(&[(t("Povolit v nastavení"), page)]);
        return;
    }
    let list = &notifications.list;
    if list.is_empty() {
        return view.message(t("Žádná nová oznámení"));
    }
    view.count = list.len();
    view.visible = 5;
    for notification in list.iter().skip(state.scroll).take(5) {
        let top = view.card(70.0);
        let open = Action::Launch(notification.path.clone());
        let whole = view.items.last_mut().expect("the card was just added");
        whole.action = Some(open);
        let place = area(EDGE + 10.0, top + 10.0, 24.0, 24.0);
        view.icon(place, &notification.path, &notification.app);
        let from = format!("{} · {}", notification.app, ago(notification.time));
        let line = |offset, height| area(EDGE + 44.0, top + offset, INNER - 84.0, height);
        view.text(line(8.0, 16.0), &from, (Font::Small, Align::Left), 0.6);
        let title = &notification.title;
        view.text(line(25.0, 18.0), title, (Font::Strong, Align::Left), 1.0);
        let text = notification.text.replace(['\r', '\n'], " ");
        view.text(line(44.0, 18.0), &text, (Font::Normal, Align::Left), 0.8);
        let dismiss = Action::DismissNotifications(vec![notification.id]);
        delete_button(view, top, 40.0, dismiss);
    }
    let all = list.iter().map(|notification| notification.id).collect();
    view.buttons(&[(t("Smazat všechna"), Action::DismissNotifications(all))]);
}

=======
>>>>>>> 9b76769117e6591f1223a4c7803912e446f1b2f5
/// "před 5 min"
pub fn ago(time: u64) -> String {
    match now().saturating_sub(time) / 60 {
        0 => t("teď").into(),
        minutes @ 1..60 => fill(t("před {} min"), &[&minutes]),
        minutes @ 60..1440 => fill(t("před {} h"), &[&(minutes / 60)]),
        minutes => fill(t("před {} d"), &[&(minutes / 1440)]),
    }
}
