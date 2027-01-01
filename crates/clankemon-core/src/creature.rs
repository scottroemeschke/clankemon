use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Dream, Grew, Rarity, Species, dream, lately::read_grew, random::Random};

/// An egg and what hatches from it have the same one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Id(pub u64);

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The time, from whoever has a clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Now {
    /// Since 1970.
    pub ms: u64,
    /// The local day: how many midnights since 1970. All daily limits follow it.
    pub day: i64,
    /// Minutes since local midnight.
    pub minute: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    #[default]
    Baby,
    Grown,
    Last,
}

impl Form {
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Baby => Some(Self::Grown),
            Self::Grown => Some(Self::Last),
            Self::Last => None,
        }
    }

    /// The level that it needs for this form.
    pub fn level(self) -> u32 {
        match self {
            Self::Baby => 1,
            Self::Grown => 10,
            Self::Last => 25,
        }
    }
}

/// Nobody gets further than this. With 50 turns a day, it would take about 50 years.
pub(crate) const MOST_LEVELS: u32 = 9_999;

/// Each level needs more than the one before, until it has its last form. After that, each needs the same, so that
/// there's always a next one that isn't far away.
const LATER: f64 = 250.0;

/// All experience that a level needs, counted from the egg.
pub fn xp_for(level: u32) -> f64 {
    let last = Form::Last.level();
    let growing = f64::from(level.min(last));
    let later = f64::from(level.min(MOST_LEVELS).saturating_sub(last));
    if level <= 1 { 0.0 } else { 5.0 * growing.powi(2) + LATER * later }
}

fn level_at(xp: f64) -> u32 {
    let last = Form::Last.level();
    let later = xp - xp_for(last);
    let level =
        if later < 0.0 { (xp / 5.0).sqrt() as u32 } else { last.saturating_add((later / LATER) as u32) };
    level.clamp(1, MOST_LEVELS)
}

/// How somebody got it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// The starter from the first day.
    Chosen,
    /// Found in the category of its kind.
    Found,
    /// Found in a category that was already complete, so somebody from another one is inside. Until it hatches, you
    /// can see that. Afterwards, nobody needs to know.
    Special,
    /// The egg of another starter.
    Starter,
    Bred {
        parents: [Id; 2],
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    pub how: How,
    pub at: Now,
    /// What you were working on. For a special one, that's not the category of its kind.
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    /// "while tracing a slow request"
    #[serde(default)]
    pub note: Option<String>,
}

/// The seven parts of an egg, in the order of [`Shell::PARTS`]. Each one is the id of the kind that it looks like.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shell(pub [String; 7]);

impl Shell {
    pub const PARTS: [&str; 7] =
        ["shape", "size", "colors", "pattern", "surface", "something on it", "effect"];

    pub(crate) fn of(kind: &str) -> Self {
        Self(std::array::from_fn(|_| kind.into()))
    }

