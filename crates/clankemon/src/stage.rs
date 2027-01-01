//! Which of its movements a clankemon shows, from what your agents do.

use std::collections::{HashMap, HashSet};

use clankemon_art::Move;
use clankemon_events::{Session, State};

/// After this long without any work, it falls asleep.
const SLEEPY: u64 = 10 * 60_000;
/// A turn that was shorter than this is no reason to celebrate.
const WORTH_IT: u64 = 45_000;

#[derive(Default)]
pub struct Stage {
    /// A short movement, and until when it plays.
    playing: Option<(Move, u64)>,
    /// How each session was when we last looked: 1 is stuck, 2 is ready, 3 needs you.
    before: HashMap<String, u8>,
    /// The sessions that need you or are stuck, but you've clicked your clankemon since then. So it can stop.
    noted: HashSet<String>,
    /// When something last happened.
    awake: u64,
}

impl Stage {
    pub fn new(now: u64) -> Self {
        Self { awake: now, ..Default::default() }
    }

    /// Plays a short movement once. `seconds` is how long it takes.
    pub fn play(&mut self, does: Move, seconds: f32, now: u64) {
        self.awake = now;
        // A bit less, or it starts again for one picture before it's over.
        self.playing = Some((does, now + ((seconds - 0.1) * 1000.0) as u64));
    }

    /// You've clicked your clankemon: you know now which agents need you, and which ones are stuck.
    pub fn note(&mut self) {
        self.noted.extend(self.before.iter().filter(|(_, is)| matters(**is)).map(|(id, _)| id.clone()));
    }

    /// It needs you, asked you something or is stuck, and you don't know that yet.
    pub fn is_new(&self, session: &str) -> bool {
        self.before.get(session).is_some_and(|is| matters(*is)) && !self.noted.contains(session)
    }

    pub fn update(&mut self, sessions: &[&Session], seconds: impl Fn(Move) -> f32, now: u64) -> Move {
        let mut start = None;
        for s in sessions {
            self.awake = self.awake.max(s.last_event());
            let is = match s.state {
                State::Stuck { .. } => 1,
                State::Ready { asks: true, .. } => 4,
                State::Ready { .. } => 2,
                State::NeedsYou { .. } => 3,
                _ => 0,
            };
            if self.before.insert(s.id.clone(), is) == Some(is) {
                continue;
            }
            self.noted.remove(&s.id);
            if is == 2 && s.last_turn >= WORTH_IT {
                start = Some(Move::Celebrating);
            }
        }
        self.before.retain(|id, _| sessions.iter().any(|s| s.id == *id));
        if let Some(does) = start {
            self.play(does, seconds(does), now);
        }
        self.playing = self.playing.filter(|(_, until)| now < *until);

        // You're needed: nothing is more important than that.
        self.noted.retain(|id| self.before.get(id).is_some_and(|is| matters(*is)));
        let is_there = |what: u8| self.before.iter().any(|(id, is)| *is == what && self.is_new(id));
        if is_there(3) || is_there(4) {
            return Move::NeedsYou;
        }
        if is_there(1) {
            return Move::Stuck;
        }
        if let Some((does, _)) = self.playing {
            return does;
        }
        if sessions.iter().any(|s| matches!(s.state, State::Working { .. })) {
            return Move::Working;
        }
        if now.saturating_sub(self.awake) > SLEEPY { Move::Sleeping } else { Move::Idle }
    }
}

/// Whether you should know about it: 1 is stuck, 3 needs you, and 4 ended its turn with a question.
fn matters(is: u8) -> bool {
    matches!(is, 1 | 3 | 4)
}

#[cfg(test)]
mod tests {
    use clankemon_events::{
        Event, Kind, Sessions,
        event::{NeedReason, ReadyReason, StuckReason},
    };

    use super::*;

    struct Try(Sessions, Stage);

