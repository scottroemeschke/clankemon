//! *Home*: who's on your desktop, your egg, and what's new.

use clankemon_core::{
    Creature, Egg, Form as Reached, Happened, How, Id, Moment, News, Rarity, Shell, TURNS_A_DAY,
};
use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};
use gpui_kit::component::{ActiveTheme as _, button::ButtonVariants as _, h_flex, popover::Popover, v_flex};

use super::{
    Home, Page,
    parts::{self, Sign, button, note, over, strong, text_of},
};
use crate::{
    companion::{Whereabouts, come_back, whereabouts},
    days,
    game::{Game, now},
    lively::Lively,
    look, names,
    pictures::Subject,
    ready, sound,
};

/// Under this, two things don't fit next to each other.
const NARROW: f32 = 760.;
/// Why it floats. Nothing about who's inside, and nothing about how they look.
const SPECIAL: &str = "Special egg: contains a Clankemon from a different category.";

impl Home {
    pub(super) fn overview(&mut self, cx: &mut Context<Self>) -> Div {
        let strip = self.trouble(cx).map(|trouble| {
            let (text, action) = (trouble.text(), button("fix", trouble.action()));
            let action = action
                .secondary()
                .h(px(30.))
                .on_click(cx.listener(move |this, _, window, cx| this.fix(&trouble, window, cx)));
            div().pb(px(24.)).child(parts::strip(text, action, cx))
        });
        let new = self.game.read(cx).world.new_moment(now()).cloned();
        let new = new.and_then(|moment| self.golden_card(&moment, cx));
        // The large place is for the one that you see on your desktop.
        let world = &self.game.read(cx).world;
        let egg = match (whereabouts(cx), world.companions()) {
            (Whereabouts::Egg, [it]) => world.eggs().first().cloned().zip(world.creature(*it).cloned()),
            _ => None,
        };
        let (here, below) = match egg {
            Some((egg, it)) => (self.egg_on_your_desktop(&egg, cx), self.behind_the_egg(&it, cx)),
            None => (self.on_your_desktop(cx), self.egg_card(cx)),
        };
        v_flex()
            .children(strip)
            .children(self.update_line(cx))
            .children(self.counting_line(cx))
            .children(new.map(|card| div().pb(px(18.)).child(card)))
            .child(here)
            .child(below.mt(px(8.)))
            .child(self.lately(cx).mt(px(24.)))
    }

    /// The button for this moment, if it's ready. Then it happens on your desktop.
    pub(super) fn ready_button(&mut self, moment: &News, cx: &mut Context<Self>) -> Option<Entity<Lively>> {
        let all = ready::all(self.game.read(cx));
        self.lively.retain(|it| all.iter().any(|ready| ready.moment == *it.read(cx).moment()));
        if let Some(it) = self.lively.iter().find(|it| it.read(cx).moment() == moment) {
            return Some(it.clone());
        }
        let ready = all.into_iter().find(|it| it.moment == *moment)?;
        let game = self.game.clone();
        let it = cx.new(|cx| Lively::new(game, ready, cx));
        self.lively.push(it.clone());
        Some(it)
    }

