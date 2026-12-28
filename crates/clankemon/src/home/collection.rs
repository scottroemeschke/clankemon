//! The collection: every kind, like a book to fill, and every clankemon that you have.

use std::{cmp::Reverse, rc::Rc};

use clankemon_art::{BABY, Form};
use clankemon_core::{Breeding, Catalog, Creature, Form as Reached, Id, Kind, Rarity, Species, Trait};
use clankemon_mind::ready_made;
use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px, rgb, size,
};
use gpui_kit::component::{
    ActiveTheme as _, VirtualListScrollHandle, h_flex,
    input::{Input, InputEvent, InputState},
    popover::Popover,
    scroll::ScrollableElement as _,
    v_flex, v_virtual_list,
};

use super::{
    AROUND, Home, Page, is_scene,
    parts::{self, Sign, Trigger, button, chip, note, text_of, title},
};
use crate::{game::Game, look, names, options::Scene, pictures::Subject};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Kinds,
    Yours,
    /// Once a whole group can have children with each other, they don't fit into the categories anymore.
    Children,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Number,
    Newest,
    Level,
    Name,
}

pub const ORDERS: [(Order, &str); 4] =
    [(Order::Number, "Number"), (Order::Newest, "Newest"), (Order::Level, "Level"), (Order::Name, "Name")];

type Filter = (&'static str, fn(&Creature) -> bool);

const FILTERS: [Filter; 5] = [
    ("Grown up", |it| it.form != Reached::Baby),
    ("Holo", Creature::is_holo),
    ("Rare colors", |it| it.has_rare_colors),
    ("Has a trait", |it| !it.traits.is_empty()),
    ("Children", |it| it.parents().is_some()),
];

/// How wide one kind is on its card, at least. The cards fill the page, so it's often more.
const SLOT: f32 = 106.;
/// The least, for a card with more kinds than the others.
const CLOSE: f32 = 90.;
const PICTURE: f32 = 98.;
/// How high a card is.
const CARD: f32 = 220.;
const HEADING: f32 = 28.;
const GAP: f32 = 16.;
/// A card of *Yours*.
const WIDE: f32 = 132.;
const HIGH: f32 = 178.;

pub struct Collection {
    search: Entity<InputState>,
    only_missing: bool,
    order: Order,
    filters: [bool; 5],
    kinds: VirtualListScrollHandle,
    yours: VirtualListScrollHandle,
    /// The black shape, or the child, whose small card is open.
    asked: Option<String>,
    /// Somebody clicked on this category on another page.
    looks_for: Option<Option<String>>,
}

impl Collection {
    pub fn new(window: &mut Window, cx: &mut Context<Home>, subscriptions: &mut Vec<Subscription>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        subscriptions.push(cx.subscribe(&search, |home: &mut Home, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                home.collection.kinds.scroll_to_item(0, ScrollStrategy::Top);
                home.collection.yours.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }
        }));
        Self {
            search,
            only_missing: false,
            order: Order::default(),
            filters: [false; 5],
            kinds: VirtualListScrollHandle::new(),
            yours: VirtualListScrollHandle::new(),
            asked: None,
            looks_for: None,
        }
    }
}

/// A category, or the starters.
struct Shelf {
    /// `None` for the starters.
    category: Option<String>,
    title: String,
    /// The first one of its group says its name.
    group: Option<String>,
    kinds: Vec<Kind>,
}

impl Shelf {
    fn wide(&self, places: Places) -> f32 {
        self.kinds.len() as f32 * places.of(self.kinds.len()) + 24.
    }
}

/// How wide a kind is in most cards, and how many kinds those have.
#[derive(Clone, Copy)]
struct Places {
    usual: usize,
    wide: f32,
    /// How high its card is: without the line for the children, there's less in it.
    high: f32,
}

impl Places {
    /// One more than usual moves closer together, so that its card is as wide as the others.
    fn of(self, kinds: usize) -> f32 {
        let close = (self.usual as f32 * self.wide / kinds as f32).floor();
        if kinds > self.usual && close >= CLOSE { close } else { self.wide }
    }
}

