//! A collection to show around: every age, rare colors, traits, earned dreams, and always an egg that's about to
//! hatch. Only for the demo.

use crate::{
    Catalog, Creature, Egg, Form, Grew, Happened, How, Id, Kind, Moment, News, Now, Origin, Pair, Rarity,
    Species, TURNS_A_DAY, Today, Trait, World, xp_for,
};

/// The levels, one after the other. From just hatched to far beyond the last form.
const LEVELS: [u32; 12] = [3, 62, 12, 27, 7, 41, 19, 33, 1, 25, 48, 15];
/// The same for the children, one from each pair. The first one hatched today.
const CHILDREN: [u32; 8] = [4, 31, 14, 8, 43, 22, 2, 17];
/// Which of them is a holo, and which one has a rare trait for sure.
const HOLO: usize = 1;
const SPECIAL: usize = 2;

impl World {
    /// Adds most of the kinds that are missing, and lets everybody have their own age.
    pub fn show_everything(&mut self, catalog: &Catalog, now: Now, is_drawn: impl Fn(&Species) -> bool) {
        let on = |ago: i64| Now { ms: now.ms - ago as u64 * 86_400_000, day: now.day - ago, ..now };
        let missing: Vec<&Kind> = catalog.kinds.iter().filter(|k| !self.has(&k.id)).collect();
        for (i, kind) in missing.iter().enumerate() {
            // Some stay a black shape in the book.
            if i % 6 == 5 {
                continue;
            }
            let at = on(90 - (i as i64 * 7) % 80);
            let how = if kind.rarity == Rarity::Starter { How::Starter } else { How::Found };
            let origin = Origin { how, at, category: kind.category.clone(), folder: None, note: None };
            let it = Creature { hatched: Some(at), ..self.found(&kind.id, origin) };
            self.creatures.push(it);
        }
        let traits: Vec<_> = Trait::all().iter().filter(|t| !t.is_later).collect();
        for (i, c) in self.creatures.iter_mut().enumerate() {
            let level = if self.companions.contains(&c.id) { 38 } else { LEVELS[i % LEVELS.len()] };
            c.pretend_level(level, now);
            c.has_rare_colors |= i % 5 == 2;
            if i % 4 == 1 {
                let fits = traits.iter().cycle().skip(i * 5).find(|t| t.fits(&c.species));
                c.traits = fits.map(|t| t.id.clone()).into_iter().collect();
            }
            if c.form == Form::Last && i % 3 == 0 && c.dream().is_some() {
                c.dream_came_true = Some(now.day - 2);
            }
        }
        self.eggs.clear();
        self.add_eggs(catalog, now);
        if let Some(egg) = self.eggs.first_mut() {
            // Far enough for two hints.
            egg.turns = egg.needs * 2 / 3;
        }
        self.add_families(catalog, now, is_drawn);
        self.lately.clear();
        let quiet = |c: &&Creature| !self.companions.contains(&c.id) && c.parents().is_none();
        let some: Vec<_> = self.creatures.iter().filter(quiet).map(|c| (c.id, c.form)).collect();
        let of = |form| some.iter().find(|(_, f)| *f == form).map(|(id, _)| *id);
        let hatched = Happened::Hatched { completes: None, completes_all: false };
        let egg = self.eggs.last().map(Egg::id);
        let story = [
            (3, of(Form::Last), Happened::Grew(Form::Last)),
            (2, of(Form::Baby), hatched),
            (1, of(Form::Grown), Happened::Grew(Form::Grown)),
            (0, egg, Happened::Found),
        ];
        for (ago, who, what) in story {
            self.lately.extend(who.map(|who| Moment { at: on(ago), who, what, is_seen: true }));
        }
    }

    /// For the picture of a collection that's half full: babies and grown-ups, some in rare colors and a few holos,
    /// but no last form, because the website doesn't show those.
    pub fn show_half(&mut self, now: Now) {
        for (i, c) in self.creatures.iter_mut().enumerate() {
            c.pretend_level(if i % 5 < 2 { 4 } else { 18 }, now);
            c.has_rare_colors |= i % 7 == 3;
            if i % 11 == 4 && c.dream().is_some() {
                c.dream_came_true = Some(now.day - 2);
            }
        }
    }

