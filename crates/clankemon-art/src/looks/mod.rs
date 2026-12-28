//! What makes one clankemon look different from the others of its kind: rare colors, and rare traits.
//!
//! All of it is put into the drawing before it's played: other colors, another shape, and small drawings
//! that hang on its head, its face or its hand. So it moves along by itself.

use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, LazyLock},
};

use anyhow::{Context as _, Result};
use clankemon_svg::{Drawing, attach, skia::Transform};
use serde::Deserialize;

pub mod body;
pub mod colors;
pub mod head;
pub mod holo;
pub mod places;
pub mod skin;

pub use colors::Colors;
pub use places::Places;

use body::Body;
use skin::{Skin, Surface};

use crate::{Form, GROUND, Move, Pack};

/// How one clankemon looks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Look {
    pub has_rare_colors: bool,
    /// Its dream came true, so it shimmers. [`holo::shine`] paints that over each picture.
    pub is_holo: bool,
    /// The ids of its rare traits.
    pub traits: Vec<String>,
}

/// Everything that you see of a trait. In `data/looks.toml`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Trait {
    colors: Option<Colors>,
    shape: Shape,
    /// A rule that paints all of it. What it does is in [`skin`].
    surface: Option<Surface>,
    /// How much bigger the head is.
    big_head: Option<f32>,
    /// 1 is solid.
    solid: Option<f32>,
    /// A second, pale one floats behind it.
    haunted: bool,
    /// The names of drawings in `data/props`.
    head: Option<String>,
    face: Option<String>,
    neck: Option<String>,
    hand: Option<String>,
    /// Next to it on the ground.
    beside: Option<String>,
    /// Over its head. It doesn't move along.
    above: Option<String>,
    /// Around its feet, in front of it.
    ground: Option<String>,
    /// The same, but behind its feet.
    below: Option<String>,
    /// Behind it.
    behind: Option<String>,
    /// Hangs from its neck, over its back and behind it.
    cape: Option<String>,
    /// At the end of its tail.
    tail: Option<String>,
    /// Where there's room on its body, with the largest place first.
    #[serde(rename = "on-body")]
    on_body: Vec<String>,
    /// A roller skate below each foot.
    skates: bool,
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Shape {
    wide: f32,
    high: f32,
    /// In degrees.
    leans: f32,
    /// How much of its own height it's above the ground.
    floats: f32,
    looks_away: bool,
    upside_down: bool,
}

impl Default for Shape {
    fn default() -> Self {
        Self { wide: 1.0, high: 1.0, leans: 0.0, floats: 0.0, looks_away: false, upside_down: false }
    }
}

static TRAITS: LazyLock<HashMap<String, Trait>> =
    LazyLock::new(|| toml::from_str(include_str!("../../data/looks.toml")).expect("a test reads this file"));
static RARE: LazyLock<HashMap<String, Colors>> = LazyLock::new(|| {
    toml::from_str(include_str!("../../data/rare-colors.toml")).expect("a test reads this file")
});

include!(concat!(env!("OUT_DIR"), "/props.rs"));

impl Colors {
    /// Everything that changes the colors of this one: its rare ones first, then its traits.
    pub fn of(id: &str, look: &Look) -> Vec<&'static Self> {
        let rare = look.has_rare_colors.then(|| RARE.get(id)).flatten();
        rare.into_iter().chain(look.traits_of(id).iter().filter_map(|t| t.colors.as_ref())).collect()
    }
}

/// A drawing with everything on it. It can need more room than the one without.
pub struct Dressed {
    pub svg: String,
    /// Left, top, width and height, like [`Pack::frame`].
    pub frame: [f32; 4],
    pub skin: Option<Arc<Skin>>,
}

impl Dressed {
    pub fn drawing(&self) -> Result<Drawing> {
        Drawing::with_skin(&self.svg, self.skin.clone().map(|skin| skin as _))
    }
}