/// How wide a kind has to be, so that as many of the usual cards as fit next to each other fill the page.
fn slot_for(most: usize, room: f32) -> f32 {
    let most = most as f32;
    let cards = ((room + GAP) / (most * SLOT + 24. + GAP)).floor().max(1.);
    (((room + GAP) / cards - GAP - 24.) / most).floor().max(SLOT.min((room - 24.) / most))
}

impl Home {
    pub(super) fn collection(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let (have, all) = (known_kinds(game), game.catalog.kinds.len());
        let mine = game.world.creatures().len();
        let mut tabs = vec![Tab::Kinds, Tab::Yours];
        let mut labels = vec![format!("Kinds  {have} of {all}"), format!("Yours  {mine}")];
        if game.catalog.breeding >= Breeding::SameGroup {
            let children = game.world.creatures().iter().filter(|it| it.species.is_hybrid()).count();
            tabs.push(Tab::Children);
            labels.push(format!("Children  {children}"));
        }
        let chosen = tabs.iter().position(|t| *t == tab).unwrap_or_default();
        let labels = labels.into_iter().map(|label| (label.into(), false)).collect();
        let choose = cx.listener(move |this: &mut Self, i: &usize, window, cx| {
            this.show(Page::Collection(tabs[*i]), window, cx);
        });
        let icon = div().text_color(cx.theme().muted_foreground).child(Sign::Search.icon());
        let search = Input::new(&self.collection.search).prefix(icon).cleanable(true);
        let head = v_flex()
            .px(px(AROUND))
            .child(
                h_flex().justify_between().child(title("Collection")).child(div().w(px(240.)).child(search)),
            )
            .child(parts::tabs("collection", labels, chosen, choose).pt(px(12.)));
        let list = match tab {
            Tab::Kinds => self.kinds(have, all, window, cx).into_any_element(),
            tab => self.mine(tab, cx).into_any_element(),
        };
        v_flex().flex_1().min_h_0().child(head).child(list)
    }

    /// Opens the collection where this category is. `None` is the starters.
    pub(super) fn visit_category(
        &mut self,
        category: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.collection.only_missing = false;
        self.collection.search.update(cx, |search, cx| search.set_value("", window, cx));
        self.collection.looks_for = Some(category);
        self.visit(Page::Collection(Tab::Kinds), window, cx);
    }

    fn searches(&self, cx: &App) -> String {
        self.collection.search.read(cx).value().trim().to_lowercase()
    }

    /// The categories that you want to see, in rows that fit.
    fn shelves(&self, slot: Places, cx: &App) -> Vec<Vec<Shelf>> {
        let game = self.game.read(cx);
        let (text, catalog) = (self.searches(cx), &game.catalog);
        let number = names::searched_number(&text);
        let mut all = vec![Shelf {
            category: None,
            title: "The first three".into(),
            group: Some("Starters".into()),
            kinds: catalog.starters().cloned().collect(),
        }];
        all.extend(catalog.categories.iter().map(|c| Shelf {
            category: Some(c.id.clone()),
            title: c.name.clone(),
            group: Some(c.group.clone()),
            kinds: catalog.kinds_of(&c.id).cloned().collect(),
        }));
        all.retain(|shelf| {
            let has = |kind: &Kind| best(game, &kind.id);
            // A name that you don't know yet isn't told here either.
            let found = || shelf.kinds.iter().filter_map(has).any(|it| fits(it, &text, catalog));
            let group = shelf.group.as_deref().unwrap_or_default();
            let is_searched = [&shelf.title, group].iter().any(|t| t.to_lowercase().contains(&text))
                || number.is_some_and(|n| has_number(shelf, n, game))
                || found();
            let is_missing = shelf.kinds.iter().any(|kind| has(kind).is_none());
            !shelf.kinds.is_empty() && is_searched && (is_missing || !self.collection.only_missing)
        });
        let mut rows: Vec<Vec<Shelf>> = Vec::new();
        let (mut left, mut group) = (0., None);
        for mut shelf in all {
            let is_new = shelf.group != group;
            // The starters are so few that the first group fits next to them. Every other one has its own rows.
            let is_near_starters = rows.len() == 1 && group.as_deref() == Some("Starters");
            let fits = shelf.wide(slot) <= left && (!is_new || is_near_starters);
            if !fits {
                rows.push(Vec::new());
                left = self.wide;
            }
            left -= shelf.wide(slot) + GAP;
            group.clone_from(&shelf.group);
            if !is_new {
                shelf.group = None;
            }
            rows.last_mut().expect("it was just added").push(shelf);
        }
        rows
    }

