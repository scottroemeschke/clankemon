//! The rare traits: a hat, a cloud or stripes. One in three clankemon has one.

use std::{collections::HashMap, sync::LazyLock};

use serde::Deserialize;

use crate::{Species, random::Random};

/// How many can have at least one, and two.
const ONE: f64 = 1.0 / 3.0;
const TWO: f64 = 1.0 / 10.0;
/// For each trait of a parent.
const INHERITED: f64 = 1.0 / 4.0;
const MOST: usize = 2;

/// Only what it is. Showing it is up to the window.
#[derive(Debug, Deserialize)]
pub struct Trait {
    pub id: String,
    pub name: String,
    pub group: String,
    /// What you see.
    pub see: String,
    /// We can't show it yet, so nobody gets it.
    #[serde(default)]
    pub is_later: bool,
    /// The part of the body that it can't do without, such as "feet".
    #[serde(default)]
    needs: Option<String>,
    /// They never meet in one clankemon. It's enough when one of the two says so.
    #[serde(default)]
    opposites: Vec<String>,
}

static ALL: LazyLock<Vec<Trait>> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct File {
        r#trait: Vec<Trait>,
    }
    toml::from_str::<File>(include_str!("../data/traits.toml")).expect("a test reads this file").r#trait
});

/// Who doesn't have a part of the body in one of its forms, by the name of the part.
static WITHOUT: LazyLock<HashMap<String, Vec<String>>> =
    LazyLock::new(|| toml::from_str(include_str!("../data/bodies.toml")).expect("a test reads this file"));

impl Trait {
    pub fn all() -> &'static [Self] {
        &ALL
    }

    pub fn get(id: &str) -> Option<&'static Self> {
        ALL.iter().find(|t| t.id == id)
    }

    pub fn is_opposite_of(&self, other: &Self) -> bool {
        self.opposites.contains(&other.id) || other.opposites.contains(&self.id)
    }

    /// Whether this kind, or this child, has the body for it. A snake can't wear socks.
    pub fn fits(&self, species: &Species) -> bool {
        let without = self.needs.as_ref().and_then(|part| WITHOUT.get(part));
        without.is_none_or(|ids| !ids.contains(&species.to_string()))
    }
}

/// `inherited` are all traits of the parents. Those come first, and then the normal odds.
pub(crate) fn roll<'a>(
    species: &Species,
    inherited: impl Iterator<Item = &'a String>,
    random: &mut Random,
) -> Vec<String> {
    let mut found: Vec<&Trait> = Vec::new();
    let fits = |found: &[&Trait], new: &Trait| {
        found.len() < MOST
            && new.fits(species)
            && found.iter().all(|t| t.id != new.id && !t.is_opposite_of(new))
    };
    for t in inherited.filter_map(|id| Trait::get(id)) {
        if random.chance(INHERITED) && fits(&found, t) {
            found.push(t);
        }
    }
    let dice = random.fraction();
    let new = usize::from(dice < ONE) + usize::from(dice < TWO);
    for _ in 0..new.min(MOST - found.len()) {
        // What doesn't fit is rolled again.
        let left: Vec<_> = ALL.iter().filter(|t| !t.is_later && fits(&found, t)).collect();
        found.extend(random.pick(&left).copied());
    }
    found.into_iter().map(|t| t.id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn there_are_208_and_their_opposites_exist() {
        assert_eq!(ALL.len(), 208);
        assert_eq!(ALL.iter().filter(|t| t.is_later).count(), 20);
        assert_eq!(ALL.iter().map(|t| &t.id).collect::<HashSet<_>>().len(), 208);
        for t in ALL.iter() {
            assert!(!t.name.is_empty() && !t.group.is_empty() && !t.see.is_empty(), "{t:?}");
            assert!(!t.is_opposite_of(t), "{} is its own opposite", t.id);
            assert!(t.needs.as_ref().is_none_or(|part| WITHOUT.contains_key(part)), "{t:?}");
            for other in &t.opposites {
                assert!(Trait::get(other).is_some(), "{} has an unknown opposite, {other}", t.id);
            }
        }
        let [giant, tiny] = ["giant", "tiny"].map(|id| Trait::get(id).unwrap());
        assert!(giant.is_opposite_of(tiny) && tiny.is_opposite_of(giant));
    }

    #[test]
    fn one_in_three_has_a_trait_and_one_in_ten_has_two() {
        let mut random = Random::new(1);
        let mut counts = [0; 3];
        for _ in 0..30_000 {
            counts[roll(&Species::from("tugg".to_string()), [].iter(), &mut random).len()] += 1;
        }
        assert!((19_500..20_500).contains(&counts[0]), "{counts:?}");
        assert!((2_800..3_200).contains(&counts[2]), "{counts:?}");
    }

    #[test]
    fn a_snake_gets_no_socks() {
        let [coilo, tugg] = ["coilo", "tugg"].map(|id| Species::from(id.to_string()));
        let parents: Vec<String> = ["socks", "roller"].map(String::from).into();
        let mut random = Random::new(3);
        let mut count = |species: &Species| {
            let all = (0..2_000).flat_map(|_| roll(species, parents.iter(), &mut random)).collect::<Vec<_>>();
            all.iter().filter(|id| parents.contains(id)).count()
        };
        assert_eq!(count(&coilo), 0);
        assert!(count(&tugg) > 800);
    }

    #[test]
    fn opposites_never_meet_and_nobody_has_three() {
        let parents: Vec<String> = ["giant", "loud", "tiny", "silent"].map(String::from).into();
        let mut random = Random::new(2);
        let mut giants = 0;
        for _ in 0..20_000 {
            let traits: Vec<_> = roll(&Species::from("tugg".to_string()), parents.iter(), &mut random)
                .iter()
                .map(|id| Trait::get(id).unwrap())
                .collect();
            assert!(traits.len() <= 2);
            if let [a, b] = traits[..] {
                assert!(a.id != b.id && !a.is_opposite_of(b), "{} and {}", a.id, b.id);
            }
            giants += u32::from(traits.iter().any(|t| t.id == "giant"));
        }
        assert!((4_800..5_300).contains(&giants), "a quarter, and a few by chance: {giants}");
    }
}
