//! Somebody comes to your desktop: when that begins, and its newest picture. How it looks is in
//! `clankemon_art::summon`.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use clankemon_art::summon::{Summon, Throw};
use gpui::RenderImage;

use crate::{
    actor::{Clankemon, Place},
    music::{self, Music},
    picture::to_image,
    together::{Who, random},
};

/// An orb flies fast, and with the 20 pictures a second of everything else, you'd see it jump.
const PAUSE: Duration = Duration::from_millis(33);

/// Somebody who has to come, as soon as you can see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coming {
    pub who: Who,
    /// You hear how it comes, and it calls when it's out.
    pub calls: bool,
    pub throw: Throw,
}

pub struct Arrival {
    pub coming: Coming,
    summon: Summon,
    /// How many real pixels each logical one has.
    scale: f32,
    /// Its head, in logical pixels.
    head: f32,
    since: Instant,
    sound: Option<Music>,
    pub picture: Option<Arc<RenderImage>>,
}

impl Arrival {
    /// `side` is where the orb comes from: -1 is the left, and 1 the right.
    pub fn new(
        coming: Coming,
        it: &Clankemon,
        (height, scale): (f32, f32),
        side: f32,
        sound: Option<Music>,
    ) -> Self {
        let (standing, colors) = (it.standing(height, scale), it.three_colors());
        let summon = Summon::new(standing, colors, coming.throw, height * scale, side);
        // The speakers need a moment, so the orb starts a bit later.
        let late = if sound.is_some() { music::LATE } else { 0.0 };
        let (head, since) = (it.place(height).head, Instant::now() + Duration::from_secs_f32(late));
        Self { coming, summon, scale, head, since, sound, picture: None }
    }

    /// It's there. Its sound goes on for a moment.
    pub fn finish(self) -> Option<Arc<RenderImage>> {
        if let Some(sound) = self.sound {
            sound.finish();
        }
        self.picture
    }

    /// Which way it comes this time.
    pub fn any_throw() -> Throw {
        Throw::roll(random(100))
    }

    pub fn place(&self) -> Place {
        let ((width, height), (_, above)) = (self.summon.size(), self.summon.feet());
        let [width, height, above] = [width as f32, height as f32, above].map(|x| x / self.scale);
        Place { width, height, above, head: self.head, room: width }
    }

    pub fn draw(&mut self) -> Option<Arc<RenderImage>> {
        let seconds = self.seconds().min(self.summon.seconds());
        self.picture.replace(to_image(&self.summon.draw(seconds)))
    }

    /// Whether it should call now. That's only true once.
    pub fn calls_now(&mut self) -> bool {
        self.seconds() >= self.summon.is_out_at() && std::mem::take(&mut self.coming.calls)
    }

    pub fn is_done(&self) -> bool {
        self.seconds() >= self.summon.seconds()
    }

    /// How long to wait for the next picture, if it's otherwise `usual`.
    pub fn pause(usual: Duration) -> Duration {
        usual.min(PAUSE)
    }

    fn seconds(&self) -> f32 {
        self.since.elapsed().as_secs_f32()
    }
}
