//! How a collection grows over the years, for three kinds of people:
//! `cargo run -p clankemon-core --example year --release`

use std::collections::HashSet;

use clankemon_core::{Breeding, Catalog, Category, Form, How, Kind, News, Now, Rarity, Task, World};

#[path = "../src/testing.rs"]
mod testing;

/// Working days in a year.
const YEAR: i64 = 230;
const PEOPLE: u64 = 20;

const COLUMNS: [&str; 9] =
    ["creatures", "kinds", "complete", "hatched", "special", "starters", "colors", "traits", "last forms"];

fn main() {
    let mut catalog = testing::catalog();
    let all = [
        ("Nobody breeds, as at the start", Breeding::Nobody),
        ("Only the two of a category, as at the launch", Breeding::SameCategory),
        ("Everybody breeds, as in the docs", Breeding::Everybody),
    ];
    for (title, breeding) in all {
        catalog.breeding = breeding;
        println!("\n# {title}");
        for turns in [15.0, 50.0, 150.0] {
            println!("\n{turns} turns a day");
            println!("{:>6}{}", "years", COLUMNS.map(|c| format!("{c:>11}")).concat());
            let people: Vec<_> = (0..PEOPLE).map(|seed| live(&catalog, seed, turns)).collect();
            for (i, years) in [1, 3, 5].iter().enumerate() {
                let mean = |column: usize| average(people.iter().map(|p| p.years[i][column]));
                println!(
                    "{years:>6}{}",
                    (0..COLUMNS.len()).map(|c| format!("{:>11.1}", mean(c))).collect::<String>()
                );
            }
            println!(
                "The first baby grew up after {:.1} working days.",
                average(people.iter().map(|p| p.grew_up))
            );
            let egg = [0, 1].map(|i| average(people.iter().map(|p| p.with_egg[i])));
            println!(
                "An egg is there for {:.0}% of the turns in the first month, and {:.0}% in the first year.",
                egg[0], egg[1]
            );
        }
    }
    starters(&catalog);
}

fn average(numbers: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count = numbers.len() as f64;
    numbers.sum::<f64>() / count
}

struct Life {
    /// After one, three and five years.
    years: Vec<[f64; COLUMNS.len()]>,
    grew_up: f64,
    /// How many turns had an egg on the desktop in the first month and in the first year.
    with_egg: [f64; 2],
}

fn live(catalog: &Catalog, seed: u64, turns: f64) -> Life {
    let mut dice = Dice(seed * 1000 + 1);
    let work = Work::new(catalog, &mut dice);
    let mut world = World::new(seed);
    let mut life = Life { years: vec![], grew_up: 0.0, with_egg: [0.0; 2] };
    let (mut with, mut all) = (0.0, 0.0);
    world.choose_starter(catalog, "starter-1", Now::default());
    let starter = world.creatures()[0].id;
    for day in 1..=5 * YEAR {
        let now = Now { ms: day as u64 * 86_400_000, day, minute: 600 };
        let turns = dice.about(turns);
        for _ in 0..dice.about(1.5) {
            world.take_break(now);
        }
        let mut category = work.next(&mut dice);
        for turn in 1..=turns {
            all += 1.0;
            with += f64::from(u8::from(!world.eggs().is_empty()));
            let news = world.turn(catalog, now);
            watch(&mut world, catalog, news, now, &mut dice);
            // It takes about six turns until you do something else.
            if dice.roll() < 1.0 / 6.0 {
                category = work.next(&mut dice);
            }
            let task = Task {
                category: Some(category.clone()),
                was_stubborn: dice.roll() < 0.02,
                closed_ticket: dice.roll() < 1.0 / 36.0,
                ..Task::default()
            };
            let news = world.finish_task(catalog, &task, now);
            if life.grew_up == 0.0 && news.contains(&News::ReadyToGrow { creature: starter }) {
                life.grew_up = (day - 1) as f64 + f64::from(turn) / f64::from(turns);
            }
            watch(&mut world, catalog, news, now, &mut dice);
        }
        for (i, end) in [20, YEAR].iter().enumerate() {
            if day == *end {
                life.with_egg[i] = 100.0 * with / all;
            }
        }
        if [YEAR, 3 * YEAR, 5 * YEAR].contains(&day) {
            life.years.push(count(&world, catalog));
        }
    }
    life
}

