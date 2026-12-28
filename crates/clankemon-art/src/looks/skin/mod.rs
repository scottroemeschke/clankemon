//! Traits that change the whole surface, such as stripes. A rule paints them onto every piece of the drawing, once,
//! when it gets ready. So they fit everybody, move along, and cost nothing while it plays.
//!
//! The light and the shadows of the drawing always stay: a rule changes how light a pixel is compared with its
//! neighbors only a little. And nothing covers the eyes.

use std::sync::atomic::{AtomicU32, Ordering};

use clankemon_svg::{
    Pixmap,
    skia::{Point, Transform},
};
use serde::Deserialize;

use super::body::{Body, is_one_of};
use crate::{Form, GROUND};
pub use color::Lab;
use noise::{dots, noise, rough, smooth};

mod color;
mod noise;
mod outline;
mod paint;
mod sheet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    Rainbow,
    Starry,
    Golden,
    Striped,
    Dotted,
    Pixelated,
    Painted,
    HalfAndHalf,
    Outlined,
    Muddy,
    Folded,
    Socks,
    /// The boots of the roller skates. Their wheels are drawings.
    Boots,
    GhostCostume,
}

/// The parts of the face that no pattern may cover.
const EYES: &[&str] = &["eyes", "eye", "pupil", "pupils", "iris", "irises", "lid", "lids", "brow", "brows"];

/// These are only lines, and have to be as easy to see as the others.
const SHUT: &[&str] = &["closed", "shut", "glad", "happy", "laugh", "asleep", "brow", "brows"];

pub struct Skin {
    root: String,
    surfaces: Vec<Surface>,
    body: &'static Body,
    /// Where it is: left, top and right.
    at: [f32; 3],
    /// From the units that its face moves in to the sheet.
    face: Transform,
    /// Its largest color, after everything that changed its colors.
    main: Lab,
    /// How far the rainbow has moved on: 1 is once through all colors.
    turn: AtomicU32,
}

fn is_shut(names: &[String]) -> bool {
    names.iter().any(|name| is_one_of(name, SHUT))
}

impl Skin {
    pub fn new(
        form: Form,
        surfaces: Vec<Surface>,
        body: &'static Body,
        (at, face): ([f32; 3], Transform),
        main: [u8; 3],
    ) -> Self {
        let turn = AtomicU32::new(0);
        Self { root: form.file().into(), surfaces, body, at, face, main: Lab::from(main), turn }
    }

    /// The rainbow moves on when the drawing gets ready the next time.
    pub fn set_turn(&self, turn: f32) {
        self.turn.store(turn.to_bits(), Ordering::Relaxed);
    }

    pub fn is_rainbow(&self) -> bool {
        self.has(Surface::Rainbow)
    }

    fn has(&self, surface: Surface) -> bool {
        self.surfaces.contains(&surface)
    }

    fn high(&self) -> f32 {
        GROUND - self.at[1]
    }

    /// Below this, it's a line and not the body. In a dark one, only the darkest are.
    fn line(&self) -> [f32; 2] {
        let most = (self.main.l * 0.68).clamp(0.1, 0.44);
        [most * 0.74, most]
    }

    /// 0 at an eye and 1 away from it, with a clear edge.
    fn away_from_eyes(&self, x: f32, y: f32, soft: f32) -> f32 {
        let around = self.high() * 0.018;
        self.body.eyes.iter().fold(1.0f32, |least, eye| {
            let [l, t, w, h] = eye.map(|x| x as f32);
            let (rx, ry) = (w / 2.0 + around, h / 2.0 + around);
            let far = ((x - l - w / 2.0) / rx).hypot((y - t - h / 2.0) / ry);
            least.min(((far - 1.0) * rx.min(ry) / soft + 0.5).clamp(0.0, 1.0))
        })
    }
}

/// One pixel, and where it is.
#[derive(Clone, Copy)]
struct Spot {
    x: f32,
    y: f32,
    /// How far this piece bulges toward you: 0 at its edge, and 1 in its middle.
    round: f32,
    /// How wide a pixel is, for soft edges.
    soft: f32,
    /// 0 on a line, and 1 on the body.
    solid: f32,
    /// 0 at the eyes.
    free: f32,
}

