//! The step for usage statistics, and the switch for it in the settings. What's sent, and why the switch starts off:
//! `docs/program/analytics.md`.

use clankemon_desktop::autostart;
use gpui::{
    Context, Div, ParentElement as _, StatefulInteractiveElement as _, Styled as _,
    prelude::FluentBuilder as _, px,
};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, button::ButtonVariants as _, h_flex, switch::Switch, v_flex,
};

use super::{
    Home, Page, Step,
    parts::{self, button, card, note, strong, text_of},
    settings::ONLY_WITH_AGENTS,
};
use crate::{
    counts, kept,
    menu::{PROGRAM, STARTS, start_with_windows},
    separate::is_separate,
};

const LABEL: &str = "Share anonymous statistics and crash reports";
const SHARED: [&str; 4] = [
    "Operating system and Clankemon version",
    "Coding agents and type of AI model you use",
    "Number of eggs that hatched",
    "Crash details",
];
const NEVER: [&str; 4] = [
    "Prompts, replies or code",
    "File, folder or project names",
    "Your name or email address",
    "An ID that could be linked to you",
];
const SHOW: &str = "Show the exact data";

impl Home {
    /// Whether there's something to ask about statistics. If `DO_NOT_TRACK` is set, you've answered already.
    pub(super) fn has_question(cx: &gpui::App) -> bool {
        counts::is_there(cx) && !counts::is_forbidden(cx)
    }

    /// When it starts and when you see it. Nothing of it counts before you go on.
    pub(super) fn preferences(&self, is_setup: bool, cx: &mut Context<Self>) -> Div {
        let row = |label: &'static str, about: &'static str, switch: Switch, cx: &Context<Self>| {
            let words = v_flex().flex_1().min_w_0().gap(px(2.));
            let words = words.child(strong(label).text_size(px(14.))).child(note(about, cx));
            h_flex().gap(px(14.)).child(words).child(switch)
        };
        let starts = Switch::new("starts").accessibility_label(STARTS).checked(self.starts).on_change(
            cx.listener(|this, on: &bool, _, cx| {
                this.starts = *on;
                cx.notify();
            }),
        );
        let only = Switch::new("only").accessibility_label(ONLY_WITH_AGENTS).checked(self.only_with_agents);
        let only = only.on_change(cx.listener(|this, on: &bool, _, cx| {
            this.only_with_agents = *on;
            cx.notify();
        }));
        let own = card(cx)
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(row(STARTS, "Clankemon runs in the system tray.", starts, cx))
            .child(row(ONLY_WITH_AGENTS, "Hides when no agent has run for 5 minutes.", only, cx))
            .child(self.diary_card_row(cx));
        let has_question = Self::has_question(cx);
        let title = (is_setup && has_question).then(|| {
            let title = strong("Anonymous statistics").text_size(px(15.));
            v_flex().pt(px(12.)).child(title).child(note("Optional", cx))
        });
        v_flex()
            .w_full()
            .max_w(px(600.))
            .mx_auto()
            .gap(px(14.))
            .when(is_setup, |page| page.child(own))
            .children(title)
            .when(has_question || !is_setup, |page| page.child(self.question(cx)))
    }

    /// Whether it worked. If not, the page says why, and nothing else has changed.
    pub(super) fn choose_preferences(&mut self, is_setup: bool, cx: &mut Context<Self>) -> bool {
        if is_setup {
            // The demo changes nothing on your computer.
            let is_yours = !self.game.read(cx).is_demo() && !is_separate();
            if is_yours
                && self.starts != autostart::is_on(PROGRAM)
                && let Err(error) = start_with_windows(self.starts)
            {
                self.problem = Some(format!("{error:#}"));
                cx.notify();
                return false;
            }
            let only = self.only_with_agents;
            kept::change(cx, |kept| kept.only_with_agents = only);
        }
        if Self::has_question(cx) {
            self.choose_counting(self.shares, cx);
        }
        true
    }

