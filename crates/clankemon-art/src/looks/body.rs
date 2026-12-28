//! What's where on each body: its feet, its tail, its neck, and where there's room for a sticker.
//!
//! The drawings don't say that, so `examples/bodies.rs` finds it once, by looking at which part covers which pixel.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, LazyLock},
};

use anyhow::{Context as _, Result};
use clankemon_svg::{Drawing, Pixmap, Skin, skia::Point};
use serde::{Deserialize, Serialize};

use super::skin::Lab;
use crate::{Form, GROUND};

/// Everything is in the units of the sheet, and each part is the name of the group that it belongs to.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Body {
    /// Its largest color, without the lines.
    pub color: String,
    /// The group that the eyes move with.
    pub face: String,
    /// Each eye: left, top, width and height.
    #[serde(default)]
    pub eyes: Vec<[i32; 4]>,
    /// The most room that's free, with the largest first.
    #[serde(default)]
    pub room: Vec<Room>,
    #[serde(default)]
    pub feet: Vec<Foot>,
    #[serde(default)]
    pub tail: Option<Tip>,
    /// Where the head turns, if it has one that can grow without the rest.
    #[serde(default)]
    pub neck: Option<[i32; 2]>,
    /// The head with everything on it: left, top, right and bottom.
    #[serde(default)]
    pub head: [i32; 4],
}

/// The part, the middle and the radius. A list is shorter than names, and there are thousands of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "(String, i32, i32, i32)", into = "(String, i32, i32, i32)")]
pub struct Room {
    pub part: String,
    pub at: [f32; 2],
    pub radius: f32,
}

impl From<(String, i32, i32, i32)> for Room {
    fn from((part, x, y, radius): (String, i32, i32, i32)) -> Self {
        Self { part, at: [x as f32, y as f32], radius: radius as f32 }
    }
}

impl From<Room> for (String, i32, i32, i32) {
    fn from(Room { part, at: [x, y], radius }: Room) -> Self {
        (part, x as i32, y as i32, radius as i32)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "(String, String, i32, i32, i32)", into = "(String, String, i32, i32, i32)")]
pub struct Foot {
    pub part: String,
    /// The whole leg, so that a sock can go up on it.
    pub leg: String,
    /// The middle of its sole.
    pub at: [f32; 2],
    pub wide: f32,
}

impl From<(String, String, i32, i32, i32)> for Foot {
    fn from((part, leg, x, y, wide): (String, String, i32, i32, i32)) -> Self {
        Self { part, leg, at: [x as f32, y as f32], wide: wide as f32 }
    }
}

impl From<Foot> for (String, String, i32, i32, i32) {
    fn from(Foot { part, leg, at: [x, y], wide }: Foot) -> Self {
        (part, leg, x as i32, y as i32, wide as i32)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "(String, i32, i32)", into = "(String, i32, i32)")]
pub struct Tip {
    pub part: String,
    pub at: [f32; 2],
}

impl From<(String, i32, i32)> for Tip {
    fn from((part, x, y): (String, i32, i32)) -> Self {
        Self { part, at: [x as f32, y as f32] }
    }
}

impl From<Tip> for (String, i32, i32) {
    fn from(Tip { part, at: [x, y] }: Tip) -> Self {
        (part, x as i32, y as i32)
    }
}

static ALL: LazyLock<BTreeMap<String, Body>> =
    LazyLock::new(|| toml::from_str(include_str!("../../data/bodies.toml")).expect("a test reads this file"));

impl Body {
    pub fn of(id: &str, form: Form) -> Result<&'static Self> {
        ALL.get(&format!("{id}-{}", form.file())).with_context(|| {
            format!("nobody measured the body of {id}. Run `cargo run -p clankemon-art --example bodies`")
        })
    }
}

