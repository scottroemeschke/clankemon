//! What two that are together are to each other, in five ranks. After the last one, there's an egg.

use std::{collections::HashMap, sync::LazyLock};

use serde::Deserialize;

use crate::Species;

pub const RANKS: usize = 5;

type Ranks = [String; RANKS];

#[derive(Deserialize)]
struct File {
    anybody: Ranks,
    couples: HashMap<String, Ranks>,
}

/// How to write more of them is at the top of the file.
static ALL: LazyLock<File> =
    LazyLock::new(|| toml::from_str(include_str!("../data/romance.toml")).expect("a test reads this file"));

/// Two kinds have ranks of their own. Hybrids, and couples that are still too new, have the general ones.
pub fn ranks(a: &Species, b: &Species) -> &'static Ranks {
    own_ranks(a, b).unwrap_or(&ALL.anybody)
}

pub fn own_ranks(a: &Species, b: &Species) -> Option<&'static Ranks> {
    if a.is_hybrid() || b.is_hybrid() {
        return None;
    }
    ALL.couples.get(&Species::of(a.kinds()[0], b.kinds()[0]).to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_rank_is_short_and_there_only_once() {
        let mut seen = HashSet::new();
        for rank in ALL.couples.values().chain([&ALL.anybody]).flatten() {
            assert!(rank.chars().count() <= 28 && !rank.ends_with('.'), "{rank}");
            assert!(seen.insert(rank.to_lowercase()), "`{rank}` is there twice");
        }
    }

    #[test]
    fn the_order_of_the_two_doesnt_matter() {
        for couple in ALL.couples.keys() {
            let both = Species::from(couple.clone());
            assert_eq!(&both.to_string(), couple, "the names have to be sorted");
            let [a, b] = both.kinds().map(Species::pure);
            assert_eq!(own_ranks(&a, &b), own_ranks(&b, &a));
            assert!(own_ranks(&a, &b).is_some());
            assert_eq!(ranks(&both, &a), &ALL.anybody);
        }
    }
}
