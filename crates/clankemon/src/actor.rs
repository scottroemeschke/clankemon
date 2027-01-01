//! Somebody on your desktop: a clankemon or an egg, how it moves right now, and its newest picture.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Instant, SystemTime},
};

use anyhow::{Context as _, Result};
use clankemon_art::{
    Form, GROUND, Growing, Move, Pack,
    egg::{self, Hatching, Motion, colors_of},
    grow::Plan,
    grow::Standing,
    looks::{Dressed, Look, holo, skin::Skin},
    signs::{self, Sign},
    typed,
};
use clankemon_core::{Catalog, Egg, Id, Shell};
use clankemon_svg::{Drawing, Pixmap, Player};
use gpui::RenderImage;

use crate::picture::{Fading, mirror, to_image};

/// How long one movement changes into the next one, in seconds.
const CHANGE: f32 = 0.3;
/// It raises its hand when it needs you, and that shouldn't look like a twitch.
const RAISE: f32 = 0.5;
/// With less motion, how long one pose fades into the next.
const FADES: f32 = 0.6;
/// With less motion, everybody holds the pose that they have after so many seconds. By then, every hand is up, and
/// whoever is happy laughs.
const POSE: f32 = 1.2;
/// How long the light runs up over it when it turns into a holo.
const RISES: f32 = 2.6;
/// How long the light of a holo needs to go around once.
const AROUND: f32 = 9.0;
/// A rainbow needs an hour for all its colors. In so many steps, nobody sees one of them.
const HOUR: u64 = 3600;
const STEPS: u64 = 120;
/// How strong a holo shimmers when nobody looks at it.
const QUIET: f32 = 0.5;
/// How high a grown-up is in the drawings, without its horns. So a baby is smaller, and a last form bigger.
const GROWN_UP: f32 = 330.0;
/// An egg on the desktop, compared with its own drawing, when a grown-up is one pixel high.
const EGG: f32 = 0.7 / 210.0;
/// The light of a special egg.
const GOLDEN: [u8; 3] = [0xff, 0xd4, 0x5e];

/// Where something is, in logical pixels: around the middle of its feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub width: f32,
    pub height: f32,
    /// How much of it is above the ground.
    pub above: f32,
    /// How far up its head goes. There's more room above it, for jumping.
    pub head: f32,
    /// How wide it is with everything around it, such as the light when an egg hatches.
    pub room: f32,
}

pub struct Clankemon {
    pub kind: String,
    pub form: Form,
    pub look: Look,
    drawings: HashMap<Move, Drawing>,
    /// Only for a rainbow, whose colors move on.
    rainbows: Vec<Arc<Skin>>,
    /// How far they are, in steps.
    turn: u64,
    /// How long each movement takes. What's around it may have a rhythm of its own.
    seconds: HashMap<Move, f32>,
    /// Where it is on its sheet: left, top, width and height.
    frame: [f32; 4],
    /// Where its highest point is while it stands there, on its sheet.
    top: f32,
    /// How far it reaches from the middle to the left and to the right while it stands there, on its sheet.
    reaches: [f32; 2],
    /// It looks in the other direction.
    pub is_mirrored: bool,
    /// How high above the ground a sign has to be, for each movement that has one.
    above: HashMap<Move, f32>,
    /// The color of its signs.
    pub color: egg::Color,
    does: Move,
    player: Option<Player>,
    /// Since when it does this. So short movements start at their beginning.
    since: Instant,
    /// The last movement while it turns into this one, and since when it did that.
    leaving: Option<(Move, Instant)>,
    /// Its light keeps moving, whatever it does.
    born: Instant,
    /// How strong it shimmers right now, if it's a holo.
    shimmer: f32,
    /// Where the mouse is on it: 0 is its left edge, and 1 its right one.
    pub looked_at: Option<f32>,
    /// Where the mouse is, seen from its head: -1 is far left or up, and 1 far right or down.
    pub eyes_follow: Option<(f32, f32)>,
    eyes: (f32, f32),
    /// Since when its dream has come true, in this moment.
    dawn: Option<Instant>,
    /// Less motion: it holds one pose for each movement, and fades to the next one.
    pub holds_still: bool,
    pose: Option<(Pose, Fading)>,
    pub picture: Option<Arc<RenderImage>>,
}

