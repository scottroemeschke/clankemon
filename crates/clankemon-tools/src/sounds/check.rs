//! Checks cries by measuring them, because the agents who write the recipes can't hear.
//!
//! What it can't tell: if a cry suits its clankemon, and what gets on your nerves.

use std::collections::BTreeSet;

use anyhow::Result;
use clankemon_sound::{LOUDNESS, PEAK, RATE, Recipe, loudness};

use super::{
    FORMS, recipe,
    spectrum::{HOP, Powers, band, spectrum},
};
use crate::everyone;

/// Seconds, for the grown-up.
const LENGTH: [f64; 2] = [0.7, 0.85];
/// Without those that only one form has.
const VOICES: [usize; 2] = [4, 6];
/// dB below all the others. It happens when one short peak doesn't let the rest get louder.
const QUIET: f64 = 0.5;
/// The most that 2 to 5 kHz may have of the whole sound, because there the ear is most sensitive.
const PIERCING: f64 = 0.4;
/// Seconds that this range may lead without a break.
const PIERCING_FOR: f64 = 0.08;
/// A voice is heard if in one range of pitch, for a moment, it's at most this many dB below all the others together,
/// and that moment is at most `FAINT` dB below the loudest one of the cry.
const HIDDEN: f64 = 6.0;
const FAINT: f64 = 32.0;
/// How different two grown-ups have to be: see `distance`. Of the 120 pairs of the first 16, the closest is Lugger and
/// Nimbulldozer with 5.5, and they are a bit too close. The next one is 7.1, and half of all pairs are above 13.
const CLOSE: f64 = 6.0;
/// Close on purpose.
const FINE: [[&str; 2]; 1] = [["nimbull", "tugg"]];
/// Chosen as it is, though two of its voices are hidden.
const CHOSEN: [&str; 1] = ["clay"];

/// What a cry is like: 12 ranges of pitch in 8 parts of its time, in dB below the loudest one.
type Shape = Vec<f64>;

/// Whether all that are `wanted` are fine, next to everyone in `known`. Without anybody, it's about everyone.
pub fn check(known: &[String], wanted: &[String]) -> bool {
    // A recipe that somebody is just writing doesn't stop the check of the others.
    let found = everyone::each(known, |kind| measure(kind));
    let mut is_fine = true;
    for (kind, measured) in known.iter().zip(&found) {
        if !wanted.is_empty() && !wanted.contains(kind) {
            continue;
        }
        let (mut wrong, mine) = match measured {
            Ok((wrong, shape)) => (wrong.clone(), shape),
            Err(error) => {
                println!("{kind}: NOT YET\n  - the recipe doesn't work: {error:#}");
                is_fine = false;
                continue;
            }
        };
        let others = known.iter().zip(&found).filter(|(other, _)| *other != kind);
        let mut near: Vec<_> =
            others.filter_map(|(other, it)| Some((distance(mine, &it.as_ref().ok()?.1), other))).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (far, other) in near.iter().take_while(|(far, _)| *far < CLOSE) {
            if !FINE.contains(&[kind.min(other).as_str(), kind.max(other).as_str()]) {
                wrong.push(format!("too close to {other}: {far:.1}, and it should be {CLOSE} or more"));
            }
        }
        let closest: Vec<_> = near.iter().take(3).map(|(far, other)| format!("{other} {far:.1}")).collect();
        let verdict = if wrong.is_empty() { "fine" } else { "NOT YET" };
        println!("{kind}: {verdict}. Closest: {}", closest.join(", "));
        for line in &wrong {
            println!("  - {line}");
        }
        is_fine &= wrong.is_empty();
    }
    is_fine
}

/// Prints how loud each voice is, next to the call, and how far it stands out from the others.
pub fn voices(kind: &str) -> Result<()> {
    for (number, voice) in heard(&recipe(kind)?)?.iter().enumerate() {
        let far = voice.stands.map_or("too faint".into(), |far| format!("stands out by {far:+.0} dB"));
        println!(
            "{kind} voice {}, {}: {:+.0} dB next to the call, {far}",
            number + 1,
            voice.wave,
            voice.level
        );
    }
    Ok(())
}