    /// At least two parts come from each of them.
    pub(crate) fn mix(&self, other: &Self, random: &mut Random) -> Self {
        loop {
            let from_other: [bool; 7] = std::array::from_fn(|_| random.chance(0.5));
            if (2..=5).contains(&from_other.iter().filter(|x| **x).count()) {
                let part = |i: usize| if from_other[i] { &other.0[i] } else { &self.0[i] };
                return Self(std::array::from_fn(|i| part(i).clone()));
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Creature {
    pub id: Id,
    pub species: Species,
    /// The name that you gave it.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub xp: f64,
    #[serde(default)]
    pub form: Form,
    /// It wants to grow, and waits until you can see it.
    #[serde(default)]
    pub is_ready_to_grow: bool,
    /// You'd rather see it like this. It's always a form that it has already reached.
    #[serde(default)]
    pub(crate) looks_like: Option<Form>,
    /// Compared with its kind: from 0.85 to 1.15.
    pub height: f32,
    pub weight: f32,
    /// The ids of its rare traits, at most two.
    #[serde(default)]
    pub traits: Vec<String>,
    #[serde(default)]
    pub has_rare_colors: bool,
    /// The egg that it came from.
    pub shell: Shell,
    pub origin: Origin,
    #[serde(default)]
    pub hatched: Option<Now>,
    /// How many tasks you finished while it was on your desktop.
    #[serde(default)]
    pub tasks: u32,
    /// When it reached its forms.
    #[serde(default, alias = "memories", deserialize_with = "read_grew")]
    pub grew: Vec<Grew>,
    /// It hatched, and you haven't opened its page yet.
    #[serde(default)]
    pub is_new: bool,
    /// What you were working on when something happened, the oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) diary: Vec<crate::Entry>,
    /// Since its last level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) lately: Vec<crate::Work>,
    /// How close its [dream](Self::dream) is.
    #[serde(default)]
    pub(crate) wish: dream::Progress,
    /// The local day, counted from 1970. Since then, it's a holo.
    #[serde(default)]
    pub dream_came_true: Option<i64>,
}

impl Creature {
    pub fn level(&self) -> u32 {
        level_at(self.xp)
    }

    /// Babies only dream of food. Children that you bred have their own one, such as `clay+tugg`.
    pub fn dream(&self) -> Option<&'static Dream> {
        if self.form == Form::Baby { None } else { Dream::of(&self.species.to_string()) }
    }

    /// The form that you see.
    pub fn look(&self) -> Form {
        self.looks_like.unwrap_or(self.form)
    }

    /// It has the level for its next form, so it gets it soon.
    pub fn will_grow(&self) -> bool {
        self.form.next().is_some_and(|form| self.level() >= form.level())
    }

    /// How far it is on the way to its next form, from 0 to 1. With its last one, it's the way to its next level, and
    /// `None` if there's none.
    pub fn progress(&self) -> Option<f32> {
        let level = self.level();
        let [from, to] = match self.form.next() {
            Some(next) => [self.form.level(), next.level()],
            None if level < MOST_LEVELS => [level, level + 1],
            None => return None,
        }
        .map(xp_for);
        Some(((self.xp - from) / (to - from)).clamp(0.0, 1.0) as f32)
    }

    pub fn is_holo(&self) -> bool {
        self.dream_came_true.is_some()
    }

    pub fn parents(&self) -> Option<[Id; 2]> {
        match self.origin.how {
            How::Bred { parents } => Some(parents),
            _ => None,
        }
    }

    /// Parents, children and siblings, also when they only share one parent.
    pub fn is_related_to(&self, other: &Self) -> bool {
        let [mine, theirs] = [self, other].map(|c| c.parents().unwrap_or([c.id; 2]));
        mine.contains(&other.id) || theirs.contains(&self.id) || mine.iter().any(|p| theirs.contains(p))
    }
}

/// Everything about what's inside is decided when you find it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Egg {
    /// Don't show it before it hatches: the hints and the shell say enough.
    pub inside: Creature,
    #[serde(default)]
    pub turns: u32,
    /// How many turns it takes until it hatches.
    pub needs: u32,
}

impl Egg {
    pub(crate) fn new(inside: Creature, rarity: Rarity) -> Self {
        let needs = match (inside.origin.how, rarity) {
            (How::Bred { .. }, _) => 25,
            (_, Rarity::Common) => 15,
            (_, Rarity::Rare) => 25,
            (_, Rarity::Starter) => 40,
        };
        Self { inside, turns: 0, needs }
    }

    pub fn id(&self) -> Id {
        self.inside.id
    }

    /// From 0 to 1. Its look follows this.
    pub fn progress(&self) -> f32 {
        self.turns as f32 / self.needs as f32
    }

    /// It hatches as soon as you can see it.
    pub fn is_ready(&self) -> bool {
        self.turns >= self.needs
    }

    /// How many of its three hints you've got: at 25, 50 and 75%.
    pub fn hints(&self) -> u32 {
        (self.turns * 4 / self.needs).min(3)
    }

    /// Only these fill the three places for eggs that wait.
    pub(crate) fn needs_a_place(&self) -> bool {
        matches!(self.inside.origin.how, How::Found | How::Special)
    }

    pub fn is_special(&self) -> bool {
        self.inside.origin.how == How::Special
    }

    pub fn is_bred(&self) -> bool {
        matches!(self.inside.origin.how, How::Bred { .. })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn a_shell_has_at_least_two_parts_from_each_parent_and_112_looks() {
        let mut random = Random::new(1);
        let (a, b) = (Shell::of("a"), Shell::of("b"));
        let looks: HashSet<_> = (0..5_000).map(|_| a.mix(&b, &mut random).0).collect();
        assert_eq!(looks.len(), 112);
        assert!(looks.iter().all(|l| (2..=5).contains(&l.iter().filter(|p| *p == "a").count())));
    }

    #[test]
    fn a_level_needs_more_than_the_one_before_until_25_and_then_always_the_same() {
        assert_eq!([1, 2, 10, 25, 26, 50].map(xp_for), [0.0, 20.0, 500.0, 3_125.0, 3_375.0, 9_375.0]);
        for level in 2..=MOST_LEVELS {
            let needs = xp_for(level);
            assert_eq!([level_at(needs - 0.1), level_at(needs)], [level - 1, level]);
        }
        assert_eq!([0.0, 19.0, 1e9, f64::MAX].map(level_at), [1, 1, MOST_LEVELS, MOST_LEVELS]);
        // Nobody loses a level that they had before, when each one still needed more.
        assert!((1..500).all(|level| level_at(5.0 * f64::from(level).powi(2)) >= level));
    }
}
