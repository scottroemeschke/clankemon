//! The page of one clankemon: how it looks, where it's from, its family and its story.

use std::time::Duration;

use clankemon_core::{Creature, Form as Reached, How, Id, Trait};
use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Div, Entity, Focusable as _, FontWeight, Image,
    ImageFormat, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
    rgb,
};
use gpui_kit::component::{
    ActiveTheme as _,
    button::ButtonVariants as _,
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};

use super::{
    Home, Page,
    overview::{next_form, number},
    parts::{self, Sign, button, button_with, chip, note, over, text_of},
};
use crate::{days, look, names, pictures::Subject, share, sound};

/// Under this, its picture is above the rest, and not next to it.
const NARROW: f32 = 760.;
const PICTURE: f32 = 290.;
/// How many others are shown in a row.
const MOST: usize = 5;

/// Its new name, while you write it. And whether a picture was just copied.
pub struct Naming {
    name: Entity<InputState>,
    who: Option<Id>,
    has_copied: bool,
}

impl Naming {
    pub fn new(window: &mut Window, cx: &mut Context<Home>, subscriptions: &mut Vec<Subscription>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Its name"));
        subscriptions.push(cx.subscribe(&name, |home: &mut Home, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                home.rename(cx);
            }
        }));
        Self { name, who: None, has_copied: false }
    }

    pub fn stop(&mut self) {
        (self.who, self.has_copied) = (None, false);
    }
}

impl Home {
    fn rename(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.creature.who.take() else { return };
        let name = self.creature.name.read(cx).value().trim().to_string();
        self.play(cx, |world, _, _| {
            world.rename(id, &name);
            vec![]
        });
        cx.notify();
    }

    pub(super) fn creature(&mut self, id: Id, cx: &mut Context<Self>) -> Div {
        let Some(it) = self.game.read(cx).world.creature(id).cloned() else {
            return note("It isn\u{2019}t here anymore.", cx);
        };
        let is_narrow = self.wide < NARROW;
        let back = self.came_from(cx).map(|place| {
            let hover = cx.theme().foreground;
            let row = h_flex()
                .gap(px(6.))
                .text_color(cx.theme().muted_foreground)
                .hover(move |d| d.text_color(hover))
                .child(Sign::Back.icon())
                .child(text_of(place.clone(), 13.));
            let row = parts::clickable(row, "back", format!("Back to {place}"), cx);
            let row = row.on_click(cx.listener(|this, _, window, cx| this.back(window, cx)));
            h_flex().h(px(20.)).child(row)
        });
        let picture = self.yours(&it, PICTURE, cx);
        let left = v_flex()
            .flex_none()
            .w(px(PICTURE))
            .child(div().ml(px(-6.)).child(picture))
            .children(self.appearance(&it, cx));
        let right = v_flex()
            .flex_1()
            .min_w_0()
            .child(self.name_and_level(&it, cx))
            .child(self.actions(&it, cx).pt(px(20.)))
            .child(self.facts(&it, cx).mt(px(26.)))
            .child(self.story(&it, is_narrow, cx).pt(px(24.)));
        v_flex().children(back).map(|d| match is_narrow {
            true => d.child(v_flex().gap(px(20.)).child(left).child(right)),
            false => {
                d.child(h_flex().items_start().gap(px(40.)).child(left.pt(px(6.))).child(right.pt(px(12.))))
            }
        })
    }

