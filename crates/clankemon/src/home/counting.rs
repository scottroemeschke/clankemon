//! The question if you want to be counted, and the switch for it in the settings. What's sent, and why two buttons and
//! not a switch that's already on: `docs/program/analytics.md`.

use gpui::{
    Context, Div, IntoElement as _, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window,
    prelude::FluentBuilder as _, px,
};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, button::ButtonVariants as _, h_flex, switch::Switch, v_flex,
};

use super::{
    Home, Page, Step,
    parts::{self, button, card, note, strong, text_of},
};
use crate::counts;

pub(super) const QUESTION: &str = "May we count you?";
const SHOW: &str = "See exactly what\u{2019}s sent";
/// Both are the same size, and none of them looks like the right one.
const WIDE: f32 = 150.;

impl Home {
    /// Whether this step is part of the first start. If `DO_NOT_TRACK` is set, you've answered already.
    pub(super) fn has_question(cx: &gpui::App) -> bool {
        counts::is_there(cx) && !counts::is_forbidden(cx)
    }

    pub(super) fn question(&self, cx: &mut Context<Self>) -> Div {
        let line = |text: &'static str| text_of(text, 14.).line_height(px(23.));
        v_flex()
            .w_full()
            .max_w(px(600.))
            .mx_auto()
            .gap(px(14.))
            .child(
                v_flex()
                    .gap(px(12.))
                    .child(line(
                        "Once a week and after a crash, Clankemon would send us a few facts: your system, your \
                         agents, how many eggs hatched, and what broke.",
                    ))
                    .child(line(
                        "It never sends your messages, your code, or what you work on. We don\u{2019}t know who \
                         you are, and everybody can see the numbers.",
                    ))
                    .child(
                        note("You can change it at any time, in the settings under Program.", cx)
                            .text_size(px(13.)),
                    ),
            )
            .child(h_flex().child(self.show_messages(cx)))
            .when(self.shows_messages, |page| page.child(self.messages(cx)))
    }

    /// Both answers, instead of *Next*.
    pub(super) fn answers(&self, cx: &mut Context<Self>) -> [gpui::AnyElement; 2] {
        [("dont-send", "Don\u{2019}t send", false), ("send", "Send them", true)].map(|(id, label, sends)| {
            button(id, label)
                .outline()
                .w(px(WIDE))
                .on_click(cx.listener(move |this, _, window, cx| this.answer(sends, window, cx)))
                .into_any_element()
        })
    }

    fn answer(&mut self, sends: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_counting(sends, cx);
        // Whoever came from *Home* goes on there.
        match self.before.is_empty() {
            true => self.go(Page::Welcome(Step::Done), window, cx),
            false => self.back(window, cx),
        }
    }

    fn choose_counting(&mut self, sends: bool, cx: &mut Context<Self>) {
        let ai = self.game.read(cx).ai().clone();
        counts::choose(sends, self.has_agent() == Some(true), &ai, cx);
        cx.notify();
    }

    /// Opens and closes the list below it.
    fn show_messages(&self, cx: &Context<Self>) -> impl gpui::IntoElement + use<> {
        let label = if self.shows_messages { "Hide what\u{2019}s sent" } else { SHOW };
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
            .child(note("There\u{2019}s one more, when your first egg hatches. It only says that.", cx))
            .child(note(
                "\u{201C}once\u{201D} is a new random number each time, so that no message counts twice.",
                cx,
            ))
    }

    /// One quiet line, for whoever hasn't seen the question yet. It's there until you open it.
    pub(super) fn counting_line(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !counts::should_ask(cx) {
            return None;
        }
        let open = button("counting", "See what it\u{2019}s about").secondary().h(px(30.)).on_click(
            cx.listener(|this, _, window, cx| this.visit(Page::Welcome(Step::Counting), window, cx)),
        );
        let line = h_flex().min_h(px(44.)).py(px(5.)).pl(px(16.)).pr(px(8.)).gap(px(12.)).child(
            text_of("May we count how many people use Clankemon? Until you say yes, nothing is sent.", 13.)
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
        let label = "Count me, and send crashes";
        let line = match is_forbidden {
            true => "DO_NOT_TRACK is set, here or where your agent runs. So nothing is sent.",
            false => "Once a week and after a crash. Never your messages, your code, or who you are",
        };
        let switch = Switch::new("counting")
            .accessibility_label(label)
            .checked(counts::is_on(cx))
            .disabled(is_forbidden)
            .on_change(cx.listener(|this, on: &bool, _, cx| this.choose_counting(*on, cx)));
        let sent = counts::sent(cx).map(|file| {
            button("sent", "Show what was sent").outline().on_click(move |_, _, cx| cx.reveal_path(&file))
        });
        let words = v_flex().gap(px(2.)).child(text_of(label, 13.5)).child(note(line, cx));
        let words = words.child(self.show_messages(cx));
        let control = h_flex().gap(px(12.)).children(sent).child(switch);
        let row = super::settings::wide_row(words, control);
        let messages = self.shows_messages.then(|| self.messages(cx).bg(cx.theme().sidebar).mb(px(16.)));
        Some(v_flex().child(row).children(messages))
    }
}
