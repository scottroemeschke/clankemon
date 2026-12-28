//! The picture of the tray icon.

use crate::TRAY_ICON;

const GREEN: [u8; 3] = [47, 125, 98];
const ORANGE: [u8; 3] = [240, 140, 30];

/// The creature, or a green dot if it has no picture. While an agent needs you, there's an orange dot in the
/// corner. Also says how wide and high it is.
pub fn pixels(picture: Option<Vec<u8>>, needs_you: bool) -> (Vec<u8>, u32) {
    let mut pixels = picture.unwrap_or_else(|| vec![0; (TRAY_ICON * TRAY_ICON * 4) as usize]);
    let side = (pixels.len() / 4).isqrt() as u32;
    let is_empty = pixels.iter().all(|p| *p == 0);
    let all = side as f32;
    let mut dot = |color: [u8; 3], middle: f32, radius: f32| {
        for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i as u32 % side, i as u32 / side);
            let away = (x as f32 + 0.5 - middle).hypot(y as f32 + 0.5 - middle);
            if away < radius {
                *pixel = [color[0], color[1], color[2], ((radius - away).min(1.0) * 255.0) as u8];
            } else if !is_empty && away < radius + all / 16.0 {
                // A gap, so that the dot is easy to see on any color.
                *pixel = [0; 4];
            }
        }
    };
    match (is_empty, needs_you) {
        (true, true) => dot(ORANGE, all / 2.0, all / 2.0 - 1.0),
        (true, false) => dot(GREEN, all / 2.0, all / 2.0 - 1.0),
        (false, true) => dot(ORANGE, all * 23.0 / 32.0, all * 9.0 / 32.0),
        (false, false) => {}
    }
    (pixels, side)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_dot_says_that_an_agent_needs_you_at_every_size() {
        for side in [16, 20, 24, 32] {
            let picture: Vec<u8> = [9, 9, 9, 255].repeat((side * side) as usize);
            assert_eq!(pixels(Some(picture.clone()), false), (picture.clone(), side));
            let (with_dot, _) = pixels(Some(picture), true);
            let count =
                |is: fn(&[u8; 4]) -> bool| with_dot.as_chunks::<4>().0.iter().filter(|p| is(p)).count();
            let part = |n: usize| n as f32 / (side * side) as f32;
            let (orange, still_there) = (part(count(|p| p[0] == 240)), part(count(|p| p[0] == 9)));
            assert!((0.2..0.3).contains(&orange) && still_there > 0.55, "{side}: {orange} {still_there}");
        }
    }

    #[test]
    fn without_a_picture_its_only_a_dot() {
        for (needs_you, color) in [(false, GREEN), (true, ORANGE)] {
            let (dot, side) = pixels(None, needs_you);
            let middle = ((side * side / 2 + side / 2) * 4) as usize;
            assert_eq!((side, &dot[middle..middle + 3]), (TRAY_ICON, &color[..]));
        }
    }
}
