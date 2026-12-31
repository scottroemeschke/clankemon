//! Still pictures of clankemon and eggs, for the windows. They're drawn in the background and kept.

use std::{collections::HashMap, sync::Arc};

use anyhow::Result;
use clankemon_art::{
    Form, Move, Pack,
    looks::{Look, holo},
};
use clankemon_core::Creature;
use clankemon_svg::{Drawing, Pixmap};
use gpui::{AppContext as _, Context, RenderImage};

use crate::{actor, look, names, picture};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Subject {
    Clankemon {
        kind: String,
        form: Form,
        look: Look,
    },
    /// Only its black shape.
    Shape {
        kind: String,
        form: Form,
    },
    Egg {
        svg: Arc<str>,
        /// It waits.
        is_pale: bool,
    },
}

impl Subject {
    /// For the log.
    fn name(&self) -> &str {
        match self {
            Self::Clankemon { kind, .. } | Self::Shape { kind, .. } => kind,
            Self::Egg { .. } => "an egg",
        }
    }

    pub fn of(it: &Creature) -> Self {
        Self::Clankemon { kind: it.species.to_string(), form: names::form(it.look()), look: names::look(it) }
    }
}

type Picture = Arc<RenderImage>;

pub struct Pictures {
    known: HashMap<(Subject, u32), Option<Picture>>,
    /// The light behind somebody, and behind a black shape.
    pub light: Picture,
    pub shape_light: Picture,
    pub rainbow: Picture,
    /// The color of somebody, and a light in it.
    glows: HashMap<Subject, (u32, Picture)>,
}

impl Default for Pictures {
    fn default() -> Self {
        Self {
            known: HashMap::new(),
            light: picture::soft_light(0x8f96c8),
            shape_light: picture::soft_light(0xb9bfe6),
            rainbow: picture::rainbow(&look::RAINBOW),
            glows: HashMap::new(),
        }
    }
}

impl Pictures {
    /// The strongest color of somebody, and a light in it, for the place where it stands.
    pub fn glow(&mut self, subject: &Subject) -> (u32, Picture) {
        self.glows
            .entry(subject.clone())
            .or_insert_with(|| {
                let drawing = match subject {
                    Subject::Clankemon { kind, form, look } => {
                        actor::dressed(kind, *form, Move::Idle, look).and_then(|it| it.drawing()).ok()
                    }
                    _ => None,
                };
                let color = drawing.map_or(look::VIOLET, |drawing| {
                    let [r, g, b] = clankemon_art::signs::color_of(&drawing).0;
                    u32::from_be_bytes([0, r, g, b])
                });
                (color, picture::soft_light(color))
            })
            .clone()
    }

    /// Fits into a square with this many real pixels. If there's nothing yet, it's drawn, and then the view is
    /// told about it.
    pub fn get<V: 'static>(
        &mut self,
        subject: Subject,
        size: u32,
        mine: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) -> Option<Picture> {
        let key = (subject, size);
        if let Some(known) = self.known.get(&key) {
            return known.clone();
        }
        self.known.insert(key.clone(), None);
        cx.spawn(async move |view, cx| {
            let subject = key.0.clone();
            match cx.background_spawn(async move { draw(&subject, size) }).await {
                Ok(picture) => {
                    _ = view.update(cx, |view, cx| {
                        mine(view).known.insert(key, Some(picture));
                        cx.notify();
                    });
                }
                Err(error) => crate::log::failed("draw", format_args!("can't draw {}", key.0.name()), &error),
            }
        })
        .detach();
        None
    }
}

fn draw(subject: &Subject, size: u32) -> Result<Picture> {
    Ok(picture::to_image(&paint(subject, size)?))
}

