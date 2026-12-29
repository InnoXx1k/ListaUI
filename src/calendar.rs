//! Dates for the calendar panel.

use crate::lang::{is_english, t};
use serde::{Deserialize, Serialize};
use windows::Win32::System::SystemInformation::GetLocalTime;

const MONTHS: [&str; 12] = [
    "leden",
    "únor",
    "březen",
    "duben",
    "květen",
    "červen",
    "červenec",
    "srpen",
    "září",
    "říjen",
    "listopad",
    "prosinec",
];
const MONTHS_IN_DATE: [&str; 12] = [
    "ledna",
    "února",
    "března",
    "dubna",
    "května",
    "června",
    "července",
    "srpna",
    "září",
    "října",
    "listopadu",
    "prosince",
];
pub const SHORT_DAYS: [&str; 7] = ["Po", "Út", "St", "Čt", "Pá", "So", "Ne"];
const DAYS: [&str; 7] = [
    "pondělí",
    "úterý",
    "středa",
    "čtvrtek",
    "pátek",
    "sobota",
    "neděle",
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct Month {
    pub year: i32,
    /// 0 is January.
    pub index: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct Date {
    pub month: Month,
    pub day: i32,
}

pub fn today() -> Date {
    let now = unsafe { GetLocalTime() };
    Date {
        month: Month {
            year: now.wYear as i32,
            index: now.wMonth as i32 - 1,
        },
        day: now.wDay as i32,
    }
}

pub fn next_new_year() -> Date {
    Date {
        month: Month {
            year: today().month.year + 1,
            index: 0,
        },
        day: 1,
    }
}

/// Minutes since midnight.
pub fn minute_of_day() -> u16 {
    let now = unsafe { GetLocalTime() };
    now.wHour * 60 + now.wMinute
}

impl Date {
    /// From "2026-12-28".
    pub fn parse(text: &str) -> Self {
        let mut parts = text
            .split('-')
            .map(|part| part.parse().expect("not a date"));
        let mut next = || parts.next().expect("not a date");
        Self {
            month: Month {
                year: next(),
                index: next() - 1,
            },
            day: next(),
        }
    }

    pub fn next(self) -> Self {
        if self.day < self.month.days() {
            return Self {
                day: self.day + 1,
                ..self
            };
        }
        Self {
            month: self.month.plus(1),
            day: 1,
        }
    }

    pub fn weekday(self) -> &'static str {
        t(DAYS[self.weekday_index() as usize])
    }

    /// 0 is Monday.
    pub fn weekday_index(self) -> i32 {
        (self.month.first_weekday() + self.day - 1) % 7
    }

    pub fn is_weekend(self) -> bool {
        self.weekday_index() > 4
    }

    /// Days from this day to the other one.
    pub fn days_to(self, other: Date) -> i32 {
        let days = |date: Date| date.month.days_since_year_zero() + date.day;
        days(other) - days(self)
    }

    /// "pondělí 28. prosince"
    pub fn text(&self) -> String {
        let index = self.month.index as usize;
        if is_english() {
            return format!("{} {} {}", self.weekday(), self.day, t(MONTHS[index]));
        }
        format!("{} {}. {}", self.weekday(), self.day, MONTHS_IN_DATE[index])
    }
}

impl Month {
    pub fn plus(self, months: i32) -> Self {
        let total = self.year * 12 + self.index + months;
        Self {
            year: total.div_euclid(12),
            index: total.rem_euclid(12),
        }
    }

    pub fn name(self) -> String {
        format!("{} {}", t(MONTHS[self.index as usize]), self.year)
    }

    pub fn days(self) -> i32 {
        self.plus(1).days_since_year_zero() - self.days_since_year_zero()
    }

    /// 0 is Monday.
    pub fn first_weekday(self) -> i32 {
        // 1 January of year 1 was a Monday and follows 366 days of year 0.
        (self.days_since_year_zero() - 366).rem_euclid(7)
    }

    fn days_since_year_zero(self) -> i32 {
        const BEFORE_MONTH: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
        // Leap days that passed before the first day of this month.
        let year = if self.index > 1 {
            self.year
        } else {
            self.year - 1
        };
        let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + 1;
        self.year * 365 + leap_days + BEFORE_MONTH[self.index as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn month(year: i32, number: i32) -> Month {
        Month {
            year,
            index: number - 1,
        }
    }

    #[test]
    fn month_lengths() {
        assert_eq!(month(2026, 12).days(), 31);
        assert_eq!(month(2026, 2).days(), 28);
        assert_eq!(month(2028, 2).days(), 29);
        assert_eq!(month(2100, 2).days(), 28);
        assert_eq!(month(2000, 2).days(), 29);
    }

    #[test]
    fn first_weekdays() {
        assert_eq!(month(2026, 12).first_weekday(), 1); // Tuesday
        assert_eq!(month(2027, 1).first_weekday(), 4); // Friday
        assert_eq!(month(2024, 3).first_weekday(), 4); // Friday
    }

    #[test]
    fn moving_between_years() {
        assert_eq!(month(2026, 12).plus(1), month(2027, 1));
        assert_eq!(month(2026, 1).plus(-1), month(2025, 12));
    }

    #[test]
    fn date_text() {
        let today = Date {
            month: month(2026, 12),
            day: 28,
        };
        assert_eq!(today.text(), "pondělí 28. prosince");
        assert_eq!(today.days_to(Date::parse("2027-01-01")), 4);
    }
}
