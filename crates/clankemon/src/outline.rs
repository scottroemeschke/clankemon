//! A green line around a whole screen, for a moment. So you see which one you choose.

use std::time::Duration;

use clankemon_desktop::{Monitor, Popup};
use gpui::{
    App, AppContext as _, Bounds, Context, Global, IntoElement, ParentElement as _, Render, Styled as _,
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, div, point,
    px, rgb, size,
};

use crate::look;

const STAYS: Duration = Duration::from_millis(1600);
const LOOKS: Duration = Duration::from_millis(40);

struct Outline {
    label: String,
    popup: Popup,
}

impl Render for Outline {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let label = div()
            .mt(px(40.))
            .px(px(22.))
            .py(px(10.))
            .rounded(px(12.))
            .bg(rgb(0x1b1d28))
            .border_2()
            .border_color(rgb(look::GOOD))
            .text_color(rgb(0xeceef8))
            .text_size(px(22.))
            .font_family(crate::fonts::HEADING)
            .child(self.label.clone());
        let frame = div().size_full().border_8().border_color(rgb(look::GOOD));
        frame.flex().flex_col().items_center().child(label)
    }
}

/// What the one that's there says.
#[derive(Default)]
struct Now(Option<String>);

impl Global for Now {}

/// Around this screen. The one before it goes away.
pub fn show(screen: &Monitor, label: String, cx: &mut App) {
    if cx.default_global::<Now>().0.replace(label.clone()).as_ref() == Some(&label) {
        return;
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(100.), px(100.)),
            size: size(px(300.), px(200.)),
        })),
        titlebar: Some(TitlebarOptions { appears_transparent: true, ..Default::default() }),
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let (area, name) = (screen.area, label.clone());
    let opened = cx.open_window(options, move |window, cx| {
        let popup = Popup::new(window, false);
        // The other systems do it with `let_clicks_through`.
        #[cfg(target_os = "linux")]
        popup.never_takes_clicks();
        cx.new(|_| Outline { label, popup })
    });
    cx.spawn(async move |cx| {
        let window = match opened.await {
            Ok(window) => window,
            Err(error) => return crate::log::failed("window", "can't show which screen it is", &error),
        };
        if let Ok(show) = window.update(cx, |it, _, _| it.popup.show(area, false)) {
            show();
        }
        for _ in 0..STAYS.as_millis() / LOOKS.as_millis() {
            // A click goes to whatever is below it.
            let lets = window.update(cx, |it, _, _| {
                it.popup.near();
                it.popup.let_clicks_through(true);
            });
            let is_wanted = cx.update(|cx| cx.default_global::<Now>().0.as_ref() == Some(&name));
            if lets.is_err() || !is_wanted {
                break;
            }
            cx.background_executor().timer(LOOKS).await;
        }
        _ = window.update(cx, |_, window, _| window.remove_window());
        cx.update(|cx| {
            let now = cx.default_global::<Now>();
            now.0 = now.0.take().filter(|now| *now != name);
        });
    })
    .detach();
}