/// What's wrong with one recipe, without looking at the others, and the shape of its grown-up.
fn measure(kind: &str) -> Result<(Vec<String>, Shape)> {
    let recipe = recipe(kind)?;
    let (mut wrong, mut shape) = (Vec::new(), Shape::new());
    let [shortest, longest] = LENGTH;
    if !(shortest..=longest).contains(&recipe.length()) {
        wrong.push(format!("it's {} s long, and should be {shortest} to {longest}", recipe.length()));
    }
    let [fewest, most] = VOICES;
    if !(fewest..=most).contains(&recipe.voices()) {
        wrong.push(format!("it has {} voices, and should have {fewest} to {most}", recipe.voices()));
    }
    for (a, b) in muddy(&recipe.lines()?) {
        wrong.push(format!("{a} and {b} Hz together are muddy: that low, notes need a fifth between them"));
    }
    for (number, voice) in heard(&recipe)?.iter().enumerate() {
        if voice.stands.is_none_or(|far| far < -HIDDEN) && !CHOSEN.contains(&kind) {
            let (number, wave) = (number + 1, &voice.wave);
            wrong
                .push(format!("nobody hears voice {number} ({wave}): more gain, or another pitch or moment"));
        }
    }
    for (form, name) in FORMS {
        for holo in [false, true] {
            let name = if holo { format!("{name} holo") } else { name.to_string() };
            let samples: Vec<_> =
                recipe.samples(form, holo)?.into_iter().map(|x| f64::from(x) / 32767.0).collect();
            let quiet = LOUDNESS - loudness(&samples);
            if quiet > QUIET {
                wrong.push(format!(
                    "{name}: {quiet:.1} dB too quiet, because one short peak is much louder than the rest"
                ));
            }
            if samples.iter().any(|x| x.abs() > PEAK + 1e-4) {
                wrong.push(format!("{name}: it clips"));
            }
            let looks = spectrum(&samples);
            let (share, seconds) = piercing(&looks);
            if share > PIERCING || seconds > PIERCING_FOR {
                let share = share * 100.0;
                wrong.push(format!(
                    "{name}: piercing. 2 to 5 kHz have {share:.0}% of it, and lead for {seconds:.2} s"
                ));
            }
            if name == "grown" {
                shape = shape_of(&looks);
            }
        }
    }
    Ok((wrong, shape))
}

/// Twelve ranges from 60 Hz to 10 kHz, each as wide for the ear as the others.
fn ranges() -> impl Iterator<Item = std::ops::Range<usize>> {
    let edge = |i: i32| 60.0 * (10000.0 / 60.0f64).powf(f64::from(i) / 12.0);
    (0..12).map(move |i| band(edge(i), edge(i + 1)))
}

fn power(looks: &[Powers], range: std::ops::Range<usize>) -> f64 {
    looks.iter().map(|look| look[range.clone()].iter().sum::<f64>()).sum()
}

fn shape_of(looks: &[Powers]) -> Shape {
    let (size, more) = (looks.len() / 8, looks.len() % 8);
    let part = |i: usize| i * size + i.min(more)..(i + 1) * size + (i + 1).min(more);
    let cells: Vec<_> =
        ranges().flat_map(|range| (0..8).map(move |i| power(&looks[part(i)], range.clone()))).collect();
    let top = cells.iter().copied().fold(0.0, f64::max);
    cells.iter().map(|cell| (10.0 * (cell / top + 1e-9).log10()).max(-40.0)).collect()
}

/// How different two shapes are, in dB.
fn distance(a: &[f64], b: &[f64]) -> f64 {
    (a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / a.len() as f64).sqrt()
}

/// How much of the sound is from 2 to 5 kHz, and for how many seconds that range leads.
fn piercing(looks: &[Powers]) -> (f64, f64) {
    let whole: Vec<f64> = looks.iter().map(|look| look.iter().sum()).collect();
    let ear: Vec<f64> = looks.iter().map(|look| look[band(2000.0, 5000.0)].iter().sum()).collect();
    let top = whole.iter().copied().fold(0.0, f64::max);
    let (mut longest, mut now) = (0, 0);
    for (ear, whole) in ear.iter().zip(&whole) {
        now = if *whole > top * 0.05 && *ear > whole / 2.0 { now + 1 } else { 0 };
        longest = longest.max(now);
    }
    let share = ear.iter().sum::<f64>() / whole.iter().sum::<f64>();
    (share, (longest * HOP) as f64 / f64::from(RATE))
}

