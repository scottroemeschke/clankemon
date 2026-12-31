//! These measure the real files. So when somebody swaps one and forgets its line in the table, a test says so.

use std::f64::consts::PI;

use clankemon_art::{
    Growing,
    egg::{Egg, Motion},
    grow::Standing,
};
use clankemon_svg::Drawing;

use super::*;

/// How close a moment in a table has to be to what we measure, in seconds.
const CLOSE: f32 = 0.035;

fn mono(sound: &Sound) -> Vec<f32> {
    let channels = usize::from(sound.channels);
    sound.samples.chunks(channels).map(|m| m.iter().map(|x| f32::from(*x)).sum::<f32>() / 32768.0).collect()
}

/// Only what's high: about 6 dB more for each octave.
fn highs(mono: &[f32]) -> Vec<f32> {
    mono.windows(2).map(|two| two[1] - two[0]).collect()
}

/// How loud it is between two moments, in dB.
fn level(mono: &[f32], rate: u32, from: f32, to: f32) -> f32 {
    let at = |seconds: f32| ((seconds.max(0.0) * rate as f32) as usize).min(mono.len());
    let part = &mono[at(from)..at(to)];
    let power = part.iter().map(|x| x * x).sum::<f32>() / part.len().max(1) as f32;
    10.0 * power.max(1e-10).log10()
}

/// Where it gets louder the fastest near a moment, and by how many dB. With `falls`, where it gets quieter.
fn attack(mono: &[f32], rate: u32, near: f32, falls: bool) -> (f32, f32) {
    let steps = (-50..=50).map(|i| near + i as f32 * 0.002);
    let rises = steps.map(|t| {
        let change = level(mono, rate, t, t + 0.02) - level(mono, rate, t - 0.03, t - 0.005);
        (t, if falls { -change } else { change })
    });
    rises.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
}

fn is_attack(mono: &[f32], rate: u32, at: f32, what: &str) {
    let (found, rise) = attack(mono, rate, at, false);
    assert!((found - at).abs() <= CLOSE, "{what}: the table says {at}, but it's at {found:.3}");
    assert!(rise > 3.0, "{what}: nothing happens at {at}, it only gets {rise:.1} dB louder");
}

/// How loud it is for the ear, in LUFS, as loudness meters measure it (ITU-R BS.1770).
fn lufs(sound: &Sound) -> f64 {
    let (rate, channels) = (f64::from(sound.rate), usize::from(sound.channels));
    let biquad = |samples: &[f64], b: [f64; 3], a: [f64; 2]| -> Vec<f64> {
        let [mut x1, mut x2, mut y1, mut y2] = [0.0; 4];
        let filtered = samples.iter().map(|&x| {
            let y = b[0] * x + b[1] * x1 + b[2] * x2 - a[0] * y1 - a[1] * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            y
        });
        filtered.collect()
    };
    let weigh = |samples: &[f64]| {
        let (k, q, lift) = ((PI * 1681.97 / rate).tan(), 0.7071752, 10f64.powf(3.99984 / 20.0));
        let (vb, a0) = (lift.powf(0.4996667741545416), 1.0 + k / q + k * k);
        let b =
            [(lift + vb * k / q + k * k) / a0, 2.0 * (k * k - lift) / a0, (lift - vb * k / q + k * k) / a0];
        let shelf = biquad(samples, b, [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]);
        let (k, q) = ((PI * 38.1355 / rate).tan(), 0.5003270);
        let a0 = 1.0 + k / q + k * k;
        biquad(&shelf, [1.0, -2.0, 1.0], [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0])
    };
    let weighted: Vec<Vec<f64>> = (0..channels)
        .map(|c| {
            let one: Vec<f64> =
                sound.samples.iter().skip(c).step_by(channels).map(|x| f64::from(*x) / 32768.0).collect();
            weigh(&one)
        })
        .collect();
    // Blocks of 400 ms, each 100 ms after the one before. The quiet ones don't count.
    let (block, step) = ((rate * 0.4) as usize, (rate * 0.1) as usize);
    let powers: Vec<f64> = (0..weighted[0].len().saturating_sub(block))
        .step_by(step)
        .map(|at| {
            weighted.iter().map(|c| c[at..at + block].iter().map(|x| x * x).sum::<f64>()).sum::<f64>()
                / block as f64
        })
        .collect();
    let loudness = |power: f64| -0.691 + 10.0 * power.max(1e-12).log10();
    let mean = |powers: &[f64]| powers.iter().sum::<f64>() / powers.len().max(1) as f64;
    let heard: Vec<f64> = powers.into_iter().filter(|p| loudness(*p) > -70.0).collect();
    let gate = loudness(mean(&heard)) - 10.0;
    let heard: Vec<f64> = heard.into_iter().filter(|p| loudness(*p) > gate).collect();
    loudness(mean(&heard))
}