/// What a trait can need. Whoever doesn't have it in all three forms can't get the trait.
pub fn missing(bodies: &[&Body]) -> Vec<&'static str> {
    let mut missing = Vec::new();
    let mut check = |name, has: &dyn Fn(&Body) -> bool| {
        if !bodies.iter().all(|b| has(b)) {
            missing.push(name);
        }
    };
    check("feet", &|b| b.feet.len() > 1);
    check("tail", &|b| b.tail.is_some());
    check("neck", &|b| b.neck.is_some());
    missing
}

/// Each group with a name gets pieces of its own.
struct Apart;

impl Skin for Apart {
    fn root(&self) -> &str {
        ""
    }

    fn is_extra(&self, _: &str) -> bool {
        false
    }

    fn is_apart(&self, _: &str) -> bool {
        true
    }
}

const LIMBS: &[&str] = &[
    "leg", "legs", "foot", "feet", "paw", "paws", "shin", "hoof", "hooves", "thigh", "shank", "hindleg",
    "foreleg", "hind", "fore", "haunch", "claw", "claws", "toe", "toes", "arm", "hand", "forearm", "boot",
    "boots",
];
/// These can touch the ground too, but nobody stands on them.
const NO_FEET: &[&str] = &[
    "tail", "tails", "wing", "wings", "ear", "ears", "cape", "coat", "mane", "beard", "head", "trunk",
    "feeler", "feelers", "tongue", "fog", "mist", "place", "hair", "fringe", "skirt", "train",
];
const FACE: &[&str] =
    &["eyes", "eye", "pupil", "pupils", "lid", "lids", "brow", "brows", "mouth", "nose", "place"];

fn has_word(names: &[String], words: &[&str]) -> bool {
    names.iter().any(|name| is_one_of(name, words))
}

pub fn is_one_of(name: &str, words: &[&str]) -> bool {
    name.split('-').any(|word| words.contains(&word.trim_end_matches(|c: char| c.is_ascii_digit())))
}

