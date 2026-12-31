//! What a summon is painted with: the orb, light, dust, and a shape that turns into the real one. Every pixel is
//! worked out here, and there's no drawing behind any of it.

use std::f32::consts::{PI, TAU};

use clankemon_svg::{
    Pixmap,
    skia::{FillRule, PathBuilder, Rect, Stroke, Transform},
};

use crate::grow::{ease, part, solid};

pub type Rgb = [f32; 3];

pub const WHITE: Rgb = [255.0; 3];
const DARK: Rgb = [20.0, 16.0, 34.0];

pub fn rgb(color: [u8; 3]) -> Rgb {
    color.map(f32::from)
}

pub fn mix(a: Rgb, b: Rgb, much: f32) -> Rgb {
    let much = much.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * much)
}

fn bytes(color: Rgb) -> [u8; 3] {
    color.map(|c| c.clamp(0.0, 255.0) as u8)
}

/// Always the same dice for the same two numbers, from 0 to 1.
pub fn chance(i: usize, n: usize) -> f32 {
    // Both numbers are mixed well. Otherwise, everything would fly along the same line.
    let mut x = (i as u32).wrapping_mul(0x9e37_79b1) ^ (n as u32).wrapping_add(1).wrapping_mul(0x85eb_ca77);
    for _ in 0..2 {
        x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    }
    (x >> 8) as f32 / (1 << 24) as f32
}

/// Puts a color over what's there. The canvas has colors that already contain their opacity.
fn over(p: &mut [u8; 4], color: Rgb, alpha: f32) {
    let alpha = alpha.clamp(0.0, 1.0);
    for (c, new) in p.iter_mut().zip(color.into_iter().chain([255.0])) {
        *c = (new.clamp(0.0, 255.0) * alpha + *c as f32 * (1.0 - alpha)).round() as u8;
    }
}

/// With more pixels than this, several threads share the work. Below that, starting them takes longer.
const MANY: usize = 30_000;

/// Calls `paint` for each pixel around a point, with how far it is from there, and puts the answer over it.
fn around(
    canvas: &mut Pixmap,
    (x, y): (f32, f32),
    (wide, high): (f32, f32),
    paint: impl Fn(f32, f32) -> Option<(Rgb, f32)> + Sync,
) {
    let (width, height) = (canvas.width() as usize, canvas.height() as usize);
    let ends = |middle: f32, half: f32, most: usize| {
        let at = |x: f32| (x.max(0.0) as usize).min(most);
        at(middle - half)..at((middle + half).ceil())
    };
    let (rows, columns) = (ends(y, high, height), ends(x, wide, width));
    if rows.is_empty() || columns.is_empty() {
        return;
    }
    let pixels = canvas.data_mut().as_chunks_mut::<4>().0;
    let part = |first: usize, pixels: &mut [[u8; 4]]| {
        for (row, line) in (first..).zip(pixels.chunks_exact_mut(width)) {
            for (column, p) in columns.clone().zip(&mut line[columns.clone()]) {
                let answer = paint(column as f32 + 0.5 - x, row as f32 + 0.5 - y);
                if let Some((color, alpha)) = answer.filter(|(_, alpha)| *alpha > 0.002) {
                    over(p, color, alpha);
                }
            }
        }
    };
    let pixels_of_it = &mut pixels[rows.start * width..rows.end * width];
    if rows.len() * columns.len() < MANY {
        return part(rows.start, pixels_of_it);
    }
    let each = rows.len().div_ceil(4);
    std::thread::scope(|all| {
        for (i, pixels) in pixels_of_it.chunks_mut(each * width).enumerate() {
            let (part, first) = (&part, rows.start + i * each);
            all.spawn(move || part(first, pixels));
        }
    });
}

/// How an orb looks.
#[derive(Clone, Copy)]
pub struct Skin {
    pub top: Rgb,
    pub bottom: Rgb,
    pub seam: Rgb,
    /// Metal has harder light, and rivets along its seam.
    pub is_metal: bool,
}

/// Where the orb is right now.
#[derive(Clone, Copy)]
pub struct Orb {
    pub at: (f32, f32),
    pub radius: f32,
    /// How far it has rolled, in radians.
    pub roll: f32,
    /// How far its two halves are apart, in radiuses.
    pub open: f32,
    /// Above 0 it's flat, and below it's long.
    pub squash: f32,
    /// How bright its seam is.
    pub lit: f32,
    pub solid: f32,
}

impl Orb {
    pub fn new(at: (f32, f32), radius: f32) -> Self {
        Self { at, radius, roll: 0.0, open: 0.0, squash: 0.0, lit: 0.6, solid: 1.0 }
    }
}