fn all() -> impl Iterator<Item = &'static Tune> {
    DARK.iter().map(|dark| &dark.tune).chain([&HATCH.tune, &GROW.tune])
}

#[test]
fn every_cut_has_its_length_and_soft_ends() {
    for tune in all() {
        let cut = tune.cut().unwrap();
        let (mono, seconds) =
            (mono(&cut), cut.samples.len() as f32 / f32::from(cut.channels) / cut.rate as f32);
        assert!((seconds - tune.lasts).abs() < 0.01, "{} lasts {seconds}", tune.name);
        let body = level(&mono, cut.rate, 0.5, seconds - 2.0);
        assert!(
            level(&mono, cut.rate, seconds - 0.05, seconds) < body - 30.0,
            "{} ends with a click",
            tune.name
        );
        let start = mono[..cut.rate as usize / 500].iter().fold(0f32, |most, x| most.max(x.abs()));
        assert!(tune.fades.0 == 0.0 || start < 0.02, "{} starts with a click: {start}", tune.name);
        let loudest = cut.samples.iter().map(|x| x.unsigned_abs()).max().unwrap();
        assert!(loudest < 30_000, "{} is too loud for a file: {loudest}", tune.name);
    }
    assert!(DARK.iter().all(|dark| dark.tune.lasts == Dark::LASTS));
    assert!(read(b"this isn't music").is_err());
}

#[test]
fn a_summon_sounds_as_long_as_you_see_it_and_hits_the_ground_with_the_orb() {
    for throw in Throw::ALL {
        let (tune, cut) = (summon(throw), summon(throw).cut().unwrap());
        let (mono, rate) = (mono(&cut), cut.rate);
        let seconds = mono.len() as f32 / rate as f32;
        assert!((seconds - tune.lasts).abs() < 0.01, "{} lasts {seconds}", tune.name);
        assert!(tune.lasts > throw.seconds() + 0.5, "{} is over too early", tune.name);
        assert!(level(&mono, rate, seconds - 0.05, seconds) < -50.0, "{} ends with a click", tune.name);
        let loudest = cut.samples.iter().map(|x| x.unsigned_abs()).max().unwrap();
        assert!((6_000..30_000).contains(&loudest), "{}: {loudest}", tune.name);
        // The heavy one is on the ground from the beginning.
        if throw != Throw::Heavy {
            is_attack(&mono, rate, throw.hits(), tune.name);
        }
    }
}

#[test]
fn they_are_equally_loud_for_the_ear() {
    let loud: Vec<(&str, f64)> = DARK.iter().map(|d| (d.tune.name, lufs(&d.tune.cut().unwrap()))).collect();
    for (name, lufs) in &loud {
        assert!((lufs + 17.0).abs() < 0.4, "{name} has {lufs:.2} LUFS: {loud:?}");
    }
    // The two jingles are a bit louder: they're the big moments.
    for tune in [&HATCH.tune, &GROW.tune] {
        let lufs = lufs(&tune.cut().unwrap());
        assert!((lufs + 16.0).abs() < 0.4, "{} has {lufs:.2} LUFS", tune.name);
    }
}

