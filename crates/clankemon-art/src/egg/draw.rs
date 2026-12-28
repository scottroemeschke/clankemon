//! Puts an egg together: the shell with everything on it, and what's in the air around it.

use super::{
    Color, Effect, Egg, Extra, Pattern, Shape, Surface,
    shape::{FOOT, Outline, Point, bounds},
};

pub const WIDTH: f32 = 200.0;
pub const HEIGHT: f32 = 260.0;
/// Nothing is closer to the side of the picture, so that there's some room to shake.
const MARGIN: f32 = 6.0;
/// Where the light comes from.
const LIGHT: Point = (-0.8, -0.6);
/// Of a shell in the biggest size.
const OUTLINE: f32 = 6.2;

/// How far along each part is, from 0 to 1.
pub struct Grown {
    size: f32,
    colors: f32,
    pattern: f32,
    extra: f32,
    surface: f32,
    effect: f32,
}

impl Grown {
    pub fn at(progress: f32) -> Self {
        let p = if progress.is_finite() { progress.clamp(0.0, 1.0) } else { 0.0 };
        let step = |from: f32, to: f32| ((p - from) / (to - from)).clamp(0.0, 1.0);
        Self {
            size: 0.88 + 0.12 * p,
            colors: step(0.0, 0.6),
            pattern: step(0.1, 0.55),
            extra: step(0.2, 0.9),
            surface: step(0.4, 0.8),
            effect: step(0.7, 0.9),
        }
    }
}