/// What it does, if it's a holo, how wide the picture is, if it's mirrored, and how far its rainbow is.
type Pose = (Move, bool, u32, bool, u64);

impl Clankemon {
    pub fn new(kind: &str, form: Form, look: Look) -> Result<Self> {
        let pack = Pack::get();
        let (mut drawings, mut seconds) = (HashMap::new(), HashMap::new());
        let (mut frame, mut rainbows) = (pack.frame(kind, form)?, Vec::new());
        for does in Move::ALL {
            let mut drawing = pack.drawing(kind, form, does)?;
            seconds.insert(does, drawing.seconds());
            if look != Look::default() {
                let dressed = dressed(kind, form, does, &look)?;
                (drawing, frame) = (dressed.drawing()?, dressed.frame);
                rainbows.extend(dressed.skin.filter(|skin| skin.is_rainbow()));
            }
            drawings.insert(does, drawing);
        }
        let mut small = drawings[&Move::Idle].player(100);
        let small = small.draw(0.0);
        let first = small.pixels().iter().position(|p| p.alpha() > 100).unwrap_or(0) as u32 / small.width();
        let columns = small.pixels().chunks(small.width() as usize);
        let is_there = |p: &&clankemon_svg::skia::PremultipliedColorU8| p.alpha() > 100;
        let ends = columns.fold([50, 50], |[left, right], row| {
            let first = row.iter().position(|p| is_there(&p)).unwrap_or(50);
            let last = row.iter().rposition(|p| is_there(&p)).unwrap_or(50);
            [left.min(first), right.max(last)]
        });
        let with_sign = drawings.iter().filter(|(does, _)| Sign::of(**does).is_some());
        let above = with_sign.map(|(does, drawing)| (*does, signs::above(drawing, frame))).collect();
        let color = signs::color_of(&drawings[&Move::Idle]);
        Ok(Self {
            above,
            color,
            kind: kind.into(),
            form,
            look,
            drawings,
            rainbows,
            turn: 0,
            seconds,
            top: frame[1] + first as f32 * frame[2] / 100.0,
            reaches: [50.0 - ends[0] as f32, ends[1] as f32 - 50.0].map(|part| part * frame[2] / 100.0),
            is_mirrored: false,
            frame,
            does: Move::Idle,
            player: None,
            since: Instant::now(),
            leaving: None,
            born: Instant::now(),
            shimmer: QUIET,
            looked_at: None,
            eyes_follow: None,
            eyes: (0.0, 0.0),
            dawn: None,
            holds_still: false,
            pose: None,
            picture: None,
        })
    }

    /// Its dream just came true: it stops, and light runs up over it. Then it's happy.
    pub fn becomes_holo(&mut self) {
        (self.look.is_holo, self.dawn) = (true, Some(Instant::now()));
    }

    /// What it does in that moment, whatever your agent does.
    pub fn does_at_dawn(&mut self) -> Option<Move> {
        let seconds = self.dawn?.elapsed().as_secs_f32();
        if seconds < RISES {
            return Some(Move::Idle);
        }
        let is_over = seconds > RISES + self.seconds(Move::Celebrating);
        self.dawn = self.dawn.filter(|_| !is_over);
        (!is_over).then_some(Move::Celebrating)
    }

    /// When a grown-up is this high.
    pub fn place(&self, height: f32) -> Place {
        let scale = height / GROWN_UP;
        Place {
            width: self.frame[2] * scale,
            room: self.frame[2] * scale,
            height: self.frame[3] * scale,
            above: (GROUND - self.frame[1]) * scale,
            head: (GROUND - self.top) * scale,
        }
    }

