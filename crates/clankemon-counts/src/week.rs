//! Weeks, such as `2027-W01`. They start on a Monday, and belong to the year that most of their days are in.

/// `day` counts from January 1, 1970.
pub fn of(day: i64) -> String {
    // Day 0 was a Thursday, and the Thursday decides.
    let thursday = day - (day + 3).rem_euclid(7) + 3;
    // As in https://howardhinnant.github.io/date_algorithms.html, with years that start in March.
    let of_era = (thursday + 719_468).rem_euclid(146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let year = year + (thursday + 719_468).div_euclid(146_097) * 400 + i64::from(of_year >= 306);
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let from_january = if of_year >= 306 { of_year - 306 } else { of_year + 59 + i64::from(is_leap) };
    format!("{year}-W{:02}", from_january / 7 + 1)
}

pub fn is_one(text: &str) -> bool {
    let number = |text: &str| text.chars().all(|c| c.is_ascii_digit()).then(|| text.parse().ok()).flatten();
    let Some((year, week)) = text.split_once("-W") else { return false };
    year.len() == 4
        && week.len() == 2
        && number(year).is_some_and(|year| (2026..2100).contains(&year))
        && number(week).is_some_and(|week: u32| (1..=53).contains(&week))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_the_same_week_as_on_a_calendar() {
        // The day, and how `date +%G-W%V` calls its week.
        for (day, week) in [
            (0, "1970-W01"),
            (20_813, "2026-W52"),
            (20_821, "2026-W53"),
            (20_822, "2027-W01"),
            (21_185, "2027-W52"),
            (21_186, "2028-W01"),
            (21_243, "2028-W09"),
            (21_244, "2028-W09"),
            (21_549, "2028-W52"),
            (21_550, "2029-W01"),
        ] {
            assert_eq!(of(day), week, "day {day}");
        }
        assert!(is_one(&of(20_822)) && !is_one("2027-W54") && !is_one("2027-1") && !is_one("+027-W01"));
    }
}
