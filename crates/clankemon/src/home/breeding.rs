//! Breeding: you choose two here. The rest happens on your desktop, where they need time together.

use clankemon_art::Form;
use clankemon_core::{Creature, Egg, Form as Reached, Harmony, Id, News, Pair, RANKS, Species};
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px, rgb,
};
use gpui_kit::component::{ActiveTheme as _, button::ButtonVariants as _, h_flex, v_flex};

use super::{
    Home, Page,
    collection::best,
    parts::{self, button, card, count, note, over, strong, text_of, title},
};
use crate::{game::Game, look, names, pictures::Subject};

const NARROW: f32 = 760.;

#[derive(Default)]
pub struct Breeding {
    pub chosen: [Option<Id>; 2],
}

/// Why somebody can't have a child, here and now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Baby,
    /// It has the level, and grows up soon.
    Growing,
    Family,
    /// Their kinds can't have one, or not yet. So it isn't offered at all.
    NeverFits,
}

impl Problem {
    pub fn text(self) -> &'static str {
        match self {
            Self::Baby => "Below level 10",
            Self::Growing => "About to evolve",
            Self::Family => "Related",
            Self::NeverFits => "Not compatible",
        }
    }
}

/// Two kinds that can have a child, but not today.
struct NotYet {
    /// Whom you have of them.
    who: [Option<Creature>; 2],
    kinds: [String; 2],
    why: String,
    /// Where you find the one that's missing.
    category: Option<Option<String>>,
}

impl Home {
    pub(super) fn breeding(&mut self, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let pair = game.together().cloned();
        let (now, later) = (self.possible(cx), self.not_yet(cx));
        let all = game.pairs().len();
        let born = |[a, b]: &&[String; 2]| {
            let species = Species::of(a, b);
            game.world.creatures().iter().any(|c| c.species == species)
        };
        let born = game.pairs().iter().filter(born).count();
        let head = h_flex()
            .justify_between()
            .child(title("Breeding"))
            .when(all > 0 && !now.is_empty() || born > 0, |d| {
                d.child(note(format!("Hybrids discovered: {born} of {all}"), cx).text_size(px(13.)))
            });
        self.forget_who_left(cx);
        if self.breeding.chosen == [None; 2]
            && let Some([a, b]) = now.first()
        {
            self.breeding.chosen = [Some(*a), Some(*b)];
        }
        let is_empty = pair.is_none() && now.is_empty() && self.breeding.chosen == [None; 2];
        let stage = match &pair {
            Some(pair) => self.together(pair, cx),
            None if is_empty => self.empty_stage(cx),
            None => self.stage(cx),
        };
        let families = self.families(cx);
        let now: Vec<_> = now
            .into_iter()
            .filter(|two| pair.as_ref().is_none_or(|p| !p.who.contains(&two[0]) && !p.who.contains(&two[1])))
            .map(|two| self.possible_row(two, cx))
            .collect();
        // Before you have a pair, only the one that's closest helps.
        let most = if is_empty { 1 } else { usize::MAX };
        let later: Vec<_> = later.into_iter().take(most).map(|it| self.not_yet_row(it, cx)).collect();
        let list =
            |name: &str, rows: Vec<AnyElement>, wide: f32, cx: &Context<Self>| {
                let columns = if wide < NARROW { 1. } else { 2. };
                let one = ((wide - (columns - 1.) * 16.) / columns).floor();
                let rows = rows.into_iter().map(|row| div().w(px(one)).child(row));
                (rows.len() > 0).then(|| {
                    v_flex().pt(px(26.)).gap(px(12.)).child(over(name, cx)).child(
                        h_flex().flex_wrap().items_start().gap_x(px(16.)).gap_y(px(12.)).children(rows),
                    )
                })
            };
        v_flex()
            .child(head)
            .child(stage.mt(px(12.)))
            .children(list("Your pairs", families, self.wide, cx))
            .children(list("Available pairs", now, self.wide, cx))
            .children(list(if is_empty { "Next pair" } else { "Not available yet" }, later, self.wide, cx))
    }

    /// Opens the page with this one chosen.
    pub(super) fn breed(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        self.take_for_breeding(0, id, cx);
        self.visit(Page::Breeding, window, cx);
    }

