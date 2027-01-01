//! Where you report a bug or ask for a feature. You see everything that goes with it, and it's only sent when you press
//! *Send*. Without our server, this page isn't there.

use gpui::{
    App, AppContext as _, Context, Div, Entity, InteractiveElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
    rgb,
};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _,
    alert::Alert,
    button::ButtonVariants as _,
    h_flex,
    input::{InputEvent, Textarea, TextareaState},
    switch::Switch,
    v_flex,
};

use super::{
    Home, Page,
    parts::{self, button, card, note, text_of, title},
};
use crate::{
    counts::{self, Kind, LONGEST_TEXT, Report, ReportAnswer},
    log, look, updates,
};

const KINDS: [Kind; 2] = [Kind::Bug, Kind::Wish];
const WITH_LOG: &str = "Include recent log lines";

/// What you've written so far. It stays while you look at other pages.
pub struct Feedback {
    bug: Entity<TextareaState>,
    wish: Entity<TextareaState>,
    /// What would be sent from the log. Nothing until it's read.
    log: Option<String>,
    with_log: bool,
    shows_log: bool,
    /// What was just sent, or is about to be. It stays the same if you try again, so that it's never saved twice.
    ready: Option<Report>,
    is_sending: bool,
    answer: Option<ReportAnswer>,
}

impl Feedback {
    pub fn new(window: &mut Window, cx: &mut Context<Home>, subscriptions: &mut Vec<Subscription>) -> Self {
        let mut field = |placeholder: &'static str, cx: &mut Context<Home>| {
            let field = cx.new(|cx| TextareaState::new(window, cx).placeholder(placeholder));
            subscriptions.push(cx.subscribe(&field, |home: &mut Home, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    home.feedback.ready = None;
                    // It's also emptied after it was sent, and then you should still see that it was.
                    if !field.read(cx).value().is_empty() {
                        home.feedback.answer = None;
                    }
                    cx.notify();
                }
            }));
            field
        };
        Self {
            bug: field("What happened, and what did you expect?", cx),
            wish: field("What should Clankemon be able to do?", cx),
            log: None,
            with_log: true,
            shows_log: false,
            ready: None,
            is_sending: false,
            answer: None,
        }
    }

    fn field(&self, kind: Kind) -> &Entity<TextareaState> {
        match kind {
            Kind::Bug => &self.bug,
            Kind::Wish => &self.wish,
        }
    }
}

impl Home {
    /// You came to this page.
    pub(super) fn open_feedback(&mut self, cx: &mut Context<Self>) {
        if self.feedback.is_sending {
            return;
        }
        (self.feedback.ready, self.feedback.answer, self.feedback.log) = (None, None, None);
        // It reads the logs, and a disk can be slow.
        let read = cx.background_spawn(async { log::details() });
        cx.spawn(async move |this, cx| {
            let log = read.await;
            this.update(cx, |this, cx| {
                this.feedback.log = Some(log);
                cx.notify();
            })
        })
        .detach();
    }

    fn send_feedback(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        let it = &mut self.feedback;
        let text = it.field(kind).read(cx).value().to_string();
        let log = it.log.as_deref().filter(|_| kind == Kind::Bug && it.with_log);
        let report = it.ready.take().unwrap_or_else(|| Report::new(&text, log));
        (it.ready, it.is_sending, it.answer) = (Some(report.clone()), true, None);
        cx.notify();
        let sent = cx.background_spawn(async move { report.send(kind) });
        cx.spawn_in(window, async move |this, cx| {
            let answer = sent.await;
            this.update_in(cx, |this, window, cx| {
                (this.feedback.is_sending, this.feedback.answer) = (false, Some(answer));
                log::about_report(answer == ReportAnswer::Arrived);
                if answer == ReportAnswer::Arrived {
                    this.feedback.ready = None;
                    let field = this.feedback.field(kind).clone();
                    field.update(cx, |field, cx| field.set_value("", window, cx));
                }
                cx.notify();
            })
        })
        .detach();
    }

