//! Two on your desktop at once, so that they can have a child: where they stand, how they look at each other and
//! answer each other, and the moment when the lights go out.
//!
//! The first one is the usual one, and this is about whoever stands next to it.

use std::{
    hash::{BuildHasher as _, Hasher as _, RandomState},
    time::{Duration, Instant},
};

use clankemon_core::Id;

use crate::{
    actor::{Clankemon, EggOnDesk},
    music::{self, Dark, Music},
};

/// In their drawings, nearly all of them look to the left. These look to the right.
const LOOK_RIGHT: [&str; 3] = ["coily", "magni", "snort"];
/// How long one needs to turn around.
const TURNS: f32 = 0.26;
/// How far apart they stand in each of the five steps, when a grown-up is one pixel high. They come closer.
const GAPS: [f32; 5] = [0.36, 0.28, 0.2, 0.12, 0.05];
/// With an egg between them.
const EGG_GAP: f32 = 0.5;
/// The window always has room for this, so that it doesn't change its size all the time.
pub const WIDEST: f32 = EGG_GAP;
/// How far one leans over to the other while it calls.
const LEANS: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    First,
    Second,
}

impl Who {
    fn other(self) -> Self {
        if self == Self::First { Self::Second } else { Self::First }
    }
}

/// Where one looks: -1 is to the left, and 1 to the right.
struct Facing(f32);

impl Facing {
    fn turn(&mut self, to: f32, seconds: f32) {
        let step = 2.0 * seconds / TURNS;
        self.0 += (to - self.0).clamp(-step, step);
    }

    /// While it turns, it's narrow.
    fn width(&self) -> f32 {
        self.0.abs().max(0.12)
    }

    fn is_mirrored(&self, who: &Clankemon) -> bool {
        (self.0 > 0.0) != LOOK_RIGHT.contains(&who.kind.as_str())
    }
}

pub struct Together {
    pub id: Id,
    pub second: Clankemon,
    /// Where the second one stands: -1 is to the left of the first one, and 1 to its right. The first one never
    /// moves for it.
    pub side: f32,
    /// How well they know each other, from 0 to 4.
    pub step: usize,
    pub chats: Chats,
    pub lights: Option<Lights>,
    /// Less motion: nobody turns, leans over or comes closer while you see it.
    pub holds_still: bool,
    facing: [Facing; 2],
    gap: f32,
    came: Instant,
    /// When they look at each other again, and until when they do.
    glances: (Instant, Instant),
}

impl Together {
    /// Nobody calls during `quiet`, so they only say hello after that.
    pub fn new(id: Id, second: Clankemon, step: usize, quiet: Duration) -> Self {
        let now = Instant::now();
        Self {
            id,
            second,
            side: -1.0,
            step,
            chats: Chats::new(now + quiet),
            lights: None,
            holds_still: false,
            facing: [Facing(-1.0), Facing(1.0)],
            gap: GAPS[step.min(4)],
            came: now,
            glances: (now + Duration::from_secs(8), now),
        }
    }

    /// Moves them on. `seconds` have passed since the last time.
    pub fn tick(&mut self, first: &mut Clankemon, now: Instant, seconds: f32) {
        let looks_away = !self.holds_still && self.lights.as_ref().is_some_and(Lights::is_shy);
        // While it's dark, nobody sees them turn.
        let quick = if self.is_hidden() || self.holds_still { 10.0 } else { seconds };
        for (facing, to) in self.facing.iter_mut().zip([self.side, -self.side]) {
            facing.turn(if looks_away { -to } else { to }, quick);
        }
        first.is_mirrored = self.facing[0].is_mirrored(first);
        self.second.is_mirrored = self.facing[1].is_mirrored(&self.second);
        let wanted = match &self.lights {
            Some(lights) if lights.is_over() => EGG_GAP,
            Some(_) if self.holds_still => self.gap,
            Some(_) => 0.0,
            None => GAPS[self.step.min(4)],
        };
        let part = if self.is_hidden() || self.holds_still { 1.0 } else { (seconds * 3.0).min(1.0) };
        self.gap += (wanted - self.gap) * part;
        if now > self.glances.0 {
            self.glances = (now + Duration::from_secs(12 + random(14)), now + Duration::from_millis(2600));
        }
    }

    /// How far the middle of the second one is from the middle of the first one.
    pub fn away(&self, first: &Clankemon, height: f32, gap: Option<f32>) -> f32 {
        let gap = gap.unwrap_or(self.gap) * height;
        // As if they looked at each other. So nobody moves when they turn around.
        let front = |who: &Clankemon, side: f32| who.reach((side > 0.0) != looks_right(who), side, height);
        self.side * (front(first, self.side) + gap + front(&self.second, -self.side))
    }