impl clankemon_svg::Skin for Skin {
    fn root(&self) -> &str {
        &self.root
    }

    fn is_extra(&self, id: &str) -> bool {
        id.starts_with("trait-") && !id.contains('.')
    }

    fn is_apart(&self, id: &str) -> bool {
        let is_foot = || {
            (self.has(Surface::Socks) || self.has(Surface::Boots))
                && self.body.feet.iter().any(|f| f.part == id || f.leg == id)
        };
        let is_head = || {
            self.has(Surface::HalfAndHalf) && id.strip_prefix(&*self.root).is_some_and(|rest| rest == "-head")
        };
        is_one_of(id, EYES) || is_foot() || is_head()
    }

    fn paint(&self, piece: &mut Pixmap, names: &[String], to_sheet: Transform) {
        let is_eye = names.iter().any(|name| is_one_of(name, EYES));
        if self.has(Surface::Painted) && !is_eye {
            paint::strokes(piece, to_sheet, self.line());
        }
        let is_patterned = !is_eye || self.surfaces.iter().any(|s| self.is_for_eyes(*s));
        if is_patterned && self.surfaces.iter().any(|s| s.is_painted()) {
            self.paint_pixels(piece, names, to_sheet, is_eye);
        }
        if self.has(Surface::Outlined) {
            outline::only_lines(piece, is_eye && !is_shut(names), self.main.l < 0.36, to_sheet.sx);
        }
    }

    fn squares(&self) -> Option<f32> {
        // About as many for a small one as for a big one, or a baby would have no face.
        self.has(Surface::Pixelated).then(|| (self.high() / 58.0).clamp(4.2, 7.0))
    }

    fn finishes(&self) -> bool {
        self.has(Surface::Outlined) || self.has(Surface::GhostCostume)
    }

    fn watches(&self) -> Option<&str> {
        self.has(Surface::GhostCostume).then_some(&self.body.face)
    }

    fn finish(&self, body: &mut Pixmap, scale: f32, face: Option<Transform>) {
        if self.has(Surface::Outlined) {
            outline::fill(body, self.main);
        }
        if self.has(Surface::GhostCostume) {
            let from_sheet = face.zip(self.face.invert()).map(|(now, back)| now.pre_concat(back));
            sheet::cover(body, scale, from_sheet, &self.body.eyes, self.high());
        }
    }
}

impl Surface {
    /// Whether it's a rule for each pixel.
    fn is_painted(self) -> bool {
        !matches!(self, Self::Pixelated | Self::Painted | Self::Outlined | Self::GhostCostume)
    }
}

impl Skin {
    /// A new color also changes the lids, but not the white of the eyes. A pattern doesn't come close to them.
    fn is_for_eyes(&self, surface: Surface) -> bool {
        matches!(surface, Surface::Rainbow | Surface::Starry | Surface::Golden | Surface::HalfAndHalf)
    }

