//! Only the lines of a drawing. While it's put together, each piece is still solid, so that it hides what's behind it.
//! Red says how much of a pixel is a line, and green and blue are for the eyes. The end turns that into colors.

use clankemon_svg::Pixmap;

use super::{
    color::Lab,
    noise::{blur, smooth},
};

/// `unit` is how many units a pixel has.
pub fn only_lines(piece: &mut Pixmap, is_eye: bool, is_dark: bool, unit: f32) {
    let width = piece.width() as usize;
    let pixels = |c: fn(Lab) -> f32| {
        let of = |p: &[u8; 4]| if p[3] == 0 { 0.0 } else { c(Lab::of(*p)) * p[3] as f32 / 255.0 };
        piece.data().as_chunks::<4>().0.iter().map(of).collect::<Vec<f32>>()
    };
    let (mut light, mut solid) = (Vec::new(), Vec::new());
    if !is_eye {
        (light, solid) = (pixels(|c| c.l), pixels(|_| 1.0));
        let reach = (6.5 / unit).round().max(2.0) as usize;
        blur(&mut light, width, reach, 2);
        blur(&mut solid, width, reach, 2);
    }
    for (i, p) in piece.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if p[3] == 0 {
            continue;
        }
        let from = Lab::of(*p);
        let [line, eye, gray] = if is_eye {
            // The white and the pupil stay, or nobody could see where it looks.
            [0.0, 1.0, if from.l < 0.5 { 0.0 } else { smooth(0.7, 0.9, from.l) }]
        } else {
            // A line is darker than what's around it, however light the drawing is. In a dark one, it's lighter.
            let differs = light[i] / solid[i].max(0.01) - from.l;
            let line = smooth(0.05, 0.13, if is_dark { differs.abs() * 0.8 } else { differs });
            let edge = if is_dark { 1.0 - smooth(0.62, 0.74, solid[i]) } else { 0.0 };
            [line.max(edge), 0.0, 0.0]
        };
        let a = p[3] as f32;
        *p = [(line * a) as u8, (eye * a) as u8, (gray * a) as u8, p[3]];
    }
}

/// How solid it is between the lines.
const GLASS: f32 = 0.52;

pub fn fill(picture: &mut Pixmap, main: Lab) {
    let hue = main.b.atan2(main.a).to_degrees();
    let colorful = main.a.hypot(main.b).clamp(0.0, 0.13);
    let line = Lab::hue(0.87, colorful * 0.85, hue).rgb().map(f32::from);
    let glass = Lab::hue(0.3, colorful * 0.4, hue).rgb().map(f32::from);
    for p in picture.data_mut().as_chunks_mut::<4>().0 {
        if p[3] == 0 {
            continue;
        }
        let a = p[3] as f32;
        let [ink, eye, gray] = [p[0], p[1], p[2]].map(|c| c as f32 / a);
        let solid = (ink + eye).min(1.0);
        // Dark glass is between the lines, or nobody would see them on something white.
        let solid = GLASS + (1.0 - GLASS) * solid;
        let color = |i: usize| {
            let paper = glass[i] + (line[i] - glass[i]) * (ink * 1.25).min(1.0);
            paper + (30.0 + gray * 215.0 - paper) * eye
        };
        let alpha = a * solid;
        let with = |c: f32| (c * alpha / 255.0) as u8;
        *p = [with(color(0)), with(color(1)), with(color(2)), alpha as u8];
    }
}
