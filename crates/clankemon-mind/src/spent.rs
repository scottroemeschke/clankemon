//! What the AI model has cost, day by day, and the limit that you set.

use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context as _, Result};
use clankemon_events::log;
use serde::{Deserialize, Serialize};

const FILE: &str = "spent.json";
/// More than a year, so that a year can be counted.
const KEEP: i64 = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Per {
    Day,
    Week,
    Month,
    Year,
}

impl Per {
    pub const ALL: [Self; 4] = [Self::Day, Self::Week, Self::Month, Self::Year];

    pub fn name(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }

    /// The first day of the one that `day` is in. Days are counted from 1970, and weeks start on Monday.
    fn start(self, day: i64) -> i64 {
        let (_, of_month, of_year) = date(day);
        match self {
            Self::Day => day,
            // January 1, 1970 was a Thursday.
            Self::Week => day - (day + 3).rem_euclid(7),
            Self::Month => day - of_month,
            Self::Year => day - of_year,
        }
    }
}

/// The month from 1, and the days since the start of this month and of this year.
fn date(day: i64) -> (i64, i64, i64) {
    let mut left = day;
    let mut year = 1970;
    let leap = |y: i64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    while left >= 365 + i64::from(leap(year)) {
        left -= 365 + i64::from(leap(year));
        year += 1;
    }
    let of_year = left;
    let february = 28 + i64::from(leap(year));
    let mut month = 1;
    for days in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if left < days {
            break;
        }
        left -= days;
        month += 1;
    }
    (month, left, of_year)
}

/// After that, it doesn't ask the AI model anymore until the next day, week, month or year.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Limit {
    /// Without it, there's no limit.
    pub dollars: Option<f64>,
    pub per: Per,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spent {
    days: BTreeMap<i64, f64>,
}

impl Spent {
    pub fn load(home: &Path) -> Self {
        let Ok(text) = fs::read(home.join(FILE)) else { return Self::default() };
        serde_json::from_slice(&text).unwrap_or_else(|error| {
            log::warn("ai", format_args!("what it has cost can't be read: {}", log::broken_json(&error)));
            Self::default()
        })
    }

    pub fn save(&self, home: &Path) -> Result<()> {
        fs::create_dir_all(home)?;
        let new = home.join(format!("{FILE}.new"));
        fs::write(&new, serde_json::to_vec(self)?)
            .and_then(|()| fs::rename(&new, home.join(FILE)))
            .context("can't save what the AI model has cost")
    }

    pub fn add(&mut self, day: i64, dollars: f64) {
        if dollars > 0.0 {
            *self.days.entry(day).or_default() += dollars;
            self.days.retain(|d, _| *d > day - KEEP);
        }
    }

    /// In the day, week, month or year that `day` is in.
    pub fn during(&self, per: Per, day: i64) -> f64 {
        self.days.range(per.start(day)..=day).map(|(_, dollars)| dollars).sum()
    }

    pub fn reached(&self, limit: Limit, day: i64) -> bool {
        limit.dollars.is_some_and(|most| self.during(limit.per, day) >= most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_knows_the_calendar() {
        // December 26, 2026, a Saturday.
        let day = 20_813;
        assert_eq!(date(day), (12, 25, 359));
        assert_eq!(Per::ALL.map(|per| day - per.start(day)), [0, 5, 25, 359]);
        // February 29, 2028, and the day after.
        assert_eq!((date(21_243).0, date(21_243).1), (2, 28));
        assert_eq!((date(21_244).0, date(21_244).1), (3, 0));
    }

    #[test]
    fn a_limit_ends_with_its_month() {
        let mut spent = Spent::default();
        let limit = Limit { dollars: Some(1.0), per: Per::Month };
        let none = Limit { dollars: None, ..limit };
        spent.add(20_788, 0.6);
        spent.add(20_813, 0.5);
        assert!(spent.reached(limit, 20_813) && !spent.reached(none, 20_813));
        assert!((spent.during(Per::Day, 20_813) - 0.5).abs() < 1e-9);
        assert!(!spent.reached(limit, 20_819), "it's January");
        assert!(spent.reached(Limit { dollars: Some(0.0), per: Per::Day }, 20_819), "zero is never");

        let home = std::env::temp_dir().join(format!("clankemon-spent-{}", std::process::id()));
        spent.save(&home).unwrap();
        assert_eq!(Spent::load(&home), spent);
        fs::remove_dir_all(home).unwrap();
    }
}
