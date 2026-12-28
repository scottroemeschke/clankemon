//! Chance that's always the same at the same place, and other shapes that a pattern needs.

use clankemon_svg::Pixmap;

pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// From 0 to 1, for a whole place.
pub fn dice(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca77)
        ^ seed.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Soft hills from 0 to 1, about one for each unit.
pub fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (cx, cy) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(0.0, 1.0, x - cx), smooth(0.0, 1.0, y - cy));
    let (cx, cy) = (cx as i32, cy as i32);
    let row = |y: i32| {
        let (a, b) = (dice(cx, y, seed), dice(cx + 1, y, seed));
        a + (b - a) * fx
    };
    let (a, b) = (row(cy), row(cy + 1));
    a + (b - a) * fy
}

/// The same with smaller hills on them.
pub fn rough(x: f32, y: f32, seed: u32) -> f32 {
    (noise(x, y, seed) * 4.0
        + noise(x * 2.3, y * 2.3, seed + 100) * 2.0
        + noise(x * 5.1, y * 5.1, seed + 200))
        / 7.0
}

/// The nearest of many points, one in each square of this size.
pub struct Dot {
    pub far: f32,
    pub dx: f32,
    pub dy: f32,
    /// Chance that belongs to this point.
    pub dice: f32,
}

pub fn dots(x: f32, y: f32, size: f32, seed: u32) -> Dot {
    let (cx, cy) = ((x / size).floor() as i32, (y / size).floor() as i32);
    let mut best = Dot { far: f32::MAX, dx: 0.0, dy: 0.0, dice: 0.0 };
    for (i, j) in (-1..=1).flat_map(|j| (-1..=1).map(move |i| (cx + i, cy + j))) {
        let dx = x - (i as f32 + 0.15 + 0.7 * dice(i, j, seed)) * size;
        let dy = y - (j as f32 + 0.15 + 0.7 * dice(i, j, seed + 1000)) * size;
        let far = dx.hypot(dy);
        if far < best.far {
            best = Dot { far, dx, dy, dice: dice(i, j, seed + 2000) };
        }
    }
    best
}

/// How far a piece bulges toward you, guessed from its outline.
pub struct Bulge {
    small: Vec<f32>,
    width: usize,
    step: usize,
}

impl Bulge {
    /// `reach` is how far from its edge it's still round, in pixels.
    pub fn new(piece: &Pixmap, reach: f32) -> Self {
        let step = ((reach / 6.0) as usize).max(1);
        let (w, h) = (piece.width() as usize, piece.height() as usize);
        // An empty edge around it, so that it's round there too.
        let pad = 8;
        let (width, height) = (w / step + 2 * pad, h / step + 2 * pad);
        let mut small = vec![0.0f32; width * height];
        for y in 0..h / step {
            for x in 0..w / step {
                let at = (y * step * w + x * step) * 4 + 3;
                small[(y + pad) * width + x + pad] = piece.data()[at] as f32 / 255.0;
            }
        }
        let blur = (reach / step as f32).round().max(1.0) as usize;
        for _ in 0..2 {
            for row in small.chunks_exact_mut(width) {
                blur_line(row, 1, width, blur);
            }
            for x in 0..width {
                blur_line(&mut small[x..], width, height, blur);
            }
        }
        // Half is the edge of a straight side.
        small.iter_mut().for_each(|b| *b = smooth(0.35, 1.0, *b));
        Self { small, width, step }
    }

    pub fn at(&self, x: usize, y: usize) -> f32 {
        let (fx, fy) = (x as f32 / self.step as f32 + 8.0, y as f32 / self.step as f32 + 8.0);
        let at = fy as usize * self.width + fx as usize;
        let get = |i: usize| self.small.get(i).copied().unwrap_or(0.0);
        let (tx, ty) = (fx.fract(), fy.fract());
        let top = get(at) + (get(at + 1) - get(at)) * tx;
        let below = get(at + self.width) + (get(at + self.width + 1) - get(at + self.width)) * tx;
        top + (below - top) * ty
    }
}

fn blur_line(line: &mut [f32], step: usize, count: usize, reach: usize) {
    let old: Vec<f32> = (0..count).map(|i| line[i * step]).collect();
    let all = (2 * reach + 1) as f32;
    let mut sum: f32 = old.iter().take(reach).sum();
    for i in 0..count {
        sum += old.get(i + reach).copied().unwrap_or(0.0);
        line[i * step] = sum / all;
        if i >= reach {
            sum -= old[i - reach];
        }
    }
}

/// Each pixel becomes the average of those around it. Three times makes it soft.
pub fn blur(values: &mut [f32], width: usize, reach: usize, times: usize) {
    let height = values.len() / width;
    for _ in 0..times {
        for row in values.chunks_exact_mut(width) {
            blur_line(row, 1, width, reach);
        }
        for x in 0..width {
            blur_line(&mut values[x..], width, height, reach);
        }
    }
}
