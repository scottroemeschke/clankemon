use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    Catalog, Creature, Egg, Form, Grew, Happened, Harmony, How, Id, Kind, Moment, Now, Origin, Rarity, Shell,
    Species, Work,
    creature::{MOST_LEVELS, xp_for},
    dream,
    random::Random,
    traits,
};

/// Bigger when older programs can't read it anymore. A new field with `#[serde(default)]` doesn't need that.
pub(crate) const VERSION: u32 = 1;

// Experience.
/// For the first finished turn of a day.
const FIRST_TURN: f64 = 20.0;
const TURN: f64 = 1.6;
const TURN_AFTER_THAT: f64 = 0.4;
const STUBBORN: f64 = 25.0;
const STUBBORN_A_DAY: u32 = 3;
const TICKET: f64 = 20.0;
const TICKETS_A_DAY: u32 = 3;
const BREAK: f64 = 10.0;
const BREAKS_A_DAY: u32 = 4;

// Eggs.
/// More than that doesn't bring an egg further, finds no egg, and hardly gives experience.
pub const TURNS_A_DAY: u32 = 60;
const PLACES: usize = 3;
/// The first few eggs come quickly.
const FIRST_EGGS: u32 = 6;
/// For each turn.
const FIRST_CHANCE: f64 = 1.0 / 20.0;
/// Together with how long an egg takes, one is on your desktop about a quarter of the time.
const CHANCE: f64 = 1.0 / 90.0;
/// After this many turns without one, the next turn finds one for sure.
const MOST_WITHOUT: u32 = 160;
const EGGS_A_DAY: usize = 2;
const EGGS_A_WEEK: usize = 8;
const COMMON: f64 = 2.0 / 3.0;
/// You find one with the better drawing this many times as often as the others of its category.
const REFINED: f64 = 3.0;
const SPECIAL: f64 = 1.0 / 4.0;
const STARTER: f64 = 0.002;
/// How many letters of a nickname are kept, so that it fits everywhere.
const LONGEST_NAME: usize = 24;
/// After this many days with work, the chance grows by the same amount every day.
const STARTER_WAITS: u32 = 60;

// Rare colors.
const RARE_COLORS: f64 = 1.0 / 15.0;
const ODD_PAIR: f64 = 1.5;
const BAD_LUCK: u32 = 40;
const AFTER_BAD_LUCK: f64 = 3.0;

/// A turn that your agent finished.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    /// What it was about, if anybody asked. Without a category there's experience, but never an egg, unless it's a
    /// guess.
    pub category: Option<String>,
    /// Nobody read what it was about, so the category may be wrong. Without one, any kind can turn up. An egg from
    /// a guess doesn't say with which work you found it.
    pub is_guess: bool,
    /// It was solved after three failures.
    pub was_stubborn: bool,
    pub closed_ticket: bool,
    /// Both are for the origin of an egg. A note can also come later, with [`World::write_note`].
    pub folder: Option<String>,
    pub note: Option<String>,
    /// The session, for the diary.
    pub work: Option<Work>,
}

/// What just happened, for the window.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    FoundEgg {
        egg: Id,
    },
    /// With `number` from 1 to 3.
    Hint {
        egg: Id,
        number: u32,
        text: String,
    },
    /// Call [`World::hatch`] when you can see it.
    ReadyToHatch {
        egg: Id,
    },
    /// Its first moment as a creature, also for the starter that you chose.
    Hatched {
        creature: Id,
    },
    /// You have all kinds of this category now, so special eggs can turn up.
    CategoryComplete {
        category: String,
    },
    LevelUp {
        creature: Id,
        level: u32,
    },
    /// Call [`World::grow`] when you can see it.
    ReadyToGrow {
        creature: Id,
    },
    Grew {
        creature: Id,
        form: Form,
    },
    /// You chose another form for it to look like, or something else about its look changed.
    ChangedLook {
        creature: Id,
    },
    /// It's a holo from now on.
    DreamCameTrue {
        creature: Id,
    },
    ChangedCompanions,
    ChoseNextEgg {
        egg: Id,
    },
    /// From 1, when they notice each other, to 5, when they're friends.
    PairStep {
        pair: [Id; 2],
        step: u32,
    },
    /// Call [`World::lay`] when you can see it.
    ReadyToLay {
        pair: [Id; 2],
    },
    LaidEgg {
        pair: [Id; 2],
        egg: Id,
    },
}

/// Two that were on your desktop together. They remember it when you separate them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pair {
    /// The one with the lower number is first.
    pub who: [Id; 2],
    /// Since they met, or since their last egg.
    #[serde(default)]
    pub turns: u32,
    pub needs: u32,
    #[serde(default)]
    pub eggs: u32,
    /// The local day on which you put them together the last time.
    #[serde(default)]
    pub since: Option<i64>,
}

impl Pair {
    /// From 0, strangers, to 5, friends. After an egg, they stay friends.
    pub fn step(&self) -> u32 {
        if self.eggs > 0 { 5 } else { (self.turns * 5 / self.needs.max(1)).min(5) }
    }
}

/// What counted today. All daily limits need it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Today {
    pub day: i64,
    pub turns: u32,
    /// Finished turns.
    pub tasks: u32,
    pub stubborn: u32,
    pub tickets: u32,
    pub breaks: u32,
}

/// Since the beginning.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    /// Days with a finished turn.
    pub days: u32,
    pub turns: u32,
    pub tasks: u32,
    pub stubborn: u32,
    pub tickets: u32,
    pub breaks: u32,
    /// Eggs that you found, with the special ones, but without those of starters.
    pub found: u32,
    pub special: u32,
    pub laid: u32,
    pub hatched: u32,
    /// Finished turns in each category, as far as we know.
    pub categories: BTreeMap<String, u32>,
}

/// How long you've been waiting for something, so nobody has endless bad luck.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Luck {
    turns_without_egg: u32,
    /// You found one, but we don't know yet what's inside. That depends on what the turn was about.
    has_found_egg: bool,
    /// The days of the last week on which you found one.
    found_on: Vec<i64>,
    days_without_starter: u32,
    eggs_without_rare_colors: u32,
}

/// What's different for one that you found and one that you bred.
struct Plan {
    species: Species,
    traits: Vec<String>,
    shell: Shell,
    /// How many times more likely rare colors are.
    luck: f64,
}

/// Everything that's saved: your creatures, your eggs, and how far everything is.
///
/// Tell it what happens, and it answers with [`News`]. What can't be done right now changes nothing, and there's
/// no news. The big moments wait until you can see them: then call [`hatch`](Self::hatch), [`grow`](Self::grow)
/// or [`lay`](Self::lay). After a start, [`waiting`](Self::waiting) says which ones still do.
///
/// ```
/// use clankemon_core::{Catalog, News, Now, Store, Task, World};
/// # let kind = |id: &str, category: &str, rarity: &str| serde_json::from_value(serde_json::json!({
/// #     "id": id, "baby_name": id, "name": id, "last_name": id, "category": (!category.is_empty()).then_some(category),
/// #     "rarity": rarity, "what": "", "animals": "", "element": "Ice", "tones": [], "cm": 40, "kg": 5,
/// # })).unwrap();
/// # let kinds = vec![kind("tugg", "", "starter"), kind("krakka", "bugs", "common")];
/// # let folder = std::env::temp_dir().join(format!("clankemon-example-{}", std::process::id()));
/// let catalog = Catalog::new(kinds);
/// let (mut store, opened) = Store::open(&folder)?;
/// let mut world = opened.map_or_else(|| World::new(42), |opened| opened.world);
///
/// let mut now = Now { ms: 1_798_800_000_000, day: 20_819, minute: 600 };
/// world.choose_starter(&catalog, "tugg", now);
/// let task = Task { category: Some("bugs".into()), folder: Some("checkout-api".into()), ..Task::default() };
/// for turn in 1..500 {
///     for news in world.turn(&catalog, now) {
///         if let News::ReadyToHatch { egg } = news {
///             world.hatch(&catalog, egg, now);
///         }
///     }
///     world.finish_task(&catalog, &task, now);
///     if turn % 40 == 0 {
///         now = Now { ms: now.ms + 86_400_000, day: now.day + 1, ..now };
///     }
/// }
/// assert_eq!(world.creatures()[1].species.to_string(), "krakka");
/// store.save(&world)?;
/// # std::fs::remove_dir_all(folder)?;
/// # anyhow::Ok(())
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    version: u32,
    pub(crate) random: Random,
    next_id: u64,
    pub(crate) creatures: Vec<Creature>,
    /// The first one matures, and the others wait in this order.
    pub(crate) eggs: Vec<Egg>,
    #[serde(default)]
    pub(crate) companions: Vec<Id>,
    #[serde(default)]
    pub(crate) pairs: Vec<Pair>,
    #[serde(default)]
    pub(crate) today: Today,
    #[serde(default)]
    luck: Luck,
    #[serde(default)]
    stats: Stats,
    /// The newest one is the last.
    #[serde(default)]
    pub(crate) lately: Vec<Moment>,
    /// Whether you want a diary. That's one of your settings, so it isn't saved here.
    #[serde(skip)]
    pub(crate) keeps_diary: bool,
    /// The last turn, for what happens between two of them.
    #[serde(skip)]
    pub(crate) last_work: Option<Work>,
}