    fn on_your_desktop(&mut self, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let world = &game.world;
        let here: Vec<Creature> =
            world.companions().iter().filter_map(|id| world.creature(*id)).cloned().collect();
        let closeness = world.together().map(|pair| {
            let step = Game::closeness(pair);
            (step, game.ranks(pair)[step].as_str())
        });
        let name = here.iter().map(|it| names::of(it, &game.catalog)).collect::<Vec<_>>().join(" and ");
        let pair = here.len() > 1;
        let wide = if pair { 170. } else { 210. };
        let pictures: Vec<_> = here
            .iter()
            .map(|it| {
                let page = if pair { Page::Breeding } else { Page::Creature(it.id) };
                let picture = self.yours(it, wide, cx);
                let id = SharedString::from(format!("here-{}", it.id));
                parts::clickable(div(), id, name.clone(), cx)
                    .rounded(px(12.))
                    .child(picture)
                    .on_click(cx.listener(move |this, _, window, cx| this.visit(page, window, cx)))
            })
            .collect();
        let title = parts::headline(name, 31.).line_height(px(38.)).pb(px(6.));
        let change = button("change", "Change")
            .ghost()
            .on_click(cx.listener(|this, _, window, cx| this.choose_for_desktop(window, cx)));
        let about = match (&here[..], closeness) {
            ([it], _) => {
                let id = it.id;
                let evolve = self.ready_button(&News::ReadyToGrow { creature: id }, cx);
                let page = button("its-page", "View profile").outline().on_click(
                    cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)),
                );
                let bar = it.progress().map(|part| {
                    div().pt(px(8.)).w(px(300.)).max_w_full().child(parts::bar("xp", part, look::VIOLET))
                });
                v_flex()
                    .child(title)
                    .child(text_of(format!("Level {}", it.level()), 14.).font_weight(FontWeight::SEMIBOLD))
                    .children(bar)
                    .children(next_form(it).map(|text| note(text, cx).pt(px(10.)).text_size(px(13.))))
                    .child(h_flex().pt(px(16.)).gap(px(8.)).children(evolve).child(page).child(change))
            }
            (_, closeness) => {
                // Both can be ready at once. What the button of each does is clear from the line above it.
                let ready: Vec<_> = ready::all(self.game.read(cx))
                    .into_iter()
                    .filter(|it| !matches!(it.moment, News::ReadyToHatch { .. }))
                    .filter_map(|it| {
                        let about = format!("{}: {}", it.title, it.who);
                        let button = self.ready_button(&it.moment, cx)?;
                        let line = h_flex().flex_wrap().pt(px(10.)).gap(px(10.)).child(button);
                        Some(line.child(note(about, cx).text_size(px(13.))))
                    })
                    .collect();
                let page = button("breeding", "Breeding")
                    .outline()
                    .on_click(cx.listener(|this, _, window, cx| this.visit(Page::Breeding, window, cx)));
                v_flex()
                    .child(title)
                    .children(closeness.map(|(step, rank)| {
                        let heart = parts::heart(step).size(px(22.)).text_color(rgb(look::LOVE));
                        h_flex()
                            .gap(px(7.))
                            .child(heart)
                            .child(note(rank, cx).text_size(px(13.5)))
                            .child(parts::rank_of(step))
                    }))
                    .children(ready)
                    .child(h_flex().pt(px(16.)).gap(px(8.)).child(page).child(change))
            }
        };
        let place = whereabouts(cx);
        let is_out = place == Whereabouts::Out;
        let info = (!is_out).then(|| div().absolute().right(px(-2.)).bottom(px(2.)).child(not_out(place)));
        let last = pictures.len().saturating_sub(1);
        let mut info = info;
        let pictures: Vec<_> = pictures
            .into_iter()
            .enumerate()
            .map(|(i, picture)| {
                let circle = parts::round(wide)
                    .absolute()
                    .top_0()
                    .left_0()
                    .bg(gpui::Hsla::from(rgb(if is_out { look::GOOD } else { look::BAD })).opacity(0.13));
                let info = if i == last { info.take() } else { None };
                div().relative().flex_none().child(circle).child(picture).children(info)
            })
            .collect();
        h_flex()
            .min_h(px(212.))
            .pt(px(4.))
            .gap(px(if pair { 20. } else { 34. }))
            .child(h_flex().flex_none().gap(px(8.)).children(pictures))
            .child(about.flex_1().min_w_0())
    }

    /// The egg takes the place of your clankemon while it matures.
    fn egg_on_your_desktop(&mut self, egg: &Egg, cx: &mut Context<Self>) -> Div {
        let picture = self.egg(egg, 176., false, cx);
        let circle = parts::round(210.).bg(gpui::Hsla::from(rgb(look::GOOD)).opacity(0.13)).child(picture);
        let title = parts::headline("Your egg", 31.).line_height(px(38.));
        h_flex()
            .min_h(px(212.))
            .pt(px(4.))
            .gap(px(34.))
            .child(circle)
            .child(v_flex().flex_1().min_w_0().max_w(px(404.)).child(title).child(self.about_egg(egg, cx)))
    }

    /// Your clankemon, while the egg has its place. Next to it are the eggs that wait.
    fn behind_the_egg(&mut self, it: &Creature, cx: &mut Context<Self>) -> Div {
        let id = it.id;
        let name = names::of(it, &self.game.read(cx).catalog);
        let bar = it.progress().map(|part| {
            div().pt(px(8.)).w(px(240.)).max_w_full().child(parts::bar("xp", part, look::VIOLET))
        });
        let evolve = self.ready_button(&News::ReadyToGrow { creature: id }, cx);
        let show = button("come-back", "Show on desktop").outline().on_click(|_, _, cx| come_back(cx));
        let page = button("its-page", "View profile")
            .ghost()
            .on_click(cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)));
        let change = button("change", "Change")
            .ghost()
            .on_click(cx.listener(|this, _, window, cx| this.choose_for_desktop(window, cx)));
        let text = v_flex()
            .flex_1()
            .min_w_0()
            .py(px(24.))
            .pr(px(24.))
            .child(parts::headline(name.clone(), 17.).line_height(px(24.)))
            .child(text_of(format!("Level {}", it.level()), 13.).font_weight(FontWeight::SEMIBOLD))
            .children(bar)
            .child(
                h_flex()
                    .pt(px(14.))
                    .flex_wrap()
                    .gap(px(8.))
                    .children(evolve)
                    .child(show)
                    .child(page)
                    .child(change),
            );
        let picture = self.yours(it, 124., cx);
        let picture = parts::clickable(div(), format!("here-{id}"), name, cx)
            .flex_none()
            .rounded(px(12.))
            .child(picture)
            .on_click(cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)));
        let main = h_flex().flex_1().min_w_0().pl(px(16.)).gap(px(20.)).child(picture).child(text);
        let waiting: Vec<_> = self.game.read(cx).world.eggs().iter().skip(1).cloned().collect();
        self.egg_place(cx).child(main).children(self.queue(&waiting, cx))
    }

    fn egg_place(&self, cx: &Context<Self>) -> Div {
        parts::card(cx).min_h(px(176.)).flex().when(self.wide < NARROW, |d| d.flex_col())
    }

    fn egg_card(&mut self, cx: &mut Context<Self>) -> Div {
        let eggs = self.game.read(cx).world.eggs().to_vec();
        let card = self.egg_place(cx);
        let Some((egg, waiting)) = eggs.split_first() else {
            let place = div()
                .flex_none()
                .w(px(72.))
                .h(px(92.))
                .rounded(px(46.))
                .border_1()
                .border_dashed()
                .border_color(cx.theme().input);
            let text = v_flex().gap(px(6.)).child(parts::headline("No egg yet.", 17.)).child(
                note("Keep working and I\u{2019}m sure you\u{2019}ll find one soon!", cx).text_size(px(13.)),
            );
            return card.items_center().pl(px(42.)).gap(px(42.)).child(place).child(text);
        };
        let is_ready = egg.is_ready();
        let title = if is_ready { "Ready to hatch" } else { "Your egg" };
        let text = v_flex()
            .flex_1()
            .min_w_0()
            .max_w(px(404.))
            .py(px(24.))
            .pr(px(24.))
            .child(parts::headline(title, 17.).line_height(px(24.)))
            .child(self.about_egg(egg, cx));
        let picture = self.egg(egg, 156., false, cx);
        let light = self.pictures.light.clone();
        let picture = div()
            .relative()
            .flex_none()
            .w(px(156.))
            .h(px(176.))
            .overflow_hidden()
            .child(crate::live::lit(light, 150., 0.2).absolute().top(px(10.)).left(px(6.)))
            .child(picture.absolute().top(px(8.)).left(px(24.)));
        let main = h_flex().flex_1().min_w_0().items_start().child(picture).child(text);
        let queue = self.queue(waiting, cx);
        card.when(is_ready, |d| d.border_1().border_color(rgb(look::GOLD))).child(main).children(queue)
    }

    /// What you found it with, how far it is, and its hints.
    fn about_egg(&mut self, egg: &Egg, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let is_full = game.world.today().turns > TURNS_A_DAY;
        let wait = game.world.eggs().len().saturating_sub(1);
        let found = found_with(egg, game);
        let hints: Vec<_> = (1..=egg.hints()).map(|i| game.catalog.hint(&egg.inside.species, i)).collect();
        let (id, is_ready) = (egg.id(), egg.is_ready());
        let text = v_flex()
            .children(found.map(|text| note(text, cx).text_size(px(13.)).pt(px(3.))))
            .children(egg.is_special().then(|| text_of(SPECIAL, 13.).pt(px(3.))));
        let quiet = |text: &'static str| note(text, cx).text_size(px(13.));
        match is_ready {
            true => text
                .child(text_of("Your egg will hatch on your desktop.", 13.).pt(px(12.)))
                .child(h_flex().pt(px(12.)).children(self.ready_button(&News::ReadyToHatch { egg: id }, cx))),
            false => text
                .child(div().py(px(12.)).child(parts::bar("egg", egg.progress(), look::VIOLET)))
                .when(!hints.is_empty(), |d| {
                    let hints = hints.into_iter().map(|h| note(h, cx).line_height(px(20.)));
                    d.child(v_flex().pb(px(6.)).child(over("Hints", cx).pb(px(3.))).children(hints))
                })
                .map(|d| match (is_full, wait) {
                    (true, _) => d.child(quiet("Daily limit reached. Progress continues tomorrow.")),
                    (_, 3..) => d.child(quiet("Egg queue is full. Hatch this egg to find more.")),
                    _ => d,
                }),
        }
    }

    /// The eggs that mature after this one.
    fn queue(&mut self, waiting: &[Egg], cx: &mut Context<Self>) -> Option<Div> {
        let is_narrow = self.wide < NARROW;
        let divider = cx.theme().border;
        let waiting: Vec<_> =
            waiting.iter().take(3).enumerate().map(|(i, egg)| self.waiting(i, egg, cx)).collect();
        (!waiting.is_empty()).then(|| {
            v_flex()
                .flex_none()
                .my(px(20.))
                .pl(px(24.))
                .gap(px(4.))
                .map(|d| match is_narrow {
                    true => d.mt_0(),
                    false => d.w(px(276.)).border_l_1().border_color(divider),
                })
                .child(over("Egg queue", cx).pb(px(6.)))
                .children(waiting)
        })
    }

    fn waiting(&mut self, i: usize, egg: &Egg, cx: &mut Context<Self>) -> Div {
        let id = egg.id();
        let from = match self.found_in(egg, cx) {
            Some(category) => category,
            None if egg.is_bred() => "From breeding".into(),
            None => "Egg".into(),
        };
        let next = match i {
            0 => note("Next", cx).text_size(px(12.)).into_any_element(),
            _ => parts::link(("next", i), "Hatch next", cx)
                .text_size(px(12.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.play(cx, |world, _, _| world.choose_next_egg(id));
                }))
                .into_any_element(),
        };
        let picture = self.egg(egg, 48., true, cx);
        h_flex()
            .h(px(52.))
            .gap(px(10.))
            .child(picture)
            .child(v_flex().flex_1().min_w_0().items_start().child(text_of(from, 13.).truncate()).child(next))
    }

    fn found_in(&self, egg: &Egg, cx: &Context<Self>) -> Option<String> {
        let catalog = &self.game.read(cx).catalog;
        egg.inside.origin.category.as_ref().and_then(|id| catalog.category(id)).map(|c| c.name.clone())
    }

    /// The last four things that happened.
    fn lately(&mut self, cx: &mut Context<Self>) -> Div {
        let today = now().day;
        let moments: Vec<Moment> = self.game.read(cx).world.lately().take(4).cloned().collect();
        let gap = 12.;
        let columns = if self.wide < NARROW { 2. } else { 4. };
        let wide = ((self.wide - (columns - 1.) * gap) / columns).floor();
        let cards: Vec<_> = moments
            .iter()
            .enumerate()
            .filter_map(|(i, moment)| {
                let game = self.game.read(cx);
                let it = game.world.creature(moment.who).cloned();
                let is_egg = matches!(moment.what, Happened::Found | Happened::Laid);
                let shell = it.as_ref().map(|it| (it.shell.clone(), false)).or_else(|| {
                    let egg = game.world.eggs().iter().find(|e| e.id() == moment.who)?;
                    Some((egg.inside.shell.clone(), egg.is_special()))
                })?;
                let name = match &it {
                    Some(it) if !is_egg => name_then(it, &moment.what, game),
                    _ => "Egg".into(),
                };
                let when = match moment.at.day == today {
                    true => format!("Today, {}", days::time(moment.at.minute)),
                    false => days::lately(moment.at.day, today),
                };
                let is_new = i == 0 && moment.at.day == today && moment.what.is_big();
                let picture = self.moment_picture(moment, it.as_ref(), &shell, cx);
                let what = text_of(what_happened(&moment.what), 12.);
                let what = match is_new {
                    true => what.text_color(rgb(look::GOLD)).font_weight(FontWeight::SEMIBOLD),
                    false => what.text_color(cx.theme().muted_foreground),
                };
                let card =
                    parts::card(cx).w(px(wide)).h(px(88.)).flex().items_center().px(px(8.)).gap(px(8.));
                let card = card.child(picture).child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(what)
                        .child(strong(name.clone()).text_size(px(13.5)).truncate())
                        .child(note(when, cx).text_size(px(12.))),
                );
                let id = SharedString::from(format!("lately-{i}"));
                Some(match it {
                    None => card.into_any_element(),
                    Some(it) => {
                        let page = Page::Creature(it.id);
                        parts::opens(card, id, name, cx)
                            .on_click(cx.listener(move |this, _, window, cx| this.visit(page, window, cx)))
                            .into_any_element()
                    }
                })
            })
            .collect();
        v_flex()
            .when(cards.is_empty(), |d| d.hidden())
            .gap(px(12.))
            .child(over("Recent activity", cx))
            .child(h_flex().flex_wrap().items_start().gap(px(gap)).children(cards))
    }

    fn moment_picture(
        &mut self,
        moment: &Moment,
        it: Option<&Creature>,
        (shell, is_special): &(Shell, bool),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match (&moment.what, it) {
            (Happened::Found | Happened::Laid, _) | (_, None) => {
                let egg = self.shell((moment.who, 0, *is_special), shell, 0.0, 56., false, cx);
                h_flex().flex_none().w(px(72.)).justify_center().child(egg).into_any_element()
            }
            (what, Some(it)) => {
                if !Self::has_picture(it) {
                    return super::no_picture(72., cx).into_any_element();
                }
                let (kind, form) = (it.species.to_string(), names::form(form_then(it, what)));
                let subject = Subject::Clankemon { kind, form, look: names::look(it) };
                self.portrait(subject, 72., cx).into_any_element()
            }
        }
    }

    /// A good moment that you haven't looked at yet.
    fn golden_card(&mut self, moment: &Moment, cx: &mut Context<Self>) -> Option<AnyElement> {
        let game = self.game.read(cx);
        let it = game.world.creature(moment.who)?.clone();
        let catalog = &game.catalog;
        let kind = catalog.kind(&it.species.to_string());
        let same = game.world.creatures().iter().filter(|c| c.species == it.species).count();
        let mut lines = Vec::new();
        let (chip, line) = match &moment.what {
            Happened::Grew(Reached::Last) => ("FINAL FORM", "It reached its final form.".to_string()),
            Happened::Grew(_) => ("EVOLVED", "Next Evolution: Level 25".to_string()),
            Happened::DreamCameTrue => {
                let dream = it.dream().map_or("Dream", |d| d.of.as_str());
                ("DREAM COMPLETE", format!("\u{201c}{dream}\u{201d} completed. It\u{2019}s now holo."))
            }
            _ => {
                let line = match (it.origin.how, kind) {
                    (How::Bred { parents }, _) => {
                        let name = |id: Id| game.world.creature(id).map(|c| names::of(c, catalog));
                        match parents.map(name) {
                            [Some(a), Some(b)] => format!("Parents: {a} and {b}."),
                            _ => "From breeding.".into(),
                        }
                    }
                    (_, Some(kind)) => {
                        let rare = if kind.rarity == Rarity::Rare { "Rare. " } else { "" };
                        match same {
                            0 | 1 => {
                                let form = names::form(form_then(&it, &moment.what));
                                let name = names::of_kind(&kind.id, form, catalog);
                                format!("{rare}Your first {name}.")
                            }
                            _ => format!("{rare}You now have {}.", same),
                        }
                    }
                    _ => String::new(),
                };
                ("NEW", line)
            }
        };
        if let Happened::Hatched { completes, completes_all } = &moment.what {
            if let Some(category) = completes.as_ref().and_then(|id| catalog.category(id)) {
                let (have, all) = game.world.progress(catalog, &category.id);
                lines.push(format!("{} complete: {have} of {all}", category.name));
            }
            if *completes_all {
                let all = catalog.kinds.len();
                lines.push(format!("Collection complete: {all} of {all}"));
            }
        }
        let (id, name) = (it.id, names::of(&it, catalog));
        // A number is only news with a new kind or a new form.
        let is_new = match &moment.what {
            Happened::Grew(_) => true,
            Happened::Hatched { .. } => same == 1,
            _ => false,
        };
        let number = is_new.then(|| names::number(&it.species, it.form)).flatten();
        let number = number.map(|n| parts::number(format!("No. {n}"), 14., cx).flex_none());
        let is_here = game.world.companions().contains(&id);
        let hear = hear(&it, cx);
        let picture = self.yours(&it, 196., cx);
        let picture = parts::clickable(div(), "new-picture", name.clone(), cx)
            .flex_none()
            .child(picture)
            .on_click(cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)));
        let gold = |line: String| {
            h_flex()
                .pt(px(6.))
                .gap(px(8.))
                .text_color(rgb(look::GOLD))
                .child(Sign::Check.icon())
                .child(text_of(line, 13.5).font_weight(FontWeight::MEDIUM))
        };
        let put = (!is_here).then(|| {
            button("put", "Show on desktop").primary().on_click(cx.listener(move |this, _, _, cx| {
                this.put_on_desktop(id, cx);
                this.play(cx, |world, _, now| {
                    world.close_moment(now);
                    vec![]
                });
            }))
        });
        let page = button("new-page", "View profile")
            .outline()
            .on_click(cx.listener(move |this, _, window, cx| this.visit(Page::Creature(id), window, cx)));
        let close =
            parts::small_button(Sign::Close, "close-new", "Close").on_click(cx.listener(|this, _, _, cx| {
                this.play(cx, |world, _, now| {
                    world.close_moment(now);
                    vec![]
                });
            }));
        let text = v_flex()
            .flex_1()
            .min_w_0()
            .items_start()
            .child(parts::golden_chip(chip, false))
            .child(
                h_flex()
                    .pt(px(6.))
                    .max_w_full()
                    .items_baseline()
                    .gap(px(12.))
                    .child(parts::headline(name, 31.).line_height(px(38.)))
                    .children(number),
            )
            .child(text_of(line, 13.5).pt(px(4.)))
            .children(lines.into_iter().map(gold))
            .child(h_flex().pt(px(18.)).flex_wrap().gap(px(8.)).children(put).child(page).children(hear));
        Some(
            h_flex()
                .relative()
                .min_h(px(216.))
                .pl(px(24.))
                .pr(px(48.))
                .py(px(10.))
                .gap(px(30.))
                .rounded(px(10.))
                .bg(rgb(look::GOLDEN_CARD))
                .border_1()
                .border_color(rgb(look::GOLD))
                .child(picture)
                .child(text)
                .child(div().absolute().top(px(10.)).right(px(10.)).child(close))
                .into_any_element(),
        )
    }
}