    /// How it stands there, for a big moment. In pixels, and `scale` is how many each logical one has.
    pub fn standing(&self, height: f32, scale: f32) -> Standing {
        let place = self.place(height);
        let width = (place.width * scale).round() as u32;
        let mut picture = self.drawings[&Move::Idle].player(width).draw(0.0).clone();
        if self.is_mirrored {
            mirror(&mut picture);
        }
        let feet = (picture.width() as f32 / 2.0, place.above * scale);
        Standing { picture, feet, head: place.head * scale }
    }

    /// The colors of its light.
    pub fn three_colors(&self) -> [[u8; 3]; 3] {
        colors_of(&self.drawings[&Move::Idle]).map(|c| c.0)
    }

    /// How far it reaches from its middle to this side, with -1 for the left one, when a grown-up is this high.
    pub fn reach(&self, is_mirrored: bool, side: f32, height: f32) -> f32 {
        self.reaches[usize::from((side > 0.0) != is_mirrored)] * height / GROWN_UP
    }

    /// Where it is on its picture while it stands there: left, top, right and bottom. And how big the picture is.
    /// All of it in the drawing's own units.
    pub fn body(&self) -> ([f32; 4], (f32, f32)) {
        let size = (self.frame[2], self.frame[3]);
        let all = [0.0, 0.0, size.0, size.1];
        (self.drawings[&Move::Idle].player(150).outline(0.0).unwrap_or(all), size)
    }

    pub fn seconds(&self, does: Move) -> f32 {
        self.seconds[&does]
    }

    /// Where a sign has to be, above the ground.
    pub fn sign_above(&self, does: Move, height: f32) -> f32 {
        self.above.get(&does).map_or(0.0, |above| above * height / GROWN_UP)
    }

    /// Its dream comes true right now.
    pub fn is_at_dawn(&self) -> bool {
        self.dawn.is_some()
    }

    /// Draws it. `width` is in real pixels. Gives back the picture from before.
    pub fn draw(&mut self, does: Move, width: u32) -> Option<Arc<RenderImage>> {
        self.turn_rainbow(does);
        if self.holds_still {
            return self.draw_pose(does, width);
        }
        self.pose = None;
        let is_new = does != self.does && self.player.is_some();
        if self.player.as_ref().is_none_or(|p| is_new || p.width() != width) {
            let drawing = &self.drawings[&does];
            let after = is_new.then(|| drawing.after(&self.drawings[&self.does]).ok()).flatten();
            self.leaving = after.as_ref().map(|_| (self.does, self.since));
            self.player = Some(after.as_ref().unwrap_or(drawing).player(width));
            if is_new {
                self.since = Instant::now();
            }
            self.does = does;
        }
        let player = self.player.as_mut()?;
        // Eyes jump, but not at once.
        let (x, y) = self.eyes_follow.filter(|_| does == Move::Idle).unwrap_or((0.0, 0.0));
        let x = if self.is_mirrored { -x } else { x };
        self.eyes = (self.eyes.0 + (x - self.eyes.0) * 0.45, self.eyes.1 + (y - self.eyes.1) * 0.45);
        player.looks_at = self.eyes;
        let seconds = self.since.elapsed().as_secs_f32();
        let raises = |(old, _): &(Move, Instant)| Move::NeedsYou == *old || Move::NeedsYou == does;
        let takes = if self.leaving.as_ref().is_some_and(raises) { RAISE } else { CHANGE };
        self.leaving = self.leaving.take().filter(|_| seconds < takes);
        let canvas = match &self.leaving {
            Some((_, since)) => {
                let left = 1.0 - arrives(seconds / takes, does == Move::NeedsYou);
                player.draw_from(since.elapsed().as_secs_f32(), left, seconds)
            }
            None => player.draw(seconds),
        };
        if !self.look.is_holo && !self.is_mirrored {
            return self.picture.replace(to_image(canvas));
        }
        let mut canvas = canvas.clone();
        if !self.look.is_holo {
            mirror(&mut canvas);
            return self.picture.replace(to_image(&canvas));
        }
        let wanted = if self.looked_at.is_some() || self.dawn.is_some() { 1.0 } else { QUIET };
        self.shimmer += (wanted - self.shimmer) * 0.2;
        let at = self.born.elapsed().as_secs_f32() / AROUND + self.looked_at.unwrap_or(0.0) * 0.6;
        let risen = self.dawn.map_or(1.0, |since| (since.elapsed().as_secs_f32() / RISES).min(1.0));
        holo::shine(&mut canvas, at, self.shimmer, risen);
        if self.is_mirrored {
            mirror(&mut canvas);
        }
        self.picture.replace(to_image(&canvas))
    }

