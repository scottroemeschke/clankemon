//! A small window to choose one of yours: for your desktop, or for breeding.

use std::cell::Cell;

use clankemon_core::{Creature, Id};
use gpui::{
    AnyElement, AppContext as _, Context, Div, Entity, Focusable as _, IntoElement, ParentElement as _,
    ScrollStrategy, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px, rgb,
};
use gpui_kit::component::{
    ActiveTheme as _, VirtualListScrollHandle, WindowExt as _, h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};

use super::{
    Home,
    breeding::Problem,
    collection::{ORDERS, Order},
    parts::{self, Sign, note, text_of},
};
use crate::look;

const WIDE: f32 = 664.;
const HIGH: f32 = 410.;

pub struct Chooser {
    search: Entity<InputState>,
    order: Order,
    scroll: VirtualListScrollHandle,
    what: What,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Desktop,
    /// The first or the second place on the page for breeding.
    Breeding(usize),
}

impl Chooser {
    pub fn new(window: &mut Window, cx: &mut Context<Home>, subscriptions: &mut Vec<Subscription>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        subscriptions.push(cx.subscribe(&search, |home: &mut Home, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                home.chooser.scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }
        }));
        // The newest one is most often who you want here.
        Self { search, order: Order::Newest, scroll: VirtualListScrollHandle::new(), what: What::Desktop }
    }
}

impl Home {
    pub(super) fn choose_for_desktop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.choose(What::Desktop, "Choose a Clankemon for your desktop", window, cx);
    }

    pub(super) fn choose_for_breeding(&mut self, place: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.choose(What::Breeding(place), "Choose a Clankemon to breed", window, cx);
    }

    fn choose(&mut self, what: What, title: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.chooser.what = what;
        self.chooser.scroll.scroll_to_item(0, ScrollStrategy::Top);
        // The window may only just be opening.
        cx.defer_in(window, move |this, window, cx| {
            this.chooser.search.update(cx, |search, cx| search.set_value("", window, cx));
            let (home, search) = (cx.entity(), this.chooser.search.clone());
            let is_first = Cell::new(true);
            window.open_dialog(cx, move |dialog, window, cx| {
                if is_first.replace(false) {
                    search.focus_handle(cx).focus(window, cx);
                }
                let content = home.update(cx, |home, cx| home.chooser(cx));
                dialog.title(title).w(px(WIDE + 48.)).bg(cx.theme().popover).child(content)
            });
        });
    }

    fn chooser(&mut self, cx: &mut Context<Self>) -> Div {
        let chosen = ORDERS.iter().position(|(order, _)| *order == self.chooser.order);
        let choose = cx.listener(|this: &mut Self, i: &usize, _, cx| {
            this.chooser.order = ORDERS[*i].0;
            this.chooser.scroll.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        });
        let orders = parts::segments("chooser-order", &ORDERS.map(|(_, name)| name), chosen, choose, cx);
        let icon = div().text_color(cx.theme().muted_foreground).child(Sign::Search.icon());
        let search = Input::new(&self.chooser.search).prefix(icon).cleanable(true);
        let text = self.chooser.search.read(cx).value().trim().to_lowercase();
        let what = self.chooser.what;
        let keep = |it: &Creature| match what {
            What::Desktop => true,
            What::Breeding(place) => self.suits(place, it, cx) != Err(Problem::NeverFits),
        };
        let all = self.sorted(self.chooser.order, &text, keep, cx);
        let list = match all.is_empty() {
            true => note("No matches", cx).text_size(px(13.)).pt(px(16.)),
            false => {
                let scroll = self.chooser.scroll.clone();
                self.cards("chooser", all, WIDE - 14., 118., &scroll, cx, |this, id, wide, cx| {
                    this.choice(id, wide, cx)
                })
            }
        };
        v_flex()
            .h(px(HIGH))
            .gap(px(14.))
            .child(h_flex().gap(px(14.)).child(div().flex_1().child(search)).child(orders))
            .child(list)
    }

    fn choice(&mut self, id: Id, wide: f32, cx: &mut Context<Self>) -> AnyElement {
        let world = &self.game.read(cx).world;
        let Some(it) = world.creature(id).cloned() else { return div().into_any_element() };
        let what = self.chooser.what;
        let (is_here, problem) = match what {
            What::Desktop => (world.companions().contains(&id), None),
            What::Breeding(place) => {
                (self.breeding.chosen[place] == Some(id), self.suits(place, &it, cx).err())
            }
        };
        let about = match (problem, is_here && what == What::Desktop) {
            (Some(problem), _) => note(problem.text(), cx).text_size(px(11.5)),
            (_, true) => text_of("On your desktop", 11.5).text_color(rgb(look::VIOLET)),
            _ => note(format!("Level {}", it.level()), cx).text_size(px(11.5)),
        };
        let card = self.card_of(&it, wide, about, is_here, false, cx);
        if problem.is_some() {
            return card.opacity(0.4).cursor_default().into_any_element();
        }
        card.on_click(cx.listener(move |this, _, window, cx| {
            match what {
                What::Desktop => this.put_on_desktop(id, cx),
                What::Breeding(place) => this.take_for_breeding(place, id, cx),
            }
            window.close_dialog(cx);
        }))
        .into_any_element()
    }
}