/// What you have.
impl World {
    /// The same seed and the same inputs always give the same world.
    pub fn new(seed: u64) -> Self {
        Self {
            version: VERSION,
            random: Random::new(seed),
            next_id: 1,
            creatures: vec![],
            eggs: vec![],
            companions: vec![],
            pairs: vec![],
            today: Today::default(),
            luck: Luck::default(),
            stats: Stats::default(),
            lately: vec![],
            keeps_diary: false,
            last_work: None,
        }
    }

    /// In the order in which they hatched.
    pub fn creatures(&self) -> &[Creature] {
        &self.creatures
    }

    pub fn creature(&self, id: Id) -> Option<&Creature> {
        self.creatures.iter().find(|c| c.id == id)
    }

    /// The first one matures, and the others wait in this order.
    pub fn eggs(&self) -> &[Egg] {
        &self.eggs
    }

    /// Who's on your desktop: nobody before you chose a starter, then one or two.
    pub fn companions(&self) -> &[Id] {
        &self.companions
    }

    pub fn pairs(&self) -> &[Pair] {
        &self.pairs
    }

    pub fn today(&self) -> &Today {
        &self.today
    }

    pub fn stats(&self) -> &Stats {
        &self.stats
    }

    /// How many kinds of this category have hatched, and how many there are.
    pub fn progress(&self, catalog: &Catalog, category: &str) -> (usize, usize) {
        let hatched = |k: &&Kind| self.creatures.iter().any(|c| c.species.is_pure(&k.id));
        (catalog.kinds_of(category).filter(hatched).count(), catalog.kinds_of(category).count())
    }

    /// The big moments that you haven't seen yet. Ask after a start.
    pub fn waiting(&self, catalog: &Catalog) -> Vec<News> {
        let eggs = self.eggs.iter().filter(|e| e.is_ready()).map(|e| News::ReadyToHatch { egg: e.id() });
        let here = self.creatures.iter().filter(|c| self.companions.contains(&c.id));
        let creatures = here.filter(|c| c.is_ready_to_grow);
        let creatures = creatures.map(|c| News::ReadyToGrow { creature: c.id });
        let pair =
            self.together().filter(|p| self.can_lay(catalog, p)).map(|p| News::ReadyToLay { pair: p.who });
        eggs.chain(creatures).chain(pair).collect()
    }

    /// If these two can have a child: both are grown up, they aren't related, and all their possible children are
    /// drawn. The others only become friends.
    pub fn can_breed(&self, catalog: &Catalog, a: Id, b: Id) -> bool {
        let (Some(a), Some(b)) = (self.creature(a), self.creature(b)) else { return false };
        a.id != b.id
            && [a, b].iter().all(|c| c.form != Form::Baby)
            && !a.is_related_to(b)
            && catalog.is_open_for(&a.species, &b.species)
    }

    fn can_lay(&self, catalog: &Catalog, pair: &Pair) -> bool {
        pair.turns >= pair.needs && self.can_breed(catalog, pair.who[0], pair.who[1])
    }

    /// The two on your desktop, if there are two.
    pub fn together(&self) -> Option<&Pair> {
        let [a, b] = self.companions[..] else { return None };
        self.pairs.iter().find(|p| p.who == [a.min(b), a.max(b)])
    }

    /// Also counts it when it's still in its egg.
    pub(crate) fn has(&self, kind: &str) -> bool {
        let inside = self.eggs.iter().map(|e| &e.inside);
        self.creatures.iter().chain(inside).any(|c| c.species.is_pure(kind))
    }
}

/// What happens while you work.
impl World {
    /// You sent a message. Eggs mature, and two on your desktop get to know each other.
    pub fn turn(&mut self, catalog: &Catalog, now: Now) -> Vec<News> {
        let mut news = Vec::new();
        self.start_day(now);
        if self.companions.is_empty() {
            return news;
        }
        self.stats.turns += 1;
        self.today.turns += 1;
        if self.today.turns > TURNS_A_DAY {
            return news;
        }
        self.look_for_egg(now);

        if let Some(egg) = self.eggs.first_mut().filter(|e| !e.is_ready()) {
            let before = egg.hints();
            egg.turns += 1;
            let egg_id = egg.id();
            news.extend((before + 1..=egg.hints()).map(|number| {
                let text = catalog.hint(&egg.inside.species, number);
                News::Hint { egg: egg_id, number, text }
            }));
            if egg.is_ready() {
                news.push(News::ReadyToHatch { egg: egg_id });
            }
        }

        if let Some(who) = self.together().map(|p| p.who)
            && let Some(pair) = self.pairs.iter_mut().find(|p| p.who == who && p.turns < p.needs)
        {
            let before = pair.step();
            pair.turns += 1;
            let after = pair.step();
            news.extend((before + 1..=after).map(|step| News::PairStep { pair: who, step }));
            if self.together().is_some_and(|p| self.can_lay(catalog, p)) {
                news.push(News::ReadyToLay { pair: who });
            }
        }
        news
    }

    /// You found an egg with one of the last turns. The next one that says what it was about decides what's inside.
    pub fn has_found_egg(&self) -> bool {
        self.luck.has_found_egg
    }

    /// Whether its dream needs to know what your work is about.
    pub fn dreams_of_a_category(&self) -> bool {
        let here = self.creatures.iter().filter(|c| self.companions.contains(&c.id) && !c.is_holo());
        here.filter_map(Creature::dream).any(|dream| dream.wish.needs_a_category())
    }

