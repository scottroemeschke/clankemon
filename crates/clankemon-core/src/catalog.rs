//! What there is to find: the categories of work, and the kinds of clankemon.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::Species;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Category {
    /// For the save file and the AI model, such as `code-review`.
    pub id: String,
    pub name: String,
    pub group: String,
    /// What counts, in words. The AI model reads this.
    pub meaning: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Common,
    Rare,
    Starter,
}

/// One kind of clankemon. The drawings are in `clankemon-art`, under the same id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kind {
    pub id: String,
    /// The name of its baby, such as Lugg.
    pub baby_name: String,
    /// The name of the grown-up, such as Lugger. It also stands for the whole kind.
    pub name: String,
    /// The name of its last form, such as Luggernaut.
    pub last_name: String,
    /// The id of its category. Starters have none.
    #[serde(default)]
    pub category: Option<String>,
    pub rarity: Rarity,
    /// One sentence about it.
    pub what: String,
    pub animals: String,
    pub element: String,
    /// One or two, such as `gentle` and `musical`. They decide how well two of them get along.
    pub tones: Vec<String>,
    pub cm: f32,
    pub kg: f32,
    /// What its egg says at 25, 50 and 75%. Without them, there are general ones.
    #[serde(default)]
    pub hints: Vec<String>,
    /// It already has the better drawing and movements, so you find it more often.
    #[serde(default)]
    pub is_refined: bool,
}

/// Who can have a child with whom. It opens step by step, because each pair needs its own drawings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Breeding {
    #[default]
    Nobody,
    /// The two of a category, and the starters with each other.
    SameCategory,
    /// All of a group, and the starters with everybody.
    SameGroup,
    Everybody,
}

/// Everything there is to find.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub categories: Vec<Category>,
    pub kinds: Vec<Kind>,
    #[serde(default)]
    pub breeding: Breeding,
    /// What the eggs of children say at 25, 50 and 75%, such as those of `clay+tugg`. A child without its own hints
    /// has those of its parents.
    #[serde(default)]
    pub child_hints: BTreeMap<String, Vec<String>>,
}

/// How well the tones of two clankemon fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harmony {
    Alike,
    Different,
    Opposite,
}

impl Harmony {
    /// How many turns they need together, until they have an egg.
    pub fn turns(self) -> u32 {
        match self {
            Self::Alike => 60,
            Self::Different => 90,
            Self::Opposite => 120,
        }
    }
}

/// Of the 30 tones, these don't fit at all.
const OPPOSITES: [(&str, &str); 18] = [
    ("gentle", "warlike"),
    ("gentle", "dangerous"),
    ("calm", "stormy"),
    ("calm", "wild"),
    ("calm", "dramatic"),
    ("elegant", "wild"),
    ("sleepy", "sporty"),
    ("sleepy", "stormy"),
    ("cheerful", "melancholic"),
    ("cheerful", "grumpy"),
    ("cheerful", "spooky"),
    ("royal", "rebellious"),
    ("ancient", "futuristic"),
    ("funny", "melancholic"),
    ("heroic", "sneaky"),
    ("glamorous", "sneaky"),
    ("romantic", "grumpy"),
    ("dreamy", "warlike"),
];

impl Category {
    /// The 49 from `data/categories.toml`, in the order of the book.
    pub fn all() -> Vec<Self> {
        #[derive(Deserialize)]
        struct File {
            category: Vec<Category>,
        }
        toml::from_str::<File>(include_str!("../data/categories.toml"))
            .expect("a test reads this file")
            .category
    }
}

impl Catalog {
    /// These kinds in our categories. Nobody can breed until you change `breeding`.
    pub fn new(kinds: Vec<Kind>) -> Self {
        Self {
            categories: Category::all(),
            kinds,
            breeding: Breeding::default(),
            child_hints: BTreeMap::new(),
        }
    }

    pub fn kind(&self, id: &str) -> Option<&Kind> {
        self.kinds.iter().find(|k| k.id == id)
    }

