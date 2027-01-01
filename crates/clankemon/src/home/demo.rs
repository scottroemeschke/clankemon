//! Buttons for trying things out, without waiting for days. Only in the demo.

use clankemon_core::Trait;
use clankemon_events::{
    Kind,
    event::{NeedReason, ReadyReason, StuckReason},
};
use gpui::{
    AppContext as _, Context, Div, Entity, IntoElement, ParentElement as _, SharedString, Styled as _,
    Subscription, Window, px,
};
use gpui_kit::component::{
    IndexPath, Sizable as _,
    button::Button,
    combobox::{Combobox, ComboboxEvent, ComboboxState},
    h_flex,
    searchable_list::{SearchableListItem, SearchableVec},
    switch::Switch,
    v_flex,
};

use super::{
    Home,
    parts::{card, heading, note, strong, title},
};
use crate::names;

type Picker = ComboboxState<SearchableVec<Choice>>;

/// A rare trait, or none.
#[derive(Clone)]
struct Choice(Option<&'static Trait>);

/// Something that an agent does.
type State = fn() -> Kind;

impl SearchableListItem for Choice {
    type Value = String;

    fn title(&self) -> SharedString {
        self.0.map_or("None".into(), |t| t.name.clone().into())
    }

    fn value(&self) -> &String {
        static NONE: String = String::new();
        self.0.map_or(&NONE, |t| &t.id)
    }
}

pub struct Demo {
    /// Two can have an effect on each other, so you can try both together.
    traits: [Entity<Picker>; 2],
}

impl Demo {
    pub fn new(window: &mut Window, cx: &mut Context<Home>, subscriptions: &mut Vec<Subscription>) -> Self {
        let traits = [(); 2].map(|()| {
            let mut all: Vec<_> = Trait::all().iter().filter(|t| !t.is_later).collect();
            all.sort_by_key(|t| &t.name);
            let choices = std::iter::once(Choice(None)).chain(all.into_iter().map(|t| Choice(Some(t))));
            let choices = SearchableVec::new(choices.collect::<Vec<_>>());
            let picker = cx.new(|cx| {
                ComboboxState::new(choices, vec![IndexPath::default()], window, cx).searchable(true)
            });
            subscriptions.push(cx.subscribe(
                &picker,
                |home: &mut Home, _, event: &ComboboxEvent<SearchableVec<Choice>>, cx| {
                    if matches!(event, ComboboxEvent::Change(_)) {
                        home.dress(None, None, cx);
                    }
                },
            ));
            picker
        });
        Self { traits }
    }
}

impl Home {
    /// What you chose here. `None` leaves something as it is.
    fn dress(&mut self, has_rare_colors: Option<bool>, is_holo: Option<bool>, cx: &mut Context<Self>) {
        let mut traits: Vec<String> =
            self.demo.traits.iter().filter_map(|p| p.read(cx).selected_value()).collect();
        traits.retain(|t| !t.is_empty());
        traits.dedup();
        let world = &self.game.read(cx).world;
        let Some(it) = world.companions().first().and_then(|id| world.creature(*id)) else { return };
        let (colors, holo) = (has_rare_colors.unwrap_or(it.has_rare_colors), is_holo.unwrap_or(it.is_holo()));
        self.play(cx, |world, _, now| world.dress(colors, holo, traits, now));
    }

    pub(super) fn demo(&mut self, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let hurries = game.hurries();
        let it = game.world.companions().first().and_then(|id| game.world.creature(*id));
        let Some(it) = it else { return title("Nobody is here.") };
        let (name, has_rare_colors, is_holo) =
            (names::of(it, &game.catalog), it.has_rare_colors, it.is_holo());
        let states: [(&str, State); 7] = [
            ("Works", || Kind::UserInput { text: "Go on".into() }),
            ("Needs you", || Kind::InputRequired {
                reason: NeedReason::Permission,
                about: "npm install".into(),
            }),
            ("Has no usage left", || Kind::ErrorOccurred {
                reason: StuckReason::UsageLimit,
                message: String::new(),
            }),
            ("Crashes", || Kind::ErrorOccurred { reason: StuckReason::Crashed, message: String::new() }),
            ("Is done", || Kind::TaskComplete { reason: ReadyReason::Finished, answer: "Done.".into() }),
            ("Asks at the end", || Kind::TaskComplete {
                reason: ReadyReason::Finished,
                answer: "Done. Should I push it?".into(),
            }),
            ("Is closed", || Kind::SessionEnd { why: String::new() }),
        ];
        let states = states.map(|(label, kind)| {
            Button::new(label).outline().small().label(label).on_click(
                cx.listener(move |this, _, _, cx| this.game.update(cx, |game, cx| game.pretend(kind(), cx))),
            )
        });
        let moments = [
            Button::new("level").outline().small().label("It reaches a new level").on_click(
                cx.listener(|this, _, _, cx| this.play(cx, |world, _, _| world.pretend_to_level_up())),
            ),
            Button::new("grow")
                .outline()
                .small()
                .label("It can evolve")
                .on_click(cx.listener(|this, _, _, cx| this.play(cx, |world, _, _| world.pretend_to_grow()))),
            Button::new("dream").outline().small().label("Its dream comes true").on_click(
                cx.listener(|this, _, _, cx| this.play(cx, |world, _, now| world.pretend_to_dream(now))),
            ),
            Button::new("special").outline().small().label("You find a special egg").on_click(cx.listener(
                |this, _, _, cx| this.game.update(cx, |game, cx| game.pretend_to_find_special(cx)),
            )),
            Button::new("hatch").outline().small().label("An egg is ready to hatch").on_click(cx.listener(
                |this, _, _, cx| this.play(cx, |world, catalog, now| world.pretend_to_hatch(catalog, now)),
            )),
            Button::new("lights-out").outline().small().label("Two are ready to breed").on_click(
                cx.listener(|this, _, _, cx| {
                    this.game.update(cx, |game, cx| game.pretend_to_be_two(true, cx))
                }),
            ),
        ];
        let pickers =
            self.demo.traits.each_ref().map(|picker| Combobox::new(picker).search_placeholder("Search"));
        let part = |heading_: &'static str, about: &'static str, cx: &Context<Self>| {
            v_flex().gap_1().child(heading(heading_)).child(note(about, cx))
        };
        v_flex()
            .gap_6()
            .child(v_flex().gap_1().child(title("Demo")).child(note(
                "Everything here is pretend, and nothing is saved. Look at your desktop while you click.",
                cx,
            )))
            .child(card(cx).p_5().child(row(
                strong("Time passes quickly"),
                "There's always an egg, and it's ready after a minute or two. Turn it off, and only your clankemon is \
                 there.",
                Switch::new("hurries").checked(hurries).on_click(cx.listener(|this, on: &bool, _, cx| {
                    let on = *on;
                    this.game.update(cx, |game, cx| game.let_it_hurry(on, cx));
                })),
                cx,
            )))
            .child(card(cx).p_5().child(
                v_flex()
                    .gap_4()
                    .child(part("Your agent", "What it does, and what you see then.", cx))
                    .child(h_flex().flex_wrap().gap_2().children(states)),
            ))
            .child(card(cx).p_5().child(
                v_flex()
                    .gap_4()
                    .child(part(
                        "Moments",
                        "Hatching, evolving and breeding wait for your click, on your desktop or in this window.",
                        cx,
                    ))
                    .child(h_flex().flex_wrap().gap_2().children(moments)),
            ))
            .child(card(cx).p_5().child(
                v_flex()
                    .gap_4()
                    .child(part("How it looks", "All rare colors and traits, on the one on your desktop.", cx))
                    .child(row(
                        strong("Rare colors"),
                        format!("{name} in other colors"),
                        Switch::new("colors").checked(has_rare_colors).on_click(cx.listener(
                            |this, on: &bool, _, cx| this.dress(Some(*on), None, cx),
                        )),
                        cx,
                    ))
                    .child(row(
                        strong("Holo"),
                        "It shimmers, because its dream came true",
                        Switch::new("holo").checked(is_holo).on_click(
                            cx.listener(|this, on: &bool, _, cx| this.dress(None, Some(*on), cx)),
                        ),
                        cx,
                    ))
                    .child(v_flex().gap_2().child(strong("Rare traits")).children(pickers)),
            ))
    }
}

/// A name with one line below, and what belongs to it on the right.
fn row(name: Div, about: impl Into<SharedString>, control: impl IntoElement, cx: &Context<Home>) -> Div {
    h_flex()
        .justify_between()
        .gap(px(24.))
        .child(v_flex().flex_1().min_w_0().child(name).child(note(about, cx)))
        .child(control)
}