impl Pack {
    pub fn dressed(&self, id: &str, form: Form, does: Move, look: &Look) -> Result<Dressed> {
        let mut svg = self.svg(id, form, does)?;
        let mut frame = self.frame(id, form)?;
        if !look.has_rare_colors && look.traits.is_empty() {
            return Ok(Dressed { svg, frame, skin: None });
        }
        let traits = look.traits_of(id);
        let changes = Colors::of(id, look);
        for colors in &changes {
            svg = colors.paint(&svg);
        }
        let places = Places::of(id, form)?;
        let needs_body = |t: &Trait| {
            t.surface.is_some()
                || t.big_head.is_some()
                || t.tail.is_some()
                || !t.on_body.is_empty()
                || t.skates
        };
        let body = if traits.iter().any(|t| needs_body(t)) { Some(Body::of(id, form)?) } else { None };
        let mut skin = None;
        let mut main = [160; 3];
        if let Some(body) = body {
            main = colors::parse(&body.color).map_or(main, |(rgb, _)| rgb);
            main = changes.iter().fold(main, |rgb, colors| colors.change(rgb));
            for (i, t) in traits.iter().enumerate() {
                svg = t.on_parts(&svg, &format!("trait-{i}"), body, (&places, main), &mut frame)?;
            }
            let surfaces: Vec<_> = traits.iter().filter_map(|t| t.surface).collect();
            if surfaces.contains(&Surface::GhostCostume) {
                // A sheet is wider than what's below it, also when it jumps.
                let more = (GROUND - places.body[1]) * 0.09;
                frame = [frame[0] - more, frame[1] - more, frame[2] + 2.0 * more, frame[3] + more];
            }
            if !surfaces.is_empty() {
                let document = roxmltree::Document::parse(&svg)?;
                let face = document.descendants().find(|n| n.attribute("id") == Some(&*body.face));
                let face = to_sheet(face.context("its face is gone")?);
                skin = Some(Arc::new(Skin::new(form, surfaces, body, (places.body, face), main)));
            }
        }
        // How much room only the things on it need.
        let mut worn = [frame[0] + frame[2] / 2.0, GROUND, 0.0, 0.0];
        for (i, t) in traits.iter().enumerate() {
            let spots =
                [(Spot::Neck, &t.neck), (Spot::Face, &t.face), (Spot::Head, &t.head), (Spot::Hand, &t.hand)];
            for (spot, name) in spots {
                let Some(name) = name else { continue };
                let prop = Prop::get(name)?;
                svg = spot.put(&svg, &format!("trait-{i}-{name}"), &prop, &places, form, &mut worn)?;
            }
        }
        for (i, cape) in traits.iter().enumerate().filter_map(|(i, t)| Some((i, t.cape.as_ref()?))) {
            let [x, y] = places.chin();
            // All of them look to the left. It's as long as its back, and almost reaches the ground.
            let (back, high) = (places.body[2] - x, GROUND - y);
            let all_high = GROUND - places.body[1];
            // Behind a long one you wouldn't see it, so there it flies.
            let flies = back > high * 1.4;
            let (wide, high, turn) = match flies {
                true => ((back * 1.1).min(all_high * 1.7), (all_high * 0.55).min(high * 1.15), 32.0f32),
                false => ((back * 1.12).clamp(high * 0.55, high * 1.7), high, 0.0),
            };
            let (sin, cos) = turn.to_radians().sin_cos();
            let right = x + wide * 1.08 * cos + high * sin;
            worn[0] = worn[0].min(frame[0] * 2.0 + frame[2] - right);
            worn[2] = (frame[0] + frame[2] / 2.0 - worn[0]) * 2.0;
            worn[1] = worn[1].min(y - wide * sin - high * 0.18);
            let document = roxmltree::Document::parse(&svg)?;
            let all = all_of(&svg, form);
            let all = document.descendants().find(|n| n.attribute("id") == Some(&*all));
            let start = all.and_then(|n| n.first_child()).context("the drawing is empty")?.range().start;
            let at = format!("translate({x} {y}) rotate({}) scale({} {})", -turn, wide / 100.0, high / 100.0);
            // It isn't called a trait, so that a sheet covers it too.
            svg = insert(&svg, start, &format!("cape-{i}"), &at, Prop::get(cape)?.svg)?;
        }
        let up = (frame[1] - worn[1]).max(0.0);
        let more = (frame[0] - worn[0]).max(0.0);
        frame = [
            frame[0] - more,
            frame[1] - up,
            frame[2] + 2.0 * more,
            frame[3].max(worn[1] + worn[3] - frame[1]) + up,
        ];
        if let (Some(body), Some(much)) = (body, traits.iter().find_map(|t| t.big_head)) {
            // A hat on it grows too.
            svg = grow_head(&svg, form, body, (much, worn[1]), &mut frame)?;
        }
        let around = Around::new(&frame, &places);
        for (i, t) in traits.iter().enumerate() {
            if t.haunted {
                svg = haunt(&svg, form, around.wide())?;
            }
            if t.shape.is_changed() {
                svg = wrap(&svg, form, &t.shape.transform(&around, &mut frame))?;
            }
            if let Some(solid) = t.solid {
                let part = format!("id=\"{}\"", all_of(&svg, form));
                svg = svg.replacen(&part, &format!("opacity=\"{solid}\" {part}"), 1);
            }
            let spots = [
                (&t.behind, around.middle(), true),
                (&t.below, around.feet(), true),
                (&t.ground, around.feet(), false),
                (&t.beside, around.beside(), false),
                (&t.above, around.above(), false),
            ];
            for (name, at, is_behind) in spots {
                let Some(name) = name else { continue };
                let prop = Prop::get(name)?;
                prop.make_room(&mut frame, at);
                svg = add(&svg, &format!("trait-{i}-{name}"), &in_paint(prop.svg, main), at, is_behind)?;
            }
        }
        let [left, top, width, height] = frame;
        let start = svg.find("viewBox=\"").context("the drawing has no viewBox")? + 9;
        let end = start + svg[start..].find('"').context("the drawing has no viewBox")?;
        svg.replace_range(start..end, &format!("{left} {top} {width} {height}"));
        Ok(Dressed { svg, frame, skin })
    }
}