    fn paint_pixels(&self, piece: &mut Pixmap, names: &[String], to_sheet: Transform, is_eye: bool) {
        let turn = f32::from_bits(self.turn.load(Ordering::Relaxed));
        let surfaces: Vec<_> = self.surfaces.iter().copied().filter(|s| s.is_painted()).collect();
        let socks = Socks::new(self, names, piece, to_sheet);
        let needs_round =
            !is_eye && surfaces.iter().any(|s| matches!(s, Surface::Striped | Surface::HalfAndHalf));
        let round = needs_round.then(|| noise::Bulge::new(piece, self.high() * 0.07 / to_sheet.sx.abs()));
        let is_head = names.iter().any(|n| n.strip_prefix(&*self.root).is_some_and(|rest| rest == "-head"));
        let is_open = is_eye && !is_shut(names);
        let [dark, light] = self.line();
        let soft = to_sheet.sx.abs().max(0.2) * 1.2;
        let width = piece.width() as usize;
        for (row, line) in piece.data_mut().chunks_exact_mut(width * 4).enumerate() {
            let mut last = ([0u8; 4], Lab::default());
            for (column, p) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                if p[3] == 0 {
                    continue;
                }
                let mut at = Point::from_xy(column as f32 + 0.5, row as f32 + 0.5);
                to_sheet.map_point(&mut at);
                let from = if last.0 == *p { last.1 } else { Lab::of(*p) };
                last = (*p, from);
                let spot = Spot {
                    x: at.x,
                    y: at.y,
                    round: round.as_ref().map_or(0.5, |r| r.at(column, row)),
                    soft,
                    solid: smooth(dark, light, from.l),
                    free: if is_eye { 0.0 } else { self.away_from_eyes(at.x, at.y, soft) },
                };
                // Whatever is white or black in an eye stays like that.
                let eye = match is_eye {
                    true => {
                        1.0 - smooth(0.86, 0.93, from.l) * (1.0 - smooth(0.03, 0.06, from.a.hypot(from.b)))
                    }
                    false => 1.0,
                };
                let mut to = from;
                for surface in &surfaces {
                    if is_eye && !self.is_for_eyes(*surface) {
                        continue;
                    }
                    to = match surface {
                        Surface::Rainbow => self.rainbow(to, spot, turn),
                        Surface::Starry => self.starry(to, spot, is_open),
                        Surface::Golden => self.golden(to, spot),
                        Surface::Striped => self.striped(to, spot),
                        Surface::Dotted => self.dotted(to, spot),
                        Surface::HalfAndHalf => self.halves(to, spot, is_head || is_eye),
                        Surface::Muddy => self.muddy(to, spot),
                        Surface::Folded => self.folded(to, spot),
                        Surface::Socks => socks.as_ref().map_or(to, |s| s.sock(to, spot)),
                        Surface::Boots => socks.as_ref().map_or(to, |s| s.boot(to, spot)),
                        _ => to,
                    };
                }
                if eye < 1.0 {
                    to = from.mix(to, eye);
                }
                *p = to.over(*p);
            }
        }
    }

    /// How far a point is through its body, from 0 at the left and the top to 1.
    fn part(&self, x: f32, y: f32) -> [f32; 2] {
        let [left, top, right] = self.at;
        [(x - left) / (right - left).max(1.0), (y - top) / self.high().max(1.0)]
    }

    fn rainbow(&self, c: Lab, s: Spot, turn: f32) -> Lab {
        let size = self.high().max(self.at[2] - self.at[0]);
        let wave = (noise(s.x * 0.012, s.y * 0.012, 5) - 0.5) * 0.1;
        let along = ((s.x - self.at[0]) * 0.55 + (s.y - self.at[1]) * 0.8) / size + wave;
        let hue = along * 330.0 - turn * 360.0 + 20.0;
        // Dark ones get lighter, and white ones a bit darker, or there'd be no color.
        let lift = (0.6 - self.main.l).max(0.0) * s.solid;
        let mut l = c.l + lift * 0.75;
        l = l - (l - 0.8).max(0.0) * 0.45;
        let strong = (1.0 - (1.6 * l - 1.0).abs().powi(2)).clamp(0.25, 1.0) * 0.165;
        let line = 0.035;
        Lab::hue(l, line + (strong - line) * s.solid, hue)
    }

    /// Like a trophy: whatever color something has, it's as light as gold, and the light runs across it in bands.
    fn golden(&self, c: Lab, s: Spot) -> Lab {
        let along = (s.x * 0.75 + s.y * 0.65) / self.high();
        let bend = (noise(s.x * 0.01, s.y * 0.01, 7) - 0.5) * 0.35;
        let shine = ((along + bend) * 11.0).sin().max(0.0).powi(4);
        let l = (0.755 + (c.l - self.main.l) * 0.85 + shine * 0.1).clamp(0.52, 0.965);
        // Its shadows are orange, and its lights yellow.
        let light = smooth(0.52, 0.92, l);
        let gold = Lab::hue(l, 0.135 + 0.045 * (1.0 - (2.0 * light - 1.0).powi(2)), 62.0 + 36.0 * light);
        Lab::hue((c.l + 0.06).min(0.33), 0.07, 55.0).mix(gold, s.solid)
    }

    fn starry(&self, c: Lab, s: Spot, is_eye: bool) -> Lab {
        let [_, down] = self.part(s.x, s.y);
        // The band of the Milky Way goes across it.
        let along = (s.x * 0.5 + s.y * 0.86) / self.high() - 0.5 - self.at[0] * 0.5 / self.high();
        let cloud = rough(s.x * 0.016, s.y * 0.016, 3);
        let band = (1.0 - ((along - 0.45 + (cloud - 0.5) * 0.5) * 4.0).abs()).max(0.0) * cloud;
        let shade = (c.l - self.main.l) * 0.42;
        let l = (0.29 + shade + band * 0.2 + down * 0.05).clamp(0.13, 0.62);
        let sky = Lab::hue(l, 0.1 + band * 0.05, 268.0 + band * 45.0 + down * 18.0);
        let mut to = sky.mix(Lab::hue(0.66, 0.12, 283.0), (1.0 - s.solid) * if is_eye { 0.0 } else { 1.0 });
        if is_eye {
            return if c.l < self.line()[1] { c } else { to };
        }
        let mut light = 0.0f32;
        for (size, most, seed) in [(17.0, 1.15, 1), (38.0, 2.1, 2), (92.0, 3.6, 3)] {
            let star = dots(s.x, s.y, size, seed);
            let radius = most * (0.6 + 0.4 * star.dice);
            if star.dice > 0.45 {
                light = light.max(((radius - star.far) / s.soft + 0.5).clamp(0.0, 1.0));
                if size > 80.0 {
                    // The few big ones have rays.
                    let ray = |along: f32, across: f32| (1.0 - along.abs() / 11.0) * 1.5 - across.abs();
                    let ray = ray(star.dx, star.dy).max(ray(star.dy, star.dx));
                    light = light.max((ray / s.soft + 0.3).clamp(0.0, 1.0));
                }
            }
        }
        to = to.mix(Lab::hue(0.97, 0.03, 95.0), light * s.solid * s.free);
        to
    }

    /// The other tone for a pattern: darker on a light one, and lighter on a dark one.
    fn other_tone(&self, c: Lab) -> Lab {
        if self.main.l > 0.52 {
            let colorful = c.a.hypot(c.b);
            let hue = if colorful > 0.025 { c.b.atan2(c.a).to_degrees() } else { 285.0 };
            // Lights and shadows get closer to each other in the dark.
            let l = self.main.l * 0.5 + (c.l - self.main.l) * 0.5;
            Lab::hue(l.max(0.24), (colorful * 0.85).max(0.035), hue - 12.0)
        } else {
            let hue = self.main.b.atan2(self.main.a).to_degrees();
            Lab::hue(0.8 + (c.l - self.main.l) * 0.6, 0.05, hue + 10.0)
        }
    }

    fn striped(&self, c: Lab, s: Spot) -> Lab {
        let size = self.high();
        let wide = self.at[2] - self.at[0];
        // Across the body: upright on a long one, and lying on a tall one.
        let (along, across) = if wide > size * 0.95 {
            (s.x + s.y * 0.22, s.y - s.x * 0.22)
        } else {
            (s.y + s.x * 0.16, s.x - s.y * 0.16)
        };
        let step = (size * 0.105).max(20.0);
        let wave = (noise(across * 0.011, along * 0.008, 11) - 0.5) * step * 1.3;
        // Around something round, they bend.
        let at = (along + wave + s.round * step * 0.95) / step;
        let number = at.floor();
        let near = (at - number - 0.5).abs() * step;
        // Each one gets thicker and thinner on its way.
        let thick = 0.17 + 0.17 * noise(across * 0.017, number * 7.3, 12);
        let there = ((thick * step - near) / s.soft + 0.5).clamp(0.0, 1.0);
        c.mix(self.other_tone(c), there * s.solid * s.free)
    }

    fn dotted(&self, c: Lab, s: Spot) -> Lab {
        let size = (self.high() * 0.13).max(24.0);
        // Every second row starts half a step later.
        let row = (s.y / (size * 0.8)).round();
        let shift = if row.rem_euclid(2.0) < 0.5 { 0.0 } else { 0.5 };
        let column = (s.x / size - shift).round() + shift;
        let dice = noise::dice(column.mul_add(2.0, 0.5) as i32, row as i32, 21);
        let (x, y) =
            (column * size + (dice - 0.5) * size * 0.16, row * size * 0.8 + (dice * 7.0 % 1.0 - 0.5) * 3.0);
        let radius = size * if dice > 0.62 { 0.29 } else { 0.2 };
        let there = ((radius - (s.x - x).hypot(s.y - y)) / s.soft + 0.5).clamp(0.0, 1.0);
        if there == 0.0 {
            return c;
        }
        let tone = if self.main.l > 0.8 {
            // White on white is nothing, so these get a color.
            let hue = if self.main.a.hypot(self.main.b) > 0.03 {
                self.main.b.atan2(self.main.a).to_degrees()
            } else {
                18.0
            };
            Lab::hue(0.62 + (c.l - self.main.l) * 0.6, 0.15, hue)
        } else {
            Lab::hue((0.95 + (c.l - self.main.l) * 0.6).min(0.97), 0.03, 90.0)
        };
        c.mix(tone, there * s.solid * s.free)
    }

    fn halves(&self, c: Lab, s: Spot, is_head: bool) -> Lab {
        let eyes = &self.body.eyes;
        let between =
            eyes.iter().map(|e| e[0] as f32 + e[2] as f32 / 2.0).sum::<f32>() / eyes.len().max(1) as f32;
        let middle = (self.at[0] + self.at[2]) / 2.0;
        // From the side, you only see one eye, and the face would be all in one color.
        let line = if is_head && eyes.len() == 2 {
            between
        } else if is_head {
            middle.min(between + 30.0)
        } else {
            middle
        };
        let bend = (s.round - 0.5) * 14.0 + (noise(3.0, s.y * 0.03, 31) - 0.5) * 9.0;
        let there = ((s.x - line - bend) / s.soft + 0.5).clamp(0.0, 1.0);
        if there == 0.0 {
            return c;
        }
        let colorful = c.a.hypot(c.b);
        let is_gray = self.main.a.hypot(self.main.b) < 0.05;
        let other = if is_gray {
            // Black and white, like a cookie.
            let l = if self.main.l > 0.55 {
                0.36 + (c.l - self.main.l) * 0.55
            } else {
                0.88 + (c.l - self.main.l) * 0.5
            };
            Lab::hue(l.clamp(0.1, 0.97), 0.03, 280.0).mix(c, 1.0 - s.solid)
        } else {
            let hue = c.b.atan2(c.a).to_degrees() + 155.0;
            let l = c.l + if self.main.l > 0.62 { -0.1 } else { 0.12 } * s.solid;
            Lab::hue(l, if colorful < 0.03 { colorful } else { colorful.max(0.07) }, hue)
        };
        c.mix(other, there)
    }

    fn muddy(&self, c: Lab, s: Spot) -> Lab {
        let size = self.high();
        let up = (GROUND - s.y) / size;
        let edge = 0.24 + (rough(s.x * 0.022, s.y * 0.009, 41) - 0.5) * 0.3;
        let mut there = ((edge - up) * size / (s.soft * 1.4) + 0.5).clamp(0.0, 1.0);
        let mut rim = 1.0 - ((edge - up) * size / 5.0).clamp(0.0, 1.0);
        // Splashes fly higher, and get rarer.
        for (step, most, seed) in [(24.0, 6.4, 42), (13.0, 2.9, 43)] {
            let drop = dots(s.x, s.y * 0.86, step, seed);
            let rare = smooth(0.62, 0.2, up);
            let radius =
                most * (0.45 + 0.75 * drop.dice) * smooth(1.0 - rare * 0.8, 1.05 - rare * 0.8, drop.dice);
            let here = ((radius - drop.far) / s.soft + 0.5).clamp(0.0, 1.0);
            if here > there {
                (there, rim) = (here, 1.0 - ((radius - drop.far) / 2.5).clamp(0.0, 1.0));
            }
        }
        let is_brown =
            self.main.l < 0.74 && (25.0..95.0).contains(&self.main.b.atan2(self.main.a).to_degrees());
        let base = if is_brown { if self.main.l > 0.52 { 0.36 } else { 0.7 } } else { 0.47 };
        let grain = (noise(s.x * 0.09, s.y * 0.09, 44) - 0.5) * 0.035;
        let l = base + (c.l - self.main.l).clamp(-0.4, 0.4) * 0.42 + grain - rim * 0.07;
        c.mix(Lab::hue(l, 0.06, 66.0), there * s.solid * s.free)
    }

    fn folded(&self, c: Lab, s: Spot) -> Lab {
        let [left, top, right] = self.at;
        let (wide, high) = (right - left, self.high());
        let (x, y) = (s.x - left - wide / 2.0, s.y - top - high / 2.0);
        // Two folds upright and two across. A bit crooked, because somebody was in a hurry.
        let upright = [(x + wide * 0.17 + y * 0.05), (x - wide * 0.17 + y * 0.03)];
        let across = [(y + high * 0.17 - x * 0.04), (y - high * 0.17 + x * 0.03)];
        let (mut shade, mut crease, mut light) = (0.0f32, 0.0f32, 0.0f32);
        for (i, far) in upright.into_iter().chain(across).enumerate() {
            // Each fold is dark on one side, and that fades out over the paper.
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let near = (1.0 - far.abs() / (high * 0.16)).max(0.0);
            shade += near * near * 0.085 * side * far.signum();
            crease = crease.max((1.0 - (far - 1.2).abs() / 1.7).clamp(0.0, 1.0));
            light = light.max((1.0 - (far + 1.6).abs() / 1.7).clamp(0.0, 1.0));
        }
        let much = s.solid * (0.35 + 0.65 * s.free);
        // The color is worn off where two folds meet.
        let meet = |a: f32, b: f32| (1.0 - (a.abs() + b.abs()) / (high * 0.035)).max(0.0);
        let worn =
            upright.iter().flat_map(|a| across.iter().map(move |b| meet(*a, *b))).fold(0.0f32, f32::max);
        let mut to = Lab { l: c.l + (shade - crease * 0.17 + light * 0.13) * much, ..c };
        to = to.mix(Lab::hue(0.95, 0.015, 90.0), (worn * 1.6).min(1.0) * much * 0.8);
        to.mix(Lab::hue(0.94, 0.015, 90.0), light * 0.4 * much)
    }
}

