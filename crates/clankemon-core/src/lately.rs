//! What happened lately, and what you haven't looked at yet. Only facts are saved, so the window can say it in
//! its own words.

use std::cmp::Reverse;

use serde::{Deserialize, Deserializer, Serialize};

use crate::{Catalog, Creature, Form, How, Id, Now, World};

/// Older ones are forgotten. The window shows four.
const MOST: usize = 30;
/// After this many days, something isn't new anymore, even if you never looked.
const NEW_FOR: i64 = 7;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub at: Now,
    /// An egg and what hatches from it have the same one.
    pub who: Id,
    pub what: Happened,
    /// You closed its card, or opened the page of who it's about.
    #[serde(default)]
    pub is_seen: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Happened {
    /// Your first one.
    Chosen,
    /// You found an egg.
    Found,
    /// The two on your desktop had an egg.
    Laid,
    Hatched {
        /// The id of the category that's complete since then.
        #[serde(default)]
        completes: Option<String>,
        /// It was the last kind that was missing.
        #[serde(default)]
        completes_all: bool,
    },
    Grew(Form),
    DreamCameTrue,
}

impl Happened {
    /// If it gets a golden card. The others are only in the list.
    pub fn is_big(&self) -> bool {
        matches!(self, Self::Hatched { .. } | Self::Grew(_) | Self::DreamCameTrue)
    }
}

/// When it reached a form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grew {
    pub form: Form,
    /// The local day, counted from 1970.
    pub day: i64,
}

/// Before December 26, 2026, that was one of many things that a clankemon remembered. The others are gone.
pub(crate) fn read_grew<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Grew>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        New(Grew),
        Old { day: i64, what: OldGrew },
        Other(serde::de::IgnoredAny),
    }
    #[derive(Deserialize)]
    struct OldGrew {
        grew: Form,
    }
    let saved = Vec::<Saved>::deserialize(from)?;
    Ok(saved
        .into_iter()
        .filter_map(|s| match s {
            Saved::New(grew) => Some(grew),
            Saved::Old { day, what } => Some(Grew { form: what.grew, day }),
            Saved::Other(_) => None,
        })
        .collect())
}

impl World {
    /// The newest first.
    pub fn lately(&self) -> impl Iterator<Item = &Moment> {
        self.lately.iter().rev()
    }

    /// The newest big moment of the last week that you haven't looked at.
    pub fn new_moment(&self, now: Now) -> Option<&Moment> {
        self.lately().find(|m| m.what.is_big() && !m.is_seen && now.day - m.at.day < NEW_FOR)
    }

    /// You closed the card of the newest moment.
    pub fn close_moment(&mut self, now: Now) {
        let Some(closed) = self.new_moment(now).cloned() else { return };
        for m in self.lately.iter_mut().filter(|m| **m == closed) {
            m.is_seen = true;
        }
    }

    /// You opened its page, so nothing about it is new anymore. Says if anything was.
    pub fn look_at(&mut self, id: Id) -> bool {
        let mut was_new = false;
        for m in self.lately.iter_mut().filter(|m| m.who == id && !m.is_seen) {
            (m.is_seen, was_new) = (true, true);
        }
        for c in self.creatures.iter_mut().filter(|c| c.id == id && c.is_new) {
            (c.is_new, was_new) = (false, true);
        }
        was_new
    }

    pub(crate) fn happened(&mut self, who: Id, what: Happened, now: Now) {
        // What's only for the list has nothing to look at.
        let is_seen = !what.is_big();
        self.lately.push(Moment { at: now, who, what, is_seen });
        self.lately.drain(..self.lately.len().saturating_sub(MOST));
    }

    /// A world from before this list existed gets it from what else we know.
    pub(crate) fn fill_lately(&mut self) {
        if !self.lately.is_empty() {
            return;
        }
        let seen = |at, who, what| Moment { at, who, what, is_seen: true };
        // At some time of that day.
        let on = |day| Now { ms: 0, day, minute: 720 };
        let mut all = Vec::new();
        let life = |c: &Creature, all: &mut Vec<Moment>| {
            let chosen = c.origin.how == How::Chosen;
            if let Some(at) = c.hatched {
                let hatched = Happened::Hatched { completes: None, completes_all: false };
                all.push(seen(at, c.id, if chosen { Happened::Chosen } else { hatched }));
            }
            all.extend(c.grew.iter().map(|g| seen(on(g.day), c.id, Happened::Grew(g.form))));
            all.extend(c.dream_came_true.map(|day| seen(on(day), c.id, Happened::DreamCameTrue)));
        };
        self.creatures.iter().for_each(|c| life(c, &mut all));
        for egg in &self.eggs {
            let what = if egg.is_bred() { Happened::Laid } else { Happened::Found };
            all.push(seen(egg.inside.origin.at, egg.id(), what));
        }
        all.sort_by_key(|m| Reverse((m.at.day, m.at.minute)));
        all.truncate(MOST);
        all.reverse();
        self.lately = all;
    }

    /// If every kind has hatched.
    pub(crate) fn has_all(&self, catalog: &Catalog) -> bool {
        catalog.kinds.iter().all(|k| self.creatures.iter().any(|c| c.species.is_pure(&k.id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(day: i64) -> Now {
        Now { ms: day as u64 * 86_400_000, day, minute: 0 }
    }

    #[test]
    fn a_big_moment_is_new_until_you_look() {
        let mut world = World::new(1);
        let hatched = |id| (Id(id), Happened::Hatched { completes: None, completes_all: false });
        for (who, what) in [(Id(1), Happened::Chosen), hatched(2), hatched(3), (Id(4), Happened::Found)] {
            world.happened(who, what, on(10));
        }
        assert_eq!(world.lately().map(|m| m.who.0).collect::<Vec<_>>(), [4, 3, 2, 1]);
        assert_eq!(world.new_moment(on(10)).unwrap().who, Id(3));
        world.close_moment(on(10));
        assert_eq!(world.new_moment(on(16)).unwrap().who, Id(2), "the one before is still new");
        assert_eq!(world.new_moment(on(17)), None, "not forever");
        assert!(world.look_at(Id(2)) && !world.look_at(Id(2)));
        assert_eq!(world.new_moment(on(10)), None);
        for i in 0..100 {
            world.happened(Id(i), Happened::Found, on(11));
        }
        assert_eq!(world.lately().count(), MOST);
    }

    #[test]
    fn an_old_one_keeps_the_days_on_which_it_grew() {
        #[derive(Deserialize)]
        struct Old {
            #[serde(deserialize_with = "read_grew")]
            memories: Vec<Grew>,
        }
        let old = r#"{"memories":[{"day":3,"what":{"tasks":10}},{"day":5,"what":{"grew":"grown"}},
            {"day":6,"what":"solved"},{"day":9,"what":{"grew":"last"}},{"form":"last","day":10}]}"#;
        let grew = |form, day| Grew { form, day };
        assert_eq!(
            serde_json::from_str::<Old>(old).unwrap().memories,
            [grew(Form::Grown, 5), grew(Form::Last, 9), grew(Form::Last, 10)]
        );
    }
}