    /// Some pairs with a child each, and one whose egg waits. Without breeding, there's none. Children that you can
    /// see come first.
    fn add_families(&mut self, catalog: &Catalog, now: Now, is_drawn: impl Fn(&Species) -> bool) {
        let mut pairs = self.pretend_pairs(catalog);
        pairs.sort_by_key(|who| {
            let [a, b] = who.map(|id| self.creature(id).map(|c| c.species.kinds()[0].to_string()));
            !a.zip(b).is_some_and(|(a, b)| is_drawn(&Species::of(&a, &b)))
        });
        // The second pair has the egg, so that there's one even with few pairs.
        let mut levels = CHILDREN.into_iter().enumerate();
        for (i, who) in pairs.into_iter().take(CHILDREN.len() + 1).enumerate() {
            let hatched = who.iter().filter_map(|id| self.creature(*id)?.hatched).map(|at| at.day).max();
            // Its parents were there first.
            let free = (now.day - hatched.unwrap_or(now.day)).max(0);
            let ago = |part: i64| {
                let days = free * part / 4;
                Now { ms: now.ms - days as u64 * 86_400_000, day: now.day - days, ..now }
            };
            let is_egg = i == 1;
            let laid = if is_egg { now } else { ago(2) };
            let Some(mut child) = self.child(catalog, who, laid) else { continue };
            self.pairs.push(Pair { who, turns: 0, needs: 90, eggs: 1, since: Some(ago(3).day) });
            if is_egg {
                self.eggs.push(Egg::new(child, Rarity::Rare));
                continue;
            }
            let Some((n, level)) = levels.next() else { break };
            child.hatched = Some(if n == 0 { now } else { ago(1) });
            child.pretend_level(level, now);
            if n == HOLO {
                child.dream_came_true = Some(now.day);
            }
            if n == SPECIAL && child.traits.is_empty() {
                let first = Trait::all().iter().find(|t| !t.is_later);
                child.traits.extend(first.map(|t| t.id.clone()));
            }
            self.creatures.push(child);
        }
    }

    /// Pairs that could have a child right now. Those that are together or had one aren't in it.
    fn pretend_pairs(&self, catalog: &Catalog) -> Vec<[Id; 2]> {
        let of = |kind: &Kind| {
            let is_free = |c: &&Creature| c.species.is_pure(&kind.id) && !self.companions.contains(&c.id);
            self.creatures.iter().find(is_free).map(|c| c.id)
        };
        let pairs = catalog.pairs().into_iter().filter_map(|(a, b)| Some([of(a)?, of(b)?]));
        let pairs = pairs.map(|[a, b]| [a.min(b), a.max(b)]);
        let is_free = |who: &[Id; 2]| self.pairs.iter().all(|p| p.who != *who);
        pairs.filter(|[a, b]| self.can_breed(catalog, *a, *b)).filter(is_free).collect()
    }

    /// Two are on your desktop, and halfway. You can see their child once it's there.
    pub fn pretend_to_be_together(
        &mut self,
        catalog: &Catalog,
        now: Now,
        is_drawn: impl Fn(&Species) -> bool,
    ) -> Vec<News> {
        let can_be_seen = |who: &[Id; 2]| {
            let [a, b] = who.map(|id| self.creature(id).map(|c| &c.species));
            a.zip(b).is_some_and(|(a, b)| a.children(b).iter().all(&is_drawn))
        };
        let Some(who) = self.pretend_pairs(catalog).into_iter().rfind(can_be_seen) else { return vec![] };
        let news = self.choose_companions(catalog, &who, Now { day: now.day - 2, ..now });
        for p in self.pairs.iter_mut().filter(|p| p.who == who) {
            p.turns = p.needs * 3 / 5;
        }
        news
    }