    /// Your agent finished a turn. Your creature learns, and an egg that you found appears.
    pub fn finish_task(&mut self, catalog: &Catalog, task: &Task, now: Now) -> Vec<News> {
        let mut news = Vec::new();
        self.start_day(now);
        if self.companions.is_empty() {
            return news;
        }
        self.worked(task.work.as_ref());
        // Who reached the level before this turn grows with it.
        let here = self.creatures.iter_mut().filter(|c| self.companions.contains(&c.id));
        for c in here.filter(|c| !c.is_ready_to_grow) {
            if c.will_grow() {
                c.is_ready_to_grow = true;
                news.push(News::ReadyToGrow { creature: c.id });
            }
        }

        let is_first = self.today.tasks == 0;
        self.today.tasks += 1;
        self.stats.tasks += 1;
        let mut xp = if self.today.tasks <= TURNS_A_DAY { TURN } else { TURN_AFTER_THAT };
        if is_first {
            self.stats.days += 1;
            xp += FIRST_TURN;
        }
        if task.was_stubborn {
            self.today.stubborn += 1;
            self.stats.stubborn += 1;
            xp += if self.today.stubborn <= STUBBORN_A_DAY { STUBBORN } else { 0.0 };
        }
        if task.closed_ticket {
            self.today.tickets += 1;
            self.stats.tickets += 1;
            xp += if self.today.tickets <= TICKETS_A_DAY { TICKET } else { 0.0 };
        }
        self.learn(xp, &mut news);
        for c in self.creatures.iter_mut().filter(|c| self.companions.contains(&c.id)) {
            c.tasks += 1;
        }
        self.dream(task, now, &mut news);

        if is_first && let Some(kind) = self.look_for_starter(catalog) {
            news.push(self.find(kind, How::Starter, task, now));
        }
        let known = task.category.as_deref().filter(|c| catalog.category(c).is_some());
        if let Some(category) = known {
            *self.stats.categories.entry(category.into()).or_default() += 1;
        }
        let any = match task.is_guess && known.is_none() {
            true => self.random.pick(&catalog.categories).map(|c| c.id.as_str()),
            false => None,
        };
        if let Some(category) = known.or(any)
            && self.luck.has_found_egg
            && let Some((kind, how)) = self.open_find(catalog, category)
        {
            self.luck.has_found_egg = false;
            self.stats.found += 1;
            self.stats.special += u32::from(how == How::Special);
            news.push(self.find(kind, how, task, now));
        }
        self.write_down(news, now)
    }

    /// You took a break.
    pub fn take_break(&mut self, now: Now) -> Vec<News> {
        let mut news = Vec::new();
        self.start_day(now);
        if self.companions.is_empty() {
            return news;
        }
        self.stats.breaks += 1;
        self.today.breaks += 1;
        if self.today.breaks <= BREAKS_A_DAY {
            self.learn(BREAK, &mut news);
        }
        self.write_down(news, now)
    }

    /// Only those on your desktop see it happen. So you choose whom you help.
    fn dream(&mut self, task: &Task, now: Now, news: &mut Vec<News>) {
        let mut came_true = Vec::new();
        for c in self.creatures.iter_mut().filter(|c| self.companions.contains(&c.id) && !c.is_holo()) {
            let Some(dream) = c.dream() else { continue };
            if dream.wish.step(&mut c.wish, task, now.day) {
                c.dream_came_true = Some(now.day);
                came_true.push(c.id);
            }
        }
        for id in came_true {
            self.happened(id, Happened::DreamCameTrue, now);
            news.push(News::DreamCameTrue { creature: id });
        }
    }

    fn start_day(&mut self, now: Now) {
        if self.today.day != now.day {
            self.today = Today { day: now.day, ..Today::default() };
        }
    }

    /// Only who's on your desktop learns. Two of them share it.
    fn learn(&mut self, xp: f64, news: &mut Vec<News>) {
        let xp = xp / self.companions.len() as f64;
        for id in self.companions.clone() {
            let Some(c) = self.creatures.iter_mut().find(|c| c.id == id) else { continue };
            let before = c.level();
            c.xp = (c.xp + xp).min(xp_for(MOST_LEVELS)).max(c.xp);
            let level = c.level();
            if level > before {
                news.push(News::LevelUp { creature: id, level });
            }
        }
    }

    fn look_for_starter<'a>(&mut self, catalog: &'a Catalog) -> Option<&'a Kind> {
        let missing: Vec<_> = catalog.starters().filter(|k| !self.has(&k.id)).collect();
        if missing.is_empty() {
            return None;
        }
        self.luck.days_without_starter += 1;
        let extra = self.luck.days_without_starter.saturating_sub(STARTER_WAITS);
        if !self.random.chance(STARTER * f64::from(1 + extra)) {
            return None;
        }
        self.luck.days_without_starter = 0;
        self.random.pick(&missing).copied()
    }

    /// Every turn has the same small chance, whatever it's about.
    fn look_for_egg(&mut self, now: Now) {
        self.luck.found_on.retain(|day| (now.day - 6..=now.day).contains(day));
        let today = self.luck.found_on.iter().filter(|day| **day == now.day).count();
        let is_full = self.eggs.iter().skip(1).filter(|e| e.needs_a_place()).count() >= PLACES;
        if self.luck.has_found_egg
            || is_full
            || today >= EGGS_A_DAY
            || self.luck.found_on.len() >= EGGS_A_WEEK
        {
            return;
        }
        self.luck.turns_without_egg += 1;
        let chance = if self.stats.found < FIRST_EGGS { FIRST_CHANCE } else { CHANCE };
        if self.luck.turns_without_egg > MOST_WITHOUT || self.random.chance(chance) {
            self.luck.turns_without_egg = 0;
            self.luck.has_found_egg = true;
            self.luck.found_on.push(now.day);
        }
    }

    /// What's inside, now that we know what your work was about.
    fn open_find<'a>(&mut self, catalog: &'a Catalog, category: &str) -> Option<(&'a Kind, How)> {
        let has_all = |c: &str| catalog.kinds_of(c).all(|k| self.has(&k.id));
        let mut from = category;
        let mut how = How::Found;
        if has_all(category) {
            let others: Vec<_> =
                catalog.categories.iter().map(|c| c.id.as_str()).filter(|c| !has_all(c)).collect();
            if self.random.chance(SPECIAL)
                && let Some(other) = self.random.pick(&others)
            {
                (from, how) = (other, How::Special);
            }
        }
        Some((self.draw(catalog, from)?, how))
    }

    /// One kind of this category. You only get one again once you have them all. If only common or only rare ones are
    /// left, it's one of those.
    fn draw<'a>(&mut self, catalog: &'a Catalog, category: &str) -> Option<&'a Kind> {
        let mut all: Vec<_> =
            catalog.kinds.iter().filter(|k| k.category.as_deref() == Some(category)).collect();
        if all.iter().any(|k| !self.has(&k.id)) {
            all.retain(|k| !self.has(&k.id));
        }
        let weight = |kind: &Kind| {
            let share = if kind.rarity == Rarity::Common { COMMON } else { 1.0 - COMMON };
            let same = all.iter().filter(|k| k.rarity == kind.rarity).count();
            share / same as f64 * if kind.is_refined { REFINED } else { 1.0 }
        };
        let weighed: Vec<_> = all.iter().map(|kind| (*kind, weight(kind))).collect();
        self.random.pick_weighed(&weighed)
    }

    fn find(&mut self, kind: &Kind, how: How, task: &Task, now: Now) -> News {
        let origin = Origin {
            how,
            at: now,
            category: task.category.clone().filter(|_| !task.is_guess),
            folder: task.folder.clone(),
            note: task.note.clone(),
        };
        let inside = self.found(&kind.id, origin);
        let egg = Egg::new(inside, kind.rarity);
        let id = egg.id();
        self.eggs.push(egg);
        self.happened(id, Happened::Found, now);
        News::FoundEgg { egg: id }
    }

    /// A new creature without parents.
    pub(crate) fn found(&mut self, kind: &str, origin: Origin) -> Creature {
        let species = Species::pure(kind);
        let plan = Plan {
            traits: traits::roll(&species, [].iter(), &mut self.random),
            species,
            shell: Shell::of(kind),
            luck: 1.0,
        };
        self.create(plan, origin)
    }

    fn create(&mut self, plan: Plan, origin: Origin) -> Creature {
        Creature {
            id: self.new_id(),
            species: plan.species,
            name: None,
            xp: 0.0,
            form: Form::Baby,
            is_ready_to_grow: false,
            looks_like: None,
            height: self.roll_size(),
            weight: self.roll_size(),
            traits: plan.traits,
            has_rare_colors: self.roll_colors(plan.luck),
            shell: plan.shell,
            origin,
            hatched: None,
            tasks: 0,
            grew: vec![],
            is_new: false,
            diary: vec![],
            lately: vec![],
            wish: dream::Progress::default(),
            dream_came_true: None,
        }
    }

    fn new_id(&mut self) -> Id {
        self.next_id += 1;
        Id(self.next_id - 1)
    }

    fn roll_size(&mut self) -> f32 {
        (0.85 + 0.3 * self.random.fraction()) as f32
    }

    fn roll_colors(&mut self, luck: f64) -> bool {
        let waited = self.luck.eggs_without_rare_colors >= BAD_LUCK;
        let rare = self.random.chance(RARE_COLORS * luck * if waited { AFTER_BAD_LUCK } else { 1.0 });
        self.luck.eggs_without_rare_colors = if rare { 0 } else { self.luck.eggs_without_rare_colors + 1 };
        rare
    }
}

