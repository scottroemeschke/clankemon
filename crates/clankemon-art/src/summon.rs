//! How a clankemon comes to your desktop: an orb flies in, hits a ground that nobody sees, and breaks open. Out comes a
//! shape in its own colors that glows, and the shape turns into the real one.
//!
//! Now and then, it comes in another way. All of it is worked out, and nothing is a drawing.

mod paint;

use std::f32::consts::{PI, TAU};

use clankemon_svg::{
    Pixmap,
    skia::{FilterQuality, PixmapPaint, Transform},
};

use crate::grow::{Standing, bright, ease, part, soften, turns_of_light};
use paint::{
    Orb, Rgb, Skin, WHITE, broken, chance, glow, mix, orb, puff, rays, rgb, ring, squares, star, streak,
};

/// The ways in which one can come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Throw {
    Classic,
    /// So heavy that it rolls in on the ground.
    Heavy,
    /// It lands, and nothing happens. At first.
    Dud,
    /// It falls down in flames.
    Comet,
    /// Something went wrong with the picture.
    Glitch,
    Gold,
}

impl Throw {
    pub const ALL: [Self; 6] = [Self::Classic, Self::Heavy, Self::Dud, Self::Comet, Self::Glitch, Self::Gold];

    /// How many of a hundred are like this.
    pub fn percent(self) -> u32 {
        match self {
            Self::Classic => 84,
            Self::Heavy | Self::Dud => 5,
            Self::Comet => 3,
            Self::Glitch => 2,
            Self::Gold => 1,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Heavy => "heavy",
            Self::Dud => "dud",
            Self::Comet => "comet",
            Self::Glitch => "glitch",
            Self::Gold => "gold",
        }
    }

    /// `dice` can be any number.
    pub fn roll(dice: u64) -> Self {
        let mut left = (dice % 100) as u32;
        for it in Self::ALL {
            match left.checked_sub(it.percent()) {
                Some(rest) => left = rest,
                None => return it,
            }
        }
        Self::Classic
    }

    /// How long it takes until everybody is really there.
    pub fn seconds(self) -> f32 {
        self.beats().ends
    }

    /// When the orb is on the ground for the first time.
    pub fn hits(self) -> f32 {
        self.beats().hits
    }

    fn beats(self) -> Beats {
        let [hits, opens, out, real, ends] = match self {
            Self::Classic => [0.45, 0.85, 1.2, 1.35, 1.95],
            Self::Heavy => [0.0, 2.0, 2.4, 2.6, 3.25],
            Self::Dud => [0.45, 2.55, 2.85, 2.95, 3.5],
            Self::Comet => [0.5, 0.75, 1.35, 1.6, 2.4],
            Self::Glitch => [0.6, 0.95, 1.2, 1.45, 2.3],
            Self::Gold => [1.0, 2.1, 2.55, 2.9, 3.9],
        };
        Beats { hits, opens, out, real, ends }
    }
}

/// When what happens, in seconds.
#[derive(Clone, Copy)]
struct Beats {
    /// The orb is on the ground for the first time.
    hits: f32,
    opens: f32,
    /// The shape is as big as it gets.
    out: f32,
    /// It starts to turn into the real one.
    real: f32,
    ends: f32,
}

pub struct Summon {
    who: Standing,
    throw: Throw,
    beats: Beats,
    /// -1 if the orb comes from the left, and 1 from the right.
    side: f32,
    /// How long everything is measured: about as high as a grown-up.
    unit: f32,
    skin: Skin,
    /// The colors of the shape, at its top and at its feet.
    shape: [Rgb; 2],
    /// How far inside of it a pixel is, from 0 at its edge to 1.
    inside: Vec<f32>,
    /// The light around the shape, and how much wider it is than the shape on each side.
    halo: (Pixmap, f32),
    size: (u32, u32),
    feet: (f32, f32),
}

