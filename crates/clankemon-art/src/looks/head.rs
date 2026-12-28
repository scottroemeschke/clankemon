//! Only the head of a clankemon, for a place that's too small for all of it.

use anyhow::{Context as _, Result};
use clankemon_svg::{
    Drawing, Pixmap,
    skia::{PixmapPaint, Point, Transform},
};

use resvg::usvg::{self, Tree};

use super::{Dressed, Places};
use crate::Form;

/// Long horns, or a trunk, would make the face too small to see. So the icon never shows more than this many times
/// the width of the face.
const WIDEST: f32 = 1.8;
/// Tall horns say less about who it is than a beak or ears at the side, so there's less room for them.
const HIGHEST: f32 = 1.3;

/// A square picture of the head of somebody. It has a thin pale line around it, so that you
/// can also see a dark one on something dark. The drawing already has a dark line for the opposite.
pub fn icon(it: &Dressed, id: &str, form: Form, side: u32) -> Result<Pixmap> {
    let svg = only_head(&it.svg, form)?;
    let drawing = Drawing::with_skin(&svg, it.skin.clone().map(|skin| skin as _))?;
    let all = drawing.player(200).outline(0.0).context("its head is empty")?;
    // Somebody new may not be measured yet.
    let face = Places::of(id, form).and_then(|places| face(&svg, form, &places)).ok();
    let ([left, top], wide) = square(all, face);
    let edge = (side as f32 / 20.0).max(0.8);
    let scale = (side as f32 - 2.0 * edge) / wide;
    let mut player = drawing.player((drawing.size().0 * scale).round().max(1.0) as u32);
    let mut head = Pixmap::new(side, side).context("it has no size")?;
    let (x, y) = ((edge - left * scale).round() as i32, (edge - top * scale).round() as i32);
    let (paint, as_it_is) = (PixmapPaint::default(), Transform::identity());
    head.draw_pixmap(x, y, player.draw(0.0).as_ref(), &paint, as_it_is, None);
    let mut icon = pale_edge(&head, edge);
    icon.draw_pixmap(0, 0, head.as_ref(), &paint, as_it_is, None);
    Ok(icon)
}

/// The part of the drawing that the icon shows: its corner, and how wide and high it is. `all` is the head with its
/// horns and ears, from left and top to right and bottom. The face is the middle of it, and its width.
fn square([left, top, right, bottom]: [f32; 4], face: Option<([f32; 2], f32)>) -> ([f32; 2], f32) {
    let whole = (right - left).max(bottom - top);
    let most = if bottom - top > right - left { HIGHEST } else { WIDEST };
    // A few are measured wrong, and have a face of two pixels.
    let face = face.filter(|(_, wide)| *wide > whole / 6.0);
    let wide = face.map_or(whole, |(_, face)| whole.min(face * most));
    let start = |from: f32, to: f32, face: Option<f32>| match face {
        // The face is in the middle, but there's no empty room next to the head.
        Some(face) if to - from > wide => (face - wide / 2.0).clamp(from, to - wide),
        _ => (from + to - wide) / 2.0,
    };
    let [x, y] = [0, 1].map(|i| face.map(|(middle, _)| middle[i]));
    ([start(left, right, x), start(top, bottom, y)], wide)
}

/// Where its face is in the picture, and how wide.
fn face(svg: &str, form: Form, places: &Places) -> Result<([f32; 2], f32)> {
    let tree = Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default())?;
    let document = roxmltree::Document::parse(svg)?;
    let part = mark(&document, form, "face")?.ancestors().skip(1).find_map(|n| n.attribute("id"));
    let part = tree.node_by_id(part.context("its face is alone")?).context("its face is empty")?;
    let to_picture = part.abs_transform();
    let [left, top, width, height] = places.skull;
    let mut middle = Point::from_xy(left + width / 2.0, top + height / 2.0);
    to_picture.map_point(&mut middle);
    Ok(([middle.x, middle.y], places.head_width() * to_picture.get_scale().0))
}

