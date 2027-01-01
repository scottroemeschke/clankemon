//! The button for what's [ready](crate::ready), which wants to be clicked. *Hatch* wobbles and hops as if something
//! inside wants out, *Evolve* charges up, and *Breed* has a heartbeat. Nothing flashes, and nothing makes a sound.

use std::{
    f32::consts::{PI, TAU},
    time::{Duration, Instant},
};

use clankemon_core::News;
use gpui::{
    App, BoxShadow, ClickEvent, Context, Div, Entity, Hsla, IntoElement, ParentElement as _, Render,
    Styled as _, Transformation, Window, div, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px, radians, relative, rgb, size,
};
use gpui_kit::component::{
    Icon, Sizable as _,
    button::{ButtonCustomVariant, ButtonVariants as _},
};

use crate::{game::Game, home::parts, look, motion, ready::Ready};

/// After this many seconds, everything starts over. All the others are a part of it.
const LOOP: f64 = 9.6;
/// Smooth enough for something that small.
const PAUSE: Duration = Duration::from_millis(33);

const STAR: &str =
    "M8 0C8.9 5.2 10.8 7.1 16 8C10.8 8.9 8.9 10.8 8 16C7.1 10.8 5.2 8.9 0 8C5.2 7.1 7.1 5.2 8 0z";
const SHARD: &str = "M2 13L6.5 2L9 6.5L14 5L11 14L7.5 11z";
const HEART: &str = "M8 14.5C2.8 10.6 1 8.2 1 5.5C1 3.3 2.7 1.8 4.6 1.8c1.4 0 2.7.8 3.4 2c.7-1.2 2-2 3.4-2c1.9 0 3.6 1.5 \
                     3.6 3.7c0 2.7-1.8 5.1-7 9z";

/// How everything stands at one point in time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pose {
    /// How bright the glow is, from 0 to 1.
    glow: f32,
    /// How far the button, and what's on it, is above its place.
    hop: f32,
    /// How much wider and higher the button is.
    wide: f32,
    high: f32,
    /// The icon.
    turn: f32,
    grows: f32,
    lift: f32,
    /// How large the spark next to the arrow is.
    spark: f32,
    /// Where the light is that goes over the button. Outside of 0 to 1, you don't see it.
    shine: f32,
}

/// From 0 to 1, over and over.
fn phase(seconds: f32, period: f32, later: f32) -> f32 {
    (seconds / period + later).fract()
}

/// Up and down again between these two.
fn bump(at: f32, from: f32, to: f32) -> f32 {
    let u = ((at - from) / (to - from)).clamp(0., 1.);
    (PI * u).sin().powi(2)
}

