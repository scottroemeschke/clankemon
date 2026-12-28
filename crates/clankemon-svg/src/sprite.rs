//! A piece of a drawing that never changes, only moves. It's drawn once, with twice as many pixels
//! as needed, and then put into each frame. That's several times faster than drawing its shapes again.

use resvg::{
    tiny_skia::{Pixmap, Point, Rect, Transform},
    usvg,
};

/// Twice the detail, so that turning and scaling a piece doesn't blur it.
const DETAIL: f32 = 2.0;
/// Empty pixels around the piece, so its edges stay smooth.
const EDGE: f32 = 2.0;
/// The most pixels on one side. Something bigger than the picture gets blurry instead of using a lot of
/// memory.
const LONGEST: f32 = 4096.0;

pub struct Sprite {
    pub pixels: Pixmap,
    /// From the sprite's own pixels to the drawing's units.
    pub place: Transform,
}

impl Sprite {
    /// `size` is how many pixels of the screen one unit of the drawing covers.
    pub fn new(nodes: &[usvg::Node], size: f32) -> Option<Self> {
        let mut bounds: Option<Rect> = None;
        for node in nodes {
            // An empty part, such as the place for a prop, has no size.
            let Some(b) = local_bounds(node) else { continue };
            bounds = Some(match bounds {
                None => b,
                Some(a) => Rect::from_ltrb(
                    a.left().min(b.left()),
                    a.top().min(b.top()),
                    a.right().max(b.right()),
                    a.bottom().max(b.bottom()),
                )?,
            });
        }
        let bounds = bounds?;
        let scale = (size * DETAIL).min(LONGEST / bounds.width().max(bounds.height()).max(1e-6));
        let side = |s: f32| (s * scale + 2.0 * EDGE).ceil() as u32;
        let mut pixels = Pixmap::new(side(bounds.width()), side(bounds.height()))?;
        let to_pixels = Transform::from_translate(EDGE, EDGE)
            .pre_scale(scale, scale)
            .pre_translate(-bounds.x(), -bounds.y());
        for node in nodes {
            crate::draw_node(node, to_pixels, &mut pixels);
        }
        Some(Self { pixels, place: to_pixels.invert()? })
    }

    /// Puts the piece onto the canvas. `at` goes from the drawing's units to the canvas.
    pub fn draw(&self, at: Transform, canvas: &mut Pixmap) {
        let to_canvas = at.pre_concat(self.place);
        let Some(back) = to_canvas.invert() else { return };
        let (w, h) = (self.pixels.width() as f32, self.pixels.height() as f32);
        let Some(area) = area(to_canvas, [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)], canvas) else {
            return;
        };

        let source: &[u8] = self.pixels.data();
        let stride = self.pixels.width() as i32;
        let (max_x, max_y) = (stride - 1, self.pixels.height() as i32 - 1);
        // Positions in the sprite, in 1/65536 of a pixel.
        const ONE: f32 = 65536.0;
        let (step_x, step_y) = ((back.sx * ONE) as i32, (back.ky * ONE) as i32);
        let width = canvas.width() as usize;
        let target = canvas.data_mut();

        for y in area.1..area.3 {
            let mut p = Point::from_xy(area.0 as f32 + 0.5, y as f32 + 0.5);
            back.map_point(&mut p);
            let (mut u, mut v) = (((p.x - 0.5) * ONE) as i32, ((p.y - 0.5) * ONE) as i32);
            let row = &mut target
                [(y as usize * width + area.0 as usize) * 4..(y as usize * width + area.2 as usize) * 4];
            for out in row.as_chunks_mut::<4>().0 {
                let (x0, y0) = (u >> 16, v >> 16);
                if x0 >= 0 && y0 >= 0 && x0 < max_x && y0 < max_y {
                    let at = ((y0 * stride + x0) * 4) as usize;
                    let below = at + stride as usize * 4;
                    let color = blend4(
                        [
                            pixel(source, at),
                            pixel(source, at + 4),
                            pixel(source, below),
                            pixel(source, below + 4),
                        ],
                        ((u >> 8) & 255) as u32,
                        ((v >> 8) & 255) as u32,
                    );
                    if color != 0 {
                        *out = over(color, u32::from_le_bytes(*out)).to_le_bytes();
                    }
                }
                // A piece that's nearly too small to see has steps larger than the number can hold.
                u = u.saturating_add(step_x);
                v = v.saturating_add(step_y);
            }
        }
    }
}

/// The part of the canvas that some points cover, as left, top, right and bottom.
pub fn area(
    to_canvas: Transform,
    corners: impl IntoIterator<Item = (f32, f32)>,
    canvas: &Pixmap,
) -> Option<(i32, i32, i32, i32)> {
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y) in corners {
        let mut p = Point::from_xy(x, y);
        to_canvas.map_point(&mut p);
        (l, t, r, b) = (l.min(p.x), t.min(p.y), r.max(p.x), b.max(p.y));
    }
    let area = (
        (l.floor() as i32).max(0),
        (t.floor() as i32).max(0),
        (r.ceil() as i32).min(canvas.width() as i32),
        (b.ceil() as i32).min(canvas.height() as i32),
    );
    (area.0 < area.2 && area.1 < area.3).then_some(area)
}

