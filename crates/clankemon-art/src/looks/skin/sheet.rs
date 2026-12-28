//! A bedsheet over the whole body. It hangs over whatever is highest right now, so it's drawn anew for each picture.

use clankemon_svg::{
    Pixmap,
    skia::{
        FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, PixmapPaint, Point, Rect, Stroke,
        Transform,
    },
};

const CLOTH: [u8; 3] = [246, 246, 252];
const SHADE: [u8; 3] = [198, 203, 226];
const LINE: [u8; 3] = [48, 44, 72];

pub fn cover(body: &mut Pixmap, scale: f32, face: Option<Transform>, eyes: &[[i32; 4]], high: f32) {
    let Some((sheet, hem)) = outline(body, high * scale) else { return };
    let (width, height) = (body.width(), body.height());
    let Some(mut inside) = Mask::new(width, height) else { return };
    inside.fill_path(&sheet, FillRule::Winding, true, Transform::identity());
    let as_it_is = Transform::identity();
    let below = body.clone();

    // The light comes from the upper left, so a strip on the right and at the hem is in the shade.
    body.fill_path(&sheet, &color(SHADE, 255), FillRule::Winding, as_it_is, None);
    let b = sheet.bounds();
    let lit = Transform::from_translate(-b.width() * 0.055, -b.height() * 0.035);
    body.fill_path(&sheet, &color(CLOTH, 255), FillRule::Winding, lit, Some(&inside));

    // Folds go up from the hem, and get lost.
    let thin = Stroke { width: 3.0 * scale, line_cap: LineCap::Round, ..Stroke::default() };
    let wide = Stroke { width: 9.0 * scale, ..thin.clone() };
    for (i, [x, y]) in hem.iter().enumerate() {
        let long = b.height() * [0.42, 0.26, 0.5, 0.33][i % 4];
        let to_middle = (b.left() + b.width() / 2.0 - x) * 0.16;
        let mut fold = PathBuilder::new();
        fold.move_to(*x, *y);
        fold.quad_to(*x, y - long * 0.6, x + to_middle, y - long);
        if let Some(fold) = fold.finish() {
            let aside = Transform::from_translate(3.5 * scale, 0.0);
            body.stroke_path(&fold, &color(SHADE, 150), &wide, aside, Some(&inside));
            body.stroke_path(&fold, &color([150, 155, 190], 255), &thin, as_it_is, Some(&inside));
        }
    }
    let edge = Stroke { width: 5.0 * scale, line_join: LineJoin::Round, ..Stroke::default() };
    body.stroke_path(&sheet, &color(LINE, 255), &edge, as_it_is, None);

    let Some(face) = face else { return };
    for eye in eyes {
        let [l, t, w, h] = eye.map(|x| x as f32);
        // A bit bigger than the eye, but never a slit.
        let (rx, ry) = (w * 0.5 + high * 0.02, (h * 0.5).max(w * 0.36) + high * 0.02);
        let (x, y) = (l + w / 2.0, t + h / 2.0);
        let oval = |rx: f32, ry: f32| {
            PathBuilder::from_oval(Rect::from_xywh(x - rx, y - ry, rx * 2.0, ry * 2.0)?)?.transform(face)
        };
        let (Some(hole), Some(eye)) = (oval(rx, ry), oval(w * 0.53, h * 0.53)) else { continue };
        let Some(mut mask) = Mask::new(width, height) else { continue };
        mask.fill_path(&hole, FillRule::Winding, true, as_it_is);
        body.draw_pixmap(0, 0, below.as_ref(), &PixmapPaint::default(), as_it_is, Some(&mask));
        // It's dark below a sheet, so you only see the eye.
        let mut ring = PathBuilder::new();
        ring.push_path(&hole);
        ring.push_path(&eye);
        if let Some(ring) = ring.finish() {
            body.fill_path(&ring, &color(LINE, 235), FillRule::EvenOdd, as_it_is, Some(&mask));
        }
        body.stroke_path(&hole, &color(LINE, 255), &thin, as_it_is, None);
    }
}

fn color(rgb: [u8; 3], solid: u8) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], solid);
    paint
}

