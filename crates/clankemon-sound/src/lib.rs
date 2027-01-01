//! The cries of the clankemon. Each kind has a short recipe in `recipes/`, and from that we compute the samples, so
//! there are no sound files. To listen to them and to check them, there's `clankemon-tools`.
//!
//! How to write a recipe is in `scripts/clankemon/sounds/RECIPES.md`.

#![expect(clippy::approx_constant, reason = "with more digits of pi, every cry would change a little")]

mod loudness;
mod play;
mod points;
mod recipe;
mod synth;
mod voice;

use include_dir::{Dir, include_dir};
use serde::Deserialize;

pub use loudness::loudness;
pub use play::{
    play, play_music, play_orb, set_music_volume, set_orb_volume, set_volume, stop_music, stop_orb,
};
pub use recipe::Recipe;
pub use synth::{LOUDNESS, PEAK};

/// Samples per second. There's one channel.
pub const RATE: u32 = 22050;

static RECIPES: Dir = include_dir!("$CARGO_MANIFEST_DIR/recipes");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Baby,
    Grown,
    Last,
}

/// Whether this kind has a cry. Most don't have one yet.
pub fn has_cry(kind: &str) -> bool {
    text(kind).is_some()
}

/// The samples of a kind's cry, or nothing if it has none. A child (`a+b`) can have its own, like everybody else.
pub fn cry(kind: &str, form: Form, holo: bool) -> Option<Vec<i16>> {
    Recipe::read(text(kind)?).ok()?.samples(form, holo).ok()
}

/// Everyone who has a cry.
pub fn kinds() -> impl Iterator<Item = &'static str> {
    RECIPES.files().filter_map(|file| file.path().file_stem()?.to_str())
}

fn text(kind: &str) -> Option<&'static str> {
    RECIPES.get_file(format!("{kind}.toml"))?.contents_utf8()
}