/// Why your clankemon isn't on your desktop, and how to bring it back.
pub(super) fn not_out(place: Whereabouts) -> Popover {
    let (why, action) = match place {
        Whereabouts::Egg => {
            ("Not on your desktop. Your egg is shown there while it matures.", Some("Show Clankemon instead"))
        }
        Whereabouts::Rests => {
            ("Not on your desktop. It\u{2019}s hidden because no agent is running.", Some("Always show"))
        }
        Whereabouts::FullScreen => ("Not on your desktop while another program is in full screen.", None),
        _ => ("Not on your desktop. It\u{2019}s hidden.", Some("Show on desktop")),
    };
    let sign =
        parts::small_button(Sign::Info, "not-out-sign", "Not on your desktop").text_color(rgb(look::BAD));
    Popover::new("not-out").anchor(gpui::Anchor::TopLeft).trigger(sign).p(px(14.)).rounded(px(10.)).content(
        move |_, _, cx| {
            let popover = cx.entity();
            v_flex()
                .w(px(250.))
                .gap(px(12.))
                .items_start()
                .child(text_of(why, 13.).line_height(px(20.)))
                .children(action.map(|action| {
                    button("come-back", action).primary().on_click(move |_, window, cx| {
                        come_back(cx);
                        popover.update(cx, |popover, cx| popover.dismiss(window, cx));
                    })
                }))
        },
    )
}