    /// Its pieces are painted again when the colors have moved on, and not for each picture.
    fn turn_rainbow(&mut self, does: Move) {
        let is_changing = self.leaving.is_some() || (does != self.does && self.player.is_some());
        if self.rainbows.is_empty() || is_changing {
            return;
        }
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();
        let turn = now % HOUR * STEPS / HOUR + 1;
        if turn != self.turn {
            self.turn = turn;
            self.rainbows.iter().for_each(|skin| skin.set_turn(turn as f32 / STEPS as f32));
            self.player = None;
        }
    }

    fn draw_pose(&mut self, does: Move, width: u32) -> Option<Arc<RenderImage>> {
        let new = (does, self.look.is_holo, width, self.is_mirrored, self.turn);
        if self.pose.as_ref().is_none_or(|(old, _)| *old != new) {
            let mut player = self.drawings[&does].player(width);
            let mut picture = player.draw(if does == Move::Idle { 0.0 } else { POSE }).clone();
            (self.does, self.player, self.leaving, self.since) = (does, Some(player), None, Instant::now());
            if self.look.is_holo {
                holo::shine(&mut picture, 0.0, QUIET, 1.0);
            }
            if self.is_mirrored {
                mirror(&mut picture);
            }
            let fading = match self.pose.take() {
                // It only fades if it's as big as before, and looks in the same direction.
                Some(((_, was_holo, wide, is_mirrored, _), mut fading))
                    if (wide, is_mirrored) == (new.2, new.3) =>
                {
                    let becomes_holo = self.look.is_holo && !was_holo;
                    fading.change(picture, if becomes_holo { RISES } else { FADES });
                    fading
                }
                _ => Fading::new(picture),
            };
            self.pose = Some((new, fading));
        }
        self.pose.as_mut()?.1.draw().and_then(|picture| self.picture.replace(picture))
    }

    /// How solid it is there, from 0 to 255. In real pixels, from its left top corner.
    pub fn opacity_at(&self, x: i32, y: i32) -> u8 {
        let there = |p: &Player| p.opacity_at(if self.is_mirrored { p.width() as i32 - 1 - x } else { x }, y);
        self.player.as_ref().map_or(0, there)
    }

    pub fn is_still_changing(&self) -> bool {
        self.leaving.is_some() || self.pose.as_ref().is_some_and(|(_, fading)| fading.is_changing())
    }
}

/// How far a change is, from 0 to 1. A raised hand swings a bit too far first.
fn arrives(t: f32, swings: bool) -> f32 {
    if !swings {
        return t * t * (3.0 - 2.0 * t);
    }
    let (over, t) = (1.2, t - 1.0);
    1.0 + (over + 1.0) * t.powi(3) + over * t.powi(2)
}

/// One that grows up right now.
pub struct GrowingUp {
    pub id: Id,
    /// How it is afterwards.
    pub next: Clankemon,
    growing: Growing,
    /// For a grown-up of this height, and how many real pixels each logical one has.
    height: f32,
    scale: f32,
    since: Instant,
    pub picture: Option<Arc<RenderImage>>,
}

impl GrowingUp {
    /// It begins at `starts`, which can be a moment from now.
    pub fn new(
        id: Id,
        old: &Clankemon,
        next: Clankemon,
        element: &str,
        (height, scale): (f32, f32),
        (plan, starts): (Plan, Instant),
    ) -> Self {
        let [before, after] = [old, &next].map(|it| it.standing(height, scale));
        let is_last = next.form == Form::Last;
        let growing = Growing::new(before, after, next.three_colors(), element, is_last, plan);
        Self { id, next, growing, height, scale, since: starts, picture: None }
    }