    /// The two on your desktop make an egg right now. If there's only one, two others come first.
    pub fn pretend_to_be_close(
        &mut self,
        catalog: &Catalog,
        now: Now,
        is_drawn: impl Fn(&Species) -> bool,
    ) -> Vec<News> {
        let mut news = Vec::new();
        if !self.together().is_some_and(|p| self.can_breed(catalog, p.who[0], p.who[1])) {
            news = self.pretend_to_be_together(catalog, now, is_drawn);
        }
        let Some(pair) = self.together().map(|p| p.who) else { return news };
        for p in self.pairs.iter_mut().filter(|p| p.who == pair) {
            p.turns = p.needs;
        }
        news.push(News::ReadyToLay { pair });
        news
    }

    /// You haven't looked at one that completed its category yet.
    pub fn pretend_to_be_new(&mut self, catalog: &Catalog, now: Now) {
        let is_rare = |c: &&Creature| {
            let kind = catalog.kind(&c.species.to_string());
            let is_full = |category: &String| {
                let (have, all) = self.progress(catalog, category);
                have == all
            };
            c.form == Form::Baby
                && kind.is_some_and(|k| k.rarity == Rarity::Rare && k.category.as_ref().is_some_and(is_full))
        };
        let Some(id) = self.creatures.iter().find(is_rare).map(|c| c.id) else { return };
        for c in self.creatures.iter_mut().filter(|c| c.id == id) {
            (c.is_new, c.hatched) = (true, Some(now));
        }
        let kind = self.creature(id).map(|c| c.species.to_string()).unwrap_or_default();
        let completes = catalog.kind(&kind).and_then(|k| k.category.clone());
        self.happened(id, Happened::Hatched { completes, completes_all: false }, now);
    }

    /// The egg that matures is a special one, and halfway. Without a complete category or one that isn't, nothing changes.
    pub fn pretend_to_find_special(&mut self, catalog: &Catalog, now: Now) {
        let is_full = |category: &str| {
            let (have, all) = self.progress(catalog, category);
            have == all
        };
        let full = catalog.categories.iter().find(|c| is_full(&c.id)).map(|c| c.id.clone());
        let is_missing = |k: &&Kind| {
            k.rarity != Rarity::Starter && !self.has(&k.id) && !k.category.as_deref().is_some_and(is_full)
        };
        let missing: Vec<_> = catalog.kinds.iter().filter(is_missing).collect();
        let Some((category, kind)) = full.zip(self.random.pick(&missing).copied()) else { return };
        let origin =
            Origin { how: How::Special, at: now, category: Some(category), folder: None, note: None };
        let mut egg = Egg::new(self.found(&kind.id, origin), kind.rarity);
        egg.turns = egg.needs / 2;
        self.eggs.retain(|egg| egg.is_bred());
        self.eggs.insert(0, egg);
        self.add_eggs(catalog, now);
    }

    /// Nothing more counts today.
    pub fn pretend_to_be_full(&mut self, now: Now) {
        self.today = Today { day: now.day, turns: TURNS_A_DAY + 1, ..self.today.clone() };
    }

    /// One more turn, as if every day was new. There's always another egg.
    pub fn hurry(&mut self, catalog: &Catalog, now: Now) -> Vec<News> {
        self.today.turns = 0;
        self.add_eggs(catalog, now);
        self.turn(catalog, now)
    }

    /// The one on your desktop grows up. After its last form, it starts again as a baby.
    pub fn pretend_to_grow(&mut self) -> Vec<News> {
        let Some(c) = self.companion_mut() else { return vec![] };
        let next = c.form.next().unwrap_or_else(|| {
            c.form = Form::Baby;
            Form::Grown
        });
        c.looks_like = None;
        c.xp = xp_for(next.level()) + 1.0;
        c.is_ready_to_grow = true;
        vec![News::ChangedLook { creature: c.id }, News::ReadyToGrow { creature: c.id }]
    }

    /// Whoever is on your desktop gets just enough experience for the next level.
    pub fn pretend_to_level_up(&mut self) -> Vec<News> {
        let here = self.creatures.iter_mut().filter(|c| self.companions.contains(&c.id));
        here.map(|c| {
            let level = c.level() + 1;
            c.xp = c.xp.max(xp_for(level));
            News::LevelUp { creature: c.id, level }
        })
        .collect()
    }