/// Puts a small canvas onto a big one, with its corner at `x` and `y`.
pub fn put(layer: &Pixmap, x: i32, y: i32, opacity: f32, canvas: &mut Pixmap) {
    let fade = (opacity * 256.0) as u32;
    let (from, to) = (layer.width() as usize, canvas.width() as usize);
    let target = canvas.data_mut();
    for (row, line) in layer.data().chunks_exact(from * 4).enumerate() {
        let start = ((y as usize + row) * to + x as usize) * 4;
        let out = target[start..start + from * 4].as_chunks_mut::<4>().0;
        for (out, color) in out.iter_mut().zip(line.as_chunks::<4>().0) {
            let mut color = u32::from_le_bytes(*color);
            if color == 0 {
                continue;
            }
            if fade < 256 {
                color = scale(color, fade);
            }
            *out = over(color, u32::from_le_bytes(*out)).to_le_bytes();
        }
    }
}

fn local_bounds(node: &usvg::Node) -> Option<Rect> {
    match node {
        // A group's own box is measured before its transform.
        usvg::Node::Group(g) => g.layer_bounding_box()?.to_rect().transform(g.transform()),
        _ => {
            let b = node.stroke_bounding_box()?;
            Rect::from_xywh(b.x(), b.y(), b.width().max(0.01), b.height().max(0.01))
        }
    }
}

#[inline(always)]
fn pixel(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

const PAIRS: u32 = 0x00ff_00ff;

/// Multiplies all four channels by `by`/256. Two channels at a time fit into one number.
#[inline(always)]
fn scale(color: u32, by: u32) -> u32 {
    let low = (((color & PAIRS) * by) >> 8) & PAIRS;
    let high = (((color >> 8) & PAIRS) * by) & !PAIRS;
    low | high
}

#[inline(always)]
fn blend4(p: [u32; 4], x: u32, y: u32) -> u32 {
    if (p[0] | p[1] | p[2] | p[3]) == 0 {
        return 0;
    }
    if p[0] == p[1] && p[0] == p[2] && p[0] == p[3] {
        return p[0];
    }
    let (a, b, c) = (((256 - x) * (256 - y)) >> 8, (x * (256 - y)) >> 8, ((256 - x) * y) >> 8);
    let d = 256 - a - b - c;
    let sum = |shift: u32| {
        (p[0] >> shift & PAIRS) * a
            + (p[1] >> shift & PAIRS) * b
            + (p[2] >> shift & PAIRS) * c
            + (p[3] >> shift & PAIRS) * d
    };
    (sum(0) >> 8 & PAIRS) | (sum(8) & !PAIRS)
}

/// Puts one color over another. Both already contain their opacity.
#[inline(always)]
fn over(top: u32, below: u32) -> u32 {
    match top >> 24 {
        255 => top,
        alpha => top + scale(below, 256 - alpha),
    }
}

/// Mixes two drawings of the same size, for a soft change. `part` is how much of `old` is still there.
pub fn fade(old: &Pixmap, new: &mut Pixmap, part: f32) {
    if (old.width(), old.height()) != (new.width(), new.height()) {
        return;
    }
    let part = (part.clamp(0.0, 1.0) * 256.0) as u32;
    for (n, o) in new.data_mut().iter_mut().zip(old.data()) {
        *n = ((*o as u32 * part + *n as u32 * (256 - part)) >> 8) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blending_keeps_colors_exact_where_it_can() {
        assert_eq!(over(0xff11_2233, 0xffff_ffff), 0xff11_2233);
        assert_eq!(over(0, 0xff80_4020), 0xff80_4020);
        assert_eq!(blend4([0xff80_4020; 4], 77, 200), 0xff80_4020);
        assert_eq!(scale(0xff80_4020, 256), 0xff80_4020);
        assert_eq!(scale(0xff80_4020, 128), 0x7f40_2010);
    }

    #[test]
    fn a_piece_can_be_nearly_nothing() {
        let piece = Sprite { pixels: Pixmap::new(40, 40).unwrap(), place: Transform::identity() };
        for scale in [1e-3, 1e-5, 1e-7] {
            let mut canvas = Pixmap::new(20, 20).unwrap();
            piece.draw(Transform::from_translate(9.2, 9.2).pre_scale(scale, scale), &mut canvas);
            piece.draw(Transform::from_translate(9.2, 9.2).pre_scale(scale, 1.0), &mut canvas);
            piece.draw(Transform::from_translate(9.2, 9.2).pre_scale(1.0, scale), &mut canvas);
        }
    }

    #[test]
    fn nothing_overflows() {
        for alpha in 0..=255u32 {
            // White with every opacity, over white, must stay white or a hair below.
            let top = alpha * 0x0101_0101;
            let out = over(top, 0xffff_ffff).to_le_bytes();
            assert!(out.iter().all(|c| *c >= 254), "{alpha}: {out:?}");
        }
    }
}