/// What you decide, and the moments that wait for you.
impl World {
    /// Your first one, on the first day. Before that, nothing counts.
    pub fn choose_starter(&mut self, catalog: &Catalog, kind: &str, now: Now) -> Vec<News> {
        if !self.creatures.is_empty() || !catalog.starters().any(|k| k.id == kind) {
            return vec![];
        }
        self.start_day(now);
        let origin = Origin { how: How::Chosen, at: now, category: None, folder: None, note: None };
        // The three that you choose from look plain, so yours does too. It isn't an egg either, so it changes nothing
        // about your luck with the next ones.
        let luck = self.luck.eggs_without_rare_colors;
        let starter = Creature {
            hatched: Some(now),
            traits: vec![],
            has_rare_colors: false,
            ..self.found(kind, origin)
        };
        self.luck.eggs_without_rare_colors = luck;
        self.companions = vec![starter.id];
        self.creatures.push(starter);
        self.happened(self.companions[0], Happened::Chosen, now);
        vec![News::Hatched { creature: self.companions[0] }]
    }

    /// Who's on your desktop: one, or two that are both grown up.
    pub fn choose_companions(&mut self, catalog: &Catalog, who: &[Id], now: Now) -> Vec<News> {
        let chosen: Vec<_> = who.iter().filter_map(|id| self.creature(*id)).collect();
        match (who, &chosen[..]) {
            ([_], [_]) => {}
            ([a, b], [x, y]) if a != b && x.form != Form::Baby && y.form != Form::Baby => {
                let pair = [*a.min(b), *a.max(b)];
                let needs = catalog.harmony(&x.species, &y.species).turns();
                let was_together = self.together().is_some_and(|p| p.who == pair);
                if !self.pairs.iter().any(|p| p.who == pair) {
                    self.pairs.push(Pair { who: pair, turns: 0, needs, eggs: 0, since: None });
                }
                for p in self.pairs.iter_mut().filter(|p| p.who == pair && !was_together) {
                    p.since = Some(now.day);
                }
            }
            _ => return vec![],
        }
        if self.companions == who {
            return vec![];
        }
        self.companions = who.to_vec();
        let mut news = vec![News::ChangedCompanions];
        // What it couldn't do in your collection.
        let waits = |n: &News| matches!(n, News::ReadyToLay { .. } | News::ReadyToGrow { .. });
        news.extend(self.waiting(catalog).into_iter().filter(waits));
        news
    }

    /// The first one stays on your desktop, and the other one goes back to your collection. They go on where they
    /// were when you put them together again.
    pub fn separate(&mut self, catalog: &Catalog, now: Now) -> Vec<News> {
        let [first, _] = self.companions[..] else { return vec![] };
        self.choose_companions(catalog, &[first], now)
    }

    /// Which of the waiting eggs matures after the one that does now.
    pub fn choose_next_egg(&mut self, egg: Id) -> Vec<News> {
        let Some(at) = self.eggs.iter().position(|e| e.id() == egg).filter(|at| *at > 0) else {
            return vec![];
        };
        let chosen = self.eggs.remove(at);
        self.eggs.insert(1, chosen);
        vec![News::ChoseNextEgg { egg }]
    }

    pub fn hatch(&mut self, catalog: &Catalog, egg: Id, now: Now) -> Vec<News> {
        let Some(at) = self.eggs.iter().position(|e| e.id() == egg && e.is_ready()) else { return vec![] };
        self.start_day(now);
        let creature = Creature { hatched: Some(now), is_new: true, ..self.eggs.remove(at).inside };
        let mut news = vec![News::Hatched { creature: egg }];
        let category = catalog.kind(&creature.species.to_string()).and_then(|k| k.category.clone());
        let is_new = self.creatures.iter().all(|c| c.species != creature.species);
        self.creatures.push(creature);
        self.stats.hatched += 1;
        let is_full = |category: &String| {
            let (have, all) = self.progress(catalog, category);
            have == all
        };
        let completes = category.filter(|c| is_new && is_full(c));
        let completes_all = is_new && self.has_all(catalog);
        news.extend(completes.clone().map(|category| News::CategoryComplete { category }));
        self.happened(egg, Happened::Hatched { completes, completes_all }, now);
        self.write_down(news, now)
    }

    pub fn grow(&mut self, creature: Id, now: Now) -> Vec<News> {
        let Some(c) = self.wants_to_grow(creature) else { return vec![] };
        let Some(form) = c.form.next() else { return vec![] };
        c.form = form;
        c.is_ready_to_grow = false;
        c.looks_like = None;
        c.grew.push(Grew { form, day: now.day });
        self.happened(creature, Happened::Grew(form), now);
        self.write_down(vec![News::Grew { creature, form }], now)
    }

    /// Lets it look like one of the forms that it has already reached.
    pub fn choose_look(&mut self, creature: Id, form: Form) -> Vec<News> {
        let Some(c) = self.creatures.iter_mut().find(|c| c.id == creature && c.form >= form) else {
            return vec![];
        };
        if c.look() == form {
            return vec![];
        }
        c.looks_like = (form != c.form).then_some(form);
        vec![News::ChangedLook { creature }]
    }

    fn wants_to_grow(&mut self, creature: Id) -> Option<&mut Creature> {
        self.creatures.iter_mut().find(|c| c.id == creature && c.is_ready_to_grow)
    }

    /// The two on your desktop have an egg. It has its own place, and is the next one to mature.
    pub fn lay(&mut self, catalog: &Catalog, pair: [Id; 2], now: Now) -> Vec<News> {
        let Some(who) = self.together().filter(|p| self.can_lay(catalog, p)).map(|p| p.who) else {
            return vec![];
        };
        if who != [pair[0].min(pair[1]), pair[0].max(pair[1])] {
            return vec![];
        }
        self.start_day(now);
        let Some(inside) = self.child(catalog, who, now) else { return vec![] };
        let egg = Egg::new(inside, Rarity::Rare);
        let id = egg.id();
        // After the one that matures now, and after other eggs like this one that already wait.
        let at = self.eggs.iter().skip(1).take_while(|e| e.is_bred()).count() + 1;
        self.eggs.insert(at.min(self.eggs.len()), egg);
        self.stats.laid += 1;
        self.happened(id, Happened::Laid, now);
        for p in self.pairs.iter_mut().filter(|p| p.who == who) {
            p.turns = 0;
            p.eggs += 1;
        }
        self.write_down(vec![News::LaidEgg { pair: who, egg: id }], now)
    }

    pub(crate) fn child(&mut self, catalog: &Catalog, parents: [Id; 2], now: Now) -> Option<Creature> {
        let find = |id: Id| self.creatures.iter().find(|c| c.id == id);
        let [a, b] = [find(parents[0])?, find(parents[1])?];
        let is_odd = catalog.harmony(&a.species, &b.species) == Harmony::Opposite;
        let in_rare_colors = [a, b].iter().filter(|c| c.has_rare_colors).count();
        let species = self.random.pick(&a.species.children(&b.species))?.clone();
        let plan = Plan {
            traits: traits::roll(&species, a.traits.iter().chain(&b.traits), &mut self.random),
            species,
            shell: a.shell.mix(&b.shell, &mut self.random),
            luck: if is_odd { ODD_PAIR } else { 1.0 } * (1 + in_rare_colors) as f64,
        };
        let how = How::Bred { parents };
        Some(self.create(plan, Origin { how, at: now, category: None, folder: None, note: None }))
    }

