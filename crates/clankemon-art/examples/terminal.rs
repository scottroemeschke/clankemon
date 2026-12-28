//! Draws a clankemon with characters, for a terminal. The same drawing always gives the same characters.
//! `terminal <id> [form] [movement] [columns] [options]`, such as `terminal purrrl grown idle 20 --play`.
//!
//! - `--names`: lists every clankemon with its three names, for a viewer.
//! - `--mode buddy|hand|half|quad|sext|braille|lines|ascii|shadow`: which characters. Without it: `buddy`, a small
//!   drawing typed with symbols. `hand` is the same, typed by an AI model, from `data/typed.txt`.
//! - `--colors true|256|none`: without it, `NO_COLOR` and `COLORTERM` decide.
//! - `--head`: only its head. `--palette 12`: that many colors at most. `--eyes drawn|dark|none`: how it looks after the eyes.
//! - `--play`: plays the movement until Ctrl+C. `--frames 4`: with that many pictures.
//! - `--html`: the same as a `<pre>`, for a picture of it. `--all-frames`: every picture of all movements, to weigh them.
//! - `terminal --measure [forms]`: how close each one stays to its drawing, as a table.

use std::{fmt::Write as _, io::Write as _};

use anyhow::{Context as _, Result, bail};
use clankemon_art::{
    Form, Move, Pack,
    looks::{Places, head},
    typed::{Picture, Rgb, Role, Typed},
};
use clankemon_svg::{Drawing, Pixmap, Player, skia::Point};
use resvg::usvg;

/// How many pixels we draw for the width of one character. A character is twice as high.
const PX: usize = 12;
/// What counts as dark, from 0 to 1.
const DARK: f32 = 0.3;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Half,
    Quad,
    Sext,
    Braille,
    Lines,
    Ascii,
    /// Only its shape, with holes for its eyes.
    Shadow,
    /// A small drawing with symbols, as if somebody had typed it.
    Buddy,
    /// The same, but somebody did type it.
    Hand,
}

impl Mode {
    /// How many pieces a character has, across and down.
    fn pieces(self) -> (usize, usize) {
        match self {
            Self::Half => (1, 2),
            Self::Quad | Self::Shadow => (2, 2),
            Self::Sext => (2, 3),
            Self::Braille | Self::Lines | Self::Ascii | Self::Buddy | Self::Hand => (2, 4),
        }
    }

    fn has_color(self) -> bool {
        !matches!(self, Self::Lines | Self::Ascii | Self::Shadow)
    }

    /// The character whose pieces are these. The first piece is the lowest bit, row by row.
    fn character(self, pieces: u32) -> char {
        let (across, down) = self.pieces();
        if pieces == 0 {
            return ' ';
        }
        if (self.has_color() || self == Self::Shadow)
            && self != Self::Braille
            && pieces == (1 << (across * down)) - 1
        {
            return '█';
        }
        match self {
            Self::Half => ['▀', '▄'][pieces as usize - 1],
            Self::Quad | Self::Shadow => {
                [' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟'][pieces as usize]
            }
            // The two halves were there before Unicode 13, so the sextants leave them out.
            Self::Sext => match pieces {
                21 => '▌',
                42 => '▐',
                n => char::from_u32(0x1FB00 + n - 1 - u32::from(n > 21) - u32::from(n > 42)).unwrap_or('?'),
            },
            Self::Braille | Self::Lines => {
                let dots = [0x01, 0x08, 0x02, 0x10, 0x04, 0x20, 0x40, 0x80];
                let sum: u32 = (0..8).filter(|i| pieces >> i & 1 == 1).map(|i| dots[i]).sum();
                char::from_u32(0x2800 + sum).unwrap_or('?')
            }
            Self::Ascii | Self::Buddy | Self::Hand => letter(pieces),
        }
    }
}

/// The letter that looks most like these eight dots.
fn letter(dots: u32) -> char {
    // Each one from top to bottom, two dots per row.
    const LETTERS: &[(char, &str)] = &[
        ('.', "00000010"),
        ('.', "00000001"),
        ('_', "00000011"),
        ('-', "00110000"),
        ('-', "00001100"),
        ('"', "11000000"),
        ('\'', "10000000"),
        ('`', "01000000"),
        ('|', "10101010"),
        ('|', "01010101"),
        ('/', "01011010"),
        ('\\', "10100101"),
        ('(', "01101001"),
        (')', "10010110"),
        ('o', "00111100"),
        ('#', "11111111"),
        ('L', "10101011"),
        ('J', "01010111"),
        ('7', "11010101"),
        ('F', "11101010"),
        ('w', "00001111"),
        ('^', "11110000"),
        ('[', "11101011"),
        (']', "11010111"),
        (':', "00100010"),
        (',', "00000110"),
        ('=', "11001100"),
    ];
    let bits = |text: &str| text.bytes().enumerate().map(|(i, b)| u32::from(b - b'0') << i).sum::<u32>();
    LETTERS.iter().min_by_key(|(_, text)| (bits(text) ^ dots).count_ones()).map_or('?', |(c, _)| *c)
}

#[derive(Clone, Copy, PartialEq)]
struct Cell {
    character: char,
    pieces: u32,
    ink: Option<Rgb>,
    paper: Option<Rgb>,
}

const EMPTY: Cell = Cell { character: ' ', pieces: 0, ink: None, paper: None };

#[derive(Clone, PartialEq)]
struct Frame {
    columns: usize,
    rows: usize,
    cells: Vec<Cell>,
}

/// One moment of the drawing, cut to its box. Each pixel is red, green, blue and how solid, from 0 to 1.
struct Shot {
    width: usize,
    height: usize,
    pixels: Vec<[f32; 4]>,
    /// Where its eyes are: left, top, right, bottom, in pixels.
    eyes: Option<[f32; 4]>,
    /// What of its eyes each pixel shows, if anything: [`LIGHT`], [`PUPIL`] or [`CLOSED`]. Empty if nobody marked them.
    eye: Vec<u8>,
}

/// The white of an eye, or its iris.
const LIGHT: u8 = 1;
const PUPIL: u8 = 2;
/// The line of an eye that's shut, or glad.
const CLOSED: u8 = 3;
/// The colors that the eyes get in the second drawing, by what they are. Nothing else has them.
const MARKS: [(u8, &str, [f32; 3]); 3] = [
    (LIGHT, "#00ff00", [0.0, 1.0, 0.0]),
    (CLOSED, "#ff0000", [1.0, 0.0, 0.0]),
    (PUPIL, "#0000ff", [0.0, 0.0, 1.0]),
];

/// The same drawing, but its eyes are painted in the colors of [`MARKS`]. Drawn next to the real one, it shows where
/// the eyes are at each moment, whether they're open, and what's in front of them.
fn marked(svg: &str, form: Form) -> Option<String> {
    let document = roxmltree::Document::parse(svg).ok()?;
    let start = format!("{}-", form.file());
    let mut parts = Vec::new();
    for node in document.descendants() {
        let Some(name) = node.attribute("id").and_then(|id| id.strip_prefix(&*start)) else { continue };
        let is_shut = (name.ends_with("-shut") || name.ends_with("-glad")) && !name.contains("mouth");
        // The later ones in `MARKS` win, because a pupil is inside an open eye.
        let what = match name {
            _ if name.contains("pupil") => 2,
            "eyes-closed" | "eyes-glad" => 1,
            _ if is_shut => 1,
            "eyes-open" | "eyes" => 0,
            _ => continue,
        };
        parts.push((node.range(), what));
    }
    let mut colors = Vec::new();
    for (at, found) in svg.match_indices("fill=\"").chain(svg.match_indices("stroke=\"")) {
        let from = at + found.len();
        let to = from + svg[from..].find('"')?;
        let what = parts.iter().filter(|(part, _)| part.contains(&at)).map(|(_, what)| *what).max();
        if let Some(what) = what.filter(|_| &svg[from..to] != "none") {
            colors.push((from..to, MARKS[what].1));
        }
    }
    colors.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut svg = svg.to_string();
    for (range, color) in &colors {
        svg.replace_range(range.clone(), color);
    }
    (!colors.is_empty()).then_some(svg)
}

/// A drawing that's ready to be turned into characters.
struct Stage {
    player: Player,
    seconds: f32,
    columns: usize,
    rows: usize,
    /// The corner of the box in the picture of the player, in pixels.
    corner: (i32, i32),
    eyes: Option<[f32; 4]>,
    /// The same drawing with its eyes marked.
    marks: Option<Player>,
    /// How wide the whole drawing is, in pixels.
    width: u32,
    svg: String,
}