/// What's on the feet that this piece belongs to.
struct Socks {
    /// The number of the foot, its middle, its sole, and half of its width.
    feet: Vec<(usize, [f32; 2], f32)>,
    high: f32,
    /// How light the foot is, so that its light and its shadows can stay.
    light: f32,
}

impl Socks {
    fn new(skin: &Skin, names: &[String], piece: &Pixmap, to_sheet: Transform) -> Option<Self> {
        if !skin.has(Surface::Socks) && !skin.has(Surface::Boots) {
            return None;
        }
        let feet = skin.body.feet.iter().enumerate();
        let mine = feet.filter(|(_, foot)| names.contains(&foot.part) || names.contains(&foot.leg));
        let feet: Vec<_> = mine.map(|(i, foot)| (i, foot.at, foot.wide / 2.0)).collect();
        if feet.is_empty() {
            return None;
        }
        let high = (skin.high() * 0.17).clamp(26.0, 62.0);
        let [_, line] = skin.line();
        let (mut sum, mut count) = (0.0, 0.0f32);
        let to = to_sheet;
        for (i, p) in piece.pixels().iter().enumerate().step_by(7) {
            let mut at = Point::from_xy((i as u32 % piece.width()) as f32, (i as u32 / piece.width()) as f32);
            to.map_point(&mut at);
            if p.alpha() < 250 || !feet.iter().any(|(_, [_, y], _)| at.y > y - high) {
                continue;
            }
            let l = Lab::from([p.red(), p.green(), p.blue()]).l;
            if l > line {
                (sum, count) = (sum + l, count + 1.0);
            }
        }
        Some(Self { feet, high, light: if count > 0.0 { sum / count } else { 0.6 } })
    }

