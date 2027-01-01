//! When the clankemon call, and how loud they and the music are. The cries themselves come from `clankemon-sound`.
//! In the window, a cry is called a chirp.
//!
//! Most kinds don't have a cry yet. For them, nothing plays, and no window mentions it.

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use clankemon_art::Form;
use clankemon_core::Creature;
use clankemon_sound::{self as cries, RATE};
use gpui::{App, Global};

use crate::{
    kept::{self, Kept},
    names, quiet,
};

pub use cries::has_cry;

/// This long after the start, nobody calls by itself. It may have started with Windows, and then you're not even
/// sitting there yet.
const QUIET_START: Duration = Duration::from_secs(10);

/// Music is quieter by 2 dB than its files, so that it's as loud as a chirp when both sliders are at the same place.
/// We compared the loudest second of all tunes with the one of ten cries, each with the weights of `loudness.rs`.
const MUSIC: f32 = 0.8;
/// While you move the slider, a chirp comes again after this pause.
const PAUSE: Duration = Duration::from_millis(500);

/// Keeps them from disturbing you.
struct Calm {
    /// Until then, nobody calls by itself.
    starts: Instant,
    /// When the last cry is over.
    ends: Cell<Instant>,
    is_silent: bool,
}

impl Global for Calm {}

impl Calm {
    fn new(now: Instant, is_silent: bool) -> Self {
        Self { starts: now + QUIET_START, ends: Cell::new(now), is_silent }
    }

    /// Whether somebody may call by itself: never over another cry, also not over one that you clicked on.
    fn lets_call(&self, now: Instant) -> bool {
        !self.is_silent && now >= self.starts && now >= self.ends.get()
    }
}

/// With `is_silent`, nobody calls by itself.
pub fn set_up(is_silent: bool, cx: &mut App) {
    cx.set_global(Calm::new(Instant::now(), is_silent));
    // Also while something plays.
    kept::on_any_change(cx, |cx| {
        cries::set_volume(chirp_volume(kept::get(cx), true));
        cries::set_orb_volume(chirp_volume(kept::get(cx), false));
        cries::set_music_volume(chosen_music_volume(cx));
    });
}

/// How loud a chirp is. One that you clicked on also plays when they don't call by themselves.
fn chirp_volume(kept: &Kept, you_clicked: bool) -> f32 {
    if kept.sounds && (kept.chirps || you_clicked) { kept.chirp_volume } else { 0.0 }
}

fn volume_of_music(kept: &Kept) -> f32 {
    if kept.sounds && kept.music { kept.music_volume * MUSIC } else { 0.0 }
}

/// What a button says that plays one. It never turns all sounds on without saying so.
pub fn hear_it(cx: &App) -> &'static str {
    if kept::get(cx).sounds { "Play sound" } else { "Turn on sounds and play" }
}

/// You clicked on a button with [`hear_it`], so it always plays. It replaces the cry before it.
pub fn play(kind: &str, form: Form, is_holo: bool, cx: &mut App) {
    kept::change(cx, |kept| kept.sounds = true);
    start(kind, form, is_holo, chirp_volume(kept::get(cx), true), cx);
}

/// You move the slider, or have let go of it. You hear the new volume in the chirp that still plays, or in another
/// one.
pub fn play_for_slider(kind: &str, form: Form, is_holo: bool, is_moving: bool, cx: &App) {
    let pause = if is_moving { PAUSE } else { Duration::ZERO };
    if Instant::now() >= cx.global::<Calm>().ends.get() + pause {
        start(kind, form, is_holo, chirp_volume(kept::get(cx), true), cx);
    }
}

/// It calls by itself, because something happened to it. You hear the form that you see.
pub fn call(it: &Creature, cx: &App) {
    _ = play_with(&it.species.to_string(), names::form(it.look()), it.is_holo(), 1.0, cx);
}

/// Somebody calls by itself. `factor` makes it quieter than the volume that you chose, or louder. Says how long the
/// cry lasts, so that somebody else can answer afterwards. `None` means that there's nothing to hear: it has no cry,
/// chirps or all sounds are off, it's quiet for a while, the program has only just started, or another cry still
/// plays.
pub fn play_with(kind: &str, form: Form, is_holo: bool, factor: f32, cx: &App) -> Option<Duration> {
    let volume = chirp_volume(kept::get(cx), false) * factor;
    if volume <= 0.0 || quiet::is_on(cx) || !cx.global::<Calm>().lets_call(Instant::now()) {
        return None;
    }
    start(kind, form, is_holo, volume, cx)
}

/// How loud it is when somebody comes to your desktop. It belongs to the chirps, and it's 0 whenever they're silent.
pub fn summon_volume(cx: &App) -> f32 {
    let calm = cx.global::<Calm>();
    let is_calm = quiet::is_on(cx) || calm.is_silent || Instant::now() < calm.starts;
    if is_calm { 0.0 } else { chirp_volume(kept::get(cx), false) }
}