    fn kinds(&mut self, have: usize, all: usize, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let categories = &game.catalog.categories;
        let full = categories.iter().filter(|c| {
            let (have, all) = game.world.progress(&game.catalog, &c.id);
            all > 0 && have == all
        });
        let text = format!("{} of {} categories are complete", full.count(), categories.len());
        let choose = cx.listener(|this: &mut Self, i: &usize, _, cx| {
            this.collection.only_missing = *i == 1;
            this.collection.kinds.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        });
        let missing = usize::from(self.collection.only_missing);
        let segments = parts::segments("missing", &["All", "Missing"], Some(missing), choose, cx);
        // The words matter more than a long bar.
        let long = if self.wide < 760. { 130. } else { 300. };
        let bar = div().flex_none().w(px(long)).child(parts::bar(
            "kinds",
            have as f32 / all.max(1) as f32,
            look::GOLD,
        ));
        let top = h_flex()
            .px(px(AROUND))
            .pt(px(8.))
            .pb(px(4.))
            .gap(px(14.))
            .child(bar)
            .child(note(text, cx).flex_1().truncate())
            .child(segments);
        let catalog = &self.game.read(cx).catalog;
        let usual = usual_count(catalog);
        let high = if self.game.read(cx).pairs().is_empty() { CARD - 32. } else { CARD };
        let slot = Places { usual, wide: slot_for(usual, self.wide), high };
        let rows = Rc::new(self.shelves(slot, cx));
        if let Some(category) = self.collection.looks_for.take() {
            let row = rows.iter().position(|row| row.iter().any(|shelf| shelf.category == category));
            if let Some(row) = row {
                self.collection.kinds.scroll_to_item(row, ScrollStrategy::Top);
            }
        }
        if is_scene(Scene::Unknown, self, cx) && self.collection.asked.is_none() {
            let game = self.game.read(cx);
            let shelves = rows.iter().take(2).flatten().skip(1);
            let unknown = shelves.flat_map(|s| &s.kinds).find(|k| best(game, &k.id).is_none());
            self.collection.asked = unknown.map(|k| k.id.clone());
        }
        if rows.is_empty() {
            return v_flex().child(top).child(nothing(cx));
        }
        let row_high = |row: &Vec<Shelf>| {
            let has_heading = row.iter().any(|shelf| shelf.group.is_some());
            high + if has_heading { HEADING + 22. } else { GAP }
        };
        let sizes = Rc::new(rows.iter().map(|row| size(px(0.), px(row_high(row)))).collect::<Vec<_>>());
        _ = window;
        let list = v_virtual_list(cx.entity(), "kinds", sizes, move |this, visible, _, cx| {
            visible
                .map(|i| {
                    let row = &rows[i];
                    let has_heading = row.iter().any(|shelf| shelf.group.is_some());
                    let cards =
                        row.iter().map(|shelf| this.shelf(shelf, slot, has_heading, cx)).collect::<Vec<_>>();
                    h_flex().px(px(AROUND)).items_start().gap(px(GAP)).children(cards)
                })
                .collect()
        })
        .track_scroll(&self.collection.kinds)
        .pt(px(6.))
        .pb(px(20.));
        v_flex().flex_1().min_h_0().child(top).child(scrolled(list, &self.collection.kinds))
    }