    /// Its dream comes true, also if that has already happened.
    pub fn pretend_to_dream(&mut self, now: Now) -> Vec<News> {
        let Some(c) = self.companion_mut() else { return vec![] };
        // A baby has no dream yet.
        c.form = c.form.max(Form::Grown);
        c.xp = c.xp.max(xp_for(c.form.level()) + 1.0);
        c.dream_came_true = Some(now.day);
        vec![News::DreamCameTrue { creature: c.id }]
    }

    /// Gives the one on your desktop other colors and traits.
    pub fn dress(
        &mut self,
        has_rare_colors: bool,
        is_holo: bool,
        traits: Vec<String>,
        now: Now,
    ) -> Vec<News> {
        let Some(c) = self.companion_mut() else { return vec![] };
        c.has_rare_colors = has_rare_colors;
        c.dream_came_true = is_holo.then_some(c.dream_came_true.unwrap_or(now.day));
        c.traits = traits;
        vec![News::ChangedLook { creature: c.id }]
    }

    /// The egg that matures hatches right now.
    pub fn pretend_to_hatch(&mut self, catalog: &Catalog, now: Now) -> Vec<News> {
        self.add_eggs(catalog, now);
        let Some(egg) = self.eggs.first_mut() else { return vec![] };
        egg.turns = egg.needs;
        vec![News::ReadyToHatch { egg: egg.id() }]
    }

    /// So that your clankemon stays on the desktop.
    pub fn remove_eggs(&mut self) {
        self.eggs.clear();
    }

    fn companion_mut(&mut self) -> Option<&mut Creature> {
        let id = *self.companions.first()?;
        self.creatures.iter_mut().find(|c| c.id == id)
    }

    /// Those that you don't have yet come first.
    fn add_eggs(&mut self, catalog: &Catalog, now: Now) {
        while self.eggs.len() < 3 {
            let kinds = || catalog.kinds.iter().filter(|k| k.rarity != Rarity::Starter);
            let is_new =
                |k: &&Kind| !self.has(&k.id) && !self.eggs.iter().any(|e| e.inside.species.is_pure(&k.id));
            let mut from: Vec<_> = kinds().filter(is_new).collect();
            if from.is_empty() {
                from = kinds().collect();
            }
            let Some(kind) = self.random.pick(&from).copied() else { return };
            let category = kind.category.clone();
            let origin = Origin { how: How::Found, at: now, category, folder: None, note: None };
            let inside = self.found(&kind.id, origin);
            self.eggs.push(Egg::new(inside, kind.rarity));
        }
    }
}