    /// The foot, how high up on it from 0 to 1, and how far to the side.
    fn on(&self, s: Spot) -> Option<(usize, f32, f32)> {
        let side = |foot: &&(usize, [f32; 2], f32)| (s.x - foot.1[0]).abs() / foot.2.max(1.0);
        let near = self.feet.iter().min_by(|a, b| side(a).total_cmp(&side(b)))?;
        let (i, [x, y], half) = *near;
        // It goes up a bit in the middle, like around a round leg.
        let across = (s.x - x) / half.max(1.0);
        let up = (y - s.y) / self.high;
        (up < 1.15 && across.abs() < 1.9).then_some((i, up, across))
    }

    fn wear(&self, c: Lab, s: Spot, cloth: Lab, up: f32, top: f32) -> Lab {
        // Lines stay dark, and light and shadow are the ones of the foot.
        let soft = s.soft / self.high;
        let there = ((top - up) / soft + 0.5).clamp(0.0, 1.0);
        let l = (cloth.l + (c.l - self.light).clamp(-0.35, 0.25) * 0.55).clamp(0.05, 0.985);
        // The upper edge has a line of its own.
        let edge = (1.0 - ((up - top).abs() * self.high - 1.0).max(0.0) / s.soft).clamp(0.0, 1.0);
        let worn = c.mix(Lab { l, ..cloth }, there * s.solid);
        worn.mix(Lab::hue(0.24, 0.04, 285.0), edge * 0.95)
    }

