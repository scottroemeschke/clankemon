//! What each one dreams of. When it comes true while it's on your desktop, it turns into a holo.

use std::{collections::HashMap, sync::LazyLock};

use serde::{Deserialize, Serialize};

use crate::Task;

/// What it dreams of, such as "A day when nothing gets lost". You see that, but not what has to happen.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dream {
    pub of: String,
    pub(crate) wish: Wish,
}

/// What has to happen. `data/dreams.toml` explains each one.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Wish {
    Tasks { many: u32, category: Option<String> },
    Days { many: u32, category: Option<String> },
    Row { many: u32, category: Option<String> },
    Stubborn { many: u32 },
    Mixed { many: u32 },
    Breaks { many: u32 },
    After { first: String, then: String, many: u32 },
    Calm { after: String, without: String, days: u32 },
}

/// How close it is. You never see that.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Progress {
    count: u32,
    /// The last day that counted.
    day: Option<i64>,
    /// What there was already: the kinds of work today, or the folder of the last task.
    seen: Vec<String>,
}

pub(crate) enum Happens<'a> {
    Task(&'a Task),
    Break,
}

static ALL: LazyLock<HashMap<String, Dream>> =
    LazyLock::new(|| toml::from_str(include_str!("../data/dreams.toml")).expect("a test reads this file"));

impl Dream {
    pub fn of(kind: &str) -> Option<&'static Self> {
        ALL.get(kind)
    }
}

impl Wish {
    /// Whether it depends on what your work is about.
    pub fn needs_a_category(&self) -> bool {
        match self {
            Self::Tasks { category, .. } | Self::Days { category, .. } | Self::Row { category, .. } => {
                category.is_some()
            }
            Self::Mixed { .. } | Self::After { .. } | Self::Calm { .. } => true,
            Self::Stubborn { .. } | Self::Breaks { .. } => false,
        }
    }