/// Everything that's at most this far away from the picture, in nearly white.
fn pale_edge(picture: &Pixmap, wide: f32) -> Pixmap {
    let (width, height) = (picture.width() as i32, picture.height() as i32);
    let mut edge = Pixmap::new(picture.width(), picture.height()).expect("it's as big as the picture");
    let far = wide.ceil() as i32;
    let around: Vec<_> = (-far..=far)
        .flat_map(|y| (-far..=far).map(move |x| (x, y)))
        // The last pixel is only partly covered.
        .map(|(x, y)| (x, y, (wide + 0.5 - (x as f32).hypot(y as f32)).clamp(0.0, 1.0)))
        .filter(|(.., part)| *part > 0.0)
        .collect();
    for (i, p) in edge.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as i32 % width, i as i32 / width);
        let near = around.iter().filter_map(|(dx, dy, part)| {
            let (x, y) = (x + dx, y + dy);
            let is_inside = (0..width).contains(&x) && (0..height).contains(&y);
            is_inside.then(|| f32::from(picture.pixels()[(y * width + x) as usize].alpha()) * part)
        });
        let solid = near.fold(0.0, f32::max);
        *p = [solid * 0.96, solid * 0.96, solid, solid].map(|c| c as u8);
    }
    edge
}

/// The same drawing, but you only see the head, with everything that belongs to it, such as ears, horns and a hat.
pub fn only_head(svg: &str, form: Form) -> Result<String> {
    let document = roxmltree::Document::parse(svg)?;
    let [top, face] = [mark(&document, form, "head")?, mark(&document, form, "face")?];
    // In some, a cap or a hood is a part of its own, so it's the first thing around both.
    let both = || top.ancestors().filter(|n| n.has_attribute("id") && face.ancestors().any(|f| f == *n));
    let name = format!("{}-head", form.file());
    let head = both().find(|n| n.attribute("id") == Some(&*name)).or_else(|| both().next());
    let head = head.context("its head has no name")?;

    // Whatever is next to it, or next to something around it, isn't its head.
    let next_to_it = head.ancestors().filter_map(|n| n.parent()).flat_map(|parent| {
        parent.children().filter(|n| {
            let is_drawn = !matches!(n.tag_name().name(), "defs" | "style" | "clipPath" | "mask");
            n.is_element() && is_drawn && !head.ancestors().any(|around| around == *n)
        })
    });
    let mut ends: Vec<_> =
        next_to_it.map(|n| n.range().start + 1 + name_length(&svg[n.range().start + 1..])).collect();
    ends.sort_unstable();
    let mut hidden = String::with_capacity(svg.len() + ends.len() * 16);
    let mut from = 0;
    for end in ends {
        hidden += &svg[from..end];
        hidden += " display=\"none\"";
        from = end;
    }
    Ok(hidden + &svg[from..])
}

/// The drawings mark some places, such as the top of the head.
fn mark<'a>(
    document: &'a roxmltree::Document<'a>,
    form: Form,
    place: &str,
) -> Result<roxmltree::Node<'a, 'a>> {
    let id = format!("{}-place-{place}", form.file());
    let found = document.descendants().find(|n| n.attribute("id") == Some(&*id));
    found.with_context(|| format!("no #{id}"))
}

fn name_length(tag: &str) -> usize {
    tag.find(|c: char| c.is_whitespace() || matches!(c, '>' | '/')).unwrap_or(tag.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Move, Pack, looks::Look};

    #[test]
    fn everybody_has_a_head_that_fills_its_icon() {
        let (pack, mut empty) = (Pack::get(), Vec::new());
        for id in pack.ids() {
            for form in Form::ALL {
                let plain = pack.dressed(id, form, Move::Idle, &Look::default()).unwrap();
                let icon = icon(&plain, id, form, 16).unwrap_or_else(|e| panic!("{id} {form:?}: {e:#}"));
                let solid = icon.pixels().iter().filter(|p| p.alpha() > 200).count();
                if solid < 40 {
                    empty.push(format!("{id} {form:?}: {solid} of 256 pixels"));
                }
            }
        }
        assert!(empty.is_empty(), "{empty:?}");
    }

    #[test]
    fn a_face_is_never_tiny() {
        let all = [0.0, 0.0, 100.0, 300.0];
        assert_eq!(square(all, None), ([-100.0, 0.0], 300.0));
        // Long horns are cut off.
        let (at, wide) = square(all, Some(([50.0, 250.0], 80.0)));
        assert_eq!((at, wide), ([(100.0 - 80.0 * HIGHEST) / 2.0, 300.0 - 80.0 * HIGHEST], 80.0 * HIGHEST));
        // A long beak gets more room.
        let (_, wide) = square([0.0, 0.0, 300.0, 100.0], Some(([50.0, 50.0], 80.0)));
        assert_eq!(wide, 80.0 * WIDEST);
        assert_eq!(square(all, Some(([50.0, 150.0], 400.0))), ([-100.0, 0.0], 300.0));
    }
}