    /// It stays where it is, also when you change the size meanwhile.
    pub fn place(&self) -> Place {
        let ((width, height), (_, above)) = (self.growing.size(), self.growing.feet());
        let [width, height, above] = [width as f32, height as f32, above].map(|x| x / self.scale);
        Place { width, height, above, head: self.next.place(self.height).head, room: width }
    }

    /// With `only_fades`, there's no light, and nothing moves.
    pub fn draw(&mut self, only_fades: bool) -> Option<Arc<RenderImage>> {
        let seconds = self.seconds().min(self.growing.seconds());
        let picture = if only_fades { self.growing.fade(seconds) } else { self.growing.draw(seconds) };
        self.picture.replace(to_image(&picture))
    }

    pub fn is_done(&self) -> bool {
        self.seconds() >= self.growing.seconds()
    }

    fn seconds(&self) -> f32 {
        self.since.elapsed().as_secs_f32()
    }
}

pub struct EggOnDesk {
    pub id: Id,
    look: egg::Egg,
    /// In steps of the turns. It changes how it looks.
    progress: f32,
    /// What it does as long as it doesn't shake or hatch.
    does: Motion,
    motion: Motion,
    player: Option<Player>,
    since: Instant,
    /// Where its highest point is, in its drawing.
    top: f32,
    /// Less motion: it only fades from one pose to the next, and also when it hatches.
    pub holds_still: bool,
    pose: Option<Fading>,
    pub picture: Option<Arc<RenderImage>>,
    /// The light that a special egg floats above, and how wide it's drawn.
    below: Option<(u32, Arc<RenderImage>)>,
}

impl EggOnDesk {
    pub fn new(egg: &Egg, catalog: &Catalog) -> Result<Self> {
        let (look, progress) = (look(&egg.inside.shell, egg.is_special(), catalog)?, egg.progress());
        Ok(Self {
            id: egg.id(),
            top: top(&look, progress),
            look,
            progress,
            does: Motion::Wobble,
            motion: Motion::Wobble,
            player: None,
            since: Instant::now(),
            holds_still: false,
            pose: None,
            picture: None,
            below: None,
        })
    }

    pub fn place(&self, height: f32) -> Place {
        let scale = height * EGG;
        Place {
            width: egg::WIDTH * scale,
            height: egg::HEIGHT * scale,
            above: egg::GROUND * scale,
            head: (egg::GROUND - self.top) * scale,
            room: 2.0 * egg::WIDTH * scale,
        }
    }

    pub fn set_progress(&mut self, progress: f32) {
        if progress != self.progress {
            self.progress = progress;
            self.top = top(&self.look, progress);
            self.player = None;
        }
    }

    /// What a clankemon would do now. It goes on after a shake.
    pub fn does(&mut self, does: Move) {
        let new = match does {
            // It has no mouth.
            Move::Idle | Move::Talking => Motion::Wobble,
            Move::Working => Motion::Works,
            Move::NeedsYou => Motion::NeedsYou,
            Move::Celebrating => Motion::Celebrates,
            Move::Stuck => Motion::Stuck,
            Move::Sleeping => Motion::Sleeps,
        };
        if new != self.does {
            let is_free = self.motion == self.does;
            self.does = new;
            if is_free {
                self.play(new);
            }
        }
    }

    pub fn play(&mut self, motion: Motion) {
        (self.motion, self.player, self.since) = (motion, None, Instant::now());
    }

    /// It begins at `starts`, which can be a moment from now.
    pub fn hatch(&mut self, plan: Hatching, starts: Instant) {
        (self.motion, self.player, self.since) = (Motion::Hatch(plan), None, starts);
    }

    pub fn is_hatching(&self) -> bool {
        matches!(self.motion, Motion::Hatch(_))
    }