impl Trait {
    /// Everything that hangs on a place that we measured. Whoever doesn't have such a place goes without it.
    fn on_parts(
        &self,
        svg: &str,
        name: &str,
        body: &Body,
        (places, main): (&Places, [u8; 3]),
        frame: &mut [f32; 4],
    ) -> Result<String> {
        let mut svg = svg.to_string();
        let high = GROUND - places.body[1];
        let [left, top, right, bottom] = body.head.map(|x| x as f32);
        let is_on_head = |[x, y]: [f32; 2]| (left..right).contains(&x) && (top..bottom).contains(&y);
        // Only the first one can be on a head, if there's nothing else. Two would be too much.
        let rooms = body.room.iter().enumerate().filter(|(i, room)| *i == 0 || !is_on_head(room.at));
        for (prop, (_, room)) in self.on_body.iter().zip(rooms) {
            let found = Prop::get(prop)?;
            // It never covers more of a big one than a real sticker would.
            let scale = (room.radius * 1.05).min(high * 0.16) / 50.0;
            svg = hang(
                &svg,
                &room.part,
                &format!("{name}-{prop}"),
                room.at,
                scale,
                &in_paint(found.svg, main),
            )?;
        }
        if let (Some(prop), Some(tail)) = (&self.tail, &body.tail) {
            let (found, scale) = (Prop::get(prop)?, high * 0.0033);
            found.make_room(frame, [tail.at[0], tail.at[1], scale]);
            svg = hang(&svg, &tail.part, &format!("{name}-{prop}"), tail.at, scale, found.svg)?;
        }
        if self.skates {
            for (i, foot) in body.feet.iter().enumerate() {
                let skate = skate(foot.wide, high * SKATE);
                svg = hang(&svg, &foot.part, &format!("{name}-skate{i}"), foot.at, 1.0, &skate)?;
            }
        }
        Ok(svg)
    }
}

/// What drips off somebody has their color. In the drawing of it, there are two others in its place.
fn in_paint(prop: &str, main: [u8; 3]) -> String {
    let hex = |[r, g, b]: [u8; 3]| format!("#{r:02x}{g:02x}{b:02x}");
    let [light, colorful, hue] = colors::to_oklch(main);
    let of = |more: f32| hex(colors::from_oklch([(light + more).clamp(0.2, 0.93), colorful * 1.25, hue]));
    prop.replace("#c0ffee", &of(0.03)).replace("#c0ffe0", &of(-0.14))
}

/// How high a roller skate is, compared with who's on it.
const SKATE: f32 = 0.062;

