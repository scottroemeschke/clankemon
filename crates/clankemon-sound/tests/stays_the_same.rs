//! A few cries, compared with how they were: the length and every 97th sample of all six sounds.
//! `clankemon-tools sounds reference` writes that down again, after a change that you wanted.

use std::{fs, path::Path};

use clankemon_sound::{Form, Recipe, cry, has_cry, kinds};

const SIX: [(Form, bool); 6] = [
    (Form::Baby, false),
    (Form::Baby, true),
    (Form::Grown, false),
    (Form::Grown, true),
    (Form::Last, false),
    (Form::Last, true),
];

#[test]
fn the_cries_stay_as_they_were() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let everything = Recipe::read(&fs::read_to_string(tests.join("everything.toml")).unwrap()).unwrap();
    let mut compared = 0;
    for file in fs::read_dir(tests.join("reference")).unwrap() {
        let path = file.unwrap().path();
        let kind = path.file_stem().unwrap().to_str().unwrap();
        let data = fs::read(&path).unwrap();
        let mut theirs = data.as_slice();
        for (form, holo) in SIX {
            let ours = match kind {
                "everything" => everything.samples(form, holo).unwrap(),
                _ => cry(kind, form, holo).unwrap_or_else(|| panic!("{kind} has no recipe")),
            };
            let sound = format!("{kind} {form:?}, holo: {holo}");
            assert_eq!(ours.len() as u32, u32::from_le_bytes(take(&mut theirs)), "{sound}");
            for (i, ours) in ours.iter().enumerate().step_by(97) {
                let theirs = i16::from_le_bytes(take(&mut theirs));
                assert!(ours.abs_diff(theirs) <= 1, "{sound}, sample {i}: {ours} instead of {theirs}");
            }
        }
        assert!(theirs.is_empty(), "{kind}");
        compared += 1;
    }
    assert!(compared > 16);
}

#[test]
fn every_recipe_gives_all_six_sounds() {
    for kind in kinds() {
        for (form, holo) in SIX {
            let samples = cry(kind, form, holo).unwrap_or_else(|| panic!("{kind} {form:?} doesn't work"));
            assert!(samples.iter().any(|x| x.abs() > 1000), "{kind} {form:?} is silent");
        }
    }
}

#[test]
fn a_clankemon_without_a_recipe_has_no_cry() {
    assert!(has_cry("tugg"));
    for kind in ["nobody", "tugg+gami", "", "../rules"] {
        assert!(!has_cry(kind) && cry(kind, Form::Baby, false).is_none(), "{kind}");
    }
}

fn take<const N: usize>(data: &mut &[u8]) -> [u8; N] {
    let (first, rest) = data.split_first_chunk().unwrap();
    *data = rest;
    *first
}