    /// From the left end to the right end of both, from the middle of the first one.
    pub fn ends(&self, first: &Clankemon, height: f32) -> (f32, f32) {
        let back = |who: &Clankemon, side: f32| who.reach((side > 0.0) != looks_right(who), -side, height);
        let first_ends = -self.side * back(first, self.side);
        let second_ends = self.away(first, height, None) + self.side * back(&self.second, -self.side);
        (first_ends.min(second_ends), first_ends.max(second_ends))
    }

    /// The middle of the gap between them, where the egg is.
    pub fn between(&self, first: &Clankemon, height: f32) -> f32 {
        let front = first.reach((self.side > 0.0) != looks_right(first), self.side, height);
        self.side * (front + self.gap * height / 2.0)
    }

    /// Where its eyes go, if they look at each other right now.
    pub fn looks_at(&self, who: Who, now: Instant) -> Option<(f32, f32)> {
        let is_before = self.lights.as_ref().is_some_and(|lights| !lights.is_over());
        let is_shy = self.lights.as_ref().is_some_and(Lights::is_shy);
        let side = if who == Who::First { self.side } else { -self.side };
        if is_shy {
            // Up and away, as if nothing had happened.
            return Some((-side, -0.7));
        }
        (is_before || self.chats.is_on() || now < self.glances.1).then_some((side, 0.1))
    }

    /// How one stands right now: how far to the right it leans, how wide it is and how high, compared with normal.
    pub fn pose(&self, who: Who, height: f32, now: Instant) -> (f32, f32, f32) {
        let calls = self
            .chats
            .calls(now)
            .filter(|(caller, _)| *caller == who && !self.holds_still)
            .map_or(0.0, |(_, how)| how);
        let (side, facing) = match who {
            Who::First => (self.side, &self.facing[0]),
            Who::Second => (-self.side, &self.facing[1]),
        };
        (side * calls * LEANS * height, facing.width(), 1.0 + 0.04 * calls)
    }

    /// How solid both are. In the dark, there's nothing to see.
    pub fn solid(&self) -> f32 {
        self.lights.as_ref().map_or(1.0, Lights::solid)
    }

    /// How solid the second one is, after it came.
    pub fn arrival(&self) -> f32 {
        (self.came.elapsed().as_secs_f32() / 0.5).min(1.0)
    }

    fn is_hidden(&self) -> bool {
        self.solid() == 0.0
    }
}

fn looks_right(who: &Clankemon) -> bool {
    LOOK_RIGHT.contains(&who.kind.as_str())
}

/// One of them calls, the other one answers, and so on: three or four calls in all. That's every few minutes at
/// most.
pub struct Chats {
    next: Instant,
    /// Before that, a small gesture gets no answer.
    not_before: Instant,
    now: Option<Chat>,
}

struct Chat {
    left: u64,
    who: Who,
    since: Instant,
    /// `None` if there's nothing to hear.
    lasts: Option<Duration>,
}

impl Chats {
    /// Between two calls.
    const PAUSE: Duration = Duration::from_millis(350);
    /// Never more often than that.
    const REST: Duration = Duration::from_secs(4 * 60);

    /// The first one comes soon: they say hello.
    fn new(now: Instant) -> Self {
        Self { next: now + Duration::from_secs(3), not_before: now + Self::REST, now: None }
    }

    /// Says who begins to call right now. Then say how long that takes, with [`Chats::lasts`]. They stop when
    /// something is more important, so when they aren't `free`.
    pub fn tick(&mut self, now: Instant, is_free: bool) -> Option<Who> {
        if !is_free {
            if self.now.take().is_some() {
                self.rest(now);
            }
            return None;
        }
        let who = match &mut self.now {
            Some(chat) if chat.lasts.is_some_and(|lasts| now < chat.since + lasts + Self::PAUSE) => {
                return None;
            }
            Some(chat) if chat.left == 0 => {
                self.now = None;
                self.rest(now);
                return None;
            }
            Some(chat) => {
                (chat.left, chat.who, chat.since) = (chat.left - 1, chat.who.other(), now);
                chat.who
            }
            None if now < self.next => return None,
            None => {
                let who = if random(2) == 0 { Who::First } else { Who::Second };
                self.now = Some(Chat { left: 2 + random(2), who, since: now, lasts: None });
                who
            }
        };
        Some(who)
    }