    pub(super) fn feedback(&mut self, kind: Kind, cx: &mut Context<Self>) -> Div {
        let it = &self.feedback;
        let is_bug = kind == Kind::Bug;
        let choose = cx.listener(|this: &mut Self, i: &usize, window, cx| {
            this.show(Page::Feedback(KINDS[*i]), window, cx);
        });
        let labels = ["Report a bug", "Request a feature"];
        let kinds = parts::segments("feedback", &labels, Some(usize::from(!is_bug)), choose, cx);
        let field = Textarea::new(it.field(kind)).h(px(170.)).disabled(it.is_sending);
        let field = field.aria_label(labels[usize::from(!is_bug)]);
        let length = counts::length_of_report(&it.field(kind).read(cx).value());
        let is_too_long = length > LONGEST_TEXT;
        let count = is_too_long.then(|| {
            text_of(format!("Too long: {length} of {LONGEST_TEXT} characters"), 12.5)
                .text_color(rgb(look::WARN))
        });
        let is_demo = self.game.read(cx).is_demo();
        let is_ready = length > 0 && !is_too_long && !it.is_sending && !is_demo;
        let is_ready = is_ready && (it.log.is_some() || !is_bug || !it.with_log);
        let label = match (it.is_sending, is_bug) {
            (true, _) => "Sending\u{2026}",
            (_, true) => "Send report",
            (_, false) => "Send request",
        };
        let send = button("send-feedback", label)
            .primary()
            .disabled(!is_ready)
            .on_click(cx.listener(move |this, _, window, cx| this.send_feedback(kind, window, cx)));
        let github = updates::reports().map(|address| {
            parts::link("github", "Open an issue on GitHub", cx)
                .text_size(px(13.))
                .on_click(move |_, _, cx| cx.open_url(&address))
        });
        let about =
            format!("Also sent: {}. No name or email, so we can\u{2019}t reply.", counts::about_report());
        let answer = it.answer.map(|answer| match answer {
            ReportAnswer::Arrived => Alert::success("feedback-answer", "Sent. Thank you!"),
            ReportAnswer::Later => Alert::error(
                "feedback-answer",
                "Couldn\u{2019}t send it. Your text is still here. Try again in a few minutes.",
            ),
            ReportAnswer::Refused => Alert::error(
                "feedback-answer",
                "The server didn\u{2019}t accept it. Please use GitHub instead.",
            ),
        });
        v_flex()
            .gap(px(16.))
            .child(title("Feedback"))
            .child(h_flex().child(kinds))
            .child(field)
            .children(count)
            .when(is_bug, |page| page.child(self.log_row(cx)))
            .child(note(about, cx))
            .when(is_demo, |page| page.child(note("The demo doesn\u{2019}t send anything.", cx)))
            .children(answer)
            .child(h_flex().flex_wrap().gap(px(16.)).child(send).children(github))
    }

    /// The switch for the log, and all of it if you want to see it.
    fn log_row(&self, cx: &Context<Self>) -> Div {
        let it = &self.feedback;
        let switch = Switch::new("with-log")
            .accessibility_label(WITH_LOG)
            .checked(it.with_log)
            .disabled(it.is_sending)
            .on_change(cx.listener(|this, on: &bool, _, cx| {
                (this.feedback.with_log, this.feedback.ready) = (*on, None);
                cx.notify();
            }));
        let shows = if it.shows_log { "Hide them" } else { "Show them" };
        let shows =
            parts::link("shows-log", shows, cx).text_size(px(13.)).on_click(cx.listener(|this, _, _, cx| {
                this.feedback.shows_log = !this.feedback.shows_log;
                cx.notify();
            }));
        let words = v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(text_of(WITH_LOG, 13.5))
            .child(note("System, settings and errors. No prompts, code or file names.", cx))
            .child(h_flex().child(shows));
        let row = h_flex().gap(px(14.)).child(words).child(switch);
        let lines = it.log.as_ref().filter(|_| it.shows_log).map(|log| lines(log, cx));
        card(cx).px(px(20.)).py(px(12.)).child(row).children(lines)
    }
}

fn lines(log: &str, cx: &App) -> impl gpui::IntoElement + use<> {
    let lines = log.lines().map(|line| div().min_h(px(17.)).child(line.to_string()));
    div().id("log").mt(px(10.)).max_h(px(260.)).overflow_y_scroll().child(
        v_flex()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(11.5))
            .line_height(px(17.))
            .text_color(cx.theme().muted_foreground)
            .children(lines),
    )
}