    impl Try {
        fn new() -> Self {
            Self(Sessions::default(), Stage::new(0))
        }
        fn then(&mut self, at: u64, session: &str, kind: Kind) -> Move {
            self.0.apply(&Event {
                at,
                harness: "test".into(),
                session: session.into(),
                project: "/p".into(),
                helper: None,
                processes: vec![],
                kind,
            });
            self.at(at)
        }
        fn at(&mut self, now: u64) -> Move {
            self.1.update(&self.0.list(), |_| 2.0, now)
        }
    }

    fn done() -> Kind {
        Kind::TaskComplete { reason: ReadyReason::Finished, answer: String::new() }
    }
    fn say() -> Kind {
        Kind::UserInput { text: "do it".into() }
    }

    #[test]
    fn it_works_along_celebrates_once_and_then_falls_asleep() {
        let mut t = Try::new();
        assert_eq!(t.at(0), Move::Idle);
        assert_eq!(t.then(1_000, "a", say()), Move::Working);
        assert_eq!(t.then(100_000, "a", done()), Move::Celebrating);
        assert_eq!(t.at(101_000), Move::Celebrating);
        assert_eq!(t.at(101_950), Move::Idle, "it doesn't start again for one picture");
        assert_eq!(t.at(103_000), Move::Idle);
        assert_eq!(t.at(100_000 + SLEEPY + 2_000), Move::Sleeping);
        assert_eq!(t.then(900_000, "a", say()), Move::Working);
    }

    #[test]
    fn a_quick_answer_is_nothing_to_celebrate() {
        let mut t = Try::new();
        t.then(1_000, "a", say());
        assert_eq!(t.then(5_000, "a", done()), Move::Idle);
    }

    #[test]
    fn when_you_are_needed_nothing_else_matters() {
        let mut t = Try::new();
        t.then(1_000, "a", say());
        let asks = Kind::InputRequired { reason: NeedReason::Permission, about: "rm x".into() };
        assert_eq!(t.then(2_000, "b", asks), Move::NeedsYou);
        let stuck = Kind::ErrorOccurred { reason: StuckReason::UsageLimit, message: String::new() };
        assert_eq!(t.then(3_000, "a", stuck), Move::NeedsYou);
        assert_eq!(t.then(3_500, "b", Kind::SessionEnd { why: String::new() }), Move::Stuck);
        assert_eq!(t.at(60_000), Move::Stuck, "it lies there until you've seen it");
        assert!(t.1.is_new("a"));
        t.1.note();
        assert!(!t.1.is_new("a"));
        assert_eq!(t.at(60_100), Move::Idle);
    }

    #[test]
    fn a_question_at_the_end_keeps_the_hand_up_until_you_know_it() {
        let mut t = Try::new();
        let asks = || Kind::TaskComplete {
            reason: ReadyReason::Finished,
            answer: "All done. Should I push it?".into(),
        };
        t.then(1_000, "a", say());
        t.then(1_500, "b", say());
        assert_eq!(t.then(100_000, "a", asks()), Move::NeedsYou);
        assert_eq!(t.at(5_000_000), Move::NeedsYou);
        t.1.note();
        assert!(!t.1.is_new("a"));
        assert_eq!(t.at(5_000_100), Move::Working, "the other one still works");
        // You answer, and it asks again.
        assert_eq!(t.then(5_001_000, "a", say()), Move::Working);
        assert_eq!(t.then(5_100_000, "a", asks()), Move::NeedsYou);
        assert_eq!(t.then(5_200_000, "a", say()), Move::Working);
    }

    #[test]
    fn it_puts_its_hand_down_when_you_click_it() {
        let mut t = Try::new();
        let asks = || Kind::InputRequired { reason: NeedReason::Permission, about: "rm x".into() };
        assert_eq!(t.then(1_000, "a", asks()), Move::NeedsYou);
        t.1.note();
        assert_eq!(t.at(1_100), Move::Idle);
        // Another one asks, and later the first one again.
        assert_eq!(t.then(2_000, "b", asks()), Move::NeedsYou);
        t.1.note();
        assert_eq!(t.then(3_000, "a", say()), Move::Working);
        assert_eq!(t.then(4_000, "a", asks()), Move::NeedsYou);
    }
}