    /// Your nickname for it, which stays in every form. An empty one takes it away again.
    pub fn rename(&mut self, creature: Id, name: &str) {
        if let Some(c) = self.creatures.iter_mut().find(|c| c.id == creature) {
            c.name = filled(&name.trim().chars().take(LONGEST_NAME).collect::<String>());
        }
    }

    /// The note about where you found it, for an egg or what hatched from it. An empty one takes it away again.
    pub fn write_note(&mut self, id: Id, note: &str) {
        if let Some(origin) = self.origin(id) {
            origin.note = filled(note);
        }
    }

    /// The folder and the note together, for when it's only clear after the find what may be shown. `None` takes
    /// away what was there.
    pub fn write_origin(&mut self, id: Id, folder: Option<String>, note: Option<String>) {
        if let Some(origin) = self.origin(id) {
            origin.folder = folder.as_deref().and_then(filled);
            origin.note = note.as_deref().and_then(filled);
        }
    }

    /// Once it's clear that it may be seen.
    pub fn write_folder(&mut self, id: Id, folder: &str) {
        if let Some(origin) = self.origin(id) {
            origin.folder = filled(folder);
        }
    }

    fn origin(&mut self, id: Id) -> Option<&mut Origin> {
        let inside = self.eggs.iter_mut().map(|e| &mut e.inside);
        self.creatures.iter_mut().chain(inside).find(|c| c.id == id).map(|c| &mut c.origin)
    }
}