impl Summon {
    /// `colors` are three from its own drawing, and `tall` is how high a grown-up is in pixels. `side` is where the orb
    /// comes from: -1 is the left, and 1 the right.
    pub fn new(who: Standing, colors: [[u8; 3]; 3], throw: Throw, tall: f32, side: f32) -> Self {
        let [first, second, third] = colors.map(|c| rgb(bright(c)));
        let gold = [255.0, 200.0, 50.0];
        let skin = match throw {
            Throw::Gold => Skin { top: gold, bottom: [226.0, 146.0, 24.0], seam: WHITE, is_metal: true },
            Throw::Heavy => {
                Skin { top: [126.0, 134.0, 152.0], bottom: [78.0, 84.0, 102.0], seam: first, is_metal: true }
            }
            _ => Skin {
                top: mix(rgb(colors[0]), first, 0.55),
                bottom: mix(rgb(colors[1]), [44.0, 36.0, 74.0], 0.55),
                seam: mix(third, WHITE, 0.35),
                is_metal: false,
            },
        };
        let shape = match throw {
            Throw::Gold => [[255.0, 226.0, 120.0], [255.0, 176.0, 32.0]],
            Throw::Comet => [first, [255.0, 122.0, 40.0]],
            _ => [mix(first, WHITE, 0.12), second],
        };
        let unit = who.head.clamp(tall * 0.72, tall * 1.4);
        let half = who.feet.0.max(who.picture.width() as f32 - who.feet.0) * 1.12;
        let half = half.max(unit * if matches!(throw, Throw::Heavy | Throw::Comet) { 1.75 } else { 1.4 });
        let above = who.feet.1.max(who.head * 1.35).max(unit * 1.5);
        let below = (who.picture.height() as f32 - who.feet.1).max(unit * 0.26);
        let (inside, halo) = around_it(&who.picture, unit * 0.045, shape);
        Self {
            throw,
            beats: throw.beats(),
            side: side.signum(),
            unit,
            skin,
            shape,
            inside,
            halo,
            size: ((half * 2.0).ceil() as u32, (above + below).ceil() as u32),
            feet: (half, above),
            who,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn feet(&self) -> (f32, f32) {
        self.feet
    }

    pub fn seconds(&self) -> f32 {
        self.beats.ends
    }

    /// When it's out, so that it can say something.
    pub fn is_out_at(&self) -> f32 {
        self.beats.out
    }

    pub fn draw(&self, t: f32) -> Pixmap {
        let mut canvas = Pixmap::new(self.size.0, self.size.1).expect("it isn't empty");
        match self.throw {
            Throw::Classic => self.classic(&mut canvas, t),
            Throw::Heavy => self.heavy(&mut canvas, t),
            Throw::Dud => self.dud(&mut canvas, t),
            Throw::Comet => self.comet(&mut canvas, t),
            Throw::Glitch => self.glitch(&mut canvas, t),
            Throw::Gold => self.gold(&mut canvas, t),
        }
        if t < self.beats.ends {
            soften(&mut canvas);
        }
        canvas
    }

    /// How often the light turns around within one second, at most. See [`turns_of_light`].
    pub fn turns_of_light(&self) -> u32 {
        turns_of_light(self.seconds(), |t| self.draw(t))
    }

    fn classic(&self, canvas: &mut Pixmap, t: f32) {
        let (b, r) = (self.beats, self.unit * 0.13);
        self.dust(canvas, t - b.hits, 0.55);
        if t < b.opens + 0.3 {
            self.flight(canvas, t, r, 1.0);
        }
        self.bursts(canvas, t, self.hover(b.opens, r), 1.0);
        self.comes_out(canvas, t, self.hover(b.opens, r));
    }

    /// Where it is on its way: a wide throw, one hit, and then up to where it opens.
    fn hover(&self, t: f32, r: f32) -> (f32, f32) {
        let ((x, ground), b) = (self.feet, self.beats);
        let floor = ground - r;
        if t < b.hits {
            let way = t / b.hits;
            let from = self.unit * 1.25 * self.side;
            let up = self.unit * (0.62 * (1.0 - way) + 1.5 * way * (1.0 - way));
            return (x + from * (1.0 - way), floor - up);
        }
        let jump = part(t, b.hits, b.opens);
        (x, floor - self.unit * 0.42 * (1.0 - (1.0 - jump).powi(2)))
    }

    fn flight(&self, canvas: &mut Pixmap, t: f32, r: f32, solid: f32) {
        let b = self.beats;
        let spin = |t: f32| -self.side * (t * 13.0).min(b.hits * 13.0 + (t - b.hits).max(0.0) * 6.0);
        // What it leaves behind while it's fast.
        for i in (1..9).rev() {
            let past = t - i as f32 * 0.016;
            if past > 0.0 && past < b.hits {
                let fades = 1.0 - i as f32 / 9.0;
                glow(
                    canvas,
                    self.hover(past, r),
                    r * (0.6 + 0.8 * fades),
                    self.shape[0],
                    0.5 * fades * solid,
                );
            }
        }
        let opens = part(t, b.opens - 0.1, b.opens + 0.3);
        let hit = (t - b.hits).max(0.0);
        let mut it = Orb::new(self.hover(t.min(b.opens), r), r);
        it.roll = spin(t.min(b.opens)) * (1.0 - ease(part(t, b.hits, b.opens)));
        it.squash = if t < b.hits { -0.14 } else { 0.5 * (-16.0 * hit).exp() - 0.12 * part(hit, 0.05, 0.15) };
        it.squash *= 1.0 - part(t, b.opens - 0.15, b.opens);
        it.lit = 0.35 + 0.65 * part(t, b.hits, b.opens);
        it.open = ease(opens) * 1.5;
        it.solid = solid * (1.0 - part(opens, 0.45, 1.0)) * part(t, 0.0, 0.06);
        glow(canvas, it.at, r * 2.6, self.skin.seam, it.lit * 0.5 * it.solid);
        orb(canvas, &it, &self.skin);
    }

    /// Dust, and a ring that runs outward where something hits the ground.
    fn dust(&self, canvas: &mut Pixmap, since: f32, much: f32) {
        let runs = part(since, 0.0, 0.5);
        if since < 0.0 || runs >= 1.0 {
            return;
        }
        let ((x, y), u) = (self.feet, self.unit);
        let far = 1.0 - (1.0 - runs).powi(3);
        ring(canvas, (x, y), u * (0.12 + far * much), u * 0.03, self.shape[0], (1.0 - runs) * 0.9);
        for i in 0..10 {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let away = side * u * far * much * (0.4 + 0.7 * chance(i, 1));
            let up = u * 0.09 * far * chance(i, 2) * (1.0 + much);
            let size = u * (0.03 + 0.035 * chance(i, 3)) * (0.5 + far) * (0.6 + much * 0.6);
            puff(canvas, (x + away, y - up - size * 0.4), size, [214.0, 208.0, 226.0], (1.0 - runs) * 0.75);
        }
    }

    /// The light when it breaks open.
    fn bursts(&self, canvas: &mut Pixmap, t: f32, at: (f32, f32), much: f32) {
        let (b, u) = (self.beats, self.unit);
        let runs = part(t, b.opens - 0.05, b.out + 0.25);
        if runs <= 0.0 || runs >= 1.0 {
            return;
        }
        let far = 1.0 - (1.0 - runs).powi(3);
        let left = 1.0 - ease(runs);
        glow(canvas, at, u * (0.25 + 0.75 * far) * much, self.shape[0], left * 0.95);
        rays(canvas, at, u * (0.3 + 0.95 * far) * much, self.shape[0], runs * 0.6, left * 0.7);
        for i in 0..14 {
            let angle = TAU * (i as f32 + chance(i, 4) * 0.7) / 14.0;
            let away = u * much * (0.12 + (0.5 + 0.35 * chance(i, 5)) * far);
            let (sin, cos) = angle.sin_cos();
            let spot = (at.0 + cos * away, at.1 + sin * away * 0.9 + u * 0.12 * runs * runs);
            star(
                canvas,
                spot,
                u * (0.03 + 0.03 * chance(i, 6)) * (1.0 - runs * 0.5),
                self.shape[i % 2],
                left,
            );
        }
    }

    /// The shape grows out of the light at `from`, lands, and turns into the real one from its feet up.
    fn comes_out(&self, canvas: &mut Pixmap, t: f32, from: (f32, f32)) {
        let b = self.beats;
        if t < b.opens {
            return;
        }
        let grows = part(t, b.opens, b.out);
        let since = (t - b.out).max(0.0);
        // It gets a bit too big, and swings back.
        let size = 1.0 - (1.0 - grows).powi(3) + 0.12 * (grows * PI).sin();
        let swings = if t < b.out {
            -0.16 * (grows * PI).sin()
        } else {
            0.1 * (-7.0 * since).exp() * (since * 17.0).cos()
        };
        let settled = 1.0 - part(t, b.ends - 0.25, b.ends);
        let swings = swings * settled;
        let lands = grows.powi(2);
        let middle = self.who.head * 0.45 * size.min(1.0);
        let feet = (
            from.0 + (self.feet.0 - from.0) * lands,
            (from.1 + middle) + (self.feet.1 - from.1 - middle) * lands,
        );
        self.shape_at(canvas, t, feet, (size * (1.0 - swings * 0.7), size * (1.0 + swings)));
    }

    /// The shape itself, with its light, and as much of the real one as there already is.
    fn shape_at(&self, canvas: &mut Pixmap, t: f32, feet: (f32, f32), scale: (f32, f32)) {
        let b = self.beats;
        let real = part(t, b.real, b.ends - 0.12);
        let glows = 1.0 - ease(part(t, b.real, b.ends));
        let breath = 0.9 + 0.1 * (t * 9.0).sin();
        let (halo, wider) = &self.halo;
        let its_feet = (self.who.feet.0 + wider, self.who.feet.1 + wider);
        put(canvas, halo, its_feet, feet, scale, glows * breath);
        let picture = if real >= 1.0 { self.who.picture.clone() } else { self.half_real(real, t) };
        put(canvas, &picture, self.who.feet, feet, scale, part(t, b.opens, b.opens + 0.06));
        if real > 0.0 && real < 1.0 {
            // Sparks rise where it becomes real.
            let line = self.who.head * real;
            for i in 0..9 {
                let life = (t * 1.9 + chance(i, 7)).fract();
                let x = feet.0 + (chance(i, 8) - 0.5) * self.who.picture.width() as f32 * 0.8;
                let y = feet.1 - line - life * self.unit * 0.2;
                star(canvas, (x, y), self.unit * 0.032 * (1.0 - life), self.shape[0], glows.min(1.0 - life));
            }
        }
    }

    /// Up to a line, it's real. Above it, it's only light in its colors.
    fn half_real(&self, real: f32, t: f32) -> Pixmap {
        let mut picture = self.who.picture.clone();
        let (width, head, ground) = (picture.width() as usize, self.who.head, self.who.feet.1);
        let top = ground - head;
        let soft = head * 0.07;
        // Where the line is, seen from its feet. It isn't straight.
        let line = |x: f32| real * (head * 1.3) - soft * 2.0 + (x * 0.11 + t * 9.0).sin() * soft * 0.35;
        let lines: Vec<f32> = (0..width).map(|x| line(x as f32 * 210.0 / self.unit)).collect();
        for (i, (p, inside)) in
            picture.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(&self.inside).enumerate()
        {
            if p[3] == 0 {
                continue;
            }
            let (x, y) = (i % width, (i / width) as f32);
            let above = ground - y - lines[x];
            let light = ease(part(above, -soft, soft * 0.6));
            if light <= 0.0 {
                continue;
            }
            let color = mix(self.shape[0], self.shape[1], part(y, top, ground));
            let mut color = mix(mix(color, WHITE, 0.78), color, ease(*inside));
            if self.throw == Throw::Gold {
                // Light runs over it, like over a coin.
                let shine = ((x as f32 + y * 0.6) / self.unit * 1.6 - t * 2.4).rem_euclid(1.6);
                color = mix(color, WHITE, (1.0 - (shine - 0.2).abs() / 0.13).max(0.0));
            }
            let hot = 1.0 - (above / (soft * 1.6)).abs().min(1.0);
            color = mix(color, WHITE, if real > 0.0 { hot } else { 0.0 });
            let alpha = p[3] as f32 / 255.0;
            for (c, new) in p.iter_mut().zip(color) {
                *c = (*c as f32 * (1.0 - light) + new * alpha * light) as u8;
            }
        }
        picture
    }

    /// It rolls in, swings back and forth until it lies still, and then its lid flies off.
    fn heavy(&self, canvas: &mut Pixmap, t: f32) {
        let ((x, ground), b, u) = (self.feet, self.beats, self.unit);
        let r = u * 0.27;
        let from = self.side * u * 2.0;
        // It gets slower, rolls a bit too far, and comes back.
        let way = |t: f32| {
            let rolls = part(t, 0.0, 1.05);
            let swing = (t - 1.05).max(0.0);
            from * (1.0 - rolls).powf(1.7) - self.side * u * 0.13 * (swing * 7.5).sin() * (-3.6 * swing).exp()
        };
        let (at, speed) = (way(t), (way(t) - way(t - 0.03)).abs() / u);
        if t < 1.25 {
            for i in 0..12 {
                let past = t - i as f32 * 0.06 - 0.03;
                if past < 0.0 {
                    continue;
                }
                let age = i as f32 / 12.0;
                let size = u * (0.04 + 0.09 * age) * (0.7 + 0.5 * chance(i, 2));
                let spot = (x + way(past) + self.side * r * 0.5, ground - size * 0.6 - u * 0.05 * age);
                puff(canvas, spot, size, [206.0, 200.0, 216.0], (1.0 - age) * 0.7 * part(speed, 0.0, 0.03));
            }
        }
        // It presses on the ground.
        let trembles = (part(t, b.opens - 0.5, b.opens) * (1.0 - part(t, b.opens, b.opens + 0.05))).powi(2);
        let shakes = (t * TAU * 13.0).sin() * trembles * u * 0.014;
        let (runs, falls) = (part(t, b.opens, b.opens + 0.75), t - b.opens);
        if runs < 1.0 {
            let mut it = Orb::new((x + at + shakes, ground - r), r);
            it.roll = at / r;
            it.lit = 0.15 + 0.85 * part(t, 1.2, b.opens);
            it.solid = 1.0 - part(runs, 0.55, 1.0);
            glow(canvas, it.at, r * 1.9, self.skin.seam, 0.55 * trembles);
            if t >= b.opens {
                // The two halves fall apart to the sides, and turn.
                for side in [-1.0_f32, 1.0] {
                    let mut half = it;
                    let up = u * (1.5 * falls - 2.6 * falls * falls);
                    half.at = (x + side * u * 0.85 * falls, ground - r - up.max(-r * 0.2));
                    half.roll = it.roll + side * falls * 5.0;
                    half.radius = r * 0.8;
                    orb(canvas, &half, &self.skin);
                }
            } else {
                orb(canvas, &it, &self.skin);
            }
        }
        // Steam comes out of the seam before it goes.
        for i in 0..10 {
            let life = (t * 1.7 + chance(i, 1)).fract();
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let spot = (x + side * (r + u * 0.5 * life), ground - r - u * 0.25 * life * chance(i, 3));
            let much = part(t, b.opens - 0.45, b.opens - 0.2) * (1.0 - part(t, b.opens, b.opens + 0.3));
            puff(canvas, spot, u * (0.03 + 0.09 * life), [236.0, 238.0, 246.0], (1.0 - life) * much * 0.8);
        }
        let from = (x, ground - r);
        self.dust(canvas, t - b.opens, 1.1);
        self.bursts(canvas, t, from, 1.15);
        self.comes_out(canvas, t, from);
        self.dust(canvas, t - b.out, 0.8);
    }

    /// It lands and lies there. It blinks, coughs, hops twice, and only then somebody pops out.
    fn dud(&self, canvas: &mut Pixmap, t: f32) {
        let ((x, ground), b, u) = (self.feet, self.beats, self.unit);
        let r = u * 0.13;
        self.dust(canvas, t - b.hits, 0.5);
        if t < b.hits {
            return self.flight(canvas, t, r, 1.0);
        }
        // Each hop: when, how long, and how high.
        const HOPS: [(f32, f32, f32); 4] =
            [(0.45, 0.34, 0.2), (0.79, 0.2, 0.06), (1.75, 0.2, 0.1), (2.1, 0.3, 0.26)];
        let hop = HOPS.iter().find(|(at, long, _)| (*at..at + long).contains(&t));
        let up = hop.map_or(0.0, |(at, long, high)| {
            let way = (t - at) / long;
            4.0 * way * (1.0 - way) * high * u
        });
        let landed = HOPS.iter().map(|(at, long, _)| t - at - long).filter(|since| *since >= 0.0);
        let since = landed.fold(t - b.hits, f32::min);
        let mut it = Orb::new((x, ground - r - up), r);
        it.squash = 0.4 * (-15.0 * since).exp() * if up > 0.0 { 0.3 } else { 1.0 };
        // It looks left and right, as if somebody was in there.
        let waits = part(t, 1.05, 1.2) * (1.0 - part(t, 1.6, 1.7));
        it.roll = 0.3 * (t * 9.0).sin() * waits;
        it.at.0 += it.roll * r;
        let blinks = part((t * 5.0).sin(), 0.2, 0.6) * part(t, 1.0, 1.1);
        it.lit = 0.1 + 0.6 * blinks + part(t, 2.4, b.opens);
        // Right before, it swells.
        it.radius = r * (1.0 + 0.5 * part(t, 2.4, b.opens).powi(2));
        it.at.1 = ground - it.radius - up;
        let opens = part(t, b.opens, b.opens + 0.2);
        it.open = opens * 1.8;
        it.solid = 1.0 - opens;
        if t < b.opens + 0.2 {
            orb(canvas, &it, &self.skin);
        }
        let coughs = t - 1.62;
        for i in 0..6 {
            let life = part(coughs, i as f32 * 0.03, 0.7 + i as f32 * 0.03);
            if life > 0.0 && life < 1.0 {
                let side = (chance(i, 2) - 0.5) * 0.5;
                let spot = (x + side * u * life, ground - r * 2.0 - u * 0.38 * life);
                puff(canvas, spot, u * (0.03 + 0.06 * life), [120.0, 116.0, 134.0], (1.0 - life) * 0.8);
            }
        }
        let from = (x, ground - r);
        self.bursts(canvas, t, from, 0.9);
        self.comes_out(canvas, t, from);
    }

    /// It falls down in flames, and somebody gets up out of the fire.
    fn comet(&self, canvas: &mut Pixmap, t: f32) {
        let ((x, ground), b, u) = (self.feet, self.beats, self.unit);
        let r = u * 0.14;
        let way = |t: f32| {
            let left = 1.0 - (t / b.hits).clamp(0.0, 1.0).powf(1.5);
            (x + self.side * u * 1.5 * left, ground - r - u * 1.7 * left)
        };
        let (red, yellow) = ([255.0, 84.0, 28.0], [255.0, 208.0, 74.0]);
        if t < b.hits {
            for i in (0..26).rev() {
                let age = i as f32 / 26.0;
                let past = way(t - age * 0.24);
                let shakes = (chance(i, (t * 30.0) as usize) - 0.5) * u * 0.1 * age;
                let size = r * (1.7 - 1.3 * age);
                let color = mix(yellow, red, age * 1.4);
                glow(canvas, (past.0 + shakes, past.1 - shakes), size * 1.3, color, 0.75 * (1.0 - age));
            }
            let mut it = Orb::new(way(t), r);
            it.roll = -self.side * t * 20.0;
            it.lit = 1.0;
            glow(canvas, it.at, r * 2.4, yellow, 0.7);
            orb(canvas, &it, &self.skin);
        }
        let since = t - b.hits;
        if since >= 0.0 {
            // Cracks in the ground, which go out slowly.
            let left = 1.0 - ease(part(t, b.real, b.ends - 0.2));
            let long = 1.0 - (1.0 - part(since, 0.0, 0.18)).powi(3);
            for i in 0..9 {
                let angle = PI * (i as f32 + 0.5) / 9.0 * 2.0;
                let far = u * (0.35 + 0.4 * chance(i, 1)) * long;
                let middle = (x + angle.cos() * far * 0.55, ground + angle.sin() * far * 0.1);
                let end = (x + (angle + 0.25).cos() * far, ground + (angle + 0.25).sin() * far * 0.17);
                for (wide, color, alpha) in [(0.05, red, 0.8), (0.022, yellow, 1.0)] {
                    streak(canvas, (x, ground), middle, u * wide, color, left * alpha);
                    streak(canvas, middle, end, u * wide * 0.6, color, left * alpha);
                }
            }
            for i in 0..14 {
                let life = part(since, 0.0, 0.7 + 0.3 * chance(i, 2));
                if life >= 1.0 {
                    continue;
                }
                let side = (i as f32 / 13.0 - 0.5) * 2.0;
                let up = (1.1 + 0.9 * chance(i, 3)) * life - 2.1 * life * life;
                let spot = (x + side * u * 1.15 * life, ground - up.max(0.0) * u);
                glow(canvas, spot, u * 0.07 * (1.2 - life), mix(yellow, red, life), 1.0 - life * life);
            }
        }
        self.dust(canvas, since, 1.25);
        self.dust(canvas, since - 0.12, 0.85);
        let flash = 1.0 - ease(part(since, 0.0, 0.5));
        if since >= 0.0 {
            glow(canvas, (x, ground - u * 0.1), u * (0.7 + 0.4 * (1.0 - flash)), yellow, flash * 0.95);
        }
        if t < b.opens {
            return;
        }
        // Flames around its feet while it gets up.
        let burns = part(t, b.opens, b.opens + 0.15) * (1.0 - ease(part(t, b.real, b.ends - 0.3)));
        let flames = |canvas: &mut Pixmap, all: std::ops::Range<usize>, high: f32| {
            for i in all {
                let life = (t * 1.8 + chance(i, 4)).fract();
                let spot = (
                    x + (chance(i, 5) - 0.5) * u * 1.1 * (1.0 - life * 0.4),
                    ground - life * u * high * (0.6 + 0.6 * chance(i, 6)),
                );
                let color = mix(yellow, red, life * 1.3);
                glow(canvas, spot, u * 0.16 * (1.0 - life), color, burns * (1.0 - life) * 0.9);
            }
        };
        flames(canvas, 0..20, 0.8);
        let grows = part(t, b.opens, b.out);
        let after = (t - b.out).max(0.0);
        let high = ease(grows) + 0.07 * (grows * PI).sin();
        let swings =
            0.05 * (-6.0 * after).exp() * (after * 14.0).sin() * (1.0 - part(t, b.ends - 0.25, b.ends));
        let wide = 0.55 + 0.45 * ease(part(grows, 0.0, 0.7));
        self.shape_at(canvas, t, self.feet, (wide - swings, high + swings));
        flames(canvas, 20..34, 0.3);
    }

    /// The picture is broken: the orb jumps from place to place, and the shape comes in as big squares that get smaller.
    fn glitch(&self, canvas: &mut Pixmap, t: f32) {
        let (b, u) = (self.beats, self.unit);
        let r = u * 0.15;
        // Twelve pictures a second are enough for this one.
        let beat = (t * 12.0) as usize;
        let slow = beat as f32 / 12.0;
        if t < b.opens + 0.1 {
            let mut at = self.hover(slow.min(b.opens), r);
            at.0 += (chance(beat, 3) - 0.5) * u * 0.3 * (1.0 - part(slow, b.hits, b.opens));
            let mut it = Orb::new(at, r);
            it.roll = (beat % 4) as f32 * PI / 2.0;
            it.lit = (beat % 2) as f32;
            orb(canvas, &it, &self.skin);
            // Where it also could have been.
            if beat.is_multiple_of(3) {
                it.at.0 += u * 0.42 * -self.side;
                it.solid = 0.45;
                orb(canvas, &it, &self.skin);
            }
        }
        if t >= b.opens {
            let runs = part(t, b.opens, b.real);
            for i in 0..34 {
                let (angle, from) = (TAU * chance(i, 1), self.hover(b.opens, r));
                let away = u * (0.15 + 0.8 * chance(i, 2)) * (1.0 - (1.0 - runs).powi(2));
                let side = u * (0.025 + 0.045 * chance(i, 3)) * (1.0 - runs);
                let snap = |x: f32| (x / (u * 0.04)).round() * u * 0.04;
                let spot = (snap(from.0 + angle.cos() * away), snap(from.1 + angle.sin() * away));
                let color = [self.shape[0], self.shape[1], WHITE][i % 3];
                streak(
                    canvas,
                    (spot.0, spot.1 - side / 2.0),
                    (spot.0 + side * 2.0, spot.1),
                    side,
                    color,
                    1.0,
                );
            }
            self.shape_at(canvas, t, self.feet, (1.0, 1.0));
        }
        let clears = part(slow, b.opens, b.ends - 0.35);
        let side = [0.075, 0.055, 0.04, 0.028, 0.018, 0.0][(clears * 5.0) as usize];
        if t < b.ends - 0.2 {
            squares(canvas, (side * u) as usize);
            let much = if beat % 5 == 4 { 0.15 } else { 0.9 };
            broken(canvas, much * (1.0 - clears * 0.75), beat);
        }
    }

    /// Slow and splendid: it floats in, hangs in its own light, and everything is made of gold.
    fn gold(&self, canvas: &mut Pixmap, t: f32) {
        let ((x, ground), b, u) = (self.feet, self.beats, self.unit);
        let r = u * 0.16;
        let gold = [255.0, 208.0, 70.0];
        let way = |t: f32| {
            let comes = ease(part(t, 0.0, b.hits));
            let rises = ease(part(t, b.hits, b.opens - 0.3));
            let floats = (t * 3.2).sin() * u * 0.02 * rises;
            let from = self.side * u * 1.2 * (1.0 - comes);
            (x + from, ground - r - u * (1.05 * (1.0 - comes).powf(1.3) + 0.5 * rises) - floats)
        };
        let from = way(b.opens);
        // The light behind it stays until it's real.
        let shines = ease(part(t, b.hits, b.opens)) * (1.0 - ease(part(t, b.real, b.ends - 0.1)));
        let middle = if t < b.opens {
            way(t)
        } else {
            (x, from.1 + (ground - self.who.head * 0.5 - from.1) * ease(part(t, b.opens, b.out)))
        };
        rays(canvas, middle, u * 1.25, gold, t * 0.7, shines * 0.75);
        glow(canvas, middle, u * 0.8, gold, shines * 0.55);
        // Gold dust falls off on its way.
        for i in 0..30 {
            let born = i as f32 / 30.0 * b.opens;
            let life = part(t, born, born + 0.9);
            if t < born || life >= 1.0 {
                continue;
            }
            let at = way(born);
            let spot = (
                at.0 + (chance(i, 1) - 0.5) * r * 2.2,
                (at.1 + (chance(i, 2) - 0.3) * r + life * life * u * 0.45).min(ground),
            );
            star(canvas, spot, u * (0.018 + 0.028 * chance(i, 3)) * (1.0 - life), gold, 1.0 - life);
        }
        self.dust(canvas, t - b.hits, 0.7);
        if t < b.opens + 0.35 {
            let opens = part(t, b.opens - 0.1, b.opens + 0.35);
            let mut it = Orb::new(way(t.min(b.opens)), r * (1.0 + 0.12 * part(t, b.opens - 0.35, b.opens)));
            it.roll = -self.side * 5.0 * (1.0 - ease(part(t, 0.0, b.hits)))
                + TAU * ease(part(t, b.hits, b.opens - 0.2));
            it.squash = if t < b.hits { 0.0 } else { 0.25 * (-10.0 * (t - b.hits)).exp() };
            it.lit = part(t, 0.3, b.opens);
            it.open = ease(opens) * 1.7;
            it.solid = part(t, 0.0, 0.1) * (1.0 - part(opens, 0.5, 1.0));
            orb(canvas, &it, &self.skin);
        }
        self.bursts(canvas, t, from, 1.35);
        self.comes_out(canvas, t, from);
        self.dust(canvas, t - b.out, 1.0);
        // A few last sparks around it.
        let left = part(t, b.out, b.out + 0.2) * (1.0 - part(t, b.ends - 0.3, b.ends));
        for i in 0..12 {
            let life = (t * 1.3 + chance(i, 5)).fract();
            let angle = TAU * chance(i, 6);
            let far = u * (0.35 + 0.35 * chance(i, 7));
            let spot = (x + angle.cos() * far, ground - self.who.head * 0.5 + angle.sin() * far);
            star(canvas, spot, u * 0.05 * (life * PI).sin(), gold, left);
        }
    }
}

/// How far inside each pixel is, and the light around the whole shape. Both come from its blurred opacity.
fn around_it(picture: &Pixmap, soft: f32, [top, bottom]: [Rgb; 2]) -> (Vec<f32>, (Pixmap, f32)) {
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let step = soft.max(1.0) as usize;
    let wider = step * 4;
    let (wide, high) = (width + wider * 2, height + wider * 2);
    let mut light = vec![0.0; wide * high];
    for (y, row) in picture.pixels().chunks_exact(width).enumerate() {
        for (x, p) in row.iter().enumerate() {
            light[(y + wider) * wide + x + wider] = f32::from(p.alpha()) / 255.0;
        }
    }
    let near = blurred(&light, (wide, high), step);
    let inside = (0..width * height).map(|i| {
        let near = near[(i / width + wider) * wide + i % width + wider];
        ((near - 0.5) * 2.4).clamp(0.0, 1.0)
    });
    let inside = inside.collect();
    let far = blurred(&near, (wide, high), step * 2);
    let mut halo = Pixmap::new(wide as u32, high as u32).expect("it isn't empty");
    for (i, p) in halo.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let alpha = (far[i] * 1.5).min(0.85);
        let color = mix(top, bottom, (i / wide) as f32 / high as f32);
        *p = [color[0], color[1], color[2], 255.0].map(|c| (c * alpha) as u8);
    }
    (inside, (halo, wider as f32))
}

/// The middle of everything around it. Twice, so that it has no corners.
fn blurred(from: &[f32], (wide, high): (usize, usize), step: usize) -> Vec<f32> {
    let mut all = from.to_vec();
    let mut line = vec![0.0; wide.max(high)];
    for _ in 0..2 {
        for (many, long, next, jump) in [(high, wide, 1, wide), (wide, high, wide, 1)] {
            for start in (0..many).map(|i| i * jump) {
                (0..long).for_each(|i| line[i] = all[start + i * next]);
                let mut sum: f32 = line[..step.min(long)].iter().sum();
                for i in 0..long {
                    sum += if i + step < long { line[i + step] } else { 0.0 };
                    sum -= if i > step { line[i - step - 1] } else { 0.0 };
                    all[start + i * next] = sum / (2 * step + 1) as f32;
                }
            }
        }
    }
    all
}

/// Puts a picture on its feet.
fn put(
    canvas: &mut Pixmap,
    picture: &Pixmap,
    its_feet: (f32, f32),
    feet: (f32, f32),
    (wide, high): (f32, f32),
    solid: f32,
) {
    if wide < 0.01 || high < 0.01 || solid <= 0.0 {
        return;
    }
    let at = Transform::from_translate(-its_feet.0, -its_feet.1)
        .post_scale(wide, high)
        .post_translate(feet.0, feet.1);
    let how =
        PixmapPaint { opacity: solid.min(1.0), quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    canvas.draw_pixmap(0, 0, picture.as_ref(), &how, at, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grow::solid;
    use clankemon_svg::skia::Rect;

    /// A blue block, with nothing around it.
    fn summon(throw: Throw) -> Summon {
        let mut picture = Pixmap::new(90, 130).unwrap();
        let block = Rect::from_xywh(10.0, 20.0, 70.0, 100.0).unwrap();
        picture.fill_rect(block, &solid([0, 0, 200], 1.0), Transform::identity(), None);
        let who = Standing { picture, feet: (45.0, 120.0), head: 100.0 };
        Summon::new(who, [[40, 40, 200], [60, 90, 220], [200, 200, 40]], throw, 100.0, -1.0)
    }

    fn at(it: &Summon, seconds: f32) -> [u8; 4] {
        let (x, y) = it.feet();
        let p = it.draw(seconds).pixel(x as u32, y as u32 - 50).unwrap();
        [p.red(), p.green(), p.blue(), p.alpha()]
    }

    #[test]
    fn everybody_ends_as_the_real_one() {
        for throw in Throw::ALL {
            let it = summon(throw);
            assert_eq!(at(&it, 0.0)[3], 0, "{throw:?}: nobody is there yet");
            let out = at(&it, it.is_out_at());
            assert!(out[3] > 200 && out[0] > 30, "{throw:?} is a shape of light: {out:?}");
            let (last, (x, y)) = (it.draw(it.seconds()), it.feet());
            assert_eq!(at(&it, it.seconds()), [0, 0, 200, 255], "{throw:?}");
            let left = last.pixels().iter().filter(|p| p.alpha() > 0).count();
            assert_eq!(left, 70 * 100, "{throw:?}: nothing is left of the light");
            assert_eq!(last.pixel(x as u32, y as u32 + 2).unwrap().alpha(), 0, "{throw:?} is on the ground");
        }
    }

    #[test]
    fn the_orb_comes_from_the_side_that_you_say() {
        let of = |side| {
            let mut it = summon(Throw::Classic);
            it.side = side;
            let picture = it.draw(0.15);
            let half = picture.width() as usize / 2;
            let is_left = |(i, _): &(usize, _)| i % picture.width() as usize <= half;
            let seen = picture.pixels().iter().enumerate().filter(|(_, p)| p.alpha() > 100);
            let (left, right): (Vec<_>, Vec<_>) = seen.partition(is_left);
            (left.len(), right.len())
        };
        let ((left, none), (nothing, right)) = (of(-1.0), of(1.0));
        assert!(left > 100 && right > 100 && none == 0 && nothing == 0, "{left} {none} {nothing} {right}");
    }

    #[test]
    fn most_are_normal_and_gold_is_the_rarest() {
        assert_eq!(Throw::ALL.map(Throw::percent).iter().sum::<u32>(), 100);
        for throw in Throw::ALL {
            let many = (0..100).filter(|dice| Throw::roll(*dice) == throw).count();
            assert_eq!(many as u32, throw.percent(), "{throw:?}");
        }
        assert_eq!(Throw::roll(199), Throw::Gold);
    }

    #[test]
    fn nothing_flashes() {
        std::thread::scope(|all| {
            for throw in Throw::ALL {
                all.spawn(move || {
                    let turns = summon(throw).turns_of_light();
                    assert!(turns <= 2, "{throw:?}: {turns} in one second");
                });
            }
        });
    }
}
