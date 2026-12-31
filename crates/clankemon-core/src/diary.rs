//! What you were working on when something happened: the diary of a clankemon. It only writes while you've turned that
//! on. It keeps the name of a session and its folder, and never a message.

use serde::{Deserialize, Serialize};

use crate::{Creature, Form, Id, News, Now, World};

/// How many sessions one entry keeps. The ones with the most turns stay.
const MOST: usize = 8;

/// Some turns in one session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Work {
    /// The id that the harness gave it, so that it's still the same one with another name.
    pub session: String,
    /// The name of the session, or how it started.
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    pub turns: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Did {
    /// You found its egg.
    Found,
    /// Its parents had it.
    Laid,
    Hatched,
    Level(u32),
    Grew(Form),
    DreamCameTrue,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub at: Now,
    pub what: Did,
    /// For a level and a new form, everything since the last one. The most turns first.
    #[serde(default)]
    pub work: Vec<Work>,
    /// One sentence about it, if you let an AI model write that.
    #[serde(default)]
    pub line: Option<String>,
}

/// The same session only once, and with its newest name.
fn add(all: &mut Vec<Work>, new: &Work) {
    match all.iter_mut().find(|work| work.session == new.session) {
        Some(work) => {
            work.turns += new.turns;
            work.title = new.title.clone().or(work.title.take());
            work.folder = new.folder.clone().or(work.folder.take());
        }
        None => all.push(new.clone()),
    }
}

fn largest(mut all: Vec<Work>) -> Vec<Work> {
    all.sort_by_key(|work| std::cmp::Reverse(work.turns));
    all.truncate(MOST);
    all
}

impl Creature {
    /// The oldest first.
    pub fn diary(&self) -> &[Entry] {
        &self.diary
    }

    /// Everything since it reached its last form.
    fn work_of_form(&self) -> Vec<Work> {
        let since = self.diary.iter().rposition(|e| matches!(e.what, Did::Grew(_))).map_or(0, |i| i + 1);
        let levels = self.diary[since..].iter().filter(|e| matches!(e.what, Did::Level(_)));
        let mut all = Vec::new();
        for work in levels.flat_map(|e| &e.work).chain(&self.lately) {
            add(&mut all, work);
        }
        all
    }
}

impl World {
    /// Whether it writes. What's already there stays.
    pub fn keep_diary(&mut self, on: bool) {
        self.keeps_diary = on;
        if !on {
            self.last_work = None;
            self.everybody().for_each(|c| c.lately.clear());
        }
    }

    pub fn has_diary(&self) -> bool {
        let eggs = self.eggs.iter().map(|e| &e.inside);
        self.creatures.iter().chain(eggs).any(|c| !c.diary.is_empty())
    }

    /// Everything that it has written so far is gone.
    pub fn forget_diary(&mut self) {
        self.last_work = None;
        self.everybody().for_each(|c| {
            c.diary.clear();
            c.lately.clear();
        });
    }

    /// The sentence for the newest entry of this kind.
    pub fn write_line(&mut self, id: Id, what: Did, line: &str) {
        let entry = self.everybody().find(|c| c.id == id);
        let entry = entry.and_then(|c| c.diary.iter_mut().rev().find(|e| e.what == what));
        if let Some(entry) = entry {
            entry.line = Some(line.trim().to_string()).filter(|line| !line.is_empty());
        }
    }

    /// Your agent finished a turn. Whoever is on your desktop learned from it.
    pub(crate) fn worked(&mut self, work: Option<&Work>) {
        let Some(work) = work.filter(|_| self.keeps_diary) else { return };
        for c in self.creatures.iter_mut().filter(|c| self.companions.contains(&c.id)) {
            add(&mut c.lately, work);
        }
        self.last_work = Some(work.clone());
    }

    /// Writes down what's in the news, and gives them back.
    pub(crate) fn write_down(&mut self, news: Vec<News>, now: Now) -> Vec<News> {
        if !self.keeps_diary {
            return news;
        }
        for news in &news {
            let (id, what) = match news {
                News::FoundEgg { egg } => (*egg, Did::Found),
                News::LaidEgg { egg, .. } => (*egg, Did::Laid),
                News::Hatched { creature } => (*creature, Did::Hatched),
                News::LevelUp { creature, level } => (*creature, Did::Level(*level)),
                News::Grew { creature, form } => (*creature, Did::Grew(*form)),
                News::DreamCameTrue { creature } => (*creature, Did::DreamCameTrue),
                _ => continue,
            };
            let last = self.last_work.clone().map(|work| Work { turns: 1, ..work });
            let Some(c) = self.everybody().find(|c| c.id == id) else { continue };
            let work = match what {
                Did::Level(_) => std::mem::take(&mut c.lately),
                Did::Grew(_) => c.work_of_form(),
                _ => last.into_iter().collect(),
            };
            c.diary.push(Entry { at: now, what, work: largest(work), line: None });
        }
        news
    }