    fn shelf(&mut self, shelf: &Shelf, places: Places, has_heading: bool, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let mine: Vec<_> = shelf.kinds.iter().map(|k| best(game, &k.id).cloned()).collect();
        let (have, all) = (mine.iter().flatten().count(), mine.len());
        let is_full = have == all;
        let slot = places.of(all);
        let slots: Vec<_> = shelf
            .kinds
            .iter()
            .zip(mine)
            .map(|(kind, it)| match it {
                Some(it) => self.known(&it, kind.rarity == Rarity::Rare, slot, cx),
                None => self.unknown(kind, shelf, slot, cx),
            })
            .collect();
        let children = self.children_of(shelf, cx);
        let count = h_flex()
            .gap(px(6.))
            .text_color(if is_full { rgb(look::GOLD).into() } else { cx.theme().muted_foreground })
            .when(is_full, |d| d.child(Sign::Check.icon()))
            .child(text_of(format!("{have} of {all}"), 12.));
        let card = parts::card(cx)
            .relative()
            .w(px(shelf.wide(places)))
            .h(px(places.high))
            .when(is_full, |d| d.border_1().border_color(rgb(look::GOLD)))
            .child(
                h_flex()
                    .absolute()
                    .top(px(12.))
                    .left(px(14.))
                    .right(px(14.))
                    .gap(px(8.))
                    .child(parts::strong(shelf.title.clone()).flex_1().min_w_0().truncate())
                    .child(count.flex_none()),
            )
            .child(h_flex().absolute().top(px(34.)).left(px(12.)).items_start().children(slots))
            .children(children.map(|d| d.absolute().bottom_0().left(px(14.)).right(px(14.))));
        let heading = has_heading.then(|| {
            let group = shelf.group.clone().unwrap_or_default();
            div().h(px(HEADING)).child(text_of(group, 14.).font_weight(FontWeight::SEMIBOLD))
        });
        v_flex().flex_none().children(heading).child(card)
    }