/// The sheet, and where its folds begin.
fn outline(body: &Pixmap, high: f32) -> Option<(Path, Vec<[f32; 2]>)> {
    let (width, height) = (body.width() as usize, body.height() as usize);
    let pixels = body.pixels();
    let is_there = |x: usize, y: usize| pixels[y * width + x].alpha() > 100;
    let mut tops: Vec<[f32; 2]> = Vec::new();
    let mut lowest = 0;
    for x in 0..width {
        let Some(top) = (0..height).find(|y| is_there(x, *y)) else { continue };
        tops.push([x as f32, top as f32]);
        lowest = lowest.max((top..height).rev().find(|y| is_there(x, *y)).unwrap_or(top));
    }
    let (first, last) = (tops.first()?[0], tops.last()?[0]);
    let mine = lowest as f32 - tops.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    if last - first < 4.0 || mine < 4.0 {
        return None;
    }
    // Cloth is tight between the highest points, and hangs down a bit between them.
    let mut hull: Vec<[f32; 2]> = Vec::new();
    for p in &tops {
        while let [.., a, b] = hull[..] {
            if (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0.0 {
                break;
            }
            hull.pop();
        }
        hull.push(*p);
    }
    let on_hull = |x: f32| {
        let i = hull.partition_point(|p| p[0] < x).clamp(1, hull.len() - 1);
        let (a, b) = (hull[i - 1], hull[i]);
        let t = ((x - a[0]) / (b[0] - a[0]).max(1e-3)).clamp(0.0, 1.0);
        let sags = (b[0] - a[0]).abs() * 0.07 * 4.0 * t * (1.0 - t);
        a[1] + (b[1] - a[1]) * t + sags
    };
    let hem = lowest as f32 - (mine * 0.11).min(high * 0.1);
    let more = high * 0.022;
    let (left, right) = (first - more * 1.5, last + more * 1.5);
    let steps = 16;
    // Each point is the middle of a few, so there are no corners.
    let soft = (right - left) * 0.045;
    let top = |x: f32| {
        let around = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|d| on_hull((x + d * soft).clamp(first, last)));
        let middle = around.iter().sum::<f32>() / 5.0;
        // It doesn't cut into what's below it.
        middle.min(on_hull(x.clamp(first, last)) + more * 0.5) - more
    };
    let mut points: Vec<[f32; 2]> = Vec::new();
    for i in 0..=steps {
        let x = left + (right - left) * i as f32 / steps as f32;
        points.push([x, top(x).min(hem - high * 0.03)]);
    }
    // Round shoulders.
    let drop = high * 0.035;
    points[0][1] += drop;
    points[steps][1] += drop;
    let mut path = PathBuilder::new();
    let flare = (right - left) * 0.025 + high * 0.012;
    path.move_to(left - flare, hem);
    path.quad_to(left, (hem + points[0][1]) / 2.0, points[0][0], points[0][1]);
    // A smooth curve through all points.
    for i in 0..steps {
        let at = |i: isize| points[i.clamp(0, steps as isize) as usize];
        let i = i as isize;
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let toward = |a: [f32; 2], b: [f32; 2], c: [f32; 2], sign: f32| {
            Point::from_xy(b[0] + (c[0] - a[0]) / 6.0 * sign, b[1] + (c[1] - a[1]) / 6.0 * sign)
        };
        let (c1, c2) = (toward(p0, p1, p2, 1.0), toward(p1, p2, p3, -1.0));
        path.cubic_to(c1.x, c1.y, c2.x, c2.y, p2[0], p2[1]);
    }
    path.quad_to(right, (hem + points[steps][1]) / 2.0, right + flare, hem);
    let waves = (((right - left) / (high * 0.17)).round() as usize).clamp(4, 9);
    let (from, to) = (right + flare, left - flare);
    let mut folds = Vec::new();
    for i in 0..waves {
        let x = |part: f32| from + (to - from) * (i as f32 + part) / waves as f32;
        let deep = high * if i % 2 == 0 { 0.05 } else { 0.035 };
        path.quad_to(x(0.5), hem + deep, x(1.0), hem);
        if i + 1 < waves {
            folds.push([x(1.0), hem]);
        }
    }
    path.close();
    Some((path.finish()?, folds))
}