struct Heard {
    wave: String,
    /// Its loudest moment, in dB next to the one of the call.
    level: f64,
    /// How far it stands out from the others where it does so best, in dB. Nothing if it's always too faint.
    stands: Option<f64>,
}

fn heard(recipe: &Recipe) -> Result<Vec<Heard>> {
    let (waves, layers): (Vec<_>, Vec<_>) = recipe.layers()?.into_iter().unzip();
    // Eight looks at a time are about 45 ms.
    let cells = |layer: &Vec<f64>| -> Vec<f64> {
        spectrum(layer).chunks(8).flat_map(|looks| ranges().map(|range| power(looks, range) + 1e-9)).collect()
    };
    let layers: Vec<_> = layers.iter().map(cells).collect();
    let whole: Vec<f64> = (0..layers[0].len()).map(|i| layers.iter().map(|cells| cells[i]).sum()).collect();
    let top = |cells: &[f64]| cells.iter().copied().fold(0.0, f64::max);
    let (loudest, call) = (top(&whole), top(&layers[0]));
    let said = waves.into_iter().zip(&layers).map(|(wave, cells)| {
        let loud = cells.iter().zip(&whole).filter(|(cell, _)| **cell > loudest * 10f64.powf(-FAINT / 10.0));
        let stands = loud.map(|(cell, whole)| 10.0 * (cell / (whole - cell + loudest * 1e-6)).log10());
        Heard { wave, level: 10.0 * (top(cells) / call).log10(), stands: stands.reduce(f64::max) }
    });
    Ok(said.collect())
}

/// Two written notes that sound together, closer than a fifth, with one of them below 200 Hz.
fn muddy(lines: &[Vec<(f64, f64)>]) -> BTreeSet<(u32, u32)> {
    let mut found = BTreeSet::new();
    for (moment, _) in lines.iter().flatten() {
        let sounds =
            |line: &Vec<(f64, f64)>| line.iter().rfind(|(when, _)| when <= moment).map(|(_, hz)| *hz);
        // 0 is a rest.
        let mut now: Vec<_> = lines.iter().filter_map(sounds).filter(|hz| *hz > 0.0).collect();
        now.sort_by(f64::total_cmp);
        for (i, a) in now.iter().enumerate() {
            let close = now[i + 1..].iter().filter(|b| *a < 196.0 && 1.01 < **b / a && **b / a < 1.49);
            found.extend(close.map(|b| (a.round() as u32, b.round() as u32)));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_notes_need_room() {
        let line = |notes: &[(f64, f64)]| notes.to_vec();
        assert_eq!(muddy(&[line(&[(0.0, 100.0)]), line(&[(0.0, 0.0), (0.5, 120.0)])]), [(100, 120)].into());
        assert!(muddy(&[line(&[(0.0, 100.0)]), line(&[(0.0, 150.0)])]).is_empty(), "a fifth is fine");
        assert!(muddy(&[line(&[(0.0, 300.0)]), line(&[(0.0, 330.0)])]).is_empty(), "up there, it's fine too");
    }

    #[test]
    fn a_cry_is_like_itself_and_unlike_others() {
        let shape = |kind| measure(kind).unwrap().1;
        let (tugg, gami) = (shape("tugg"), shape("gami"));
        assert!(distance(&tugg, &tugg) < 1e-9);
        assert!(distance(&tugg, &gami) > CLOSE);
    }

    #[test]
    fn it_says_what_is_wrong() {
        let quiet = "length = 0.8\n[[voice]]\ngain = 1\n[[voice]]\ngain = 0.0001\npitch = 440";
        let heard = heard(&Recipe::read(quiet).unwrap()).unwrap();
        assert!(heard[0].stands.is_some_and(|far| far > 0.0));
        assert!(heard[1].stands.is_none());
        let tone: Vec<_> = (0..RATE / 2)
            .map(|i| (f64::from(i) * 3000.0 * std::f64::consts::TAU / f64::from(RATE)).sin())
            .collect();
        let (share, seconds) = piercing(&spectrum(&tone));
        assert!(share > 0.9 && seconds > 0.4);
    }
}