    fn known(&mut self, it: &Creature, is_rare: bool, wide: f32, cx: &mut Context<Self>) -> AnyElement {
        let name = names::of(it, &self.game.read(cx).catalog);
        let picture = self.yours_still(it, PICTURE, cx);
        let number = number_of(&it.species, it.look(), cx);
        let id = it.id;
        parts::clickable(slot(wide), SharedString::from(format!("known-{id}")), name.clone(), cx)
            .hover(|d| d.bg(gpui::white().opacity(0.05)))
            .child(picture)
            .child(number)
            .child(text_of(name, 12.5).max_w_full().truncate().font_weight(FontWeight::SEMIBOLD))
            .when(is_rare, |d| d.child(rare(cx)))
            .on_click(cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)))
            .into_any_element()
    }

    /// A black shape. A click on it says how to find it.
    fn unknown(&mut self, kind: &Kind, shelf: &Shelf, wide: f32, cx: &mut Context<Self>) -> AnyElement {
        let is_rare = kind.rarity == Rarity::Rare;
        let picture = self.portrait(Subject::Shape { kind: kind.id.clone(), form: Form::Grown }, PICTURE, cx);
        let key = format!("unknown-{}", kind.id);
        let face = parts::clickable(slot(wide), SharedString::from(key.clone()), "Not found yet", cx)
            .hover(|d| d.bg(gpui::white().opacity(0.05)))
            .child(picture)
            .child(number_of(&Species::pure(&kind.id), Reached::Grown, cx))
            .child(note("?", cx))
            .when(is_rare, |d| d.child(rare(cx)));
        let how = match &shelf.category {
            Some(category) => format!(
                "You find its egg with {}:\nwhen you\u{2019}re {}.",
                shelf.title,
                ready_made(category)
            ),
            None => "Its egg can turn up at any time, but not often.".into(),
        };
        // The small card lies on top of the one below the shape.
        let number = names::number(&Species::pure(&kind.id), Reached::Grown);
        self.asks(key, kind.id.clone(), face, cx, move |cx| {
            v_flex()
                .w(px(268.))
                .gap(px(8.))
                .child(
                    h_flex()
                        .justify_between()
                        .child(text_of("Not found yet", 15.).font_weight(FontWeight::SEMIBOLD))
                        .child(
                            h_flex()
                                .gap(px(8.))
                                .children(number.clone().map(|n| parts::number(n, 12., cx)))
                                .when(is_rare, |d| d.child(chip("Rare", cx))),
                        ),
                )
                .child(note(how.clone(), cx))
        })
    }

    /// The round places at the bottom of a card, for the children of these kinds with each other.
    fn children_of(&mut self, shelf: &Shelf, cx: &mut Context<Self>) -> Option<Div> {
        let game = self.game.read(cx);
        let is_here = |id: &String| shelf.kinds.iter().any(|k| k.id == *id);
        let pairs = game.pairs().iter().filter(|p| p.iter().all(is_here)).cloned().collect::<Vec<_>>();
        if pairs.is_empty() {
            return None;
        }
        let label = if pairs.len() == 1 { "Their child" } else { "Their children" };
        let places: Vec<_> = pairs.iter().map(|pair| self.child_place(pair, cx)).collect();
        Some(
            h_flex()
                .h(px(32.))
                .justify_between()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(note(label, cx).text_size(px(11.5)))
                .child(h_flex().gap(px(6.)).children(places)),
        )
    }

    fn child_place(&mut self, [a, b]: &[String; 2], cx: &mut Context<Self>) -> AnyElement {
        let game = self.game.read(cx);
        let species = Species::of(a, b);
        if let Some(it) = game.world.creatures().iter().find(|c| c.species == species).cloned() {
            let id = it.id;
            let place = match Self::has_picture(&it) {
                true => self.yours_still(&it, 24., cx),
                false => {
                    parts::unknown(18., cx).border_color(rgb(look::VIOLET)).text_color(rgb(look::VIOLET))
                }
            };
            let key = SharedString::from(format!("child-{id}"));
            let name = names::of(&it, &self.game.read(cx).catalog);
            return parts::clickable(div(), key, name, cx)
                .child(place)
                .on_click(cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)))
                .into_any_element();
        }
        // Whoever you don't know has no name here.
        let name = |id: &String| {
            let is_known = best(game, id).is_some();
            game.catalog.kind(id).filter(|_| is_known).map_or("?".to_string(), |k| k.name.clone())
        };
        let parents = format!("{} and {}", name(a), name(b));
        let numbers = [Reached::Baby, Reached::Last].map(|form| names::number(&species, form));
        let numbers = match numbers {
            [Some(first), Some(last)] => format!("{first} to {last}"),
            _ => String::new(),
        };
        let key = format!("{a}+{b}");
        let face = parts::clickable(div(), SharedString::from(key.clone()), "A child", cx)
            .rounded(px(9.))
            .child(parts::unknown(18., cx));
        let home = cx.entity().downgrade();
        let pair = [a.clone(), b.clone()];
        self.asks(key.clone(), key, face, cx, move |cx| {
            let (home, pair) = (home.clone(), pair.clone());
            let go = button("breed", "Breeding").outline().on_click(move |_, window, cx| {
                _ = home.update(cx, |home, cx| home.breed_kinds(&pair, window, cx));
            });
            v_flex()
                .w(px(248.))
                .gap(px(8.))
                .child(
                    h_flex()
                        .justify_between()
                        .child(text_of("Not born yet", 15.).font_weight(FontWeight::SEMIBOLD))
                        .child(parts::number(numbers.clone(), 12., cx)),
                )
                .child(note(format!("The child of {parents}."), cx))
                .child(h_flex().pt(px(4.)).child(go))
        })
    }

    /// A small card with an arrow, that opens with a click on `face`.
    fn asks(
        &self,
        id: String,
        asked: String,
        face: gpui::Stateful<Div>,
        cx: &mut Context<Self>,
        content: impl Fn(&App) -> Div + 'static,
    ) -> AnyElement {
        let is_open = self.collection.asked.as_ref() == Some(&asked);
        Popover::new(SharedString::from(format!("ask-{id}")))
            .anchor(gpui::Anchor::TopCenter)
            .arrow(true)
            .open(is_open)
            .on_open_change(cx.listener(move |this, is_open: &bool, _, cx| {
                this.collection.asked = is_open.then(|| asked.clone());
                cx.notify();
            }))
            .trigger(Trigger(face, is_open))
            .p(px(16.))
            .rounded(px(10.))
            .content(move |_, _, cx| content(cx))
            .into_any_element()
    }

    /// Everybody that you want to see, in your order.
    pub(super) fn sorted(
        &self,
        order: Order,
        text: &str,
        keep: impl Fn(&Creature) -> bool,
        cx: &App,
    ) -> Vec<Id> {
        let game = self.game.read(cx);
        let mut all: Vec<_> =
            game.world.creatures().iter().filter(|it| keep(it) && fits(it, text, &game.catalog)).collect();
        match order {
            // Of several with the same number, the one that has grown the most is first.
            Order::Number => all.sort_by(|a, b| {
                let number = |it: &Creature| it.species.number(it.look()).unwrap_or(u32::MAX);
                number(a).cmp(&number(b)).then(b.xp.total_cmp(&a.xp)).then(a.id.cmp(&b.id))
            }),
            Order::Newest => all.sort_by_key(|it| Reverse((it.hatched.map(|at| at.ms), it.id))),
            Order::Level => all.sort_by(|a, b| b.xp.total_cmp(&a.xp).then(a.id.cmp(&b.id))),
            Order::Name => all.sort_by_cached_key(|it| {
                let name = names::of(it, &game.catalog);
                (name.trim_start_matches(BABY).to_lowercase(), it.id)
            }),
        }
        all.into_iter().map(|it| it.id).collect()
    }

    fn mine(&mut self, tab: Tab, cx: &mut Context<Self>) -> Div {
        let chosen = ORDERS.iter().position(|(order, _)| *order == self.collection.order);
        let choose = cx.listener(|this: &mut Self, i: &usize, _, cx| {
            this.collection.order = ORDERS[*i].0;
            this.collection.yours.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        });
        let orders = parts::segments("order", &ORDERS.map(|(_, name)| name), chosen, choose, cx);
        let filters: Vec<_> = FILTERS
            .iter()
            .enumerate()
            .map(|(i, (name, _))| {
                parts::filter(name, name, self.collection.filters[i], cx).on_click(cx.listener(
                    move |this, _, _, cx| {
                        let filter = &mut this.collection.filters[i];
                        *filter = !*filter;
                        this.collection.yours.scroll_to_item(0, ScrollStrategy::Top);
                        cx.notify();
                    },
                ))
            })
            .collect();
        let top = h_flex()
            .px(px(AROUND))
            .pt(px(8.))
            .pb(px(16.))
            .gap(px(16.))
            .flex_wrap()
            .child(orders)
            .child(h_flex().flex_wrap().gap(px(8.)).children(filters));
        let on = self.collection.filters;
        let keep = |it: &Creature| {
            FILTERS.iter().zip(on).all(|((_, fits), on)| !on || fits(it))
                && (tab != Tab::Children || it.species.is_hybrid())
        };
        let all = self.sorted(self.collection.order, &self.searches(cx), keep, cx);
        if all.is_empty() {
            return v_flex().child(top).child(nothing(cx));
        }
        let list = self.cards(
            "yours",
            all,
            self.wide,
            WIDE,
            &self.collection.yours.clone(),
            cx,
            |this, id, wide, cx| this.mine_card(id, wide, cx),
        );
        v_flex().flex_1().min_h_0().child(top).child(list)
    }

    /// Cards next to each other that fill the width. Only those that you see are drawn.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn cards(
        &self,
        id: &'static str,
        all: Vec<Id>,
        room: f32,
        wide: f32,
        scroll: &VirtualListScrollHandle,
        cx: &mut Context<Self>,
        card: impl Fn(&mut Self, Id, f32, &mut Context<Self>) -> AnyElement + 'static,
    ) -> Div {
        const BETWEEN: f32 = 12.;
        let columns = ((room + BETWEEN) / (wide + BETWEEN)).floor().max(1.);
        let wide = (room - (columns - 1.) * BETWEEN) / columns;
        let columns = columns as usize;
        let rows = all.len().div_ceil(columns);
        let sizes = Rc::new(vec![size(px(0.), px(HIGH + BETWEEN)); rows]);
        let around = if id == "yours" { AROUND } else { 0. };
        let list = v_virtual_list(cx.entity(), id, sizes, move |this, visible, _, cx| {
            visible
                .map(|row| {
                    let ids = all.iter().skip(row * columns).take(columns);
                    let cards: Vec<_> = ids.map(|id| card(this, *id, wide, cx)).collect();
                    h_flex().px(px(around)).items_start().gap(px(BETWEEN)).children(cards)
                })
                .collect()
        })
        .track_scroll(scroll)
        .pb(px(20.));
        scrolled(list, scroll)
    }

    fn mine_card(&mut self, id: Id, wide: f32, cx: &mut Context<Self>) -> AnyElement {
        let game = self.game.read(cx);
        let Some(it) = game.world.creature(id).cloned() else { return div().into_any_element() };
        let is_here = game.world.companions().contains(&id);
        let (about, is_new) = (about(&it), it.is_new);
        let about = match is_here {
            true => text_of("On your desktop", 11.5).text_color(rgb(look::VIOLET)),
            false => note(about, cx).text_size(px(11.5)),
        };
        self.card_of(&it, wide, about, is_here, is_new, cx)
            .on_click(cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)))
            .into_any_element()
    }

    /// One of yours on a card: its picture, its name, and one line below.
    pub(super) fn card_of(
        &mut self,
        it: &Creature,
        wide: f32,
        about: Div,
        is_here: bool,
        is_new: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let name = names::of(it, &self.game.read(cx).catalog);
        let picture = self.yours_still(it, 100., cx);
        let number = number_of(&it.species, it.look(), cx);
        let is_holo = it.is_holo() && !is_here;
        let rainbow = is_holo.then(|| parts::rainbow_edge(self.pictures.rainbow.clone(), cx));
        let card = parts::card(cx)
            .relative()
            .w(px(wide))
            .h(px(HIGH))
            .flex()
            .flex_col()
            .items_center()
            .overflow_hidden()
            .px(px(6.))
            .pt(px(10.))
            .when(is_here, |d| d.border_1().border_color(rgb(look::VIOLET)))
            .children(rainbow)
            .child(picture)
            .child(number.relative())
            .child(parts::strong(name.clone()).relative().max_w_full().truncate())
            .child(about.relative().max_w_full().truncate())
            .when(is_new, |d| {
                let chip = parts::golden_chip("NEW", true);
                d.child(div().absolute().top(px(8.)).left(px(8.)).child(chip))
            });
        parts::opens(card, SharedString::from(format!("mine-{}", it.id)), name, cx)
    }
}