    /// Baby, grown up, last form. What it hasn't reached is a black shape.
    fn appearance(&mut self, it: &Creature, cx: &mut Context<Self>) -> Option<Div> {
        if !Self::has_picture(it) {
            return None;
        }
        let catalog_name = |form, this: &Self, cx: &Context<Self>| {
            names::of_kind(&it.species.to_string(), names::form(form), &this.game.read(cx).catalog)
        };
        let tiles: Vec<_> = [Reached::Baby, Reached::Grown, Reached::Last]
            .into_iter()
            .map(|form| {
                let (id, kind) = (it.id, it.species.to_string());
                let is_there = form <= it.form;
                let is_chosen = form == it.look();
                let picture = match is_there {
                    true => {
                        let look = names::look(it);
                        let subject = Subject::Clankemon { kind, form: names::form(form), look };
                        let figure = self.figure(subject, 76., cx);
                        div().relative().w(px(76.)).h(px(76.)).children(figure)
                    }
                    false => self.portrait(Subject::Shape { kind, form: names::form(form) }, 76., cx),
                };
                let label = match is_there {
                    true => catalog_name(form, self, cx),
                    false => format!("Level {}", form.level()),
                };
                let tile = parts::card(cx)
                    .w(px(88.))
                    .h(px(88.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .when(is_chosen, |d| d.border_1().border_color(rgb(look::VIOLET)))
                    .child(picture);
                let tile = match is_there && !is_chosen {
                    true => parts::opens(tile, SharedString::from(format!("{form:?}")), label.clone(), cx)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.play(cx, |world, _, _| world.choose_look(id, form));
                        }))
                        .into_any_element(),
                    false => tile.into_any_element(),
                };
                let label = text_of(label, 12.).text_center().w_full();
                let label = if is_there { label } else { label.text_color(cx.theme().muted_foreground) };
                let number = names::number(&it.species, form);
                let number = number.map(|n| parts::number(n, 11.5, cx).text_center().w_full());
                let label = v_flex().w_full().child(label).children(number);
                v_flex().w(px(88.)).gap(px(6.)).child(tile).child(label)
            })
            .collect();
        Some(
            v_flex()
                .gap(px(10.))
                .pt(px(12.))
                .child(over("Appearance", cx))
                .child(h_flex().items_start().gap(px(10.)).children(tiles)),
        )
    }

    fn name_and_level(&mut self, it: &Creature, cx: &mut Context<Self>) -> Div {
        let name = names::of(it, &self.game.read(cx).catalog);
        let id = it.id;
        let title = match self.creature.who == Some(id) {
            true => h_flex().h(px(44.)).child(div().w(px(300.)).child(Input::new(&self.creature.name))),
            false => {
                let (current, muted) = (name.clone(), cx.theme().muted_foreground);
                let pen = parts::small_button(Sign::Pen, "rename", "Give it a name")
                    .text_color(muted)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let current = current.clone();
                        this.creature.who = Some(id);
                        this.creature.name.update(cx, |input, cx| {
                            input.set_value(current, window, cx);
                            input.focus_handle(cx).focus(window, cx);
                        });
                        // So that a new name replaces the old one. The field is only there from the next picture on.
                        window.on_next_frame(|window, _| {
                            window.on_next_frame(|window, cx| {
                                window.dispatch_action(Box::new(gpui_kit::component::input::SelectAll), cx);
                            });
                        });
                        cx.notify();
                    }));
                h_flex()
                    .min_h(px(44.))
                    .gap(px(10.))
                    .child(text_of(name, 32.).line_height(px(42.)).font_weight(FontWeight::SEMIBOLD))
                    .child(pen)
            }
        };
        let level = text_of(format!("Level {}", it.level()), 14.).font_weight(FontWeight::SEMIBOLD);
        let next = next_form(it).map(|text| note(format!("\u{b7}   {text}"), cx).text_size(px(13.)));
        let number = names::number(&it.species, it.form);
        let number = number.map(|n| parts::number(format!("No. {n}"), 13., cx));
        v_flex().children(number).child(title).child(h_flex().gap(px(14.)).child(level).children(next))
    }

    fn actions(&mut self, it: &Creature, cx: &mut Context<Self>) -> Div {
        let id = it.id;
        let is_here = self.game.read(cx).world.companions().contains(&id);
        let put = match is_here {
            true => h_flex()
                .h(px(34.))
                .gap(px(8.))
                .pr(px(12.))
                .text_color(rgb(look::VIOLET))
                .child(Sign::Check.icon())
                .child(text_of("It\u{2019}s on your desktop", 13.).font_weight(FontWeight::MEDIUM))
                .into_any_element(),
            false => button("put", "Put it on your desktop")
                .primary()
                .h(px(34.))
                .on_click(cx.listener(move |this, _, _, cx| this.put_on_desktop(id, cx)))
                .into_any_element(),
        };
        let (kind, form, is_holo) = (it.species.to_string(), names::form(it.look()), it.is_holo());
        let hear = sound::has_cry(&kind).then(|| {
            button_with(Sign::Sound, "hear", sound::hear_it(cx))
                .outline()
                .h(px(34.))
                .on_click(move |_, _, cx| sound::play(&kind, form, is_holo, cx))
        });
        let copy = Self::has_picture(it).then(|| {
            let (sign, label) = match self.creature.has_copied {
                true => (Sign::Check, "Copied"),
                false => (Sign::Copy, "Copy picture"),
            };
            let it = it.clone();
            button_with(sign, "copy", label)
                .ghost()
                .h(px(34.))
                .text_color(cx.theme().muted_foreground)
                .on_click(cx.listener(move |this, _, _, cx| this.copy_picture(&it, cx)))
        });
        h_flex().flex_wrap().gap(px(8.)).child(put).children(hear).children(copy)
    }

    /// Puts it onto the clipboard, on a dark card with its name.
    fn copy_picture(&mut self, it: &Creature, cx: &mut Context<Self>) {
        let (subject, name) = (Subject::of(it), names::of(it, &self.game.read(cx).catalog));
        let made = cx.background_spawn(async move { share::card(&subject, &name) });
        cx.spawn(async move |this, cx| {
            let made = made.await;
            this.update(cx, |this, cx| {
                match made {
                    Ok(png) => {
                        let image = Image::from_bytes(ImageFormat::Png, png);
                        cx.write_to_clipboard(ClipboardItem::new_image(&image));
                        (this.creature.has_copied, this.problem) = (true, None);
                    }
                    Err(error) => {
                        crate::log::failed("draw", "can't copy a picture", &error);
                        this.problem = Some(format!("{error:#}"));
                    }
                }
                cx.notify();
            })?;
            cx.background_executor().timer(Duration::from_secs(2)).await;
            this.update(cx, |this, cx| {
                this.creature.has_copied = false;
                cx.notify();
            })
        })
        .detach();
    }

    fn facts(&mut self, it: &Creature, cx: &mut Context<Self>) -> Div {
        let rows = [
            Some(self.found(it, cx)),
            Some(self.kind(it, cx)),
            special(it, cx),
            dream(it, cx),
            Some(self.family(it, cx)),
        ];
        let border = cx.theme().border;
        let rows = rows.into_iter().flatten().enumerate();
        let rows = rows.map(|(i, row)| if i > 0 { row.border_t_1().border_color(border) } else { row });
        parts::card(cx).px(px(18.)).py(px(4.)).children(rows)
    }

    fn found(&self, it: &Creature, cx: &mut Context<Self>) -> Div {
        let day = days::long(it.origin.at.day);
        let place = it.origin.folder.as_ref().map(|f| format!(", in {f}")).unwrap_or_default();
        let how = match it.origin.how {
            How::Chosen => Some("your first one".to_string()),
            How::Bred { .. } => Some("from two of yours".into()),
            _ => it.origin.note.as_ref().map(|n| format!("while {n}")),
        };
        let label = if it.origin.how == How::Chosen { "Chosen" } else { "Found" };
        fact(label, cx).child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(text_of(format!("{day}{place}"), 13.))
                .children(how.map(|text| note(text, cx))),
        )
    }

    /// Its category, and the others of its kind.
    fn kind(&mut self, it: &Creature, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let (catalog, world) = (&game.catalog, &game.world);
        let same: Vec<Creature> =
            world.creatures().iter().filter(|c| c.species == it.species).cloned().collect();
        let first = match catalog.kind(&it.species.to_string()) {
            Some(kind) => {
                let category = kind.category.as_ref().and_then(|id| catalog.category(id));
                let (name, (have, all)) = match category {
                    Some(c) => (c.name.clone(), world.progress(catalog, &c.id)),
                    None => {
                        let has = |k: &&clankemon_core::Kind| {
                            world.creatures().iter().any(|c| c.species.is_pure(&k.id))
                        };
                        (
                            "Starters".into(),
                            (catalog.starters().filter(has).count(), catalog.starters().count()),
                        )
                    }
                };
                let category = kind.category.clone();
                h_flex()
                    .gap(px(8.))
                    .child(parts::link("category", name, cx).on_click(cx.listener(
                        move |this, _, window, cx| this.visit_category(category.clone(), window, cx),
                    )))
                    .child(note(format!("\u{b7}  {have} of {all}"), cx).text_size(px(13.)))
            }
            None => {
                let name = |id: &str| catalog.kind(id).map_or(id.to_string(), |k| k.name.clone());
                let [a, b] = it.species.kinds().map(name);
                div().child(text_of(format!("A child of {a} and {b}"), 13.))
            }
        };
        let how_many = match same.len() {
            1 => "You have one".to_string(),
            n => format!("You have {} of them", number(n)),
        };
        let others: Vec<_> = match same.len() {
            0 | 1 => vec![],
            _ => same.iter().take(MOST).map(|other| self.other(other, other.id == it.id, cx)).collect(),
        };
        fact("Kind", cx)
            .child(v_flex().flex_1().min_w_0().items_start().child(first).child(note(how_many, cx)))
            .child(h_flex().gap(px(8.)).children(others))
    }

    fn other(&mut self, other: &Creature, is_this: bool, cx: &mut Context<Self>) -> AnyElement {
        let name = names::of(other, &self.game.read(cx).catalog);
        let picture = match Self::has_picture(other) {
            true => {
                let figure = self.figure(Subject::of(other), 36., cx);
                div().relative().w(px(36.)).h(px(36.)).children(figure)
            }
            false => super::no_picture(36., cx),
        };
        let tile = h_flex()
            .w(px(40.))
            .h(px(40.))
            .justify_center()
            .rounded(px(8.))
            .bg(cx.theme().secondary)
            .when(is_this, |d| d.border_1().border_color(rgb(look::VIOLET)))
            .child(picture);
        if is_this {
            return tile.into_any_element();
        }
        let id = other.id;
        parts::opens(tile, SharedString::from(format!("other-{id}")), name, cx)
            .on_click(cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)))
            .into_any_element()
    }

    /// Its parents, its children, and who it could have one with.
    fn family(&mut self, it: &Creature, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let world = &game.world;
        let get =
            |ids: Vec<Id>| ids.into_iter().filter_map(|id| world.creature(id)).cloned().collect::<Vec<_>>();
        let parents = get(it.parents().map(Vec::from).unwrap_or_default());
        let is_parent = |c: &&Creature| c.parents().is_some_and(|p| p.contains(&it.id));
        let children: Vec<Creature> = world.creatures().iter().filter(is_parent).cloned().collect();
        let mut fitting: Vec<&Creature> =
            world.creatures().iter().filter(|c| game.can_have_child(it.id, c.id)).collect();
        fitting.sort_by(|a, b| b.xp.total_cmp(&a.xp));
        // One of each kind is enough here.
        let mut kinds = Vec::new();
        fitting.retain(|c| {
            let is_new = !kinds.contains(&c.species);
            kinds.push(c.species.clone());
            is_new
        });
        let fitting: Vec<Creature> = fitting.into_iter().take(3).cloned().collect();
        let line = |text: &'static str, who: Vec<AnyElement>, cx: &Context<Self>| {
            h_flex().flex_wrap().gap(px(8.)).min_h(px(24.)).child(note(text, cx)).children(who)
        };
        let from = match (parents.is_empty(), it.origin.how) {
            (false, _) => {
                let who = parents.iter().map(|p| self.relative(p, cx)).collect();
                line("Its parents", who, cx)
            }
            (_, How::Chosen) => div().child(text_of("No parents: you chose it", 13.)),
            (_, How::Bred { .. }) => div().child(text_of("Its parents aren\u{2019}t here anymore", 13.)),
            _ => div().child(text_of("No parents: you found it", 13.)),
        };
        let children = (!children.is_empty()).then(|| {
            let who = children.iter().map(|c| self.relative(c, cx)).collect::<Vec<_>>();
            line(if who.len() == 1 { "Its child" } else { "Its children" }, who, cx)
        });
        let can = !fitting.is_empty();
        let fitting = can.then(|| {
            let who = fitting.iter().map(|c| self.relative(c, cx)).collect();
            line("It can have a child with", who, cx)
        });
        let id = it.id;
        let go = can.then(|| {
            button("breeding", "Breeding")
                .outline()
                .h(px(30.))
                .on_click(cx.listener(move |this, _, window, cx| this.breed(id, window, cx)))
        });
        fact("Family", cx)
            .child(v_flex().flex_1().min_w_0().child(from).children(children).children(fitting))
            .children(go)
    }

    /// Somebody else in a line, as a small button.
    fn relative(&mut self, it: &Creature, cx: &mut Context<Self>) -> AnyElement {
        let (id, name) = (it.id, names::of(it, &self.game.read(cx).catalog));
        let picture = Self::has_picture(it).then(|| {
            let figure = self.figure(Subject::of(it), 22., cx);
            div().relative().flex_none().w(px(22.)).h(px(22.)).children(figure)
        });
        let pill = h_flex()
            .h(px(24.))
            .pl(px(if picture.is_some() { 4. } else { 10. }))
            .pr(px(10.))
            .gap(px(5.))
            .rounded(px(12.))
            .bg(cx.theme().secondary)
            .text_color(rgb(look::VIOLET))
            .children(picture)
            .child(text_of(name.clone(), 12.5).font_weight(FontWeight::MEDIUM));
        let hover = cx.theme().secondary_hover;
        parts::clickable(pill, SharedString::from(format!("relative-{id}")), name, cx)
            .hover(move |d| d.bg(hover))
            .on_click(cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)))
            .into_any_element()
    }

    /// The days that counted, on a line.
    fn story(&self, it: &Creature, is_narrow: bool, cx: &mut Context<Self>) -> Div {
        let grew = |form| it.grew.iter().find(|g| g.form == form).map(|g| g.day);
        let hatched = it.hatched.map(|at| at.day);
        let mut points = match it.origin.how {
            How::Chosen => vec![("Chosen", hatched)],
            How::Bred { .. } => vec![("Egg", Some(it.origin.at.day)), ("Hatched", hatched)],
            _ => vec![("Found", Some(it.origin.at.day)), ("Hatched", hatched)],
        };
        points.push(("Grew up", grew(Reached::Grown)));
        points.push(("Last form", grew(Reached::Last)));
        if let Some(day) = it.dream_came_true {
            points.push(("Dream", Some(day)));
        }
        // What's still to come is at the end.
        points.sort_by_key(|(_, day)| day.unwrap_or(i64::MAX));
        let room = if is_narrow { self.wide } else { self.wide - PICTURE - 40. };
        let gap = ((room - 60.) / (points.len() - 1) as f32).floor().min(150.);
        let line = line_of_points(
            &points.iter().map(|(_, day)| day.is_some()).collect::<Vec<_>>(),
            None,
            gap,
            cx.theme().background,
        );
        let labels = points.iter().map(|(what, day)| {
            let what = text_of(*what, 12.5).font_weight(FontWeight::MEDIUM);
            let what = if day.is_some() { what } else { what.text_color(cx.theme().muted_foreground) };
            v_flex()
                .w(px(gap))
                .flex_none()
                .child(what)
                .children(day.map(|d| note(days::short(d), cx).text_size(px(12.))))
        });
        v_flex()
            .child(over("Its story", cx))
            .child(div().pt(px(12.)).child(line))
            .child(h_flex().pt(px(6.)).items_start().children(labels))
    }
}

