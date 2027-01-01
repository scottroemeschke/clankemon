//! A line about a newer version, and the switch for it in the settings.

use gpui::{Context, Div, ParentElement as _, StatefulInteractiveElement as _, Styled as _, px};
use gpui_kit::component::{Disableable as _, h_flex, switch::Switch};

use super::{
    Home, Sign,
    parts::{self, card, small_button, text_of},
    settings::explained,
};
use crate::{kept, updates};

impl Home {
    /// One quiet line, or two if there's a finished version and a newer beta. Each is there until you close it, or until
    /// you have it.
    pub(super) fn update_line(&self, cx: &mut Context<Self>) -> Option<Div> {
        let news = updates::news(cx);
        let is_one_of_two = news.len() > 1;
        let lines: Vec<_> = news
            .into_iter()
            .enumerate()
            .map(|(at, version)| {
                let link = |id: &'static str, label: &'static str, address: String| {
                    parts::link((id, at), label, cx)
                        .text_size(px(13.))
                        .on_click(move |_, _, cx| cx.open_url(&address))
                };
                let close = small_button(Sign::Close, ("hide-update", at), "Hide until the next version")
                    .on_click(move |_, _, cx| updates::hide(version, cx));
                let text = match version.early_name() {
                    Some(name) => format!("{name}: Clankemon {version} is available."),
                    None if is_one_of_two => format!("Stable: Clankemon {version} is available."),
                    None => format!("Clankemon {version} is available."),
                };
                h_flex()
                    .min_h(px(44.))
                    .py(px(5.))
                    .pl(px(16.))
                    .pr(px(8.))
                    .gap(px(18.))
                    .child(text_of(text, 13.).flex_1().min_w_0())
                    .child(link("whats-new", "What\u{2019}s new", updates::whats_new(version)))
                    .child(link("how-to-update", "How to update", updates::how_to_update(version)))
                    .child(close)
            })
            .collect();
        (!lines.is_empty()).then(|| gpui::div().pb(px(24.)).child(card(cx).children(lines)))
    }

    /// In the settings, under *Program*.
    pub(super) fn updates_row(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !updates::is_there(cx) {
            return None;
        }
        let is_forbidden = updates::is_forbidden(cx);
        let label = "Check for updates";
        let line = match is_forbidden {
            true => "Off because DO_NOT_TRACK is set on this computer.",
            false => {
                "Checks GitHub once a day. Sends no data about you, and doesn\u{2019}t download anything."
            }
        };
        let switch = Switch::new("updates")
            .accessibility_label(label)
            .checked(updates::is_on(cx))
            .disabled(is_forbidden)
            .on_change(|on, _, cx| kept::change(cx, |kept| kept.looks_for_updates = *on));
        Some(explained(label, line, switch, cx))
    }
}