/// A list with its own bar, that fills the rest of the page.
fn scrolled(list: impl IntoElement, scroll: &VirtualListScrollHandle) -> Div {
    div().relative().flex_1().min_h_0().child(list).vertical_scrollbar(scroll)
}

fn slot(wide: f32) -> Div {
    v_flex().w(px(wide)).h(px(152.)).items_center().rounded(px(8.)).overflow_hidden()
}

fn rare(cx: &App) -> Div {
    note("Rare", cx).text_size(px(11.)).line_height(px(15.))
}

/// The small number above a name. It takes its line even if there's none, so that all names are at the same height.
fn number_of(species: &Species, form: Reached, cx: &App) -> Div {
    parts::number(names::number(species, form).unwrap_or_default(), 11., cx).h(px(14.)).line_height(px(14.))
}

/// Somebody here has this number, or one of their children does. You don't need to have it.
fn has_number(shelf: &Shelf, number: u32, game: &Game) -> bool {
    let is_here = |id: &String| shelf.kinds.iter().any(|k| k.id == *id);
    let mut children = game.pairs().iter().filter(|pair| pair.iter().all(is_here));
    shelf.kinds.iter().any(|k| Species::pure(&k.id).has_number(number))
        || children.any(|[a, b]| Species::of(a, b).has_number(number))
}

