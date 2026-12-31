//! What you were working on when something happened: the switch for it, and the list on the page of a clankemon. What
//! it keeps: `docs/program/activity.md`.

use clankemon_core::{Creature, Did, Entry, Form, Work};
use clankemon_mind::Service;
use gpui::{
    Context, Div, FontWeight, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    prelude::FluentBuilder as _, px,
};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};

use super::{
    Home, Page,
    parts::{self, button, note, over, strong, text_of},
    settings::Tab,
};
use crate::{days, diary::Diary, kept};

pub(super) const LABEL: &str = "Activity history";
const ABOUT: &str = "Shows what you were working on when you found an egg, leveled up or evolved.";
const WAYS: [(Diary, &str); 3] =
    [(Diary::Off, "Off"), (Diary::Sessions, "Basic"), (Diary::Sentences, "AI summaries")];
/// How many are there before you ask for the others.
const FIRST: usize = 6;

impl Home {
    /// The three choices, and what the chosen one means.
    pub(super) fn diary_choice(&self, cx: &mut Context<Self>) -> (Div, Div) {
        let diary = kept::get(cx).diary;
        let choose = cx.listener(|this: &mut Self, i: &usize, _, cx| {
            let diary = WAYS[*i].0;
            kept::change(cx, |kept| kept.diary = diary);
            this.game.update(cx, |game, cx| game.follow_diary(cx));
            cx.notify();
        });
        let chosen = WAYS.iter().position(|(way, _)| *way == diary);
        let ways = parts::segments("diary", &WAYS.map(|(_, name)| name), chosen, choose, cx);
        let means = match (diary, self.game.read(cx).ai().service()) {
            (Diary::Off, _) => None,
            (Diary::Sessions, _) => {
                Some("Saves session names, project folders and times. Stays on this computer.")
            }
            (_, None) => Some("Needs an AI model. Without one, it works like Basic."),
            (_, Some(Service::OpenRouter(_))) => Some(
                "Also sends your last messages and replies to DeepSeek on OpenRouter for a one-sentence summary. \
                 Costs a few cents a month.",
            ),
            (_, Some(Service::Compatible(_))) => {
                Some("Also sends your last messages and replies to your AI model for a one-sentence summary.")
            }
        };
        let words = v_flex().gap(px(2.)).child(note(ABOUT, cx)).children(means.map(|text| note(text, cx)));
        (words, ways)
    }

    /// In the setup.
    pub(super) fn diary_card_row(&self, cx: &mut Context<Self>) -> Div {
        let (words, ways) = self.diary_choice(cx);
        let words = v_flex().gap(px(2.)).child(strong(LABEL).text_size(px(14.))).child(words);
        v_flex().gap(px(12.)).child(words).child(h_flex().child(ways))
    }

    /// In the settings.
    pub(super) fn diary_row(&self, cx: &mut Context<Self>) -> Div {
        let (words, ways) = self.diary_choice(cx);
        let words = v_flex().gap(px(2.)).child(text_of(LABEL, 13.5)).child(words);
        let forget = self.game.read(cx).world.has_diary().then(|| {
            button("forget-diary", "Delete history").outline().on_click(
                cx.listener(|this, _, _, cx| this.game.update(cx, |game, cx| game.forget_diary(cx))),
            )
        });
        super::settings::wide_row(words, h_flex().gap(px(12.)).children(forget).child(ways))
    }