/// Points on a line, `gap` apart. Those that are reached are filled. The one at `now` is larger.
pub(super) fn line_of_points(reached: &[bool], now: Option<usize>, gap: f32, back: gpui::Hsla) -> Div {
    const HIGH: f32 = 18.;
    let mut line = div().relative().h(px(HIGH)).w(px(gap * (reached.len() - 1) as f32 + 16.));
    for (i, pair) in reached.windows(2).enumerate() {
        let color = if pair[1] { look::VIOLET } else { look::EDGE };
        let part = div().absolute().top(px(HIGH / 2. - 1.)).left(px(8. + i as f32 * gap));
        line = line.child(part.w(px(gap)).h(px(2.)).bg(rgb(color)));
    }
    for (i, is_reached) in reached.iter().enumerate() {
        let wide = if now == Some(i) { 18. } else { 14. };
        let point = div()
            .absolute()
            .left(px(8. + i as f32 * gap - wide / 2.))
            .top(px((HIGH - wide) / 2.))
            .w(px(wide))
            .h(px(wide))
            .rounded(px(wide / 2.))
            .border_2();
        line = line.child(match is_reached {
            true => point.bg(rgb(look::VIOLET)).border_color(rgb(look::VIOLET)),
            false => point.bg(back).border_color(rgb(look::EDGE)),
        });
    }
    line
}