    /// The same, for the ones that you have of these kinds.
    pub(super) fn breed_kinds(&mut self, kinds: &[String; 2], window: &mut Window, cx: &mut Context<Self>) {
        let game = self.game.read(cx);
        let [a, b] = kinds.each_ref().map(|kind| best(game, kind).map(|it| it.id));
        if let (Some(a), Some(b)) = (a, b)
            && game.can_have_child(a, b)
        {
            self.breeding.chosen = [Some(a), Some(b)];
        }
        self.visit(Page::Breeding, window, cx);
    }

    pub(super) fn take_for_breeding(&mut self, place: usize, id: Id, cx: &mut Context<Self>) {
        let game = self.game.read(cx);
        let other = &mut self.breeding.chosen[1 - place];
        if other.is_some_and(|other| !game.can_have_child(id, other)) {
            *other = None;
        }
        if other.is_none() {
            // The one that fits and has grown the most. You can still change it.
            let fits = game.world.creatures().iter().filter(|c| game.can_have_child(id, c.id));
            *other = fits.max_by(|a, b| a.xp.total_cmp(&b.xp)).map(|c| c.id);
        }
        self.breeding.chosen[place] = Some(id);
        cx.notify();
    }

    fn forget_who_left(&mut self, cx: &mut Context<Self>) {
        let world = &self.game.read(cx).world;
        for place in &mut self.breeding.chosen {
            *place = place.filter(|id| world.creature(*id).is_some());
        }
    }

    /// Whether you can choose it for this place. The second one has to fit the first one.
    pub(super) fn suits(&self, place: usize, it: &Creature, cx: &gpui::App) -> Result<(), Problem> {
        let game = self.game.read(cx);
        let other = self.breeding.chosen[0].filter(|_| place == 1).and_then(|id| game.world.creature(id));
        let kinds_fit = match other {
            Some(other) => {
                other.id != it.id
                    && game.catalog.is_open_for(&it.species, &other.species)
                    && (it.species == other.species || self.is_pair(&it.species, &other.species, cx))
            }
            None => {
                it.species.kinds().iter().all(|id| game.pairs().iter().any(|p| p.iter().any(|k| k == id)))
            }
        };
        if !kinds_fit {
            Err(Problem::NeverFits)
        } else if it.form == Reached::Baby {
            Err(if it.will_grow() { Problem::Growing } else { Problem::Baby })
        } else if other.is_some_and(|other| it.is_related_to(other)) {
            Err(Problem::Family)
        } else {
            Ok(())
        }
    }

    /// Whether all the children that these two could have can be shown.
    fn is_pair(&self, a: &Species, b: &Species, cx: &gpui::App) -> bool {
        let pairs = self.game.read(cx).pairs();
        a.children(b).iter().filter(|c| c.is_hybrid()).all(|child| {
            let [x, y] = child.kinds();
            pairs.iter().any(|p| (p[0] == x && p[1] == y) || (p[0] == y && p[1] == x))
        })
    }

    /// Everybody who could start today, one pair for each two kinds. Those that had an egg are families.
    fn possible(&self, cx: &gpui::App) -> Vec<[Id; 2]> {
        let game = self.game.read(cx);
        let grown = |kind: &String| best(game, kind).filter(|it| it.form != Reached::Baby).map(|it| it.id);
        let is_family = |two: &[Id; 2]| {
            game.world.pairs().iter().any(|p| p.eggs > 0 && p.who.iter().all(|id| two.contains(id)))
        };
        let pairs = game.pairs().iter().filter_map(|[a, b]| Some([grown(a)?, grown(b)?]));
        pairs.filter(|[a, b]| game.can_have_child(*a, *b)).filter(|two| !is_family(two)).collect()
    }

