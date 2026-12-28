//! How an egg moves, as CSS for our player.

use clankemon_svg::Drawing;

use super::draw::{Built, HEIGHT, Item, WIDTH};
use super::shape::{FOOT, Point, bounds};

/// What an egg does. Our player repeats everything, so show it for [`Motion::seconds`] and then stop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// It mostly stands still, and rocks a little at the end. It can go on forever.
    Wobble,
    /// One hard shake, for a hint.
    Shake(Strength),
    /// What it does while it lies on your desktop instead of a clankemon. It has no hands and no face, so it rocks,
    /// hops, and starts, and [`Motion::lift`] says how high it is.
    Works,
    NeedsYou,
    Celebrates,
    /// It lies there upside down.
    Stuck,
    Sleeps,
    /// It knocks, rocks and trembles, gets cracks, and breaks into three pieces that fall down and fade away. At
    /// the very end, nothing is left.
    Hatch(Hatching),
}

/// When what happens while it hatches, in seconds. The program takes these from its music, so that the shell
/// breaks on the big note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hatching {
    /// Something knocks from inside, and the egg jolts. A bit harder each time. The second one makes the first
    /// crack.
    pub knocks: [f32; 4],
    /// From here on, it rocks without a pause. The second crack.
    pub rocks: f32,
    /// It trembles, harder and harder. The third crack.
    pub trembles: f32,
    /// The shell breaks open.
    pub opens: f32,
    /// The upper pieces are on the ground.
    pub lands: f32,
    /// Nothing is left.
    pub ends: f32,
}

impl Hatching {
    /// For a picture, or when there's no music to follow.
    pub const PLAIN: Self = Self {
        knocks: [0.2, 0.85, 1.2, 1.55],
        rocks: 1.75,
        trembles: 2.6,
        opens: 3.7,
        lands: 4.35,
        ends: 5.0,
    };
}

/// How long a knock moves the egg, and how hard each one is.
const KNOCK: f32 = 0.3;
const KNOCKS: [f32; 4] = [0.3, 0.5, 0.5, 0.65];

/// How hard it shakes: a bit harder with each hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    Soft,
    Firm,
    Hard,
}

impl Motion {
    pub const ALL: [Self; 10] = [
        Self::Wobble,
        Self::Works,
        Self::NeedsYou,
        Self::Celebrates,
        Self::Stuck,
        Self::Sleeps,
        Self::Shake(Strength::Soft),
        Self::Shake(Strength::Firm),
        Self::Shake(Strength::Hard),
        Self::Hatch(Hatching::PLAIN),
    ];

    pub fn seconds(self) -> f32 {
        match self {
            Self::Wobble => 8.0,
            Self::Works | Self::Celebrates => 2.4,
            Self::NeedsYou => 2.2,
            Self::Stuck => 5.0,
            Self::Sleeps => 6.0,
            Self::Shake(Strength::Soft) => 1.0,
            Self::Shake(Strength::Firm) => 1.2,
            Self::Shake(Strength::Hard) => 1.5,
            Self::Hatch(plan) => plan.ends,
        }
    }

    /// How high it is above the ground after so many seconds, in units of its drawing.
    pub fn lift(self, seconds: f32) -> f32 {
        let part = seconds / self.seconds() % 1.0;
        let hops: &[(f32, f32, f32)] = match self {
            // Together with the "!" above it.
            Self::NeedsYou => &[(0.0, 0.16, 20.0), (0.16, 0.32, 13.0)],
            Self::Celebrates => &[(0.0, 0.3, 40.0), (0.32, 0.56, 24.0), (0.58, 0.74, 9.0)],
            _ => &[],
        };
        let hop = hops.iter().find(|(from, to, _)| (*from..*to).contains(&part));
        hop.map_or(0.0, |(from, to, high)| high * (std::f32::consts::PI * (part - from) / (to - from)).sin())
    }

    /// When the shell breaks open, so that light can come out. Only [`Motion::Hatch`] has that moment.
    pub fn opens_at(self) -> Option<f32> {
        match self {
            Self::Hatch(plan) => Some(plan.opens),
            _ => None,
        }
    }
}