/// The same, for a picture that leaves the window.
pub fn paint(subject: &Subject, size: u32) -> Result<Pixmap> {
    let pack = Pack::get();
    let drawing = match subject {
        Subject::Clankemon { kind, form, look } => {
            actor::dressed(kind, *form, Move::Idle, look)?.drawing()?
        }
        Subject::Shape { kind, form } => pack.drawing(kind, *form, Move::Idle)?,
        Subject::Egg { svg, .. } => Drawing::parse(svg)?,
    };
    // These two have a light around them.
    let has_light = matches!(subject, Subject::Clankemon { look, .. }
        if look.traits.iter().any(|t| ["glowing", "mad"].contains(&t.as_str())));
    let mut canvas = fitted(&drawing, size, has_light);
    if has_light {
        fade_out(&mut canvas);
    }
    if matches!(subject, Subject::Clankemon { look, .. } if look.is_holo) {
        holo::shine(&mut canvas, 0.15, 0.8, 1.0);
    }
    if let Subject::Shape { .. } = subject {
        for p in canvas.data_mut().as_chunks_mut::<4>().0 {
            // Not quite black, so that it isn't a hole.
            let a = p[3] as u32;
            *p = [(7 * a / 255) as u8, (8 * a / 255) as u8, (14 * a / 255) as u8, p[3]];
        }
    }
    if let Subject::Egg { is_pale: true, .. } = subject {
        for p in canvas.data_mut().as_chunks_mut::<4>().0 {
            let [r, g, b, a] = p.map(f32::from);
            let gray = 0.3 * r + 0.6 * g + 0.1 * b;
            // Each color already contains its opacity.
            let pale = |c: f32| ((gray + (c - gray) * 0.08) * 0.45 + a * 0.5).min(a) as u8;
            *p = [pale(r), pale(g), pale(b), a as u8];
        }
    }
    Ok(canvas)
}

/// A light that's cut off at the edge would look like a square.
fn fade_out(canvas: &mut Pixmap) {
    let (width, height) = (canvas.width() as f32, canvas.height() as f32);
    let half = width.max(height) / 2.0;
    for (i, p) in canvas.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as f32 % width, (i as f32 / width).floor());
        let away = ((x - width / 2.0)
            .abs()
            .max((y - height / 2.0).abs())
            .max((x - width / 2.0).hypot(y - height / 2.0) * 0.9))
            / half;
        // Only the light is this thin, and the clankemon itself isn't.
        if p[3] < 200 {
            let stays = ((1.0 - away) / 0.45).clamp(0.0, 1.0);
            *p = p.map(|c| (c as f32 * stays) as u8);
        }
    }
}

/// Without the empty room around it, which it only needs to move. A light around it may be cut off.
fn fitted(drawing: &Drawing, size: u32, has_light: bool) -> Pixmap {
    const SMALL: u32 = 100;
    let least = if has_light { 200 } else { 25 };
    let mut player = drawing.player(SMALL);
    let small = player.draw(0.4);
    let (width, height) = (small.width(), small.height());
    let solid = |x: u32, y: u32| small.pixel(x, y).is_some_and(|p| p.alpha() > least);
    let columns: Vec<_> = (0..width).filter(|x| (0..height).any(|y| solid(*x, y))).collect();
    let rows: Vec<_> = (0..height).filter(|y| (0..width).any(|x| solid(x, *y))).collect();
    let (Some((left, right)), Some((top, bottom))) =
        (columns.first().zip(columns.last()), rows.first().zip(rows.last()))
    else {
        return small.clone();
    };
    // One small pixel more on each side, because the small one isn't exact.
    let (left, top) = (left.saturating_sub(1), top.saturating_sub(1));
    let (right, bottom) = ((right + 2).min(width), (bottom + 2).min(height));
    let scale = size as f32 / (right - left).max(bottom - top) as f32;
    let mut player = drawing.player((SMALL as f32 * scale).round().max(1.0) as u32);
    let large = player.draw(0.4);
    let at = |small: u32| (small as f32 * scale).round() as u32;
    let mut cut = Pixmap::new(at(right - left).max(1), at(bottom - top).max(1)).expect("it isn't empty");
    let row = cut.width() as usize * 4;
    for (y, line) in cut.data_mut().chunks_exact_mut(row).enumerate() {
        for (x, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if let Some(p) = large.pixel(at(left) + x as u32, at(top) + y as u32) {
                *pixel = [p.red(), p.green(), p.blue(), p.alpha()];
            }
        }
    }
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_empty_around_it() {
        let drawing = Drawing::parse(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 200"><rect x="100" y="80" width="100" height="50" fill="#f00"/></svg>"##,
        )
        .unwrap();
        let cut = fitted(&drawing, 300, false);
        assert!((295..=300).contains(&cut.width()), "{}", cut.width());
        assert!((140..=175).contains(&cut.height()), "{}", cut.height());
        assert_eq!(cut.pixel(150, cut.height() / 2).unwrap().red(), 255);
    }
}