/// How loud music is that plays by itself, from 0 to 1. 0 if it's off, if everything is off, or while it's quiet.
pub fn music_volume(cx: &App) -> f32 {
    if quiet::is_on(cx) { 0.0 } else { chosen_music_volume(cx) }
}

/// The same for what you click on, which also plays while it's quiet.
pub fn chosen_music_volume(cx: &App) -> f32 {
    volume_of_music(kept::get(cx))
}

/// How long nobody calls by itself yet, because the program has only just started.
pub fn quiet_start_left(cx: &App) -> Duration {
    cx.global::<Calm>().starts.saturating_duration_since(Instant::now())
}

/// Who calls when you want to hear how loud it is: yours, or Lugger if yours has no cry.
pub fn example(yours: Option<&Creature>) -> (String, Form, bool) {
    yours
        .map(|it| (it.species.to_string(), names::form(it.look()), it.is_holo()))
        .filter(|(kind, ..)| has_cry(kind))
        .unwrap_or(("tugg".into(), Form::Grown, false))
}

fn start(kind: &str, form: Form, is_holo: bool, volume: f32, cx: &App) -> Option<Duration> {
    let samples = samples(kind, form, is_holo)?;
    cries::play(&samples, volume);
    let lasts = seconds(&samples);
    cx.global::<Calm>().ends.set(Instant::now() + lasts);
    Some(lasts)
}

fn samples(kind: &str, form: Form, is_holo: bool) -> Option<Vec<i16>> {
    let form = match form {
        Form::Baby => cries::Form::Baby,
        Form::Grown => cries::Form::Grown,
        Form::Last => cries::Form::Last,
    };
    cries::cry(kind, form, is_holo)
}

fn seconds(samples: &[i16]) -> Duration {
    Duration::from_secs_f64(samples.len() as f64 / f64::from(RATE))
}

#[cfg(test)]
mod tests {
    use clankemon_art::Pack;

    use super::*;

    /// Music, a chirp by itself, and one that you clicked on.
    fn volumes(change: impl FnOnce(&mut Kept)) -> [f32; 3] {
        let mut kept = Kept { music_volume: 0.5, chirp_volume: 0.3, ..Kept::default() };
        change(&mut kept);
        [volume_of_music(&kept), chirp_volume(&kept, false), chirp_volume(&kept, true)]
    }

    #[test]
    fn each_switch_and_each_volume_is_for_its_own_sounds() {
        assert_eq!(volumes(|_| {}), [0.4, 0.3, 0.3]);
        assert_eq!(volumes(|kept| kept.music = false), [0.0, 0.3, 0.3]);
        assert_eq!(volumes(|kept| kept.chirps = false), [0.4, 0.0, 0.3], "you still hear what you click on");
        assert_eq!(volumes(|kept| kept.sounds = false), [0.0; 3]);
        assert_eq!(volumes(|kept| kept.music_volume = 1.0), [0.8, 0.3, 0.3]);
        assert_eq!(volumes(|kept| kept.chirp_volume = 0.05), [0.4, 0.05, 0.05]);
    }

    #[test]
    fn nobody_calls_right_after_the_start_or_over_another_one() {
        let now = Instant::now();
        let calm = Calm::new(now, false);
        assert!(!calm.lets_call(now) && !calm.lets_call(now + QUIET_START / 2));
        let later = now + QUIET_START;
        assert!(calm.lets_call(later));
        calm.ends.set(later + Duration::from_secs(1));
        assert!(!calm.lets_call(later + Duration::from_millis(999)));
        assert!(calm.lets_call(later + Duration::from_secs(1)), "its answer can start right afterwards");
        assert!(!Calm::new(now, true).lets_call(later), "only for a picture");
    }

    #[test]
    fn each_form_and_a_holo_have_their_own_cry() {
        let [baby, grown, last] =
            [Form::Baby, Form::Grown, Form::Last].map(|form| samples("tugg", form, false).unwrap());
        assert!(seconds(&baby) < seconds(&grown) && seconds(&grown) < seconds(&last));
        assert!((0.5..1.5).contains(&seconds(&grown).as_secs_f32()), "{:?}", seconds(&grown));
        assert_ne!(grown, samples("tugg", Form::Grown, true).unwrap());
        assert!(!has_cry("nobody") && samples("nobody", Form::Baby, false).is_none());
    }

    #[test]
    fn every_cry_belongs_to_somebody_and_the_starters_have_one() {
        let mut catalog = clankemon_core::Catalog::new(vec![]);
        catalog.kinds = Pack::get().kinds(&catalog.categories).unwrap();
        for kind in cries::kinds() {
            assert!(catalog.kind(kind).is_some() || Pack::get().names(kind).is_some(), "who is {kind}?");
        }
        assert!(catalog.starters().all(|kind| has_cry(&kind.id)));
        assert!(has_cry(&example(None).0));
    }
}
