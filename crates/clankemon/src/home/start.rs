//! The first start: you choose one of three, connect your agent, choose an AI model, and turn usage statistics on or off.

use clankemon_art::{Form, looks::Look};
use clankemon_mind::Uses;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    rgb,
};
use gpui_kit::component::{
    ActiveTheme as _, alert::Alert, button::ButtonVariants as _, h_flex, scroll::ScrollableElement as _,
    v_flex,
};

use super::{
    Home, Page,
    counting::QUESTION,
    parts::{self, Sign, button, card, note, text_of},
};
use crate::{counts, look, names, pictures::Subject, show_companion, sound, updates};

/// What comes after you've chosen. You can do the first two later, too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Agent,
    Ai,
    /// Only where something could be sent, see [`crate::counts`].
    Counting,
    Done,
}

const STEPS: [&str; 4] = ["Your first one", "Your agent", "AI model", "Statistics"];

impl Home {
    pub(super) fn start(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let starters: Vec<_> = self.game.read(cx).catalog.starters().cloned().collect();
        let gap = 28.;
        let room = f32::from(window.viewport_size().width) - 64. - 2. * gap;
        let wide = (room / 3.).floor().min(268.);
        let cards: Vec<_> = starters
            .into_iter()
            .map(|kind| {
                let subject =
                    Subject::Clankemon { kind: kind.id.clone(), form: Form::Baby, look: Look::default() };
                let picture = self.alive(subject, wide - 48., cx);
                let (id, hovered) = (kind.id.clone(), kind.id.clone());
                let is_hovered = self.hovered.as_deref() == Some(&kind.id);
                let take = button(SharedString::from(format!("take-{}", kind.id)), "Take it")
                    .accessibility_label(format!("Take {}", kind.baby_name))
                    .map(|b| if is_hovered { b.primary() } else { b.secondary() })
                    .h(px(38.))
                    .flex_1()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let id = id.clone();
                        this.play(cx, |world, catalog, now| world.choose_starter(catalog, &id, now));
                        show_companion(&this.game, cx);
                        _ = sound::play_with(&id, Form::Baby, false, 1.0, cx);
                        this.go(Page::Welcome(Step::Agent), window, cx);
                    }));
                let hear = sound::has_cry(&kind.id).then(|| {
                    let kind = kind.id.clone();
                    parts::small_button(Sign::Sound, format!("hear-{}", kind), sound::hear_it(cx))
                        .outline()
                        .w(px(44.))
                        .h(px(38.))
                        .on_click(move |_, _, cx| sound::play(&kind, Form::Baby, false, cx))
                });
                card(cx)
                    .id(SharedString::from(format!("starter-{}", kind.id)))
                    .w(px(wide))
                    .flex()
                    .flex_col()
                    .items_center()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(if is_hovered {
                        rgb(look::VIOLET).into()
                    } else {
                        gpui::transparent_black()
                    })
                    .pt(px(16.))
                    .px(px(34.))
                    .pb(px(32.))
                    .on_hover(cx.listener(move |this, is_there: &bool, _, cx| {
                        this.hovered = is_there.then(|| hovered.clone());
                        cx.notify();
                    }))
                    .child(picture)
                    .child(
                        text_of(kind.baby_name.clone(), 20.)
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(28.))
                            .pt(px(6.)),
                    )
                    .child(h_flex().w_full().pt(px(22.)).gap(px(8.)).child(take).children(hear))
            })
            .collect();
        let page = v_flex()
            .w_full()
            .items_center()
            .px(px(32.))
            .pt(px(30.))
            .pb(px(32.))
            .child(steps(0, cx))
            .child(big_title("Who comes with you?").pt(px(26.)))
            .child(
                text_of("Choose by looks. The other two can turn up later.", 14.)
                    .pt(px(8.))
                    .text_color(cx.theme().muted_foreground),
            )
            .child(h_flex().pt(px(28.)).gap(px(gap)).children(cards))
            .child(
                note(
                    match counts::is_there(cx) || updates::is_there(cx) {
                        true => "Nothing about your work leaves this computer before you\u{2019}ve said so.",
                        false => "Nothing leaves this computer until you turn on AI in step 3.",
                    },
                    cx,
                )
                .pt(px(32.)),
            );
        div().size_full().overflow_y_scrollbar().child(page).into_any_element()
    }

    /// The same as in the settings, one after the other.
    pub(super) fn welcome(&mut self, step: Step, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let first = game.world.companions().first().and_then(|id| game.world.creature(*id)).cloned();
        let Some(it) = first else { return div() };
        let name = names::of(&it, &game.catalog);
        let problem = self.problem.clone().map(|text| Alert::error("problem", text));
        let (number, title) = match step {
            Step::Agent => (1, "Which agent do you work with?".to_string()),
            Step::Ai => (2, "Which AI model may it ask?".into()),
            Step::Counting => (3, QUESTION.into()),
            Step::Done => (STEPS.len(), format!("{name} is on your desktop now")),
        };
        let ai = game.ai();
        let (is_done, before, next) = match step {
            Step::Agent => (self.has_agent() == Some(true), None, Some(Step::Ai)),
            Step::Ai => {
                let is_done = ai.service().is_some() || ai.uses == Uses::Nothing;
                let next = if Self::has_question(cx) { Step::Counting } else { Step::Done };
                (is_done, Some(Step::Agent), Some(next))
            }
            Step::Counting => (true, Some(Step::Ai), None),
            Step::Done => (true, None, None),
        };
        let content = match step {
            Step::Agent => self.agents(cx),
            Step::Ai => self.ai(cx),
            Step::Counting => self.question(cx),
            Step::Done => {
                let line = |text: &'static str| text_of(text, 14.).line_height(px(26.));
                let picture = self.yours(&it, 240., cx);
                v_flex()
                    .items_center()
                    .child(picture)
                    .child(line("Right click on it: its menu.").pt(px(12.)))
                    .child(line("Double click on it: this window."))
            }
        };
        let label = match (next, is_done) {
            (None, _) => "Let\u{2019}s go",
            (_, true) => "Next",
            (_, false) => "Do it later",
        };
        let forward = button("next", label)
            .map(|b| if is_done { b.primary() } else { b.outline() })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.go(next.map_or(Page::Home, Page::Welcome), window, cx);
            }));
        let forward = match step {
            Step::Counting => self.answers(cx).into(),
            _ => vec![forward.into_any_element()],
        };
        // Only this one can also be opened from *Home*, and then there's nothing before or after it.
        let is_alone = step == Step::Counting && !self.before.is_empty();
        let before = before.filter(|_| !is_alone);
        let back = before.map(|step| {
            button("back", "Back")
                .ghost()
                .on_click(cx.listener(move |this, _, window, cx| this.go(Page::Welcome(step), window, cx)))
        });
        let page = v_flex()
            .w_full()
            .items_center()
            .px(px(32.))
            .pt(px(30.))
            .pb(px(24.))
            .when(!is_alone, |page| page.child(steps(number, cx)))
            .child(big_title(title).pt(px(26.)).pb(px(28.)).text_center())
            .child(v_flex().w_full().max_w(px(780.)).gap(px(16.)).children(problem).child(content));
        let page = div()
            .id(SharedString::from(format!("step-{number}")))
            .size_full()
            .overflow_y_scrollbar()
            .child(page);
        // It's always there, however long the page is.
        let buttons = h_flex()
            .flex_none()
            .h(px(64.))
            .justify_center()
            .gap(px(8.))
            .border_t_1()
            .border_color(cx.theme().border)
            .children(back)
            .children(forward);
        v_flex().flex_1().h_full().child(div().flex_1().min_h_0().child(page)).child(buttons)
    }
}

fn big_title(text: impl Into<SharedString>) -> Div {
    text_of(text, 30.).line_height(px(40.)).font_weight(FontWeight::SEMIBOLD)
}

/// The steps at the top.
fn steps(current: usize, cx: &Context<Home>) -> Div {
    let known = if Home::has_question(cx) { &STEPS[..] } else { &STEPS[..3] };
    let names = known.iter().enumerate().map(|(i, name)| {
        let text = text_of(format!("{}  {name}", i + 1), 13.);
        match i == current {
            true => text.font_weight(FontWeight::SEMIBOLD),
            false => text.text_color(rgb(look::DIM)),
        }
    });
    h_flex().gap(px(48.)).text_color(cx.theme().foreground).children(names)
}
