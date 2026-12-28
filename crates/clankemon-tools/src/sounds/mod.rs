//! The cries, to listen to and to check. How to write one is in `scripts/clankemon/sounds/RECIPES.md`.

mod check;
mod spectrum;

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, bail, ensure};
use clankemon_sound::{Form, RATE, Recipe};

use crate::{everyone, project};

const FORMS: [(Form, &str); 3] = [(Form::Baby, "baby"), (Form::Grown, "grown"), (Form::Last, "last")];

/// Whether everything is fine.
pub fn run(what: &str, args: &[&str]) -> Result<bool> {
    let known = kinds()?;
    let (mut out, mut wanted) = (project().join("docs/clankemon/sounds"), Vec::new());
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match *arg {
            "--out" => out = args.next().context("--out needs a folder")?.into(),
            id if known.iter().any(|kind| kind == id) || what == "reference" => wanted.push(id.to_string()),
            id => bail!("there's no recipe for {id}"),
        }
    }
    match what {
        "make" => {
            let wanted = if wanted.is_empty() { known } else { wanted };
            fs::create_dir_all(&out)?;
            everyone::each(&wanted, |kind| make(kind, &out)).into_iter().collect::<Result<()>>()?;
            println!("{} of them are in {}", wanted.len(), out.display());
            Ok(true)
        }
        "check" => Ok(check::check(&known, &wanted)),
        "voices" => {
            ensure!(!wanted.is_empty(), "whose voices?");
            for kind in &wanted {
                check::voices(kind)?;
            }
            Ok(true)
        }
        "reference" => reference(wanted).map(|()| true),
        _ => bail!("there's make, check, voices and reference"),
    }
}

fn crate_folder() -> PathBuf {
    project().join("crates/clankemon-sound")
}

/// Everyone who has a recipe. They're read from the folder, so a new one works without building anything.
fn kinds() -> Result<Vec<String>> {
    let mut kinds = Vec::new();
    for file in fs::read_dir(crate_folder().join("recipes"))? {
        let path = file?.path();
        if path.extension().is_some_and(|it| it == "toml") {
            kinds.extend(path.file_stem().and_then(|name| name.to_str()).map(String::from));
        }
    }
    kinds.sort();
    Ok(kinds)
}

fn recipe(kind: &str) -> Result<Recipe> {
    // That one uses what the others don't, for the test.
    let folder = if kind == "everything" { "tests" } else { "recipes" };
    let text = fs::read_to_string(crate_folder().join(folder).join(format!("{kind}.toml")))?;
    Recipe::read(&text).with_context(|| format!("the recipe of {kind}"))
}

/// The three forms, the holo of the grown-up, and the one of the last form.
fn make(kind: &str, out: &Path) -> Result<()> {
    let recipe = recipe(kind)?;
    let holos = [(Form::Grown, "holo"), (Form::Last, "last-holo")];
    let all = FORMS.map(|form| (form, false)).into_iter().chain(holos.map(|form| (form, true)));
    for ((form, name), holo) in all {
        fs::write(out.join(format!("{kind}-{name}.wav")), wav(&recipe.samples(form, holo)?))?;
    }
    Ok(())
}

fn wav(samples: &[i16]) -> Vec<u8> {
    let length = samples.len() as u32 * 2;
    let mut file = Vec::with_capacity(44 + samples.len() * 2);
    file.extend(b"RIFF");
    file.extend((36 + length).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    // Plain samples, in one channel.
    file.extend([1u16, 1].map(u16::to_le_bytes).as_flattened());
    file.extend([RATE, RATE * 2].map(u32::to_le_bytes).as_flattened());
    file.extend([2u16, 16].map(u16::to_le_bytes).as_flattened());
    file.extend(b"data");
    file.extend(length.to_le_bytes());
    file.extend(samples.iter().flat_map(|x| x.to_le_bytes()));
    file
}

/// The length and every 97th sample of all six sounds. More would only make the project bigger.
fn reference(mut wanted: Vec<String>) -> Result<()> {
    let folder = crate_folder().join("tests/reference");
    if wanted.is_empty() {
        for file in fs::read_dir(&folder)? {
            wanted.extend(file?.path().file_stem().and_then(|name| name.to_str()).map(String::from));
        }
    }
    for kind in wanted {
        let (recipe, mut data) = (recipe(&kind)?, Vec::new());
        for (form, _) in FORMS {
            for holo in [false, true] {
                let samples = recipe.samples(form, holo)?;
                data.extend((samples.len() as u32).to_le_bytes());
                data.extend(samples.iter().step_by(97).flat_map(|x| x.to_le_bytes()));
            }
        }
        fs::write(folder.join(format!("{kind}.bin")), data)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wav_file_says_how_long_it_is() {
        let file = wav(&[1, -2, 3]);
        assert_eq!(file.len(), 50);
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(file[4..8], 42u32.to_le_bytes());
        assert_eq!(file[28..32], (RATE * 2).to_le_bytes());
        assert_eq!(file[40..], [6, 0, 0, 0, 1, 0, 254, 255, 3, 0]);
    }

    #[test]
    fn everybody_in_the_program_has_a_file() {
        let mut built: Vec<_> = clankemon_sound::kinds().collect();
        built.sort_unstable();
        assert_eq!(kinds().unwrap(), built);
    }
}