    /// If it has hatched, so the shell is gone.
    pub fn is_open(&self) -> bool {
        self.is_hatching() && self.seconds() >= self.motion.seconds()
    }

    /// Whether every picture counts, because it does more than lie there.
    pub fn is_moving(&self) -> bool {
        !matches!(self.motion, Motion::Wobble | Motion::Sleeps)
            || self.pose.as_ref().is_some_and(Fading::is_changing)
    }

    /// How high it hops right now.
    pub fn lift(&self, height: f32) -> f32 {
        if self.holds_still { 0.0 } else { self.motion.lift(self.seconds()) * height * EGG }
    }

    /// Where a sign has to be, above the ground. The "!" hops along with it.
    pub fn sign_above(&self, does: Move, height: f32) -> f32 {
        let jumps = if does == Move::Celebrating { 44.0 } else { 4.0 };
        self.place(height).head
            + jumps * height * EGG
            + if does == Move::Celebrating { 0.0 } else { self.lift(height) }
    }

    /// How bright the light from inside is, from 0 to 1.
    pub fn light(&self) -> f32 {
        let Motion::Hatch(plan) = self.motion else { return 0.0 };
        if self.holds_still {
            return 0.0;
        }
        let seconds = self.seconds();
        // It already shines through the shell while it trembles. Then it opens quickly, but never as a flash. It
        // only goes when the baby is there.
        let before = ((seconds - plan.trembles) / (plan.opens - plan.trembles)).clamp(0.0, 1.0);
        0.3 * before + 0.7 * ((seconds - plan.opens) / 0.4).clamp(0.0, 1.0)
    }

    /// How solid it is. With less motion, it fades away instead of breaking, and is gone when the baby comes.
    pub fn solid(&self) -> f32 {
        match self.motion {
            Motion::Hatch(plan) if self.holds_still => {
                1.0 - ((self.seconds() - plan.opens) / (plan.ends - plan.opens)).clamp(0.0, 1.0)
            }
            _ => 1.0,
        }
    }

    /// The color of the light that comes out. For a special one, it's the one that it floats above.
    pub fn color(&self) -> [u8; 3] {
        if self.look.is_special { GOLDEN } else { self.look.colors[0].0 }
    }

    /// The same one for a terminal. It gets restless with its last hint.
    pub fn typed(&self) -> typed::Egg {
        typed::Egg { shell: self.color(), pattern: self.look.colors[1].0, is_soon: self.progress >= 0.75 }
    }

    pub fn is_special(&self) -> bool {
        self.look.is_special
    }

    /// What it floats above, and how bright that is. It's gone soon after the shell has opened.
    pub fn below(&self) -> Option<(Arc<RenderImage>, f32)> {
        let bright = match self.motion {
            Motion::Hatch(plan) => 1.0 - ((self.seconds() - plan.opens) / 0.9).clamp(0.0, 1.0),
            _ => 1.0,
        };
        self.below.as_ref().map(|(_, light)| (light.clone(), bright))
    }

    /// Gives back the picture from before.
    pub fn draw_below(&mut self, width: u32) -> Option<Arc<RenderImage>> {
        if !self.look.is_special || self.below.as_ref().is_some_and(|(wide, _)| *wide == width) {
            return None;
        }
        let drawing = self.look.light().and_then(|svg| Drawing::parse(&svg).ok())?;
        let light = to_image(drawing.player(width).draw(0.0));
        self.below.replace((width, light)).map(|(_, old)| old)
    }

    pub fn sign_color(&self) -> egg::Color {
        signs::readable(self.look.colors)
    }

    fn seconds(&self) -> f32 {
        self.since.elapsed().as_secs_f32()
    }

