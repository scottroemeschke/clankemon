//! What stands above a clankemon or an egg, so that you understand it from the corner of your eye: a "!" when an
//! agent needs you, "zzz" when it sleeps, and a star when something is done. All share the same drawings, in their
//! own color.

use std::fmt::Write as _;

use clankemon_svg::Drawing;

use crate::{
    GROUND, Move,
    egg::{Color, colors_of},
};

/// How wide and high its drawing is.
pub const SIZE: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sign {
    NeedsYou,
    /// It can't go on.
    Stuck,
    Sleeps,
    Done,
}

impl Sign {
    pub const ALL: [Self; 4] = [Self::NeedsYou, Self::Stuck, Self::Sleeps, Self::Done];

    pub fn of(does: Move) -> Option<Self> {
        match does {
            Move::NeedsYou => Some(Self::NeedsYou),
            Move::Stuck => Some(Self::Stuck),
            Move::Sleeping => Some(Self::Sleeps),
            Move::Celebrating => Some(Self::Done),
            _ => None,
        }
    }

    /// As SVG that moves. It repeats itself, and `Done` pops up at its start.
    pub fn draw(self, color: Color) -> String {
        let line = color.mix(Color([20, 14, 36]), 0.78);
        let light = color.mix(Color([255, 255, 255]), 0.45);
        // First a white edge around everything, so that it can also be seen on a dark window. Then the outline.
        let shape = |id: &str, center: (f32, f32), d: &str, shine: &str| {
            let mut s = format!(r#"<g id="{id}">"#);
            for (stroke, width) in [("#ffffff", 13.0), (&*line.to_string(), 7.5)] {
                _ = write!(
                    s,
                    r#"<path d="{d}" fill="{stroke}" stroke="{stroke}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round"/>"#
                );
            }
            _ = write!(
                s,
                r#"<path d="{d}" fill="{color}"/><path d="{shine}" fill="none" stroke="{light}" stroke-width="4" stroke-linecap="round"/></g>"#
            );
            (s, format!("#{id}{{transform-origin:{}px {}px;", center.0, center.1))
        };
        let (style, art) = match self {
            Self::NeedsYou => {
                let bar = "M39 17Q50 10 61 17Q65 20 64 26L58 59Q56 65 50 65Q44 65 42 59L36 26Q35 20 39 17Z";
                let dot = "M50 73A9 9 0 1 1 49.9 73Z";
                let (art, rule) =
                    shape("a", (50.0, 92.0), &format!("{bar}{dot}"), "M43.5 24L47 44M46 80Q47 78 49 77.5");
                // It hops twice, and then waits. So you notice it, but it doesn't nag.
                let hop = "@keyframes a-m{0%{transform:translate(0px,0px) rotate(0deg)}8%{transform:translate(0px,-7px) rotate(-7deg)}16%{transform:translate(0px,0px) rotate(0deg)}24%{transform:translate(0px,-5px) rotate(6deg)}32%{transform:translate(0px,0px) rotate(0deg)}100%{transform:translate(0px,0px) rotate(0deg)}}";
                (format!("{rule}animation:a-m 2.2s ease-in-out infinite}}{hop}"), art)
            }
            Self::Stuck => {
                let cross = "M50 43L66 27A9.5 9.5 0 0 1 79.5 40.5L63.5 56.5L79.5 72.5A9.5 9.5 0 0 1 66 86L50 70L34 86A9.5 9.5 0 0 1 20.5 72.5L36.5 56.5L20.5 40.5A9.5 9.5 0 0 1 34 27Z";
                let (art, rule) = shape("a", (50.0, 56.5), cross, "M26.5 34L43 50.5M57 55L73 39");
                // It shakes its head, and then hangs there.
                let shake = "@keyframes a-m{0%{transform:rotate(0deg)}5%{transform:rotate(-14deg)}11%{transform:rotate(12deg)}17%{transform:rotate(-8deg)}23%{transform:rotate(5deg)}30%{transform:rotate(0deg)}100%{transform:rotate(0deg)}}";
                (format!("{rule}animation:a-m 2.8s ease-in-out infinite}}{shake}"), art)
            }
            Self::Sleeps => {
                let (mut style, mut art) = (String::new(), String::new());
                // Each one comes when the one before is on its way up.
                for (i, (x, y, k)) in
                    [(20.0, 70.0, 0.62), (42.0, 42.0, 0.8), (62.0, 8.0, 1.0)].iter().enumerate()
                {
                    let p = |dx: f32, dy: f32| format!("{:.1} {:.1}", x + dx * k, y + dy * k);
                    let z = format!(
                        "M{}L{}L{}L{}L{}L{}L{}L{}L{}L{}Z",
                        p(0., 0.),
                        p(28., 0.),
                        p(28., 7.),
                        p(12., 22.),
                        p(28., 22.),
                        p(28., 30.),
                        p(0., 30.),
                        p(0., 23.),
                        p(16., 8.),
                        p(0., 8.)
                    );
                    let id = ["a", "b", "c"][i];
                    let (one, rule) = shape(id, (x + 14.0 * k, y + 15.0 * k), &z, "");
                    let one = one.replacen(r#"<path d="" fill="none""#, r#"<path d="M0 0" fill="none""#, 1);
                    art += &format!(r#"<g id="{id}o">{one}</g>"#);
                    let from = 4.0 + 20.0 * i as f32;
                    style += &format!(
                        "{rule}animation:{id}-m 4s ease-in-out infinite}}@keyframes {id}-m{{0%{{transform:translate(-3px,6px) rotate(-8deg)}}{from}%{{transform:translate(-3px,6px) rotate(-8deg)}}{}%{{transform:translate(2px,-1px) rotate(6deg)}}100%{{transform:translate(0px,-4px) rotate(-4deg)}}}}#{id}o{{animation:{id}-o 4s linear infinite}}@keyframes {id}-o{{0%{{opacity:0}}{from}%{{opacity:0}}{}%{{opacity:1}}80%{{opacity:1}}96%{{opacity:0}}100%{{opacity:0}}}}",
                        from + 30.0,
                        from + 10.0,
                    );
                }
                (style, art)
            }
            Self::Done => {
                let star = |x: f32, y: f32, r: f32| {
                    let points = (0..10).map(|i| {
                        let (r, turn) =
                            (if i % 2 == 0 { r } else { r * 0.52 }, (i as f32 * 36.0 - 90.0).to_radians());
                        format!("{:.1} {:.1}", x + r * turn.cos(), y + r * turn.sin())
                    });
                    format!("M{}Z", points.collect::<Vec<_>>().join("L"))
                };
                let (mut style, mut art) = (String::new(), String::new());
                let all = [
                    ("b", 17.0, 40.0, 9.0, 14.0),
                    ("c", 84.0, 34.0, 11.0, 20.0),
                    ("a", 50.0, 55.0, 29.0, 0.0),
                ];
                for (id, x, y, r, from) in all {
                    let shine = if r > 20.0 { "M38 49L45 47.5L48.5 40" } else { "M0 0" };
                    let (one, rule) = shape(id, (x, y), &star(x, y, r), shine);
                    art += &one;
                    let start = if from > 0.0 { "0%{transform:scale(0) rotate(-50deg)}" } else { "" };
                    style += &format!(
                        "{rule}animation:{id}-m 2.4s ease-out infinite}}@keyframes {id}-m{{{start}{from}%{{transform:scale(0) rotate(-50deg)}}{}%{{transform:scale(1.2) rotate(10deg)}}{}%{{transform:scale(1) rotate(0deg)}}60%{{transform:scale(1) rotate(-6deg)}}84%{{transform:scale(1) rotate(5deg)}}100%{{transform:scale(0) rotate(30deg)}}}}",
                        from + 12.0,
                        from + 20.0,
                    );
                }
                (style, art)
            }
        };
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {SIZE} {SIZE}" width="{SIZE}" height="{SIZE}"><style>{style}</style>{art}</svg>"#
        )
    }
}

/// How high above the ground a sign has to be, so that nothing in this movement touches it: not a raised hand, and
/// not a jump. In units of the drawing. `frame` is its place on the sheet.
pub fn above(drawing: &Drawing, frame: [f32; 4]) -> f32 {
    let width = 80;
    let mut player = drawing.player(width);
    let seconds = drawing.seconds();
    // Only what's below the sign itself counts. An ear at the side may be higher.
    let middle = width * 2 / 5..width * 3 / 5;
    let highest = (0..12).filter_map(|i| {
        let picture = player.draw(seconds * i as f32 / 12.0);
        (0..picture.height())
            .find(|y| middle.clone().any(|x| picture.pixel(x, *y).is_some_and(|p| p.alpha() > 90)))
    });
    let top = highest.min().unwrap_or(0) as f32 * frame[2] / width as f32;
    GROUND - frame[1] - top
}

/// The strongest color of somebody, so that the sign belongs to them. A gray one gets a warm yellow.
pub fn color_of(drawing: &Drawing) -> Color {
    readable(colors_of(drawing))
}

pub fn readable(colors: [Color; 3]) -> Color {
    let strongest = colors.into_iter().max_by(|a, b| a.strength().total_cmp(&b.strength()));
    let Some(color) = strongest.filter(|c| c.strength() > 0.22) else { return Color([255, 203, 71]) };
    // Neither so dark that it's one with its outline, nor so pale that it's one with its edge.
    match color.light() {
        light if light < 0.5 => color.mix(Color([255, 255, 255]), (0.5 - light) / (1.0 - light)),
        light if light > 0.78 => color.mix(Color([0, 0, 0]), (light - 0.78) / light),
        _ => color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sign_can_be_drawn_and_moves() {
        for sign in Sign::ALL {
            let drawing = Drawing::parse(&sign.draw(Color([240, 120, 40]))).unwrap();
            assert_eq!(drawing.warnings(), [] as [&str; 0], "{sign:?}");
            assert_eq!(drawing.size(), (SIZE, SIZE));
            assert!(drawing.moving() > 0);
        }
    }

    #[test]
    fn its_color_is_never_too_dark_or_too_pale() {
        let gray = Color([90, 90, 90]);
        assert_eq!(readable([gray; 3]), Color([255, 203, 71]));
        for color in [Color([10, 10, 90]), Color([255, 255, 150]), Color([200, 40, 40])] {
            let light = readable([gray, color, gray]).light();
            assert!((0.48..0.8).contains(&light), "{color} became {light}");
        }
    }
}