    fn rest(&mut self, now: Instant) {
        self.not_before = now + Self::REST;
        self.next = self.not_before + Duration::from_secs(random(4 * 60));
    }

    /// `None` means that there's nothing to hear. Then nobody waits for it, and it's the other one's turn.
    pub fn lasts(&mut self, how_long: Option<Duration>) {
        if let Some(chat) = &mut self.now {
            chat.lasts = how_long;
        }
    }

    /// One of them did something small, such as being happy. The other one answers, unless they've just talked.
    pub fn react(&mut self, now: Instant) {
        if now >= self.not_before {
            self.next = now;
        }
    }

    pub fn is_on(&self) -> bool {
        self.now.is_some()
    }

    /// Who calls right now, and how strong its movement is, from 0 to 1.
    pub fn calls(&self, now: Instant) -> Option<(Who, f32)> {
        let chat = self.now.as_ref()?;
        let part = (now - chat.since).as_secs_f32() / chat.lasts?.as_secs_f32().max(0.01);
        (part < 1.0).then(|| (chat.who, (part * std::f32::consts::PI).sin()))
    }
}

/// The lights go out around them, music plays, and then there's an egg. You never see more than that.
pub struct Lights {
    pub pair: [Id; 2],
    /// What plays. The egg is there on its big note.
    pub tune: &'static Dark,
    since: Instant,
    has_played: bool,
    is_laid: bool,
    pub egg: Option<EggOnDesk>,
    /// It stops when this is gone.
    pub music: Option<Music>,
}

/// What has to happen now, and only once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Music,
    /// Nobody saw it.
    Egg,
    /// The egg goes where eggs wait.
    End,
}

impl Lights {
    // All of these are seconds since the beginning. They're also in `docs/program/breeding.md`.
    /// First, they look at each other.
    const DIMS: f32 = 1.5;
    /// You hear the music from here on.
    const MUSIC: f32 = 2.0;
    const DARK: f32 = 2.3;
    /// The scene ends with the music.
    const ENDS: f32 = Self::MUSIC + Dark::LASTS;
    // And these are seconds since the egg came. That's another moment in each tune.
    /// Still dark, but both look away now, and there's room for an egg.
    const BEHIND: f32 = -0.4;
    const BRIGHT: f32 = 1.1;
    const NOT_SHY: f32 = 3.5;

    pub fn out(pair: [Id; 2], tune: &'static Dark) -> Self {
        // So that it can start at once when it's time.
        music::prepare(&tune.tune);
        let since = Instant::now();
        Self { pair, tune, since, has_played: false, is_laid: false, egg: None, music: None }
    }

    fn seconds(&self) -> f32 {
        self.since.elapsed().as_secs_f32()
    }

    /// When the light comes back, and the egg is there.
    fn back(&self) -> f32 {
        Self::MUSIC + self.tune.egg
    }

    pub fn cue(&mut self) -> Option<Cue> {
        let seconds = self.seconds();
        // We start it a bit earlier, because the speakers need a moment.
        if !self.has_played && seconds >= Self::MUSIC - music::LATE {
            self.has_played = true;
            return Some(Cue::Music);
        }
        if !self.is_laid && seconds >= self.back() {
            self.is_laid = true;
            return Some(Cue::Egg);
        }
        (seconds >= Self::ENDS).then_some(Cue::End)
    }

    /// How dark it is, from 0 to 1. With less motion, the light doesn't flicker.
    pub fn darkness(&self, only_fades: bool) -> f32 {
        darkness(self.seconds(), self.back(), only_fades)
    }

    /// They're done, although you may not see that yet.
    fn is_over(&self) -> bool {
        self.seconds() >= self.back() + Self::BEHIND
    }

    fn is_shy(&self) -> bool {
        (Self::BEHIND..Self::NOT_SHY).contains(&(self.seconds() - self.back()))
    }

    fn solid(&self) -> f32 {
        let seconds = self.seconds();
        if seconds >= self.back() {
            return 1.0;
        }
        // They go while it's nearly dark, so you don't see that either.
        ((Self::DARK - seconds) / 0.25).clamp(0.0, 1.0)
    }

    /// How solid the egg between them is.
    pub fn egg_solid(&self) -> f32 {
        ((Self::ENDS - self.seconds()) / 0.5).clamp(0.0, 1.0)
    }
}