/// `svg` is one form while it only stands there, and `joints` says where its parts turn.
pub fn measure(svg: &str, form: Form, joints: &HashMap<String, [f32; 2]>) -> Result<Body> {
    let still = &svg[..svg.find("<style>").context("the drawing has no movement")?];
    let drawing = Drawing::with_skin(&format!("{still}</svg>"), Some(Arc::new(Apart)))?;
    let view =
        svg.split("viewBox=\"").nth(1).and_then(|v| v.split('"').next()).context("it has no viewBox")?;
    let view: Vec<f32> = view.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    let (left, top) = (view[0], view[1]);
    // One pixel is one unit.
    let pieces = drawing.pieces(view[2] as u32);
    let (width, height) = (pieces[0].1.width() as usize, pieces[0].1.height() as usize);
    let names: Vec<Vec<String>> = pieces
        .iter()
        .map(|(names, _)| names.iter().filter(|n| !n.is_empty()).cloned().collect::<Vec<_>>())
        .collect();
    let mut owner = vec![usize::MAX; width * height];
    for (i, (_, picture)) in pieces.iter().enumerate() {
        for (at, p) in picture.pixels().iter().enumerate() {
            if p.alpha() > 110 {
                owner[at] = i;
            }
        }
    }
    let point = |at: usize| [left + (at % width) as f32, top + (at / width) as f32];
    let mut map = Map { owner, names, width, height };
    // Mist and light around it don't count.
    let main = map.largest_island();
    for (at, is_main) in main.iter().enumerate() {
        if !is_main {
            map.owner[at] = usize::MAX;
        }
    }

    let face = format!("{}-place-face", form.file());
    let document = roxmltree::Document::parse(svg)?;
    let mark = document.descendants().find(|n| n.attribute("id") == Some(&*face)).context("no face")?;
    let face = mark.ancestors().skip(1).find_map(|n| n.attribute("id")).context("its face is alone")?;

    let all: Vec<usize> = (0..width * height).filter(|at| map.owner[*at] != usize::MAX).collect();
    anyhow::ensure!(!all.is_empty(), "there's nothing to see");
    let highest = all[0] / width;
    let lowest = all[all.len() - 1] / width;
    let high = (lowest - highest) as f32;

    let head_name = format!("{}-head", form.file());
    let heads: Vec<usize> = all.iter().copied().filter(|at| map.of(*at).contains(&head_name)).collect();
    let head = bounds(heads.iter().map(|at| point(*at)));
    let is_apart = heads.len() * 100 < all.len() * 78 && heads.len() * 100 > all.len() * 4;
    // Joints are in the units around the part that they move.
    let joints: HashMap<String, [f32; 2]> = document
        .descendants()
        .filter_map(|n| {
            let name = n.attribute("id")?;
            let [x, y] = *joints.get(name)?;
            let mut at = Point::from_xy(x, y);
            super::to_sheet(n.parent()?).map_point(&mut at);
            Some((name.to_string(), [at.x, at.y]))
        })
        .collect();
    let neck = joints.get(&head_name).copied().filter(|_| is_apart);

    // What hangs in something that you can see through, such as a web, would be hard to see too.
    let solid = |part: String| {
        let node = document.descendants().find(|n| n.attribute("id") == Some(&*part));
        let is_faint = |n: &roxmltree::Node| {
            n.attribute("opacity").and_then(|o| o.parse::<f32>().ok()).is_some_and(|o| o < 1.0)
        };
        let outermost = node.and_then(|n| n.ancestors().filter(is_faint).last());
        let around = outermost.and_then(|n| n.ancestors().skip(1).find_map(|n| n.attribute("id")));
        around.map_or(part, String::from)
    };

    Ok(Body {
        color: main_color(&pieces, &map.without_nets(&pieces), &all),
        face: face.into(),
        eyes: eyes(&pieces, &map, form)
            .into_iter()
            .map(|e| [left + e[0], top + e[1], e[2], e[3]].map(|x| x as i32))
            .collect(),
        room: room(&map.without_nets(&pieces), high)
            .into_iter()
            .map(|(part, at, radius)| Room { part: solid(part), at: point(at), radius })
            .collect(),
        feet: feet(&map, lowest, high)
            .into_iter()
            .map(|(part, leg, [x, y], wide)| Foot { part, leg, at: [left + x, top + y], wide })
            .collect(),
        tail: tail(&map.without_nets(&pieces), &all, &joints, [left, top], high)
            .map(|tip| Tip { part: solid(tip.part), ..tip }),
        neck: neck.map(|at| at.map(|x| x as i32)),
        head: head.map_or([0; 4], |h| h.map(|x| x as i32)),
    })
}

/// Which piece you see at each pixel.
struct Map {
    owner: Vec<usize>,
    names: Vec<Vec<String>>,
    width: usize,
    height: usize,
}

impl Map {
    fn of(&self, at: usize) -> &[String] {
        self.names.get(self.owner[at]).map_or(&[], |n| n)
    }

    /// Without pieces that are only thin lines, such as a web over the whole body. What's on the skin
    /// below is then behind it.
    fn without_nets(&self, pieces: &[(Vec<String>, Pixmap)]) -> Self {
        let mut owner = vec![usize::MAX; self.owner.len()];
        for (i, (_, picture)) in pieces.iter().enumerate() {
            let there =
                || picture.pixels().iter().enumerate().filter(|(_, p)| p.alpha() > 110).map(|(at, _)| at);
            let place = |at: usize| [(at % self.width) as f32, (at / self.width) as f32];
            let Some([l, t, r, b]) = bounds(there().map(place)) else { continue };
            // It has more holes than anything else, or everything in it is thin.
            let count = there().count();
            let is_sparse = (count as f32) < (r - l + 1.0) * (b - t + 1.0) * 0.22;
            let is_there = |at: usize| picture.pixels().get(at).is_some_and(|p| p.alpha() > 110);
            let around = [4, self.width * 4];
            let is_thick =
                |at: &usize| around.iter().all(|d| is_there(at.wrapping_sub(*d)) && is_there(at + d));
            let is_net = is_sparse || there().filter(is_thick).count() * 8 < count;
            // A single line is no net.
            if is_net && (r - l).min(b - t) > 40.0 {
                continue;
            }
            for at in there().filter(|at| self.owner[*at] != usize::MAX) {
                owner[at] = i;
            }
        }
        Self { owner, names: self.names.clone(), width: self.width, height: self.height }
    }