#[test]
fn the_egg_comes_when_the_bass_comes_back() {
    for dark in &DARK {
        let (name, cut) = (dark.tune.name, dark.tune.cut().unwrap());
        let mono = mono(&cut);
        let (found, rise) = attack(&mono, cut.rate, dark.egg, false);
        assert!(
            (found - dark.egg).abs() <= CLOSE,
            "{name}: the egg is at {}, the note at {found:.3}",
            dark.egg
        );
        assert!(rise > 12.0, "{name}: only {rise:.1} dB louder");
        // Afterwards, the scene still needs five seconds.
        assert!(dark.egg + 4.9 <= dark.tune.lasts);
    }
}

#[test]
fn the_shell_breaks_on_the_big_note() {
    let cut = HATCH.tune.cut().unwrap();
    let (mono, rate) = (mono(&cut), cut.rate);
    for (i, knock) in HATCH.knocks.iter().enumerate() {
        is_attack(&mono, rate, *knock, &format!("knock {i}"));
    }
    for (at, what) in [
        (HATCH.rocks, "it rocks"),
        (HATCH.builds, "it builds"),
        (HATCH.hit, "the hit"),
        (HATCH.lands, "the pieces land"),
        (HATCH.baby, "the baby"),
        (HATCH.cheers, "it cheers"),
    ] {
        is_attack(&mono, rate, at, what);
    }
    // Before the hit, one chord is held for a second, and nothing else is that calm. That's why it's the hit.
    let calm = |from: f32, to: f32| {
        let steps = ((to - from) / 0.05) as usize;
        let levels =
            (0..steps).map(|i| level(&mono, rate, from + i as f32 * 0.05, from + i as f32 * 0.05 + 0.05));
        let (low, high) = levels.fold((0f32, -99f32), |(low, high), l| (low.min(l), high.max(l)));
        high - low
    };
    let (build, band, theme) = (
        calm(HATCH.builds + 0.1, HATCH.hit - 0.05),
        calm(HATCH.rocks, HATCH.builds),
        calm(HATCH.hit + 0.1, HATCH.hit + 1.0),
    );
    assert!(build < 8.0 && band > build + 3.0 && theme > build + 3.0, "{build:.1} {band:.1} {theme:.1}");
    assert!(attack(&mono, rate, HATCH.hit, false).1 > 8.0);
    // The band makes room for the chirp by itself.
    let (theme, gap) = (
        level(&mono, rate, HATCH.hit, HATCH.chirp - 0.5),
        level(&mono, rate, HATCH.chirp, HATCH.cheers - 0.05),
    );
    assert!(gap < theme - 8.0, "the gap has {gap:.1} dB, the theme {theme:.1}");
    assert!(HATCH.cheers - HATCH.chirp > 0.8);

    let plan = HATCH.plan();
    assert_eq!((plan.opens, plan.ends), (HATCH.hit, HATCH.baby));
    assert_eq!(Motion::Hatch(plan).opens_at(), Some(HATCH.hit));
    // What you see: a whole egg right before the hit, and its pieces apart right after it.
    let egg = Egg::of("tugg").unwrap();
    let mut player = Drawing::parse(&egg.moving(1.0, Motion::Hatch(plan))).unwrap().player(120);
    let mut top = |seconds: f32| {
        let picture = player.draw(seconds);
        picture.pixels().iter().position(|p| p.alpha() > 128).unwrap_or(0) as u32 / picture.width()
    };
    let (rest, before) = (top(0.0), top(HATCH.hit - 0.03));
    assert!(rest.abs_diff(before) <= 8, "it trembles, but it's whole: {rest} and {before}");
    let after = top(HATCH.lands + 0.1);
    assert!(after > rest + 20, "the upper half is gone: from {rest} to {after}");
}