/// The light comes `back` with one slow flicker, or only slowly. It never flashes.
fn darkness(seconds: f32, back: f32, only_fades: bool) -> f32 {
    let flickers = [(back + 0.35, 0.45), (back + 0.65, 0.75), (back + Lights::BRIGHT, 0.0)];
    let fades = [(back + 2.0, 0.0)];
    let returns: &[_] = if only_fades { &fades } else { &flickers };
    let mut all = vec![(0.0, 0.0), (Lights::DIMS, 0.0), (Lights::DARK, 1.0), (back, 1.0)];
    all.extend(returns);
    let next = all.iter().position(|(at, _)| seconds < *at);
    let Some(next) = next.filter(|next| *next > 0) else { return 0.0 };
    let ((from, a), (to, b)) = (all[next - 1], all[next]);
    a + (b - a) * (seconds - from) / (to - from)
}

/// Any whole number below `most`. What the rules decide has its own dice, in `clankemon-core`.
pub fn random(most: u64) -> u64 {
    RandomState::new().build_hasher().finish() % most
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_call_in_turns_and_then_rest_for_minutes() {
        let start = Instant::now();
        let mut chats = Chats::new(start);
        let mut calls = Vec::new();
        for tenths in 0..12 * 600 {
            let now = start + Duration::from_millis(tenths * 100);
            if let Some(who) = chats.tick(now, true) {
                chats.lasts(Some(Duration::from_millis(800)));
                assert_eq!(chats.calls(now).map(|c| c.0), Some(who));
                calls.push((tenths / 10, who));
            }
        }
        let first: Vec<_> = calls.iter().take_while(|(at, _)| *at < 60).collect();
        assert!((3..=4).contains(&first.len()), "{first:?}");
        assert!(first.windows(2).all(|two| two[0].1 != two[1].1), "in turns: {first:?}");
        let next = calls.iter().find(|(at, _)| *at >= 60).unwrap().0;
        assert!((240..500).contains(&next), "{next}");
        assert!(calls.len() <= 12);
    }

    #[test]
    fn nobody_waits_for_a_cry_that_you_cant_hear() {
        let start = Instant::now();
        let mut chats = Chats::new(start);
        let mut now = start + Duration::from_secs(5);
        let mut turns = 0;
        while chats.tick(now, true).is_some() {
            chats.lasts(None);
            assert_eq!(chats.calls(now), None, "it doesn't open its mouth either");
            (now, turns) = (now + Duration::from_millis(50), turns + 1);
        }
        assert!((3..=4).contains(&turns) && !chats.is_on());
        assert_eq!(chats.tick(now + Duration::from_secs(60), true), None, "then they rest");
    }

    #[test]
    fn they_stop_when_you_are_needed_and_answer_a_small_gesture_later() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut chats = Chats::new(start);
        assert!(chats.tick(at(5), true).is_some());
        assert_eq!(chats.tick(at(6), false), None);
        assert!(!chats.is_on());
        chats.react(at(60));
        assert_eq!(chats.tick(at(60), true), None, "they've just talked");
        chats.react(at(300));
        assert!(chats.tick(at(300), true).is_some());
    }

    #[test]
    fn its_dark_for_some_seconds_and_never_flashes() {
        for tune in &music::DARK {
            let back = Lights::MUSIC + tune.egg;
            let dark_at = |seconds: f32| darkness(seconds, back, false);
            assert_eq!(
                (dark_at(0.0), dark_at(4.0), dark_at(back - 0.01), dark_at(100.0)),
                (0.0, 1.0, 1.0, 0.0)
            );
            assert!(dark_at(back + 0.2) < 0.8, "the light comes back on the big note of {}", tune.tune.name);
            let dark = (0..200).filter(|i| dark_at(*i as f32 / 10.0) == 1.0).count();
            assert!((33..50).contains(&dark), "{dark} tenths of a second");
            let steps: Vec<f32> = (0..=1200).map(|i| dark_at(i as f32 / 100.0)).collect();
            assert!(steps.windows(2).all(|two| (two[1] - two[0]).abs() < 0.022), "too quick");
            let turns = steps.windows(3).filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0).count();
            assert_eq!(turns, 2, "one flicker");
            let steps: Vec<f32> = (0..=1200).map(|i| darkness(i as f32 / 100.0, back, true)).collect();
            let turns = steps.windows(3).filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0).count();
            assert_eq!(turns, 0, "with less motion, there's none");
            // Everything fits into the music, which the scene ends with.
            assert!(back + Lights::NOT_SHY < Lights::ENDS - 1.0);
        }
    }
}