/// You see every big moment right away. After one, you think about who should be on your desktop.
fn watch(world: &mut World, catalog: &Catalog, news: Vec<News>, now: Now, dice: &mut Dice) {
    let mut think = false;
    for n in news {
        let happened = match n {
            News::ReadyToHatch { egg } => world.hatch(catalog, egg, now),
            News::ReadyToGrow { creature } => world.grow(creature, now),
            News::ReadyToLay { pair } => world.lay(catalog, pair, now),
            _ => continue,
        };
        assert!(!happened.is_empty());
        think = true;
    }
    if !think {
        return;
    }
    if let &[a, b] = world.companions() {
        let pair = world.pairs().iter().find(|p| p.who == [a.min(b), a.max(b)]).unwrap();
        if pair.turns > 0 {
            return;
        }
    }
    // Two that can have a child that you don't have yet. Otherwise, one that still grows.
    let grown: Vec<_> = world.creatures().iter().filter(|c| c.form != Form::Baby).collect();
    let have: HashSet<_> = world.creatures().iter().map(|c| &c.species).collect();
    for _ in 0..40 {
        let [Some(a), Some(b)] = [0, 0].map(|_| dice.pick(&grown)) else { break };
        let is_new = a.species.children(&b.species).iter().any(|c| !have.contains(c));
        if is_new && world.can_breed(catalog, a.id, b.id) {
            let pair = [a.id, b.id];
            world.choose_companions(catalog, &pair, now);
            return;
        }
    }
    let next = world.creatures().iter().find(|c| c.form != Form::Last).unwrap_or(&world.creatures()[0]).id;
    world.choose_companions(catalog, &[next], now);
}

fn count(world: &World, catalog: &Catalog) -> [f64; COLUMNS.len()] {
    let creatures = world.creatures();
    let species: HashSet<_> = creatures.iter().map(|c| &c.species).collect();
    let pure = species.iter().filter(|s| !s.is_hybrid()).count();
    let complete = |c: &&Category| {
        let (have, all) = world.progress(catalog, &c.id);
        have == all
    };
    let starters = catalog.starters().filter(|k| species.iter().any(|s| s.is_pure(&k.id))).count();
    [
        species.len(),
        pure,
        catalog.categories.iter().filter(complete).count(),
        world.stats().hatched as usize,
        creatures.iter().filter(|c| c.origin.how == How::Special).count(),
        starters,
        creatures.iter().filter(|c| c.has_rare_colors).count(),
        creatures.iter().flat_map(|c| &c.traits).collect::<HashSet<_>>().len(),
        creatures.iter().filter(|c| c.form == Form::Last).count(),
    ]
    .map(|n| n as f64)
}

/// How many of the two other starters people find in a year.
fn starters(catalog: &Catalog) {
    println!("\n# The other starters after a year\n\n  days   none    one   both");
    for days in [YEAR, YEAR / 2] {
        let mut found = [0; 3];
        for seed in 0..5_000 {
            let mut world = World::new(seed);
            world.choose_starter(catalog, "starter-1", Now::default());
            for day in 1..=days {
                world.finish_task(catalog, &Task::default(), Now { day, ..Now::default() });
            }
            found[world.eggs().len()] += 1;
        }
        println!("{days:>6}{}", found.map(|n| format!("{:>6.1}%", f64::from(n) / 50.0)).concat());
    }
}

/// Most people work in three or four fields, and do some things there more often than others.
struct Work(Vec<Vec<String>>);

impl Work {
    fn new(catalog: &Catalog, dice: &mut Dice) -> Self {
        let mut groups: Vec<(&str, Vec<String>)> = Vec::new();
        for c in &catalog.categories {
            match groups.iter_mut().find(|(group, _)| *group == c.group) {
                Some((_, categories)) => categories.push(c.id.clone()),
                None => groups.push((&c.group, vec![c.id.clone()])),
            }
        }
        dice.shuffle(&mut groups);
        groups.iter_mut().for_each(|(_, categories)| dice.shuffle(categories));
        Self(groups.into_iter().map(|(_, categories)| categories).collect())
    }

    fn next(&self, dice: &mut Dice) -> String {
        let group = &self.0[(dice.roll().powf(2.2) * self.0.len() as f64) as usize];
        group[(dice.roll().powf(1.5) * group.len() as f64) as usize].clone()
    }
}

/// For what people do. The world has its own.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 32)).wrapping_mul(0xd6e8_feb8_6659_fd93);
        z = (z ^ (z >> 32)).wrapping_mul(0xd6e8_feb8_6659_fd93);
        ((z ^ (z >> 32)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> Option<&'a T> {
        from.get((self.roll() * from.len() as f64) as usize)
    }

    fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() {
            list.swap(i, (self.roll() * (i + 1) as f64) as usize);
        }
    }

    /// A whole number around this one, as if things happened at random times (Poisson).
    fn about(&mut self, mean: f64) -> u32 {
        let (mut n, mut left) = (0, self.roll());
        let end = (-mean).exp();
        while left > end {
            left *= self.roll();
            n += 1;
        }
        n
    }
}