/// One moment of a movement: when, how far to the side and up, how it's turned, and how big it is.
#[derive(Clone, Copy)]
struct Pose {
    at: f32,
    x: f32,
    y: f32,
    turn: f32,
    size: f32,
}

fn pose(at: f32, x: f32, y: f32, turn: f32) -> Pose {
    Pose { at, x, y, turn, size: 1.0 }
}

#[derive(Default)]
struct Style(String);

impl Style {
    fn moves(&mut self, ids: &[String], origin: Point, seconds: f32, easing: &str, poses: &[Pose]) {
        let Some(first) = ids.first() else { return };
        let steps: String = poses
            .iter()
            .map(|p| {
                let (x, y, turn) = (p.x, p.y, p.turn);
                format!(
                    "{:.1}%{{transform:translate({x:.1}px,{y:.1}px) rotate({turn:.1}deg) scale({:.3})}}",
                    p.at, p.size
                )
            })
            .collect();
        self.rule(ids, origin, &format!("{first}-m {seconds}s {easing} infinite"));
        self.0 += &format!("@keyframes {first}-m{{{steps}}}");
    }

    /// Shows something from one moment on, and maybe only until another. In percent.
    fn shows(&mut self, id: &str, seconds: f32, from: f32, until: f32) {
        self.0 += &format!(
            "#{id}{{animation:{id}-o {seconds}s linear infinite}}@keyframes {id}-o{{0%{{opacity:0}}{from:.1}%{{opacity:0}}{:.1}%{{opacity:1}}{until:.1}%{{opacity:1}}{:.1}%{{opacity:0}}100%{{opacity:0}}}}",
            from + 0.1,
            until + 0.1,
        );
    }

    fn rule(&mut self, ids: &[String], origin: Point, animation: &str) {
        let ids: Vec<_> = ids.iter().map(|id| format!("#{id}")).collect();
        self.0 += &format!(
            "{}{{transform-origin:{:.1}px {:.1}px;animation:{animation}}}",
            ids.join(","),
            origin.0,
            origin.1
        );
    }

    fn done(self) -> String {
        format!("<style>{}</style>", self.0)
    }
}