    pub fn draw(&mut self, width: u32) -> Option<Arc<RenderImage>> {
        // Its movements start again and again, but a shake only happens once.
        if matches!(self.motion, Motion::Shake(_)) && self.seconds() >= self.motion.seconds() {
            self.play(self.does);
        }
        let is_new = self.player.is_none() || self.pose.is_none();
        if self.player.as_ref().is_none_or(|p| p.width() != width) {
            match Drawing::parse(&self.look.moving(self.progress, self.motion)) {
                Ok(drawing) => self.player = Some(drawing.player(width)),
                Err(error) => crate::log::failed("draw", "can't draw an egg", &error),
            }
        }
        if self.holds_still {
            if is_new || self.pose.as_ref().is_some_and(|pose| pose.width() != width) {
                // Asleep, it leans over, and that takes a while. Everything else begins with how it stands there.
                let at = if self.motion == Motion::Sleeps { self.motion.seconds() / 2.0 } else { 0.0 };
                let picture = self.player.as_mut()?.draw(at).clone();
                match &mut self.pose {
                    Some(pose) if pose.width() == width => pose.change(picture, FADES),
                    pose => *pose = Some(Fading::new(picture)),
                }
            }
            return self.pose.as_mut()?.draw().and_then(|picture| self.picture.replace(picture));
        }
        self.pose = None;
        let seconds = match self.motion {
            Motion::Hatch(_) | Motion::Shake(_) => self.seconds().min(self.motion.seconds() - 0.01),
            _ => self.seconds(),
        };
        self.picture.replace(to_image(self.player.as_mut()?.draw(seconds)))
    }

    pub fn opacity_at(&self, x: i32, y: i32) -> u8 {
        self.player.as_ref().map_or(0, |p| p.opacity_at(x, y))
    }
}

fn top(look: &egg::Egg, progress: f32) -> f32 {
    let Ok(drawing) = Drawing::parse(&look.moving(progress, Motion::Wobble)) else { return 0.0 };
    let mut small = drawing.player(50);
    let small = small.draw(0.0);
    let first = small.pixels().iter().position(|p| p.alpha() > 100).unwrap_or(0) as u32 / small.width();
    first as f32 * egg::WIDTH / 50.0
}

/// What's above it right now: a "!", "zzz" or a star.
#[derive(Default)]
pub struct SignOnDesk {
    shown: Option<(Sign, egg::Color, Player, Instant)>,
    /// Less motion: it fades in, and then only stands there.
    pub holds_still: bool,
    pose: Option<Fading>,
    pub picture: Option<Arc<RenderImage>>,
}

impl SignOnDesk {
    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    /// Gives back the picture from before.
    pub fn draw(&mut self, sign: Option<Sign>, color: egg::Color, width: u32) -> Option<Arc<RenderImage>> {
        let Some(sign) = sign else {
            (self.shown, self.pose) = (None, None);
            return self.picture.take();
        };
        let is_same =
            |(s, c, p, _): &(Sign, egg::Color, Player, _)| (*s, *c, p.width()) == (sign, color, width);
        let is_new = !self.shown.as_ref().is_some_and(is_same);
        if is_new {
            match Drawing::parse(&sign.draw(color)) {
                Ok(drawing) => self.shown = Some((sign, color, drawing.player(width), Instant::now())),
                Err(error) => crate::log::failed("draw", "can't draw a sign", &error),
            }
        }
        let (_, _, player, since) = self.shown.as_mut()?;
        if self.holds_still {
            if is_new || self.pose.is_none() {
                // By then, all three "z" are there, and the star is as big as it gets.
                let picture = player.draw(if sign == Sign::Sleeps { 2.8 } else { POSE }).clone();
                let nothing = Pixmap::new(picture.width(), picture.height())?;
                self.pose.insert(Fading::new(nothing)).change(picture, FADES);
            }
            return self.pose.as_mut()?.draw().and_then(|picture| self.picture.replace(picture));
        }
        self.pose = None;
        self.picture.replace(to_image(player.draw(since.elapsed().as_secs_f32())))
    }
}

/// With its rare colors and traits. If one of them doesn't work, it's better to see it without them than not at all.
pub fn dressed(kind: &str, form: Form, does: Move, look: &Look) -> Result<Dressed> {
    let pack = Pack::get();
    pack.dressed(kind, form, does, look).or_else(|error| {
        crate::log::failed("draw", format_args!("can't dress {kind}"), &error);
        Ok(Dressed { svg: pack.svg(kind, form, does)?, frame: pack.frame(kind, form)?, skin: None })
    })
}