    fn everybody(&mut self) -> impl Iterator<Item = &mut Creature> {
        self.creatures.iter_mut().chain(self.eggs.iter_mut().map(|e| &mut e.inside))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Catalog, Task, testing};

    fn task(session: &str, title: &str) -> Task {
        let work = Work {
            session: session.into(),
            title: Some(title.into()),
            folder: Some("shop".into()),
            turns: 1,
        };
        Task { category: Some("bugs".into()), work: Some(work), ..Task::default() }
    }

    fn at(turn: u32) -> Now {
        let day = i64::from(turn / 40) + 1;
        Now { ms: day as u64 * 86_400_000 + u64::from(turn), day, minute: turn % 40 }
    }

    /// Two sessions take turns, and it grows when it can.
    fn play(world: &mut World, catalog: &Catalog, turns: std::ops::Range<u32>) {
        for turn in turns {
            let (session, title) = if turn % 3 == 0 { ("b", "Docs") } else { ("a", "Fix the login") };
            let mut news = world.turn(catalog, at(turn));
            news.extend(world.finish_task(catalog, &task(session, title), at(turn)));
            for news in news {
                match news {
                    News::ReadyToGrow { creature } => _ = world.grow(creature, at(turn)),
                    News::ReadyToHatch { egg } => _ = world.hatch(catalog, egg, at(turn)),
                    _ => {}
                }
            }
        }
    }

    fn started(keeps: bool) -> (Catalog, World) {
        let (catalog, mut world) = (testing::catalog(), World::new(1));
        world.keep_diary(keeps);
        world.choose_starter(&catalog, "starter-1", at(0));
        (catalog, world)
    }

    #[test]
    fn a_level_knows_every_session_since_the_last_one() {
        let (catalog, mut world) = started(true);
        play(&mut world, &catalog, 0..400);
        let it = &world.creatures()[0];
        let levels: Vec<_> = it.diary().iter().filter(|e| matches!(e.what, Did::Level(_))).collect();
        assert!(levels.len() > 5, "{}", levels.len());
        let of_levels: u32 = levels.iter().flat_map(|e| &e.work).map(|w| w.turns).sum();
        let left: u32 = it.lately.iter().map(|w| w.turns).sum();
        assert_eq!(of_levels + left, it.tasks, "each turn counts once");
        let last = levels.last().unwrap();
        assert_eq!(last.work[0].title.as_deref(), Some("Fix the login"));
        assert!(last.work[0].turns > last.work[1].turns);
        // The new form is about all levels before it.
        let grew = it.diary().iter().find(|e| matches!(e.what, Did::Grew(_))).unwrap();
        assert!(grew.work[0].turns > last.work[0].turns && grew.work.len() == 2);
    }

    #[test]
    fn an_egg_knows_where_it_was_found_and_keeps_it() {
        let (catalog, mut world) = started(true);
        play(&mut world, &catalog, 0..400);
        let found =
            world.creatures().iter().find(|c| c.diary().iter().any(|e| e.what == Did::Found)).unwrap();
        let whats: Vec<_> = found.diary().iter().map(|e| e.what).take(2).collect();
        assert_eq!(whats, [Did::Found, Did::Hatched]);
        assert_eq!(found.diary()[0].work[0].folder.as_deref(), Some("shop"));
        let id = found.id;
        world.write_line(id, Did::Found, " Fixed the login. ");
        assert_eq!(world.creature(id).unwrap().diary()[0].line.as_deref(), Some("Fixed the login."));
        world.forget_diary();
        assert!(!world.has_diary());
    }

    #[test]
    fn without_your_yes_nothing_is_written() {
        let (catalog, mut world) = started(false);
        play(&mut world, &catalog, 0..200);
        assert!(!world.has_diary() && world.creatures().iter().all(|c| c.lately.is_empty()));
        // And what's saved says nothing about it either.
        let saved = serde_json::to_string(&world).unwrap();
        assert!(!saved.contains("Fix the login"));
    }
}