impl Creature {
    /// With the form that belongs to this level, and the days when it grew.
    fn pretend_level(&mut self, level: u32, now: Now) {
        self.xp = xp_for(level) + 1.0;
        (self.is_ready_to_grow, self.is_new) = (false, false);
        self.tasks = level * 9;
        self.form = Form::Baby;
        self.grew.clear();
        let hatched = self.hatched.map_or(now.day - 60, |at| at.day);
        while let Some(next) = self.form.next().filter(|f| level >= f.level()) {
            self.form = next;
            let day = (hatched + i64::from(next.level())).min(now.day);
            self.grew.push(Grew { form: next, day });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn the_scenes_for_the_pages_work() {
        let mut catalog = testing::catalog();
        catalog.breeding = crate::Breeding::SameCategory;
        let now = Now { ms: 1_800_000_000_000, day: 20_000, minute: 600 };
        let mut world = World::new(3);
        world.choose_starter(&catalog, "starter-1", now);
        world.show_everything(&catalog, now, |_| false);
        assert_eq!((world.lately().count(), world.new_moment(now)), (4, None));
        assert_eq!(world.pairs().iter().filter(|p| p.eggs == 1).count(), 9);
        let all: Vec<_> = world.creatures().iter().filter(|c| c.parents().is_some()).collect();
        assert_eq!(all.len(), 8);
        for form in [Form::Baby, Form::Grown, Form::Last] {
            assert!(all.iter().filter(|c| c.form == form).count() >= 2, "{form:?}");
        }
        assert_eq!(all.iter().filter(|c| c.is_holo()).count(), 1);
        assert!(all.iter().any(|c| !c.traits.is_empty()));
        for child in all {
            let parents = child.parents().unwrap().map(|id| world.creature(id).unwrap().hatched.unwrap().day);
            let (laid, hatched) = (child.origin.at.day, child.hatched.unwrap().day);
            assert!(parents.iter().all(|day| *day <= laid) && laid <= hatched && hatched <= now.day);
        }
        world.pretend_to_be_new(&catalog, now);
        let what = &world.new_moment(now).unwrap().what;
        assert!(matches!(what, Happened::Hatched { completes: Some(_), .. }), "{what:?}");
        world.pretend_to_find_special(&catalog, now);
        assert!(world.eggs()[0].is_special() && world.eggs().iter().skip(1).all(|egg| !egg.is_special()));
        for _ in 0..500 {
            world.hurry(&catalog, now);
            world.pretend_to_hatch(&catalog, now);
            let ready: Vec<_> = world.eggs().iter().filter(|e| e.is_ready()).map(Egg::id).collect();
            for egg in ready {
                world.hatch(&catalog, egg, now);
            }
        }
        let children = |world: &World| world.creatures().iter().filter(|c| c.parents().is_some()).count();
        assert_eq!(children(&world), 9, "the egg that waited hatched, too");
        assert_eq!(world.pretend_to_be_together(&catalog, now, |_| false), [], "nobody would see the child");
        world.pretend_to_be_together(&catalog, now, |_| true);
        assert_eq!(world.together().map(Pair::step), Some(3));
        for eggs in 1..4 {
            let news = world.pretend_to_be_close(&catalog, now, |_| true);
            let Some(News::ReadyToLay { pair }) = news.last().cloned() else { panic!("{news:?}") };
            assert_eq!(world.lay(&catalog, pair, now).len(), 1);
            assert_eq!(world.together().map(|p| (p.eggs, p.turns)), Some((eggs, 0)));
        }
    }

    #[test]
    fn it_has_every_age_and_always_another_egg() {
        let catalog = testing::catalog();
        let now = Now { ms: 1_800_000_000_000, day: 20_000, minute: 600 };
        let mut world = World::new(3);
        world.choose_starter(&catalog, "starter-1", now);
        world.show_everything(&catalog, now, |_| false);
        for form in [Form::Baby, Form::Grown, Form::Last] {
            assert!(world.creatures().iter().filter(|c| c.form == form).count() > 15, "{form:?}");
        }
        assert!(world.creatures().iter().any(|c| c.has_rare_colors));
        assert!(world.creatures().iter().any(|c| !c.traits.is_empty()));
        assert!(world.creatures().len() < catalog.kinds.len(), "some are still to find");
        assert!(world.waiting(&catalog).is_empty(), "nothing happens before somebody looks");

        let mut hatched = 0;
        for _ in 0..500 {
            for news in world.hurry(&catalog, now) {
                if let News::ReadyToHatch { egg } = news {
                    hatched += 1;
                    world.hatch(&catalog, egg, now);
                }
            }
        }
        assert!(hatched > 5, "{hatched}");
        let mut forms = Vec::new();
        for _ in 0..4 {
            let news = world.pretend_to_grow();
            let Some(News::ReadyToGrow { creature }) = news.last() else { panic!("{news:?}") };
            assert_eq!(world.grow(*creature, now).len(), 1);
            forms.push(world.creatures()[0].form);
        }
        assert_eq!(forms, [Form::Grown, Form::Last, Form::Grown, Form::Last]);
        world.dress(true, false, vec!["golden".into()], now);
        assert!(world.creatures()[0].has_rare_colors && !world.creatures()[0].is_holo());
        let level = world.creatures()[0].level() + 1;
        let news = world.pretend_to_level_up();
        assert_eq!(news, [News::LevelUp { creature: world.creatures()[0].id, level }]);
        assert_eq!(world.creatures()[0].level(), level);
        assert_eq!(world.pretend_to_dream(now).len(), 1);
        assert!(world.creatures()[0].is_holo());
    }
}
