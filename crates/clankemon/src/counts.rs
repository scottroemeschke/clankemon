//! Asks the crate `clankemon-counts` what to send, and sends it in the background. What's sent, when and why is in
//! `docs/program/analytics.md`. Without the feature `counts`, `counts_off.rs` is here instead.

use std::path::PathBuf;

use clankemon_counts::{Ai, Answer, Counts, State, address, send};
use clankemon_mind::{Settings, Uses};
use gpui::{App, AppContext as _, BorrowAppContext as _, Global};

pub use clankemon_counts::{
    Answer as ReportAnswer, Kind, LONGEST_TEXT, Report, about_report, crashed, length_of_report,
    takes_reports,
};

use crate::{game, kept};

/// Nothing where nobody is asked: without an address, in the demo, and while developing.
struct Shared(Option<Counts>);

impl Global for Shared {}

/// Only call it once it's sure that no other Clankemon is running.
pub fn set_up(is_pretend: bool, cx: &mut App) {
    let home = kept::home().ok().filter(|_| clankemon_counts::is_there(is_pretend));
    cx.set_global(Shared(home.map(|home| Counts::open(&home, clankemon_events::do_not_track(), today()))));
    cx.on_app_quit(|cx| {
        change(cx, |counts, today| counts.stops(today));
        async {}
    })
    .detach();
    send_all(cx);
}

fn today() -> i64 {
    game::now().day
}

fn get(cx: &App) -> Option<&Counts> {
    cx.try_global::<Shared>()?.0.as_ref()
}

fn change(cx: &mut App, change: impl FnOnce(&mut Counts, i64)) {
    if get(cx).is_some() {
        cx.update_global(|shared: &mut Shared, _| {
            _ = shared.0.as_mut().map(|counts| change(counts, today()))
        });
    }
}

/// Whether there's anything to ask or to turn off.
pub fn is_there(cx: &App) -> bool {
    get(cx).is_some()
}

pub fn is_on(cx: &App) -> bool {
    get(cx).is_some_and(|counts| counts.state(today()) == State::Sends)
}

/// `DO_NOT_TRACK` is set, here or where your agent runs.
pub fn is_forbidden(cx: &App) -> bool {
    get(cx).is_some_and(|counts| counts.state(today()) == State::Forbidden)
}

pub fn should_ask(cx: &App) -> bool {
    get(cx).is_some_and(|counts| counts.should_ask(today()))
}

/// You see the question now.
pub fn asks(cx: &mut App) {
    change(cx, |counts, today| counts.asks(today));
}

pub fn choose(sends: bool, is_connected: bool, ai: &Settings, cx: &mut App) {
    let ai = way(ai);
    change(cx, |counts, today| counts.choose(sends, is_connected, ai, today));
    send_all(cx);
}

/// An agent does something.
pub fn worked(agent: &str, ai: &Settings, cx: &mut App) {
    // Events come all the time, and most say nothing new.
    if is_on(cx) {
        let ai = way(ai);
        change(cx, |counts, today| counts.worked(agent, ai, today));
        send_all(cx);
    }
}

pub fn hatched(cx: &mut App) {
    change(cx, |counts, today| counts.hatched(today));
    send_all(cx);
}

pub fn do_not_track(cx: &mut App) {
    change(cx, |counts, today| counts.do_not_track(today));
}

/// The messages with your values, each with a title.
pub fn examples(is_connected: bool, ai: &Settings) -> Vec<(&'static str, String)> {
    clankemon_counts::examples(is_connected, way(ai), today()).into()
}

/// The file with everything that was sent, if anything was.
pub fn sent(cx: &App) -> Option<PathBuf> {
    get(cx)?.sent()
}

/// Neither the address nor the model.
fn way(ai: &Settings) -> Ai {
    match ai.uses {
        // Nothing is asked before it's complete.
        _ if ai.service().is_none() => Ai::Off,
        Uses::OpenRouter => Ai::OpenRouter,
        Uses::Local => Ai::Local,
        Uses::Compatible => Ai::Other,
        Uses::Nothing => Ai::Off,
    }
}

/// Whatever still waits. What doesn't arrive now is sent after a pause, or at the next start.
fn send_all(cx: &mut App) {
    let mut ready = Vec::new();
    change(cx, |counts, today| ready = counts.take(today));
    if ready.is_empty() {
        return;
    }
    cx.spawn(async move |cx| {
        let mut is_there = true;
        for (once, body) in ready {
            // If the first one can't get through, the others can't either.
            let answer = match is_there {
                true => cx.background_spawn(async move { send(address(), &body) }).await,
                false => Answer::Later,
            };
            is_there = answer != Answer::Later;
            cx.update(|cx| change(cx, |counts, today| counts.answered(&once, answer, today)));
        }
    })
    .detach();
}