    fn sock(&self, c: Lab, s: Spot) -> Lab {
        let Some((i, up, across)) = self.on(s) else { return c };
        let up = up + across * across * 0.05;
        let cuff = up > 0.74;
        let soft = s.soft / self.high;
        let wave = |at: f32| ((0.25 - (at - at.floor() - 0.5).abs()) / soft + 0.5).clamp(0.0, 1.0);
        let white = Lab::hue(0.94, 0.02, 90.0);
        let red = Lab::hue(0.6, 0.19, 25.0);
        let cloth = match i % 4 {
            0 => white.mix(red, wave(up * 3.6)),
            1 => {
                let dot = dots(s.x, s.y, 11.0, 51);
                let there = ((2.7 - dot.far) / s.soft + 0.5).clamp(0.0, 1.0);
                Lab::hue(0.52, 0.14, 258.0).mix(Lab::hue(0.88, 0.15, 92.0), there)
            }
            2 => {
                // The heel and the toes are another color.
                let end = ((across.abs() - 0.62 + up * 0.5) * 12.0).clamp(0.0, 1.0);
                Lab::hue(0.7, 0.16, 145.0).mix(Lab::hue(0.74, 0.16, 55.0), end)
            }
            _ => {
                let zigzag = (s.x / 9.0 - (s.x / 9.0).floor() - 0.5).abs() * 0.28;
                Lab::hue(0.56, 0.16, 305.0).mix(Lab::hue(0.83, 0.1, 340.0), wave(up * 3.0 + zigzag))
            }
        };
        let cloth = match (cuff, i % 4) {
            (false, _) => cloth,
            (true, 0) => red,
            (true, 1) => Lab::hue(0.88, 0.15, 92.0),
            (true, 2) => Lab::hue(0.74, 0.16, 55.0),
            (true, _) => Lab::hue(0.83, 0.1, 340.0),
        };
        // The cuff is knitted in ribs, and a shadow lies below it.
        let rib = if cuff { ((s.x * 0.95).sin() * 0.035).min(0.02) } else { -0.12 * smooth(0.6, 0.74, up) };
        self.wear(c, s, Lab { l: cloth.l + rib, ..cloth }, up, 1.0)
    }

    fn boot(&self, c: Lab, s: Spot) -> Lab {
        let Some((_, up, across)) = self.on(s) else { return c };
        let up = up + across * across * 0.05;
        let soft = s.soft / self.high;
        let between = |from: f32, to: f32| {
            (((up - from) / soft + 0.5).clamp(0.0, 1.0)) * (((to - up) / soft + 0.5).clamp(0.0, 1.0))
        };
        let white = Lab::hue(0.95, 0.012, 90.0);
        let red = Lab::hue(0.6, 0.2, 22.0);
        let laces = {
            let step = (up * 6.5).fract();
            let is_there = across.abs() < 0.34 && (0.3..0.72).contains(&up) && step < 0.34;
            if is_there { 1.0 } else { 0.0 }
        };
        let cloth = white.mix(red, between(0.8, 1.2)).mix(red, between(-0.2, 0.14)).mix(red, laces);
        self.wear(c, s, cloth, up, 0.98)
    }
}
