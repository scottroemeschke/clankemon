//! How a clankemon grows up: it turns white and shrinks to a point of light, the point becomes a pillar, and the
//! new form lands out of it.
//!
//! Nothing here flashes: the light only comes once and goes once, and never faster than in a third of a second.

use std::f32::consts::{PI, TAU};

use clankemon_svg::{
    Pixmap, fade,
    skia::{
        Color, FillRule, FilterQuality, GradientStop, LinearGradient, Paint, Path, PathBuilder, PixmapPaint,
        Point, RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform,
    },
};

/// The seconds at which each part begins. The program takes these from its music, so that the new form lands on
/// the big note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    /// It's completely white, swells and trembles.
    pub white: f32,
    pub shrinks: f32,
    /// Only a point is left.
    pub point: f32,
    /// The point becomes a line.
    pub line: f32,
    /// The line reaches from the top to the bottom.
    pub long: f32,
    /// The line opens into a pillar.
    pub opens: f32,
    /// The pillar is nearly as wide as it gets.
    pub wide: f32,
    /// The new form falls out of it.
    pub falls: f32,
    pub lands: f32,
    /// The light goes away, and it gets its colors.
    pub fades: f32,
    pub ends: f32,
}

impl Plan {
    /// For a picture, or when there's no music to follow.
    pub const PLAIN: Self = Self {
        white: 1.85,
        shrinks: 3.35,
        point: 3.85,
        line: 4.9,
        long: 5.2,
        opens: 5.9,
        wide: 6.5,
        falls: 7.5,
        lands: 7.95,
        fades: 8.6,
        ends: 9.9,
    };
}

/// What a picture shows, and where its feet are in it. In pixels.
pub struct Standing {
    pub picture: Pixmap,
    pub feet: (f32, f32),
    /// How high up its head goes.
    pub head: f32,
}

/// What flies around, from its element.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spark {
    Star,
    Bolt,
    Splinter,
    Flame,
    Bubble,
}

pub struct Growing {
    old: Standing,
    new: Standing,
    colors: [[u8; 3]; 3],
    spark: Spark,
    is_last_form: bool,
    plan: Plan,
    /// The size of its pictures, and where the feet are.
    size: (u32, u32),
    feet: (f32, f32),
}

