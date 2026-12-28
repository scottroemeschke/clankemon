//! An old sound chip: pulse waves, a coarse triangle and noise. The same recipe always gives the same samples.

use crate::{
    loudness::loudness,
    points::Between,
    recipe::{Filter, Recipe, Voice, Wave},
};

const RATE: f64 = crate::RATE as f64;
/// Samples between two looks at the recipe: about 1.5 ms.
const BLOCK: usize = 32;
/// Every sound is this loud, in dB.
pub const LOUDNESS: f64 = -20.5;
/// No sample is above this, which is -1.5 dB.
pub const PEAK: f64 = 0.84;
const TURN: f64 = 6.2832;

/// The samples of a recipe that already has the numbers of one form.
pub fn samples(recipe: &Recipe) -> Vec<i16> {
    let [delay, strength] = recipe.echo;
    let has_echo = strength != 0.0;
    let mut out = vec![0.0; ((recipe.length + if has_echo { delay } else { 0.0 }) * RATE) as usize];
    let body = (recipe.length * RATE) as usize;
    for (index, voice) in recipe.voice.iter().enumerate() {
        add(voice, &mut out[..body], recipe.levels, seed(recipe, index));
    }
    if has_echo {
        let (dry, delay) = (out.clone(), (delay * RATE) as usize);
        for (x, before) in out.iter_mut().skip(delay).zip(&dry) {
            *x += strength * before;
        }
    }
    finish(&mut out);
    out.iter().map(|x| (x * 32767.0).round_ties_even() as i16).collect()
}

/// Each voice by itself, without the echo, and before the whole cry is made as loud as the others.
pub fn layers(recipe: &Recipe) -> Vec<Vec<f64>> {
    let layer = |(index, voice)| {
        let mut out = vec![0.0; (recipe.length * RATE) as usize];
        add(voice, &mut out, recipe.levels, seed(recipe, index));
        out
    };
    recipe.voice.iter().enumerate().map(layer).collect()
}

fn seed(recipe: &Recipe, index: usize) -> u32 {
    recipe.seed.wrapping_mul(31).wrapping_add(index as u32)
}

/// No hum below 40 Hz, softer above 8 kHz, then as loud as all the others, without a click at the ends.
fn finish(out: &mut [f64]) {
    let (mut low, mut smooth) = (0.0, 0.0);
    for x in out.iter_mut() {
        low += 0.0114 * (*x - low);
        smooth += 0.9 * (*x - low - smooth);
        *x = smooth;
    }
    let top = out.iter().fold(0.0, |top: f64, x| top.max(x.abs()));
    if top == 0.0 {
        return;
    }
    let gain = 10f64.powf((LOUDNESS - loudness(out)) / 20.0).min(PEAK / top);
    let fade = (0.004 * RATE).floor();
    let end = out.len() - 1;
    for (i, x) in out.iter_mut().enumerate() {
        *x *= gain * (i as f64 / fade).min((end - i) as f64 / fade).min(1.0);
    }
}

