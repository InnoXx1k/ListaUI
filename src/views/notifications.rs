//! Notifications: the list in the home panel and the banners next to the clock.

use super::home::{ago, delete_button};
use super::{Action, Details, EDGE, INNER, Look, State, View};
use crate::calendar;
use crate::graphics::{Align, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use crate::notifications::Notification;

/// How long nothing should pop up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pause {
    Hour,
    Morning,
    Always,
    Off,
}

impl Pause {
    /// Seconds since 1970, counted from `now`.
    pub fn until(self, now: u64) -> Option<u64> {
        const MORNING: u64 = 8 * 60;
        const DAY: u64 = 24 * 60;
        let minutes = match self {
            Pause::Off => return None,
            Pause::Always => return Some(u64::MAX),
            Pause::Hour => 60,
            Pause::Morning => {
                let minute = u64::from(calendar::minute_of_day());
                (MORNING + DAY - 1 - minute) % DAY + 1
            }
        };
        Some(now + minutes * 60)
    }
}

pub fn list(view: &mut View, model: &Model, state: &State) {
    let Details::Home { app, seen, .. } = &state.details else {
        unreachable!("the home panel has its own details");
    };
    let notifications = &model.notifications;
    if notifications.denied {
        view.message(t("Windows nedovolil číst oznámení"));
        let page = Action::Open("ms-settings:privacy-notifications".into());
        view.buttons(&[(t("Povolit v nastavení"), page)]);
        return;
    }
    let cards = cards(&notifications.list, app.as_ref());
    if cards.is_empty() {
        view.message(t("Žádná nová oznámení"));
    }
    view.count = cards.len();
    view.visible = 5;
    for card in cards.iter().skip(state.scroll).take(5) {
        one(view, card, card.notification.time > *seen);
    }
    let pause = if model.settings.is_quiet() {
        (t("Zapnout oznámení"), Action::ToggleQuiet)
    } else {
        (t("Pozastavit"), Action::ShowPauses)
    };
    let ids: Vec<u32> = notifications.list.iter().map(|one| one.id).collect();
    if ids.is_empty() {
        view.buttons(&[pause]);
    } else {
        view.buttons(&[
            pause,
            (t("Smazat všechna"), Action::DismissNotifications(ids)),
        ]);
    }
}

/// A notification with those that are hidden behind it.
struct Card<'a> {
    notification: &'a Notification,
    /// Numbers of all that the card stands for.
    ids: Vec<u32>,
    /// The first of a program that has more of them.
    leads: bool,
}

/// Notifications of one program are together, the program with the newest one
/// first. Only the `opened` program shows all of them.
fn cards<'a>(list: &'a [Notification], opened: Option<&String>) -> Vec<Card<'a>> {
    let mut programs: Vec<Vec<&Notification>> = Vec::new();
    for one in list {
        let same = |known: &&mut Vec<&Notification>| known[0].path == one.path;
        match programs.iter_mut().find(same) {
            Some(known) => known.push(one),
            None => programs.push(vec![one]),
        }
    }
    let mut cards = Vec::new();
    for program in programs {
        let first = program[0];
        let leads = program.len() > 1;
        if opened == Some(&first.path) {
            cards.extend(program.iter().enumerate().map(|(index, one)| Card {
                notification: one,
                ids: vec![one.id],
                leads: leads && index == 0,
            }));
        } else {
            cards.push(Card {
                notification: first,
                ids: program.iter().map(|one| one.id).collect(),
                leads,
            });
        }
    }
    cards
}