#[test]
fn the_new_form_lands_on_the_big_note() {
    let cut = GROW.tune.cut().unwrap();
    let (mono, rate) = (mono(&cut), cut.rate);
    let highs = highs(&mono);
    // The big note is where everything high stops at once, and something deep begins.
    let (found, fall) = attack(&highs, rate, GROW.lands, true);
    assert!(
        (found - GROW.lands).abs() <= CLOSE + 0.02,
        "it lands at {}, the highs stop at {found:.3}",
        GROW.lands
    );
    assert!(fall > 12.0, "the highs only fall by {fall:.1} dB");
    let before = level(&highs, rate, GROW.lands - 0.5, GROW.lands - 0.1);
    let after = level(&highs, rate, GROW.lands + 0.1, GROW.lands + 0.5);
    assert!(after < before - 20.0, "from {before:.1} to {after:.1} dB");
    let boom = level(&mono, rate, GROW.lands + 0.02, GROW.lands + 0.3);
    assert!(
        boom > level(&mono, rate, GROW.lands - 0.4, GROW.lands - 0.05) + 2.0,
        "and all of it gets louder"
    );
    // Each new chord comes in brighter than the one before went out.
    for (at, what) in [
        (GROW.white, "it's white"),
        (GROW.shrinks, "it shrinks"),
        (GROW.point, "the point"),
        (GROW.line.0, "the line"),
        (GROW.line.1, "the line is long"),
        (GROW.pillar, "the pillar"),
    ] {
        let (found, rise) = attack(&highs, rate, at, false);
        assert!((found - at).abs() <= CLOSE, "{what}: the table says {at}, but it's at {found:.3}");
        assert!(rise > 4.0, "{what}: the highs only rise by {rise:.1} dB");
    }
    assert!(
        GROW.chirp > GROW.lands + 0.5 && GROW.tune.under_chirp.is_some_and(|(from, _)| from <= GROW.chirp)
    );

    // What you see: it's on the ground at the big note, and not before.
    let block = |width: u32, height: u32, color: [u8; 3]| {
        let mut picture = clankemon_svg::Pixmap::new(width, height).unwrap();
        picture.fill(clankemon_svg::skia::Color::from_rgba8(color[0], color[1], color[2], 255));
        Standing { picture, feet: (width as f32 / 2.0, height as f32), head: height as f32 }
    };
    let colors = [[200, 40, 40], [40, 200, 40], [40, 40, 200]];
    // The new one is wider than the pillar, so next to the pillar there's only the dark until it has landed.
    let (old, new) = (block(60, 80, [200, 0, 0]), block(200, 150, [0, 0, 200]));
    let growing = Growing::new(old, new, colors, "Ice", false, GROW.plan());
    let white = |seconds: f32| {
        let (x, y) = growing.feet();
        growing.draw(seconds).pixel(x as u32 + 85, y as u32 - 20).unwrap().red()
    };
    let (before, after) = (white(GROW.lands - 0.25), white(GROW.lands + 0.02));
    assert!(before < 60 && after > 240, "{before} and {after}");
    assert!(growing.turns_of_light() <= 2, "it flashes");
    assert!(growing.seconds() >= GROW.tune.lasts, "the music is over before the scene is");
}

#[test]
fn no_tune_plays_twice_in_a_row() {
    for egg in 0..3000 {
        assert_ne!(dark(egg).tune.name, dark(egg + 1).tune.name, "egg {egg}");
    }
    for round in 0..200 {
        let mut names: Vec<_> = (0..5).map(|i| dark(round * 5 + i).tune.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 5, "each one comes once before any comes again");
    }
    let firsts: std::collections::HashSet<_> = (0..40).map(|round| dark(round * 5).tune.name).collect();
    assert_eq!(firsts.len(), 5, "and not always in the same order");
}

