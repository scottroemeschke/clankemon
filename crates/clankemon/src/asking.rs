//! When the AI model is asked, and what happens to a turn when it isn't. One question at a time, a short line, and a
//! pause while the service doesn't work. It has no clock and no connection of its own. The numbers are also in
//! `docs/program/ai-model.md`.
//!
//! Every finished turn ends in [`finish`] exactly once, with an answer, a guess or nothing. An egg that you found stays
//! in your world until one of them opens it, so it can't get lost here, and nobody gets it twice.

use std::{collections::VecDeque, sync::Arc};

use clankemon_core::{Catalog, Category, Did, Id, News, Now, Task, World};
use clankemon_mind::{Problem, Service, Sorted, Story, guess, is_delicate, ready_made, sort, tell};

use crate::{diary, log, work::Done};

const SECOND: u64 = 1000;
const MINUTE: u64 = 60 * SECOND;
const HOUR: u64 = 60 * MINUTE;

/// How many wait at most, without the one that's being asked.
const MOST_WAITING: usize = 8;
/// After that, nobody needs the answer anymore.
const TOO_OLD: u64 = 5 * MINUTE;
/// If there's no answer, it's asked again after each of these.
const WAITS: [u64; 3] = [5 * SECOND, 15 * SECOND, 45 * SECOND];
/// Then it's left alone. Each time that doesn't help, it's twice as long.
const PAUSE: u64 = MINUTE;
const LONGEST_PAUSE: u64 = 30 * MINUTE;
/// What a service may ask for with `Retry-After`.
const THEIR_PAUSE: std::ops::RangeInclusive<u64> = 5 * SECOND..=24 * HOUR;
/// Twenty agents need about 120 an hour. Whoever starts hundreds by a script doesn't get more than this.
const IN_A_MINUTE: usize = 20;
const IN_AN_HOUR: usize = 300;

#[derive(Clone, Debug)]
pub enum Ask {
    /// What a turn was about.
    Sort(Arc<Done>),
    /// If the folder of this egg may be seen.
    IsDelicate(Id, Arc<Done>),
    /// A sentence for the diary, about this entry.
    Tell(Id, Did, Arc<Story>),
}

#[derive(Clone, Debug)]
pub enum Found {
    Sorted(Sorted),
    IsDelicate(bool, f64),
    Told(String, f64),
}

impl Ask {
    /// Waits for the answer, so it belongs on another thread.
    pub fn now(&self, service: &Service, categories: &[Category]) -> Result<Found, Problem> {
        match self {
            Self::Sort(done) => sort(service, &done.turn, categories).map(Found::Sorted),
            Self::IsDelicate(_, done) => is_delicate(service, &done.turn)
                .map(|(is_delicate, cost)| Found::IsDelicate(is_delicate, cost)),
            Self::Tell(_, _, story) => tell(service, story).map(|(line, cost)| Found::Told(line, cost)),
        }
    }
}

impl Found {
    pub fn dollars(&self) -> f64 {
        match self {
            Self::Sorted(sorted) => sorted.dollars,
            Self::IsDelicate(_, dollars) | Self::Told(_, dollars) => *dollars,
        }
    }
}

struct Question {
    ask: Ask,
    since: u64,
    /// When this turn ended, an egg waited for one that says what's inside.
    is_for_egg: bool,
}

impl Question {
    fn is_too_old(&self, now: u64) -> bool {
        now.saturating_sub(self.since) > TOO_OLD
    }

    /// The lowest goes first.
    fn rank(&self, world: &World) -> u8 {
        match self.ask {
            Ask::Sort(_) if self.is_for_egg && world.has_found_egg() => 0,
            Ask::IsDelicate(..) => 1,
            Ask::Sort(_) => 2,
            // Nobody waits for it, and the entry is there without it.
            Ask::Tell(..) => 3,
        }
    }
}