    /// Says if it just came true.
    pub fn step(&self, p: &mut Progress, happens: &Happens, day: i64) -> bool {
        let is_new_day = p.day != Some(day);
        let category = match happens {
            Happens::Task(task) => task.category.as_deref(),
            Happens::Break => None,
        };
        let fits = |wanted: &Option<String>| match happens {
            Happens::Task(_) => wanted.is_none() || wanted.as_deref() == category,
            Happens::Break => false,
        };
        let count = |p: &mut Progress, counts: bool| {
            if counts {
                p.count += 1;
                p.day = Some(day);
            }
        };
        match (self, happens) {
            (Self::Tasks { many, category }, _) => {
                count(p, fits(category));
                p.count >= *many
            }
            (Self::Days { many, category }, _) => {
                count(p, is_new_day && fits(category));
                p.count >= *many
            }
            (Self::Stubborn { many }, _) => {
                count(p, matches!(happens, Happens::Task(task) if task.was_stubborn));
                p.count >= *many
            }
            (Self::Breaks { many }, _) => {
                count(p, is_new_day && matches!(happens, Happens::Break));
                p.count >= *many
            }
            (_, Happens::Break) => false,
            (Self::Row { many, category: Some(_) }, Happens::Task(_)) if category.is_none() => {
                // We don't know what it was about, so it doesn't break the row either.
                p.count >= *many
            }
            (Self::Row { many, category: Some(wanted) }, Happens::Task(_)) => {
                p.count = if category == Some(wanted) { p.count + 1 } else { 0 };
                p.count >= *many
            }
            (Self::Row { many, category: None }, Happens::Task(task)) => {
                let Some(folder) = &task.folder else { return false };
                p.count = if p.seen.first() == Some(folder) { p.count + 1 } else { 1 };
                p.seen = vec![folder.clone()];
                p.count >= *many
            }
            (Self::Mixed { many }, _) => {
                if is_new_day {
                    (p.day, p.seen) = (Some(day), Vec::new());
                }
                if let Some(category) = category.filter(|c| !p.seen.iter().any(|s| s == c)) {
                    p.seen.push(category.into());
                }
                p.seen.len() >= *many as usize
            }
            (Self::After { first, then, many }, _) => {
                if is_new_day {
                    (p.day, p.seen) = (Some(day), Vec::new());
                }
                let was_first = p.seen.iter().any(|s| s == first);
                if category == Some(then) && was_first && !p.seen.contains(&"done".into()) {
                    p.count += 1;
                    p.seen.push("done".into());
                } else if category == Some(first) && !was_first {
                    p.seen.push(first.clone());
                }
                p.count >= *many
            }
            (Self::Calm { after, without, days }, _) => {
                let is_waiting = p.day.is_some();
                if is_waiting && category == Some(without) {
                    // It starts again. When both are the same, this one is also the new start.
                    *p = Progress::default();
                }
                if p.day.is_none() {
                    if category == Some(after) {
                        p.day = Some(day);
                    }
                } else if is_new_day {
                    // Only days on which you worked count. A holiday isn't calm, it's empty.
                    count(p, true);
                }
                p.count >= *days
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Category;

    fn task(category: &str) -> Task {
        Task { category: Some(category.into()), folder: Some(category.into()), ..Task::default() }
    }

    /// Plays these tasks, one after another, and says at which one it came true.
    fn plays(wish: &str, tasks: &[(i64, Task)]) -> Option<usize> {
        #[derive(Deserialize)]
        struct File {
            wish: Wish,
        }
        let wish = toml::from_str::<File>(&format!("wish = {wish}")).unwrap().wish;
        let mut progress = Progress::default();
        tasks.iter().position(|(day, task)| wish.step(&mut progress, &Happens::Task(task), *day))
    }

    #[test]
    fn every_dream_can_come_true() {
        let categories: Vec<_> = Category::all().into_iter().map(|c| c.id).collect();
        for (kind, dream) in ALL.iter() {
            assert!(!dream.of.ends_with('.') && dream.of.len() < 90, "{kind}: {}", dream.of);
            let known: Vec<&String> = match &dream.wish {
                Wish::Tasks { category, .. } | Wish::Days { category, .. } | Wish::Row { category, .. } => {
                    category.iter().collect()
                }
                Wish::After { first, then, .. } => vec![first, then],
                Wish::Calm { after, without, .. } => vec![after, without],
                _ => vec![],
            };
            assert!(known.iter().all(|c| categories.contains(c)), "{kind}: {known:?}");
            // Somebody who does each kind of work twice a day gets there in four weeks.
            let mut progress = Progress::default();
            let mut is_true = false;
            for day in 0..28 {
                is_true |= dream.wish.step(&mut progress, &Happens::Break, day);
                for category in categories.iter().chain(&categories) {
                    let folder = Some("shop".to_string());
                    let one = Task { was_stubborn: true, folder, ..task(category) };
                    // For the calm ones: the other kind only comes in the first week.
                    let is_loud =
                        matches!(&dream.wish, Wish::Calm { without, .. } if without == category && day > 7);
                    // For the rows: one day with nothing else.
                    let is_wanted =
                        matches!(&dream.wish, Wish::Row { category: Some(c), .. } if c == category);
                    for _ in 0..if is_wanted { 20 } else { 1 } {
                        is_true |= !is_loud && dream.wish.step(&mut progress, &Happens::Task(&one), day);
                    }
                }
            }
            assert!(is_true, "{kind} waits forever: {:?}", dream.wish);
        }
    }

    #[test]
    fn a_row_ends_with_something_else() {
        let row = [(1, task("bugs")), (1, task("bugs")), (1, task("product")), (2, task("bugs"))];
        assert_eq!(plays("{ row = { many = 2, category = \"bugs\" } }", &row), Some(1));
        assert_eq!(plays("{ row = { many = 3, category = \"bugs\" } }", &row), None);
        assert_eq!(plays("{ row = { many = 2 } }", &row), Some(1));
        let unknown = [(1, task("bugs")), (1, Task::default()), (1, task("bugs"))];
        assert_eq!(plays("{ row = { many = 2, category = \"bugs\" } }", &unknown), Some(2));
    }

    #[test]
    fn days_and_the_order_count() {
        let days = [(1, task("bugs")), (1, task("bugs")), (3, task("bugs"))];
        assert_eq!(plays("{ days = { many = 2, category = \"bugs\" } }", &days), Some(2));
        let wish = "{ after = { first = \"product\", then = \"bugs\", many = 1 } }";
        assert_eq!(plays(wish, &[(1, task("bugs")), (1, task("product")), (2, task("bugs"))]), None);
        assert_eq!(plays(wish, &[(1, task("product")), (1, task("bugs"))]), Some(1));
        let mixed = [(1, task("bugs")), (1, task("product")), (2, task("testing")), (2, task("bugs"))];
        assert_eq!(plays("{ mixed = { many = 3 } }", &mixed), None);
        assert_eq!(plays("{ mixed = { many = 2 } }", &mixed), Some(1));
    }

    #[test]
    fn calm_starts_again_after_a_storm() {
        let wish = "{ calm = { after = \"releases-and-deployments\", without = \"bugs\", days = 2 } }";
        let release = || task("releases-and-deployments");
        let other = || task("product");
        assert_eq!(plays(wish, &[(5, release()), (5, other()), (8, other()), (9, other())]), Some(3));
        assert_eq!(plays(wish, &[(5, release()), (8, other()), (9, task("bugs")), (10, other())]), None);
        let same = "{ calm = { after = \"incidents\", without = \"incidents\", days = 2 } }";
        let again =
            [(1, task("incidents")), (2, other()), (3, task("incidents")), (4, other()), (5, other())];
        assert_eq!(plays(same, &again), Some(4));
    }
}
