//! A holo: all colors of the rainbow run over it, like over foil. It's painted over each finished picture, so
//! it fits every drawing. Dark lines stay dark, or you couldn't see what it is.

use std::sync::LazyLock;

use resvg::tiny_skia::Pixmap;

/// How many different places a rainbow has here.
const STEPS: usize = 256;
/// How often the rainbow comes on the way over the picture.
const BANDS: f32 = 1.5;

static RAINBOW: LazyLock<[[f32; 3]; STEPS]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let turn = i as f32 / STEPS as f32;
        [0.0, 1.0 / 3.0, 2.0 / 3.0].map(|c| 0.5 + 0.5 * (std::f32::consts::TAU * (turn + c)).cos())
    })
});

/// Paints it over a picture, from the bottom up to `risen`: 1 is all of it, and in between, there's a bright edge
/// where it is right now. `at` moves the light: 1 is once around. `strong` is 1 while you look at it with
/// the mouse, and less when it only stands there.
pub fn shine(picture: &mut Pixmap, at: f32, strong: f32, risen: f32) {
    let width = picture.width() as usize;
    let edge = (1.0 - risen) * picture.height() as f32;
    let soft = picture.height() as f32 * 0.06;
    let one = 1.0 / width as f32;
    // A bright streak crosses it once in each turn, and is outside for a while.
    let streak = at.rem_euclid(1.0) * 2.6 - 0.5;
    for (y, row) in picture.data_mut().chunks_exact_mut(width * 4).enumerate() {
        let down = y as f32 * one;
        // 0 above the edge, and 1 below it.
        let here = if risen >= 1.0 { 1.0 } else { ((y as f32 - edge) / soft + 0.5).clamp(0.0, 1.0) };
        if here == 0.0 {
            continue;
        }
        let strong = strong * here;
        let glow = if risen >= 1.0 { 0.0 } else { (1.0 - ((y as f32 - edge) / soft / 1.5).abs()).max(0.0) };
        for (x, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if p[3] == 0 {
                continue;
            }
            let along = x as f32 * one;
            let alpha = p[3] as f32;
            let [r, g, b] = [p[0], p[1], p[2]].map(|c| c as f32 / alpha);
            let light = 0.3 * r + 0.55 * g + 0.15 * b;
            // Other shades reflect another color, so the shapes of the drawing stay visible in it.
            let turn = (along + down * 0.6) * BANDS + light * 0.45 - at;
            let color = RAINBOW[(turn.rem_euclid(1.0) * STEPS as f32) as usize % STEPS];
            let away = (along + down * 0.45 - streak) * 7.0;
            let flash = 1.0 / (1.0 + away * away * away * away);
            let much = (0.42 + 0.35 * flash) * strong * (light * 2.2).min(1.0);
            // White takes on the color, like paint. A strong color would only get muddy, so it gets light.
            let paint = light * light;
            for (c, (from, to)) in p.iter_mut().zip([r, g, b].into_iter().zip(color)) {
                let painted = from + ((0.5 + 0.5 * to) * (0.75 + 0.25 * flash) - from) * much * 1.3;
                let lit = from + (1.0 - from) * to * much;
                let mixed = lit + (painted - lit) * paint;
                let mixed = mixed + (1.0 - mixed) * glow * 0.8;
                *c = (mixed.clamp(0.0, 1.0) * alpha) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::tiny_skia::Color;

    #[test]
    fn it_keeps_the_shape_and_the_dark_lines() {
        let mut picture = Pixmap::new(40, 40).unwrap();
        shine(&mut picture, 0.3, 1.0, 1.0);
        assert!(picture.data().iter().all(|c| *c == 0));
        picture.fill(Color::from_rgba8(5, 4, 8, 255));
        shine(&mut picture, 0.3, 1.0, 1.0);
        assert!(
            picture.pixels().iter().all(|p| p.red().max(p.green()).max(p.blue()) < 20 && p.alpha() == 255)
        );
        picture.fill(Color::from_rgba8(120, 160, 200, 128));
        shine(&mut picture, 0.3, 1.0, 1.0);
        // Premultiplied colors are never more than their opacity.
        assert!(
            picture.pixels().iter().all(|p| p.alpha() == 128 && p.red().max(p.green()).max(p.blue()) <= 128)
        );
    }
}
