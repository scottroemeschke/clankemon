//! The page of one clankemon: how it looks, where it's from, its family and its story.

use std::time::Duration;

use clankemon_core::{Catalog, Creature, Form as Reached, How, Id, News, Rarity, Trait};
use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Div, Entity, Focusable as _, FontWeight, Image,
    ImageFormat, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, linear_color_stop,
    linear_gradient, prelude::FluentBuilder as _, px, rgb,
};
use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _,
    button::ButtonVariants as _,
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};

use super::{
    Home, Page,
    overview::{next_form, not_out},
    parts::{self, Sign, button, button_with, chip, note, over, text_of},
};
use crate::{
    companion::{Whereabouts, whereabouts},
    days, fonts, look, names,
    pictures::Subject,
    share, sound,
};

/// Under this, its picture is above the rest, and not next to it.
const NARROW: f32 = 760.;
const PICTURE: f32 = 280.;
/// How many others are shown in a row.
const MOST: usize = 5;

/// What you can copy of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Card,
    Picture,
    Text,
}

impl What {
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Card => ("Card", "Image with name, number and level"),
            Self::Picture => ("Image only", "Transparent background"),
            Self::Text => ("Text", "Name, number and level"),
        }
    }
}

/// Its new name, while you write it. And what was just copied.
pub struct Naming {
    name: Entity<InputState>,
    who: Option<Id>,
    copied: Option<What>,
}

impl Naming {
    pub fn new(window: &mut Window, cx: &mut Context<Home>, subscriptions: &mut Vec<Subscription>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name"));
        subscriptions.push(cx.subscribe(&name, |home: &mut Home, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                home.rename(cx);
            }
        }));
        Self { name, who: None, copied: None }
    }

    pub fn stop(&mut self) {
        (self.who, self.copied) = (None, None);
    }
}