    /// Everything that hangs together and is the largest.
    fn largest_island(&self) -> Vec<bool> {
        let mut island = vec![0u32; self.owner.len()];
        let mut sizes = vec![0];
        for start in 0..self.owner.len() {
            if self.owner[start] == usize::MAX || island[start] != 0 {
                continue;
            }
            let (n, mut open) = (sizes.len() as u32, vec![start]);
            sizes.push(0);
            island[start] = n;
            while let Some(at) = open.pop() {
                sizes[n as usize] += 1;
                for next in self.neighbors(at) {
                    if self.owner[next] != usize::MAX && island[next] == 0 {
                        island[next] = n;
                        open.push(next);
                    }
                }
            }
        }
        let best = (0..sizes.len()).max_by_key(|i| sizes[*i]).unwrap_or(0);
        // Whoever floats in several pieces keeps the big ones.
        island.into_iter().map(|n| n != 0 && sizes[n as usize] * 6 > sizes[best]).collect()
    }

    fn neighbors(&self, at: usize) -> impl Iterator<Item = usize> {
        let (x, y) = (at % self.width, at / self.width);
        let (w, h) = (self.width, self.height);
        [(x > 0, at.wrapping_sub(1)), (x + 1 < w, at + 1), (y > 0, at.wrapping_sub(w)), (y + 1 < h, at + w)]
            .into_iter()
            .filter_map(|(is_inside, at)| is_inside.then_some(at))
    }
}

fn bounds(points: impl Iterator<Item = [f32; 2]>) -> Option<[f32; 4]> {
    points.fold(None, |all, [x, y]| {
        let [l, t, r, b] = all.unwrap_or([x, y, x, y]);
        Some([l.min(x), t.min(y), r.max(x), b.max(y)])
    })
}