    /// Pairs with one reason why it doesn't work today, the closest first. If you have none of the two, it isn't
    /// in the list.
    fn not_yet(&self, cx: &gpui::App) -> Vec<NotYet> {
        let game = self.game.read(cx);
        let mut all = Vec::new();
        for kinds in game.pairs() {
            let who = kinds.each_ref().map(|kind| best(game, kind).cloned());
            let babies: Vec<_> = who.iter().flatten().filter(|it| it.form == Reached::Baby).collect();
            let missing = who.iter().position(Option::is_none);
            if who == [None, None] || (missing.is_none() && babies.is_empty()) {
                continue;
            }
            let place = missing.map(|i| game.catalog.kind(&kinds[i]).and_then(|k| k.category.clone()));
            let grows = |it: &Creature| {
                let name = names::of(it, &game.catalog);
                match it.will_grow() {
                    true => format!("{name} is about to evolve"),
                    false => format!("{name} must reach level 10 (now {})", it.level()),
                }
            };
            let why = match (&place, babies.iter().min_by_key(|it| it.level())) {
                (None, Some(baby)) => grows(baby),
                (Some(_), Some(baby)) if !baby.will_grow() => {
                    let name = names::of(baby, &game.catalog);
                    format!("One is missing, and {name} must reach level 10")
                }
                (Some(_), _) => "Missing one.".into(),
                (None, None) => continue,
            };
            let score = babies.iter().map(|it| 10 - it.level().min(10)).sum::<u32>();
            let score = score + if missing.is_some() { 20 } else { 0 };
            all.push((score, NotYet { who, kinds: kinds.clone(), why, category: place }));
        }
        all.sort_by_key(|(score, _)| *score);
        all.into_iter().map(|(_, it)| it).collect()
    }

