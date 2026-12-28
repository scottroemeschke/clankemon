//! Which frequencies a sound has, and when.

use std::{f64::consts::TAU, ops::Range};

use clankemon_sound::RATE;

/// Samples of one look at the frequencies, and from one look to the next: 6 ms.
const SIZE: usize = 512;
pub const HOP: usize = 128;

/// The power of each frequency in one look.
pub type Powers = Vec<f64>;

pub fn spectrum(samples: &[f64]) -> Vec<Powers> {
    let window: Vec<_> = (0..SIZE).map(|i| 0.5 - 0.5 * (TAU * i as f64 / SIZE as f64).cos()).collect();
    let mut padded = vec![0.0; SIZE / 2];
    padded.extend(samples);
    padded.resize((padded.len() + SIZE / 2 - SIZE).next_multiple_of(HOP) + SIZE, 0.0);
    let look = |start| {
        let mut waves: Vec<_> =
            padded[start..start + SIZE].iter().zip(&window).map(|(x, w)| (x * w, 0.0)).collect();
        transform(&mut waves);
        waves[..=SIZE / 2].iter().map(|(re, im)| re * re + im * im).collect()
    };
    (0..=padded.len() - SIZE).step_by(HOP).map(look).collect()
}

/// The part of a look from `low` to `high` Hz.
pub fn band(low: f64, high: f64) -> Range<usize> {
    let at = |hz: f64| (hz * SIZE as f64 / f64::from(RATE)).ceil() as usize;
    at(low)..at(high)
}

/// The fast Fourier transform. The length is a power of two.
fn transform(waves: &mut [(f64, f64)]) {
    let n = waves.len();
    if n == 1 {
        return;
    }
    let mut even: Vec<_> = waves.iter().copied().step_by(2).collect();
    let mut odd: Vec<_> = waves.iter().copied().skip(1).step_by(2).collect();
    transform(&mut even);
    transform(&mut odd);
    for (k, (a, b)) in even.into_iter().zip(odd).enumerate() {
        let (sin, cos) = (-TAU * k as f64 / n as f64).sin_cos();
        let turned = (b.0 * cos - b.1 * sin, b.0 * sin + b.1 * cos);
        waves[k] = (a.0 + turned.0, a.1 + turned.1);
        waves[k + n / 2] = (a.0 - turned.0, a.1 - turned.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_is_where_it_should_be() {
        let tone: Vec<_> = (0..4096).map(|i| (TAU * 1000.0 * f64::from(i) / f64::from(RATE)).sin()).collect();
        let looks = spectrum(&tone);
        assert_eq!(looks.len(), 4096 / HOP + 1);
        let middle = &looks[looks.len() / 2];
        let near: f64 = middle[band(900.0, 1100.0)].iter().sum();
        assert!(near > middle.iter().sum::<f64>() * 0.99);
    }
}
