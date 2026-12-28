//! Where a hat, glasses or a scarf belong on each drawing.
//!
//! The drawings mark three points. How big the head is, we measure once with `examples/places.rs`, because
//! that takes too long while the program starts.

use std::{collections::BTreeMap, sync::LazyLock};

use anyhow::{Context as _, Result};
use resvg::{
    tiny_skia::Rect,
    usvg::{self, Node, Tree},
};
use serde::{Deserialize, Serialize};

use crate::Form;

/// Everything is in the coordinates of the part that the marked point is in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Places {
    /// The top of the head, where a hat sits.
    pub head: [f32; 2],
    /// Between the eyes.
    pub face: [f32; 2],
    /// The biggest shape of the head, without ears and horns: left, top, width, height.
    pub skull: [f32; 4],
    /// Both eyes together.
    pub eyes: [f32; 4],
    /// The whole clankemon, on its sheet: left, top and right.
    pub body: [f32; 3],
}

static ALL: LazyLock<BTreeMap<String, Places>> =
    LazyLock::new(|| toml::from_str(include_str!("../../data/places.toml")).expect("a test reads this file"));

impl Places {
    /// Some measured heads are too wide, because hair or a hood belongs to them.
    pub fn head_width(&self) -> f32 {
        let eyes = self.eyes_width();
        self.skull[2].clamp(eyes * 1.15, eyes * 2.2)
    }

    pub fn eyes_width(&self) -> f32 {
        self.eyes[2].min(self.skull[2] * 0.95)
    }

    /// Below the face, in the middle.
    pub fn chin(&self) -> [f32; 2] {
        let bottom = self.skull[1] + self.skull[3];
        let near = self.face[1] + self.head_width() * 0.62;
        [(self.skull[0] + self.skull[2] / 2.0 + self.face[0]) / 2.0, bottom.min(near)]
    }

    pub fn of(id: &str, form: Form) -> Result<Self> {
        ALL.get(&format!("{id}-{}", form.file())).copied().with_context(|| {
            format!("nobody measured the head of {id}. Run `cargo run -p clankemon-art --example places`")
        })
    }
}

/// Measures one drawing.
pub fn measure(svg: &str, form: Form) -> Result<Places> {
    let form = form.file();
    let [head, face] = ["head", "face"].map(|place| marked(svg, &format!("{form}-place-{place}")));
    let ((head, part), (face, _)) = (head?, face?);
    let tree = Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default())?;
    let part = tree.node_by_id(&part).with_context(|| format!("#{part} is empty"))?;
    let to_part = part.abs_transform().invert().context("the head has no size")?;

    let shapes = |node: &Node| {
        let mut shapes = Vec::new();
        collect(node, &mut shapes);
        shapes.into_iter().filter_map(|r| r.transform(to_part)).collect::<Vec<_>>()
    };
    let is_around =
        |r: &Rect| (r.left()..=r.right()).contains(&face[0]) && (r.top()..=r.bottom()).contains(&face[1]);
    let area = |r: &Rect| r.width() * r.height();
    let heads = shapes(part).into_iter().filter(is_around);
    let skull = heads.max_by(|a, b| area(a).total_cmp(&area(b)));
    let eyes = ["eyes-open", "eyes-closed", "eyes"].iter().find_map(|eyes| {
        let eyes = shapes(tree.node_by_id(&format!("{form}-{eyes}"))?);
        eyes.into_iter().reduce(|a, b| {
            let (left, top) = (a.left().min(b.left()), a.top().min(b.top()));
            Rect::from_ltrb(left, top, a.right().max(b.right()), a.bottom().max(b.bottom())).unwrap_or(a)
        })
    });
    // A few heads are only made of parts that are cut to size, and a few eyes have other names.
    let around_face = |width: f32, height: f32| {
        Rect::from_xywh(face[0] - width / 2.0, face[1] - height / 2.0, width, height)
    };
    let deep = (face[1] - head[1]).abs().max(10.0);
    let skull = skull.or_else(|| match eyes {
        Some(eyes) => around_face(eyes.width() * 1.6, eyes.width() * 1.4),
        None => around_face(deep * 2.4, deep * 2.0),
    });
    let skull = skull.context("its head has no size")?;
    let eyes = eyes.or_else(|| around_face(skull.width() * 0.5, skull.width() * 0.2));
    let eyes = eyes.context("its eyes have no size")?;
    let numbers = |r: Rect| [r.left(), r.top(), r.width(), r.height()].map(|x| (x * 10.0).round() / 10.0);
    Ok(Places { head, face, skull: numbers(skull), eyes: numbers(eyes), body: body(svg)? })
}

/// Where you see something of it.
fn body(svg: &str) -> Result<[f32; 3]> {
    let drawing = clankemon_svg::Drawing::parse(svg)?;
    let view =
        svg.split("viewBox=\"").nth(1).and_then(|v| v.split('"').next()).context("it has no viewBox")?;
    let view: Vec<f32> = view.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    let (left, top, scale) = (view[0], view[1], view[2] / 300.0);
    let mut player = drawing.player(300);
    let picture = player.draw(0.0);
    let solid = picture.pixels().iter().enumerate().filter(|(_, p)| p.alpha() > 100);
    let points = solid.map(|(i, _)| [i as u32 % picture.width(), i as u32 / picture.width()]);
    let [x0, y0, x1] =
        points.fold([u32::MAX, u32::MAX, 0], |[a, b, c], [x, y]| [a.min(x), b.min(y), c.max(x)]);
    let [x0, y0, x1] = [x0, y0, x1].map(|x| x as f32 * scale);
    Ok([left + x0, top + y0, left + x1].map(f32::round))
}

/// The point, and the name of the closest part with a name around it.
fn marked(svg: &str, id: &str) -> Result<([f32; 2], String)> {
    let document = roxmltree::Document::parse(svg)?;
    let point = document
        .descendants()
        .find(|n| n.attribute("id") == Some(id))
        .with_context(|| format!("no #{id}"))?;
    let number = |name| point.attribute(name).and_then(|x| x.parse().ok()).unwrap_or(0.0);
    let part = point
        .ancestors()
        .skip(1)
        .find_map(|n| n.attribute("id"))
        .with_context(|| format!("#{id} is alone"))?;
    Ok(([number("cx"), number("cy")], part.into()))
}

/// All shapes and lines. What's cut to the size of another one is left out, because it's really smaller.
fn collect(node: &Node, shapes: &mut Vec<Rect>) {
    match node {
        Node::Group(group) if group.clip_path().is_some() => {}
        Node::Group(group) => group.children().iter().for_each(|child| collect(child, shapes)),
        Node::Path(path) => shapes.extend(path.abs_bounding_box()),
        _ => {}
    }
}