pub fn play(egg: &Built, motion: Motion) -> String {
    let mut style = Style::default();
    let effect = float(egg, motion, &mut style);
    if let Motion::Hatch(plan) = motion {
        return hatch(egg, plan, style, &effect);
    }
    let rocks: Vec<(f32, f32, f32)> = match motion {
        Motion::Wobble => {
            vec![(66.0, 0.0, 0.7), (71.0, 0.0, -1.0), (76.0, 0.0, 0.8), (81.0, 0.0, -0.45), (86.0, 0.0, 0.2)]
        }
        Motion::Shake(strength) => {
            let hop = match strength {
                Strength::Soft => 0.0,
                Strength::Firm => -4.0,
                Strength::Hard => -8.0,
            };
            vec![
                (10.0, 0.0, 0.8),
                (22.0, hop, -1.0),
                (34.0, 0.0, 1.0),
                (46.0, hop, -0.9),
                (58.0, 0.0, 0.7),
                (70.0, hop * 0.4, -0.45),
                (82.0, 0.0, 0.2),
            ]
        }
        Motion::Works => vec![(12.0, 0.0, 1.0), (37.0, 0.0, -1.0), (62.0, 0.0, 1.0), (86.0, 0.0, -0.9)],
        Motion::NeedsYou => vec![(8.0, 0.0, -1.0), (16.0, 0.0, 0.2), (24.0, 0.0, 0.9), (36.0, 0.0, -0.3)],
        Motion::Celebrates => {
            vec![(15.0, 0.0, 1.0), (30.0, 0.0, -0.3), (44.0, 0.0, -1.0), (60.0, 0.0, 0.4), (72.0, 0.0, -0.3)]
        }
        // It leans to one side, very slowly.
        Motion::Sleeps => vec![(45.0, 0.0, 1.0), (58.0, 0.0, 1.0)],
        Motion::Stuck | Motion::Hatch(_) => Vec::new(),
    };
    let wanted = match motion {
        Motion::Wobble | Motion::Works => 4.0,
        Motion::Shake(Strength::Soft) => 4.5,
        Motion::Sleeps => 5.0,
        Motion::Shake(Strength::Firm) => 7.0,
        _ => 10.0,
    };
    let most = most_turn(egg, wanted);
    let still = if motion == Motion::Wobble { 60.0 } else { 0.0 };
    let whole = |scale: f32| {
        let mut poses = vec![pose(0.0, 0.0, 0.0, 0.0), pose(still, 0.0, 0.0, 0.0)];
        poses.extend(
            rocks.iter().map(|(at, hop, k)| pose(*at, 0.0, hop * scale.signum().max(0.0), k * scale)),
        );
        poses.extend([pose(94.0, 0.0, 0.0, 0.0), pose(100.0, 0.0, 0.0, 0.0)]);
        poses.dedup_by(|a, b| a.at == b.at);
        poses
    };
    if motion == Motion::Stuck {
        // Upside down, on its tip or on whatever is up there, such as horns. And it rocks a little.
        let still = |_: usize, _: &Item, art: &str| art.to_string();
        let (behind, front) = (egg.items(false, still), egg.items(true, still));
        let all = format!("{behind}{}{front}", egg.shell);
        let drawn = Drawing::parse(&egg.picture("", "", &all)).ok();
        let top = drawn.and_then(|d| d.player(100).outline(0.0)).map_or(0.0, |[_, top, ..]| top);
        let up = top + 6.0 - FOOT.1;
        let poses = [(0.0, 177.5), (50.0, 182.5), (100.0, 177.5)].map(|(at, turn)| pose(at, 0.0, up, turn));
        style.moves(&["egg".into()], FOOT, motion.seconds(), "ease-in-out", &poses);
        let inside = format!(r#"<g{}><g id="egg">{all}</g></g>{effect}"#, egg.young());
        let inside = floats(egg, inside, &mut style);
        return egg.picture(&style.done(), "", &inside);
    }
    style.moves(&["egg".into()], FOOT, motion.seconds(), "ease-in-out", &whole(most));
    // What's on it swings after it, a bit too late.
    let behind = egg.items(false, |i, _, art| format!(r#"<g id="i{i}b">{art}</g>"#));
    let front = egg.items(true, |i, _, art| format!(r#"<g id="i{i}f">{art}</g>"#));
    for (i, item) in egg.items.iter().enumerate() {
        let both = [(&behind, 'b'), (&front, 'f')];
        let ids: Vec<_> = both
            .iter()
            .filter(|(art, side)| art.contains(&format!(r#""i{i}{side}""#)))
            .map(|(_, side)| format!("i{i}{side}"))
            .collect();
        let far = whole(-most * 0.55)
            .into_iter()
            .map(|p| Pose { at: if p.at > 0.0 && p.at < 90.0 { p.at + 4.0 } else { p.at }, ..p });
        style.moves(&ids, item.spot.at, motion.seconds(), "ease-in-out", &far.collect::<Vec<_>>());
    }
    let inside = format!(r#"<g{}><g id="egg">{behind}{}{front}</g></g>{effect}"#, egg.young(), egg.shell);
    let inside = floats(egg, inside, &mut style);
    egg.picture(&style.done(), "", &inside)
}

/// A special egg floats, and goes up and down very slowly.
fn floats(egg: &Built, all: String, style: &mut Style) -> String {
    if egg.light.is_some() {
        let poses = [(0.0, 0.0), (50.0, 5.0), (100.0, 0.0)].map(|(at, y)| pose(at, 0.0, y, 0.0));
        style.moves(&["float".into()], FOOT, 7.0, "ease-in-out", &poses);
    }
    egg.lifted(all)
}

/// While it hatches, it comes down to the ground.
fn lands(egg: &Built, all: String, plan: &Hatching, style: &mut Style) -> String {
    if egg.light.is_some() {
        let at = |seconds: f32| seconds / plan.ends * 100.0;
        let down = egg.floats();
        let poses = [(0.0, 0.0), (at(plan.trembles), 0.0), (at(plan.opens), down), (100.0, down)]
            .map(|(at, y)| pose(at, 0.0, y, 0.0));
        style.moves(&["float".into()], FOOT, plan.ends, "ease-in-out", &poses);
    }
    egg.lifted(all)
}

/// How far it can turn on its foot without leaving the picture.
fn most_turn(egg: &Built, wanted: f32) -> f32 {
    let mut turn = wanted;
    while turn > 0.5 {
        let points = || egg.outline.dots().iter().copied().chain(egg.items.iter().flat_map(|i| i.corners));
        let fits = [-turn, turn].into_iter().all(|turn| {
            let [l, _, r, _] = bounds(points().map(|p| around(p, FOOT, turn)));
            l > 0.0 && r < WIDTH
        });
        if fits {
            break;
        }
        turn *= 0.9;
    }
    turn
}

fn around(p: Point, center: Point, degrees: f32) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (x, y) = (p.0 - center.0, p.1 - center.1);
    (center.0 + x * cos - y * sin, center.1 + x * sin + y * cos)
}

/// The effect goes up and down a little, each bit at its own time.
fn float(egg: &Built, motion: Motion, style: &mut Style) -> String {
    let effect = egg.effect(|i, bit| format!(r#"<g id="bit{i}">{bit}</g>"#));
    let seconds = if matches!(motion, Motion::Hatch(_)) { motion.seconds() } else { 4.0 };
    for i in (0..egg.bits.len()).filter(|_| !effect.is_empty()) {
        let far = if i % 2 == 0 { -3.0 } else { 3.0 };
        let poses = [
            pose(0.0, 0.0, 0.0, 0.0),
            pose(25.0, 0.0, far, 0.0),
            pose(75.0, 0.0, -far, 0.0),
            pose(100.0, 0.0, 0.0, 0.0),
        ];
        style.moves(&[format!("bit{i}")], FOOT, seconds, "ease-in-out", &poses);
    }
    if let Motion::Hatch(plan) = motion
        && !effect.is_empty()
    {
        let (open, gone) = (plan.opens / seconds * 100.0, (plan.opens + seconds) / 2.0 / seconds * 100.0);
        style.0 += &format!(
            "#air{{animation:air-o {seconds}s linear infinite}}@keyframes air-o{{0%{{opacity:1}}{open:.1}%{{opacity:1}}{gone:.1}%{{opacity:0}}100%{{opacity:0}}}}"
        );
        return format!(r#"<g id="air">{effect}</g>"#);
    }
    effect
}

/// The lines along which it breaks: one from side to side, and one from its top down to that.
struct Break {
    across: Vec<Point>,
    down: Vec<Point>,
}

impl Break {
    fn new(egg: &Built) -> Self {
        let [left, top, right, bottom] = egg.outline.bounds();
        let (w, h) = (right - left, bottom - top);
        let y = bottom - h * 0.46;
        let across = [
            // Outside of the shell it goes down, so that a hanging tuft isn't cut in two.
            (-0.12, 0.14),
            (0.05, -0.02),
            (0.16, 0.06),
            (0.27, -0.05),
            (0.40, 0.07),
            (0.52, -0.04),
            (0.63, 0.03),
            (0.75, -0.07),
            (0.86, 0.04),
            (0.95, -0.03),
            (1.12, 0.14),
        ];
        let down = [(0.70, -0.1), (0.60, 0.12), (0.71, 0.22), (0.57, 0.33), (0.66, 0.43)];
        let across: Vec<Point> = across.iter().map(|(x, d)| (left + x * w, y + d * h)).collect();
        let mut down: Vec<Point> = down.iter().map(|(x, d)| (left + x * w, top + d * h)).collect();
        down.push(across[6]);
        Self { across, down }
    }

    /// The lower piece, the upper left one, and the upper right one, each as an area that's bigger than it.
    fn areas(&self) -> [Vec<Point>; 3] {
        let (first, last) = (self.across[0], self.across[self.across.len() - 1]);
        let mut low = self.across.clone();
        low.extend([(last.0 + 30.0, HEIGHT + 20.0), (first.0 - 30.0, HEIGHT + 20.0)]);
        let mut left = self.across[..=6].to_vec();
        left.extend(self.down.iter().rev().skip(1));
        left.extend([(self.down[0].0, -40.0), (first.0 - 30.0, -40.0)]);
        let mut right = self.down.clone();
        right.extend(&self.across[7..]);
        right.extend([(last.0 + 30.0, -40.0), (self.down[0].0, -40.0)]);
        [low, left, right]
    }
}

fn is_in(area: &[Point], (x, y): Point) -> bool {
    let mut inside = false;
    for i in 0..area.len() {
        let (a, b) = (area[i], area[(i + 1) % area.len()]);
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

fn line(points: &[Point]) -> String {
    let points: Vec<_> = points.iter().map(|(x, y)| format!("{x:.1} {y:.1}")).collect();
    format!("M{}", points.join("L"))
}

fn hatch(egg: &Built, plan: Hatching, mut style: Style, effect: &str) -> String {
    let seconds = plan.ends;
    // Our player wants percent.
    let at = |seconds: f32| seconds / plan.ends * 100.0;
    let open = at(plan.opens);
    let lines = Break::new(egg);
    let areas = lines.areas();
    let mut defs = format!(r#"<g id="s">{}</g>"#, egg.shell);
    // The things on it are drawn twice: on the whole egg, and on its pieces.
    egg.items(false, |i, _, art| {
        defs += &format!(r#"<g id="n{i}b">{art}</g>"#);
        String::new()
    });
    egg.items(true, |i, _, art| {
        defs += &format!(r#"<g id="n{i}f">{art}</g>"#);
        String::new()
    });
    let behind = |i: usize, _: &Item, _: &str| format!(r##"<use href="#n{i}b"/>"##);
    let front = |i: usize, _: &Item, _: &str| format!(r##"<use href="#n{i}f"/>"##);

    // Somebody knocks from inside, then it rocks, then it trembles, and then it opens.
    let most = most_turn(egg, 8.0);
    let mut poses = vec![pose(0.0, 0.0, 0.0, 0.0)];
    for (i, (knock, k)) in plan.knocks.into_iter().zip(KNOCKS).enumerate() {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        poses.push(pose(at(knock - 0.02), 0.0, 0.0, 0.0));
        for (after, hop, turn) in [(0.05, -6.0, 1.0), (0.13, 0.0, -0.6), (0.21, -1.5, 0.3)] {
            poses.push(pose(at(knock + after), 0.0, hop * k, side * turn * k * most));
        }
        poses.push(pose(at(knock + KNOCK), 0.0, 0.0, 0.0));
    }
    // One swing for each beat of its music, and then four times as fast.
    let swing = |from: f32, to: f32, every: f32, strength: (f32, f32)| {
        let steps = ((to - from) / every).floor().max(1.0) as usize;
        (0..steps).map(move |i| {
            let part = i as f32 / steps as f32;
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let k = strength.0 + (strength.1 - strength.0) * part;
            let hop = if i % 2 == 0 { 0.0 } else { -4.0 * k };
            let moment = at(from + (to - from) * (i as f32 + 0.5) / steps as f32);
            pose(moment, 0.0, hop, side * k * most)
        })
    };
    poses.push(pose(at(plan.rocks - 0.02), 0.0, 0.0, 0.0));
    poses.extend(swing(plan.rocks, plan.trembles, 0.22, (0.5, 0.7)));
    poses.extend(swing(plan.trembles, plan.opens, 0.085, (0.45, 1.0)));
    poses.push(pose(open, 0.0, 0.0, 0.0));
    poses.push(pose(100.0, 0.0, 0.0, 0.0));
    style.moves(&["egg".into()], FOOT, seconds, "ease-in-out", &poses);

    // The cracks grow in three steps, together with the shakes.
    let (across, down) = (&lines.across, &lines.down);
    let more = |p: Point, x: f32, y: f32| (p.0 + x, p.1 + y);
    let steps = [
        vec![down[2..].to_vec(), vec![down[4], more(down[4], -13.0, 5.0)]],
        vec![down[..3].to_vec(), across[4..=8].to_vec(), vec![across[5], more(across[5], -3.0, -14.0)]],
        vec![
            across[..=4].to_vec(),
            across[8..].to_vec(),
            vec![across[7], more(across[7], 6.0, 15.0)],
            vec![across[3], more(across[3], -5.0, 13.0)],
        ],
    ];
    // Before it opens, it's one whole egg.
    let mut whole =
        format!(r##"<g id="whole">{}<use href="#s"/><g clip-path="url(#k)">"##, egg.items(false, behind));
    style.0 += &format!(
        "#whole{{animation:whole-o {seconds}s linear infinite}}@keyframes whole-o{{0%{{opacity:1}}{open:.2}%{{opacity:1}}{:.2}%{{opacity:0}}100%{{opacity:0}}}}",
        open + 0.1
    );
    for (i, (step, from)) in steps.iter().zip([plan.knocks[1], plan.rocks, plan.trembles]).enumerate() {
        let d: String = step.iter().map(|l| line(l)).collect();
        whole += &format!(
            r##"<g id="c{i}" opacity="0"><path fill="none" stroke="#fff" stroke-width="3" opacity="0.55" transform="translate(1.8 2.6)" d="{d}"/><path fill="none" stroke="{}" stroke-width="3.8" stroke-linejoin="round" stroke-linecap="round" d="{d}"/></g>"##,
            egg.line
        );
        style.shows(&format!("c{i}"), seconds, at(from + 0.04), open);
    }
    whole += &format!("</g>{}</g>", egg.items(true, front));

    let mut pieces = Vec::new();
    for (i, area) in areas.iter().enumerate() {
        defs += &format!(r#"<clipPath id="a{i}"><path d="{}Z"/></clipPath>"#, line(area));
        let here = |item: &Item| {
            is_in(area, item.spot.at) || (i == 0 && !areas.iter().any(|a| is_in(a, item.spot.at)))
        };
        let own = |i: usize, item: &Item, side: char| {
            if here(item) { format!(r##"<use href="#n{i}{side}"/>"##) } else { String::new() }
        };
        // The edge where it broke gets an outline too, cut out with the shell.
        let edge = format!(
            r##"<g clip-path="url(#k)"><path fill="none" stroke="{}" stroke-width="7" stroke-linejoin="round" d="{}Z"/></g>"##,
            egg.line,
            line(area)
        );
        let art = format!(
            r##"{}<g clip-path="url(#a{i})"><use href="#s"/>{edge}</g>{}"##,
            egg.items(false, |i, item, _| own(i, item, 'b')),
            egg.items(true, |i, item, _| own(i, item, 'f'))
        );
        let dots = egg.outline.dots().iter().copied().filter(|p| is_in(area, *p));
        let cut = area.iter().copied().filter(|p| egg.outline.touches(*p, 1.0));
        let corners = egg.items.iter().filter(|item| here(item)).flat_map(|item| item.corners);
        let points: Vec<Point> = dots.chain(cut).chain(corners).collect();
        let id = format!("piece{i}");
        let mut is_in_the_way = false;
        if i == 0 {
            // The lower half is pushed down once, and rocks until it's still.
            let after = |seconds: f32| at(plan.opens + seconds).min(99.0);
            let poses = [
                pose(0.0, 0.0, 0.0, 0.0),
                pose(open, 0.0, 0.0, 0.0),
                pose(after(0.1), 0.0, 1.5, -3.0),
                pose(after(0.25), 0.0, 0.0, 3.0),
                pose(after(0.4), 0.0, 0.0, -1.5),
                pose(after(0.55), 0.0, 0.0, 0.0),
                pose(100.0, 0.0, 0.0, 0.0),
            ];
            style.moves(std::slice::from_ref(&id), FOOT, seconds, "ease-in-out", &poses);
        } else {
            let (center, poses) = fall(egg, &points, i == 1, &plan);
            // A piece that has no room next to the lower one would hide who comes out, so it fades away.
            let [left, _, right, _] = egg.outline.bounds();
            is_in_the_way = poses.last().is_some_and(|p| p.x.abs() < (right - left) * 0.42);
            style.moves(std::slice::from_ref(&id), center, seconds, "linear", &poses);
        }
        let piece = format!(r#"<g id="{id}">{art}</g>"#);
        if is_in_the_way {
            style.0 += &format!(
                "#{id}-in{{animation:{id}-o {seconds}s linear infinite}}@keyframes {id}-o{{0%{{opacity:1}}{}%{{opacity:1}}{}%{{opacity:0}}100%{{opacity:0}}}}",
                at(plan.opens + (plan.lands - plan.opens) * 0.55),
                at(plan.opens + (plan.lands - plan.opens) * 0.95)
            );
            pieces.push(format!(r#"<g id="{id}-in">{piece}</g>"#));
        } else {
            pieces.push(piece);
        }
    }
    // The dark inside of the lower half, seen from above.
    let y = across[1].1;
    let (l, r) = egg.outline.sides_at(y);
    let bowl = format!(
        r#"<ellipse cx="{:.1}" cy="{y:.1}" rx="{:.1}" ry="{:.1}" fill="{}" stroke="{}" stroke-width="6"/>"#,
        (l + r) / 2.0,
        (r - l) / 2.0,
        (r - l) * 0.1,
        egg.inner,
        egg.line
    );
    style.shows("broken", seconds, open, 99.8);
    // The shell goes away once the pieces lie still.
    let goes = at((plan.lands + (plan.lands - plan.opens) * 0.3).max(plan.ends - 0.35)).min(98.0);
    style.0 += &format!(
        "#all{{animation:all-o {seconds}s linear infinite}}@keyframes all-o{{0%{{opacity:1}}{goes:.1}%{{opacity:1}}99.5%{{opacity:0}}100%{{opacity:0}}}}"
    );
    // The bowl belongs to the lower piece and moves with it.
    let low = pieces[0].replacen('>', &format!(">{bowl}"), 1);
    let inside = format!(
        r#"<g id="all"><g{}><g id="egg">{whole}<g id="broken" opacity="0">{}{}{low}</g></g></g></g>{effect}"#,
        egg.young(),
        pieces[2],
        pieces[1]
    );
    let inside = lands(egg, inside, &plan, &mut style);
    egg.picture(&style.done(), &defs, &inside)
}

/// How an upper piece jumps up, turns over and lands behind the lower one, all inside of the picture.
fn fall(egg: &Built, points: &[Point], to_left: bool, plan: &Hatching) -> (Point, Vec<Pose>) {
    let [l, t, r, b] = bounds(points.iter().copied());
    let center = ((l + r) / 2.0, (t + b) / 2.0);
    let side = if to_left { -1.0 } else { 1.0 };
    let [left, _, right, _] = egg.outline.bounds();
    let far = (right - left) * 0.8 * side;
    let end = 112.0 * side;
    let (open, falls) = (plan.opens / plan.ends * 100.0, (plan.lands - plan.opens) / plan.ends * 100.0);
    let mut poses = vec![pose(0.0, 0.0, 0.0, 0.0), pose(open, 0.0, 0.0, 0.0)];
    let steps = 7;
    let mut size = 1.0f32;
    // The tufts and the outline need some room too.
    let edge = 7.0 + egg.tufts * 1.6;
    // Turns it, and makes it a bit smaller if it wouldn't fit into the picture anymore.
    let mut fell = |turn: f32| {
        let [l, t, r, b] = bounds(points.iter().map(|p| around(*p, center, turn)));
        size = size.min((WIDTH - 2.0 * edge) / (r - l));
        let smaller = |n: f32, middle: f32| middle + (n - middle) * size;
        let area = [smaller(l, center.0), smaller(t, center.1), smaller(r, center.0), smaller(b, center.1)];
        (area, size)
    };
    let mut poses_at = |at: f32, x: f32, y: f32, turn: f32| {
        let ([l, t, r, b], size) = fell(turn);
        // Back into the picture, and on the ground.
        let x = x.max(edge - l).min(WIDTH - edge - r);
        let y = y.max(edge - t).min(FOOT.1 + 3.0 - egg.tufts * 1.6 - b);
        Pose { at, x, y, turn, size }
    };
    let ground = 200.0;
    for i in 1..=steps {
        let u = i as f32 / steps as f32;
        // Up a little first, and then down faster and faster.
        let y = ground * u * u - 104.0 * u * (1.0 - u) * (1.0 - u);
        poses.push(poses_at(open + falls * u, far * u, y, end * u.powf(1.3)));
    }
    let bounce = poses_at(open + falls * 1.15, far, ground, end - 9.0 * side);
    poses.push(Pose { y: bounce.y - 3.0, ..bounce });
    let last = poses_at((open + falls * 1.3).min(99.9), far, ground, end);
    poses.extend([last, Pose { at: 100.0, ..last }]);
    (center, poses)
}