/// The part of a picture that's in the box, as red, green, blue and how solid, from 0 to 1.
fn cut(picture: &Pixmap, corner: (i32, i32), width: usize, height: usize) -> Vec<[f32; 4]> {
    let (w, h) = (picture.width() as i32, picture.height() as i32);
    let mut pixels = vec![[0.0; 4]; width * height];
    for (i, to) in pixels.iter_mut().enumerate() {
        let (x, y) = ((i % width) as i32 + corner.0, (i / width) as i32 + corner.1);
        if (0..w).contains(&x) && (0..h).contains(&y) {
            let p = picture.pixels()[(y * w + x) as usize];
            let solid = f32::from(p.alpha()) / 255.0;
            if solid > 0.0 {
                let color = [p.red(), p.green(), p.blue()].map(|c| f32::from(c) / 255.0 / solid);
                *to = [color[0], color[1], color[2], solid];
            }
        }
    }
    pixels
}

/// Where something of it is during a movement: left, top, right, bottom.
fn reach(drawing: &Drawing) -> Option<[f32; 4]> {
    let player = drawing.player(200);
    let steps = (drawing.seconds().min(8.0) * 2.0).ceil() as usize;
    let all = (0..=steps).filter_map(|i| player.outline(i as f32 / 2.0));
    all.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

impl Stage {
    fn new(
        id: &str,
        form: Form,
        does: Move,
        columns: usize,
        only_head: bool,
        most_rows: usize,
    ) -> Result<Self> {
        let cut = |svg: String| if only_head { head::only_head(&svg, form) } else { Ok(svg) };
        let svg = cut(Pack::get().svg(id, form, does)?)?;
        let drawing = Drawing::parse(&svg)?;
        // Its size comes from how it stands there, so it doesn't shrink when it jumps.
        let standing = match does {
            Move::Idle => reach(&drawing),
            _ => reach(&Drawing::parse(&cut(Pack::get().svg(id, form, Move::Idle)?)?)?),
        };
        let [left, top, right, bottom] = standing.context("there's nothing to see")?;
        let (wide, high) = (right - left, bottom - top);
        let unit = (wide / columns as f32).max(high / (2 * most_rows) as f32);
        // A movement gets a quarter more room on three sides. What's further out is cut off.
        let moving = if does == Move::Idle { standing } else { reach(&drawing) };
        let [l, t, r, _] = moving.unwrap_or([left, top, right, bottom]);
        let (left, right) = (left.min(l).max(left - wide / 4.0), right.max(r).min(right + wide / 4.0));
        let top = top.min(t).max(top - high / 4.0);
        let columns = (((right - left) / unit - 0.05).ceil() as usize).max(1);
        let rows = (((bottom - top) / (2.0 * unit) - 0.05).ceil() as usize).max(1);
        let width = (drawing.size().0 * PX as f32 / unit).round().max(1.0);
        let scale = width / drawing.size().0;
        let x = (left + right) / 2.0 * scale - (columns * PX) as f32 / 2.0;
        let y = bottom * scale - (rows * 2 * PX) as f32;
        let corner = (x.round() as i32, y.round() as i32);
        let eyes = eyes(&svg, id, form)
            .map(|e| [e[0] * scale - x, e[1] * scale - y, e[2] * scale - x, e[3] * scale - y]);
        let marks =
            marked(&svg, form).and_then(|svg| Drawing::parse(&svg).ok()).map(|d| d.player(width as u32));
        Ok(Self {
            width: width as u32,
            svg,
            marks,
            player: drawing.player(width as u32),
            seconds: drawing.seconds(),
            columns,
            rows,
            corner,
            eyes,
        })
    }

    fn shot(&mut self, seconds: f32) -> Shot {
        let (width, height) = (self.columns * PX, self.rows * 2 * PX);
        let cut = |picture: &Pixmap| cut(picture, self.corner, width, height);
        let pixels = cut(self.player.draw(seconds));
        let mut eye = Vec::new();
        if let Some(marks) = &mut self.marks {
            let marked = cut(marks.draw(seconds));
            eye = vec![0; pixels.len()];
            for ((real, marked), eye) in pixels.iter().zip(&marked).zip(&mut eye) {
                let rgb = |p: &[f32; 4]| [p[0], p[1], p[2]];
                if marked[3] > 0.5 && apart(rgb(real), rgb(marked)) > 0.3 {
                    let far = |mark: &&(u8, &str, [f32; 3])| apart(mark.2, rgb(marked));
                    let what = MARKS.iter().min_by(|a, b| far(a).total_cmp(&far(b))).map_or(0, |mark| mark.0);
                    // The dark line around the white of an eye isn't the white.
                    *eye = if what == LIGHT && light(real) < DARK { 0 } else { what };
                }
            }
        }
        Shot { width, height, pixels, eyes: self.eyes, eye }
    }
}

/// Where the eyes are in the picture, in the units of the drawing. They're measured in the part that the face is in.
fn eyes(svg: &str, id: &str, form: Form) -> Option<[f32; 4]> {
    let places = Places::of(id, form).ok()?;
    let document = roxmltree::Document::parse(svg).ok()?;
    let mark = format!("{}-place-face", form.file());
    let mark = document.descendants().find(|n| n.attribute("id") == Some(&*mark))?;
    let part = mark.ancestors().skip(1).find_map(|n| n.attribute("id"))?;
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let to_picture = tree.node_by_id(part)?.abs_transform();
    let [left, top, width, height] = places.eyes;
    let mut corners = [(left, top), (left + width, top), (left, top + height), (left + width, top + height)]
        .map(|(x, y)| Point::from_xy(x, y));
    to_picture.map_points(&mut corners);
    let (xs, ys) = (corners.map(|p| p.x), corners.map(|p| p.y));
    let least = |all: [f32; 4]| all.into_iter().fold(f32::MAX, f32::min);
    let most = |all: [f32; 4]| all.into_iter().fold(f32::MIN, f32::max);
    Some([least(xs), least(ys), most(xs), most(ys)])
}

fn light(color: &[f32]) -> f32 {
    0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2]
}