    fn stage(&mut self, cx: &mut Context<Self>) -> Div {
        let world = &self.game.read(cx).world;
        let who = self.breeding.chosen.map(|id| id.and_then(|id| world.creature(id)).cloned());
        let places = [0, 1].map(|i| self.place(i, who[i].as_ref(), cx));
        let [first, second] = places;
        let middle = match &who {
            [Some(a), Some(b)] => {
                let game = self.game.read(cx);
                let how = match game.catalog.harmony(&a.species, &b.species) {
                    Harmony::Alike => "Breeding time: about 1 day of work",
                    Harmony::Different => "Breeding time: about 2 days of work",
                    Harmony::Opposite => "Breeding time: 2 to 3 days of work",
                };
                let species = Species::of(a.species.kinds()[0], b.species.kinds()[0]);
                let known = game.world.creatures().iter().find(|c| c.species == species).cloned();
                let is_known = known.is_some();
                let what = if is_known { "Already discovered" } else { "Not discovered yet" };
                let two = [a.id, b.id];
                let put = button("put-both", "Pair up").primary().h(px(36.)).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.game.update(cx, |game, cx| game.put_together(two[0], two[1], cx));
                    },
                ));
                let child = match known {
                    Some(it) if Self::has_picture(&it) => self.yours_still(&it, 104., cx).mt(px(-24.)),
                    _ => parts::unknown(80., cx),
                };
                v_flex()
                    .items_center()
                    .child(child)
                    .child(text_of(what, 13.).pt(px(14.)).font_weight(FontWeight::MEDIUM))
                    .child(note(how, cx).pt(px(2.)))
                    .child(note("Both stay on your desktop until then.", cx))
                    .child(div().pt(px(16.)).child(put))
            }
            _ => v_flex()
                .items_center()
                .child(parts::unknown(80., cx))
                .child(note("Choose two Clankemon", cx).text_size(px(13.)).pt(px(14.))),
        };
        self.on_stage(first, second, middle, false, cx).min_h(px(268.))
    }

    /// Two of them, and what comes of it.
    fn on_stage(&self, first: Div, second: Div, middle: Div, is_empty: bool, cx: &Context<Self>) -> Div {
        let sign = |text: &'static str| {
            text_of(text, 26.).flex_none().text_color(rgb(look::DIM)).pt(px(72.)).line_height(px(34.))
        };
        let is_narrow = self.wide < NARROW;
        let (gap, wide) = if is_narrow { (4., 212.) } else { (12., 286.) };
        // Two empty places have nothing to say next to them.
        let wide = if is_empty { 124. } else { wide };
        card(cx)
            .flex()
            .items_start()
            .justify_center()
            .gap(px(gap))
            .py(px(12.))
            .child(first.flex_none())
            .child(sign("+"))
            .child(second.flex_none())
            .child(sign("="))
            .child(middle.w(px(wide)).text_center().pt(px(48.)))
    }

    fn place(&mut self, i: usize, it: Option<&Creature>, cx: &mut Context<Self>) -> Div {
        let (wide, around) = if self.wide < NARROW { (110., 6.) } else { (170., 20.) };
        let change = parts::link(("choose", i), if it.is_some() { "Change" } else { "Choose" }, cx)
            .text_size(px(12.5))
            .on_click(cx.listener(move |this, _, window, cx| this.choose_for_breeding(i, window, cx)));
        let place = v_flex().w(px(wide + around)).items_center();
        let Some(it) = it else {
            let empty = parts::round(wide * 0.73).border_1().border_dashed().border_color(cx.theme().input);
            return place.child(empty.my(px(wide * 0.135))).child(change.pt(px(12.)));
        };
        let (id, name) = (it.id, names::of(it, &self.game.read(cx).catalog));
        let picture = self.yours(it, wide, cx);
        let picture = parts::clickable(div(), ("chosen", i), name.clone(), cx)
            .child(picture)
            .on_click(cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)));
        place
            .child(picture)
            .child(
                text_of(name, 16.)
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(26.))
                    .max_w_full()
                    .truncate(),
            )
            .child(note(format!("Level {}", it.level()), cx))
            .child(change.pt(px(4.)))
    }

    fn empty_stage(&self, cx: &mut Context<Self>) -> Div {
        let wide = if self.wide < NARROW { 100. } else { 124. };
        let grown_up = || {
            let place = parts::round(wide).border_1().border_dashed().border_color(cx.theme().input);
            place.mx(px(20.)).my(px(18.)).child(note("Level 10+", cx).text_size(px(13.)))
        };
        let middle = v_flex().items_center().child(parts::unknown(80., cx));
        let then = "Both must be level 10 or higher. Starters can also breed with each other.";
        let stage = self.on_stage(grown_up(), grown_up(), middle, true, cx).py_0();
        card(cx).pb(px(26.)).pt(px(22.)).child(stage).child(
            v_flex()
                .items_center()
                .text_center()
                .px(px(20.))
                .gap(px(3.))
                .child(
                    text_of("Breed two Clankemon of the same category to get an egg", 14.)
                        .font_weight(FontWeight::MEDIUM),
                )
                .child(note(then, cx)),
        )
    }

    /// Both are on your desktop.
    fn together(&mut self, pair: &Pair, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let can_have_child = game.can_have_child(pair.who[0], pair.who[1]);
        let who = pair.who.map(|id| game.world.creature(id).cloned());
        let who: Vec<Creature> = who.into_iter().flatten().collect();
        let names: Vec<_> = who.iter().map(|it| names::of(it, &game.catalog)).collect();
        let (step, ranks) = (Game::closeness(pair), game.ranks(pair));
        let is_narrow = self.wide < NARROW;
        let (wide, above) = if is_narrow { (150., 40.) } else { (170., 10.) };
        let pictures: Vec<_> = who
            .iter()
            .map(|it| {
                let id = it.id;
                let picture = self.yours(it, wide, cx);
                parts::clickable(div(), SharedString::from(format!("both-{id}")), "View profile", cx)
                    .child(picture)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)),
                    )
            })
            .collect();
        let gap = if is_narrow { 92. } else { 150. };
        let muted = cx.theme().muted_foreground;
        let labels = ranks.iter().enumerate().map(|(i, rank)| {
            // What comes next is a surprise.
            let label = if i <= step { rank.as_str() } else { "???" };
            let label = text_of(label, if is_narrow { 11. } else { 12.5 })
                .w(px(gap))
                .px(px(6.))
                .flex_none()
                .text_center();
            match i == step {
                true => label.font_weight(FontWeight::SEMIBOLD).child(parts::rank_of(step)),
                false => label.text_color(muted),
            }
        });
        let steps = v_flex()
            .items_center()
            .gap(px(6.))
            .child(hearts(step, gap))
            .child(h_flex().items_start().children(labels));
        let kept = parts::info("kept", "If they split up, their progress is kept.", cx);
        let separate = button("separate", "Split up")
            .outline()
            .on_click(cx.listener(|this, _, _, cx| this.game.update(cx, |game, cx| game.separate(cx))));
        let breed = self.ready_button(&News::ReadyToLay { pair: pair.who }, cx);
        let child = can_have_child.then(|| {
            h_flex()
                .absolute()
                .right(px(24.))
                .top(px(if is_narrow { 110. } else { 215. }))
                .gap(px(14.))
                .child(text_of("=", 20.).text_color(rgb(look::DIM)))
                .child(parts::unknown(36., cx))
        });
        card(cx)
            .relative()
            .pb(px(18.))
            .child(
                h_flex()
                    .absolute()
                    .top(px(16.))
                    .left(px(24.))
                    .right(px(24.))
                    .justify_between()
                    .child(over("Current pair", cx))
                    .child(h_flex().gap(px(6.)).child(kept).child(separate)),
            )
            .child(h_flex().pt(px(above)).justify_center().gap(px(20.)).children(pictures))
            .child(parts::headline(names.join(" and "), 20.).line_height(px(30.)).text_center())
            .child(div().pt(px(6.)).child(steps))
            .children(breed.map(|button| h_flex().justify_center().pt(px(16.)).child(button)))
            .children(child)
    }

    /// Each pair that had an egg.
    fn families(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let game = self.game.read(cx);
        let families: Vec<_> = game
            .world
            .pairs()
            .iter()
            .filter(|p| p.eggs > 0)
            .filter_map(|p| {
                let [a, b] = p.who.map(|id| game.world.creature(id).cloned());
                let is_theirs =
                    |it: &Creature| it.parents().is_some_and(|q| p.who.iter().all(|id| q.contains(id)));
                let egg = game.world.eggs().iter().find(|e| is_theirs(&e.inside)).cloned();
                let children: Vec<_> =
                    game.world.creatures().iter().filter(|c| is_theirs(c)).cloned().collect();
                Some(([a?, b?], egg, children))
            })
            .collect();
        families.into_iter().map(|(who, egg, children)| self.family_row(who, egg, children, cx)).collect()
    }

    fn family_row(
        &mut self,
        who: [Creature; 2],
        egg: Option<Egg>,
        children: Vec<Creature>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = self.both(&who, cx);
        let is_first =
            |egg: &Egg| self.game.read(cx).world.eggs().first().is_some_and(|e| e.id() == egg.id());
        let about = match (&egg, &children[..]) {
            (Some(egg), _) if egg.is_ready() => "Egg ready to hatch".to_string(),
            (Some(egg), _) if is_first(egg) => "Egg maturing".into(),
            (Some(_), _) => "Egg in queue".into(),
            (None, [one]) => format!("1 offspring, level {}", one.level()),
            (None, all) => count(all.len(), "offspring", "offspring"),
        };
        let pictures = self.two(&[Some(who[0].clone()), Some(who[1].clone())], ["", ""], cx);
        let last = match (&egg, children.first()) {
            (Some(egg), _) => Some(self.egg(egg, 48., false, cx).into_any_element()),
            (None, Some(child)) if Self::has_picture(child) => {
                Some(self.yours_still(child, 48., cx).into_any_element())
            }
            (None, _) => None,
        };
        let page = match (&egg, children.first()) {
            (Some(_), _) => Page::Home,
            (None, Some(child)) => Page::Creature(child.id),
            (None, None) => Page::Creature(who[0].id),
        };
        let id = SharedString::from(format!("family-{}-{}", who[0].id, who[1].id));
        let about = note(about, cx).text_size(px(12.));
        parts::opens(pair_card(pictures, title.clone(), about, last, cx), id, title, cx)
            .on_click(cx.listener(move |this, _, window, cx| this.visit(page, window, cx)))
            .into_any_element()
    }

    fn possible_row(&mut self, two: [Id; 2], cx: &mut Context<Self>) -> AnyElement {
        let game = self.game.read(cx);
        let [Some(a), Some(b)] = two.map(|id| game.world.creature(id).cloned()) else {
            return div().into_any_element();
        };
        let kind = game.catalog.kind(a.species.kinds()[0]);
        let category = kind.and_then(|k| k.category.as_ref()).and_then(|id| game.catalog.category(id));
        let place = category.map_or("Starters".to_string(), |c| c.name.clone());
        let is_chosen = self.breeding.chosen == two.map(Some) && game.together().is_none();
        let who = [a, b];
        let title = self.both(&who, cx);
        let pictures = self.two(&who.map(Some), ["", ""], cx);
        let child = parts::unknown(28., cx).mr(px(8.)).into_any_element();
        let about = note(place, cx).text_size(px(12.));
        let row = pair_card(pictures, title.clone(), about, Some(child), cx)
            .when(is_chosen, |d| d.border_1().border_color(rgb(look::VIOLET)));
        let id = SharedString::from(format!("pair-{}-{}", two[0], two[1]));
        parts::opens(row, id, title, cx)
            .on_click(cx.listener(move |this, _, _, cx| {
                // While two are together, a click brings these two instead.
                if this.game.read(cx).together().is_some() {
                    this.game.update(cx, |game, cx| game.put_together(two[0], two[1], cx));
                }
                this.breeding.chosen = two.map(Some);
                cx.notify();
            }))
            .into_any_element()
    }

    fn not_yet_row(&mut self, it: NotYet, cx: &mut Context<Self>) -> AnyElement {
        let game = self.game.read(cx);
        let names =
            it.who.each_ref().map(|w| w.as_ref().map_or("?".to_string(), |it| names::of(it, &game.catalog)));
        // Whoever is there comes first.
        let [a, b] = &names;
        let is_turned = a == "?";
        let title = if is_turned { format!("{b} and {a}") } else { format!("{a} and {b}") };
        let place = it.category.as_ref().map(|category| match category {
            Some(id) => game.catalog.category(id).map_or("Starters".to_string(), |c| c.name.clone()),
            None => "Starters".into(),
        });
        let NotYet { who: [first, second], kinds: [x, y], why, category } = it;
        let (who, kinds) = match is_turned {
            true => ([second, first], [y, x]),
            false => ([first, second], [x, y]),
        };
        let pictures = self.two(&who, [&kinds[0], &kinds[1]], cx);
        let key = format!("{}-{}", kinds[0], kinds[1]);
        let is_only_missing = why.ends_with('.');
        let find = place.zip(category).filter(|_| is_only_missing).map(|(name, category)| {
            let link = parts::link(SharedString::from(format!("find-{key}")), name.clone(), cx).on_click(
                cx.listener(move |this, _, window, cx| {
                    this.visit_category(category.clone(), window, cx);
                }),
            );
            let before = if name == "Starters" { "One of the" } else { "Found with" };
            h_flex().gap(px(4.)).child(before).child(link)
        });
        let about = h_flex()
            .flex_wrap()
            .gap_x(px(4.))
            .text_size(px(12.))
            .text_color(cx.theme().muted_foreground)
            .child(why)
            .children(find);
        pair_card(pictures, title, about, None, cx).into_any_element()
    }

    fn both(&self, who: &[Creature; 2], cx: &gpui::App) -> String {
        let [a, b] = who.each_ref().map(|it| names::of(it, &self.game.read(cx).catalog));
        format!("{a} and {b}")
    }

    /// Two small pictures. Whoever is missing is a black shape.
    fn two(&mut self, who: &[Option<Creature>; 2], kinds: [&str; 2], cx: &mut Context<Self>) -> Div {
        let pictures = [0, 1].map(|i| match &who[i] {
            Some(it) if Self::has_picture(it) => {
                let figure = self.figure(Subject::of(it), 48., cx);
                div().relative().w(px(48.)).h(px(48.)).children(figure)
            }
            Some(_) => super::no_picture(48., cx),
            None => {
                let shape = Subject::Shape { kind: kinds[i].into(), form: Form::Grown };
                self.portrait(shape, 48., cx)
            }
        });
        h_flex().flex_none().children(pictures)
    }
}