#[test]
fn music_only_starts_when_its_ready() {
    assert!(Music::play(&HATCH.tune, 0.0).is_none());
    let start = std::time::Instant::now();
    while !prepare(&GROW.tune) {
        assert!(start.elapsed().as_secs() < 20, "it never gets ready");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(prepare(&GROW.tune));
}

/// Writes each cut as a sound file, and pictures of both scenes at many moments, for looking at them side by side.
/// `OUT=/some/folder cargo test -p clankemon pictures -- --ignored`
#[test]
#[ignore = "only for looking at it"]
fn pictures() {
    use clankemon_art::{Form, GROUND, Move, Pack, egg::colors_of};
    let out = std::path::PathBuf::from(std::env::var("OUT").expect("OUT is the folder for them"));
    std::fs::create_dir_all(&out).unwrap();
    for tune in all() {
        std::fs::write(out.join(format!("{}.wav", tune.name)), wav(&tune.cut().unwrap())).unwrap();
    }
    let moments: Vec<String> = DARK.iter().map(|d| format!("{} {}", d.tune.name, d.egg)).collect();
    std::fs::write(out.join("dark.txt"), moments.join("\n")).unwrap();

    let (kind, pack, scale) = ("tugg", Pack::get(), 210.0 / 330.0);
    let hundredths = |until: f32| (0..(until * 20.0) as u32).map(|i| i as f32 / 20.0);
    let egg = Egg::of(kind).unwrap();
    let mut player = Drawing::parse(&egg.moving(1.0, Motion::Hatch(HATCH.plan()))).unwrap().player(200);
    for seconds in hundredths(HATCH.baby) {
        player
            .draw(seconds)
            .save_png(out.join(format!("hatch-{:04}.png", (seconds * 100.0) as u32)))
            .unwrap();
    }
    let frame = pack.frame(kind, Form::Baby).unwrap();
    for (does, name) in [(Move::Celebrating, "cheers"), (Move::Talking, "calls"), (Move::Idle, "stands")] {
        let mut baby = pack.drawing(kind, Form::Baby, does).unwrap().player((frame[2] * scale) as u32);
        for i in 0..12 {
            baby.draw(i as f32 * 0.1).save_png(out.join(format!("baby-{name}-{i:02}.png"))).unwrap();
        }
    }
    let standing = |form| {
        let frame = pack.frame(kind, form).unwrap();
        let picture =
            pack.drawing(kind, form, Move::Idle).unwrap().player((frame[2] * scale) as u32).draw(0.0).clone();
        let feet = (frame[2] * scale / 2.0, (GROUND - frame[1]) * scale);
        let top = picture.pixels().iter().position(|p| p.alpha() > 100).unwrap_or(0) as u32 / picture.width();
        Standing { picture, feet, head: feet.1 - top as f32 }
    };
    let colors = colors_of(&pack.drawing(kind, Form::Grown, Move::Idle).unwrap()).map(|c| c.0);
    let element = pack.element(kind).unwrap_or_default();
    let growing =
        Growing::new(standing(Form::Baby), standing(Form::Grown), colors, &element, false, GROW.plan());
    for seconds in hundredths(growing.seconds() + 0.05) {
        let picture = growing.draw(seconds.min(growing.seconds()));
        picture.save_png(out.join(format!("grow-{:04}.png", (seconds * 100.0) as u32))).unwrap();
    }
}

/// From the first byte to the last, a file is one piece of sound after the other. So there's no place for a title, a
/// name, a link, a cover or a note about where it's from. `clankemon-tools music clean` takes them out.
#[test]
fn the_files_have_nothing_but_sound_in_them() {
    const KBITS: [usize; 16] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0];
    const RATES: [usize; 4] = [44_100, 48_000, 32_000, 0];
    for tune in DARK.iter().map(|dark| &dark.tune).chain([&HATCH.tune, &GROW.tune]) {
        let (mut at, mut pieces) = (0, 0);
        while at < tune.file.len() {
            let head =
                tune.file.get(at..at + 4).unwrap_or_else(|| panic!("{}: something is at its end", tune.name));
            let (kbits, rate) = (KBITS[usize::from(head[2] >> 4)], RATES[usize::from(head[2] >> 2 & 3)]);
            let is_sound = head[0] == 0xff && head[1] & 0xfe == 0xfa && kbits > 0 && rate > 0;
            assert!(is_sound, "{}: at byte {at} is something that isn't sound", tune.name);
            at += 144_000 * kbits / rate + usize::from(head[2] >> 1 & 1);
            pieces += 1;
        }
        assert!(at == tune.file.len() && pieces > 100, "{}: its last piece is cut off", tune.name);
    }
}