fn fact(label: &'static str, cx: &Context<Home>) -> Div {
    h_flex()
        .min_h(px(56.))
        .py(px(8.))
        .gap(px(12.))
        .items_start()
        .child(note(label, cx).flex_none().w(px(88.)))
}

fn special(it: &Creature, cx: &Context<Home>) -> Option<Div> {
    let colors =
        it.has_rare_colors.then(|| ("Rare colors".to_string(), "Hardly anybody looks like this".to_string()));
    let traits = it.traits.iter().filter_map(|id| Trait::get(id));
    let traits = traits.map(|t| (t.name.clone(), sentence(&t.see)));
    let all: Vec<_> = colors.into_iter().chain(traits).collect();
    if all.is_empty() {
        return None;
    }
    let all = all
        .into_iter()
        .map(|(name, text)| v_flex().items_start().gap(px(4.)).child(chip(name, cx)).child(note(text, cx)));
    Some(fact("Special", cx).child(v_flex().flex_1().min_w_0().gap(px(8.)).children(all)))
}

fn dream(it: &Creature, cx: &Context<Home>) -> Option<Div> {
    let dream = it.dream()?;
    let text = match it.dream_came_true {
        Some(day) => format!("It came true on {}, and now it\u{2019}s a holo", days::long(day)),
        None => "When it comes true, it turns into a holo".into(),
    };
    let dream = text_of(format!("\u{201c}{}\u{201d}", dream.of), 13.);
    Some(fact("Dream", cx).child(v_flex().flex_1().min_w_0().child(dream).child(note(text, cx))))
}

/// With a capital letter, and without a dot at the end.
fn sentence(text: &str) -> String {
    let text = text.trim_end_matches('.');
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}
