//! A clankemon in our window, that breathes and blinks. When your mouse is on it, it waves.

use std::{sync::Arc, time::Duration};

use anyhow::Result;
use clankemon_art::{Form, Move, looks::Look};
use gpui::{
    AppContext as _, Context, Div, IntoElement, ObjectFit, ParentElement as _, Render, RenderImage,
    Styled as _, StyledImage as _, Window, div, img, px,
};

use crate::{actor::Clankemon, motion};

/// How much of the square it fills.
pub const FILLS: f32 = 0.84;

/// As often as the one on your desktop.
const PAUSE: Duration = Duration::from_millis(50);

pub struct Live {
    /// Reading its drawings takes a moment.
    it: Option<Clankemon>,
    /// Its body, with a little room, fits into a square of this size, and stands at the bottom.
    wide: f32,
    light: Arc<RenderImage>,
    is_waving: bool,
    old: Vec<Arc<RenderImage>>,
}

impl Live {
    pub fn new(
        kind: String,
        form: Form,
        look: Look,
        wide: f32,
        light: Arc<RenderImage>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.spawn(async move |this, cx| {
            let made: Result<_> = cx.background_spawn(async move { Clankemon::new(&kind, form, look) }).await;
            match made {
                Ok(it) => {
                    _ = this.update(cx, |this, cx| {
                        this.it = Some(it);
                        cx.notify();
                    })
                }
                Err(error) => return crate::log::failed("draw", "can't show it", &error),
            }
            // It ends when nobody shows it anymore.
            while this.update(cx, |_, cx| cx.notify()).is_ok() {
                cx.background_executor().timer(PAUSE).await;
            }
        })
        .detach();
        Self { it: None, light, wide, is_waving: false, old: Vec::new() }
    }

    pub fn wave(&mut self, is_waving: bool) {
        self.is_waving = is_waving;
    }
}

impl Render for Live {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for old in self.old.drain(..) {
            window.drop_image(old).ok();
        }
        let square = lit(self.light.clone(), self.wide, 0.2);
        let Some(it) = &mut self.it else { return square };
        let ([left, top, right, bottom], (width, height)) = it.body();
        let scale = self.wide * FILLS / (right - left).max(bottom - top);
        it.holds_still = motion::is_less(cx);
        let does = if self.is_waving { Move::NeedsYou } else { Move::Idle };
        self.old.extend(it.draw(does, (width * scale * window.scale_factor()).round() as u32));
        // The picture has more room around it, for moving. That may go over the edge.
        let picture = it.picture.clone().map(|picture| {
            img(picture)
                .absolute()
                .left(px(self.wide / 2.0 - (left + right) / 2.0 * scale))
                .top(px(self.wide * (1.0 + FILLS) / 2.0 - bottom * scale))
                .w(px(width * scale))
                .h(px(height * scale))
                .object_fit(ObjectFit::Fill)
        });
        square.children(picture)
    }
}

/// A square with a light in it, a bit larger than the square.
pub fn lit(light: Arc<RenderImage>, wide: f32, strong: f32) -> Div {
    // When it's drawn this large, its last pixels mix with whatever is next to it in the graphics memory. So its
    // edge is cut off.
    const CUT: f32 = 4.0;
    let around = wide * 0.12;
    let all = wide + 2.0 * around;
    let picture = img(light)
        .absolute()
        .left(px(-CUT))
        .top(px(-CUT))
        .w(px(all + 2.0 * CUT))
        .h(px(all + 2.0 * CUT))
        .opacity(strong)
        .object_fit(ObjectFit::Fill);
    let cut = div().absolute().left(px(-around)).top(px(-around)).w(px(all)).h(px(all)).overflow_hidden();
    div().relative().flex_none().w(px(wide)).h(px(wide)).child(cut.child(picture))
}
