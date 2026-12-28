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
    /// One quiet line. It's there until you close it, or until you have the new one.
    pub(super) fn update_line(&self, cx: &mut Context<Self>) -> Option<Div> {
        let version = updates::news(cx)?;
        let link = |id: &'static str, label: &'static str, address: String, cx: &Context<Self>| {
            parts::link(id, label, cx).text_size(px(13.)).on_click(move |_, _, cx| cx.open_url(&address))
        };
        let close = small_button(Sign::Close, "hide-update", "Hide it until the next version")
            .on_click(move |_, _, cx| updates::hide(version, cx));
        let line = h_flex()
            .min_h(px(44.))
            .py(px(5.))
            .pl(px(16.))
            .pr(px(8.))
            .gap(px(18.))
            .child(text_of(format!("Clankemon {version} is here."), 13.).flex_1().min_w_0())
            .child(link("whats-new", "What\u{2019}s new", updates::whats_new(version), cx))
            .child(link("how-to-update", "How to update", updates::how_to_update(version), cx))
            .child(close);
        Some(gpui::div().pb(px(24.)).child(card(cx).child(line)))
    }

    /// In the settings, under *Program*.
    pub(super) fn updates_row(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !updates::is_there(cx) {
            return None;
        }
        let is_forbidden = updates::is_forbidden(cx);
        let label = "Look for updates";
        let line = match is_forbidden {
            true => "DO_NOT_TRACK is set, here or where your agent runs. So it doesn\u{2019}t ask.",
            false => {
                "Asks GitHub once a day for the newest version. It says nothing about you, and downloads nothing"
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