/// A ball with a jagged seam around it, like an egg that's about to break.
pub fn orb(canvas: &mut Pixmap, o: &Orb, skin: &Skin) {
    let (r, (wide, high)) = (o.radius, (1.0 + o.squash * 0.7, 1.0 - o.squash));
    let (sin, cos) = o.roll.sin_cos();
    let reach = r * (1.1 + o.open);
    for is_top in [false, true] {
        let away = if is_top { -o.open } else { o.open } * r;
        let (off_x, off_y) = (-sin * away, cos * away);
        around(canvas, (o.at.0 + off_x, o.at.1 + off_y), (reach * wide, reach * high), |x, y| {
            let (x, y) = (x / (r * wide), y / (r * high));
            let d = x.hypot(y);
            let edge = ((1.0 - d) * r + 0.5).clamp(0.0, 1.0);
            if edge <= 0.0 {
                return None;
            }
            let z = (1.0 - d * d).max(0.0).sqrt();
            // On the ball itself: it rolls like a wheel, and we look at it a bit from above.
            let (bx, by) = (x * cos + y * sin, y * cos - x * sin);
            let (tilt_sin, tilt_cos) = 0.38_f32.sin_cos();
            let (lat, deep) = (by * tilt_cos - z * tilt_sin, by * tilt_sin + z * tilt_cos);
            let around = bx.atan2(deep) / TAU;
            let tooth = ((around * 11.0).rem_euclid(1.0) - 0.5).abs() * 4.0 - 1.0;
            let from_seam = lat - tooth * 0.1;
            if (from_seam < 0.0) != is_top {
                return None;
            }
            let base = if is_top { skin.top } else { skin.bottom };
            // The light comes from the upper left, in steps, as in the drawings.
            let light = (-0.5 * x - 0.68 * y + 0.54 * z).clamp(-1.0, 1.0);
            let step = |from: f32, to: f32| ease(part(light, from, to));
            let mut color = mix(mix(base, DARK, 0.62), base, step(-0.25, 0.05));
            color = mix(color, mix(base, WHITE, 0.38), step(0.62, 0.74) * 0.8);
            if skin.is_metal {
                let band = (light * 9.0).sin() * 0.5 + 0.5;
                color = mix(color, mix(base, WHITE, 0.7), band * step(0.3, 0.5) * 0.45);
                let rivet = ((around * 11.0).rem_euclid(1.0) - 0.5).abs();
                if (from_seam.abs() - 0.3).abs() < 0.075 && rivet < 0.09 {
                    color = mix(base, WHITE, 0.75);
                }
            }
            let (glint_x, glint_y) = ((x + 0.4) / 0.24, (y + 0.45) / 0.15);
            color = mix(color, WHITE, 1.0 - ease(part(glint_x.hypot(glint_y), 0.75, 1.1)));
            let seam = from_seam.abs();
            color = mix(color, DARK, 1.0 - ease(part(seam, 0.12, 0.16)));
            let hot = mix(mix(skin.seam, DARK, 0.45), mix(skin.seam, WHITE, 0.75), o.lit);
            color = mix(color, hot, 1.0 - ease(part(seam, 0.06, 0.1)));
            // Light from its other side, and the dark line around it.
            color = mix(color, mix(skin.seam, WHITE, 0.3), part(x * 0.6 + y * 0.7, 0.62, 0.85) * 0.5);
            color = mix(color, DARK, ease(part(d, 0.88, 0.94)));
            Some((color, edge * o.solid))
        });
    }
}

/// Light that gets weaker to the outside.
pub fn glow(canvas: &mut Pixmap, at: (f32, f32), radius: f32, color: Rgb, strength: f32) {
    if radius < 1.0 || strength <= 0.0 {
        return;
    }
    around(canvas, at, (radius, radius), |x, y| {
        let left = 1.0 - (x.hypot(y) / radius).min(1.0);
        Some((mix(color, WHITE, left * left), left * left * strength))
    });
}

/// Rays that turn around a point.
pub fn rays(canvas: &mut Pixmap, at: (f32, f32), radius: f32, color: Rgb, turn: f32, strength: f32) {
    if strength <= 0.0 {
        return;
    }
    around(canvas, at, (radius, radius), |x, y| {
        let left = 1.0 - (x.hypot(y) / radius).min(1.0);
        if left <= 0.0 {
            return None;
        }
        let angle = y.atan2(x) + turn;
        let ray = ((angle * 6.0).cos() * 0.6 + (angle * 10.0 - turn * 3.0).cos() * 0.4).max(0.0);
        Some((mix(color, WHITE, left * 0.6), ray * ray.sqrt() * left * left.sqrt().sqrt() * strength))
    });
}

