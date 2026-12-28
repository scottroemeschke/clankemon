//! How loud a sound is for the ear, so that all of them are equally loud.

use std::f64::consts::PI;

const RATE: f64 = crate::RATE as f64;

/// How loud the loudest 200 ms are, in dB: halfway between LUFS and dB(A). Equal LUFS leaves the deep voices too
/// quiet for the ear, and equal dB(A) makes them boom.
pub fn loudness(samples: &[f64]) -> f64 {
    (loudest(&weigh(samples)) + loudest(&weigh_a(samples))) / 2.0
}

fn loudest(weighted: &[f64]) -> f64 {
    let window = weighted.len().min(crate::RATE as usize / 5);
    let mut total: f64 = weighted[..window].iter().map(|x| x * x).sum();
    let mut best = total;
    for i in window..weighted.len() {
        total += weighted[i] * weighted[i] - weighted[i - window] * weighted[i - window];
        best = best.max(total);
    }
    -0.691 + 10.0 * (best / window as f64).max(1e-12).log10()
}

/// K-weighting, as loudness meters do it (ITU-R BS.1770): the ear hears highs better than lows.
fn weigh(samples: &[f64]) -> Vec<f64> {
    let (k, q, lift) = ((PI * 1681.97 / RATE).tan(), 0.7071752, 10f64.powf(3.99984 / 20.0));
    let (vb, a0) = (lift.powf(0.4996667741545416), 1.0 + k / q + k * k);
    let b = [(lift + vb * k / q + k * k) / a0, 2.0 * (k * k - lift) / a0, (lift - vb * k / q + k * k) / a0];
    let shelf = biquad(samples, b, [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]);
    let (k, q) = ((PI * 38.1355 / RATE).tan(), 0.5003270);
    let a0 = 1.0 + k / q + k * k;
    biquad(&shelf, [1.0, -2.0, 1.0], [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0])
}

fn biquad(samples: &[f64], b: [f64; 3], a: [f64; 2]) -> Vec<f64> {
    let [mut x1, mut x2, mut y1, mut y2] = [0.0; 4];
    let filtered = samples.iter().map(|&x| {
        let y = b[0] * x + b[1] * x1 + b[2] * x2 - a[0] * y1 - a[1] * y2;
        (x2, x1, y2, y1) = (x1, x, y1, y);
        y
    });
    filtered.collect()
}

/// A-weighting, nearly: it counts lows much less, as the ear does when a sound is quiet.
fn weigh_a(samples: &[f64]) -> Vec<f64> {
    let mut out = samples.to_vec();
    for corner in [20.6, 20.6, 107.7, 737.9] {
        let keep = 1.0 / (1.0 + 6.2832 * corner / RATE);
        let mut low = 0.0;
        for x in &mut out {
            low += (1.0 - keep) * (*x - low);
            *x -= low;
        }
    }
    out.iter().map(|x| x * 1.26).collect()
}