/// The one that's being asked, or that's asked again soon.
struct Current {
    question: Question,
    is_asked: bool,
    /// How often it had no answer.
    failed: usize,
    again: Option<Wait>,
    /// You changed something since it was sent, so a problem says nothing about the service that you have now.
    is_outdated: bool,
}

/// It also ends when somebody sets the clock back.
#[derive(Clone, Copy)]
struct Wait {
    since: u64,
    long: u64,
}

impl Wait {
    fn is_over(self, now: u64) -> bool {
        !(self.since..self.since.saturating_add(self.long)).contains(&now)
    }
}

#[derive(Default)]
pub struct Asking {
    waiting: VecDeque<Question>,
    current: Option<Current>,
    pause: Option<Wait>,
    /// How many pauses there were since the last answer. If there was one, the next question is only a test.
    pauses: u32,
    /// When it asked, in the last hour.
    asked: VecDeque<u64>,
    /// When it last had to wait because it had asked so much.
    was_full: Option<u64>,
}

impl Asking {
    /// Your agent finished this turn. Call [`Self::go_on`] right after it.
    pub fn finished(&mut self, done: Arc<Done>, world: &World, now: Now) {
        self.push(Ask::Sort(done), world.has_found_egg(), now);
    }

    /// Something happened that belongs in the diary.
    pub fn tell(&mut self, id: Id, what: Did, story: Story, now: Now) {
        self.push(Ask::Tell(id, what, Arc::new(story)), false, now);
    }

    fn push(&mut self, ask: Ask, is_for_egg: bool, now: Now) {
        self.waiting.push_back(Question { ask, since: now.ms, is_for_egg });
    }

    /// The questions that aren't done yet. Without any, [`Self::go_on`] has nothing to do.
    pub fn how_many(&self) -> usize {
        self.waiting.len() + usize::from(self.current.is_some())
    }

    pub fn waits_for_answer(&self) -> bool {
        self.current.as_ref().is_some_and(|current| current.is_asked)
    }

    /// Gives a question if one has to be asked right now. Whoever doesn't have to wait for an answer, or waited for too
    /// long, is done after this. `can_ask` is whether there's a service, and money for it.
    pub fn go_on(
        &mut self,
        world: &mut World,
        catalog: &Catalog,
        now: Now,
        can_ask: bool,
    ) -> (Option<Ask>, Vec<News>) {
        let mut news = Vec::new();
        // Each one that's done can change what the others are needed for.
        while let Some((question, how)) = self.take_one_without_answer(world, now.ms, can_ask) {
            let Ask::Sort(done) = question.ask else {
                log::debug("ai", "an egg doesn't get its folder, or an entry its sentence");
                continue;
            };
            news.extend(match how {
                Instead::Guess => finish_with_guess(world, catalog, &done, now),
                Instead::Nothing => finish(world, catalog, &done, None, false, now).0,
            });
        }
        (self.next(world, now.ms), news)
    }

    fn take_one_without_answer(
        &mut self,
        world: &World,
        now: u64,
        can_ask: bool,
    ) -> Option<(Question, Instead)> {
        let is_idle = self.current.as_ref().is_some_and(|current| !current.is_asked);
        if !can_ask || self.is_paused(now) {
            let current = if is_idle { self.current.take() } else { None };
            let question = current.map(|current| current.question).or_else(|| self.waiting.pop_front());
            return question.map(|question| (question, Instead::Guess));
        }
        let is_needed = world.has_found_egg() || world.dreams_of_a_category();
        if let Some(i) = self.waiting.iter().position(|q| matches!(q.ask, Ask::Sort(_)) && !is_needed) {
            return self.waiting.remove(i).map(|question| (question, Instead::Nothing));
        }
        let question = if is_idle && self.current.as_ref().is_some_and(|c| c.question.is_too_old(now)) {
            self.current.take().map(|current| current.question)
        } else if let Some(i) = self.waiting.iter().position(|question| question.is_too_old(now)) {
            log::debug("ai", "a question waited for too long");
            self.waiting.remove(i)
        } else if self.waiting.len() > MOST_WAITING {
            log::debug("ai", "too many questions wait");
            let last = (0..self.waiting.len()).max_by_key(|i| (self.waiting[*i].rank(world), *i))?;
            self.waiting.remove(last)
        } else {
            None
        }?;
        // As long as another one can still open the egg with an answer, nobody has to guess.
        let others = self.waiting.iter().chain(self.current.as_ref().map(|current| &current.question));
        let is_last = question.rank(world) == 0 && !others.into_iter().any(|other| other.rank(world) == 0);
        Some((question, if is_last { Instead::Guess } else { Instead::Nothing }))
    }

