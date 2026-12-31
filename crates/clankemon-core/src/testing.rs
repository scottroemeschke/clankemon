//! A catalog with made-up clankemon, for the tests and the simulation.

use super::{Catalog, Category, Kind, Rarity};

const TONES: [&str; 30] = [
    "musical",
    "spooky",
    "heroic",
    "elegant",
    "sleepy",
    "mischievous",
    "royal",
    "wild",
    "mysterious",
    "sporty",
    "dramatic",
    "gentle",
    "grumpy",
    "futuristic",
    "ancient",
    "magical",
    "rebellious",
    "funny",
    "dangerous",
    "romantic",
    "hungry",
    "proud",
    "dreamy",
    "stormy",
    "sneaky",
    "calm",
    "glamorous",
    "warlike",
    "cheerful",
    "melancholic",
];

/// Three starters, and a common and a rare one for each category: `starter-1`, `bugs-common`, `bugs-rare`.
pub fn catalog() -> Catalog {
    let mut kinds = Vec::new();
    let mut add = |id: String, category: Option<String>, rarity| {
        let n = kinds.len();
        kinds.push(Kind {
            baby_name: format!("Baby name {n}"),
            name: format!("Name {n}"),
            last_name: format!("Last name {n}"),
            category,
            rarity,
            what: "A test on four legs.".into(),
            animals: "Lynx".into(),
            element: "Ice".into(),
            tones: [n * 7 % 30, (n * 11 + 5) % 30].map(|i| TONES[i].to_string()).into(),
            cm: 40.0,
            kg: 5.0,
            hints: vec![],
            is_refined: false,
            id,
        });
    };
    for n in 1..=3 {
        add(format!("starter-{n}"), None, Rarity::Starter);
    }
    for Category { id, .. } in Category::all() {
        add(format!("{id}-common"), Some(id.clone()), Rarity::Common);
        add(format!("{id}-rare"), Some(id), Rarity::Rare);
    }
    Catalog::new(kinds)
}
