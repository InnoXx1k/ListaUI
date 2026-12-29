//! How long the user works with which program and listens to what. It stays in
//! `screen-time.json` on this computer.

use crate::apps::App;
use crate::calendar::{self, Date};
use crate::media::Track;
use crate::settings;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::core::Result;

const FILE: &str = "screen-time.json";
/// Without a move for so long, nobody is there.
const IDLE: u32 = 3 * 60 * 1000;
const DAYS: usize = 7;
/// Longer gaps mean that the computer was asleep.
const GAP: Duration = Duration::from_secs(30);

/// Something that the time was spent with.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Spent {
    pub name: String,
    /// Path of the program or the artist of the song.
    pub detail: String,
    pub seconds: u32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Day {
    pub date: Date,
    pub programs: Vec<Spent>,
}

impl Day {
    pub fn total(&self) -> u32 {
        self.programs.iter().map(|spent| spent.seconds).sum()
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Year {
    pub year: i32,
    pub programs: Vec<Spent>,
    pub songs: Vec<Spent>,
    /// How many times the fox was stroked.
    pub strokes: u32,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenTime {
    /// The last week, today is the last one.
    pub days: Vec<Day>,
    pub years: Vec<Year>,
}

impl ScreenTime {
    pub fn load() -> Result<Self> {
        settings::load(FILE)
    }

    pub fn save(&self) -> Result<()> {
        settings::save(FILE, self)
    }

    pub fn work(&mut self, app: &App, seconds: u32) {
        let today = calendar::today();
        if self.days.last().is_none_or(|day| day.date != today) {
            self.days.push(Day {
                date: today,
                programs: Vec::new(),
            });
            self.days
                .retain(|day| day.date.days_to(today) < DAYS as i32);
        }
        let day = self.days.last_mut().expect("today was added above");
        add(&mut day.programs, &app.name, &app.path, seconds);
        add(&mut self.year().programs, &app.name, &app.path, seconds);
    }

    pub fn listen(&mut self, track: &Track, seconds: u32) {
        add(&mut self.year().songs, &track.title, &track.artist, seconds);
    }

    pub fn stroke(&mut self) {
        self.year().strokes += 1;
    }

    /// The current one.
    fn year(&mut self) -> &mut Year {
        let year = calendar::today().month.year;
        if self.years.last().is_none_or(|last| last.year != year) {
            self.years.push(Year {
                year,
                ..Default::default()
            });
        }
        self.years.last_mut().expect("the year was added above")
    }
}

fn add(list: &mut Vec<Spent>, name: &str, detail: &str, seconds: u32) {
    let mut known = list.iter_mut();
    match known.find(|spent| spent.name == name && spent.detail == detail) {
        Some(spent) => spent.seconds += seconds,
        None => list.push(Spent {
            name: name.into(),
            detail: detail.into(),
            seconds,
        }),
    }
}

/// The longest first.
pub fn longest(list: &[Spent], count: usize) -> Vec<&Spent> {
    let mut all: Vec<&Spent> = list.iter().collect();
    all.sort_by_key(|spent| std::cmp::Reverse(spent.seconds));
    all.truncate(count);
    all
}

/// Measures the time between two readings.
pub struct Watch {
    last: Instant,
    /// Shorter than a second, waits for the next reading.
    rest: Duration,
}

impl Watch {
    pub fn start() -> Self {
        Self {
            last: Instant::now(),
            rest: Duration::ZERO,
        }
    }

    /// Whole seconds since the last call.
    pub fn seconds(&mut self) -> u32 {
        let passed = self.last.elapsed();
        self.last = Instant::now();
        if passed > GAP {
            return 0;
        }
        let all = passed + self.rest;
        self.rest = Duration::from_nanos(all.subsec_nanos().into());
        all.as_secs() as u32
    }
}

/// The user has not touched the computer for a while.
pub fn is_idle() -> bool {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetLastInputInfo(&mut last) }.as_bool()
        && unsafe { GetTickCount() }.wrapping_sub(last.dwTime) > IDLE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_adds_up() {
        let app = |name: &str| App {
            name: name.into(),
            path: name.into(),
            exe: String::new(),
            apps: Vec::new(),
        };
        let mut time = ScreenTime::default();
        time.work(&app("a"), 5);
        time.work(&app("b"), 20);
        time.work(&app("a"), 10);
        assert_eq!(time.days.len(), 1);
        assert_eq!(time.days[0].total(), 35);
        let longest = longest(&time.years[0].programs, 1);
        assert_eq!((longest[0].name.as_str(), longest[0].seconds), ("b", 20));
    }
}
