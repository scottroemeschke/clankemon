//! How days are written.

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// January 1, 1970 was a Thursday.
const WEEKDAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];

/// "December 12, 2026"
pub fn long(day: i64) -> String {
    let (year, month, day) = parts(day);
    format!("{} {day}, {year}", MONTHS[month])
}

/// "Dec 12"
pub fn short(day: i64) -> String {
    let (_, month, day) = parts(day);
    format!("{} {day}", &MONTHS[month][..3])
}

/// "Today", "Yesterday", "Tuesday" or "Dec 12"
pub fn lately(day: i64, today: i64) -> String {
    match today - day {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..7 => WEEKDAYS[day.rem_euclid(7) as usize].into(),
        _ => short(day),
    }
}

/// "9:05"
pub fn time(minute: u32) -> String {
    format!("{}:{:02}", minute / 60, minute % 60)
}

/// The year, the month from 0, and the day from 1. `day` counts from January 1, 1970.
fn parts(day: i64) -> (i64, usize, i64) {
    let (year, month, day) = clankemon_events::date(day);
    (year, usize::from(month) - 1, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_become_dates() {
        assert_eq!(long(0), "January 1, 1970");
        assert_eq!(long(20_812), "December 25, 2026");
        assert_eq!((long(21_243), short(21_243)), ("February 29, 2028".into(), "Feb 29".into()));
        let today = 20_813;
        let all: Vec<_> = [0, 1, 2, 6, 7].map(|ago| lately(today - ago, today)).into();
        assert_eq!(all, ["Today", "Yesterday", "Thursday", "Sunday", "Dec 19"]);
    }
}