/// The colors that the drawings in `eggs/` may use, by their names in curly brackets.
struct Palette(Vec<(&'static str, Color)>);

const WHITE: Color = Color([255, 255, 255]);

impl Palette {
    fn new([base, second, accent]: [Color; 3], amount: f32) -> Self {
        let darkest = [base, second, accent].into_iter().min_by(|a, b| a.light().total_cmp(&b.light()));
        let line = darkest.unwrap_or(base).mix(Color([22, 12, 44]), 0.74);
        let glow = if accent.light() < 0.5 { accent.mix(WHITE, 0.35) } else { accent };
        let mut all = Vec::new();
        let names = [
            (base, ["{base}", "{base-light}", "{base-dark}"]),
            (second, ["{second}", "{second-light}", "{second-dark}"]),
            (accent, ["{accent}", "{accent-light}", "{accent-dark}"]),
        ];
        for (color, [plain, light, dark]) in names {
            all.push((plain, color));
            all.push((light, color.mix(Color([255, 250, 240]), 0.45)));
            all.push((dark, color.mix(line, 0.36)));
        }
        all.push(("{glow}", glow));
        all.push(("{cloud}", glow.mix(WHITE, 0.72)));
        all.push(("{pale}", glow.mix(Color([240, 250, 255]), 0.85)));
        all.push(("{water}", Color([110, 205, 240]).mix(glow, 0.2)));
        all.push(("{metal}", Color([190, 199, 222])));
        all.push(("{line}", line));
        for (name, color) in &mut all {
            let pale = match *name {
                "{line}" => Color([92, 84, 104]),
                name if name.ends_with("-light}") => Color([240, 237, 232]),
                name if name.ends_with("-dark}") => Color([190, 184, 186]),
                _ => Color([222, 218, 213]),
            };
            *color = pale.mix(*color, amount);
        }
        Self(all)
    }

    fn find(&self, name: &str) -> Option<Color> {
        self.0.iter().find(|(n, _)| n[1..].trim_end_matches('}') == name).map(|(_, color)| *color)
    }

    fn get(&self, name: &str) -> Color {
        self.find(name).unwrap_or(WHITE)
    }

    fn paint(&self, art: &str) -> String {
        self.0.iter().fold(art.to_string(), |art, (name, color)| art.replace(name, &color.to_string()))
    }
}

/// The inside of a drawing's file, without the `<svg>` around it.
fn inside(file: &str) -> &str {
    let start = file.find('>').map_or(0, |i| i + 1);
    file[start..].trim().trim_end_matches("</svg>").trim()
}

/// Left, top, right and bottom of a drawing's `viewBox`.
fn reach(file: &str) -> [f32; 4] {
    let mut n = attribute(file, "viewBox").unwrap_or_default().split(' ').filter_map(|n| n.parse().ok());
    let mut next = || n.next().unwrap_or(0.0);
    let (left, top, width, height) = (next(), next(), next(), next());
    [left, top, left + width, top + height]
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[start..].split('"').next()
}

/// One place where a drawing sits.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: Point,
    /// Clockwise, in degrees.
    pub turn: f32,
    pub scale: f32,
    /// Mirrored, for the left side.
    pub flip: bool,
}

impl Spot {
    fn new(at: Point, turn: f32, scale: f32, flip: bool) -> Self {
        Self { at, turn, scale, flip }
    }

    fn place(&self, (x, y): Point) -> Point {
        let (sin, cos) = self.turn.to_radians().sin_cos();
        let (x, y) = (if self.flip { -x } else { x } * self.scale, y * self.scale);
        (self.at.0 + x * cos - y * sin, self.at.1 + x * sin + y * cos)
    }

    fn corners(&self, [l, t, r, b]: [f32; 4]) -> [Point; 4] {
        [(l, t), (r, t), (r, b), (l, b)].map(|p| self.place(p))
    }

    /// A direction in the picture, as seen from inside of this spot.
    fn local(&self, (x, y): Point) -> Point {
        let (sin, cos) = (-self.turn).to_radians().sin_cos();
        let (x, y) = (x * cos - y * sin, x * sin + y * cos);
        (if self.flip { -x } else { x } / self.scale, y / self.scale)
    }

    /// Makes it smaller until it's inside the picture.
    fn fit(mut self, reach: [f32; 4]) -> Self {
        for _ in 0..40 {
            let [l, t, r, b] = bounds(self.corners(reach).into_iter());
            if l >= MARGIN && t >= MARGIN && r <= WIDTH - MARGIN && b <= HEIGHT - 4.0 {
                break;
            }
            self.scale *= 0.95;
        }
        self
    }

    fn transform(&self) -> String {
        let (x, y, s) = (self.at.0, self.at.1, self.scale);
        let turn = if self.turn == 0.0 { String::new() } else { format!(" rotate({:.1})", self.turn) };
        format!("translate({x:.1} {y:.1}){turn} scale({:.3} {s:.3})", if self.flip { -s } else { s })
    }
}

/// Where the things on it are, with one spot for each.
fn spots(extra: Extra, shell: &Outline, size: f32) -> Vec<Spot> {
    let edge = |degrees: f32, turn: f32, scale: f32, flip: bool, sunk: f32| {
        let (at, hub) = (shell.edge(degrees), shell.hub());
        let far = (at.0 - hub.0).hypot(at.1 - hub.1).max(1.0);
        let k = 1.0 - sunk * size / far;
        Spot::new((hub.0 + (at.0 - hub.0) * k, hub.1 + (at.1 - hub.1) * k), turn, scale * size, flip)
    };
    let pair = |degrees: f32, turn: f32, scale: f32, sunk: f32| {
        vec![edge(-degrees, -turn, scale, true, sunk), edge(degrees, turn, scale, false, sunk)]
    };
    let crown = |all: &[(f32, f32)], sunk: f32| {
        all.iter().map(|(a, s)| edge(*a, a * 0.85, *s, *a < 0.0, sunk)).collect::<Vec<_>>()
    };
    let [left, top, right, bottom] = shell.bounds();
    let high = bottom - top;
    // Around it, as wide as the shell is there. `wide` is half the width of the drawing.
    let belt = |up: f32, wide: f32| {
        let y = bottom - high * up;
        let (l, r) = shell.sides_at(y);
        vec![Spot::new(((l + r) / 2.0, y), 0.0, (r - l) / 2.0 / wide, false)]
    };
    let ground = |scale: f32| {
        let (l, r) = shell.sides_at(bottom - 9.0 * size);
        let at = |x, flip| Spot::new((x, bottom - 4.0 * size), 0.0, scale * size, flip);
        vec![at(l + 4.0 * size, true), at(r - 4.0 * size, false)]
    };
    match extra {
        Extra::Ears => pair(30.0, 22.0, 1.0, 6.0),
        Extra::RoundEars => pair(38.0, 34.0, 1.0, 4.0),
        Extra::LongEars => pair(17.0, 14.0, 0.95, 7.0),
        Extra::Horns => pair(34.0, 12.0, 0.95, 5.0),
        Extra::RamHorns => pair(44.0, 16.0, 1.0, 5.0),
        Extra::Antlers => pair(20.0, 10.0, 0.95, 6.0),
        Extra::Antennae => pair(14.0, 4.0, 0.95, 6.0),
        Extra::Fins => pair(68.0, 8.0, 1.0, 5.0),
        Extra::Wings => pair(76.0, 0.0, 1.0, 5.0),
        Extra::MothWings => pair(72.0, 0.0, 1.0, 6.0),
        Extra::Claws => pair(82.0, 0.0, 0.95, 4.0),
        Extra::Tusks => pair(112.0, 4.0, 1.0, 4.0),
        Extra::SpiralHorn => vec![edge(0.0, 6.0, 1.0, false, 6.0)],
        Extra::BackFin => vec![edge(8.0, 6.0, 1.0, false, 6.0)],
        Extra::Flame => vec![edge(0.0, 0.0, 0.95, false, 8.0)],
        Extra::Lure => vec![edge(-4.0, 0.0, 1.0, false, 6.0)],
        Extra::Leaves => vec![edge(0.0, 0.0, 1.0, false, 3.0)],
        Extra::Crown => vec![edge(0.0, 0.0, 0.95, false, 5.0)],
        Extra::Shell => vec![edge(38.0, 30.0, 0.95, false, 0.0)],
        Extra::Blossoms => vec![edge(-34.0, -10.0, 0.95, false, 14.0)],
        Extra::Gears => vec![edge(48.0, 0.0, 1.0, false, 16.0)],
        Extra::Sail => vec![Spot::new((shell.edge(0.0).0, top + 34.0 * size), 0.0, 1.05 * size, false)],
        Extra::Spines => crown(
            &[(-62.0, 0.8), (-40.0, 1.0), (-19.0, 0.9), (0.0, 1.15), (19.0, 0.9), (40.0, 1.0), (62.0, 0.8)],
            5.0,
        ),
        Extra::Fan => crown(&[(-58.0, 0.85), (58.0, 0.85), (-29.0, 0.95), (29.0, 0.95), (0.0, 1.05)], 7.0),
        Extra::Feathers => crown(&[(-24.0, 0.8), (26.0, 0.8), (0.0, 1.0)], 7.0),
        Extra::Crystals => crown(&[(-46.0, 0.7), (44.0, 0.8), (-22.0, 1.0), (22.0, 0.75), (0.0, 1.25)], 6.0),
        Extra::Plates => crown(&[(-54.0, 0.7), (54.0, 0.7), (-28.0, 0.95), (28.0, 0.95), (0.0, 1.2)], 7.0),
        Extra::Thorns => {
            crown(&[(-84.0, 0.75), (-52.0, 0.9), (-20.0, 1.0), (14.0, 1.0), (48.0, 0.9), (82.0, 0.75)], 5.0)
        }
        Extra::Mushrooms => {
            vec![
                edge(-52.0, -38.0, 0.62, true, 7.0),
                edge(66.0, 44.0, 0.62, false, 6.0),
                edge(40.0, 26.0, 0.95, false, 7.0),
            ]
        }
        Extra::Curl => vec![edge(-3.0, 0.0, 1.0, false, 6.0)],
        Extra::Twigs => crown(&[(-66.0, 0.8), (-34.0, 1.0), (-8.0, 0.85), (24.0, 1.1), (56.0, 0.85)], 6.0),
        Extra::Battlements => belt(0.82, 62.0),
        Extra::Coral => vec![edge(-34.0, -28.0, 0.72, true, 8.0), edge(28.0, 24.0, 1.05, false, 8.0)],
        Extra::Cap => belt(0.72, 68.0),
        Extra::Slab => belt(0.36, 66.0),
        Extra::Ring => belt(0.46, 70.0),
        Extra::Mane => belt(0.62, 74.0),
        Extra::Steps => {
            let y = top + 13.0 * size;
            vec![Spot::new((shell.edge(0.0).0, y), 0.0, 0.84 * size, false)]
        }
        Extra::Ribs => {
            let y = bottom - high * 0.45;
            let (l, r) = shell.sides_at(y);
            vec![Spot::new((l, y), 0.0, size, true), Spot::new((r, y), 0.0, size, false)]
        }
        Extra::Tail => {
            let (_, r) = shell.sides_at(bottom - 14.0 * size);
            vec![Spot::new((r, bottom - 3.0 * size), 0.0, size, false)]
        }
        Extra::Tentacles | Extra::Roots => ground(1.05),
        Extra::Drip | Extra::Moss | Extra::Curtain => {
            vec![Spot::new((shell.center().0, top), 0.0, (right - left) / 120.0, false)]
        }
    }
}

/// Drawings use two shorthands. `<path cel="base" d="…"/>` becomes a shape with an outline, a shadow and a
/// lit side. `<path tube="base" w="9" d="…"/>` becomes a round, thick line with the same. The light always
/// comes from the same side, however the drawing is turned.
struct Ink<'a> {
    palette: &'a Palette,
    /// The first part of the names in this drawing.
    prefix: &'static str,
    outline: f32,
    defs: String,
}