fn nothing(cx: &App) -> Div {
    note("Nobody like that is here.", cx).text_size(px(13.)).px(px(AROUND)).pt(px(24.))
}

/// How many kinds most categories have.
fn usual_count(catalog: &clankemon_core::Catalog) -> usize {
    let counts: Vec<_> = catalog.categories.iter().map(|c| catalog.kinds_of(&c.id).count()).collect();
    (1..=8).max_by_key(|n| (counts.iter().filter(|count| *count == n).count(), *n)).unwrap_or(1)
}

fn known_kinds(game: &Game) -> usize {
    game.catalog.kinds.iter().filter(|k| best(game, &k.id).is_some()).count()
}

/// Of all that you have of a kind, the one that has grown the most.
pub(super) fn best<'a>(game: &'a Game, kind: &str) -> Option<&'a Creature> {
    let all = game.world.creatures().iter().filter(|c| c.species.is_pure(kind));
    all.max_by(|a, b| a.xp.total_cmp(&b.xp))
}

/// "Level 27 · Holo"
fn about(it: &Creature) -> String {
    let special = if it.is_holo() {
        Some("Holo")
    } else if let Some(t) = it.traits.first().and_then(|id| Trait::get(id)) {
        Some(t.name.as_str())
    } else {
        it.has_rare_colors.then_some("Rare colors")
    };
    let level = format!("Level {}", it.level());
    special.map_or(level.clone(), |special| format!("{level} \u{b7} {special}"))
}