/// Every button that plays a sound has a small speaker. Most kinds don't have a cry yet, and then there's no button.
fn hear(it: &Creature, cx: &App) -> Option<gpui_kit::component::button::Button> {
    let (kind, form, is_holo) = (it.species.to_string(), names::form(it.look()), it.is_holo());
    sound::has_cry(&kind).then(|| {
        parts::icon_button(Sign::Sound, "hear", sound::hear_it(cx))
            .on_click(move |_, _, cx| sound::play(&kind, form, is_holo, cx))
    })
}

/// "Next Evolution: Level 25", or "Next: Level 39" if it has its last form.
pub(super) fn next_form(it: &Creature) -> Option<String> {
    if it.is_ready_to_grow {
        return Some("Ready to evolve".into());
    }
    Some(match it.form.next() {
        Some(next) => format!("Next Evolution: Level {}", next.level()),
        None => {
            it.progress()?;
            format!("Next: Level {}", it.level() + 1)
        }
    })
}

fn found_with(egg: &Egg, game: &Game) -> Option<String> {
    let catalog = &game.catalog;
    if let How::Bred { parents } = egg.inside.origin.how {
        let [a, b] = parents.map(|id| game.world.creature(id).map(|c| names::of(c, catalog)));
        return Some(format!("From {} and {}", a?, b?));
    }
    let category = egg.inside.origin.category.as_ref().and_then(|id| catalog.category(id))?;
    Some(format!("Found with {}", category.name))
}

fn what_happened(what: &Happened) -> &'static str {
    match what {
        Happened::Chosen => "Starter chosen",
        Happened::Found | Happened::Laid => "Found",
        Happened::Hatched { .. } => "Hatched",
        Happened::Grew(Reached::Last) => "Final evolution",
        Happened::Grew(_) => "Evolved",
        Happened::DreamCameTrue => "Dream",
    }
}

/// How it looked at that moment.
fn form_then(it: &Creature, what: &Happened) -> Reached {
    match what {
        Happened::Grew(form) => *form,
        Happened::Chosen | Happened::Hatched { .. } => Reached::Baby,
        _ => it.form,
    }
}

/// Its own name, or the one of its form at that moment.
fn name_then(it: &Creature, what: &Happened, game: &Game) -> String {
    let mut then = it.clone();
    then.form = form_then(it, what);
    names::of(&then, &game.catalog)
}