fn one(view: &mut View, card: &Card, new: bool) {
    let notification = card.notification;
    // New ones show more of their text.
    let height = if new { height(notification) } else { SHORT };
    let top = view.card(height);
    let open = Action::OpenNotification(notification.id);
    let whole = view.items.last_mut().expect("the card was just added");
    whole.action = Some(open);
    if new {
        let place = area(EDGE, top, INNER, height);
        view.add(place, Look::Outline, None);
    }
    content(view, notification, top, height);
    let dismiss = Action::DismissNotifications(card.ids.clone());
    delete_button(view, top, 40.0, dismiss);
    if card.leads {
        let more = card.ids.len() - 1;
        let text = match more {
            0 => t("Méně").to_string(),
            _ => format!("+{more}"),
        };
        let place = area(EDGE + INNER - 50.0, top + height - 30.0, 44.0, 22.0);
        let show = Action::ShowApp(notification.path.clone());
        view.button(place, &text, Font::Small, false, show);
    }
}

/// With one line of the text and with two of them.
const SHORT: f32 = 70.0;
const LONG: f32 = 86.0;
/// Letters that surely fit on one line.
const LINE: usize = 34;

fn height(notification: &Notification) -> f32 {
    if notification.text.chars().count() > LINE {
        LONG
    } else {
        SHORT
    }
}

fn shorten(text: &str, most: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= most {
        return text;
    }
    let start: String = text.chars().take(most).collect();
    format!("{}…", start.trim_end())
}

fn content(view: &mut View, notification: &Notification, top: f32, height: f32) {
    let place = area(EDGE + 10.0, top + 10.0, 24.0, 24.0);
    view.icon(place, &notification.path, &notification.app);
    let from = format!("{} · {}", notification.app, ago(notification.time));
    let line = |offset, height| area(EDGE + 44.0, top + offset, INNER - 98.0, height);
    view.text(line(8.0, 16.0), &from, (Font::Small, Align::Left), 0.6);
    let title = &notification.title;
    view.text(line(25.0, 18.0), title, (Font::Strong, Align::Left), 1.0);
    let most = if height == LONG { 2 * LINE - 8 } else { LINE };
    let text = shorten(&notification.text, most);
    let place = line(43.0, height - 49.0);
    view.text(place, &text, (Font::Body, Align::Left), 0.85);
}

/// They appear next to the clock and go away by themselves.
pub fn banners(view: &mut View, list: &[Notification]) {
    for notification in list {
        let height = height(notification);
        let top = view.block(height);
        let place = area(EDGE, top, INNER, height);
        let open = Action::OpenNotification(notification.id);
        view.add(place, Look::Hover, Some(open));
        content(view, notification, top, height);
        delete_button(view, top, 40.0, Action::HideBanner(notification.id));
    }
}

/// Until when nothing pops up, for the tile.
pub fn quiet_name(model: &Model) -> String {
    let now = crate::clipboard::now();
    match model.settings.quiet_until {
        Some(until) if until != u64::MAX && until > now => {
            let minutes = (until - now) / 60 + u64::from(calendar::minute_of_day());
            let time = format!("{}:{:02}", minutes / 60 % 24, minutes % 60);
            fill(t("Nerušit do {}"), &[&time])
        }
        _ => t("Nerušit").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notification(id: u32, path: &str) -> Notification {
        Notification {
            id,
            path: path.into(),
            app: path.into(),
            title: String::new(),
            text: String::new(),
            time: 0,
        }
    }

    #[test]
    fn programs_keep_their_notifications_together() {
        let list = [(1, "a"), (2, "b"), (3, "a")].map(|(id, path)| notification(id, path));
        let ids = |opened: Option<&String>| {
            let cards = cards(&list, opened);
            cards.into_iter().map(|card| card.ids).collect::<Vec<_>>()
        };
        assert_eq!(ids(None), [vec![1, 3], vec![2]]);
        assert_eq!(ids(Some(&"a".into())), [vec![1], vec![3], vec![2]]);
    }

    #[test]
    fn a_pause_ends_in_the_future() {
        assert_eq!(Pause::Hour.until(10), Some(3610));
        assert_eq!(Pause::Off.until(10), None);
        let morning = Pause::Morning.until(0).unwrap();
        assert!((1..=24 * 3600).contains(&morning));
    }
}