fn main_color(pieces: &[(Vec<String>, Pixmap)], map: &Map, all: &[usize]) -> String {
    let mut found: HashMap<[u8; 3], (u32, [u32; 3])> = HashMap::new();
    let is_body = |at: &&usize| map.owner[**at] != usize::MAX && !has_word(map.of(**at), FACE);
    for at in all.iter().filter(is_body) {
        let p = pieces[map.owner[*at]].1.pixels()[*at];
        let rgb = [p.red(), p.green(), p.blue()];
        // A line is thin, so on both sides of it is something else.
        let color = |at: usize| {
            let p = map.owner.get(at).and_then(|piece| pieces.get(*piece)).map(|piece| piece.1.pixels()[at]);
            p.map(|p| Lab::from([p.red(), p.green(), p.blue()]))
        };
        let own = Lab::from(rgb);
        let is_other = |at: usize| color(at).is_none_or(|c| c.differs(own) > 0.18);
        let ends = |d: usize| is_other(at.wrapping_sub(d)) && is_other(at + d);
        let is_line = || [5, map.width * 5, map.width * 4 + 4, map.width * 4 - 4].into_iter().any(ends);
        if p.alpha() == 255 && !is_line() {
            let (count, sum) = found.entry(rgb.map(|c| c / 40)).or_default();
            *count += 1;
            sum.iter_mut().zip(rgb).for_each(|(s, c)| *s += c as u32);
        }
    }
    // Light and shadow make many colors out of one, so each one also counts those that are close to it.
    let all: Vec<(Lab, u32, [u8; 3])> = found
        .into_values()
        .map(|(count, sum)| (count, sum.map(|s| (s / count) as u8)))
        .map(|(count, rgb)| (rgb.into(), count, rgb))
        .collect();
    let worth = |(color, own, _): &(Lab, u32, [u8; 3])| {
        let near =
            all.iter().filter(|(c, ..)| c.differs(*color) < 0.15).map(|(_, count, _)| count).sum::<u32>();
        near + own / 2
    };
    let best = all.iter().max_by_key(|c| (worth(c), c.2));
    let [r, g, b] = best.map_or([160; 3], |c| c.2);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn eyes(pieces: &[(Vec<String>, Pixmap)], map: &Map, form: Form) -> Vec<[f32; 4]> {
    let open: Vec<_> = ["eyes-open", "eyes"].iter().map(|n| format!("{}-{n}", form.file())).collect();
    let Some(name) = open.iter().find(|n| map.names.iter().any(|names| names.contains(n))) else {
        return vec![];
    };
    let mut seen = vec![false; map.owner.len()];
    for (names, (_, picture)) in map.names.iter().zip(pieces) {
        if names.contains(name) {
            seen.iter_mut().zip(picture.pixels()).for_each(|(s, p)| *s |= p.alpha() > 110);
        }
    }
    let eyes = Map {
        owner: seen.iter().map(|s| if *s { 0 } else { usize::MAX }).collect(),
        names: vec![],
        width: map.width,
        height: map.height,
    };
    let mut found: Vec<([f32; 4], usize)> = Vec::new();
    let mut left = eyes;
    // A brow or a lash can be on its own.
    for _ in 0..8 {
        let mut one = left.largest_island();
        // Only the first one of those that are equally big.
        let Some(start) = one.iter().position(|is| *is) else { break };
        let (mut mine, mut open) = (vec![false; one.len()], vec![start]);
        while let Some(at) = open.pop() {
            if std::mem::take(&mut one[at]) {
                mine[at] = true;
                open.extend(left.neighbors(at));
            }
        }
        let points = mine.iter().enumerate().filter(|(_, m)| **m);
        let points = points.map(|(at, _)| [(at % left.width) as f32, (at / left.width) as f32]);
        let [l, t, r, b] = bounds(points).expect("it has at least one pixel");
        found.push(([l, t, r - l + 1.0, b - t + 1.0], mine.iter().filter(|m| **m).count()));
        left.owner.iter_mut().zip(&mine).filter(|(_, m)| **m).for_each(|(o, _)| *o = usize::MAX);
    }
    let largest = found.iter().map(|(_, size)| *size).max().unwrap_or(0);
    found.retain(|(_, size)| size * 4 > largest);
    found.sort_by_key(|f| std::cmp::Reverse(f.1));
    found.truncate(2);
    found.into_iter().map(|(eye, _)| eye).collect()
}

/// The largest circles that don't cover anything else, not even another part.
fn room(map: &Map, high: f32) -> Vec<(String, usize, f32)> {
    let skipped: Vec<&str> =
        FACE.iter().chain(&["wing", "wings", "ear", "ears", "horn", "horns", "glow"]).copied().collect();
    const MIDDLE: &[&str] = &[
        "body", "torso", "chest", "belly", "back", "rump", "hip", "shell", "side", "trunk", "coat", "shirt",
        "breath",
    ];
    let worth = |names: &[String]| {
        if names.is_empty() || has_word(names, &skipped) {
            0.0
        } else if has_word(names, &["tail", "tails"]) || has_word(names, LIMBS) {
            0.3
        } else if has_word(names, &["head", "neck", "mane"]) {
            0.45
        } else if has_word(names, MIDDLE) {
            1.0
        } else {
            0.6
        }
    };
    let worths: Vec<f32> = map.names.iter().map(|n| worth(n)).collect();
    let mut found: Vec<(String, usize, f32)> = Vec::new();
    // The distance to whatever isn't the same part, by going over it twice.
    let mut far = vec![0.0f32; map.owner.len()];
    let group = |at: usize| map.of(at).last();
    let (w, h) = (map.width as i32, map.height as i32);
    let mut pass = |back: bool| {
        let around: [(i32, i32, f32); 4] = [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, 1.414), (1, -1, 1.414)];
        let all = far.len();
        for i in 0..all {
            let at = if back { all - 1 - i } else { i };
            if map.owner[at] == usize::MAX {
                continue;
            }
            let (x, y) = (at as i32 % w, at as i32 / w);
            let mut best = if back { far[at] } else { 1e9 };
            for (dx, dy, d) in around {
                let (nx, ny) = if back { (x - dx, y - dy) } else { (x + dx, y + dy) };
                let is_inside = (0..w).contains(&nx) && (0..h).contains(&ny);
                let next = (ny * w + nx) as usize;
                let to = if is_inside && group(next) == group(at) { far[next] + d } else { 0.5 };
                best = best.min(to);
            }
            far[at] = best;
        }
    };
    pass(false);
    pass(true);
    for _ in 0..4 {
        let score = |at: usize| {
            let radius = found.iter().fold(far[at], |radius, (_, other, r)| {
                let away = ((at % map.width) as f32 - (other % map.width) as f32)
                    .hypot((at / map.width) as f32 - (other / map.width) as f32);
                radius.min(away - r * 0.9)
            });
            // Whoever has a small body may have room on a leg.
            let enough = (radius / (high * 0.11)).clamp(0.0, 1.0);
            (radius, radius.min(high * 0.17) * enough * worths[map.owner[at]])
        };
        let all = (0..far.len()).filter(|at| map.owner[*at] != usize::MAX);
        let Some(best) = all.max_by(|a, b| score(*a).1.total_cmp(&score(*b).1)) else { break };
        let (radius, worth) = score(best);
        if radius < high * 0.05 || worth <= 0.0 {
            break;
        }
        let Some(part) = group(best) else { break };
        found.push((part.clone(), best, radius.round()));
    }
    found
}