/// The plate below one foot, with its wheels. All wheels have the same size, so a long foot has more of them.
fn skate(wide: f32, high: f32) -> String {
    let radius = high * 0.36;
    let half = (wide * 0.46).max(radius * 1.4);
    let count = ((half * 2.0 / (radius * 2.6)).floor() as usize).clamp(2, 4);
    let line = (high * 0.13).max(1.8);
    let mut wheels = String::new();
    for i in 0..count {
        let x = -half + radius * 0.9 + (2.0 * half - radius * 1.8) * i as f32 / (count - 1) as f32;
        wheels += &format!(
            r##"<circle cx="{x}" cy="{}" r="{radius}" fill="#ffc23d" stroke="#2a2438" stroke-width="{line}"/><circle cx="{x}" cy="{}" r="{}" fill="#fff4d6"/>"##,
            high - radius - line * 0.5,
            high - radius - line * 0.5,
            radius * 0.36,
        );
    }
    let (top, deep) = (-high * 0.2, high * 0.42);
    format!(
        r##"<svg>{wheels}<path d="M{} {top}H{}Q{} {deep} {} {deep}H{}Q{} {deep} {} {top}Z" fill="#d9344b" stroke="#2a2438" stroke-width="{line}" stroke-linejoin="round"/></svg>"##,
        -half,
        half,
        half,
        half * 0.86,
        -half * 0.86,
        -half,
        -half,
    )
}

/// From the units inside of a part to the sheet, while nothing moves. Most parts have the same units.
fn to_sheet(part: roxmltree::Node) -> Transform {
    part.ancestors().filter_map(|n| n.attribute("transform")).fold(Transform::identity(), |inside, text| {
        inside.post_concat(text.split(')').fold(Transform::identity(), |all, step| {
            let Some((name, numbers)) = step.split_once('(') else { return all };
            let numbers = numbers.split([' ', ',']).filter_map(|x| x.parse().ok());
            let n: Vec<f32> = numbers.collect();
            let at = |i: usize, or: f32| n.get(i).copied().unwrap_or(or);
            all.pre_concat(match name.trim_matches([' ', ',']) {
                "translate" => Transform::from_translate(at(0, 0.0), at(1, 0.0)),
                "scale" => Transform::from_scale(at(0, 1.0), at(1, at(0, 1.0))),
                "rotate" => Transform::from_rotate_at(at(0, 0.0), at(1, 0.0), at(2, 0.0)),
                _ => Transform::identity(),
            })
        }))
    })
}

fn matrix(t: Transform) -> String {
    format!("matrix({} {} {} {} {} {})", t.sx, t.ky, t.kx, t.sy, t.tx, t.ty)
}

/// Some drawings give a whole group its outline. What's put on them has its own, or none.
const OWN_LINES: &str = r##"fill="#000" fill-rule="nonzero" fill-opacity="1" stroke="none" stroke-width="1" stroke-opacity="1" stroke-linejoin="miter" stroke-linecap="butt" stroke-miterlimit="4" stroke-dasharray="none" stroke-dashoffset="0""##;