fn smooth(u: f32) -> f32 {
    let u = u.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

/// When the shell bits pop out, in each round of *Hatch*.
const POPS: f32 = 1.3;
const ROUND: f32 = 3.2;

fn hatches(seconds: f32) -> Pose {
    let at = phase(seconds, ROUND, 0.) * ROUND;
    let wobble = if at < 1. { (TAU * 3. * at).sin() * (1. - at) * (at * 6.).min(1.) } else { 0. };
    let (first, second) = (bump(at, 1.05, 1.5), bump(at, 1.55, 1.9));
    Pose {
        glow: 0.35 + 0.4 * bump(at, 0.9, 2.6),
        hop: 4. * first + 2. * second,
        wide: 4. * bump(at, 1.4, 1.7) + 2.5 * bump(at, 1.82, 2.1),
        high: 2.5 * bump(at, 1., 1.3),
        turn: 0.34 * wobble,
        lift: 2. * first + second,
        shine: (at - 2.2) / 0.8,
        ..Pose::default()
    }
}

fn evolves(seconds: f32) -> Pose {
    let at = phase(seconds, ROUND, 0.);
    // It charges slowly, and lets go more quickly. Then it starts again, because you haven't clicked yet.
    let power = smooth(at / 0.75) * smooth((1. - at) / 0.25);
    Pose {
        glow: 0.25 + 0.75 * power,
        grows: 0.12 * power,
        lift: 2. * bump(phase(seconds, 1.6, 0.), 0., 0.8),
        spark: 0.55 + 0.45 * (TAU * phase(seconds, 1.6, 0.25)).sin(),
        shine: phase(seconds, 1.6, 0.) * 1.6 - 0.1,
        ..Pose::default()
    }
}

fn breeds(seconds: f32) -> Pose {
    // Like a heart: twice, and a pause.
    let at = phase(seconds, 1.6, 0.);
    let beat = bump(at, 0., 0.3) + 0.7 * bump(at, 0.24, 0.54);
    let shine = (phase(seconds, 4.8, 0.) * 4.8 - 2.) / 1.2;
    Pose { glow: 0.35 + 0.5 * beat, grows: 0.24 * beat, shine, ..Pose::default() }
}

/// With less motion, it only glows.
fn still() -> Pose {
    Pose { glow: 0.5, spark: 1., shine: -1., ..Pose::default() }
}

/// Something small that flies around it.
struct Bit {
    path: &'static str,
    color: u32,
    wide: f32,
    /// A part of the button's width, and then so many pixels. The same from its middle up.
    from: f32,
    aside: f32,
    above: f32,
    turn: f32,
    solid: f32,
}

fn bits(moment: &News, seconds: f32) -> Vec<Bit> {
    match moment {
        News::ReadyToHatch { .. } => {
            let u = (phase(seconds, ROUND, 0.) * ROUND - POPS) / 1.1;
            if !(0. ..1.).contains(&u) {
                return vec![];
            }
            let bit = |i: usize| {
                let side = i as f32 / 7. * 2. - 1.;
                let fast = [0.8, 0.5, 1.1, 0.65, 1.2, 0.55, 1., 0.7][i];
                let (path, color, wide) = match i % 3 {
                    0 => (STAR, look::GOLD, 9.),
                    1 => (SHARD, 0xfff3d6, 7.),
                    _ => (SHARD, 0xb9e4d8, 6.),
                };
                Bit {
                    path,
                    color,
                    wide,
                    from: 0.5 + side * 0.4,
                    aside: side * 26. * u,
                    // Up, and then they fall.
                    above: 6. + fast * (104. * u - 92. * u * u),
                    turn: side * 5. * u,
                    solid: smooth((1. - u) * 2.) * smooth(u * 8.),
                }
            };
            (0..8).map(bit).collect()
        }
        News::ReadyToGrow { .. } => (0..8)
            .map(|i| {
                let u = phase(seconds, 1.6, i as f32 * 0.375);
                let from = [0.06, 0.55, 0.3, 0.9, 0.18, 0.72, 0.42, 1.][i];
                let wide = [7., 5., 8., 6., 5., 8., 6., 7.][i];
                // They rise from below it, and get faster.
                let above = -16. + 46. * u * (0.6 + 0.4 * u);
                let color = if i % 3 == 1 { 0xb9aeff } else { 0xffe39a };
                let solid = (PI * u).sin();
                Bit { path: STAR, color, wide, from, aside: 0., above, turn: 0., solid }
            })
            .collect(),
        _ => (0..5)
            .map(|i| {
                let u = phase(seconds, 2.4, i as f32 * 0.4);
                let side = if i % 2 == 0 { 1. } else { -1. };
                Bit {
                    path: HEART,
                    color: if i % 2 == 0 { look::LOVE } else { 0xffb3d1 },
                    wide: [8., 6., 9., 6., 7.][i],
                    from: [0.12, 0.5, 0.85, 0.3, 0.68][i],
                    aside: side * 4. * (TAU * u).sin(),
                    above: 8. + 28. * u,
                    turn: side * 0.25 * (TAU * u).sin(),
                    solid: smooth(u * 5.) * smooth((1. - u) * 2.),
                }
            })
            .collect(),
    }
}

fn drawing(svg: &str, wide: f32, color: u32) -> Icon {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">{svg}</svg>"#);
    Icon::default().data(svg.as_bytes()).size(px(wide)).text_color(rgb(color))
}

/// Light that goes out from the middle in all directions, and ends softly.
fn rays() -> String {
    let wedge = |i: usize| {
        let middle = i as f32 * TAU / 12.;
        let half = if i.is_multiple_of(2) { 0.13 } else { 0.07 };
        let end = |at: f32| format!("{:.2} {:.2}", 8. + 8. * at.cos(), 8. + 8. * at.sin());
        format!("M8 8L{}L{}z", end(middle - half), end(middle + half))
    };
    let all: String = (0..12).map(wedge).collect();
    format!(
        r##"<radialGradient id="g" gradientUnits="userSpaceOnUse" cx="8" cy="8" r="8"><stop offset=".25" stop-color="#000"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient><path d="{all}" fill="url(#g)"/>"##
    )
}

fn glow(color: u32, solid: f32, blur: f32, wide: f32) -> BoxShadow {
    BoxShadow {
        color: Hsla::from(rgb(color)).opacity(solid.clamp(0., 1.)),
        offset: point(px(0.), px(0.)),
        blur_radius: px(blur),
        spread_radius: px(wide),
        inset: false,
    }
}

/// Where in its loop something is that began then.
pub fn seconds(since: Instant) -> f32 {
    (since.elapsed().as_secs_f64() % LOOP) as f32
}

/// The button, at this point of its loop. Without one, it stands still.
pub fn button(
    ready: &Ready,
    is_small: bool,
    seconds: Option<f32>,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let moment = &ready.moment;
    let (evolve, breed) =
        (matches!(moment, News::ReadyToGrow { .. }), matches!(moment, News::ReadyToLay { .. }));
    let pose = seconds.map_or_else(still, |at| match moment {
        News::ReadyToHatch { .. } => hatches(at),
        News::ReadyToGrow { .. } => evolves(at),
        _ => breeds(at),
    });
    let round = px(if is_small { 6. } else { 8. });
    let (color, text) = if breed { (look::LOVE, 0x2e0a1a) } else { (look::GOLD, look::ON_GOLD) };
    // A button makes a color of its own see-through. So its color is a layer below it, and it only gets lighter or
    // darker.
    let look = ButtonCustomVariant::new(cx)
        .color(gpui::transparent_black())
        .foreground(Hsla::from(rgb(text)))
        .hover(gpui::white().opacity(0.2))
        .active(gpui::black().opacity(0.12));
    let moved = Transformation::rotate(radians(pose.turn))
        .with_scaling(size(1. + pose.grows, 1. + pose.grows))
        .with_translation(point(px(0.), px(-pose.lift)));
    let spark = evolve.then(|| {
        let scale = Transformation::scale(size(pose.spark, pose.spark));
        div()
            .absolute()
            .top(px(-1.))
            .right(px(-3.))
            .child(drawing(&format!(r#"<path d="{STAR}"/>"#), 8., text).transform(scale))
    });
    let icon = div().relative().child(ready.sign.heavy().transform(moved)).children(spark);
    let button = parts::button_around(icon, "play-now", ready.label)
        .custom(look)
        .when(is_small, |button| button.small())
        .on_click(on_click);
    let light = |from: f32, to: f32| {
        let white = |solid: f32| gpui::white().opacity(solid);
        linear_gradient(90., linear_color_stop(white(from), 0.), linear_color_stop(white(to), 1.))
    };
    let shine = (0. ..1.).contains(&pose.shine).then(|| {
        let band = |left: f32, back| {
            div().absolute().top_0().bottom_0().w(relative(0.18)).left(relative(left)).bg(back)
        };
        let left = pose.shine * 1.4 - 0.38;
        div()
            .absolute()
            .top(px(1.))
            .bottom(px(1.))
            .left(px(2.))
            .right(px(2.))
            .overflow_hidden()
            .child(band(left, light(0., 0.45)))
            .child(band(left + 0.18, light(0.45, 0.)))
    });
    let shadows = match moment {
        News::ReadyToHatch { .. } => vec![glow(0xffdf9a, 0.75 * pose.glow, 12., 1.)],
        News::ReadyToGrow { .. } => vec![
            glow(look::VIOLET, 0.8 * pose.glow, 22., 2. + 4. * pose.glow),
            glow(0xffd567, pose.glow, 10., 1. + 2. * pose.glow),
        ],
        _ => vec![glow(look::LOVE, pose.glow, 14., 1. + 2. * pose.glow)],
    };
    // Lines that come closer from all sides, like power that gathers.
    let rings = seconds.filter(|_| evolve).into_iter().flat_map(|at| {
        [0., 0.5].map(|later| {
            let u = phase(at, ROUND / 2., later);
            let far = px(-13. * (1. - smooth(u)));
            let solid = 0.55 * smooth(u * 2.) * smooth((1. - u) * 3.);
            div()
                .absolute()
                .top(far)
                .bottom(far)
                .left(far)
                .right(far)
                .rounded(round - far)
                .border_1()
                .border_color(Hsla::from(rgb(0xffe39a)).opacity(solid))
        })
    });
    let rays = evolve.then(|| {
        let wide = if is_small { 112. } else { 150. };
        // A twelfth of a turn looks the same as none, so it can start over there.
        let turn = seconds.map_or(0., |at| at / LOOP as f32 * TAU / 6.);
        div()
            .absolute()
            .left(relative(0.5))
            .top(relative(0.5))
            .ml(px(-wide / 2.))
            .mt(px(-wide / 2.))
            .opacity(0.25 + 0.5 * pose.glow)
            .child(drawing(&rays(), wide, 0xffd567).transform(Transformation::rotate(radians(turn))))
    });
    let bits = seconds.map(|at| bits(moment, at)).unwrap_or_default();
    let bits = bits.into_iter().map(|bit| {
        let path = format!(r#"<path d="{}"/>"#, bit.path);
        div()
            .absolute()
            .left(relative(bit.from))
            .top(relative(0.5))
            .ml(px(bit.aside - bit.wide / 2.))
            .mt(px(-bit.above - bit.wide / 2.))
            .opacity(bit.solid.clamp(0., 1.))
            .child(drawing(&path, bit.wide, bit.color).transform(Transformation::rotate(radians(bit.turn))))
    });
    let behind = |d: Div| d.absolute().top_0().bottom_0().left_0().right_0().rounded(round);
    let (aside, above) = (px(-pose.wide), px(-pose.high));
    let solid =
        div().absolute().left(aside).right(aside).top(above).bottom(above).rounded(round).bg(rgb(color));
    div().relative().flex_none().children(rays).children(rings).child(
        div()
            .relative()
            .top(px(-pose.hop))
            .child(behind(div()).shadow(shadows))
            // Hearts are in front of it. Everything else comes from behind, so that you can always read the text.
            .map(|d| match breed {
                false => d.children(bits).child(solid).children(shine).child(button),
                true => d.child(solid).children(shine).child(button).children(bits),
            }),
    )
}

/// The same button in the window, which has nothing else that moves it.
pub struct Lively {
    game: Entity<Game>,
    ready: Ready,
    since: Instant,
}

impl Lively {
    pub fn new(game: Entity<Game>, ready: Ready, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            // It ends when nobody has it anymore.
            while this.update(cx, |_, cx| cx.notify()).is_ok() {
                cx.background_executor().timer(PAUSE).await;
            }
        })
        .detach();
        Self { game, ready, since: Instant::now() }
    }

    pub fn moment(&self) -> &News {
        &self.ready.moment
    }
}

impl Render for Lively {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let at = (!motion::is_less(cx)).then(|| seconds(self.since));
        let (game, moment) = (self.game.clone(), self.ready.moment.clone());
        button(&self.ready, false, at, cx, move |_, _, cx| {
            game.update(cx, |game, cx| game.play_now(moment.clone(), cx));
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [fn(f32) -> Pose; 3] = [hatches, evolves, breeds];

    #[test]
    fn nothing_flashes() {
        for pose in ALL {
            let glows: Vec<_> = (0..=960).map(|i| pose(i as f32 / 100.).glow).collect();
            assert!(glows.iter().all(|glow| (0. ..=1.2).contains(glow)));
            let quickest = glows.windows(2).map(|two| (two[0] - two[1]).abs()).fold(0., f32::max);
            assert!(quickest < 0.06, "it gets brighter slowly: {quickest}");
            let peaks = glows.windows(3).filter(|g| g[1] > g[0] && g[1] >= g[2]).count();
            assert!(peaks as f64 / LOOP < 2., "{peaks}");
        }
    }

    #[test]
    fn the_loop_has_no_jump() {
        for pose in ALL {
            let (start, end) = (pose(0.), pose(LOOP as f32 - 0.001));
            for (a, b) in [
                (start.glow, end.glow),
                (start.hop, end.hop),
                (start.turn, end.turn),
                (start.grows, end.grows),
                (start.lift, end.lift),
                (start.spark, end.spark),
            ] {
                assert!((a - b).abs() < 0.02, "{start:?} {end:?}");
            }
        }
        assert_eq!((still().hop, still().turn, still().lift), (0., 0., 0.));
    }

    #[test]
    fn every_bit_fades_in_and_out() {
        let id = clankemon_core::Id(1);
        let moments = [
            News::ReadyToHatch { egg: id },
            News::ReadyToGrow { creature: id },
            News::ReadyToLay { pair: [id, id] },
        ];
        for moment in moments {
            let all: Vec<_> = (0..960).flat_map(|i| bits(&moment, i as f32 / 100.)).collect();
            assert!(all.iter().any(|bit| bit.solid > 0.9), "you can see them");
            assert!(all.iter().all(|bit| (-0.01..=1.01).contains(&bit.solid) && bit.above.abs() < 45.));
        }
    }
}