fn add(voice: &Voice, out: &mut [f64], levels: f64, seed: u32) {
    let n = out.len();
    let [start, end] = voice.at;
    let noisy = voice.wave.is_noisy();
    let damp = 1.0 / voice.q;
    let mut random = seed.wrapping_mul(2_654_435_761).max(1);
    let mut lfsr = random % 32767 + 1;
    let [mut phase, mut was, mut burst, mut burst_step] = [0.0; 4];
    let [mut low, mut band] = [0.0; 2];

    for (block, out) in out.chunks_mut(BLOCK).enumerate() {
        let first = (block * BLOCK) as f64;
        let u = first / n as f64;
        let on = start <= u && u < end;
        if !on && was == 0.0 {
            continue;
        }
        let t = (u - start) / (end - start);
        let seconds = first / RATE;
        let (mut hz, inside) = match &voice.notes {
            Some(notes) => {
                let (hz, inside) = notes.note(t);
                (hz * 2f64.powf(voice.bend.at(inside, Between::Line) / 12.0), inside)
            }
            None => (voice.pitch.at(t, if voice.glide { Between::Ratio } else { Between::Jump }), t),
        };
        if !voice.arp.is_empty() {
            hz *= 2f64.powf(voice.arp[(seconds * voice.arp_rate) as usize % voice.arp.len()] / 12.0);
        }
        let [rate, depth] = voice.vib;
        if depth != 0.0 {
            hz *= 2f64.powf(depth * (TURN * rate * seconds).sin() / 12.0);
        }
        let step = if noisy { hz / RATE } else { (hz / RATE).min(0.45) };
        let duty = voice.duty.at(t, Between::Jump);

        let mut vol = if on && hz != 0.0 { voice.vol.at(inside, Between::Line) } else { 0.0 };
        if levels != 0.0 && on {
            vol = (vol * levels).round_ties_even() / levels;
        }
        let [rate, depth] = voice.trem;
        if depth != 0.0 {
            vol *= 1.0 - depth * (0.5 + 0.5 * (TURN * rate * seconds).sin());
        }
        let [rate, ms] = voice.grain;
        if rate != 0.0 {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            if f64::from(random) / 4_294_967_296.0 < rate * BLOCK as f64 / RATE {
                burst = 0.4 + 0.6 * f64::from(random % 1000) / 1000.0;
                burst_step = burst * BLOCK as f64 / (ms / 1000.0 * RATE);
            }
            vol *= burst;
            burst = f64::max(0.0, burst - burst_step);
        }
        vol *= voice.gain;

        let cut = voice.cut.as_ref().map(|cut| {
            let hz = cut.at(t, Between::Ratio).min(7000.0);
            2.0 * (3.1416 * hz / (RATE * 2.0)).sin()
        });

        let count = out.len() as f64;
        for (i, out) in out.iter_mut().enumerate() {
            phase += step;
            let mut x = if noisy {
                while phase >= 1.0 {
                    phase -= 1.0;
                    let bit = (lfsr ^ (lfsr >> 1)) & 1;
                    lfsr = (lfsr >> 1) | (bit << 14);
                    if voice.wave == Wave::Metal {
                        // It repeats after 127 steps.
                        lfsr = (lfsr & !64) | (bit << 6);
                    }
                }
                if lfsr & 1 == 1 { 1.0 } else { -1.0 }
            } else {
                if phase >= 1.0 {
                    phase -= 1.0;
                }
                tone(voice.wave, phase, step, duty)
            };
            if let Some(cut) = cut {
                // A state variable filter, run twice so that it stays stable up high.
                let mut high = 0.0;
                for _ in 0..2 {
                    low += cut * band;
                    high = x - low - damp * band;
                    band += cut * high;
                }
                x = match voice.filter {
                    Filter::Low => low,
                    Filter::Band => band * damp,
                    Filter::High => high,
                };
            }
            *out += x * (was + (vol - was) * i as f64 / count);
        }
        was = vol;
    }
}

fn tone(wave: Wave, phase: f64, step: f64, duty: f64) -> f64 {
    match wave {
        Wave::Pulse => {
            let other = if phase >= duty { phase - duty } else { phase - duty + 1.0 };
            let x = if phase < duty { 1.0 } else { -1.0 };
            // The last part keeps a thin pulse from thumping when it starts.
            x + soft(phase, step) - soft(other, step) - (duty + duty - 1.0)
        }
        Wave::Saw => 2.0 * phase - 1.0 - soft(phase, step),
        Wave::Tri => ((2.0 * phase - 1.0).abs() * 16.0).floor() / 7.5 - 1.0,
        _ => (TURN * phase).sin(),
    }
}

/// Rounds off the jump of a pulse or a saw, so that it doesn't alias.
fn soft(phase: f64, step: f64) -> f64 {
    if phase < step {
        let x = phase / step;
        x + x - x * x - 1.0
    } else if phase > 1.0 - step {
        let x = (phase - 1.0) / step;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}
