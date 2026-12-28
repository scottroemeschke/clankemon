//! The moment, and which day it is where you are.

use std::time::SystemTime;

#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    /// Milliseconds since 1970.
    pub now: u64,
    /// A number that grows by one each day, and that can be divided by seven on a Monday.
    pub day: i64,
    /// From 0 to 24. 13.5 is half past one in the afternoon.
    pub hour: f64,
    /// From 1 to 12.
    pub month: u16,
}

impl Clock {
    pub fn now() -> Self {
        let now = SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default().as_millis() as u64;
        here(now)
    }
}

/// How many days before 1970 the days of [`Clock`] start.
pub(crate) const FROM_1601_TO_1970: i64 = 134_774;

/// The year, the month from 1, and the day from 1. `day` counts from January 1, 1970.
pub fn date(day: i64) -> (i64, u16, i64) {
    // As in https://howardhinnant.github.io/date_algorithms.html
    let days = day + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let from_march = (5 * of_year + 2) / 153;
    let day = of_year - (153 * from_march + 2) / 5 + 1;
    let month = if from_march < 10 { from_march + 3 } else { from_march - 9 };
    (year + era * 400 + i64::from(month <= 2), month as u16, day)
}

#[cfg(windows)]
fn here(now: u64) -> Clock {
    use windows::Win32::{
        Foundation::FILETIME,
        System::{SystemInformation::GetLocalTime, Time::SystemTimeToFileTime},
    };
    let mut time = FILETIME::default();
    let local = unsafe { GetLocalTime() };
    _ = unsafe { SystemTimeToFileTime(&local, &mut time) };
    // Windows counts from the first day of 1601, which was a Monday, in steps of 100 nanoseconds.
    let ticks = (time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64;
    let hour = f64::from(local.wHour) + f64::from(local.wMinute) / 60.0;
    Clock { now, day: (ticks / 864_000_000_000) as i64, hour, month: local.wMonth }
}

/// macOS and Linux know how far ahead of London's winter time it is here, in seconds.
#[cfg(unix)]
fn here(now: u64) -> Clock {
    let seconds = (now / 1000) as libc::time_t;
    // SAFETY: zeros are fine for this plain struct, and the call only fills it in. If it can't, it's London.
    let ahead = unsafe {
        let mut time: libc::tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut time);
        time.tm_gmtoff
    };
    at(now, ahead)
}

#[cfg(unix)]
fn at(now: u64, ahead: i64) -> Clock {
    let here = now.saturating_add_signed(ahead * 1000);
    let days = (here / 86_400_000) as i64;
    let hour = (here % 86_400_000) as f64 / 3_600_000.0;
    Clock { now, day: days + FROM_1601_TO_1970, hour, month: date(days).1 }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_monday_can_be_divided_by_seven() {
        let c = at(1_798_201_800_000, 0);
        assert_eq!((c.day, c.day % 7, c.month, c.hour), (155_586, 4, 12, 12.5), "Christmas 2026, a Friday");
        assert_eq!(at(1_772_323_200_000, 0).month, 3, "the first of March");
        assert_eq!(at(1_772_236_800_000, 0).month, 2);
    }

    #[test]
    fn a_day_begins_at_midnight_where_you_are() {
        let noon = 1_798_201_800_000;
        let (tokyo, california) = (at(noon, 9 * 3600), at(noon - 5 * 3_600_000, -8 * 3600));
        assert_eq!((tokyo.now, tokyo.day, tokyo.hour), (noon, 155_586, 21.5));
        assert_eq!((california.day, california.hour), (155_585, 23.5), "still the day before");
        assert_eq!(at(1_772_323_200_000, -3600).month, 2);
        let here = here(noon);
        assert_eq!(here.now, noon);
        assert!((155_585..=155_587).contains(&here.day));
    }
}