/// Its number, its name in each form, your own name for it, its category, or something special about it. The names of
/// its parents count too. `text` is in small letters.
fn fits(it: &Creature, text: &str, catalog: &Catalog) -> bool {
    if text.is_empty() {
        return true;
    }
    if names::searched_number(text).is_some_and(|number| it.species.has_number(number)) {
        return true;
    }
    let species = it.species.to_string();
    let kinds = it.species.kinds();
    let named =
        kinds.iter().copied().chain([&*species]).filter_map(|id| names::all_of(id, catalog)).flatten();
    let categories = kinds.iter().filter_map(|id| catalog.category(catalog.kind(id)?.category.as_ref()?));
    let traits = it.traits.iter().filter_map(|id| Trait::get(id)).map(|t| t.name.clone());
    let special = [
        Some(names::of(it, catalog)),
        it.is_holo().then(|| "Holo".into()),
        it.has_rare_colors.then(|| "Rare colors".into()),
    ];
    let all =
        named.chain(categories.map(|c| c.name.clone())).chain(traits).chain(special.into_iter().flatten());
    all.into_iter().any(|t| t.to_lowercase().contains(text))
}

#[cfg(test)]
mod tests {
    use clankemon_core::World;

    use super::*;

    #[test]
    fn the_search_finds_every_name_of_somebody() {
        let catalog = crate::game::catalog().unwrap();
        let mut world = World::new(1);
        world.choose_starter(&catalog, "tugg", crate::game::now());
        let it = &world.creatures()[0];
        for name in names::all_of("tugg", &catalog).unwrap() {
            assert!(fits(it, &name.to_lowercase(), &catalog), "{name}");
        }
        assert!(!fits(it, &names::all_of("purrrl", &catalog).unwrap()[2].to_lowercase(), &catalog));
        let mut child = it.clone();
        child.species = Species::of("clay", "tugg");
        for name in ["clay+tugg", "clay", "tugg"].iter().flat_map(|id| names::all_of(id, &catalog).unwrap()) {
            assert!(fits(&child, &name.to_lowercase(), &catalog), "{name}");
        }
    }

    #[test]
    fn the_cards_fill_the_page() {
        for (most, room, cards) in
            [(2, 856., 3.), (3, 856., 2.), (3, 516., 1.), (3, 1700., 4.), (3, 300., 1.)]
        {
            let slot = slot_for(most, room);
            let one = slot * most as f32 + 24.;
            let all = cards * one + (cards - 1.) * GAP;
            assert!(all <= room + 0.1 && all > room - 20., "{most} in {room}: {slot}");
            // And one with a kind more isn't wider.
            let places = Places { usual: most, wide: slot, high: CARD };
            if places.of(most + 1) < slot {
                assert!((most + 1) as f32 * places.of(most + 1) <= most as f32 * slot);
            }
        }
    }
}