fn rgb(color: [f32; 3]) -> Rgb {
    color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

fn mean(colors: impl Iterator<Item = [f32; 3]>) -> [f32; 3] {
    let (mut sum, mut count) = ([0.0; 3], 0.0);
    for c in colors {
        (0..3).for_each(|i| sum[i] += c[i]);
        count += 1.0;
    }
    sum.map(|s| s / f32::max(count, 1.0))
}

#[derive(Clone, Copy)]
struct How {
    mode: Mode,
    eyes: Eyes,
    /// From how solid a piece counts as there.
    solid: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Eyes {
    /// They're scaled down like everything else.
    None,
    /// Dark pupils stay dark, even when they're smaller than a piece.
    Dark,
    /// Each piece of an eye is either pupil or not, in the two colors of the eye. An eye is never lost.
    Drawn,
}

/// One piece of a character: its color, how solid it is, and how much of it is dark.
#[derive(Clone, Copy, Default)]
struct Piece {
    color: [f32; 3],
    solid: f32,
    dark: f32,
    /// What of an eye it is, if `Eyes::Drawn`: [`LIGHT`], [`PUPIL`] or [`CLOSED`].
    eye: u8,
}

/// Decides which pieces are eyes. The colors of [`LIGHT`], [`PUPIL`] and [`CLOSED`] come back, in this order.
fn draw_eyes(shot: &Shot, all: &mut [Piece], columns: usize, (w, h): (usize, usize)) -> [[f32; 3]; 3] {
    let mut counts = vec![[0u32; 4]; all.len()];
    let mut sums = [[0.0f32; 4]; 4];
    for (i, what) in shot.eye.iter().enumerate().filter(|(_, what)| **what != 0) {
        let (x, y) = (i % shot.width, i / shot.width);
        counts[y / h * columns + x / w][usize::from(*what)] += 1;
        let (p, sum) = (shot.pixels[i], &mut sums[usize::from(*what)]);
        (0..3).for_each(|c| sum[c] += p[c]);
        sum[3] += 1.0;
    }
    let size = (w * h) as u32;
    for (piece, count) in all.iter_mut().zip(&counts) {
        piece.eye = match () {
            () if count[2] * 10 >= size * 3 => PUPIL,
            () if count[1] * 10 >= size * 4 => LIGHT,
            () if count[3] * 100 >= size * 15 => CLOSED,
            () => 0,
        };
    }
    // A pupil or a closed eye that's smaller than a piece still gets one: the piece with the most of it, for each
    // eye. Eyes are apart from each other by a column of pieces without any.
    for what in [PUPIL, CLOSED] {
        let pieces = all.len();
        let has = |column: usize| (column..pieces).step_by(columns).any(|i| counts[i][usize::from(what)] > 0);
        let mut from = 0;
        while from < columns {
            let to = (from..columns).find(|c| !has(*c)).unwrap_or(columns);
            let inside = || (0..pieces).filter(|i| (from..to).contains(&(i % columns)));
            if to > from && !inside().any(|i| all[i].eye == what) {
                let most = inside().max_by_key(|i| counts[*i][usize::from(what)]);
                if let Some(most) = most.filter(|i| counts[*i][usize::from(what)] * 12 >= size) {
                    all[most].eye = what;
                }
            }
            from = to + 1;
        }
    }
    let color = |what: u8| {
        let sum = sums[usize::from(what)];
        [sum[0], sum[1], sum[2]].map(|c| c / sum[3].max(1.0))
    };
    let (bright, mut pupil, closed) = (color(LIGHT), color(PUPIL), color(CLOSED));
    // You can only see a pupil that's darker than what's around it.
    if sums[1][3] > 0.0 && light(&bright) - light(&pupil) < 0.3 {
        pupil = pupil.map(|c| c * 0.45);
    }
    [bright, pupil, closed]
}

fn pieces(shot: &Shot, how: How) -> (usize, usize, Vec<Piece>, [[f32; 3]; 3]) {
    let (across, down) = how.mode.pieces();
    let (w, h) = (PX / across, 2 * PX / down);
    let (columns, rows) = (shot.width / w, shot.height / h);
    let mut all = vec![Piece::default(); columns * rows];
    // A bit more than the eyes, because the head moves.
    let is_drawn = how.eyes == Eyes::Drawn && shot.eye.iter().any(|what| *what != 0);
    let eyes = shot.eyes.filter(|_| how.eyes == Eyes::Dark || how.eyes == Eyes::Drawn && !is_drawn).map(
        |[l, t, r, b]| {
            let (x, y) = ((r - l) * 0.15, (b - t) * 0.3);
            [l - x, t - y, r + x, b + y]
        },
    );
    for (i, piece) in all.iter_mut().enumerate() {
        let (left, top) = (i % columns * w, i / columns * h);
        let inside = (0..h).flat_map(|y| (0..w).map(move |x| (left + x, top + y)));
        let (mut sum, mut solid, mut dark, mut dark_count) = ([0.0; 3], 0.0, [0.0; 3], 0.0);
        for (x, y) in inside {
            let p = shot.pixels[y * shot.width + x];
            (0..3).for_each(|c| sum[c] += p[c] * p[3]);
            solid += p[3];
            if p[3] > 0.5 && light(&p) < DARK {
                (0..3).for_each(|c| dark[c] += p[c]);
                dark_count += 1.0;
            }
        }
        let count = (w * h) as f32;
        *piece = Piece {
            color: sum.map(|s| s / f32::max(solid, 0.001)),
            solid: solid / count,
            dark: dark_count / count,
            eye: 0,
        };
        let (x, y) = ((left + w / 2) as f32, (top + h / 2) as f32);
        let is_eye = eyes.is_some_and(|[l, t, r, b]| (l..=r).contains(&x) && (t..=b).contains(&y));
        if is_eye && piece.dark >= 0.2 && piece.solid > 0.5 {
            piece.color = dark.map(|d| d / dark_count);
        }
    }
    let colors = if is_drawn { draw_eyes(shot, &mut all, columns, (w, h)) } else { [[0.0; 3]; 3] };
    (columns, rows, all, colors)
}

fn frame(shot: &Shot, how: How) -> Frame {
    let (across, down) = how.mode.pieces();
    let (wide, high, all, eye_colors) = pieces(shot, how);
    let is_there = |x: i32, y: i32| {
        (0..wide as i32).contains(&x)
            && (0..high as i32).contains(&y)
            && all[y as usize * wide + x as usize].solid >= how.solid
    };
    // For drawing with lines: what's dark compared to the rest of it.
    let mut lights: Vec<f32> = all.iter().filter(|p| p.solid >= how.solid).map(|p| light(&p.color)).collect();
    lights.sort_by(f32::total_cmp);
    let usual = lights.get(lights.len() / 2).copied().unwrap_or(1.0);
    let (columns, rows) = (wide / across, high / down);
    let mut cells = vec![EMPTY; columns * rows];
    for (i, cell) in cells.iter_mut().enumerate() {
        let (left, top) = (i % columns * across, i / columns * down);
        let at = |n: usize| (left + n % across, top + n / across);
        let piece = |n: usize| all[at(n).1 * wide + at(n).0];
        let count = across * down;
        let there: Vec<usize> = (0..count).filter(|n| piece(*n).solid >= how.solid).collect();
        let bits = |which: &[usize]| which.iter().map(|n| 1 << n).sum::<u32>();
        if there.is_empty() {
            continue;
        }
        if !how.mode.has_color() {
            let is_line = |n: &usize| {
                let (x, y) = (at(*n).0 as i32, at(*n).1 as i32);
                let is_edge =
                    [(0, 1), (0, -1), (1, 0), (-1, 0)].iter().any(|(dx, dy)| !is_there(x + dx, y + dy));
                let p = piece(*n);
                is_edge || p.dark >= 0.3 && usual > 0.25 || light(&p.color) < usual * 0.55
            };
            let is_eye = |n: &usize| {
                let (x, y) = ((at(*n).0 * PX / across) as f32, (at(*n).1 * 2 * PX / down) as f32);
                let p = piece(*n);
                let is_dark = p.dark >= 0.2 || light(&p.color) < DARK;
                // On somebody dark, the light of its eyes is the hole.
                let stands_out = if usual > DARK { is_dark } else { light(&p.color) > usual + 0.25 };
                p.eye != 0
                    || stands_out
                        && shot
                            .eyes
                            .is_some_and(|[l, t, r, b]| x + 6.0 >= l && x <= r && y + 6.0 >= t && y <= b)
            };
            let is_line = |n: &usize| if how.mode == Mode::Shadow { !is_eye(n) } else { is_line(n) };
            let lines: Vec<usize> = there.iter().copied().filter(is_line).collect();
            let pieces = bits(&lines);
            *cell = Cell { character: how.mode.character(pieces), pieces, ink: None, paper: None };
            continue;
        }
        let color = |which: &[usize]| mean(which.iter().map(|n| piece(*n).color));
        if (0..count).any(|n| piece(n).eye != 0) && how.mode != Mode::Braille {
            // An eye: its pieces get the colors of the eye, and whatever else is in this character gets the other one.
            let [bright, pupil, closed] = eye_colors;
            let of = |what: &[u8]| (0..count).filter(|n| what.contains(&piece(*n).eye)).collect::<Vec<_>>();
            let (dark, lit) = (of(&[PUPIL, CLOSED]), of(&[LIGHT]));
            let rest: Vec<usize> = there.iter().copied().filter(|n| piece(*n).eye == 0).collect();
            let around = (!rest.is_empty()).then(|| color(&rest));
            let (ink_pieces, mut ink, paper) = match (dark.is_empty(), lit.is_empty()) {
                (false, false) => (&dark, pupil, Some(bright)),
                (false, true) => (&dark, if piece(dark[0]).eye == PUPIL { pupil } else { closed }, around),
                _ => (&lit, bright, around),
            };
            if let Some(paper) = paper.filter(|paper| !dark.is_empty() && apart(ink, *paper) < 0.25) {
                ink =
                    if light(&paper) > 0.3 { ink.map(|c| c * 0.4) } else { ink.map(|c| (c + 0.45).min(1.0)) };
            }
            let pieces = bits(ink_pieces);
            *cell = Cell {
                character: how.mode.character(pieces),
                pieces,
                ink: Some(rgb(ink)),
                paper: paper.filter(|_| ink_pieces.len() < count).map(rgb),
            };
            continue;
        }
        if there.len() < count || how.mode == Mode::Braille {
            // The background shows through, so there's only one color for what's there.
            let pieces = bits(&there);
            *cell = Cell {
                character: how.mode.character(pieces),
                pieces,
                ink: Some(rgb(color(&there))),
                paper: None,
            };
            continue;
        }
        // Two colors: the two pieces that differ the most, and each other piece goes to the closer one.
        let pairs = (0..count).flat_map(|a| (a + 1..count).map(move |b| (a, b)));
        let far = |pair: &(usize, usize)| apart(piece(pair.0).color, piece(pair.1).color);
        let (a, b) = pairs.max_by(|x, y| far(x).total_cmp(&far(y))).unwrap_or((0, 0));
        if far(&(a, b)) < 0.1 {
            *cell =
                Cell { character: '█', pieces: bits(&there), ink: Some(rgb(color(&there))), paper: None };
            continue;
        }
        let (first, second): (Vec<usize>, Vec<usize>) = (0..count)
            .partition(|n| apart(piece(*n).color, piece(a).color) <= apart(piece(*n).color, piece(b).color));
        let pieces = bits(&first);
        *cell = Cell {
            character: how.mode.character(pieces),
            pieces,
            ink: Some(rgb(color(&first))),
            paper: Some(rgb(color(&second))),
        };
    }
    Frame { columns, rows, cells }
}

/// At most this many colors in all frames together: the box with the most different colors is split in two, again
/// and again.
fn fewer_colors(frames: &mut [Frame], most: usize) {
    let all: Vec<Rgb> =
        frames.iter().flat_map(|f| &f.cells).flat_map(|c| [c.ink, c.paper]).flatten().collect();
    let mut boxes = vec![all];
    while boxes.len() < most {
        let spread = |colors: &Vec<Rgb>, c: usize| {
            let (low, high) = colors.iter().fold((255, 0), |(l, h), x| (l.min(x[c]), h.max(x[c])));
            usize::from(high.saturating_sub(low)) * colors.len().min(40)
        };
        let widest = |colors: &Vec<Rgb>| (0..3).map(|c| (spread(colors, c), c)).max().unwrap_or((0, 0));
        let Some((at, (size, channel))) =
            boxes.iter().map(widest).enumerate().max_by_key(|(_, (size, _))| *size)
        else {
            break;
        };
        if size == 0 {
            break;
        }
        let mut colors = boxes.swap_remove(at);
        colors.sort_by_key(|c| c[channel]);
        let (low, high) = (colors[0][channel], colors[colors.len() - 1][channel]);
        let middle = u16::midpoint(u16::from(low), u16::from(high)) as u8;
        let split = colors.partition_point(|c| c[channel] <= middle).clamp(1, colors.len() - 1);
        let rest = colors.split_off(split);
        boxes.extend([colors, rest]);
    }
    let palette: Vec<Rgb> =
        boxes.iter().map(|b| rgb(mean(b.iter().map(|c| c.map(|x| f32::from(x) / 255.0))))).collect();
    let closest = |color: Rgb| {
        let far = |p: &&Rgb| (0..3).map(|i| (i32::from(p[i]) - i32::from(color[i])).pow(2)).sum::<i32>();
        palette.iter().min_by_key(far).copied().unwrap_or(color)
    };
    for cell in frames.iter_mut().flat_map(|f| &mut f.cells) {
        cell.ink = cell.ink.map(closest);
        cell.paper = cell.paper.map(closest);
        // Both halves can end up with the same color.
        if cell.paper.is_some() && cell.paper == cell.ink {
            (cell.character, cell.paper) = ('█', None);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Paint {
    True,
    Few,
    Plain,
    Html,
}

/// The closest of the 240 colors that every terminal with 256 has the same. The first 16 differ from one to the next.
fn of_256(color: Rgb) -> u8 {
    let steps = [0u8, 95, 135, 175, 215, 255];
    let all = (16..=255u8).map(|n| match n {
        16..=231 => (n, [(n - 16) / 36, (n - 16) / 6 % 6, (n - 16) % 6].map(|i| steps[usize::from(i)])),
        _ => (n, [8 + 10 * (n - 232); 3]),
    });
    let far = |c: Rgb| (0..3).map(|i| (i32::from(c[i]) - i32::from(color[i])).pow(2)).sum::<i32>();
    all.min_by_key(|(_, c)| far(*c)).map_or(0, |(n, _)| n)
}

fn text(frame: &Frame, paint: Paint) -> String {
    let mut out = String::new();
    for row in frame.cells.chunks(frame.columns) {
        let end = row.iter().rposition(|c| *c != EMPTY).map_or(0, |i| i + 1);
        let mut now = (None, None);
        for cell in &row[..end] {
            let colors = (cell.ink, cell.paper);
            if paint != Paint::Plain && colors != now {
                let code = |color: Rgb, layer: u8| match paint {
                    Paint::True => format!("{layer}8;2;{};{};{}", color[0], color[1], color[2]),
                    _ => format!("{layer}8;5;{}", of_256(color)),
                };
                let hex = |c: Rgb| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
                if paint == Paint::Html {
                    out += if now == (None, None) { "" } else { "</span>" };
                    let ink = cell.ink.map(|c| format!("color:{}", hex(c)));
                    let paper = cell.paper.map(|c| format!("background:{}", hex(c)));
                    let style: Vec<_> = [ink, paper].into_iter().flatten().collect();
                    if !style.is_empty() {
                        let _ = write!(out, "<span style=\"{}\">", style.join(";"));
                    }
                } else {
                    // The background can only be switched off together with everything else.
                    let reset = (now.1.is_some() && cell.paper.is_none()) || cell.ink.is_none();
                    let ink = cell.ink.filter(|_| reset || cell.ink != now.0).map(|c| code(c, 3));
                    let paper = cell.paper.filter(|_| reset || cell.paper != now.1).map(|c| code(c, 4));
                    let codes: Vec<_> =
                        reset.then(|| "0".to_string()).into_iter().chain(ink).chain(paper).collect();
                    let _ = write!(out, "\x1b[{}m", codes.join(";"));
                }
                now = colors;
            }
            out.push(cell.character);
        }
        if now != (None, None) {
            out += if paint == Paint::Html { "</span>" } else { "\x1b[0m" };
        }
        out.push('\n');
    }
    out
}

/// The moments of a movement that differ the most, with how long each one stays. The first one is always in it.
fn chosen(stage: &mut Stage, how: How, most: usize, palette: Option<usize>) -> Vec<(Frame, f32)> {
    let seconds = stage.seconds.clamp(0.2, 8.0);
    let steps = (seconds * 15.0).round() as usize;
    let all: Vec<Frame> = (0..steps).map(|i| frame(&stage.shot(i as f32 / 15.0), how)).collect();
    let differs = |a: usize, b: usize| all[a].cells.iter().zip(&all[b].cells).filter(|(x, y)| x != y).count();
    let mut picked = vec![0];
    while picked.len() < most {
        let far = |i: &usize| picked.iter().map(|p| differs(*i, *p)).min().unwrap_or(0);
        match (0..steps).max_by_key(|i| (far(i), usize::MAX - i)) {
            Some(next) if far(&next) > 0 => picked.push(next),
            _ => break,
        }
    }
    picked.sort_unstable();
    let mut frames: Vec<Frame> = picked.iter().map(|at| all[*at].clone()).collect();
    if let Some(most) = palette {
        fewer_colors(&mut frames, most);
    }
    let ends = picked.iter().skip(1).copied().chain([steps]);
    frames
        .into_iter()
        .zip(picked.iter().zip(ends))
        .map(|(f, (at, end))| (f, (end - at) as f32 / 15.0))
        .collect()
}

/// How much of a small picture of the drawing is still there, from 0 to 1. The small picture is `samples` pixels
/// on its longer side: 48 is about the smallest size at which the drawings themselves can be told apart. Both are
/// compared once on a dark and once on a light terminal. And how much of the contrast around its eyes is left.
fn closeness(shot: &Shot, frame: &Frame, mode: Mode, samples: usize) -> (f32, Option<f32>) {
    let (across, down) = mode.pieces();
    let (w, h) = (PX / across, 2 * PX / down);
    let drawn = |x: usize, y: usize| -> Option<Rgb> {
        let cell = frame.cells[y / (2 * PX) * frame.columns + x / PX];
        let piece = (y % (2 * PX)) / h * across + (x % PX) / w;
        if cell.pieces >> piece & 1 == 1 { cell.ink } else { cell.paper }
    };
    let longer = shot.width.max(shot.height);
    let small = |x: usize, y: usize| y * samples / longer * samples + x * samples / longer;
    let mut close = 0.0;
    for ground in [0.1, 0.93] {
        // For each pixel of the small picture: the sum of the drawing, of the characters, and how many.
        let mut sums = vec![[0.0f64; 7]; samples * samples];
        for (i, p) in shot.pixels.iter().enumerate() {
            let (x, y) = (i % shot.width, i / shot.width);
            let made = drawn(x, y).map(|c| c.map(|c| f32::from(c) / 255.0));
            let sum = &mut sums[small(x, y)];
            for c in 0..3 {
                sum[c] += f64::from(p[c] * p[3] + ground * (1.0 - p[3]));
                sum[3 + c] += f64::from(made.map_or(ground, |m| m[c]));
            }
            sum[6] += 1.0;
        }
        let (mut all, mut count) = ([0.0f64; 5], 0.0f64);
        for sum in sums.iter().filter(|sum| sum[6] > 0.0) {
            for c in 0..3 {
                let (a, b) = (sum[c] / sum[6], sum[3 + c] / sum[6]);
                let add = [a, b, a * a, b * b, a * b];
                (0..5).for_each(|n| all[n] += add[n]);
                count += 1.0;
            }
        }
        let [a, b, aa, bb, ab] = all.map(|s| s / count);
        let together = (ab - a * b) / ((aa - a * a) * (bb - b * b)).sqrt().max(1e-9);
        close += together as f32 / 2.0;
    }
    let eyes = shot.eyes.and_then(|[l, t, r, b]| {
        let (mut real, mut made) = (Vec::new(), Vec::new());
        for y in (t.max(0.0) as usize)..(b.max(0.0).ceil() as usize).min(shot.height) {
            for x in (l.max(0.0) as usize)..(r.max(0.0).ceil() as usize).min(shot.width) {
                let p = shot.pixels[y * shot.width + x];
                if p[3] > 0.5 {
                    real.push(light(&p));
                    made.push(drawn(x, y).map_or(0.5, |c| light(&c.map(|c| f32::from(c) / 255.0))));
                }
            }
        }
        real.sort_by(f32::total_cmp);
        made.sort_by(f32::total_cmp);
        let range = |all: &[f32]| all[all.len() * 95 / 100] - all[all.len() * 5 / 100];
        (real.len() > 20 && range(&real) > 0.15).then(|| (range(&made) / range(&real)).min(1.0))
    });
    (close, eyes)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    let after =
        |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str);
    let takes_value = ["--mode", "--colors", "--palette", "--frames", "--measure", "--eyes"];
    let plain: Vec<&str> = args
        .iter()
        .enumerate()
        .filter(|(i, a)| !a.starts_with("--") && !(*i > 0 && takes_value.contains(&&*args[i - 1])))
        .map(|(_, a)| a.as_str())
        .collect();

    let no_color = std::env::var("NO_COLOR").is_ok_and(|x| !x.is_empty());
    let has_all = std::env::var("COLORTERM").is_ok_and(|x| x == "truecolor" || x == "24bit");
    let paint = match after("--colors") {
        Some("true") => Paint::True,
        Some("256") => Paint::Few,
        Some("none") => Paint::Plain,
        Some(other) => bail!("there's no --colors {other}"),
        None if no_color => Paint::Plain,
        None if has_all => Paint::True,
        None => Paint::Few,
    };
    let mode = match after("--mode") {
        Some("half") => Mode::Half,
        Some("quad") => Mode::Quad,
        Some("sext") => Mode::Sext,
        Some("braille") => Mode::Braille,
        Some("lines") => Mode::Lines,
        Some("ascii") => Mode::Ascii,
        Some("shadow") => Mode::Shadow,
        Some("buddy") => Mode::Buddy,
        Some("hand") => Mode::Hand,
        Some(other) => bail!("there's no --mode {other}"),
        None => Mode::Buddy,
    };
    let paint = match () {
        () if has("--html") => Paint::Html,
        () if mode.has_color() => paint,
        () => Paint::Plain,
    };
    let eyes = match after("--eyes") {
        Some("none") => Eyes::None,
        Some("dark") => Eyes::Dark,
        Some("drawn") | None => Eyes::Drawn,
        Some(other) => bail!("there's no --eyes {other}"),
    };
    let how = How { mode, eyes, solid: 0.45 };
    let palette: Option<usize> = after("--palette").map(str::parse).transpose()?;
    let form_of = |name: &str| Form::ALL.into_iter().find(|f| f.file() == name);
    let move_of = |name: &str| {
        Move::ALL.into_iter().find(|m| format!("{m:?}").eq_ignore_ascii_case(&name.replace('-', "")))
    };

    if has("--names") {
        // For a viewer: every clankemon, with the names of its three forms, and its place in the list.
        for id in Pack::get().ids() {
            if let (Some([baby, name, last]), Some(order)) = (Pack::get().names(id), Pack::get().order(id)) {
                println!("{id}\t{baby}\t{name}\t{last}\t{order}");
            }
        }
        return Ok(());
    }
    if has("--measure") {
        let forms = after("--measure").unwrap_or("baby,grown,last");
        println!("id\tform\tcolumns\tmode\tpart\tclose\teyes");
        for id in Pack::get().ids() {
            for form in forms.split(',').filter_map(form_of) {
                for only_head in [false, true] {
                    for columns in [12, 20, 32] {
                        let Ok(mut stage) =
                            Stage::new(id, form, Move::Idle, columns, only_head, columns.div_ceil(2))
                        else {
                            eprintln!("{id} {form:?}: no stage");
                            continue;
                        };
                        let shot = stage.shot(0.0);
                        for (mode, looks) in [(Mode::Quad, Eyes::Dark), (Mode::Quad, Eyes::Drawn)] {
                            let made = frame(&shot, How { mode, eyes: looks, ..how });
                            let (close, eyes) =
                                closeness(&shot, &made, mode, if only_head { 32 } else { 48 });
                            let eyes = eyes.map_or("-".into(), |e| format!("{e:.3}"));
                            let part = if only_head { "head" } else { "all" };
                            let mode = format!("{mode:?}{}", if looks == Eyes::Drawn { "+" } else { "" });
                            println!("{id}\t{}\t{columns}\t{mode}\t{part}\t{close:.3}\t{eyes}", form.file());
                        }
                    }
                }
            }
        }
        return Ok(());
    }

    let id = plain.first().context("it needs a clankemon, such as `terminal purrrl`")?;
    let form = plain.get(1).map_or(Some(Form::Grown), |x| form_of(x)).context("baby, grown or last")?;
    let does = plain.get(2).map_or(Some(Move::Idle), |x| move_of(x)).context("there's no such movement")?;
    let columns: usize = plain.get(3).map_or(Ok(20), |x| x.parse())?;
    let most: usize = after("--frames").map_or(Ok(4), str::parse)?;

    if matches!(mode, Mode::Buddy | Mode::Hand) {
        let typed = match mode {
            Mode::Hand => by_hand(id, form).context("nobody typed this one by hand")?,
            _ => typed(id, form, columns)?,
        };
        if has("--all-frames") {
            let moves =
                [Move::Idle, Move::Working, Move::NeedsYou, Move::Celebrating, Move::Stuck, Move::Sleeping];
            for does in moves {
                for (frame, seconds) in acted(&typed, does) {
                    print!("# {does:?} {seconds:.2}\n{}", text(&frame, paint));
                }
            }
        } else if has("--play") {
            play(&acted(&typed, does), paint)?;
        } else {
            // Without the line above it, which is only for signs.
            let frame = &acted(&typed, does)[0].0;
            let still = Frame {
                columns: frame.columns,
                rows: frame.rows - 1,
                cells: frame.cells[frame.columns..].to_vec(),
            };
            print!("{}", text(if does == Move::Idle { &still } else { frame }, paint));
        }
        return Ok(());
    }

    if has("--all-frames") {
        // Everything that a terminal would need of this one, to see how much that is.
        let moves =
            [Move::Idle, Move::Working, Move::NeedsYou, Move::Celebrating, Move::Stuck, Move::Sleeping];
        for does in moves {
            let mut stage = Stage::new(id, form, does, columns, has("--head"), columns.div_ceil(2))?;
            for (frame, seconds) in chosen(&mut stage, how, most, palette) {
                print!("# {does:?} {seconds:.2}\n{}", text(&frame, paint));
            }
        }
        return Ok(());
    }

    let mut stage = Stage::new(id, form, does, columns, has("--head"), columns.div_ceil(2))?;
    if !has("--play") {
        let at = std::env::var("AT").ok().and_then(|x| x.parse().ok()).unwrap_or(0.0);
        let mut frames = [frame(&stage.shot(at), how)];
        if let Some(most) = palette {
            fewer_colors(&mut frames, most);
        }
        print!("{}", text(&frames[0], paint));
        return Ok(());
    }
    play(&chosen(&mut stage, how, most, palette), paint)
}

/// Plays these pictures in the terminal, again and again. `ROUNDS=2` stops after two times.
fn play(frames: &[(Frame, f32)], paint: Paint) -> Result<()> {
    let mut out = std::io::stdout().lock();
    write!(out, "\x1b[?25l")?;
    let rounds = std::env::var("ROUNDS").ok().and_then(|x| x.parse().ok()).unwrap_or(usize::MAX);
    for round in 0..rounds {
        for (i, (frame, seconds)) in frames.iter().enumerate() {
            if round + i > 0 {
                write!(out, "\x1b[{}A", frame.rows)?;
            }
            // Each line is emptied first, because the one before can be longer.
            write!(out, "{}", text(frame, paint).replace('\n', "\x1b[K\n"))?;
            out.flush()?;
            std::thread::sleep(std::time::Duration::from_secs_f32(*seconds));
        }
    }
    write!(out, "\x1b[?25h")?;
    Ok(())
}

// ---- A small drawing with symbols, as if somebody had typed it ----

/// The one that somebody typed. A file `typed.txt` next to this program is read instead of the one that's built in, so
/// that new ones can be tried without building.
fn by_hand(id: &str, form: Form) -> Option<Typed> {
    let beside = std::env::current_exe().ok()?.with_file_name("typed.txt");
    match std::fs::read_to_string(beside) {
        Ok(text) => Typed::find(&text, id, form),
        Err(_) => Typed::of(id, form),
    }
}

/// The pictures of a movement, as frames.
fn acted(typed: &Typed, does: Move) -> Vec<(Frame, f32)> {
    let frame = |picture: Picture| {
        let cell = |(character, ink)| Cell { character, ink, ..EMPTY };
        let (columns, rows) = (picture.rows[0].len(), picture.rows.len());
        let cells = picture.rows.into_iter().flatten().map(cell).collect();
        (Frame { columns, rows, cells }, picture.seconds)
    };
    typed.acts(does).into_iter().map(frame).collect()
}

/// How many of the pixels in a box are set, quickly.
struct Counts {
    wide: usize,
    high: usize,
    sums: Vec<u32>,
}

impl Counts {
    fn new(mask: &[bool], wide: usize, high: usize) -> Self {
        let mut sums = vec![0; (wide + 1) * (high + 1)];
        for y in 0..high {
            for x in 0..wide {
                let above = sums[y * (wide + 1) + x + 1] + sums[(y + 1) * (wide + 1) + x];
                sums[(y + 1) * (wide + 1) + x + 1] =
                    above - sums[y * (wide + 1) + x] + u32::from(mask[y * wide + x]);
            }
        }
        Self { wide, high, sums }
    }

    /// How many are set at most `far` away from a pixel, and how many pixels that is.
    fn around(&self, x: usize, y: usize, far: usize) -> (u32, u32) {
        let (left, top) = (x.saturating_sub(far), y.saturating_sub(far));
        let (right, bottom) = ((x + far + 1).min(self.wide), (y + far + 1).min(self.high));
        let at = |x: usize, y: usize| self.sums[y * (self.wide + 1) + x];
        let count = at(right, bottom) + at(left, top) - at(right, top) - at(left, bottom);
        (count, ((right - left) * (bottom - top)) as u32)
    }
}

/// A new mask: for each pixel, `keep` hears how many are set around it, and of how many.
fn around(mask: &[bool], wide: usize, high: usize, far: usize, keep: impl Fn(u32, u32) -> bool) -> Vec<bool> {
    let counts = Counts::new(mask, wide, high);
    (0..wide * high)
        .map(|i| {
            let (count, of) = counts.around(i % wide, i / wide, far);
            keep(count, of)
        })
        .collect()
}

/// How different two colors are, where a shade of the same color counts little.
fn unlike(a: [f32; 3], b: [f32; 3]) -> f32 {
    let hue = |c: [f32; 3]| [c[0] - c[1], c[1] - c[2], c[2] - c[0]];
    apart(hue(a), hue(b)) + 0.35 * (light(&a) - light(&b)).abs()
}

/// The first of these words that the text has, and what belongs to it.
fn found<T: Copy>(text: &str, words: &[(&str, T)]) -> Option<T> {
    // Only where a word starts, or "triceratops" would have ice.
    let starts = |word: &str| {
        text.match_indices(word)
            .map(|(at, _)| at)
            .find(|at| !text[..*at].ends_with(|c: char| c.is_alphabetic()))
    };
    words
        .iter()
        .filter_map(|(word, what)| Some((starts(word)?, *what)))
        .min_by_key(|(at, _)| *at)
        .map(|(_, what)| what)
}

/// Symbols for what covers all of it.
const COVERS: &[(&str, char)] = &[
    ("popcorn", '@'),
    ("wool", '@'),
    ("cloud", '@'),
    ("cotton", '@'),
    ("moss", '"'),
    ("grass", '"'),
    ("hedge", '"'),
    ("scale", 'v'),
    ("brick", '#'),
    ("knit", '#'),
    ("yarn", '#'),
    ("wicker", '#'),
    ("woven", '#'),
    ("quilt", '+'),
    ("patch", '+'),
    ("stripe", '='),
    ("spot", ':'),
    ("bubble", 'o'),
    ("leaf", '&'),
    ("leaves", '&'),
];

/// Symbols for a part of it that has another color.
const PARTS: &[(&str, char)] = &[
    ("sail", '|'),
    ("fan", '|'),
    ("web", '#'),
    ("net", '#'),
    ("lace", '#'),
    ("flame", '^'),
    ("fire", '^'),
    ("spark", '*'),
    ("lightning", '*'),
    ("crystal", '*'),
    ("gem", '*'),
    ("ice", '*'),
    ("star", '*'),
    ("petal", '*'),
    ("flower", '*'),
    ("glass", '~'),
    ("water", '~'),
    ("wave", '~'),
    ("silver", '='),
    ("metal", '='),
    ("steel", '='),
    ("wax", 'i'),
    ("candle", 'i'),
    ("feather", '/'),
    ("wing", '>'),
    ("pollen", '.'),
];

/// What's below its eyes.
const MOUTHS: &[(&str, char)] = &[
    ("cat", 'w'),
    ("fox", 'w'),
    ("lynx", 'w'),
    ("panther", 'w'),
    ("lion", 'w'),
    ("tiger", 'w'),
    ("rabbit", 'w'),
    ("mouse", 'w'),
    ("bear", 'w'),
    ("dog", 'u'),
    ("retriever", 'u'),
    ("hound", 'u'),
    ("wolf", 'w'),
    ("bird", 'v'),
    ("owl", 'v'),
    ("duck", 'v'),
    ("chick", 'v'),
    ("rooster", 'v'),
    ("penguin", 'v'),
    ("platypus", 'v'),
    ("sheep", 'v'),
    ("goat", 'v'),
    ("frog", '_'),
];

/// The biggest piece of a shape that hangs together.
fn biggest(mask: &[bool], wide: usize, high: usize) -> Vec<bool> {
    let mut piece = vec![0u32; mask.len()];
    let (mut best, mut best_size, mut next) = (0, 0, 0);
    for start in 0..mask.len() {
        if !mask[start] || piece[start] != 0 {
            continue;
        }
        next += 1;
        let (mut size, mut open) = (0, vec![start]);
        piece[start] = next;
        while let Some(i) = open.pop() {
            size += 1;
            let (x, y) = (i % wide, i / wide);
            let around = [
                (x > 0, i.wrapping_sub(1)),
                (x + 1 < wide, i + 1),
                (y > 0, i.wrapping_sub(wide)),
                (y + 1 < high, i + wide),
            ];
            for (_, n) in around.into_iter().filter(|(is_there, _)| *is_there) {
                if mask[n] && piece[n] == 0 {
                    piece[n] = next;
                    open.push(n);
                }
            }
        }
        if size > best_size {
            (best, best_size) = (next, size);
        }
    }
    piece.iter().map(|p| *p == best && best != 0).collect()
}

/// The line around a shape, from pixel to pixel, clockwise.
fn contour(mask: &[bool], wide: usize, high: usize) -> Vec<(f32, f32)> {
    let is_in = |x: i32, y: i32| {
        (0..wide as i32).contains(&x) && (0..high as i32).contains(&y) && mask[y as usize * wide + x as usize]
    };
    let Some(start) = mask.iter().position(|m| *m) else { return Vec::new() };
    let start = ((start % wide) as i32, (start / wide) as i32);
    let steps = [(-1, 0), (-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1)];
    let (mut at, mut from, mut points) = (start, 0, vec![start]);
    for _ in 0..4 * mask.len() {
        let Some(turn) =
            (0..8).map(|k| (from + k) % 8).find(|d| is_in(at.0 + steps[*d].0, at.1 + steps[*d].1))
        else {
            break;
        };
        at = (at.0 + steps[turn].0, at.1 + steps[turn].1);
        from = (turn + 5) % 8;
        if at == start {
            break;
        }
        points.push(at);
    }
    points.into_iter().map(|(x, y)| (x as f32 + 0.5, y as f32 + 0.5)).collect()
}

/// The same line with fewer points: none of the left-out ones is further than `far` from it.
fn simpler(points: &[(f32, f32)], far: f32) -> Vec<(f32, f32)> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    (keep[0], keep[points.len() - 1]) = (true, true);
    let mut open = vec![(0, points.len() - 1)];
    while let Some((a, b)) = open.pop() {
        let ((ax, ay), (bx, by)) = (points[a], points[b]);
        let long = (bx - ax).hypot(by - ay).max(0.001);
        let off = |i: usize| ((points[i].0 - ax) * (by - ay) - (points[i].1 - ay) * (bx - ax)).abs() / long;
        if let Some(most) = (a + 1..b).max_by(|i, j| off(*i).total_cmp(&off(*j))).filter(|i| off(*i) > far) {
            keep[most] = true;
            open.extend([(a, most), (most, b)]);
        }
    }
    points.iter().zip(keep).filter(|(_, keep)| *keep).map(|(p, _)| *p).collect()
}

/// Writes the line around a shape with characters: a few long strokes. The first line of the answer is one above
/// the picture, because a flat edge at the top of a line is a `_` in the line above.
fn strokes(mask: &[bool], wide: usize, high: usize, columns: usize, rows: usize) -> Vec<char> {
    let line = contour(mask, wide, high);
    if line.len() < 8 {
        return vec![' '; columns * (rows + 1)];
    }
    // A closed line is made simpler in two halves.
    let far = |i: &usize| (line[*i].0 - line[0].0).hypot(line[*i].1 - line[0].1);
    let half = (0..line.len()).max_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0);
    let mut corners = simpler(&line[..=half], PX as f32 * 0.5);
    let back: Vec<_> = line[half..].iter().chain([&line[0]]).copied().collect();
    corners.extend(simpler(&back, PX as f32 * 0.5).into_iter().skip(1));

    let mut written: Vec<Vec<char>> = vec![Vec::new(); columns * (rows + 1)];
    let mut write = |column: f32, row: f32, c: char| {
        let (column, row) = (column.floor() as i32, row.floor() as i32 + 1);
        if (0..columns as i32).contains(&column) && (0..=rows as i32).contains(&row) {
            written[row as usize * columns + column as usize].push(c);
        }
    };
    for pair in corners.windows(2) {
        // In characters across, and lines down.
        let ((x0, y0), (x1, y1)) = (
            (pair[0].0 / PX as f32, pair[0].1 / (2 * PX) as f32),
            (pair[1].0 / PX as f32, pair[1].1 / (2 * PX) as f32),
        );
        let (dx, dy) = (x1 - x0, y1 - y0);
        if dy.abs() * 1.5 >= dx.abs() {
            // Steep: one character in each line that it crosses.
            let lean = dx / dy;
            let c = if lean.abs() < 0.4 {
                '|'
            } else if lean < 0.0 {
                '/'
            } else {
                '\\'
            };
            let (top, bottom) = (y0.min(y1), y0.max(y1));
            let centers: Vec<f32> =
                (0..rows).map(|r| r as f32 + 0.5).filter(|y| (top..=bottom).contains(y)).collect();
            for y in &centers {
                write(x0 + (y - y0) * lean, *y, c);
            }
            if centers.is_empty() && dy.abs() > 0.45 {
                write((x0 + x1) / 2.0, (y0 + y1) / 2.0, c);
            }
        } else {
            // Flat: one character in each column that it crosses, low, in the middle, or low in the line above.
            let (left, right) = (x0.min(x1), x0.max(x1));
            for x in (0..columns).map(|c| c as f32 + 0.5).filter(|x| (left..=right).contains(x)) {
                // A stroke that's nearly level is the same character all the way.
                let y = if dy.abs() < 0.5 { (y0 + y1) / 2.0 } else { y0 + (x - x0) * dy / dx };
                match y - y.floor() {
                    part if part > 0.62 => write(x, y, '_'),
                    part if part < 0.3 => write(x, y - 1.0, '_'),
                    _ => write(x, y, '-'),
                }
            }
        }
    }
    let has = |i: usize, c: char| written[i].contains(&c);
    (0..written.len())
        .map(|i| {
            let (above, below) = (
                i >= columns && !written[i - columns].is_empty(),
                written.get(i + columns).is_some_and(|w| !w.is_empty()),
            );
            match () {
                () if has(i, '/') && has(i, '\\') && !above => '^',
                () if has(i, '/') && has(i, '\\') && !below => 'v',
                () if has(i, '/') && has(i, '\\') => '|',
                () if has(i, '|') => '|',
                () if has(i, '/') => '/',
                () if has(i, '\\') => '\\',
                () if has(i, '_') => '_',
                () if has(i, '-') => '-',
                () => ' ',
            }
        })
        .collect()
}

/// Types a clankemon with symbols: its shape as a line around it, its eyes on purpose, and a symbol for what it's
/// made of. Its head is drawn larger than it is, and thin parts thicker, as a caricature does.
fn typed(id: &str, form: Form, columns: usize) -> Result<Typed> {
    let most_rows = ((columns as f32 * 0.42).round() as usize).max(4);
    let mut stage = Stage::new(id, form, Move::Idle, columns, false, most_rows)?;
    let shot = stage.shot(0.0);
    let (wide, high) = (shot.width, shot.height);
    let (columns, rows) = (stage.columns, stage.rows);
    let (mut pixels, mut eye) = (shot.pixels.clone(), shot.eye.clone());
    eye.resize(wide * high, 0);

    // A larger head. It stays inside of the picture.
    let only_head = head::only_head(&stage.svg, form).ok().and_then(|svg| Drawing::parse(&svg).ok());
    let only_head =
        only_head.map(|drawing| cut(drawing.player(stage.width).draw(0.0), stage.corner, wide, high));
    let body = pixels.iter().filter(|p| p[3] > 0.5).count();
    let mut head_size = body / 3;
    if let Some(head) = &only_head {
        let is_head: Vec<usize> = (0..wide * high).filter(|i| head[*i][3] > 0.5).collect();
        if !is_head.is_empty() {
            head_size = is_head.len();
        }
        if !is_head.is_empty() && is_head.len() * 100 < body * 45 {
            let (xs, ys) = (is_head.iter().map(|i| i % wide), is_head.iter().map(|i| i / wide));
            let (x0, x1) = (xs.clone().min().unwrap_or(0) as f32, xs.max().unwrap_or(0) as f32 + 1.0);
            let (y0, y1) = (ys.clone().min().unwrap_or(0) as f32, ys.max().unwrap_or(0) as f32 + 1.0);
            let grow = 1.3f32.min(wide as f32 / (x1 - x0)).min(high as f32 / (y1 - y0));
            let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            let (half_wide, half_high) = ((x1 - x0) * grow / 2.0, (y1 - y0) * grow / 2.0);
            let (nx, ny) =
                (cx.clamp(half_wide, wide as f32 - half_wide), cy.clamp(half_high, high as f32 - half_high));
            eye.fill(0);
            for i in 0..wide * high {
                let (x, y) = ((i % wide) as f32 + 0.5, (i / wide) as f32 + 0.5);
                let (sx, sy) = (cx + (x - nx) / grow, cy + (y - ny) / grow);
                if sx < 0.0 || sy < 0.0 || sx >= wide as f32 || sy >= high as f32 {
                    continue;
                }
                let from = sy as usize * wide + sx as usize;
                if head[from][3] > 0.5 {
                    pixels[i] = shot.pixels[from];
                    eye[i] = shot.eye.get(from).copied().unwrap_or(0);
                }
            }
            head_size = (head_size as f32 * grow * grow) as usize;
        }
    }

    // Thin parts get thicker, so that a tail or a horn isn't lost. Then small bumps are smoothed away.
    let real: Vec<bool> = pixels.iter().map(|p| p[3] > 0.5).collect();
    let eroded = around(&real, wide, high, 5, |count, of| count == of);
    let opened = around(&eroded, wide, high, 5, |count, _| count > 0);
    let thin: Vec<bool> = real.iter().zip(&opened).map(|(real, opened)| *real && !opened).collect();
    // Legs stay as thin as they are, or the room between them closes. What sticks out at the top gets longer too.
    let thin: Vec<bool> =
        thin.iter().enumerate().map(|(i, thin)| *thin && i / wide < high * 65 / 100).collect();
    let thick = around(&thin, wide, high, 3, |count, _| count > 12);
    let is_high = |i: usize, up: usize| i / wide + up < high / 2 && thick[i + up * wide];
    let both: Vec<bool> = (0..wide * high).map(|i| real[i] || thick[i] || is_high(i, PX / 2)).collect();
    let mask = around(&both, wide, high, 1, |count, of| count * 2 > of);

    // Its two or three colors, without its dark lines.
    let lights: Vec<f32> = (0..wide * high).filter(|i| real[*i]).map(|i| light(&pixels[i])).collect();
    let mut sorted = lights.clone();
    sorted.sort_by(f32::total_cmp);
    let usual = sorted.get(sorted.len() / 2).copied().unwrap_or(0.5);
    let is_color = |i: usize| real[i] && eye[i] == 0 && (usual <= 0.3 || light(&pixels[i]) > usual * 0.55);
    let color = |i: usize| [pixels[i][0], pixels[i][1], pixels[i][2]];
    let some: Vec<usize> = (0..wide * high).step_by(3).filter(|i| is_color(*i)).collect();
    let mut centers = vec![mean(some.iter().map(|i| color(*i)))];
    for _ in 0..2 {
        let far = |i: &&usize| centers.iter().map(|c| unlike(*c, color(**i))).fold(f32::MAX, f32::min);
        if let Some(next) = some.iter().max_by(|a, b| far(a).total_cmp(&far(b))) {
            centers.push(color(*next));
        }
    }
    let closest = |centers: &[[f32; 3]], c: [f32; 3]| {
        (0..centers.len())
            .min_by(|a, b| unlike(centers[*a], c).total_cmp(&unlike(centers[*b], c)))
            .unwrap_or(0)
    };
    let mut sizes = vec![0; centers.len()];
    for _ in 0..6 {
        let mut groups = vec![Vec::new(); centers.len()];
        some.iter().for_each(|i| groups[closest(&centers, color(*i))].push(color(*i)));
        sizes = groups.iter().map(Vec::len).collect();
        centers = groups
            .iter()
            .zip(&centers)
            .map(|(g, old)| if g.is_empty() { *old } else { mean(g.iter().copied()) })
            .collect();
    }
    // The biggest one is its main color. One that's small, or nearly the same as a bigger one, doesn't count.
    let mut order: Vec<usize> = (0..centers.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(sizes[*i]));
    let mut zones: Vec<[f32; 3]> = Vec::new();
    for i in order {
        let is_new = zones.iter().all(|z| unlike(*z, centers[i]) > 0.16);
        if zones.is_empty() || is_new && sizes[i] * 100 >= some.len() * 6 {
            zones.push(centers[i]);
        }
    }
    let zone_of = |left: usize, top: usize| {
        let mut votes = [0; 3];
        for y in top..top + 2 * PX {
            for x in left..left + PX {
                if is_color(y * wide + x) {
                    votes[closest(&zones, color(y * wide + x))] += 1;
                }
            }
        }
        (0..3).max_by_key(|z| (votes[*z], 3 - z)).unwrap_or(0)
    };

    // The line around it, and a symbol where it has another color.
    let words = Pack::get().words(id).unwrap_or_default().to_lowercase();
    let (cover, part) = (found(&words, COVERS).unwrap_or(' '), found(&words, PARTS).unwrap_or(' '));
    let roles = [Role::Main, Role::Special, Role::Extra];
    let mask = biggest(&mask, wide, high);
    let lines = strokes(&mask, wide, high, columns, rows);
    let counts = Counts::new(&mask, wide, high);
    // One more line at the top, as the strokes have.
    let rows = rows + 1;
    let mut grid = vec![(' ', Role::Main); columns * rows];
    let mut is_inside = vec![false; columns * rows];
    for i in columns..columns * rows {
        let (left, top) = (i % columns * PX, (i / columns - 1) * 2 * PX);
        let zone = zone_of(left, top);
        let (covered, of) = counts.around(left + PX / 2, top + PX, PX / 2);
        is_inside[i] = lines[i] == ' ' && covered * 10 >= of * 8;
        grid[i] = match lines[i] {
            ' ' if is_inside[i] => (if zone == 0 { cover } else { part }, roles[zone]),
            c => (c, roles[zone]),
        };
    }
    // A symbol for what it's made of only where that's a part of it. All over, it would be a gray box.
    let inside = is_inside.iter().filter(|i| **i).count();
    for role in roles {
        let cells: Vec<usize> = (0..grid.len()).filter(|i| is_inside[*i] && grid[*i].1 == role).collect();
        if cells.len() * 100 > inside * 45 {
            cells.into_iter().for_each(|i| grid[i].0 = ' ');
        }
    }
    // A `_` in the line above belongs to what's below it.
    for i in 0..columns * (rows - 1) {
        if lines[i] != ' ' && !is_inside[i] && grid[i].1 == Role::Main {
            grid[i] = (lines[i], grid[i + columns].1);
        }
    }
    let eye_row = |y: usize| y / (2 * PX) + 1;

    // Its eyes: where they are, and how they look.
    let which = [PUPIL, LIGHT, CLOSED].into_iter().find(|what| eye.iter().filter(|e| *e == what).count() > 8);
    let mut eye_color = [0.95; 3];
    if let Some(which) = which {
        let has = |x: usize| (0..high).any(|y| eye[y * wide + x] == which);
        let mut groups: Vec<(usize, usize)> = Vec::new();
        let mut x = 0;
        while x < wide {
            if has(x) {
                let end = (x..wide).find(|x| !(*x..(*x + 3).min(wide)).any(has)).unwrap_or(wide);
                groups.push((x, end));
                x = end;
            }
            x += 1;
        }
        let pixels_of = |(from, to): (usize, usize)| -> Vec<usize> {
            (0..wide * high).filter(|i| (from..to).contains(&(i % wide)) && eye[*i] == which).collect()
        };
        groups.sort_by_key(|g| std::cmp::Reverse(pixels_of(*g).len()));
        groups.truncate(2);
        groups.sort_unstable();
        let all: Vec<Vec<usize>> = groups.iter().map(|g| pixels_of(*g)).collect();
        let biggest = all.iter().max_by_key(|g| g.len()).cloned().unwrap_or_default();
        let (ys, xs) = (biggest.iter().map(|i| i / wide), biggest.iter().map(|i| i % wide));
        let tall = (ys.clone().max().unwrap_or(0) - ys.min().unwrap_or(0) + 1) as f32;
        let across = (xs.clone().max().unwrap_or(0) - xs.min().unwrap_or(0) + 1) as f32;
        let share = biggest.len() as f32 / head_size.max(1) as f32;
        let symbol = match () {
            () if which == CLOSED || tall / across < 0.5 => '-',
            () if share > 0.035 => 'O',
            () if share < 0.006 => '.',
            () => 'o',
        };
        let colors = mean(all.iter().flatten().map(|i| color(*i)));
        let strong =
            |c: [f32; 3]| c.iter().copied().fold(0.0, f32::max) - c.iter().copied().fold(1.0, f32::min);
        let lit = mean((0..wide * high).filter(|i| eye[*i] == LIGHT).map(color));
        eye_color = if strong(colors) > 0.15 {
            colors
        } else if strong(lit) > 0.2 {
            lit
        } else {
            [0.95; 3]
        };
        let cell = |g: &Vec<usize>| {
            let n = g.len().max(1);
            let (x, y) = (
                g.iter().map(|i| i % wide).sum::<usize>() / n,
                g.iter().map(|i| i / wide).sum::<usize>() / n,
            );
            ((x / PX).min(columns - 1), eye_row(y).min(rows - 1))
        };
        let mut places: Vec<(usize, usize)> = all.iter().map(cell).collect();
        if let [(a, row), (b, _)] = places[..] {
            // Two eyes are in the same line, with at least one character between them.
            let a =
                if b < a + 2 { ((a + b) / 2).saturating_sub(1).min(columns.saturating_sub(3)) } else { a };
            let b = b.max(a + 2).min(columns - 1);
            places = vec![(a, row), (b, row)];
            (a + 1..b).for_each(|x| grid[row * columns + x].0 = ' ');
            let below = (row + 1) * columns + (a + b) / 2;
            if below < grid.len() && is_inside[below] {
                grid[below] = (found(&words, MOUTHS).unwrap_or('-'), Role::Extra);
            }
        }
        for (x, y) in places {
            grid[y * columns + x] = (symbol, Role::Eyes);
        }
    }

    let mut colors =
        [zones[0], *zones.get(1).unwrap_or(&zones[0]), eye_color, *zones.get(2).unwrap_or(&zones[0])];
    // What's special should stand out from the rest.
    if zones.len() > 1 && unlike(colors[0], colors[1]) < 0.25 {
        colors[1] = colors[1].map(|c| (c * 1.25).min(1.0));
    }
    let rows = grid.chunks(columns).map(<[(char, Role)]>::to_vec);
    let rows = rows.skip_while(|row| row.iter().all(|c| c.0 == ' ')).collect();
    Ok(Typed { rows, colors: colors.map(rgb) })
}