impl<'a> Ink<'a> {
    fn new(palette: &'a Palette, prefix: &'static str, outline: f32) -> Self {
        Self { palette, prefix, outline, defs: String::new() }
    }

    fn draw(&mut self, art: &str, spot: &Spot, first: usize) -> String {
        let (mut out, mut rest, mut number) = (String::new(), art, first);
        let (lx, ly) = spot.local(LIGHT);
        let outline = self.outline / spot.scale.max(0.2);
        let dark = self.palette.get("line");
        while let Some(start) = ["<path cel=", "<path tube="].iter().filter_map(|t| rest.find(t)).min() {
            let Some(end) = rest[start..].find("/>").map(|i| start + i + 2) else { break };
            out += &self.palette.paint(&rest[..start]);
            let tag = &rest[start..end];
            rest = &rest[end..];
            let d = attribute(tag, "d").unwrap_or_default();
            let width = attribute(tag, "w").and_then(|w| w.parse::<f32>().ok());
            let id = format!("{}{number}", self.prefix);
            number += 1;
            if !self.defs.contains(&format!("\"{id}\"")) {
                self.defs += &format!(r#"<path id="{id}" d="{d}"/>"#);
                if tag.starts_with("<path cel") {
                    self.defs += &format!(r##"<clipPath id="{id}c"><use href="#{id}"/></clipPath>"##);
                }
            }
            let color = attribute(tag, "cel").or(attribute(tag, "tube")).unwrap_or("base");
            let plain = self.palette.get(color);
            let shade = self.palette.find(&format!("{color}-dark")).unwrap_or(plain.mix(dark, 0.3));
            let away = |far: f32| format!(r#"transform="translate({:.1} {:.1})""#, lx * far, ly * far);
            if tag.starts_with("<path cel") {
                let outline = width.map_or(outline, |w| w / spot.scale.max(0.2));
                let far = if width.is_some() { 3.0 } else { 6.0 };
                let (thin, inner) = (outline * 0.45, -outline * 0.75 * spot.scale);
                out += &format!(
                    r##"<g clip-path="url(#{id}c)"><use href="#{id}" fill="{shade}"/><use href="#{id}" fill="{plain}" {}/><use href="#{id}" fill="none" stroke="{WHITE}" stroke-width="{thin:.1}" opacity="0.5" {}/></g><use href="#{id}" fill="none" stroke="{dark}" stroke-width="{outline:.1}" stroke-linejoin="round"/>"##,
                    away(far),
                    away(inner),
                );
            } else {
                let w = width.unwrap_or(8.0);
                let s = spot.scale;
                // From its outline to its lit side.
                for (color, w, far, opacity) in [
                    (dark, w + outline * 1.55, 0.0, 1.0),
                    (shade, w, 0.0, 1.0),
                    (plain, w * 0.68, w * 0.16 * s, 1.0),
                    (WHITE, w * 0.16, w * 0.24 * s, 0.55),
                ] {
                    out += &format!(
                        r##"<use href="#{id}" fill="none" stroke="{color}" stroke-width="{w:.1}" stroke-linecap="round" stroke-linejoin="round" opacity="{opacity}" {}/>"##,
                        away(far)
                    );
                }
            }
        }
        out += &self.palette.paint(rest);
        out.replace('\n', "")
    }
}

/// One thing that sits on the shell, ready to be put into the picture.
pub struct Item {
    pub spot: Spot,
    /// The place it needs, as four corners.
    pub corners: [Point; 4],
    behind: String,
    front: String,
}

/// An egg at one moment, in the pieces that can move on their own.
pub struct Built {
    pub outline: Outline,
    pub items: Vec<Item>,
    /// Every small thing in the air, and how solid all of them are.
    pub bits: Vec<String>,
    pub grown: Grown,
    /// How long the tufts around the shell are.
    pub tufts: f32,
    pub defs: String,
    /// The shell itself, with its colors, pattern, surface and light.
    pub shell: String,
    /// What a special egg floats above.
    pub light: Option<String>,
    pub line: Color,
    pub inner: Color,
}

pub fn build(egg: &Egg, progress: f32) -> Built {
    let grown = Grown::at(progress);
    let palette = Palette::new(egg.colors, grown.colors);
    let size = egg.size.factor();
    let outline = Outline::new(egg.shape, size);

    let art = inside(egg.extra.art());
    let (behind, front) = art.split_once("<!-- in front -->").unwrap_or((art, ""));
    let mut ink = Ink::new(&palette, "e", outline_width(size) * 0.88);
    let lies_on_it = matches!(egg.extra, Extra::Drip | Extra::Moss | Extra::Curtain);
    let mut on_shell = String::new();
    let mut items = Vec::new();
    for spot in spots(egg.extra, &outline, size) {
        if lies_on_it {
            // It flows down from the top.
            if grown.extra > 0.0 {
                let high = if egg.extra == Extra::Curtain { 215.0 } else { 95.0 };
                let up = (grown.extra - 1.0) * high;
                let art = ink.draw(front, &spot, 0);
                on_shell = format!(r#"<g transform="{} translate(0 {up:.1})">{art}</g>"#, spot.transform());
            }
            continue;
        }
        let area = reach(egg.extra.art());
        let spot = spot.fit(area);
        let mut shown = spot;
        let mut thin = String::new();
        match egg.extra {
            // These go all around it, so they start as a thin line.
            Extra::Slab | Extra::Ring | Extra::Mane => thin = format!(" scale(1 {:.3})", grown.extra),
            // And these start at its very top.
            Extra::Cap | Extra::Battlements => {
                shown.scale *= grown.extra;
                shown.at.1 += (1.0 - grown.extra) * (outline.bounds()[1] - spot.at.1 + 6.0);
            }
            _ => shown.scale *= grown.extra,
        }
        let mut draw = |art: &str, first: usize| {
            if grown.extra < 0.03 || art.trim().is_empty() {
                return String::new();
            }
            // Inked at its full size, or it would be all outline while it's small.
            format!(r#"<g transform="{}{thin}">{}</g>"#, shown.transform(), ink.draw(art, &spot, first))
        };
        items.push(Item {
            spot,
            corners: spot.corners(area),
            behind: draw(behind, 0),
            front: draw(front, 10),
        });
    }
    let mut defs = std::mem::take(&mut ink.defs);

    let bits =
        if grown.effect > 0.0 { bits(egg.effect, &outline, &items, &palette, &mut defs) } else { Vec::new() };
    let shell = shell(egg, &outline, &grown, &palette, &on_shell, &mut defs);
    let tufts = tufts(egg, &grown);
    let light = egg.is_special.then(|| light(&outline, grown.size, &mut defs));
    let (line, inner) = (palette.get("line"), palette.get("base").mix(palette.get("line"), 0.62));
    Built { outline, items, bits, grown, tufts, defs, shell, light, line, inner }
}

/// How high a special egg floats, and how much smaller it is, so that the tallest one still fits into the picture.
const FLOATS: f32 = 22.0;
const SMALLER: f32 = 0.9;

/// The golden light on the ground below a special egg. It's the same for all of them, so that you know it again.
fn light(shell: &Outline, size: f32, defs: &mut String) -> String {
    *defs += r##"<radialGradient id="lg"><stop offset="0" stop-color="#fffbe8"/><stop offset="0.4" stop-color="#ffe08a"/><stop offset="0.72" stop-color="#f7b733" stop-opacity="0.95"/><stop offset="1" stop-color="#f0a21e" stop-opacity="0"/></radialGradient><radialGradient id="lu" cx="0.5" cy="1" fy="1" r="1" gradientTransform="translate(0.25 0) scale(0.5 1)"><stop offset="0" stop-color="#ffd45e" stop-opacity="0.7"/><stop offset="0.5" stop-color="#ffd45e" stop-opacity="0.28"/><stop offset="1" stop-color="#ffd45e" stop-opacity="0"/></radialGradient>"##;
    let [left, _, right, _] = shell.bounds();
    let (x, y) = (shell.center().0, FOOT.1 + 5.0);
    let wide = (right - left) / 2.0 * size;
    format!(
        r##"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="66" fill="url(#lu)"/><ellipse cx="{x:.1}" cy="{y:.1}" rx="{:.1}" ry="{:.1}" fill="url(#lg)"/>"##,
        x - wide,
        y - 66.0,
        wide * 2.0,
        wide * 0.98,
        wide * 0.19,
    )
}

fn shell(
    egg: &Egg,
    outline: &Outline,
    grown: &Grown,
    palette: &Palette,
    on_it: &str,
    defs: &mut String,
) -> String {
    let (line, base) = (palette.get("line"), palette.get("base"));
    let long = tufts(egg, grown);
    let line_of = |digits: usize, moved: &dyn Fn(Point) -> Point| {
        if long > 0.3 { outline.tufted(long, digits, moved) } else { outline.path(moved) }
    };
    let d = line_of(1, &|p| p);
    let (light, dark) = (palette.get("base-light"), base.mix(line, 0.16));
    *defs += &format!(
        r##"<path id="b" d="{d}"/><clipPath id="k"><use href="#b"/></clipPath><linearGradient id="g" x1="0.1" y1="0" x2="0.75" y2="1"><stop offset="0" stop-color="{light}"/><stop offset="0.45" stop-color="{base}"/><stop offset="1" stop-color="{dark}"/></linearGradient>"##
    );
    let center = outline.center();
    let [left, top, right, bottom] = outline.bounds();
    let size = egg.size.factor();
    let mut out = String::from(r##"<g clip-path="url(#k)"><rect width="200" height="260" fill="url(#g)"/>"##);

    if grown.pattern > 0.0 && egg.pattern != Pattern::Plain {
        let (x, y) = if egg.pattern.stretches() {
            ((right - left) / 120.0, (bottom - top) / 150.0)
        } else {
            (size, size)
        };
        out += &format!(
            r#"<g opacity="{:.2}" transform="translate({:.1} {:.1}) scale({x:.3} {y:.3})">{}</g>"#,
            grown.pattern,
            center.0,
            center.1,
            palette.paint(inside(egg.pattern.art())),
        );
    }
    if grown.surface > 0.0 {
        let s = size * ((right - left).max(bottom - top) / size / 150.0).max(1.0);
        out += &format!(
            r#"<g opacity="{:.2}" transform="translate({:.1} {:.1}) scale({s:.3})">{}</g>"#,
            grown.surface,
            center.0,
            center.1,
            palette.paint(inside(egg.surface.art())),
        );
    }
    if egg.shape == Shape::Gem {
        out += &facets(outline, size);
    }
    out += on_it;

    // Two tones of shadow, the light from behind, and the gloss.
    let hub = (center.0, center.1 + 6.0 * size);
    let around = |k: f32, dx: f32, dy: f32| {
        // Nobody sees the difference in a shadow, and it's a lot shorter.
        let moved =
            line_of(0, &|(x, y)| (hub.0 + (x - hub.0) * k + dx * size, hub.1 + (y - hub.1) * k + dy * size));
        format!("M0 0H200V260H0Z{moved}")
    };
    for (d, opacity) in [(around(0.97, -9.0, -7.0), 0.24), (around(0.99, -4.5, -3.5), 0.26)] {
        out += &format!(r#"<path fill="{line}" fill-rule="evenodd" opacity="{opacity}" d="{d}"/>"#);
    }
    let rim = palette.get("accent").mix(WHITE, 0.4);
    let rim_line = around(1.0, -5.6, 1.2);
    out += &format!(r#"<path fill="{rim}" fill-rule="evenodd" opacity="0.9" d="{rim_line}"/>"#);
    if egg.is_special {
        // It's lit from below.
        *defs += r##"<linearGradient id="lb" x1="0" y1="1" x2="0" y2="0"><stop offset="0" stop-color="#ffd45e" stop-opacity="0.75"/><stop offset="0.24" stop-color="#ffd45e" stop-opacity="0"/></linearGradient>"##;
        out += &format!(
            r##"<rect x="{left:.1}" y="{top:.1}" width="{:.1}" height="{:.1}" fill="url(#lb)"/>"##,
            right - left,
            bottom - top
        );
    }
    let gloss = 0.5 + (egg.surface.gloss() - 0.5) * grown.surface;
    if gloss > 0.05 {
        out += &shine(outline, gloss);
    }
    out += &format!(
        r##"</g><use href="#b" fill="none" stroke="{line}" stroke-width="{:.1}" stroke-linejoin="round"/>"##,
        outline_width(size)
    );
    out
}

/// How long the tufts around the shell are. Most surfaces have none.
fn tufts(egg: &Egg, grown: &Grown) -> f32 {
    let long = match egg.surface {
        Surface::Fur => 10.0,
        Surface::Down => 5.0,
        _ => 0.0,
    };
    long * grown.surface * egg.size.factor()
}

/// Smaller eggs have thinner lines, but not as much thinner as they are smaller.
fn outline_width(size: f32) -> f32 {
    OUTLINE * size.sqrt()
}

/// A long light on the upper left that follows the shell, and a short one below it.
fn shine(outline: &Outline, gloss: f32) -> String {
    let hub = outline.hub();
    let part = |from: f32, to: f32, thick: f32| {
        let steps = 9;
        let side = |inner: f32| {
            (0..=steps).map(move |i| {
                let u = i as f32 / steps as f32;
                // Thicker near its upper end.
                let k = 0.87 - inner * (u.powf(0.7) * std::f32::consts::PI).sin().max(0.0);
                let (x, y) = outline.edge(from + (to - from) * u);
                format!("{:.1} {:.1}", hub.0 + (x - hub.0) * k, hub.1 + (y - hub.1) * k)
            })
        };
        let points: Vec<_> = side(0.0).chain(side(thick).collect::<Vec<_>>().into_iter().rev()).collect();
        format!("M{}Z", points.join("L"))
    };
    let d = part(-66.0, -14.0, 0.2) + &part(-82.0, -72.0, 0.09);
    format!(
        r##"<path fill="#fff" opacity="{gloss:.2}" stroke="#fff" stroke-width="1.5" stroke-linejoin="round" d="{d}"/>"##
    )
}

/// The cut sides of a gem.
fn facets(outline: &Outline, size: f32) -> String {
    let p = |x: f32, y: f32| format!("{:.1} {:.1}", FOOT.0 + x * size, FOOT.1 + y * size);
    let [_, top, ..] = outline.bounds();
    let top = (top - FOOT.1) / size;
    let face = |color: &str, opacity: f32, points: &[Point]| {
        let d: Vec<_> = points.iter().map(|(x, y)| p(*x, *y)).collect();
        format!(r#"<path fill="{color}" opacity="{opacity}" d="M{}Z"/>"#, d.join("L"))
    };
    [
        face("#fff", 0.38, &[(-24.0, top), (0.0, -108.0), (-30.0, -84.0), (-57.0, -102.0)]),
        face("#fff", 0.2, &[(-24.0, top), (24.0, top), (0.0, -108.0)]),
        face("#fff", 0.14, &[(-57.0, -102.0), (-30.0, -84.0), (-63.0, -48.0)]),
        face("#fff", 0.2, &[(0.0, -108.0), (30.0, -84.0), (0.0, -34.0), (-30.0, -84.0)]),
        face("#000", 0.12, &[(24.0, top), (57.0, -102.0), (30.0, -84.0), (0.0, -108.0)]),
        face("#000", 0.1, &[(-63.0, -48.0), (0.0, -34.0), (-36.0, 0.0)]),
        face("#000", 0.2, &[(0.0, -34.0), (63.0, -48.0), (36.0, 0.0)]),
        face("#000", 0.12, &[(-36.0, 0.0), (0.0, -34.0), (36.0, 0.0)]),
    ]
    .concat()
}

/// Finds free places around the egg for the effect, and draws it there.
fn bits(
    effect: Effect,
    shell: &Outline,
    items: &[Item],
    palette: &Palette,
    defs: &mut String,
) -> Vec<String> {
    let area = reach(effect.art());
    let mut ink = Ink::new(palette, "f", OUTLINE);
    let art = inside(effect.art());
    let [left, top, right, bottom] = shell.bounds();
    let mut draw = |spot: Spot| {
        let spot = spot.fit(area);
        format!(r#"<g transform="{}">{}</g>"#, spot.transform(), ink.draw(art, &spot, 0))
    };
    let mut out = Vec::new();
    if effect.is_on_the_ground() {
        let (l, r) = shell.sides_at(bottom - 14.0);
        for (x, scale, flip) in [(l - 2.0, 0.86, true), (r + 2.0, 1.0, false)] {
            let room = if flip { x - MARGIN } else { WIDTH - MARGIN - x };
            let reach = area[2] * scale;
            // It may cover a bit of the shell, but it has to stay in the picture.
            let x = if room < reach { if flip { MARGIN + reach } else { WIDTH - MARGIN - reach } } else { x };
            out.push(draw(Spot::new((x, bottom + 1.0), 0.0, scale, flip)));
        }
    } else {
        let mut taken: Vec<(Point, f32)> = Vec::new();
        let radius = (area[2] - area[0]).max(area[3] - area[1]) / 2.0;
        let middle = ((area[0] + area[2]) / 2.0, (area[1] + area[3]) / 2.0);
        let is_blocked = |p: Point, gap: f32| {
            let on_item = items.iter().any(|item| {
                let [l, t, r, b] = bounds(item.corners.into_iter());
                let (w, h) = ((r - l) * 0.1, (b - t) * 0.1);
                p.0 > l + w - gap && p.0 < r - w + gap && p.1 > t + h - gap && p.1 < b - h + gap
            });
            on_item || shell.touches(p, gap)
        };
        let (width, height) = (right - left, bottom - top);
        let sides = effect.is_at_the_sides();
        let mirrored = |p: Point| (2.0 * shell.center().0 - p.0, p.1);
        let wanted: &[(f32, f32, f32)] = if sides {
            &[(0.62, 0.66, 0.95)]
        } else {
            &[(-0.62, 0.86, 1.0), (0.66, 0.7, 0.85), (-0.7, 0.42, 0.66), (0.68, 0.3, 1.0), (0.42, 1.12, 0.62)]
        };
        for (x, y, scale) in wanted {
            let want = ((left + right) / 2.0 + x * width, bottom - y * height);
            let near = |p: &Point| (p.0 - want.0).hypot(p.1 - want.1);
            // First with a lot of room around it, and then with less and smaller.
            let found =
                [(1.0, 5.0), (0.85, 4.0), (0.7, 3.0), (0.58, 2.0)].iter().find_map(|(smaller, gap)| {
                    let r = radius * scale * smaller;
                    let side = MARGIN + r;
                    let mut free = Vec::new();
                    for i in 0..34 {
                        for j in 0..42 {
                            let p = (i as f32 * 6.0, j as f32 * 6.0);
                            // At the sides, there are always two that belong together.
                            let is_free =
                                !is_blocked(p, r + gap) && (!sides || !is_blocked(mirrored(p), r + gap));
                            let is_inside =
                                p.0 >= side && p.0 <= WIDTH - side && p.1 >= side && p.1 <= FOOT.1 - r * 0.6;
                            let is_alone =
                                taken.iter().all(|(q, other)| (q.0 - p.0).hypot(q.1 - p.1) > r + other + 6.0);
                            if is_inside && is_alone && near(&p) < if sides { 90.0 } else { 52.0 } && is_free
                            {
                                free.push(p);
                            }
                        }
                    }
                    let best = free.into_iter().min_by(|a, b| near(a).total_cmp(&near(b)))?;
                    Some((best, r, scale * smaller))
                });
            let Some((p, r, scale)) = found else { continue };
            taken.push((p, r));
            let both = [p, mirrored(p)];
            for p in both.into_iter().take(if sides { 2 } else { 1 }) {
                let flip = p.0 < shell.center().0;
                let turn = if sides {
                    let hub = shell.hub();
                    let angle = (p.1 - hub.1).atan2((p.0 - hub.0).abs()).to_degrees() * 0.8;
                    if flip { -angle } else { angle }
                } else if effect.stays_upright() {
                    0.0
                } else {
                    x * 24.0
                };
                let mut spot = Spot::new(p, turn, scale, flip);
                let off = spot.place(middle);
                spot.at = (2.0 * p.0 - off.0, 2.0 * p.1 - off.1);
                out.push(draw(spot));
            }
        }
    }
    *defs += &ink.defs;
    out
}

impl Built {
    /// A bit smaller while it's young, around its foot.
    pub fn young(&self) -> String {
        let s = self.grown.size;
        if s > 0.999 {
            return String::new();
        }
        format!(
            r#" transform="translate({:.1} {:.1}) scale({s:.3})""#,
            FOOT.0 * (1.0 - s),
            FOOT.1 * (1.0 - s)
        )
    }

    /// Everything that sits on the egg and passes the filter, behind it or in front of it.
    pub fn items(&self, front: bool, mut wrap: impl FnMut(usize, &Item, &str) -> String) -> String {
        let parts = self.items.iter().enumerate().map(|(i, item)| {
            let art = if front { &item.front } else { &item.behind };
            if art.is_empty() { String::new() } else { wrap(i, item, art) }
        });
        parts.collect()
    }

    pub fn effect(&self, mut wrap: impl FnMut(usize, &str) -> String) -> String {
        if self.bits.is_empty() {
            return String::new();
        }
        let bits: String = self.bits.iter().enumerate().map(|(i, bit)| wrap(i, bit)).collect();
        format!(r#"<g opacity="{:.2}">{bits}</g>"#, self.grown.effect)
    }

    pub fn picture(&self, style: &str, defs: &str, inside: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" width="{WIDTH}" height="{HEIGHT}">{style}<defs>{}{defs}</defs>{inside}</svg>"#,
            self.defs
        )
    }

    /// Lifts a special egg above the ground. The group `float` moves it.
    pub fn lifted(&self, all: String) -> String {
        if self.light.is_none() {
            return all;
        }
        let (x, y) = (FOOT.0 * (1.0 - SMALLER), FOOT.1 * (1.0 - SMALLER) - FLOATS);
        format!(r#"<g transform="translate({x:.1} {y:.1}) scale({SMALLER})"><g id="float">{all}</g></g>"#)
    }

    /// How far down it is to the ground, in its own drawing.
    pub fn floats(&self) -> f32 {
        if self.light.is_some() { FLOATS / SMALLER } else { 0.0 }
    }

    pub fn still(&self) -> String {
        let plain = |_: usize, _: &Item, art: &str| art.to_string();
        let (behind, front) = (self.items(false, plain), self.items(true, plain));
        let effect = self.effect(|_, bit| bit.to_string());
        let all = format!("<g{}>{behind}{}{front}</g>{effect}", self.young(), self.shell);
        let light = self.light.as_deref().unwrap_or_default();
        self.picture("", "", &format!("{light}{}", self.lifted(all)))
    }
}
