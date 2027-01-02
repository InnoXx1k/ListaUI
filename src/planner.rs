//! To-dos and events, kept in `planner.json`, and the running timer.

use crate::calendar::{self, Date};
use crate::settings;
use crate::system::Leave;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use windows::core::Result;

const FILE: &str = "planner.json";

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Todo {
    pub text: String,
    pub done: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Event {
    pub date: Date,
    /// Minutes since midnight; None for the whole day.
    pub time: Option<u16>,
    pub text: String,
    /// The user has already been told that it starts.
    pub announced: bool,
    /// Written into the search, not into the calendar.
    #[serde(default)]
    pub reminder: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Planner {
    pub todos: Vec<Todo>,
    pub events: Vec<Event>,
    /// Short notes for the widget.
    pub notes: Vec<String>,
}

impl Planner {
    pub fn load() -> Result<Self> {
        settings::load(FILE)
    }

    pub fn save(&self) -> Result<()> {
        settings::save(FILE, self)
    }

    pub fn add_todo(&mut self, text: &str) {
        let text = text.to_string();
        self.todos.push(Todo { text, done: false });
    }

    /// A time anywhere in the text becomes the time of the event.
    pub fn add_event(&mut self, date: Date, text: &str) {
        let time = text.split_whitespace().find_map(parse_time);
        let words = text.split_whitespace();
        let words: Vec<&str> = words.filter(|word| parse_time(word).is_none()).collect();
        let past = (date, time.unwrap_or(0)) <= (calendar::today(), calendar::minute_of_day());
        self.events.push(Event {
            date,
            time,
            text: words.join(" "),
            announced: past || time.is_none(),
            reminder: false,
        });
        self.events.sort_by_key(|event| (event.date, event.time));
    }

    pub fn remind(&mut self, (date, minute): (Date, u16), text: String) {
        self.events.push(Event {
            date,
            time: Some(minute),
            text,
            announced: false,
            reminder: true,
        });
        self.events.sort_by_key(|event| (event.date, event.time));
    }

    /// An event that starts just now.
    pub fn starting(&mut self) -> Option<Event> {
        let now = (calendar::today(), calendar::minute_of_day());
        let mut events = self.events.iter_mut();
        let event = events.find(|event| {
            !event.announced && event.time.is_some_and(|time| (event.date, time) <= now)
        })?;
        event.announced = true;
        Some(event.clone())
    }
}

/// "13:00" as minutes since midnight.
fn parse_time(word: &str) -> Option<u16> {
    let (hours, minutes) = word.split_once(':')?;
    if minutes.len() != 2 {
        return None;
    }
    let (hours, minutes): (u16, u16) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

/// The computer turns off or restarts at this time.
#[derive(Clone, PartialEq)]
pub struct Planned {
    pub how: Leave,
    pub timer: Timer,
}

#[derive(Clone, PartialEq)]
pub struct Timer {
    pub total: Duration,
    end: Instant,
    /// What was left when the user stopped it for a while.
    paused: Option<Duration>,
    /// Whole seconds, updated by `tick`.
    pub left: u64,
}

impl Timer {
    pub fn start(minutes: u64) -> Self {
        Self::of_seconds(minutes * 60)
    }

    pub fn of_seconds(seconds: u64) -> Self {
        let total = Duration::from_secs(seconds);
        Self {
            total,
            end: Instant::now() + total,
            paused: None,
            left: total.as_secs(),
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused.is_some()
    }

    fn remaining(&self) -> Duration {
        let left = self.end.saturating_duration_since(Instant::now());
        self.paused.unwrap_or(left)
    }

    /// Stops it for a while or lets it go on.
    pub fn pause(&mut self) {
        match self.paused.take() {
            Some(left) => self.end = Instant::now() + left,
            None => self.paused = Some(self.remaining()),
        }
    }

    pub fn add_minute(&mut self) {
        const MINUTE: Duration = Duration::from_secs(60);
        self.end += MINUTE;
        self.paused = self.paused.map(|left| left + MINUTE);
        self.total = self.total.max(self.remaining());
    }

    /// How much is left, in thousandths of the whole time.
    pub fn part_left(&self) -> u32 {
        (self.remaining().as_secs_f32() / self.total.as_secs_f32() * 1000.0) as u32
    }

    /// Returns true when the time is up.
    pub fn tick(&mut self) -> bool {
        let left = self.remaining();
        self.left = left.as_secs_f32().ceil() as u64;
        left.is_zero()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_time_in_the_text() {
        let mut planner = Planner::default();
        planner.add_event(Date::parse("2026-12-28"), "oběd s Olou 13:05");
        assert_eq!(planner.events[0].time, Some(13 * 60 + 5));
        assert_eq!(planner.events[0].text, "oběd s Olou");
        planner.add_event(Date::parse("2026-12-28"), "poměr 3:1 a 25:00");
        assert_eq!(planner.events[0].time, None);
        assert_eq!(planner.events[0].text, "poměr 3:1 a 25:00");
    }
}