/// Each of its seven parts comes from the egg of a kind.
pub fn look(shell: &Shell, is_special: bool, catalog: &Catalog) -> Result<egg::Egg> {
    let of = |part: usize| of_kind(&shell.0[part], catalog);
    Ok(egg::Egg {
        shape: of(0)?.shape,
        size: of(1)?.size,
        colors: of(2)?.colors,
        pattern: of(3)?.pattern,
        surface: of(4)?.surface,
        extra: of(5)?.extra,
        effect: of(6)?.effect,
        is_special,
    })
}

pub fn of_kind(kind: &str, catalog: &Catalog) -> Result<egg::Egg> {
    if let Some(egg) = egg::Egg::of(kind) {
        return Ok(egg);
    }
    let known = catalog.kind(kind).with_context(|| format!("there's no {kind}"))?;
    let colors = colors_of(&Pack::get().drawing(kind, Form::Grown, Move::Idle)?);
    Ok(egg::Egg::for_kind(kind, &known.element, colors))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clankemon_core::World;

    use super::*;
    use crate::game;

    fn later(it: &mut Fading) {
        std::thread::sleep(Duration::from_secs_f32(FADES + 0.05));
        assert!(it.draw().is_some() && !it.is_changing());
    }

    #[test]
    fn with_less_motion_it_stands_still_but_you_see_what_it_does() {
        for (kind, form) in [("tugg", Form::Grown), ("clay", Form::Baby), ("clay+tugg", Form::Last)] {
            let mut it = Clankemon::new(kind, form, Look::default()).unwrap();
            it.holds_still = true;
            let mut shape = |does: Move| {
                it.draw(does, 120);
                let picture = it.picture.clone().unwrap();
                if it.is_still_changing() {
                    later(&mut it.pose.as_mut().unwrap().1);
                }
                it.draw(does, 120);
                it.draw(does, 120);
                let after = it.picture.clone().unwrap();
                let shape = (0..120 * 90).map(|i| it.opacity_at(i % 120, i / 120)).collect::<Vec<u8>>();
                (shape, Arc::ptr_eq(&picture, &after))
            };
            let idle = shape(Move::Idle);
            assert!(idle.1, "nothing is drawn again while nothing changes");
            for does in [Move::NeedsYou, Move::Stuck, Move::Sleeping, Move::Celebrating] {
                let new = shape(does).0;
                let differs = new.iter().zip(&idle.0).filter(|(a, b)| a.abs_diff(**b) > 100).count();
                let all = idle.0.iter().filter(|a| **a > 100).count();
                assert!(differs * 50 > all, "{kind} {does:?}: only {differs} of {all}");
            }
        }
    }

    #[test]
    fn with_less_motion_an_egg_fades_away_instead_of_breaking() {
        let mut catalog = Catalog::new(vec![]);
        catalog.kinds = Pack::get().kinds(&catalog.categories).unwrap();
        let mut world = World::new(7);
        world.choose_starter(&catalog, "tugg", game::now());
        world.pretend_to_hatch(&catalog, game::now());
        let mut egg = EggOnDesk::new(&world.eggs()[0], &catalog).unwrap();
        egg.does(Move::NeedsYou);
        egg.since = Instant::now() - Duration::from_millis(180);
        assert!(egg.lift(210.0) > 1.0);
        egg.holds_still = true;
        assert_eq!(egg.lift(210.0), 0.0);
        let plan = Hatching::PLAIN;
        for (seconds, solid) in [(0.0, 1.0), (plan.opens - 0.1, 1.0), (plan.ends + 0.1, 0.0)] {
            egg.hatch(plan, Instant::now() - Duration::from_secs_f32(seconds));
            assert_eq!((egg.solid(), egg.light()), (solid, 0.0), "after {seconds}");
        }
        egg.holds_still = false;
        assert_eq!(egg.solid(), 1.0);
    }
}
