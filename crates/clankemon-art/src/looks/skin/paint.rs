//! Brushstrokes: many short strokes in two layers, and each one has the color that was in its middle.

use clankemon_svg::{Pixmap, skia::Transform};

use super::{
    color::Lab,
    noise::{dice, noise, smooth},
};

/// How long and how wide a stroke is, in units.
const LAYERS: [(f32, f32); 2] = [(62.0, 17.0), (40.0, 10.0)];

pub fn strokes(piece: &mut Pixmap, to_sheet: Transform, [dark, light]: [f32; 2]) {
    let Some(back) = to_sheet.invert() else { return };
    let old = piece.clone();
    let (width, height) = (piece.width() as i32, piece.height() as i32);
    let source = old.data();
    let color_at = |x: f32, y: f32| {
        let (px, py) = ((x * back.sx + back.tx) as i32, (y * back.sy + back.ty) as i32);
        ((0..width).contains(&px) && (0..height).contains(&py)).then(|| {
            let at = ((py * width + px) * 4) as usize;
            [source[at], source[at + 1], source[at + 2], source[at + 3]]
        })
    };
    for (i, p) in piece.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if p[3] == 0 {
            continue;
        }
        let (px, py) = (i as i32 % width, i as i32 / width);
        let (x, y) =
            ((px as f32 + 0.5) * to_sheet.sx + to_sheet.tx, (py as f32 + 0.5) * to_sheet.sy + to_sheet.ty);
        let from = Lab::of(*p);
        // Lines are painted last, so they're on top.
        let solid = smooth(dark, light, from.l);
        if solid == 0.0 {
            continue;
        }
        let mut to = from;
        for (layer, (long, wide)) in LAYERS.into_iter().enumerate() {
            let seed = 60 + layer as u32 * 10;
            // The hand turns slowly from one place to the next. In steps, so that each stroke is straight.
            let place = ((x / 74.0).round(), (y / 74.0).round());
            let turn = (dice(place.0 as i32, place.1 as i32, seed) - 0.5) * 1.5 - 0.6 + layer as f32 * 0.5;
            let (sin, cos) = turn.sin_cos();
            let (u, v) = (x * cos + y * sin, y * cos - x * sin);
            let row = (v / wide).floor();
            let shift = dice(row as i32, layer as i32, seed + 1) * long;
            let column = ((u + shift) / long).floor();
            let chance = dice(column as i32, row as i32, seed + 2);
            // Some are missing in the upper layer, so you see the ones below.
            if layer == 1 && chance < 0.35 {
                continue;
            }
            let (mu, mv) = ((column + 0.5) * long - shift, (row + 0.5) * wide);
            let middle = [mu * cos - mv * sin, mu * sin + mv * cos];
            let Some(color) = color_at(middle[0], middle[1]).filter(|c| c[3] == 255) else { continue };
            let color = Lab::of(color);
            let differs = (color.l - from.l).abs() + (color.a - from.a).hypot(color.b - from.b);
            // It never paints over a line, or over something in another color.
            let fits = 1.0 - smooth(0.13, 0.24, differs);
            // The hairs of the brush, and an end that runs dry.
            let across = v / wide - row;
            let hairs = noise(across * 7.0 + chance * 50.0, u * 0.02, seed + 3);
            let along = (u + shift) / long - column;
            let end = smooth(0.0, 0.1, along) * (1.0 - smooth(0.72 + hairs * 0.2, 0.8 + hairs * 0.2, along));
            let edge = (1.0 - smooth(0.34, 0.5, (across - 0.5).abs())) * 0.06;
            let l = color.l + (chance - 0.5) * 0.1 + (hairs - 0.5) * 0.12 + edge - 0.03;
            let more = 1.0 + (chance - 0.4) * 0.35;
            to = to.mix(Lab { l, a: color.a * more, b: color.b * more }, end * fits * 0.92);
        }
        *p = from.mix(to, solid).over(*p);
    }
}
