//! The diary, see [`clankemon_core::Entry`]: what it's told about a turn, and what an AI model may read to write a
//! sentence. What the pages say about it is in `home/diary.rs`.

use std::{collections::VecDeque, sync::Arc};

use clankemon_core::{Did, Entry, Form, Id, News, Now, Work, World};
use clankemon_mind::{Story, Turn};
use serde::{Deserialize, Serialize};

use crate::work::Done;

/// How many turns it remembers for the sentences. They're never saved.
const MOST: usize = 40;
/// How much of your first message names a session that has no name.
const NAME: usize = 60;

/// What you want to have written down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Diary {
    #[default]
    Off,
    /// The names of the sessions.
    Sessions,
    /// And a sentence from an AI model.
    Sentences,
}

/// The session of a turn, for the diary.
pub fn work_of(turn: &Turn) -> Work {
    let folder = clankemon_events::project::name(&turn.project);
    Work {
        session: turn.session.clone(),
        title: turn.title.clone().or_else(|| name_from(&turn.started_with)),
        folder: (!folder.is_empty()).then(|| folder.into()),
        turns: 1,
    }
}

/// The start of a message, up to a whole word.
fn name_from(text: &str) -> Option<String> {
    let text = clankemon_events::secrets::remove(text);
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.chars().count() <= NAME {
        return Some(line.into());
    }
    let start: String = line.chars().take(NAME).collect();
    let words = start.rsplit_once(' ').map_or(start.as_str(), |(words, _)| words);
    Some(format!("{words}\u{2026}"))
}

/// The last turns, for as long as the program runs.
#[derive(Default)]
pub struct Recent(VecDeque<(u64, Arc<Done>)>);

impl Recent {
    pub fn add(&mut self, done: &Arc<Done>, now: Now) {
        self.0.push_back((now.ms, done.clone()));
        if self.0.len() > MOST {
            self.0.pop_front();
        }
    }

    pub fn forget(&mut self) {
        self.0.clear();
    }

    /// What there's to read about this news, and whose entry it is.
    pub fn story(&self, news: &News, world: &World) -> Option<(Id, Did, Story)> {
        let (id, what) = match news {
            News::FoundEgg { egg } => (*egg, Did::Found),
            News::LaidEgg { egg, .. } => (*egg, Did::Laid),
            News::Hatched { creature } => (*creature, Did::Hatched),
            News::LevelUp { creature, level } => (*creature, Did::Level(*level)),
            News::Grew { creature, form } => (*creature, Did::Grew(*form)),
            News::DreamCameTrue { creature } => (*creature, Did::DreamCameTrue),
            _ => return None,
        };
        let story = match what {
            Did::Level(_) => self.since(last_level(world, id)),
            Did::Grew(_) => match lines_before(world, id) {
                lines if lines.is_empty() => self.since(last_level(world, id)),
                lines => Story::Lines(lines),
            },
            _ => Story::Turns(self.0.back().map(|(_, done)| done.turn.clone()).into_iter().collect()),
        };
        (!story.is_empty()).then_some((id, what, story))
    }

    fn since(&self, time: u64) -> Story {
        Story::Turns(self.0.iter().filter(|(at, _)| *at > time).map(|(_, done)| done.turn.clone()).collect())
    }
}

fn entries(world: &World, id: Id) -> &[Entry] {
    world.creature(id).map_or(&[], |c| c.diary())
}

/// When it reached the level before the newest one. The newest one is already in there.
fn last_level(world: &World, id: Id) -> u64 {
    let levels = entries(world, id).iter().rev().filter(|e| matches!(e.what, Did::Level(_)));
    levels.map(|e| e.at.ms).nth(1).unwrap_or_default()
}

/// The sentences about the levels that led to its newest form.
fn lines_before(world: &World, id: Id) -> Vec<String> {
    let all = entries(world, id);
    let grew = |e: &Entry| matches!(e.what, Did::Grew(Form::Grown | Form::Last));
    let end = all.iter().rposition(grew).unwrap_or(all.len());
    let start = all[..end].iter().rposition(grew).map_or(0, |i| i + 1);
    let levels = all[start..end].iter().filter(|e| matches!(e.what, Did::Level(_)));
    levels.filter_map(|e| e.line.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::catalog;

    fn turn(title: Option<&str>, text: &str) -> Turn {
        let mut turn = Turn::default();
        (turn.session, turn.project) = ("s".into(), "/code/shop".into());
        (turn.started_with, turn.user) = (text.into(), vec![text.into()]);
        turn.title = title.map(Into::into);
        turn
    }

    fn done(text: &str) -> Arc<Done> {
        Arc::new(Done { turn: turn(None, text), was_stubborn: false, closed_ticket: false })
    }

    #[test]
    fn a_session_without_a_name_has_the_start_of_your_first_message() {
        let work = |title: Option<&str>, text: &str| work_of(&turn(title, text));
        assert_eq!(work(Some("Login"), "fix it").title.as_deref(), Some("Login"));
        assert_eq!(work(None, "\n fix it\nand more").title.as_deref(), Some("fix it"));
        let long = work(None, &"please fix the login page ".repeat(9));
        assert_eq!(long.title.unwrap(), "please fix the login page please fix the login page please\u{2026}");
        assert_eq!(long.folder.as_deref(), Some("shop"));
        assert!(!work(None, "use sk-proj-abcdefghij1234567890").title.unwrap().contains("abcdefghij"));
        assert_eq!(work(None, "").title, None);
    }

    #[test]
    fn a_level_is_only_about_the_turns_since_the_last_one() {
        let catalog = catalog().unwrap();
        let mut world = World::new(7);
        world.keep_diary(true);
        world.choose_starter(&catalog, "tugg", Now { ms: 1, day: 1, minute: 0 });
        let mut recent = Recent::default();
        let mut seen = 0;
        for i in 0..200u64 {
            let now = Now { ms: 1_000 + i, day: 1 + i as i64 / 40, minute: 0 };
            let done = done(&format!("task {i}"));
            recent.add(&done, now);
            let task = clankemon_core::Task { work: Some(work_of(&done.turn)), ..Default::default() };
            for news in world.finish_task(&catalog, &task, now) {
                let Some((id, Did::Level(_), story)) = recent.story(&news, &world) else { continue };
                let Story::Turns(turns) = story else { panic!("{story:?}") };
                let entry = world.creature(id).unwrap().diary().last().unwrap();
                assert_eq!(turns.len() as u32, entry.work[0].turns.min(MOST as u32), "level at turn {i}");
                assert_eq!(turns.last().unwrap().user[0], format!("task {i}"));
                seen += 1;
            }
        }
        assert!(seen > 3, "{seen}");
    }
}