    fn next(&mut self, world: &World, now: u64) -> Option<Ask> {
        match &self.current {
            Some(current) if current.is_asked || current.again.is_some_and(|wait| !wait.is_over(now)) => {
                return None;
            }
            None if self.waiting.is_empty() => return None,
            _ => {}
        }
        if self.is_full(now) {
            return None;
        }
        let current = match &mut self.current {
            Some(current) => current,
            none => {
                let first = (0..self.waiting.len()).min_by_key(|i| (self.waiting[*i].rank(world), *i))?;
                let question = self.waiting.remove(first)?;
                none.insert(Current { question, is_asked: false, failed: 0, again: None, is_outdated: false })
            }
        };
        (current.is_asked, current.again) = (true, None);
        self.asked.push_back(now);
        Some(current.question.ask.clone())
    }

    fn is_full(&mut self, now: u64) -> bool {
        let during = |time: u64| move |at: &u64| *at <= now && now - at < time;
        self.asked.retain(during(HOUR));
        let last_minute = self.asked.iter().copied().filter(during(MINUTE)).count();
        if last_minute < IN_A_MINUTE && self.asked.len() < IN_AN_HOUR {
            return false;
        }
        // It can go on like this for hours.
        if !self.was_full.replace(now).is_some_and(|before| during(HOUR)(&before)) {
            log::warn(
                "ai",
                format_args!(
                    "it asked {last_minute} times in a minute and {} times in an hour. That's the most, so the \
                     others wait or do without",
                    self.asked.len()
                ),
            );
        }
        true
    }