/// Everything that's put on, next to or behind a drawing gets into it here.
fn insert(svg: &str, at: usize, name: &str, transform: &str, prop: &str) -> Result<String> {
    let slot = format!(r#"<g id="{name}" transform="{transform}" {OWN_LINES}></g>"#);
    attach(&[&svg[..at], &slot, &svg[at..]].concat(), name, name, prop)
}

/// Puts a drawing into a part, in front of everything there. The place is on the sheet.
fn hang(svg: &str, part: &str, name: &str, [x, y]: [f32; 2], scale: f32, prop: &str) -> Result<String> {
    let document = roxmltree::Document::parse(svg)?;
    let part =
        document.descendants().find(|n| n.attribute("id") == Some(part)).context("this part is gone")?;
    // A single shape can't have anything in it, so it's the group around it.
    let is_group = |n: &roxmltree::Node| n.tag_name().name() == "g" && n.has_children();
    let part = part.ancestors().find(is_group).context("this part is alone")?;
    let end = part.last_child().context("this part is empty")?.range().end;
    let there = Transform::from_translate(x, y).pre_scale(scale, scale);
    let back = to_sheet(part).invert().context("this part has no size")?;
    insert(svg, end, name, &matrix(back.pre_concat(there)), prop)
}

/// Makes the head bigger, around the place where it turns. So it stays on its neck.
/// `hat` is how high the things on it go.
fn grow_head(
    svg: &str,
    form: Form,
    body: &Body,
    (much, hat): (f32, f32),
    frame: &mut [f32; 4],
) -> Result<String> {
    let Some(neck) = body.neck else { return Ok(svg.into()) };
    let [x, y] = neck.map(|x| x as f32);
    // A baby is half a head already.
    let much = if form == Form::Baby { 1.0 + (much - 1.0) * 0.62 } else { much };
    let [left, top, right, bottom] = body.head.map(|x| x as f32);
    let top = top.min(hat);
    // A head that hangs down would sink into the ground.
    let lowest = y + (bottom - y) * much;
    let lift = (lowest - GROUND).max(0.0);
    let grown = [x + (left - x) * much, y + (top - y) * much - lift, x + (right - x) * much];
    // The same on both sides, so that its feet stay in the middle.
    let more = (frame[0] - grown[0]).max(grown[2] - frame[0] - frame[2]).max(0.0);
    let up = (frame[1] - grown[1]).max(0.0);
    *frame = [frame[0] - more, frame[1] - up, frame[2] + 2.0 * more, frame[3] + up];
    let document = roxmltree::Document::parse(svg)?;
    let name = format!("{}-head", form.file());
    let head =
        document.descendants().find(|n| n.attribute("id") == Some(&*name)).context("it has no head")?;
    let (first, last) = (head.first_child().context("no head")?, head.last_child().context("no head")?);
    let (start, end) = (first.range().start, last.range().end);
    let bigger = Transform::from_translate(x - x * much, y - y * much - lift).pre_scale(much, much);
    let inside = to_sheet(head);
    let back = inside.invert().context("its head has no size")?;
    let transform = matrix(back.pre_concat(bigger).pre_concat(inside));
    Ok([&svg[..start], &format!(r#"<g transform="{transform}">"#), &svg[start..end], "</g>", &svg[end..]]
        .concat())
}

impl Look {
    /// The traits that change how it looks.
    pub fn known() -> impl Iterator<Item = &'static str> {
        TRAITS.keys().map(String::as_str)
    }

    /// In the demo, you can choose socks for a snake. An id that we don't have anymore is nothing either.
    fn traits_of(&self, id: &str) -> Vec<&'static Trait> {
        let species = clankemon_core::Species::from(id.to_string());
        let fits = |t: &&String| clankemon_core::Trait::get(t).is_some_and(|t| t.fits(&species));
        self.traits.iter().filter(fits).filter_map(|t| TRAITS.get(t)).collect()
    }
}

/// A small drawing, and how much room it needs: left, top, right and bottom.
struct Prop {
    svg: &'static str,
    room: [f32; 4],
}

impl Prop {
    fn get(name: &str) -> Result<Self> {
        let found = PROPS.iter().find(|(n, ..)| *n == name);
        let (_, svg, room) = found.with_context(|| format!("there's no data/props/{name}.svg"))?;
        Ok(Self { svg, room: *room })
    }

    /// Makes the picture big enough. The same on both sides, so that its feet stay in the middle.
    fn make_room(&self, frame: &mut [f32; 4], [x, y, scale]: [f32; 3]) {
        let [left, top, right, bottom] = self.room;
        let more = (frame[0] - (x + left * scale)).max(x + right * scale - (frame[0] + frame[2])).max(0.0);
        (frame[0], frame[2]) = (frame[0] - more, frame[2] + 2.0 * more);
        let up = (frame[1] - (y + top * scale)).max(0.0);
        let down = (y + bottom * scale - (frame[1] + frame[3])).max(0.0);
        (frame[1], frame[3]) = (frame[1] - up, frame[3] + up + down);
    }
}

/// What has to cover the eyes sits in their middle, and is a bit wider than both. The place on the face is
/// between them, and when a head is turned, that's not the middle.
const ON_EYES: [&str; 1] = ["sunglasses"];

/// What a prop hangs on. In the drawing of a prop, that point is 0, 0, and 100 is the width of the head. For
/// one on the face, it's the width of both eyes.
#[derive(Clone, Copy)]
enum Spot {
    Head,
    Face,
    Neck,
    Hand,
}

impl Spot {
    fn put(
        self,
        svg: &str,
        name: &str,
        prop: &Prop,
        places: &Places,
        form: Form,
        frame: &mut [f32; 4],
    ) -> Result<String> {
        let head = places.head_width();
        let (mark, at, wide) = match self {
            Self::Head => ("head", places.head, head),
            Self::Face if ON_EYES.contains(&name) => {
                let [left, top, wide, high] = places.eyes;
                ("face", [left + wide / 2.0, top + high / 2.0], places.eyes_width() * 1.12)
            }
            Self::Face => ("face", places.face, places.eyes_width()),
            Self::Neck => ("head", places.chin(), head),
            Self::Hand => ("hand", [0.0; 2], head),
        };
        // Behind the last child of the part with the marked point, so it's in front of everything there.
        let mark = format!("id=\"{}-place-{mark}\"", form.file());
        let document = roxmltree::Document::parse(svg)?;
        let found = svg.find(&mark).context("the drawing has no such place")?;
        let point = document
            .descendants()
            .find(|n| n.is_element() && n.range().contains(&found) && !n.has_children());
        let point = point.context("the drawing has no such place")?;
        let at = match self {
            Self::Hand => {
                ["cx", "cy"].map(|n| point.attribute(n).and_then(|x| x.parse().ok()).unwrap_or(0.0))
            }
            _ => at,
        };
        let high = GROUND - places.body[1];
        // A paw on the ground can't hold anything. It lies in front of it then, and in front of all the rest.
        let is_on_ground = matches!(self, Self::Hand) && at[1] > GROUND - high * 0.2;
        let part = match is_on_ground {
            true => document.descendants().find(|n| n.attribute("id") == Some(all_of(svg, form).as_str())),
            false => point.parent(),
        };
        let part = part.context("the place is alone")?;
        let end = part.last_child().map_or(point.range().end, |last| last.range().end);
        let [x, y] = at;
        let wide = if matches!(self, Self::Hand) { wide.max(high * 0.28) } else { wide };
        // A baby has a big head. With a hat of that size, you'd only see the hat.
        let scale = wide / 100.0 * if matches!(self, Self::Head) && form == Form::Baby { 0.85 } else { 1.0 };
        prop.make_room(frame, [x, y, scale]);
        insert(svg, end, name, &format!("translate({x} {y}) scale({scale})"), prop.svg)
    }
}

/// The room around the whole form.
struct Around {
    left: f32,
    top: f32,
    right: f32,
}

impl Around {
    fn new(frame: &[f32; 4], places: &Places) -> Self {
        let [left, top, right] = places.body;
        Self { left: left.max(frame[0]), top: top.max(frame[1]), right }
    }

    fn center(&self) -> f32 {
        (self.left + self.right) / 2.0
    }

    /// 100 is its own width, but it doesn't get too big for a long one.
    fn wide(&self) -> f32 {
        (self.right - self.left).min((GROUND - self.top) * 1.3) / 100.0
    }

    /// Each of these is a point, and how big 1 is there.
    fn feet(&self) -> [f32; 3] {
        [self.center(), GROUND, self.wide()]
    }

    fn middle(&self) -> [f32; 3] {
        [self.center(), (GROUND + self.top) / 2.0, self.wide()]
    }

    fn beside(&self) -> [f32; 3] {
        let scale = (self.wide() * 0.42).max(0.7);
        [self.right + 46.0 * scale, GROUND, scale]
    }

    fn above(&self) -> [f32; 3] {
        [self.center(), self.top - 4.0 * self.wide(), self.wide()]
    }
}

impl Shape {
    fn is_changed(&self) -> bool {
        self.wide != 1.0
            || self.high != 1.0
            || self.leans != 0.0
            || self.floats != 0.0
            || self.looks_away
            || self.upside_down
    }

    /// Around its feet. Makes the frame big enough, and the same on both sides, so its feet stay in the middle.
    fn transform(&self, around: &Around, frame: &mut [f32; 4]) -> String {
        let x = around.center();
        let high = GROUND - around.top;
        let up = self.floats * high + if self.upside_down { high } else { 0.0 };
        let wide = if self.looks_away { -self.wide } else { self.wide };
        let tall = if self.upside_down { -self.high } else { self.high };
        let half = (x - frame[0]).max(frame[0] + frame[2] - x) * self.wide
            + self.leans.to_radians().sin().abs() * high;
        let above = (GROUND - frame[1]) * self.high + self.floats * high;
        let below = frame[1] + frame[3] - GROUND;
        *frame = [x - half, GROUND - above, half * 2.0, above + below];
        format!(
            "translate({x} {}) rotate({}) scale({wide} {tall}) translate({} -{GROUND})",
            GROUND - up,
            self.leans,
            -x
        )
    }
}

/// The id of the group with everything in it. The first few drawings don't have an extra one for that.
fn all_of(svg: &str, form: Form) -> String {
    let all = format!("{}-all", form.file());
    if svg.contains(&format!("id=\"{all}\"")) { all } else { form.file().into() }
}

/// Where the group with the whole form is.
fn whole(svg: &str, form: Form) -> Result<Range<usize>> {
    let document = roxmltree::Document::parse(svg)?;
    let form = document.descendants().find(|n| n.has_tag_name("g") && n.attribute("id") == Some(form.file()));
    Ok(form.context("the drawing has no form")?.range())
}

/// Puts a group around the whole form.
fn wrap(svg: &str, form: Form, transform: &str) -> Result<String> {
    let Range { start, end } = whole(svg, form)?;
    Ok([&svg[..start], &format!(r#"<g transform="{transform}">"#), &svg[start..end], "</g>", &svg[end..]]
        .concat())
}

/// Adds something that doesn't belong to any part of it.
fn add(svg: &str, name: &str, prop: &str, [x, y, scale]: [f32; 3], is_behind: bool) -> Result<String> {
    let at = match is_behind {
        true => svg.find('>').context("the drawing has no start")? + 1,
        false => svg.rfind("<style>").context("the drawing has no movement")?,
    };
    insert(svg, at, name, &format!("translate({x} {y}) scale({scale})"), prop)
}

/// A pale copy of it, that floats behind it.
fn haunt(svg: &str, form: Form, wide: f32) -> Result<String> {
    let start = whole(svg, form)?.start;
    let link = format!(
        r##"<g opacity="0.3" transform="translate({} {})"><use href="#{}"/></g>"##,
        wide * 16.0,
        wide * -9.0,
        form.file()
    );
    Ok([&svg[..start], &link, &svg[start..]].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_of_a_trait_exists() {
        for (id, t) in TRAITS.iter() {
            let props =
                [&t.head, &t.face, &t.neck, &t.hand, &t.beside, &t.above, &t.ground, &t.below, &t.behind];
            for name in props.into_iter().flatten().chain(&t.cape).chain(&t.tail).chain(&t.on_body) {
                assert!(Prop::get(name).is_ok(), "{id} needs data/props/{name}.svg");
            }
        }
    }

    #[test]
    fn everybody_has_rare_colors_also_the_children() {
        let pack = Pack::get();
        let plain = Look::default();
        let rare = Look { has_rare_colors: true, ..Look::default() };
        for id in pack.ids() {
            assert!(RARE.contains_key(id), "{id} needs a line in data/rare-colors.toml");
            // The id that the program asks with. It always has the parents in the same order.
            let species = clankemon_core::Species::from(id.to_string()).to_string();
            assert_eq!(species, id, "a child in rare colors would look like any other");
            for form in Form::ALL {
                let dressed =
                    |look| pack.dressed(id, form, Move::Idle, look).unwrap_or_else(|e| panic!("{e:#}"));
                assert_ne!(dressed(&plain).svg, dressed(&rare).svg, "{id} {form:?} looks the same");
            }
        }
        for id in RARE.keys() {
            assert!(pack.has(id), "{id} is in data/rare-colors.toml, but it isn't drawn");
        }
    }

    #[test]
    fn every_drawing_can_be_bigger_and_haunted() {
        let pack = Pack::get();
        for kind in pack.kinds(&clankemon_core::Catalog::new(vec![]).categories).unwrap() {
            for form in Form::ALL {
                let svg = pack.dressed(&kind.id, form, Move::Idle, &Look::default()).unwrap().svg;
                wrap(&svg, form, "scale(2)").unwrap_or_else(|e| panic!("{} {form:?}: {e:#}", kind.id));
                haunt(&svg, form, 1.0).unwrap();
            }
        }
    }

    /// Also the ones that nobody gets yet can be chosen in the demo, but they change nothing.
    #[test]
    fn every_trait_works_on_everybody_who_can_have_it() {
        let pack = Pack::get();
        let changes = |t: &&clankemon_core::Trait| !t.is_later;
        let traits: Vec<_> = clankemon_core::Trait::all().iter().filter(changes).collect();
        for (i, id) in pack.ids().into_iter().enumerate() {
            let species = clankemon_core::Species::from(id.to_string());
            for (j, form) in Form::ALL.into_iter().enumerate() {
                assert!(body::Body::of(id, form).is_ok(), "{id} {form:?} isn't in data/bodies.toml");
                // Not all of them on everybody, or it would take minutes. Those that need the body are the ones that can break.
                for (k, t) in traits.iter().enumerate().filter(|(_, t)| t.fits(&species)) {
                    let look = &TRAITS[&t.id];
                    let needs_a_body = look.surface.is_some()
                        || look.big_head.is_some()
                        || look.tail.is_some()
                        || look.skates
                        || !look.on_body.is_empty();
                    if (i + j + k) % if needs_a_body { 6 } else { 40 } != 0 {
                        continue;
                    }
                    let look = Look { traits: vec![t.id.clone()], ..Look::default() };
                    let does = Move::ALL[(i + j + k) % Move::ALL.len()];
                    let dressed = pack.dressed(id, form, does, &look);
                    let dressed = dressed.unwrap_or_else(|e| panic!("{id} {form:?} {}: {e:#}", t.id));
                    let drawing =
                        dressed.drawing().unwrap_or_else(|e| panic!("{id} {form:?} {}: {e:#}", t.id));
                    let plain = pack.dressed(id, form, does, &Look::default()).unwrap().drawing().unwrap();
                    assert_eq!(drawing.warnings(), plain.warnings(), "{id} {form:?} {does:?} {}", t.id);
                }
            }
        }
    }

    /// Shufflush draws its outline on whole groups. The stars of the hat had one too.
    #[test]
    fn what_it_wears_doesnt_get_the_lines_of_its_body() {
        for id in ["shufflet", "moppup", "skimmit", "tint", "pinion"] {
            for traits in [["wizard", "roller"], ["patched", "stormy"], ["fiery", "shadowless"]] {
                let look = Look { traits: traits.map(String::from).to_vec(), ..Look::default() };
                let svg = Pack::get().dressed(id, Form::Grown, Move::Idle, &look).unwrap().svg;
                let document = roxmltree::Document::parse(&svg).unwrap();
                let is_slot = |n: &roxmltree::Node| {
                    n.attribute("id").is_some_and(|id| id.starts_with("trait-") && !id.contains('.'))
                };
                assert!(document.descendants().any(|n| is_slot(&n)), "{id} wears nothing");
                for shape in document.descendants().filter(|n| n.is_element() && !n.has_children()) {
                    let Some(slot) = shape.ancestors().find(is_slot) else { continue };
                    for line in ["fill", "stroke", "stroke-width", "stroke-linejoin"] {
                        let from = shape.ancestors().find(|n| n.has_attribute(line)).unwrap();
                        assert!(
                            slot.range().start <= from.range().start,
                            "{id} gives its {line} to {traits:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn everything_fits_on_the_first_and_the_newest_drawings() {
        let pack = Pack::get();
        let look = |traits: &[&str]| Look {
            has_rare_colors: true,
            is_holo: false,
            traits: traits.iter().map(|t| t.to_string()).collect(),
        };
        // Without a hand in the air, without an extra group for everything, and one with both.
        for id in ["tugg", "clay", "watt"] {
            for traits in [&["wizard", "judge"][..], &["see-through", "caped"], &["giant", "stormy"]] {
                for form in Form::ALL {
                    let plain = pack.frame(id, form).unwrap();
                    let dressed = pack.dressed(id, form, Move::Idle, &look(traits)).unwrap();
                    clankemon_svg::Drawing::parse(&dressed.svg).unwrap();
                    assert!(dressed.frame[2] < plain[2] * 1.8, "{id} looks tiny with {traits:?}");
                }
            }
        }
    }
}