    fn question(&self, cx: &mut Context<Self>) -> Div {
        let switch = Switch::new("share")
            .accessibility_label(LABEL)
            .checked(self.shares)
            // It only counts when you go on, so that you can change your mind before anything is sent.
            .on_change(cx.listener(|this, on: &bool, _, cx| {
                this.shares = *on;
                cx.notify();
            }));
        let row =
            h_flex().gap(px(14.)).child(strong(LABEL).text_size(px(14.)).flex_1().min_w_0()).child(switch);
        let list = |title: &'static str, lines: [&'static str; 4]| {
            let lines = lines.map(|line| note(line, cx).text_size(px(13.)).line_height(px(22.)));
            v_flex().flex_1().min_w(px(220.)).gap(px(2.)).child(strong(title).pb(px(4.))).children(lines)
        };
        let lists = h_flex()
            .items_start()
            .flex_wrap()
            .gap(px(20.))
            .child(list("What is shared", SHARED))
            .child(list("What is never shared", NEVER));
        v_flex()
            .w_full()
            .max_w(px(600.))
            .mx_auto()
            .gap(px(14.))
            .child(card(cx).p(px(20.)).child(row))
            .child(card(cx).p(px(20.)).child(lists))
            .child(
                note(
                    "Sent once a week and after a crash. You can change this in Settings, under Program.",
                    cx,
                )
                .text_size(px(13.)),
            )
            .child(h_flex().child(self.show_messages(cx)))
            .when(self.shows_messages, |page| page.child(self.messages(cx)))
    }

    pub(super) fn choose_counting(&mut self, sends: bool, cx: &mut Context<Self>) {
        let ai = self.game.read(cx).ai().clone();
        counts::choose(sends, self.has_agent() == Some(true), &ai, cx);
        cx.notify();
    }

    /// Opens and closes the list below it.
    fn show_messages(&self, cx: &Context<Self>) -> impl gpui::IntoElement + use<> {
        let label = if self.shows_messages { "Hide the exact data" } else { SHOW };
        parts::link("show-messages", label, cx).text_size(px(13.)).on_click(cx.listener(|this, _, _, cx| {
            this.shows_messages = !this.shows_messages;
            cx.notify();
        }))
    }

    /// Every kind of message, as it goes out.
    fn messages(&self, cx: &Context<Self>) -> Div {
        let mono = cx.theme().mono_font_family.clone();
        let all = counts::examples(self.has_agent() == Some(true), self.game.read(cx).ai());
        let all = all.into_iter().map(|(title, text)| {
            let lines = text.lines().map(|line| {
                let depth = line.len() - line.trim_start().len();
                gpui::div().pl(px(depth as f32 * 7.)).child(line.trim_start().to_string())
            });
            let lines = v_flex().pt(px(6.)).font_family(mono.clone()).text_size(px(12.)).children(lines);
            v_flex().child(strong(title)).child(lines.text_color(cx.theme().muted_foreground))
        });
        card(cx)
            .w_full()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .children(all)
            .child(note("One more message is sent when your first egg hatches. It contains nothing else.", cx))
            .child(note(
                "\u{201C}once\u{201D} is a random ID that is new for each message. It only prevents double counting.",
                cx,
            ))
    }

    /// One quiet line, for whoever hasn't seen the question yet. It's there until you open it.
    pub(super) fn counting_line(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !counts::should_ask(cx) {
            return None;
        }
        let open = button("counting", "See details").secondary().h(px(30.)).on_click(
            cx.listener(|this, _, window, cx| this.visit(Page::Welcome(Step::Counting), window, cx)),
        );
        let line = h_flex().min_h(px(44.)).py(px(5.)).pl(px(16.)).pr(px(8.)).gap(px(12.)).child(
            text_of(
                "Anonymous usage statistics are off. You can turn them on to help improve Clankemon.",
                13.,
            )
            .flex_1()
            .min_w_0(),
        );
        Some(gpui::div().pb(px(24.)).child(card(cx).child(line.child(open))))
    }

    /// In the settings, under *Program*.
    pub(super) fn counting_row(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !counts::is_there(cx) {
            return None;
        }
        let is_forbidden = counts::is_forbidden(cx);
        let line = match is_forbidden {
            true => "Off because DO_NOT_TRACK is set on this computer.",
            false => "Sent once a week and after a crash. Never includes prompts, code or file names.",
        };
        let switch = Switch::new("counting")
            .accessibility_label(LABEL)
            .checked(counts::is_on(cx))
            .disabled(is_forbidden)
            .on_change(cx.listener(|this, on: &bool, _, cx| this.choose_counting(*on, cx)));
        let sent = counts::sent(cx).map(|file| {
            button("sent", "Show what was sent").outline().on_click(move |_, _, cx| cx.reveal_path(&file))
        });
        let words = v_flex().gap(px(2.)).child(text_of(LABEL, 13.5)).child(note(line, cx));
        let words = words.child(self.show_messages(cx));
        let control = h_flex().gap(px(12.)).children(sent).child(switch);
        let row = super::settings::wide_row(words, control);
        let messages = self.shows_messages.then(|| self.messages(cx).bg(cx.theme().sidebar).mb(px(16.)));
        Some(v_flex().child(row).children(messages))
    }
}