/// Without the spaces around it, if there's anything left.
fn filled(text: &str) -> Option<String> {
    Some(text.trim().to_string()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Breeding, testing};

    fn on(day: i64) -> Now {
        Now { ms: day as u64 * 86_400_000, day, minute: 0 }
    }

    fn about(category: &str) -> Task {
        Task { category: Some(category.into()), ..Task::default() }
    }

    /// You send a message, and your agent answers.
    fn work(world: &mut World, catalog: &Catalog, task: &Task, now: Now) -> Vec<News> {
        let mut news = world.turn(catalog, now);
        news.extend(world.finish_task(catalog, task, now));
        news
    }

    /// The first day with a starter.
    fn started(seed: u64) -> (Catalog, World) {
        let (catalog, mut world) = (testing::catalog(), World::new(seed));
        world.choose_starter(&catalog, "starter-1", on(1));
        (catalog, world)
    }

    #[test]
    fn a_trait_that_we_threw_out_doesnt_break_anything() {
        let (catalog, mut world) = started(5);
        let origin = Origin { how: How::Found, at: on(1), category: None, folder: None, note: None };
        let parents = ["starter-1", "starter-2"].map(|kind| {
            let mut it = world.found(kind, origin.clone());
            it.traits = vec!["rhyming".into(), "royal".into()];
            let id = it.id;
            world.creatures.push(it);
            id
        });
        let mut world: World = serde_json::from_str(&serde_json::to_string(&world).unwrap()).unwrap();
        let known = |id: &String| crate::Trait::get(id).is_some();
        let children: Vec<_> = (0..60).filter_map(|_| world.child(&catalog, parents, on(2))).collect();
        assert!(children.iter().all(|c| c.traits.iter().all(known)));
        assert!(
            children.iter().any(|c| c.traits.contains(&"royal".to_string())),
            "the other one is passed on"
        );
    }

    /// Gives you one of this kind, as if it had just hatched.
    fn get(world: &mut World, kind: &str, xp: f64) -> Id {
        let origin = Origin { how: How::Found, at: on(1), category: None, folder: None, note: None };
        let creature = world.found(kind, origin);
        let form = if xp >= 500.0 { Form::Grown } else { Form::Baby };
        world.creatures.push(Creature { xp, form, ..creature });
        world.creatures.last().unwrap().id
    }

    fn hatch_all(world: &mut World, catalog: &Catalog) {
        while let Some(egg) = world.eggs.first_mut() {
            egg.turns = egg.needs;
            let id = egg.id();
            world.hatch(catalog, id, on(world.today.day));
        }
    }

    fn xp(world: &World, id: Id) -> f64 {
        world.creature(id).unwrap().xp
    }

    /// Lets a pair spend enough time together. Returns all news.
    fn befriend(world: &mut World, catalog: &Catalog, pair: [Id; 2]) -> Vec<News> {
        let mut news = world.choose_companions(catalog, &pair, on(1));
        for turn in 0..130 {
            news.extend(world.turn(catalog, on(100 + turn / 60)));
        }
        news
    }

    #[test]
    fn a_starter_looks_like_the_one_that_you_chose() {
        let catalog = testing::catalog();
        for seed in 0..300 {
            let mut world = World::new(seed);
            world.choose_starter(&catalog, "starter-1", on(1));
            let starter = &world.creatures()[0];
            assert!(starter.traits.is_empty() && !starter.has_rare_colors, "{starter:?}");
            assert_eq!(world.luck.eggs_without_rare_colors, 0);
        }
    }

    #[test]
    fn nothing_counts_before_you_chose_a_starter() {
        let (catalog, mut world) = (testing::catalog(), World::new(1));
        assert!(world.finish_task(&catalog, &about("bugs"), on(1)).is_empty());
        assert!(world.turn(&catalog, on(1)).is_empty() && world.take_break(on(1)).is_empty());
        assert!(world.choose_starter(&catalog, "bugs-common", on(1)).is_empty());
        let news = world.choose_starter(&catalog, "starter-2", on(1));
        assert_eq!(news, [News::Hatched { creature: world.creatures()[0].id }]);
        assert_eq!(world.companions(), [world.creatures()[0].id]);
        assert!(world.choose_starter(&catalog, "starter-1", on(1)).is_empty(), "only once");
    }

    #[test]
    fn the_same_seed_and_the_same_work_give_the_same_world() {
        let play = |seed| {
            let (catalog, mut world) = started(seed);
            for i in 0..200 {
                world.finish_task(&catalog, &about(["bugs", "testing"][i % 2]), on(i as i64 / 5));
                world.turn(&catalog, on(i as i64 / 5));
            }
            world
        };
        assert_eq!(play(1), play(1));
        assert_ne!(play(1), play(2));
    }

    #[test]
    fn eggs_come_quickly_at_first_and_then_at_the_latest_after_160_turns() {
        let (catalog, mut world) = started(1);
        let (mut without, mut most, mut found) = (0, 0, 0);
        for i in 0..40_000 {
            // The limits have their own test.
            world.luck.found_on.clear();
            let news = work(&mut world, &catalog, &about("bugs"), on(i / 10));
            without += 1;
            if world.stats().found > found {
                found = world.stats().found;
                assert!(news.iter().any(|n| matches!(n, News::FoundEgg { .. })));
                if found == 6 {
                    assert!(i < 250, "{i}");
                }
                most = most.max(without);
                without = 0;
            }
            hatch_all(&mut world, &catalog);
        }
        assert_eq!(most, 161);
        // One in 90, and a few more because of the guaranteed ones.
        assert!((480..600).contains(&found), "{found}");
    }

    #[test]
    fn there_are_at_most_two_a_day_and_eight_a_week() {
        let (catalog, mut world) = started(1);
        let mut days = Vec::new();
        for day in 1..200 {
            let before = world.stats().found;
            for _ in 0..200 {
                // Everybody has luck here.
                world.luck.turns_without_egg = MOST_WITHOUT;
                work(&mut world, &catalog, &about("bugs"), on(day));
                hatch_all(&mut world, &catalog);
            }
            days.push(world.stats().found - before);
        }
        assert_eq!(days.iter().max(), Some(&2));
        assert!(days.windows(7).all(|week| week.iter().sum::<u32>() == 8), "{days:?}");
    }

    #[test]
    fn what_you_found_waits_for_a_turn_that_says_what_its_about() {
        let (catalog, mut world) = started(1);
        world.luck.turns_without_egg = MOST_WITHOUT;
        assert!(!world.has_found_egg());
        world.turn(&catalog, on(1));
        assert!(world.has_found_egg());
        for task in [Task::default(), about("no-such-category")] {
            world.finish_task(&catalog, &task, on(1));
            assert!(world.has_found_egg() && world.eggs().is_empty());
        }
        world.finish_task(&catalog, &about("bugs"), on(2));
        assert!(!world.has_found_egg() && world.eggs().len() == 1);
        world.finish_task(&catalog, &about("bugs"), on(2));
        assert_eq!(world.eggs().len(), 1, "only once");
    }

    #[test]
    fn one_egg_matures_and_three_wait_but_a_starter_always_has_room() {
        let (catalog, mut world) = started(1);
        world.luck.days_without_starter = 1_000;
        for i in 0..4_000 {
            work(&mut world, &catalog, &about("bugs"), on(i / 100 + 1));
        }
        let count = |how: How| world.eggs().iter().filter(|e| e.inside.origin.how == how).count();
        assert!(count(How::Starter) >= 1);
        assert_eq!(world.eggs().iter().skip(1).filter(|e| e.needs_a_place()).count(), 3);
    }

    #[test]
    fn an_egg_gives_three_hints_and_hatches_after_its_turns() {
        for (kind, needs) in [("bugs-common", 15), ("bugs-rare", 25), ("starter-2", 40)] {
            let (catalog, mut world) = started(1);
            let task = Task { folder: Some("checkout-api".into()), ..about("bugs") };
            world.find(catalog.kind(kind).unwrap(), How::Found, &task, on(1));
            let id = world.eggs()[0].id();
            let mut hints = Vec::new();
            for turn in 1..=needs {
                assert!(world.hatch(&catalog, id, on(1)).is_empty(), "too early");
                for news in world.turn(&catalog, on(turn / 60)) {
                    match news {
                        News::Hint { egg, number, .. } => hints.push((egg, number, turn)),
                        News::ReadyToHatch { egg } => assert_eq!((egg, turn), (id, needs)),
                        other => panic!("{other:?}"),
                    }
                }
            }
            let at = |quarter: i64| (needs * quarter + 3) / 4;
            assert_eq!(hints, [(id, 1, at(1)), (id, 2, at(2)), (id, 3, at(3))]);
            assert_eq!(world.waiting(&catalog), [News::ReadyToHatch { egg: id }]);
            world.write_note(id, "while tracing a slow request");
            assert_eq!(world.hatch(&catalog, id, on(5))[0], News::Hatched { creature: id });
            let born = world.creature(id).unwrap();
            assert_eq!((born.species.to_string().as_str(), born.form, born.level()), (kind, Form::Baby, 1));
            assert_eq!(born.origin.folder.as_deref(), Some("checkout-api"));
            assert_eq!(born.origin.note.as_deref(), Some("while tracing a slow request"));
        }
    }

    #[test]
    fn only_60_turns_a_day_count() {
        let (catalog, mut world) = started(1);
        world.find(catalog.kind("starter-2").unwrap(), How::Starter, &about("bugs"), on(1));
        world.eggs[0].needs = 90;
        for _ in 0..200 {
            world.turn(&catalog, on(1));
        }
        assert_eq!((world.eggs()[0].turns, world.stats().turns), (60, 200));
        world.turn(&catalog, on(2));
        assert_eq!(world.eggs()[0].turns, 61);
    }

    #[test]
    fn you_choose_which_egg_is_next_but_not_the_one_that_matures() {
        let (catalog, mut world) = started(1);
        for _ in 0..3 {
            world.find(catalog.kind("bugs-common").unwrap(), How::Found, &about("bugs"), on(1));
        }
        let [a, b, c] = [0, 1, 2].map(|i| world.eggs()[i].id());
        assert_eq!(world.choose_next_egg(c), [News::ChoseNextEgg { egg: c }]);
        assert!(world.choose_next_egg(a).is_empty());
        assert_eq!(world.eggs().iter().map(Egg::id).collect::<Vec<_>>(), [a, c, b]);
    }

    #[test]
    fn two_of_three_eggs_are_common_and_one_that_you_have_waits_for_the_others() {
        let share = |have: &[&str]| {
            let mut common = 0;
            for seed in 0..3_000 {
                let (catalog, mut world) = started(seed * 7_919);
                for kind in have {
                    get(&mut world, kind, 0.0);
                }
                for i in 0.. {
                    work(&mut world, &catalog, &about("bugs"), on(1 + i / 8));
                    if world.stats().found > 0 {
                        break;
                    }
                }
                let egg = world.eggs().last().unwrap();
                common += u32::from(egg.inside.species.is_pure("bugs-common"));
            }
            f64::from(common) / 3_000.0
        };
        assert!((0.64..0.69).contains(&share(&[])), "{}", share(&[]));
        // The other one of its category always comes first.
        assert_eq!(share(&["bugs-common"]), 0.0);
        assert_eq!(share(&["bugs-rare"]), 1.0);
    }

    #[test]
    fn a_refined_one_is_found_three_times_as_often() {
        let (mut catalog, mut world) = started(1);
        let mut share = |catalog: &Catalog| {
            (0..10_000).filter(|_| world.draw(catalog, "bugs").unwrap().id == "bugs-rare").count()
        };
        assert!((3_100..3_600).contains(&share(&catalog)));
        catalog.kinds.iter_mut().find(|k| k.id == "bugs-rare").unwrap().is_refined = true;
        // Three thirds against two thirds.
        assert!((5_800..6_200).contains(&share(&catalog)));
    }

    #[test]
    fn a_complete_category_finds_special_eggs_from_one_that_isnt() {
        let (catalog, mut world) = started(1);
        let (mut found, mut special) = (0, 0);
        for i in 0..60_000 {
            let was_complete = world.has("bugs-common") && world.has("bugs-rare");
            let missing: Vec<_> = catalog
                .categories
                .iter()
                .filter(|c| catalog.kinds_of(&c.id).any(|k| !world.has(&k.id)))
                .collect();
            let missing: Vec<_> = missing.into_iter().map(|c| c.id.clone()).collect();
            work(&mut world, &catalog, &about("bugs"), on(i / 40));
            for egg in &world.eggs {
                let from = catalog.kind(&egg.inside.species.to_string()).unwrap().category.clone();
                match egg.inside.origin.how {
                    How::Special => {
                        assert!(was_complete && missing.contains(from.as_ref().unwrap()));
                        assert_eq!(egg.inside.origin.category.as_deref(), Some("bugs"));
                        special += 1;
                    }
                    How::Found => assert_eq!(from.as_deref(), Some("bugs")),
                    _ => continue,
                }
                found += u32::from(was_complete && !missing.is_empty());
            }
            hatch_all(&mut world, &catalog);
        }
        assert_eq!(special, world.stats().special);
        let share = f64::from(special) / f64::from(found);
        assert!((0.2..0.3).contains(&share), "{share}");
        assert!(
            catalog.kinds.iter().all(|k| world.has(&k.id)),
            "you can get everything, also with one kind of work"
        );
    }

    #[test]
    fn a_category_is_complete_once_both_have_hatched() {
        let (catalog, mut world) = started(1);
        get(&mut world, "bugs-common", 0.0);
        assert_eq!(world.progress(&catalog, "bugs"), (1, 2));
        for (kind, complete) in [("bugs-common", false), ("bugs-rare", true), ("bugs-rare", false)] {
            world.find(catalog.kind(kind).unwrap(), How::Found, &about("bugs"), on(1));
            let egg = &mut world.eggs[0];
            egg.turns = egg.needs;
            let id = egg.id();
            let news = world.hatch(&catalog, id, on(1));
            assert_eq!(news.contains(&News::CategoryComplete { category: "bugs".into() }), complete);
            let completes = complete.then(|| "bugs".to_string());
            let what = Happened::Hatched { completes, completes_all: false };
            assert_eq!(world.new_moment(on(1)).map(|m| (m.who, &m.what)), Some((id, &what)));
            assert!(world.creature(id).unwrap().is_new && world.look_at(id));
            assert!(!world.creature(id).unwrap().is_new);
        }
    }

    #[test]
    fn experience_has_daily_limits() {
        let (catalog, mut world) = started(1);
        let id = world.companions()[0];
        let everything = Task { was_stubborn: true, closed_ticket: true, ..Task::default() };
        for _ in 0..70 {
            world.finish_task(&catalog, &everything, on(1));
            world.take_break(on(1));
        }
        let first_day = 20.0 + 60.0 * 1.6 + 10.0 * 0.4 + 3.0 * 25.0 + 3.0 * 20.0 + 4.0 * 10.0;
        assert!((xp(&world, id) - first_day).abs() < 1e-6);
        world.finish_task(&catalog, &Task::default(), on(2));
        assert!((xp(&world, id) - first_day - 21.6).abs() < 1e-6);
    }

    #[test]
    fn a_guess_finds_eggs_but_doesnt_say_with_what() {
        let (catalog, mut world) = started(1);
        for category in [Some("bugs".to_string()), None] {
            let task = Task { category, is_guess: true, ..Task::default() };
            world.eggs.clear();
            for i in 0..200 {
                work(&mut world, &catalog, &task, on(2 + i / 8));
            }
            assert!(!world.eggs.is_empty());
            assert!(world.eggs.iter().all(|e| e.inside.origin.category.is_none()));
        }
        let unknown = Task::default();
        world.eggs.clear();
        for day in 30..60 {
            world.finish_task(&catalog, &unknown, on(day));
        }
        assert!(world.eggs.iter().all(|e| e.inside.origin.how == How::Starter));
    }

    #[test]
    fn a_dream_comes_true_while_it_sees_it() {
        let (catalog, mut world) = started(1);
        let id = world.companions()[0];
        // It dreams of 30 turns in a row in one folder.
        world.creatures[0].species = Species::pure("tugg");
        let task = Task { folder: Some("shop".into()), ..Task::default() };
        let row = |world: &mut World| -> Vec<_> {
            (0..30).flat_map(|_| world.finish_task(&catalog, &task, on(2))).collect()
        };
        let true_now = News::DreamCameTrue { creature: id };
        assert!(!row(&mut world).contains(&true_now), "a baby has no dream yet");
        world.creatures[0].form = Form::Grown;
        assert!(row(&mut world).contains(&true_now));
        assert!(world.creatures[0].is_holo());
        assert_eq!(world.creatures[0].dream_came_true, Some(2));
        assert!(!row(&mut world).contains(&true_now), "only once");
        assert_eq!(world.new_moment(on(2)).unwrap().what, Happened::DreamCameTrue);
    }

    #[test]
    fn a_dream_only_counts_its_own_kind_of_work() {
        let (catalog, mut world) = started(1);
        // It dreams of 24 turns about architecture.
        (world.creatures[0].species, world.creatures[0].form) = (Species::pure("pangmoo"), Form::Last);
        let id = world.companions()[0];
        let mut turn = |category: Option<&str>| {
            let task = Task { category: category.map(Into::into), ..Task::default() };
            world.finish_task(&catalog, &task, on(2)).contains(&News::DreamCameTrue { creature: id })
        };
        let ours = Some("architecture-and-technical-planning");
        for _ in 0..23 {
            assert!(!turn(ours) && !turn(Some("bugs")) && !turn(None));
        }
        assert!(turn(ours));
    }

    #[test]
    fn only_who_is_on_your_desktop_learns_and_two_share_it() {
        let (catalog, mut world) = started(1);
        let grown = get(&mut world, "bugs-common", 600.0);
        let baby = get(&mut world, "testing-common", 40.0);
        world.creatures[0].xp = 500.0;
        world.creatures[0].form = Form::Grown;
        let starter = world.companions()[0];
        world.choose_companions(&catalog, &[starter, grown], on(1));
        world.finish_task(&catalog, &Task::default(), on(1));
        assert_eq!([starter, grown, baby].map(|id| xp(&world, id)), [510.8, 610.8, 40.0]);
    }

    #[test]
    fn one_from_the_collection_only_grows_once_its_on_your_desktop() {
        let (catalog, mut world) = started(1);
        let (starter, other) = (world.companions()[0], get(&mut world, "bugs-common", 0.0));
        world.creatures[0].xp = 500.0;
        assert_eq!(
            world.finish_task(&catalog, &Task::default(), on(1))[0],
            News::ReadyToGrow { creature: starter }
        );
        world.choose_companions(&catalog, &[other], on(1));
        assert_eq!(world.waiting(&catalog), []);
        let news = world.choose_companions(&catalog, &[starter], on(1));
        assert_eq!(news, [News::ChangedCompanions, News::ReadyToGrow { creature: starter }]);
    }

    #[test]
    fn it_grows_with_the_next_turn_after_level_10_and_when_you_see_it() {
        let (catalog, mut world) = started(1);
        let id = world.companions()[0];
        world.creatures[0].xp = 479.0;
        let news = world.finish_task(&catalog, &Task::default(), on(1));
        assert!(news.contains(&News::LevelUp { creature: id, level: 10 }));
        assert!(world.creature(id).unwrap().will_grow());
        assert!(world.grow(id, on(1)).is_empty(), "not in the middle of nowhere");
        let news = world.finish_task(&catalog, &Task::default(), on(1));
        assert_eq!(news, [News::ReadyToGrow { creature: id }]);
        assert_eq!(world.waiting(&catalog), news);
        assert_eq!(world.grow(id, on(1)), [News::Grew { creature: id, form: Form::Grown }]);
        assert!(world.grow(id, on(1)).is_empty() && world.waiting(&catalog).is_empty());
        assert_eq!(world.creatures[0].grew, [Grew { form: Form::Grown, day: 1 }]);
        assert_eq!(world.lately().next().unwrap().what, Happened::Grew(Form::Grown));
    }

    #[test]
    fn it_can_look_younger_until_it_grows_again() {
        let (catalog, mut world) = started(1);
        let id = world.companions()[0];
        world.creatures[0].form = Form::Grown;
        assert_eq!(world.choose_look(id, Form::Last), [], "it isn't there yet");
        assert_eq!(world.choose_look(id, Form::Grown), []);
        assert_eq!(world.choose_look(id, Form::Baby), [News::ChangedLook { creature: id }]);
        assert_eq!((world.creatures()[0].look(), world.creatures()[0].form), (Form::Baby, Form::Grown));
        world.creatures[0].xp = 3_125.0;
        world.finish_task(&catalog, &Task::default(), on(1));
        world.grow(id, on(1));
        assert_eq!(world.creatures()[0].look(), Form::Last);
    }

    /// The table in the docs: after 230 days with work, more than 99% have both. After 115, it's 3%, 86% and 11%.
    #[test]
    fn the_other_starters_come_later_and_both_within_a_full_year() {
        let after = |days: i64| {
            let mut counts = [0; 3];
            for seed in 0..1_000 {
                let (catalog, mut world) = started(seed);
                for day in 1..=days {
                    world.finish_task(&catalog, &Task::default(), on(day));
                }
                counts[world.eggs().len()] += 1;
            }
            counts
        };
        assert!(after(230)[2] > 985, "{:?}", after(230));
        let [none, one, both] = after(115);
        assert!((10..60).contains(&none) && (820..900).contains(&one) && (70..150).contains(&both));
    }

    #[test]
    fn one_in_15_has_rare_colors_and_bad_luck_ends() {
        let mut world = World::new(1);
        let share = |world: &mut World, luck: f64| {
            (0..30_000).filter(|_| world.roll_colors(luck)).count() as f64 / 30_000.0
        };
        let normal = share(&mut world, 1.0);
        assert!((1.0 / 15.0..1.2 / 15.0).contains(&normal), "{normal}");
        assert!((2.7 / 15.0..3.3 / 15.0).contains(&share(&mut world, 3.0)));
        let mut after_bad_luck = 0;
        for _ in 0..30_000 {
            world.luck.eggs_without_rare_colors = BAD_LUCK;
            after_bad_luck += u32::from(world.roll_colors(1.0));
        }
        assert!((5_700..6_300).contains(&after_bad_luck), "three times as likely: {after_bad_luck}");
    }

    #[test]
    fn nobody_breeds_by_default_but_everybody_can_become_friends() {
        let (catalog, mut world) = started(1);
        let pair = ["bugs-common", "bugs-rare"].map(|kind| get(&mut world, kind, 500.0));
        let news = befriend(&mut world, &catalog, pair);
        let steps: Vec<_> = news.iter().filter(|n| matches!(n, News::PairStep { .. })).cloned().collect();
        assert_eq!(steps, [1, 2, 3, 4, 5].map(|step| News::PairStep { pair, step }));
        assert_eq!(news.len(), 6, "and they changed the companions: {news:?}");
        assert!(world.lay(&catalog, pair, on(200)).is_empty());
    }

    #[test]
    fn two_grown_ones_that_spent_enough_time_together_lay_an_egg() {
        let (mut catalog, mut world) = started(1);
        catalog.breeding = Breeding::SameCategory;
        let pair = ["bugs-common", "bugs-rare"].map(|kind| get(&mut world, kind, 500.0));
        for kind in &catalog.kinds[..3] {
            world.find(kind, How::Found, &about("bugs"), on(1));
        }
        let news = befriend(&mut world, &catalog, pair);
        assert_eq!(news.iter().filter(|n| **n == News::ReadyToLay { pair }).count(), 1);
        assert!(world.waiting(&catalog).contains(&News::ReadyToLay { pair }), "it waits for you");

        let news = world.lay(&catalog, [pair[1], pair[0]], on(200));
        let egg = &world.eggs()[1];
        assert_eq!(news, [News::LaidEgg { pair, egg: egg.id() }], "it's the next one");
        assert_eq!((egg.needs, egg.inside.species.to_string().as_str()), (25, "bugs-common+bugs-rare"));
        assert_eq!(egg.inside.parents(), Some(pair));
        assert!(egg.inside.shell.0.contains(&"bugs-rare".to_string()));
        assert!(world.lay(&catalog, pair, on(200)).is_empty(), "first they need more time");
        assert_eq!((world.pairs()[0].step(), world.pairs()[0].turns), (5, 0));
    }

    #[test]
    fn two_that_dont_fit_need_more_time_and_remember_each_other() {
        let (mut catalog, mut world) = started(1);
        for (i, tone) in ["gentle", "warlike", "hungry", "gentle"].iter().enumerate() {
            catalog.kinds[i].tones = vec![tone.to_string()];
        }
        let ids = [0, 1, 2, 3].map(|i: usize| get(&mut world, &catalog.kinds[i].id.clone(), 500.0));
        for other in [1, 2, 3] {
            world.choose_companions(&catalog, &[ids[0], ids[other]], on(1));
            world.turn(&catalog, on(1));
        }
        assert_eq!(world.pairs().iter().map(|p| p.needs).collect::<Vec<_>>(), [120, 90, 60]);
        world.choose_companions(&catalog, &[ids[1], ids[0]], on(1));
        world.turn(&catalog, on(1));
        assert_eq!((world.pairs().len(), world.pairs()[0].turns), (3, 2));
    }

    #[test]
    fn two_that_you_separate_go_on_later_where_they_were() {
        let (catalog, mut world) = started(1);
        let pair = ["bugs-common", "bugs-rare"].map(|kind| get(&mut world, kind, 500.0));
        assert_eq!(world.separate(&catalog, on(1)), [], "there's only one");
        world.choose_companions(&catalog, &pair, on(3));
        world.choose_companions(&catalog, &[pair[1], pair[0]], on(4));
        for _ in 0..20 {
            world.turn(&catalog, on(4));
        }
        let together = world.together().unwrap();
        assert_eq!((together.turns, together.since), (20, Some(3)), "they didn't meet again");
        assert_eq!(world.separate(&catalog, on(5)), [News::ChangedCompanions]);
        assert_eq!((world.companions(), world.together()), (&[pair[1]][..], None));
        world.choose_companions(&catalog, &pair, on(9));
        assert_eq!(world.together().map(|p| (p.turns, p.since)), Some((20, Some(9))));
    }

    #[test]
    fn babies_cant_be_in_a_pair_and_relatives_have_no_eggs() {
        let (mut catalog, mut world) = started(1);
        catalog.breeding = Breeding::Everybody;
        let [a, b] = ["bugs-common", "bugs-rare"].map(|kind| get(&mut world, kind, 500.0));
        let baby = get(&mut world, "testing-rare", 0.0);
        assert!(world.choose_companions(&catalog, &[a, baby], on(1)).is_empty());
        assert!(world.choose_companions(&catalog, &[a, a], on(1)).is_empty());
        assert!(world.choose_companions(&catalog, &[], on(1)).is_empty());
        assert!(world.choose_companions(&catalog, &[Id(999)], on(1)).is_empty());
        assert!(!world.can_breed(&catalog, a, baby) && world.can_breed(&catalog, a, b));
        let mut children = Vec::new();
        for _ in 0..2 {
            befriend(&mut world, &catalog, [a, b]);
            world.lay(&catalog, [a, b], on(200));
            hatch_all(&mut world, &catalog);
            let child = world.creatures.last_mut().unwrap();
            child.form = Form::Grown;
            children.push(child.id);
        }
        assert!(!world.can_breed(&catalog, a, children[0]), "a parent");
        assert!(!world.can_breed(&catalog, children[0], children[1]), "siblings");
        assert!(!world.can_breed(&catalog, world.creatures()[0].id, children[0]), "the starter is a baby");
    }

    #[test]
    fn a_kind_that_was_removed_breaks_nothing() {
        let (mut catalog, mut world) = started(1);
        catalog.breeding = Breeding::Everybody;
        let pair = ["gone", "bugs-rare"].map(|kind| get(&mut world, kind, 500.0));
        befriend(&mut world, &catalog, pair);
        assert_eq!(world.lay(&catalog, pair, on(200)).len(), 1);
        for _ in 0..60 {
            world.turn(&catalog, on(201));
        }
        let egg = world.eggs()[0].id();
        assert_eq!(world.hatch(&catalog, egg, on(201)).len(), 1);
    }

    #[test]
    fn the_origin_can_be_written_after_the_find_for_an_egg_and_a_creature() {
        let (catalog, mut world) = started(1);
        world.find(catalog.kind("bugs-common").unwrap(), How::Found, &about("bugs"), on(1));
        let id = world.eggs()[0].id();
        world.write_origin(id, Some("checkout-api".into()), Some("while tracing".into()));
        hatch_all(&mut world, &catalog);
        let origin = |world: &World| {
            let origin = &world.creature(id).unwrap().origin;
            (origin.folder.clone(), origin.note.clone(), origin.category.clone())
        };
        let bugs = Some("bugs".to_string());
        assert_eq!(origin(&world), (Some("checkout-api".into()), Some("while tracing".into()), bugs.clone()));
        world.write_origin(id, None, Some("Fixing something".into()));
        assert_eq!(origin(&world), (None, Some("Fixing something".into()), bugs));
        world.write_origin(Id(999), None, None);
    }

    #[test]
    fn your_own_name_can_be_taken_away_again() {
        let (_, mut world) = started(1);
        let id = world.companions()[0];
        world.rename(id, " Martin ");
        assert_eq!(world.creatures()[0].name.as_deref(), Some("Martin"));
        world.rename(id, "");
        assert_eq!(world.creatures()[0].name, None);
        world.rename(id, &"\u{e4}".repeat(40));
        assert_eq!(world.creatures()[0].name.as_ref().unwrap().chars().count(), LONGEST_NAME);
    }
}