    /// The answer to the question from [`Self::go_on`]. Call that one again right after it.
    pub fn answered(
        &mut self,
        answer: Result<Found, Problem>,
        world: &mut World,
        catalog: &Catalog,
        now: Now,
    ) -> Vec<News> {
        let found = match answer {
            Ok(found) => found,
            Err(problem) => {
                self.has_failed(&problem, now.ms);
                return Vec::new();
            }
        };
        if self.pauses > 0 {
            log::info("ai", "it answers again");
        }
        (self.pauses, self.pause) = (0, None);
        let Some(Current { question, .. }) = self.current.take() else { return Vec::new() };
        match (question.ask, found) {
            (Ask::Sort(done), Found::Sorted(sorted)) => {
                let (news, egg) = finish(world, catalog, &done, sorted.category, false, now);
                if let Some(id) = egg {
                    self.push(Ask::IsDelicate(id, done), false, now);
                }
                news
            }
            (Ask::IsDelicate(id, done), Found::IsDelicate(is_delicate, _)) => {
                let folder = clankemon_events::project::name(&done.turn.project);
                if !is_delicate && !folder.is_empty() {
                    world.write_folder(id, folder);
                }
                Vec::new()
            }
            (Ask::Tell(id, what, _), Found::Told(line, _)) => {
                world.write_line(id, what, &line);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn has_failed(&mut self, problem: &Problem, now: u64) {
        if self.current.as_ref().is_some_and(|current| matches!(current.question.ask, Ask::Tell(..))) {
            // It's another model, so this says nothing about the one that the eggs need.
            log::warn(
                "ai",
                format_args!("an entry in the diary stays without a sentence: {}", problem.plain()),
            );
            self.current = None;
            return;
        }
        let Some(current) = &mut self.current else { return };
        current.is_asked = false;
        if std::mem::take(&mut current.is_outdated) {
            current.failed = 0;
            return;
        }
        // Whoever is too busy doesn't want to be asked again right away.
        let can_help = problem.may_pass() && !matches!(problem, Problem::TooMany(_)) && self.pauses == 0;
        if let Some(wait) = WAITS.get(current.failed).filter(|_| can_help)
            && !current.question.is_too_old(now + wait)
        {
            current.failed += 1;
            current.again = Some(Wait { since: now, long: *wait });
            return;
        }
        let ours = (PAUSE << self.pauses.min(10)).min(LONGEST_PAUSE);
        let long = match problem {
            Problem::TooMany(Some(theirs)) => {
                let theirs = (theirs.as_millis() as u64).clamp(*THEIR_PAUSE.start(), *THEIR_PAUSE.end());
                if self.pauses == 0 { theirs } else { theirs.max(ours) }
            }
            _ => ours,
        };
        self.pauses += 1;
        self.pause = Some(Wait { since: now, long });
        log::warn(
            "ai",
            format_args!("no questions for {} s, it guesses: {}", long / SECOND, problem.plain()),
        );
    }

    /// The service doesn't work, so it's left alone for a while.
    pub fn is_paused(&self, now: u64) -> bool {
        self.pause.is_some_and(|pause| !pause.is_over(now))
    }

    /// You changed the service or its key, or you know that it works.
    pub fn end_pause(&mut self) {
        (self.pauses, self.pause) = (0, None);
        if let Some(current) = &mut self.current {
            (current.failed, current.again, current.is_outdated) = (0, None, current.is_asked);
        }
    }

    /// The program ends, and nobody will hear the answers. The turns still count, and an egg waits for the next one.
    pub fn stop(&mut self, world: &mut World, catalog: &Catalog, now: Now) {
        let current = self.current.take().map(|current| current.question);
        for question in current.into_iter().chain(self.waiting.drain(..)) {
            if let Ask::Sort(done) = question.ask {
                finish(world, catalog, &done, None, false, now);
            }
        }
    }
}

/// What a turn gets without an answer.
enum Instead {
    Guess,
    Nothing,
}

/// Without an AI model, the words have to say what it was about. When nothing was done, an egg waits for the next turn.
fn finish_with_guess(world: &mut World, catalog: &Catalog, done: &Done, now: Now) -> Vec<News> {
    let has_done_something = !done.turn.steps.is_empty();
    let category = guess(&done.turn).filter(|_| has_done_something).map(String::from);
    finish(world, catalog, done, category, has_done_something, now).0
}

/// Gives back the egg that you found, if there's one.
pub fn finish(
    world: &mut World,
    catalog: &Catalog,
    done: &Done,
    category: Option<String>,
    is_guess: bool,
    now: Now,
) -> (Vec<News>, Option<Id>) {
    let folder = clankemon_events::project::name(&done.turn.project);
    let task = Task {
        category,
        is_guess,
        was_stubborn: done.was_stubborn,
        closed_ticket: done.closed_ticket,
        // Some dream of many tasks in one folder.
        folder: (!folder.is_empty()).then(|| folder.into()),
        note: None,
        work: Some(diary::work_of(&done.turn)),
    };
    let news = world.finish_task(catalog, &task, now);
    let mut last = None;
    for news in &news {
        if let News::FoundEgg { egg } = news {
            // The folder comes later, once we know if that may be seen. A guess says nothing about your work.
            let note = task.category.as_deref().filter(|_| !is_guess).map(|c| ready_made(c).to_string());
            world.write_origin(*egg, None, note);
            last = Some(*egg);
        }
    }
    (news, last)
}

#[cfg(test)]
mod tests;
