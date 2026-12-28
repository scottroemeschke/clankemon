//! A break from it: for an hour, until tomorrow morning, or as long as Windows is set to "do not disturb". Until then,
//! nothing makes a sound by itself, there are no bubbles, and the big moments wait. It still raises its hand.

use clankemon_events::Clock;
use gpui::{App, Global};

use crate::{
    days,
    kept::{self, Kept},
};

const MINUTE: u64 = 60_000;
const HOUR: u64 = 60 * MINUTE;
/// Until this hour in the morning.
const MORNING: u64 = 6;
/// Until the next morning, it's never longer than this. If it is, somebody has changed the clock.
const LONGEST: u64 = 25 * HOUR;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quiet {
    ForAnHour,
    UntilTomorrow,
    End,
}

impl Quiet {
    /// When it ends, in milliseconds since 1970. After a night when the clocks change, it's an hour off.
    pub fn until(self, now: &Clock) -> Option<u64> {
        match self {
            Self::ForAnHour => Some(now.now + HOUR),
            Self::UntilTomorrow => {
                let left = (MORNING * 60 + 24 * 60 - minute(now)) % (24 * 60);
                // Shortly before six, nobody means today.
                let left = if left < 60 { left + 24 * 60 } else { left };
                Some(now.now - now.now % MINUTE + left * MINUTE)
            }
            Self::End => None,
        }
    }
}

/// Until when it's quiet, if it is.
pub fn until(kept: &Kept, now: u64) -> Option<u64> {
    kept.quiet_until.filter(|until| (now + 1..=now + LONGEST).contains(until))
}

/// Whether nothing may disturb you now: you chose that here, or in Windows.
pub fn is_on(cx: &App) -> bool {
    is_so(kept::get(cx), says_system(cx), Clock::now().now)
}

fn is_so(kept: &Kept, says_system: bool, now: u64) -> bool {
    says_system || until(kept, now).is_some()
}

/// What the system says. On a Mac and on Linux, nobody can ask for that.
struct DoNotDisturb(bool);

impl Global for DoNotDisturb {}

fn says_system(cx: &App) -> bool {
    cx.try_global::<DoNotDisturb>().is_some_and(|it| it.0)
}

/// Tell it whenever you've asked the system. It only does something when that's new.
pub fn system_says(do_not_disturb: bool, cx: &mut App) {
    if says_system(cx) != do_not_disturb {
        crate::log::info(
            "desktop",
            if do_not_disturb { "do not disturb is on" } else { "do not disturb is off" },
        );
        cx.set_global(DoNotDisturb(do_not_disturb));
    }
}

/// The time at which it ends, such as "15:40".
pub fn ends_at(kept: &Kept, now: &Clock) -> Option<String> {
    let minutes = until(kept, now.now)? / MINUTE - now.now / MINUTE;
    Some(days::time(((minute(now) + minutes) % (24 * 60)) as u32))
}

/// Since midnight.
fn minute(now: &Clock) -> u64 {
    (now.hour * 60.0).round() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A day in your country, which isn't the one of the milliseconds.
    fn at(hour: u64, minute: u64) -> Clock {
        let now = 20_000 * 24 * HOUR + (hour + 5) * HOUR + minute * MINUTE + 12_345;
        Clock { now, day: 154_774, hour: hour as f64 + minute as f64 / 60.0, month: 10 }
    }

    fn quiet(what: Quiet, now: &Clock) -> Kept {
        Kept { quiet_until: what.until(now), ..Kept::default() }
    }

    #[test]
    fn an_hour_is_an_hour_also_across_midnight() {
        for (now, ends) in [(at(14, 40), "15:40"), (at(23, 20), "0:20"), (at(8, 5), "9:05")] {
            let kept = quiet(Quiet::ForAnHour, &now);
            assert_eq!(ends_at(&kept, &now).as_deref(), Some(ends));
            assert!(until(&kept, now.now + HOUR - 1).is_some());
            assert_eq!(until(&kept, now.now + HOUR), None, "it ends by itself");
        }
    }

    #[test]
    fn tomorrow_begins_at_six_in_the_morning() {
        let cases = [(at(15, 0), 15 * 60), (at(23, 59), 6 * 60 + 1), (at(0, 0), 6 * 60), (at(3, 30), 150)];
        // Five minutes before six, it's the next day.
        for (now, minutes) in cases.into_iter().chain([(at(5, 55), 24 * 60 + 5), (at(6, 0), 24 * 60)]) {
            let kept = quiet(Quiet::UntilTomorrow, &now);
            assert_eq!(ends_at(&kept, &now).as_deref(), Some("6:00"), "from {}", now.hour);
            let ends = now.now - 12_345 + minutes * MINUTE;
            assert_eq!(kept.quiet_until, Some(ends), "from {}", now.hour);
            assert!(until(&kept, ends - 1).is_some() && until(&kept, ends).is_none());
        }
    }

    #[test]
    fn you_can_end_it_and_a_wrong_clock_cant_keep_it_quiet() {
        let now = at(12, 0);
        assert_eq!(quiet(Quiet::End, &now), Kept::default());
        assert_eq!(ends_at(&Kept::default(), &now), None);
        let kept = quiet(Quiet::UntilTomorrow, &now);
        let a_week_before = now.now - 7 * 24 * HOUR;
        assert_eq!(until(&kept, a_week_before), None);
    }

    #[test]
    fn do_not_disturb_is_the_same_as_your_own_choice() {
        let now = at(12, 0);
        let kept = quiet(Quiet::ForAnHour, &now);
        assert!(!is_so(&Kept::default(), false, now.now));
        assert!(is_so(&Kept::default(), true, now.now) && is_so(&kept, false, now.now));
        assert!(is_so(&kept, true, now.now + 2 * HOUR), "your hour is over, but Windows still wants it");
        assert!(!is_so(&kept, false, now.now + 2 * HOUR));
    }

    #[test]
    fn it_goes_on_after_a_restart() {
        let now = at(22, 10);
        let kept = quiet(Quiet::UntilTomorrow, &now);
        let again: Kept = serde_json::from_slice(&serde_json::to_vec(&kept).unwrap()).unwrap();
        assert_eq!(ends_at(&again, &at(23, 0)).as_deref(), Some("6:00"));
        // It was off overnight, so it's already over.
        assert_eq!(until(&again, now.now + 9 * HOUR), None);
    }
}