/// Some names have the side in the same word, such as `farpaw`.
fn is_limb(name: &str) -> bool {
    let is_end = |word: &str| ["leg", "paw", "foot", "shin", "hoof"].iter().any(|limb| word.ends_with(limb));
    is_one_of(name, LIMBS) || name.split('-').any(is_end)
}

/// The part, the leg, the middle of the sole, and how wide it is.
type Sole = (String, String, [f32; 2], f32);

fn feet(map: &Map, lowest: usize, high: f32) -> Vec<Sole> {
    let from = lowest.saturating_sub((high * 0.06) as usize);
    let mut legs: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for at in from * map.width..(lowest + 1) * map.width {
        let names = map.of(at);
        // A hand on a wing is no foot, but one on a leg is.
        let limb = names.iter().find(|n| is_limb(n));
        if map.owner[at] != usize::MAX && !has_word(names, NO_FEET) {
            legs.entry(limb.cloned().unwrap_or_default()).or_default().push(at);
        }
    }
    let body = {
        let columns =
            (0..map.width).filter(|x| (0..map.height).any(|y| map.owner[y * map.width + x] != usize::MAX));
        columns.count() as f32
    };
    let mut found: Vec<Sole> = Vec::new();
    for (leg, pixels) in legs {
        let mut columns: Vec<usize> = pixels.iter().map(|at| at % map.width).collect();
        columns.sort_unstable();
        columns.dedup();
        let gap = (high * 0.035).max(3.0) as usize;
        for run in columns.chunk_by(|a, b| b - a <= gap) {
            let (first, last) = (run[0], run[run.len() - 1]);
            let wide = (last - first + 1) as f32;
            let most = if leg.is_empty() { body * 0.3 } else { body * 0.55 };
            if wide < high * 0.05 || wide > most {
                continue;
            }
            let mine = pixels.iter().filter(|at| (first..=last).contains(&(*at % map.width)));
            let mut parts: HashMap<&String, u32> = HashMap::new();
            let mut deepest = 0;
            for at in mine {
                deepest = deepest.max(at / map.width);
                if let Some(part) = map.of(*at).last() {
                    *parts.entry(part).or_default() += 1;
                }
            }
            let Some(part) = parts.into_iter().max_by_key(|(name, n)| (*n, name.as_str())) else { continue };
            // Only the edge of something that's higher up.
            if part.1 as f32 <= wide * 1.5 {
                continue;
            }
            let at = [(first + last) as f32 / 2.0, deepest as f32 + 1.0];
            found.push((part.0.clone(), leg.clone(), at, wide));
        }
    }
    // Its belly may touch the ground too, or a part of the body that's drawn over a foot.
    if found.iter().filter(|f| !f.1.is_empty()).count() > 1 {
        found.retain(|f| !f.1.is_empty());
    }
    found.sort_by(|a, b| a.2[0].total_cmp(&b.2[0]));
    found
}