fn pair_card(pictures: Div, title: String, about: Div, last: Option<AnyElement>, cx: &Context<Home>) -> Div {
    card(cx)
        .w_full()
        .min_h(px(66.))
        .flex()
        .items_center()
        .pl(px(10.))
        .pr(px(10.))
        .py(px(6.))
        .gap(px(10.))
        .child(pictures)
        .child(v_flex().flex_1().min_w_0().child(strong(title).truncate()).child(about))
        .children(last)
}

/// A heart for each rank, and a line from one to the next.
fn hearts(now: usize, gap: f32) -> Div {
    const HIGH: f32 = 36.;
    let color = |i: usize| rgb(if i <= now { look::LOVE } else { look::EDGE });
    let middle = |i: usize| HIGH / 2. + i as f32 * gap;
    let lines = (1..RANKS).map(|i| {
        let line = div().absolute().top(px(HIGH / 2. - 1.)).h(px(2.)).rounded(px(1.)).bg(color(i));
        line.left(px(middle(i - 1) + 22.)).w(px(gap - 44.))
    });
    let hearts = (0..RANKS).map(|i| {
        let wide = if i == now { HIGH } else { 28. };
        let place = div().absolute().left(px(middle(i) - wide / 2.)).top(px((HIGH - wide) / 2.));
        place.child(parts::heart(i).size(px(wide)).text_color(color(i)))
    });
    div().relative().h(px(HIGH)).w(px(middle(RANKS - 1) + HIGH / 2.)).children(lines).children(hearts)
}