/// A ring that runs outward on the ground. Seen from the side, that's flat.
pub fn ring(canvas: &mut Pixmap, (x, y): (f32, f32), radius: f32, thick: f32, color: Rgb, strength: f32) {
    if radius < 1.0 || strength <= 0.0 {
        return;
    }
    let area = Rect::from_xywh(x - radius, y - radius * 0.17, radius * 2.0, radius * 0.34);
    let Some(path) = area.and_then(PathBuilder::from_oval) else { return };
    for (width, color, alpha) in [(thick, color, 0.45), (thick * 0.4, mix(color, WHITE, 0.8), 0.95)] {
        let stroke = Stroke { width, ..Stroke::default() };
        canvas.stroke_path(
            &path,
            &solid(bytes(color), alpha * strength),
            &stroke,
            Transform::identity(),
            None,
        );
    }
}

/// A star with four points.
pub fn star(canvas: &mut Pixmap, (x, y): (f32, f32), size: f32, color: Rgb, strength: f32) {
    for (size, color) in [(size, color), (size * 0.55, WHITE)] {
        let mut path = PathBuilder::new();
        for i in 0..8 {
            let (angle, far) = (i as f32 * PI / 4.0, if i % 2 == 0 { size } else { size * 0.26 });
            let (px, py) = (x + angle.sin() * far, y - angle.cos() * far);
            if i == 0 { path.move_to(px, py) } else { path.line_to(px, py) }
        }
        path.close();
        if let Some(path) = path.finish() {
            let paint = solid(bytes(color), strength);
            canvas.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
}

/// A line that gets thinner to its end, such as a streak or a crack.
pub fn streak(canvas: &mut Pixmap, from: (f32, f32), to: (f32, f32), wide: f32, color: Rgb, strength: f32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = dx.hypot(dy).max(0.01);
    let (nx, ny) = (-dy / long * wide / 2.0, dx / long * wide / 2.0);
    let mut path = PathBuilder::new();
    path.move_to(from.0 + nx, from.1 + ny);
    path.line_to(to.0, to.1);
    path.line_to(from.0 - nx, from.1 - ny);
    path.close();
    if let Some(path) = path.finish() {
        let paint = solid(bytes(color), strength);
        canvas.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

/// A soft ball of dust or smoke, lit from above.
pub fn puff(canvas: &mut Pixmap, at: (f32, f32), radius: f32, color: Rgb, strength: f32) {
    if radius < 0.5 || strength <= 0.0 {
        return;
    }
    around(canvas, at, (radius, radius), |x, y| {
        let d = x.hypot(y) / radius;
        let color = mix(color, mix(color, DARK, 0.45), part(y / radius, -0.2, 0.7));
        Some((color, (1.0 - ease(part(d, 0.55, 1.0))) * strength))
    });
}

/// Cuts everything into big squares.
pub fn squares(canvas: &mut Pixmap, side: usize) {
    let (width, height) = (canvas.width() as usize, canvas.height() as usize);
    let pixels = canvas.data_mut().as_chunks_mut::<4>().0;
    if side < 2 {
        return;
    }
    for top in (0..height).step_by(side) {
        for left in (0..width).step_by(side) {
            let (right, bottom) = ((left + side).min(width), (top + side).min(height));
            let mut sum = [0_u32; 4];
            for y in top..bottom {
                for p in &pixels[y * width + left..y * width + right] {
                    sum.iter_mut().zip(p).for_each(|(s, c)| *s += u32::from(*c));
                }
            }
            let many = ((right - left) * (bottom - top)) as u32;
            // Half a square is either there or not, so that they keep their edges.
            let is_there = sum[3] / many > 90;
            let all = if is_there { sum.map(|s| (s * 255 / sum[3].max(1)) as u8) } else { [0; 4] };
            for y in top..bottom {
                pixels[y * width + left..y * width + right].fill(all);
            }
        }
    }
}

/// A picture that doesn't come in right: some of its lines are moved, and red and blue are apart.
pub fn broken(canvas: &mut Pixmap, much: f32, beat: usize) {
    let (width, high) = (canvas.width() as usize, canvas.height() as usize);
    if much <= 0.0 {
        return;
    }
    let pixels = canvas.data_mut().as_chunks_mut::<4>().0;
    let slice = (high / 14).max(2);
    let mut before = vec![[0_u8; 4]; width];
    for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
        before.copy_from_slice(row);
        let dice = chance(y / slice, beat);
        let moved = if dice > 0.55 { (dice - 0.775) * 0.5 * much * width as f32 } else { 0.0 } as i32;
        let apart = (much * width as f32 * 0.012).ceil() as i32;
        let of = |x: i32| before[x.rem_euclid(width as i32) as usize];
        for (x, p) in row.iter_mut().enumerate() {
            let x = x as i32 - moved;
            let (red, middle, blue) = (of(x - apart), of(x), of(x + apart));
            *p = [red[0], middle[1], blue[2], red[3].max(middle[3]).max(blue[3])];
        }
    }
}
