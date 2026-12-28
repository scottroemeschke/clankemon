//! A new level is a small moment: a happy hop, and a few words. It makes no sound, and never gets in the way of anything.

use std::time::{Duration, Instant};

use clankemon_core::Id;

/// How long a terminal says it.
const LASTS: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Levels {
    /// Whoever reached a new level, and you haven't seen it yet.
    waiting: Vec<(Id, u32)>,
    shown: Option<(Id, u32, Instant)>,
}

impl Levels {
    /// Only the last one of each counts.
    pub fn reached(&mut self, id: Id, level: u32) {
        self.waiting.retain(|(who, _)| *who != id);
        self.waiting.push((id, level));
    }

    /// The next one that you may see. While something else happens, it waits. While it's quiet, nobody gets to know it
    /// later either.
    pub fn next(&mut self, is_quiet: bool, is_busy: bool) -> Option<(Id, u32)> {
        if is_quiet {
            self.waiting.clear();
        }
        (!is_busy && !self.waiting.is_empty()).then(|| self.waiting.remove(0))
    }

    pub fn show(&mut self, id: Id, level: u32, now: Instant) {
        self.shown = Some((id, level, now));
    }

    /// The new level of this one, and for how many seconds you've seen it.
    pub fn of(&self, id: Id, now: Instant) -> Option<(u32, f32)> {
        let (_, level, since) = self.shown.filter(|(who, _, since)| *who == id && now - *since < LASTS)?;
        Some((level, (now - since).as_secs_f32()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LUGG: Id = Id(1);
    const PURRL: Id = Id(2);

    #[test]
    fn a_new_level_waits_until_nothing_else_happens() {
        let mut levels = Levels::default();
        levels.reached(LUGG, 3);
        levels.reached(PURRL, 5);
        assert_eq!(levels.next(false, true), None);
        levels.reached(LUGG, 4);
        assert_eq!(levels.next(false, false), Some((PURRL, 5)));
        assert_eq!(levels.next(false, false), Some((LUGG, 4)), "level 3 is old news");
        assert_eq!(levels.next(false, false), None, "each one comes once");
    }

    #[test]
    fn what_happened_while_it_was_quiet_never_comes() {
        let mut levels = Levels::default();
        levels.reached(LUGG, 3);
        assert_eq!(levels.next(true, false), None);
        assert_eq!(levels.next(false, false), None);
    }

    #[test]
    fn it_only_stays_for_a_moment() {
        let (mut levels, start) = (Levels::default(), Instant::now());
        levels.show(LUGG, 7, start);
        assert_eq!(levels.of(LUGG, start + Duration::from_secs(2)), Some((7, 2.0)));
        assert_eq!(levels.of(PURRL, start), None);
        assert_eq!(levels.of(LUGG, start + LASTS), None);
    }
}