/// What everybody of its kind is called in its form, also if it has a nickname.
fn kind_of(it: &Creature, catalog: &Catalog) -> String {
    names::of_kind(&it.species.to_string(), names::form(it.form), catalog)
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

    /// Opens the field for it, with the one that it has. Without one, it shows the name that stays if you write nothing.
    pub(super) fn write_nickname(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let game = self.game.read(cx);
        let Some(it) = game.world.creature(id) else { return };
        let (nickname, kind) = (it.name.clone().unwrap_or_default(), kind_of(it, &game.catalog));
        self.creature.who = Some(id);
        self.creature.name.update(cx, |input, cx| {
            input.set_placeholder(kind, window, cx);
            input.set_value(nickname, window, cx);
            input.focus_handle(cx).focus(window, cx);
        });
        // So that a new name replaces the old one. The field is only there from the next picture on.
        window.on_next_frame(|window, _| {
            window.on_next_frame(|window, cx| {
                window.dispatch_action(Box::new(gpui_kit::component::input::SelectAll), cx);
            });
        });
        cx.notify();
    }

    pub(super) fn creature(&mut self, id: Id, cx: &mut Context<Self>) -> Div {
        let Some(it) = self.game.read(cx).world.creature(id).cloned() else {
            return note("This Clankemon no longer exists.", cx);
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
        v_flex()
            .children(back)
            .child(self.hero(&it, is_narrow, cx).mt(px(12.)))
            .children(self.evolution(&it, cx).map(|forms| forms.pt(px(26.))))
            .child(over("Details", cx).pt(px(26.)).pb(px(12.)))
            .child(self.facts(&it, cx))
            .child(self.story(&it, cx).pt(px(26.)))
            .child(self.activity(&it, cx).pt(px(26.)))
    }

    /// The large card at the top, in its own color.
    fn hero(&mut self, it: &Creature, is_narrow: bool, cx: &mut Context<Self>) -> Div {
        let wide = if is_narrow { 220. } else { PICTURE };
        let (color, light) = self.pictures.glow(&Subject::of(it));
        let color = gpui::Hsla::from(rgb(color));
        let picture = self.yours(it, wide, cx);
        let stage = div()
            .relative()
            .flex_none()
            .w(px(wide))
            .h(px(wide))
            .child(crate::live::lit(light, wide, 0.34).absolute().top_0().left_0())
            .child(picture);
        let back = linear_gradient(
            115.,
            linear_color_stop(color.opacity(0.17), 0.),
            linear_color_stop(color.opacity(0.04), 1.),
        );
        let about = v_flex()
            .flex_1()
            .min_w_0()
            .child(self.name_and_level(it, color, cx))
            .child(self.actions(it, cx).pt(px(22.)));
        div().rounded(px(16.)).bg(cx.theme().muted).overflow_hidden().child(
            h_flex()
                .rounded(px(16.))
                .bg(back)
                .border_1()
                .border_color(color.opacity(0.4))
                .px(px(if is_narrow { 16. } else { 28. }))
                .py(px(18.))
                .gap(px(if is_narrow { 18. } else { 36. }))
                .child(stage)
                .child(about),
        )
    }

    /// Its three forms. What it hasn't reached is a black shape.
    fn evolution(&mut self, it: &Creature, cx: &mut Context<Self>) -> Option<Div> {
        if !Self::has_picture(it) {
            return None;
        }
        let gap = 12.;
        let wide = ((self.wide - 2. * gap) / 3.).floor();
        let size = if wide < 240. { 72. } else { 104. };
        let tiles: Vec<_> = [Reached::Baby, Reached::Grown, Reached::Last]
            .into_iter()
            .map(|form| {
                let (id, kind) = (it.id, it.species.to_string());
                let is_there = form <= it.form;
                let is_chosen = form == it.look();
                let picture = match is_there {
                    true => {
                        let look = names::look(it);
                        let subject =
                            Subject::Clankemon { kind: kind.clone(), form: names::form(form), look };
                        let figure = self.figure(subject, size, cx);
                        div().relative().flex_none().w(px(size)).h(px(size)).children(figure)
                    }
                    false => {
                        let shape = Subject::Shape { kind: kind.clone(), form: names::form(form) };
                        self.portrait(shape, size, cx)
                    }
                };
                let catalog = &self.game.read(cx).catalog;
                let label =
                    if is_there { names::of_kind(&kind, names::form(form), catalog) } else { "???".into() };
                let level = format!("Level {}", form.level());
                let about = v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .children(names::number(&it.species, form).map(|n| {
                        parts::number(format!("No. {n}"), 13., cx).font_weight(FontWeight::SEMIBOLD)
                    }))
                    .child(text_of(label.clone(), 15.).font_weight(FontWeight::SEMIBOLD))
                    .child(note(level, cx))
                    .when(is_chosen, |d| {
                        let shown = text_of("Shown", 12.).font_weight(FontWeight::MEDIUM);
                        d.child(shown.text_color(rgb(look::VIOLET)))
                    });
                let tile = parts::card(cx)
                    .w(px(wide))
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .p(px(12.))
                    .gap(px(12.))
                    .border_1()
                    .border_color(if is_chosen { rgb(look::VIOLET).into() } else { cx.theme().muted })
                    .child(picture)
                    .child(about);
                match is_there && !is_chosen {
                    true => parts::opens(tile, SharedString::from(format!("{form:?}")), label, cx)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.play(cx, |world, _, _| world.choose_look(id, form));
                        }))
                        .into_any_element(),
                    false => tile.into_any_element(),
                }
            })
            .collect();
        Some(
            v_flex()
                .gap(px(12.))
                .child(over("Evolution", cx))
                .child(h_flex().items_stretch().gap(px(gap)).children(tiles)),
        )
    }

    fn name_and_level(&mut self, it: &Creature, color: gpui::Hsla, cx: &mut Context<Self>) -> Div {
        let name = names::of(it, &self.game.read(cx).catalog);
        let id = it.id;
        let quiet = cx.theme().muted_foreground;
        let (words, short) = match it.name {
            Some(_) => ("Change nickname", "Change"),
            None => ("Add nickname", "Add nickname"),
        };
        let pen = parts::small_button(Sign::Pen, "rename", words)
            .label(short)
            .text_color(quiet)
            .on_click(cx.listener(move |this, _, window, cx| this.write_nickname(id, window, cx)));
        let title = if self.creature.who == Some(id) {
            v_flex()
                .child(h_flex().h(px(54.)).child(div().w(px(300.)).child(Input::new(&self.creature.name))))
        } else if it.name.is_none() {
            let name = parts::headline(name, 46.).line_height(px(54.));
            v_flex().child(h_flex().min_h(px(54.)).flex_wrap().gap_x(px(10.)).child(name).child(pen))
        } else {
            let reset = parts::small_button(Sign::Back, "reset-name", "Use its original name again")
                .label("Reset")
                .text_color(quiet)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.play(cx, |world, _, _| {
                        world.rename(id, "");
                        vec![]
                    });
                    cx.notify();
                }));
            // Nicknames can be much longer than our own names.
            let (size, high) = if name.chars().count() > 12 { (30., 38.) } else { (46., 54.) };
            // This says who it is.
            let kind = text_of(kind_of(it, &self.game.read(cx).catalog), 15.)
                .text_color(cx.theme().foreground.opacity(0.75));
            v_flex()
                .child(parts::headline(name, size).line_height(px(high)).w_full().whitespace_normal())
                .child(h_flex().flex_wrap().gap_x(px(4.)).child(kind.pr(px(4.))).child(pen).child(reset))
        };
        let level = parts::headline(format!("Level {}", it.level()), 21.);
        let next =
            next_form(it).map(|text| text_of(text, 13.).text_color(cx.theme().foreground.opacity(0.75)));
        let number = names::number(&it.species, it.form)
            .map(|n| parts::headline(format!("No. {n}"), 23.).text_color(color));
        let bar = it
            .progress()
            .map(|part| div().pt(px(8.)).max_w(px(380.)).child(parts::bar("xp", part, look::VIOLET)));
        let kind = self.game.read(cx).catalog.kind(&it.species.to_string());
        let is_rare = kind.is_some_and(|kind| kind.rarity == Rarity::Rare);
        let traits = it.traits.iter().filter_map(|id| Trait::get(id)).map(|t| t.name.clone());
        let chips: Vec<_> = is_rare
            .then(|| "Rare".to_string())
            .into_iter()
            .chain(it.has_rare_colors.then(|| "Rare colors".into()))
            .chain(traits)
            .map(|text| chip(text, cx))
            .collect();
        let holo = it.is_holo().then(|| parts::golden_chip("Holo", false));
        let has_chips = holo.is_some() || !chips.is_empty();
        v_flex()
            .children(number)
            .child(title)
            .when(has_chips, |d| {
                d.child(h_flex().flex_wrap().pt(px(6.)).gap(px(6.)).children(holo).children(chips))
            })
            .child(
                h_flex()
                    .pt(px(14.))
                    .max_w(px(380.))
                    .items_baseline()
                    .justify_between()
                    .child(level)
                    .children(next),
            )
            .children(bar)
    }

    fn actions(&mut self, it: &Creature, cx: &mut Context<Self>) -> Div {
        let id = it.id;
        let is_here = self.game.read(cx).world.companions().contains(&id);
        let place = whereabouts(cx);
        let put = match is_here {
            // It's the one that you chose, but you don't see it now.
            true if place != Whereabouts::Out => h_flex()
                .h(px(34.))
                .gap(px(4.))
                .pr(px(8.))
                .text_color(rgb(look::BAD))
                .child(text_of("Not on your desktop", 13.).font_weight(FontWeight::MEDIUM))
                .child(not_out(place))
                .into_any_element(),
            true => h_flex()
                .h(px(34.))
                .gap(px(8.))
                .pr(px(12.))
                .text_color(rgb(look::VIOLET))
                .child(Sign::Check.icon())
                .child(text_of("On your desktop", 13.).font_weight(FontWeight::MEDIUM))
                .into_any_element(),
            false => button("put", "Show on desktop")
                .primary()
                .h(px(34.))
                .on_click(cx.listener(move |this, _, _, cx| this.put_on_desktop(id, cx)))
                .into_any_element(),
        };
        let (kind, form, is_holo) = (it.species.to_string(), names::form(it.look()), it.is_holo());
        let hear = sound::has_cry(&kind).then(|| {
            parts::icon_button(Sign::Sound, "hear", sound::hear_it(cx))
                .on_click(move |_, _, cx| sound::play(&kind, form, is_holo, cx))
        });
        let copy = Self::has_picture(it).then(|| {
            button_with(Sign::Copy, "copy", "Copy")
                .outline()
                .h(px(34.))
                .on_click(cx.listener(move |this, _, window, cx| this.choose_copy(id, window, cx)))
        });
        let evolve = self.ready_button(&News::ReadyToGrow { creature: id }, cx);
        h_flex().flex_wrap().gap(px(8.)).children(evolve).child(put).children(hear).children(copy)
    }

    /// What you can copy, with a picture of each.
    fn choose_copy(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        self.creature.copied = None;
        let home = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let content = home.update(cx, |home, cx| home.copies(id, cx));
            dialog.title("Copy").w(px(640.)).bg(cx.theme().popover).child(content)
        });
    }

    fn copies(&mut self, id: Id, cx: &mut Context<Self>) -> Div {
        let Some(it) = self.game.read(cx).world.creature(id).cloned() else { return div() };
        let (name, line) = (names::of(&it, &self.game.read(cx).catalog), about_line(&it));
        let small = |text: String, size: f32| text_of(text, size).text_center().w_full().truncate();
        let tiles = [What::Card, What::Picture, What::Text].map(|what| {
            let face = match what {
                What::Card => v_flex()
                    .items_center()
                    .children(
                        self.figure(Subject::of(&it), 96., cx)
                            .map(|f| div().relative().w(px(96.)).h(px(96.)).child(f)),
                    )
                    .child(small(name.clone(), 15.).font_family(fonts::HEADING))
                    .child(small(line.clone(), 10.).text_color(cx.theme().muted_foreground)),
                What::Picture => {
                    div().relative().w(px(124.)).h(px(124.)).children(self.figure(Subject::of(&it), 124., cx))
                }
                What::Text => v_flex()
                    .px(px(12.))
                    .child(small(name.clone(), 14.).font_weight(FontWeight::SEMIBOLD))
                    .child(small(line.clone(), 12.)),
            };
            let is_copied = self.creature.copied == Some(what);
            let (title, about) = what.words();
            let back = match what {
                What::Card => cx.theme().muted,
                _ => cx.theme().secondary,
            };
            let place =
                h_flex().h(px(150.)).w_full().justify_center().overflow_hidden().rounded(px(8.)).bg(back);
            let title = match is_copied {
                true => h_flex()
                    .gap(px(6.))
                    .text_color(rgb(look::GOOD))
                    .child(Sign::Check.icon())
                    .child(text_of("Copied", 14.).font_weight(FontWeight::SEMIBOLD)),
                false => text_of(title, 14.).font_weight(FontWeight::SEMIBOLD),
            };
            let tile = v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(3.))
                .p(px(10.))
                .rounded(px(10.))
                .border_1()
                .border_color(if is_copied { rgb(look::GOOD).into() } else { cx.theme().border })
                .child(place.child(face))
                .child(title.pt(px(8.)))
                .child(note(about, cx));
            let it = it.clone();
            parts::opens(tile, SharedString::from(format!("copy-{what:?}")), what.words().0, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.copy(what, &it, cx)))
        });
        h_flex().items_stretch().gap(px(12.)).pb(px(6.)).children(tiles)
    }

    fn copy(&mut self, what: What, it: &Creature, cx: &mut Context<Self>) {
        let (subject, name) = (Subject::of(it), names::of(it, &self.game.read(cx).catalog));
        let line = about_line(it);
        let made = cx.background_spawn(async move {
            let picture = |png| ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, png));
            anyhow::Ok(match what {
                What::Card => picture(share::card(&subject, &name, &line)?),
                What::Picture => picture(share::alone(&subject)?),
                What::Text => ClipboardItem::new_string(format!("{name}\n{line}")),
            })
        });
        cx.spawn(async move |this, cx| {
            let made = made.await;
            this.update(cx, |this, cx| {
                match made {
                    Ok(item) => {
                        cx.write_to_clipboard(item);
                        (this.creature.copied, this.problem) = (Some(what), None);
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
                this.creature.copied = None;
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
            How::Chosen => Some("Starter".to_string()),
            How::Bred { .. } => Some("From breeding".into()),
            _ => it.origin.note.as_ref().map(|n| format!("While {n}")),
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
                div().child(text_of(format!("Hybrid of {a} and {b}"), 13.))
            }
        };
        let how_many = (same.len() > 1).then(|| note(format!("You have {} of these", same.len()), cx));
        let others: Vec<_> = match same.len() {
            0 | 1 => vec![],
            _ => same.iter().take(MOST).map(|other| self.other(other, other.id == it.id, cx)).collect(),
        };
        fact("Category", cx)
            .child(v_flex().flex_1().min_w_0().items_start().child(first).children(how_many))
            .when(!others.is_empty(), |row| row.child(h_flex().gap(px(8.)).children(others)))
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
        let from = match parents.is_empty() {
            false => {
                let who = parents.iter().map(|p| self.relative(p, cx)).collect();
                line("Parents", who, cx)
            }
            // Nothing to say is better than saying that there's nothing.
            _ => div(),
        };
        let children = (!children.is_empty()).then(|| {
            let who = children.iter().map(|c| self.relative(c, cx)).collect::<Vec<_>>();
            line("Offspring", who, cx)
        });
        let can = !fitting.is_empty();
        let fitting = can.then(|| {
            let who = fitting.iter().map(|c| self.relative(c, cx)).collect();
            line("Can breed with", who, cx)
        });
        let id = it.id;
        let go = can.then(|| {
            button("breeding", "Breed")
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
    fn story(&self, it: &Creature, cx: &mut Context<Self>) -> Div {
        let grew = |form| it.grew.iter().find(|g| g.form == form).map(|g| g.day);
        let hatched = it.hatched.map(|at| at.day);
        let mut points = match it.origin.how {
            How::Chosen => vec![("Chosen", hatched)],
            How::Bred { .. } => vec![("Egg", Some(it.origin.at.day)), ("Hatched", hatched)],
            _ => vec![("Found", Some(it.origin.at.day)), ("Hatched", hatched)],
        };
        points.push(("Evolved", grew(Reached::Grown)));
        points.push(("Final form", grew(Reached::Last)));
        if let Some(day) = it.dream_came_true {
            points.push(("Dream", Some(day)));
        }
        // What's still to come is at the end.
        points.sort_by_key(|(_, day)| day.unwrap_or(i64::MAX));
        let gap = ((self.wide - 90.) / (points.len() - 1) as f32).floor().min(220.);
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
            .child(over("History", cx))
            .child(div().pt(px(12.)).child(line))
            .child(h_flex().pt(px(6.)).items_start().children(labels))
    }
}

/// Points on a line, `gap` apart. Those that are reached are filled. The one at `now` is larger.
fn line_of_points(reached: &[bool], now: Option<usize>, gap: f32, back: gpui::Hsla) -> Div {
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

/// "No. 0572 · Level 15"
fn about_line(it: &Creature) -> String {
    let number = names::number(&it.species, it.form).map(|n| format!("No. {n} \u{b7} ")).unwrap_or_default();
    format!("{number}Level {}", it.level())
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
        it.has_rare_colors.then(|| ("Rare colors".to_string(), "Alternate color palette".to_string()));
    let traits = it.traits.iter().filter_map(|id| Trait::get(id));
    let traits = traits.map(|t| (t.name.clone(), sentence(&t.see)));
    let all: Vec<_> = colors.into_iter().chain(traits).collect();
    if all.is_empty() {
        return None;
    }
    let all = all
        .into_iter()
        .map(|(name, text)| v_flex().items_start().gap(px(4.)).child(chip(name, cx)).child(note(text, cx)));
    Some(fact("Traits", cx).child(v_flex().flex_1().min_w_0().gap(px(8.)).children(all)))
}

fn dream(it: &Creature, cx: &Context<Home>) -> Option<Div> {
    let dream = it.dream()?;
    let text = match it.dream_came_true {
        Some(day) => format!("Completed on {}. It\u{2019}s now holo.", days::long(day)),
        None => "Turns holo when completed".into(),
    };
    let dream = text_of(dream.of.clone(), 13.);
    Some(fact("Dream", cx).child(v_flex().flex_1().min_w_0().child(dream).child(note(text, cx))))
}

/// With a capital letter, and without a dot at the end.
fn sentence(text: &str) -> String {
    let text = text.trim_end_matches('.');
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}
