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

use serde::{Deserialize, Serialize};

use super::{
    Home, Page,
    parts::{self, Sign, button, card, text_of},
};
use crate::{kept, look, names, pictures::Subject, show_companion, sound};

/// What comes after you've chosen. You can do the first two later, too.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Agent,
    Ai,
    /// When it starts and hides, and the statistics where something could be sent, see [`crate::counts`].
    Counting,
    Done,
}

const STEPS: [&str; 4] = ["Choose your starter", "Connect harnesses", "AI model", "Preferences"];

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
                let choose = button(
                    SharedString::from(format!("choose-{}", kind.id)),
                    format!("Choose {}", kind.baby_name),
                )
                .map(|b| if is_hovered { b.primary() } else { b.secondary() })
                .h(px(38.))
                .flex_1()
                .on_click(cx.listener(move |this, _, window, cx| {
                    let id = id.clone();
                    this.play(cx, |world, catalog, now| world.choose_starter(catalog, &id, now));
                    // Until the last step, its menu is a short one, and the window opens here again.
                    kept::change(cx, |kept| kept.setup = Some(Step::Agent));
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
                    .child(parts::headline(kind.baby_name.clone(), 21.).line_height(px(28.)).pt(px(6.)))
                    .child(h_flex().w_full().pt(px(22.)).gap(px(8.)).child(choose).children(hear))
            })
            .collect();
        let page = v_flex()
            .w_full()
            .items_center()
            .px(px(32.))
            .pt(px(30.))
            .pb(px(32.))
            .child(steps(0, cx))
            .child(big_title("Choose your starter Clankemon").pt(px(26.)))
            .child(h_flex().pt(px(28.)).gap(px(gap)).children(cards));
        div().size_full().overflow_y_scrollbar().child(page).into_any_element()
    }

    /// The same as in the settings, one after the other.
    pub(super) fn welcome(&mut self, step: Step, cx: &mut Context<Self>) -> Div {
        let game = self.game.read(cx);
        let first = game.world.companions().first().and_then(|id| game.world.creature(*id)).cloned();
        let Some(it) = first else { return div() };
        let name = names::of(&it, &game.catalog);
        let problem = self.problem.clone().map(|text| Alert::error("problem", text));
        // Only this one can also be opened from *Home*, and then there's nothing before or after it.
        let is_alone = step == Step::Counting && !self.before.is_empty();
        let (number, title) = match step {
            Step::Agent => (1, "Connect your harnesses"),
            Step::Ai => (2, "Choose AI Model"),
            Step::Counting if is_alone => (3, "Share anonymous statistics"),
            Step::Counting => (3, "Preferences"),
            Step::Done => (STEPS.len(), "Setup complete"),
        };
        let line = match step {
            Step::Agent => {
                Some("Clankemon uses your agent activity to find new eggs and evolve your active Clankemon.")
            }
            Step::Ai => Some("Recommended but optional"),
            Step::Counting if is_alone => Some("Optional"),
            _ => None,
        };
        let ai = game.ai();
        let (is_done, before, next) = match step {
            Step::Agent => (self.has_agent() == Some(true), None, Some(Step::Ai)),
            Step::Ai => {
                let is_done = ai.service().is_some() || ai.uses == Uses::Nothing;
                (is_done, Some(Step::Agent), Some(Step::Counting))
            }
            Step::Counting => (true, Some(Step::Ai), Some(Step::Done)),
            Step::Done => (true, None, None),
        };
        let content = match step {
            Step::Agent => self.agents(true, cx),
            Step::Ai => self.ai(true, cx),
            Step::Counting => self.preferences(!is_alone, cx),
            Step::Done => {
                let line = |text: String| text_of(text, 14.).line_height(px(26.));
                let picture = self.yours(&it, 240., cx);
                v_flex()
                    .items_center()
                    .child(picture)
                    .child(line(format!("Right-click {name} for the menu.")).pt(px(12.)))
                    .child(line(format!("Double-click {name} to open this window.")))
            }
        };
        let label = match (next.filter(|_| !is_alone), is_done) {
            (None, _) => "Done",
            (_, true) => "Next",
            (_, false) => "Skip",
        };
        let forward = button("next", label)
            .map(|b| if is_done { b.primary() } else { b.outline() })
            .on_click(cx.listener(move |this, _, window, cx| {
                if step == Step::Counting && !this.choose_preferences(!is_alone, cx) {
                    return;
                }
                match is_alone {
                    true => this.back(window, cx),
                    false => this.go(next.map_or(Page::Home, Page::Welcome), window, cx),
                }
            }));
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
            .child(big_title(title).pt(px(26.)).text_center())
            .children(line.map(|line| {
                text_of(line, 14.).pt(px(8.)).text_center().text_color(cx.theme().muted_foreground)
            }))
            .child(div().h(px(28.)))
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
            .child(forward);
        v_flex().flex_1().h_full().child(div().flex_1().min_h_0().child(page)).child(buttons)
    }
}

fn big_title(text: impl Into<SharedString>) -> Div {
    parts::headline(text, 32.).line_height(px(40.))
}

/// The steps at the top.
fn steps(current: usize, cx: &Context<Home>) -> Div {
    let names = STEPS.iter().enumerate().map(|(i, name)| {
        let text = text_of(format!("{}  {name}", i + 1), 13.);
        match i == current {
            true => text.font_weight(FontWeight::SEMIBOLD),
            false => text.text_color(rgb(look::DIM)),
        }
    });
    h_flex().gap(px(48.)).text_color(cx.theme().foreground).children(names)
}