    /// The newest first, on the page of a clankemon.
    pub(super) fn activity(&self, it: &Creature, cx: &mut Context<Self>) -> Div {
        let list = v_flex().child(over("Activity", cx).pb(px(12.)));
        let all = it.diary();
        if all.is_empty() {
            let line = match kept::get(cx).diary {
                Diary::Off => {
                    let open = parts::link("turn-on-diary", "Turn on in Settings", cx).on_click(cx.listener(
                        |this, _, window, cx| this.visit(Page::Settings(Tab::Program), window, cx),
                    ));
                    let text = "See what you were working on when it leveled up or evolved.";
                    h_flex().gap(px(8.)).child(note(text, cx)).child(open)
                }
                _ => note("Nothing yet. The next level or evolution will be the first entry.", cx),
            };
            return list.child(line);
        }
        let shown = if self.shows_all_entries { all.len() } else { FIRST };
        let border = cx.theme().border;
        let rows: Vec<_> = all
            .iter()
            .enumerate()
            .rev()
            .take(shown)
            .enumerate()
            .map(|(nth, (i, entry))| {
                let row = self.entry(i, entry, cx);
                if nth > 0 { row.border_t_1().border_color(border) } else { row }
            })
            .collect();
        let more = (all.len() > FIRST).then(|| {
            let label = match self.shows_all_entries {
                true => "Show less".to_string(),
                false => format!("Show all {}", all.len()),
            };
            let more = parts::link("all-entries", label, cx).text_size(px(13.));
            h_flex().pt(px(10.)).child(more.on_click(cx.listener(|this, _, _, cx| {
                this.shows_all_entries = !this.shows_all_entries;
                cx.notify();
            })))
        });
        list.child(parts::card(cx).px(px(18.)).py(px(4.)).children(rows)).children(more)
    }

    fn entry(&self, i: usize, entry: &Entry, cx: &mut Context<Self>) -> Div {
        let turns: u32 = entry.work.iter().map(|work| work.turns).sum();
        let is_open = self.open_entry == Some(i);
        // With a single turn, there's nothing more to say than what's there already.
        let has_more = entry.work.len() > 1 || turns > 1 || (entry.line.is_some() && !entry.work.is_empty());
        let line = match (&entry.line, entry.work.first()) {
            (Some(line), _) => text_of(line.clone(), 13.5),
            (None, Some(first)) => {
                let others = match entry.work.len() - 1 {
                    0 => String::new(),
                    1 => " and 1 other session".into(),
                    n => format!(" and {n} other sessions"),
                };
                text_of(format!("{}{others}", place(first)), 13.5)
            }
            (None, None) => text_of("Unknown session", 13.5).text_color(cx.theme().muted_foreground),
        };
        let when = format!("{}, {}", days::short(entry.at.day), days::time(entry.at.minute));
        let open = has_more.then(|| {
            let label = if is_open { "Hide details" } else { "Details" };
            parts::link(SharedString::from(format!("entry-{i}")), label, cx).text_size(px(12.5)).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.open_entry = (this.open_entry != Some(i)).then_some(i);
                    cx.notify();
                }),
            )
        });
        let head = h_flex()
            .items_start()
            .gap(px(12.))
            .child(
                v_flex()
                    .flex_none()
                    .w(px(120.))
                    .child(text_of(name(entry.what), 13.).font_weight(FontWeight::SEMIBOLD))
                    .child(note(when, cx).text_size(px(12.))),
            )
            .child(v_flex().flex_1().min_w_0().child(line))
            .children(open);
        v_flex().py(px(10.)).child(head).when(is_open, |row| {
            let work = entry.work.iter().map(|work| {
                let turns = if work.turns == 1 { "1 turn".into() } else { format!("{} turns", work.turns) };
                h_flex()
                    .gap(px(12.))
                    .child(note(place(work), cx).flex_1().min_w_0())
                    .child(note(turns, cx).flex_none())
            });
            row.child(v_flex().pt(px(8.)).pl(px(132.)).gap(px(4.)).children(work))
        })
    }
}

/// "Fix the login · shop"
fn place(work: &Work) -> String {
    match (&work.title, &work.folder) {
        (Some(title), Some(folder)) => format!("{title} \u{b7} {folder}"),
        (Some(one), None) | (None, Some(one)) => one.clone(),
        (None, None) => "Unknown session".into(),
    }
}

fn name(what: Did) -> String {
    match what {
        Did::Found => "Egg found".into(),
        Did::Laid => "Egg".into(),
        Did::Hatched => "Hatched".into(),
        Did::Level(level) => format!("Level {level}"),
        Did::Grew(Form::Last) => "Final form".into(),
        Did::Grew(_) => "Evolved".into(),
        Did::DreamCameTrue => "Dream completed".into(),
    }
}
