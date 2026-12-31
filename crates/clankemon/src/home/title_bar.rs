//! The bar at the top of the window, in our own colors. The system still moves the window, and knows where its buttons
//! are, so everything works as in other programs.

use gpui::{App, FontWeight, ParentElement as _, Styled as _, TitlebarOptions, px};
use gpui_kit::component::{ActiveTheme as _, TitleBar, h_flex};

use crate::separate::is_separate;

/// On Linux, many desktops draw their own bar, whatever we ask for. Then there would be two.
pub const IS_OURS: bool = !cfg!(target_os = "linux");

/// Says so if it isn't your real one, because they look the same.
fn name() -> &'static str {
    if is_separate() { "Clankemon (test)" } else { "Clankemon" }
}

pub fn options() -> TitlebarOptions {
    // The taskbar and the list of windows still need its name.
    let title = Some(name().into());
    if IS_OURS {
        TitlebarOptions { title, ..TitleBar::title_bar_options() }
    } else {
        TitlebarOptions { title, ..Default::default() }
    }
}

pub fn title_bar(cx: &App) -> Option<TitleBar> {
    let theme = cx.theme();
    let label = h_flex()
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.muted_foreground)
        .child(name());
    IS_OURS.then(|| {
        TitleBar::new()
            .bg(theme.sidebar)
            .border_color(theme.border)
            .text_color(theme.muted_foreground)
            .child(label)
    })
}
