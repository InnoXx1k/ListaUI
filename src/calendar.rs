//! Dates for the calendar panel.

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
const DAYS: [&str; 7] = [
    "pondělí",
    "úterý",
    "středa",
    "čtvrtek",
    "pátek",
    "sobota",
    "neděle",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Month {
    pub year: i32,
    /// 0 is January.
    pub index: i32,
}

pub struct Today {
    pub month: Month,
    pub day: i32,
}

pub fn today() -> Today {
    let now = unsafe { GetLocalTime() };
    Today {
        month: Month {
            year: now.wYear as i32,
            index: now.wMonth as i32 - 1,
        },
        day: now.wDay as i32,
    }
}

impl Today {
    /// "pondělí 28. prosince"
    pub fn text(&self) -> String {
        let weekday = (self.month.first_weekday() + self.day - 1) % 7;
        let month = MONTHS_IN_DATE[self.month.index as usize];
        format!("{} {}. {month}", DAYS[weekday as usize], self.day)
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
        format!("{} {}", MONTHS[self.index as usize], self.year)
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
        let today = Today {
            month: month(2026, 12),
            day: 28,
        };
        assert_eq!(today.text(), "pondělí 28. prosince");
    }
}