impl Growing {
    /// `colors` are three from its own drawing.
    pub fn new(
        old: Standing,
        new: Standing,
        colors: [[u8; 3]; 3],
        element: &str,
        is_last_form: bool,
        plan: Plan,
    ) -> Self {
        let element = element.to_lowercase();
        let is = |words: &[&str]| words.iter().any(|w| element.contains(w));
        let spark = match () {
            _ if is(&["lightning", "electric", "static", "thunder", "neon", "plasma"]) => Spark::Bolt,
            _ if is(&["ice", "frost", "snow", "crystal", "glass", "porcelain", "hail", "salt"]) => {
                Spark::Splinter
            }
            _ if is(&["fire", "flame", "ember", "lava", "gas", "candle", "ash"]) => Spark::Flame,
            _ if is(&["water", "bubble", "honey", "rain", "foam", "slime", "fog", "mist"]) => Spark::Bubble,
            _ => Spark::Star,
        };
        let head = old.head.max(new.head);
        // There has to be room for the dark, for the ring of light, and for the fall.
        let half = [&old, &new].map(|s| s.feet.0.max(s.picture.width() as f32 - s.feet.0));
        let half = (half[0].max(half[1]) * 1.06).max(head * if is_last_form { 1.15 } else { 0.95 });
        let above = old.feet.1.max(new.feet.1).max(head * 1.5);
        let below = head * 0.26;
        let size = ((half * 2.0).ceil() as u32, (above + below).ceil() as u32);
        Self { old, new, colors, spark, is_last_form, plan, size, feet: (half, above) }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn feet(&self) -> (f32, f32) {
        self.feet
    }

    pub fn seconds(&self) -> f32 {
        self.plan.ends
    }

    /// How often the light turns around within one second, at most. See [`turns_of_light`].
    pub fn turns_of_light(&self) -> u32 {
        turns_of_light(self.seconds(), |t| self.draw(t))
    }

    pub fn draw(&self, seconds: f32) -> Pixmap {
        let (t, p) = (seconds, &self.plan);
        let mut canvas = Pixmap::new(self.size.0, self.size.1).expect("it isn't empty");
        let head = self.old.head.max(self.new.head);
        let (x, ground) = self.feet;
        let middle = ground - self.old.head * 0.45;

        // The dark around it. It's as wide and high as the picture, so it has no edge.
        let dark = ease(part(t, 0.0, 0.9)).min(1.0 - ease(part(t, p.fades, p.ends)));
        if dark > 0.0 {
            let (half, high) = (self.size.0 as f32 / 2.0, self.size.1 as f32 / 2.0);
            let stops = [(0.0, [8, 8, 20], 0.82), (0.55, [8, 8, 20], 0.72), (1.0, [8, 8, 20], 0.0)];
            let (zero, stops) = (Point::from_xy(0.0, 0.0), gradient(&stops, dark));
            let at = Transform::from_scale(half, high).post_translate(half, high);
            let area = Rect::from_xywh(0.0, 0.0, half * 2.0, high * 2.0);
            let shader = RadialGradient::new(zero, 0.0, zero, 1.0, stops, SpreadMode::Pad, at);
            if let (Some(shader), Some(area)) = (shader, area) {
                canvas.fill_rect(area, &paint(shader), Transform::identity(), None);
            }
        }

        // Its element comes in from both sides, and at the end it flies away.
        self.sparks_in(&mut canvas, t, (x, middle), head);

        if t < p.point {
            let glow = ease(part(t, 0.2, p.white));
            self.light(&mut canvas, (x, middle), self.old.head * (0.75 + 0.2 * glow), glow * 0.8);
            let swell = 1.0 + 0.13 * ease(part(t, p.white, p.shrinks));
            let trembles = part(t, p.white, p.shrinks) * (1.0 - part(t, p.shrinks - 0.12, p.shrinks));
            let shakes = (t * TAU * 6.0).sin() * trembles * self.old.head * 0.012;
            let small = part(t, p.shrinks, p.point).powi(3);
            let scale = swell * (1.0 - small) + 0.01 * small;
            // It shrinks into its middle, and not into its feet.
            let feet = (x + shakes, ground + (middle - ground) * small);
            let turn = small * 25.0;
            stand(&mut canvas, &self.old, feet, (scale, scale), turn, ease(part(t, 0.1, p.white)), 1.0);
        }
        let is_point = t >= p.shrinks + 0.2 && t < p.opens;
        if is_point {
            let comes = part(t, p.shrinks + 0.2, p.point);
            // While it waits, it breathes.
            let breath =
                1.0 + 0.12 * ((t - p.point).max(0.0) * TAU * 1.5).sin() * part(t, p.point, p.point + 0.2);
            let size = head * 0.05 * comes * breath;
            self.light(&mut canvas, (x, middle), size * 4.5, comes);
            self.circle(
                &mut canvas,
                (x, middle),
                size,
                &[(0.0, [255; 3], 1.0), (0.7, [255; 3], 1.0), (1.0, [255; 3], 0.0)],
                1.0,
            );
        }

        if t >= p.line && t < p.fades + 0.5 {
            let long = ease(part(t, p.line, p.long));
            // It opens quickly, and then gets a bit wider until the new form is there.
            let wide = 0.82 * ease(part(t, p.opens, p.wide)) + 0.18 * ease(part(t, p.wide, p.lands));
            let goes = ease(part(t, p.lands + 0.1, p.fades + 0.5));
            let most = head * if self.is_last_form { 0.52 } else { 0.36 };
            let half = (head * 0.012 + most * wide) * (1.0 - goes);
            let top = middle * (1.0 - long);
            let bottom = middle + (ground - middle) * long;
            self.pillar(&mut canvas, x, (top, bottom), half, 1.0 - goes * 0.5);
        }

        if t >= p.lands {
            // A ring of light runs outward on the ground.
            let runs = part(t, p.lands, p.lands + 0.9);
            let reach = head * if self.is_last_form { 1.05 } else { 0.85 };
            self.ring(&mut canvas, (x, ground), reach * (0.15 + 0.85 * ease(runs)), 1.0 - runs);
            self.sparks_out(&mut canvas, part(t, p.lands, p.ends - 0.3), (x, ground - head * 0.4), head);
        }

        if t >= p.falls {
            let fall = part(t, p.falls, p.lands).powi(2);
            let y = ground - (ground + self.new.head * 0.2) * (1.0 - fall);
            // It lands softly: it gets flatter once, and then a bit too long.
            let since = (t - p.lands).max(0.0);
            let bounce = if t < p.lands { -0.05 } else { 0.16 * (-4.5 * since).exp() * (since * 9.0).cos() };
            let scale = (1.0 + bounce * 0.7, 1.0 - bounce);
            let white = 1.0 - ease(part(t, p.lands + 0.25, p.fades + 0.5));
            let glow = 1.0 - ease(part(t, p.fades, p.ends));
            self.light(&mut canvas, (x, y - self.new.head * 0.45), self.new.head * 0.85, glow * 0.65);
            stand(&mut canvas, &self.new, (x, y), scale, 0.0, white, part(t, p.falls, p.falls + 0.1));
        }
        if t > 0.0 && t < p.ends {
            soften(&mut canvas);
        }
        canvas
    }

    /// For less motion: the old form only fades into the new one, and is gone when that would land.
    pub fn fade(&self, seconds: f32) -> Pixmap {
        let alone = |who: &Standing| {
            let mut canvas = Pixmap::new(self.size.0, self.size.1).expect("it isn't empty");
            stand(&mut canvas, who, self.feet, (1.0, 1.0), 0.0, 0.0, 1.0);
            canvas
        };
        let is_new = ease(part(seconds, self.plan.opens, self.plan.lands));
        let mut picture = alone(&self.new);
        fade(&alone(&self.old), &mut picture, 1.0 - is_new);
        picture
    }

    /// A soft light in its first color, with white in the middle.
    fn light(&self, canvas: &mut Pixmap, at: (f32, f32), radius: f32, strength: f32) {
        let [first, second, _] = self.colors;
        let stops = [
            (0.0, [255; 3], 0.85),
            (0.35, bright(first), 0.5),
            (0.7, bright(second), 0.16),
            (1.0, second, 0.0),
        ];
        self.circle(canvas, at, radius, &stops, strength);
    }

    fn circle(
        &self,
        canvas: &mut Pixmap,
        (x, y): (f32, f32),
        radius: f32,
        stops: &[(f32, [u8; 3], f32)],
        strength: f32,
    ) {
        if radius < 0.5 || strength <= 0.0 {
            return;
        }
        let at = Point::from_xy(x, y);
        let shader = RadialGradient::new(
            at,
            0.0,
            at,
            radius,
            gradient(stops, strength),
            SpreadMode::Pad,
            Transform::identity(),
        );
        let area = Rect::from_xywh(x - radius, y - radius, radius * 2.0, radius * 2.0);
        if let (Some(shader), Some(area)) = (shader, area) {
            canvas.fill_rect(area, &paint(shader), Transform::identity(), None);
        }
    }

    /// Its three colors, and white in the middle.
    fn pillar(&self, canvas: &mut Pixmap, x: f32, (top, bottom): (f32, f32), half: f32, strength: f32) {
        let [a, b, c] = self.colors.map(bright);
        let white = [255; 3];
        let stops = [
            (0.0, c, 0.0),
            (0.1, c, 0.65),
            (0.24, b, 0.85),
            (0.36, a, 0.95),
            (0.46, white, 1.0),
            (0.54, white, 1.0),
            (0.64, a, 0.95),
            (0.76, b, 0.85),
            (0.9, c, 0.65),
            (1.0, c, 0.0),
        ];
        let half = half.max(1.2);
        let (from, to) = (Point::from_xy(x - half, 0.0), Point::from_xy(x + half, 0.0));
        let shader =
            LinearGradient::new(from, to, gradient(&stops, strength), SpreadMode::Pad, Transform::identity());
        let mut path = PathBuilder::new();
        // Its lower end is round, like something that stands on the ground.
        let round = half * 0.22;
        path.move_to(x - half, top);
        path.line_to(x + half, top);
        path.line_to(x + half, bottom);
        path.cubic_to(x + half * 0.7, bottom + round, x - half * 0.7, bottom + round, x - half, bottom);
        path.close();
        if let (Some(shader), Some(path)) = (shader, path.finish()) {
            canvas.fill_path(&path, &paint(shader), FillRule::Winding, Transform::identity(), None);
        }
    }

    fn ring(&self, canvas: &mut Pixmap, (x, y): (f32, f32), radius: f32, strength: f32) {
        // Seen from the side, a circle on the ground is flat.
        let Some(area) = Rect::from_xywh(x - radius, y - radius * 0.17, radius * 2.0, radius * 0.34) else {
            return;
        };
        let Some(path) = PathBuilder::from_oval(area) else { return };
        for (width, color, alpha) in [(0.07, bright(self.colors[0]), 0.4), (0.025, [255; 3], 0.9)] {
            let stroke = Stroke { width: radius * width, ..Stroke::default() };
            canvas.stroke_path(&path, &solid(color, alpha * strength), &stroke, Transform::identity(), None);
        }
    }

    fn sparks_in(&self, canvas: &mut Pixmap, t: f32, (x, y): (f32, f32), head: f32) {
        const MANY: usize = 16;
        for i in 0..MANY {
            let chance = |n: usize| ((i * 7 + n * 13) as f32 * 0.618).fract();
            let start = 0.25 + (self.plan.shrinks - 0.75) * i as f32 / MANY as f32;
            let flies = part(t, start, start + 0.55);
            if flies <= 0.0 || flies >= 1.0 {
                continue;
            }
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let away = (1.0 - flies * flies) * head * (0.85 + 0.2 * chance(1)) + head * 0.12;
            let up = (chance(2) - 0.5) * 1.1;
            let at = (x + side * away * (up * 0.9).cos(), y - away * (up * 0.9).sin());
            let color = bright(self.colors[i % 3]);
            let turn = if side < 0.0 { 0.0 } else { PI };
            let size = head * (0.05 + 0.03 * chance(3));
            self.spark(canvas, at, size, turn - up * side, color, (flies * 5.0).min(1.0));
        }
    }

    fn sparks_out(&self, canvas: &mut Pixmap, runs: f32, (x, y): (f32, f32), head: f32) {
        const MANY: usize = 14;
        if runs <= 0.0 || runs >= 1.0 {
            return;
        }
        for i in 0..MANY {
            let chance = |n: usize| ((i * 5 + n * 11) as f32 * 0.618).fract();
            let turn = TAU * (i as f32 + chance(1) * 0.6) / MANY as f32;
            let away = head * (0.25 + (0.55 + 0.3 * chance(2)) * (1.0 - (1.0 - runs).powi(2)));
            let sinks = head * 0.18 * runs * runs;
            let at = (x + turn.cos() * away, y - turn.sin() * away * 0.8 + sinks);
            let size = head * (0.035 + 0.02 * chance(3)) * (1.0 - runs * 0.4);
            self.spark(canvas, at, size, -turn, bright(self.colors[i % 3]), (1.0 - runs).min(1.0));
        }
    }

    fn spark(
        &self,
        canvas: &mut Pixmap,
        at: (f32, f32),
        size: f32,
        turn: f32,
        color: [u8; 3],
        strength: f32,
    ) {
        let points: &[(f32, f32)] = match self.spark {
            Spark::Star => &[
                (1.0, 0.0),
                (0.22, 0.22),
                (0.0, 1.0),
                (-0.22, 0.22),
                (-1.0, 0.0),
                (-0.22, -0.22),
                (0.0, -1.0),
                (0.22, -0.22),
            ],
            Spark::Bolt => {
                &[(1.9, -0.1), (0.2, 0.6), (0.35, 0.12), (-1.7, 0.5), (-0.15, -0.55), (-0.3, -0.08)]
            }
            Spark::Splinter => &[(1.3, 0.0), (0.0, 0.42), (-0.9, 0.0), (0.0, -0.42)],
            Spark::Flame | Spark::Bubble => &[],
        };
        let mut path = PathBuilder::new();
        match self.spark {
            Spark::Flame => {
                path.move_to(-1.5, 0.0);
                path.cubic_to(-0.4, -0.2, 0.1, -0.7, 0.55, -0.55);
                path.cubic_to(1.15, -0.4, 1.15, 0.4, 0.55, 0.55);
                path.cubic_to(0.1, 0.7, -0.4, 0.2, -1.5, 0.0);
            }
            Spark::Bubble => path.push_circle(0.0, 0.0, 0.65),
            _ => {
                for (i, (x, y)) in points.iter().enumerate() {
                    if i == 0 { path.move_to(*x, *y) } else { path.line_to(*x, *y) }
                }
            }
        }
        path.close();
        let Some(path) = path.finish() else { return };
        let put = |scale: f32| {
            Transform::from_scale(size * scale, size * scale)
                .post_concat(Transform::from_rotate(turn.to_degrees()))
                .post_translate(at.0, at.1)
        };
        fill(canvas, &path, color, strength, put(1.0));
        fill(canvas, &path, [255; 3], strength * 0.9, put(0.5));
    }
}

/// How often the light turns around within one second, at most. More than three changes from dark to bright
/// and back can be dangerous, so whoever makes a plan has to check this.
pub fn turns_of_light(seconds: f32, draw: impl Fn(f32) -> Pixmap) -> u32 {
    let frames = (seconds * 20.0) as usize;
    let light: Vec<f32> = (0..frames)
        .map(|i| {
            let picture = draw(i as f32 / 20.0);
            let all: u64 = picture
                .pixels()
                .iter()
                .map(|p| 2 * p.red() as u64 + 7 * p.green() as u64 + p.blue() as u64)
                .sum();
            all as f32 / picture.pixels().len() as f32 / 2550.0
        })
        .collect();
    // Counts how often the light turns around, when the change is more than a tenth.
    let turns = light.windows(20).map(|second| {
        let (mut turns, mut last, mut up) = (0, second[0], None);
        for l in second {
            if (l - last).abs() > 0.1 {
                turns += u32::from(up.is_some_and(|up| up != (*l > last)));
                (up, last) = (Some(*l > last), *l);
            }
        }
        turns
    });
    turns.max().unwrap_or(0)
}

/// Lets everything fade out at the edges, because the picture ends there. The pillar goes up the furthest.
pub(crate) fn soften(canvas: &mut Pixmap) {
    let (width, height) = (canvas.width() as usize, canvas.height() as usize);
    let sides: Vec<f32> =
        (0..width).map(|x| ease(part(x.min(width - 1 - x) as f32, 0.0, width as f32 * 0.05))).collect();
    let (top, bottom) = (height as f32 * 0.16, height as f32 * 0.05);
    for (y, row) in canvas.data_mut().chunks_exact_mut(width * 4).enumerate() {
        let here = ease(part(y as f32, 0.0, top)).min(ease(part((height - 1 - y) as f32, 0.0, bottom)));
        for (pixel, side) in row.as_chunks_mut::<4>().0.iter_mut().zip(&sides) {
            let solid = here * side;
            if solid < 1.0 {
                for c in pixel {
                    *c = (*c as f32 * solid) as u8;
                }
            }
        }
    }
}

/// Puts it on its feet. `white` is from 0, its own colors, to 1.
fn stand(
    canvas: &mut Pixmap,
    who: &Standing,
    (x, y): (f32, f32),
    (wide, high): (f32, f32),
    turn: f32,
    white: f32,
    solid: f32,
) {
    let mut picture = who.picture.clone();
    if white > 0.0 {
        for p in picture.data_mut().as_chunks_mut::<4>().0 {
            let alpha = p[3] as f32;
            for c in &mut p[..3] {
                *c = (*c as f32 + (alpha - *c as f32) * white) as u8;
            }
        }
    }
    let at = Transform::from_translate(-who.feet.0, -who.feet.1)
        .post_scale(wide, high)
        .post_concat(Transform::from_rotate(turn))
        .post_translate(x, y);
    let how = PixmapPaint { opacity: solid, quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    canvas.draw_pixmap(0, 0, picture.as_ref(), &how, at, None);
}

/// How far `t` is between two moments, from 0 to 1.
pub(crate) fn part(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

/// Starts and ends slowly.
pub(crate) fn ease(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// The same color as light, so that a dark one can shine too.
pub(crate) fn bright(color: [u8; 3]) -> [u8; 3] {
    let most = color.into_iter().max().unwrap_or(0).max(1) as f32;
    color.map(|c| {
        let full = c as f32 * 255.0 / most;
        (full + (255.0 - full) * 0.15) as u8
    })
}

fn gradient(stops: &[(f32, [u8; 3], f32)], strength: f32) -> Vec<GradientStop> {
    stops.iter().map(|(at, color, alpha)| GradientStop::new(*at, rgba(*color, alpha * strength))).collect()
}

fn rgba([r, g, b]: [u8; 3], alpha: f32) -> Color {
    Color::from_rgba8(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

fn paint(shader: Shader<'static>) -> Paint<'static> {
    Paint { shader, anti_alias: true, ..Paint::default() }
}

pub(crate) fn solid(color: [u8; 3], alpha: f32) -> Paint<'static> {
    paint(Shader::SolidColor(rgba(color, alpha)))
}

fn fill(canvas: &mut Pixmap, path: &Path, color: [u8; 3], alpha: f32, at: Transform) {
    canvas.fill_path(path, &solid(color, alpha), FillRule::Winding, at, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(width: u32, height: u32, color: [u8; 3]) -> Standing {
        let mut picture = Pixmap::new(width, height).unwrap();
        picture.fill(rgba(color, 1.0));
        Standing { picture, feet: (width as f32 / 2.0, height as f32), head: height as f32 }
    }

    fn growing(is_last_form: bool) -> Growing {
        let colors = [[200, 40, 40], [40, 200, 40], [40, 40, 200]];
        let (old, new) = (block(60, 80, [200, 0, 0]), block(90, 150, [0, 0, 200]));
        Growing::new(old, new, colors, "Ice", is_last_form, Plan::PLAIN)
    }

    fn at(growing: &Growing, seconds: f32) -> [u8; 4] {
        let (x, y) = growing.feet();
        let p = growing.draw(seconds).pixel(x as u32, y as u32 - 20).unwrap();
        [p.red(), p.green(), p.blue(), p.alpha()]
    }

    #[test]
    fn it_starts_as_the_old_one_and_ends_as_the_new_one() {
        let it = growing(false);
        assert_eq!(at(&it, 0.0), [200, 0, 0, 255]);
        assert_eq!(at(&it, it.seconds()), [0, 0, 200, 255]);
        let corner = it.draw(it.seconds()).pixel(2, 2).unwrap();
        assert_eq!(corner.alpha(), 0, "nothing is left of the light");
    }

    #[test]
    fn the_new_one_is_on_the_ground_when_the_plan_says_so() {
        let colors = [[200, 40, 40], [40, 200, 40], [40, 40, 200]];
        let (old, new) = (block(60, 80, [200, 0, 0]), block(200, 150, [0, 0, 200]));
        let it = Growing::new(old, new, colors, "Ice", false, Plan::PLAIN);
        let plan = Plan::PLAIN;
        // The new one is wider than the pillar, so next to the pillar there's only the dark until it has landed.
        let red = |seconds: f32| {
            let (x, y) = it.feet();
            it.draw(seconds).pixel(x as u32 + 85, y as u32 - 20).unwrap().red()
        };
        assert!(red(plan.point + 0.1) < 60, "only a point is left, and that's higher up");
        assert!(red(plan.lands - 0.25) < 60, "it still falls");
        assert!(red(plan.lands + 0.02) > 240, "it's there, and still white");
    }

    #[test]
    fn the_last_form_has_a_wider_pillar() {
        let lit = |it: &Growing| {
            let picture = it.draw(Plan::PLAIN.wide + 0.3);
            picture.pixels().iter().filter(|p| p.red() > 235 && p.green() > 235).count() as f32
                / it.size().0 as f32
        };
        assert!(lit(&growing(true)) > lit(&growing(false)) * 1.2);
    }

    #[test]
    fn with_less_motion_one_only_fades_into_the_other() {
        let it = growing(false);
        let (x, y) = it.feet();
        let at = |seconds: f32| it.fade(seconds).pixel(x as u32, y as u32 - 20).unwrap();
        let (before, after) = (at(Plan::PLAIN.opens), at(Plan::PLAIN.lands));
        assert_eq!((before.red(), before.blue()), (200, 0));
        assert_eq!((after.red(), after.blue()), (0, 200));
        let blue: Vec<_> = (0..200).map(|i| at(i as f32 / 20.0).blue()).collect();
        assert!(blue.windows(2).all(|two| (0..20).contains(&(two[1] as i32 - two[0] as i32))), "{blue:?}");
        let all = |seconds: f32| it.fade(seconds).pixels().iter().filter(|p| p.alpha() > 0).count();
        assert_eq!((all(0.0), all(3.0)), (60 * 80, 60 * 80), "there's no light around it");
    }

    #[test]
    fn nothing_flashes() {
        for is_last_form in [false, true] {
            let turns = growing(is_last_form).turns_of_light();
            assert!(turns <= 2, "{turns} in one second");
        }
    }
}