    pub fn category(&self, id: &str) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }

    /// All kinds of a category that are drawn: two to four, and at least one of them is rare.
    pub fn kinds_of<'a>(&'a self, category: &'a str) -> impl Iterator<Item = &'a Kind> {
        self.kinds.iter().filter(move |k| k.category.as_deref() == Some(category))
    }

    pub fn starters(&self) -> impl Iterator<Item = &Kind> {
        self.kinds.iter().filter(|k| k.rarity == Rarity::Starter)
    }

    /// What's wrong with it, one sentence each. The rules can live with all of them, but somebody should fix them.
    pub fn mistakes(&self) -> Vec<String> {
        let mut mistakes = Vec::new();
        let kinds = self.kinds.iter().map(|k| ("clankemon", &k.id));
        let mut seen = HashSet::new();
        for (what, id) in kinds.chain(self.categories.iter().map(|c| ("category", &c.id))) {
            if !seen.insert((what, id)) {
                mistakes.push(format!("There are two of the {what} `{id}`."));
            }
        }
        for Kind { id, category, rarity, .. } in &self.kinds {
            if id.is_empty() || id.contains('+') {
                mistakes.push(format!("`{id}` can't be an id: hybrids are written with a +."));
            }
            match category {
                None if *rarity != Rarity::Starter => mistakes.push(format!("`{id}` has no category.")),
                Some(_) if *rarity == Rarity::Starter => {
                    mistakes.push(format!("`{id}` is a starter, so it can't have a category."));
                }
                Some(c) if self.category(c).is_none() => {
                    mistakes.push(format!("`{id}` is in the category `{c}`, which doesn't exist."));
                }
                _ => {}
            }
        }
        for Category { id, .. } in &self.categories {
            for (rarity, word) in [(Rarity::Common, "common"), (Rarity::Rare, "rare")] {
                if !self.kinds_of(id).any(|k| k.rarity == rarity) {
                    mistakes.push(format!("The category `{id}` has no {word} clankemon."));
                }
            }
        }
        if self.starters().next().is_none() {
            mistakes.push("There's no starter.".into());
        }
        mistakes
    }

    /// If two of these can have a child, now or later. Each child that they could have needs its own drawings,
    /// so one that's missing is enough for a no.
    pub fn is_open_for(&self, a: &Species, b: &Species) -> bool {
        let open = |a: &str, b: &str| {
            if self.breeding == Breeding::Everybody || a == b {
                return true;
            }
            let (Some(a), Some(b)) = (self.kind(a), self.kind(b)) else { return false };
            self.are_open(a, b)
        };
        self.breeding != Breeding::Nobody && a.kinds().iter().all(|a| b.kinds().iter().all(|b| open(a, b)))
    }

    fn are_open(&self, a: &Kind, b: &Kind) -> bool {
        let starters = [a, b].iter().filter(|k| k.rarity == Rarity::Starter).count();
        let group = |k: &Kind| self.category(k.category.as_ref()?).map(|c| c.group.as_str());
        match self.breeding {
            Breeding::Nobody => false,
            Breeding::SameCategory => {
                starters == 2 || (starters == 0 && a.category.is_some() && a.category == b.category)
            }
            Breeding::SameGroup => starters > 0 || (group(a).is_some() && group(a) == group(b)),
            Breeding::Everybody => true,
        }
    }

    /// Every two kinds that can have a child, in the order of the kinds. It takes a moment once everybody can,
    /// so keep it.
    pub fn pairs(&self) -> Vec<(&Kind, &Kind)> {
        let all = self.kinds.iter().enumerate();
        all.flat_map(|(i, a)| self.kinds[i + 1..].iter().map(move |b| (a, b)))
            .filter(|(a, b)| self.are_open(a, b))
            .collect()
    }

    pub fn harmony(&self, a: &Species, b: &Species) -> Harmony {
        let [a, b] = [self.tones(a), self.tones(b)];
        let any = |fits: &dyn Fn(&str, &str) -> bool| a.iter().any(|x| b.iter().any(|y| fits(x, y)));
        if any(&|x, y| x == y) {
            Harmony::Alike
        } else if any(&|x, y| OPPOSITES.contains(&(x, y)) || OPPOSITES.contains(&(y, x))) {
            Harmony::Opposite
        } else {
            Harmony::Different
        }
    }

    /// A hybrid has the major tone of each of its kinds.
    fn tones(&self, species: &Species) -> Vec<&str> {
        let most = if species.is_hybrid() { 1 } else { usize::MAX };
        let kinds = species.kinds().into_iter().filter_map(|id| self.kind(id));
        kinds.flat_map(|k| k.tones.iter().take(most).map(String::as_str)).collect()
    }

    /// What an egg says at 25, 50 and 75%, with `number` from 1 to 3. For a hybrid without its own hints, both of its
    /// kinds get a turn.
    pub fn hint(&self, species: &Species, number: u32) -> String {
        let of_child = self.child_hints.get(&species.to_string());
        if let Some(hint) = of_child.and_then(|hints| hints.get(number.checked_sub(1)? as usize)) {
            return hint.clone();
        }
        let [first, second] = species.kinds();
        let kind = self.kind(if number == 2 { second } else { first });
        let own = kind.and_then(|k| k.hints.get(number.checked_sub(1)? as usize)).cloned();
        own.unwrap_or_else(|| match (number, kind, kind.and_then(|k| k.tones.first())) {
            (1, Some(kind), _) => {
                format!("Something in there has to do with {}.", kind.element.to_lowercase())
            }
            (2, _, Some(tone)) => format!("It feels {tone} in there."),
            _ => "You see a shadow in the shell. It has seen you, too.".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn a_complete_catalog_has_no_mistakes() {
        let catalog = testing::catalog();
        assert_eq!((catalog.categories.len(), catalog.kinds.len()), (49, 101));
        assert_eq!(catalog.mistakes(), [""; 0]);
    }

    #[test]
    fn it_finds_all_mistakes() {
        let mut catalog = testing::catalog();
        let bugs: Vec<_> = catalog.kinds_of("bugs").map(|k| k.id.clone()).collect();
        let kind = |catalog: &Catalog, id: &str| catalog.kinds.iter().position(|k| k.id == id).unwrap();
        let (common, rare) = (kind(&catalog, &bugs[0]), kind(&catalog, &bugs[1]));
        catalog.kinds[common].category = Some("bugz".into());
        catalog.kinds[rare].rarity = Rarity::Starter;
        catalog.kinds.push(catalog.kinds[0].clone());
        let mistakes = catalog.mistakes().join("\n");
        for part in [
            "two of the clankemon",
            "`bugz`, which",
            "is a starter, so",
            "`bugs` has no common",
            "`bugs` has no rare",
        ] {
            assert!(mistakes.contains(part), "{part} is missing in:\n{mistakes}");
        }
    }

    #[test]
    fn each_step_of_breeding_opens_as_many_pairs_as_planned() {
        let mut catalog = testing::catalog();
        let ids: Vec<_> = catalog.kinds.iter().map(|k| Species::pure(&k.id)).collect();
        let mut pairs = |breeding| {
            catalog.breeding = breeding;
            let of =
                |(i, a): (usize, &Species)| ids[..i].iter().filter(|b| catalog.is_open_for(a, b)).count();
            let count = ids.iter().enumerate().map(of).sum::<usize>();
            assert_eq!(catalog.pairs().len(), count);
            count
        };
        let steps = [Breeding::Nobody, Breeding::SameCategory, Breeding::SameGroup, Breeding::Everybody];
        assert_eq!(steps.map(&mut pairs), [0, 52, 866, 5050]);
    }

    #[test]
    fn a_hybrid_can_only_breed_when_each_possible_child_is_open() {
        let mut catalog = testing::catalog();
        catalog.breeding = Breeding::SameCategory;
        let both = Species::of("bugs-common", "bugs-rare");
        assert!(catalog.is_open_for(&both, &Species::pure("bugs-rare")));
        assert!(!catalog.is_open_for(&both, &Species::pure("starter-1")));
        catalog.breeding = Breeding::SameGroup;
        assert!(catalog.is_open_for(&both, &Species::of("starter-1", "performance-rare")));
        assert!(!catalog.is_open_for(&both, &Species::of("starter-1", "testing-rare")));
    }

    #[test]
    fn tones_decide_how_well_two_fit() {
        let mut catalog = testing::catalog();
        for (i, tones) in
            [["gentle", "musical"], ["warlike", "musical"], ["warlike", "proud"], ["hungry", "royal"]]
                .iter()
                .enumerate()
        {
            catalog.kinds[i].tones = tones.map(String::from).into();
        }
        let of = |i: usize| Species::pure(&catalog.kinds[i].id);
        let harmony = |a, b| catalog.harmony(&of(a), &of(b));
        assert_eq!([harmony(0, 1), harmony(0, 2)], [Harmony::Alike, Harmony::Opposite]);
        assert_eq!([harmony(2, 0), harmony(0, 3)], [Harmony::Opposite, Harmony::Different]);
        let hybrid = Species::of(&catalog.kinds[0].id, &catalog.kinds[3].id);
        assert_eq!(catalog.harmony(&hybrid, &of(1)), Harmony::Opposite, "only its major tones count");
    }

    #[test]
    fn an_egg_says_its_own_hints_or_general_ones() {
        let mut catalog = testing::catalog();
        catalog.kinds[0].hints = vec!["Something in there is crackling.".into()];
        let species = Species::pure(&catalog.kinds[0].id);
        assert_eq!(catalog.hint(&species, 1), "Something in there is crackling.");
        let others: Vec<_> = (0..5).map(|n| catalog.hint(&species, n)).collect();
        assert!(others.iter().all(|h| h.ends_with('.') && !h.contains(&catalog.kinds[0].name)), "{others:?}");
    }

    #[test]
    fn a_child_can_have_its_own_hints() {
        let mut catalog = testing::catalog();
        let (child, other) = (Species::of("starter-1", "starter-2"), Species::of("starter-1", "starter-3"));
        let before = catalog.hint(&child, 2);
        catalog.child_hints.insert(child.to_string(), ["Clink", "Clack"].map(String::from).to_vec());
        assert_eq!([1, 2].map(|number| catalog.hint(&child, number)), ["Clink", "Clack"]);
        assert!(!catalog.hint(&child, 3).is_empty(), "the third one comes from its parents");
        assert!(before != "Clack" && catalog.hint(&other, 1) != "Clink");
    }
}