fn tail(
    map: &Map,
    all: &[usize],
    joints: &HashMap<String, [f32; 2]>,
    [left, top]: [f32; 2],
    high: f32,
) -> Option<Tip> {
    let is_tail = |n: &&String| is_one_of(n, &["tail", "tails"]);
    let mut tails: BTreeMap<&String, Vec<usize>> = BTreeMap::new();
    for at in all.iter().filter(|at| map.owner[**at] != usize::MAX) {
        if let Some(first) = map.of(*at).iter().find(is_tail) {
            tails.entry(first).or_default().push(*at);
        }
    }
    let (_, pixels) = tails.into_iter().max_by_key(|(_, pixels)| pixels.len())?;
    let names = pixels.iter().map(|at| map.of(*at)).next()?;
    let xy = |at: usize| [(at % map.width) as f32, (at / map.width) as f32];
    let root = names.iter().filter(is_tail).find_map(|n| joints.get(n)).map(|[x, y]| [x - left, y - top])?;
    // The way through the tail, so that one that's rolled up ends inside.
    let mine: std::collections::HashSet<usize> = pixels.iter().copied().collect();
    let near = |at: &usize| (xy(*at)[0] - root[0]).hypot(xy(*at)[1] - root[1]);
    let start = pixels.iter().copied().min_by(|a, b| near(a).total_cmp(&near(b)))?;
    let (mut open, mut seen, mut last) =
        (std::collections::VecDeque::from([start]), HashMap::from([(start, 0)]), start);
    while let Some(at) = open.pop_front() {
        last = at;
        for next in map.neighbors(at).filter(|n| mine.contains(n)) {
            if !seen.contains_key(&next) {
                seen.insert(next, seen[&at] + 1);
                open.push_back(next);
            }
        }
    }
    // It's as long as it's far away, if parts of it are hidden.
    let far = pixels.iter().copied().max_by(|a, b| near(a).total_cmp(&near(b)))?;
    let last = if seen.len() * 10 < pixels.len() * 8 { far } else { last };
    if near(&last).max(near(&far)) < high * 0.08 {
        return None;
    }
    // Not the outermost pixel, but the middle of the end.
    let [x, y] = xy(last);
    let end = pixels.iter().map(|at| xy(*at)).filter(|p| (p[0] - x).hypot(p[1] - y) < high * 0.05);
    let (sum, count) = end.fold(([0.0, 0.0], 0.0), |([a, b], n), [x, y]| ([a + x, b + y], n + 1.0));
    let at = [left + sum[0] / count, top + sum[1] / count].map(|x: f32| x.round());
    Some(Tip { part: map.of(last).last()?.clone(), at: [at[0], at[1].min(GROUND)] })
}
