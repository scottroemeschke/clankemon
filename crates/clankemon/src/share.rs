//! A picture of one of yours on a dark card with its name, to show to others.

use std::borrow::Cow;

use anyhow::{Context as _, Result};
use clankemon_svg::{
    Pixmap,
    skia::{
        Color, FillRule, GradientStop, Paint, Path, PathBuilder, PixmapPaint, Point, RadialGradient, Rect,
        SpreadMode, Transform,
    },
};

use crate::{
    fonts::{FIGTREE, LILITA},
    pictures::{Subject, paint},
};

const WIDE: f32 = 720.0;
const HIGH: f32 = 820.0;
/// The square in which it stands.
const ROOM: f32 = 540.0;
const TOP: f32 = 70.0;
/// For a name of your own with letters that our fonts don't have. On a Mac, one file has every weight.
#[cfg(not(target_os = "macos"))]
const FONTS: [&str; 2] = ["seguisb.ttf", "segoeui.ttf"];
#[cfg(target_os = "macos")]
const FONTS: [&str; 2] = ["SFNS.ttf", "Supplemental/Arial Bold.ttf"];
const WEIGHT: f32 = 600.0;

/// Only the picture, as a PNG that you can see through.
pub fn alone(subject: &Subject) -> Result<Vec<u8>> {
    paint(subject, 1024)?.encode_png().context("can't make a PNG")
}

/// With its name, and `line` below it, as a PNG.
pub fn card(subject: &Subject, name: &str, line: &str) -> Result<Vec<u8>> {
    let mut card = Pixmap::new(WIDE as u32, HIGH as u32).context("the card has no size")?;
    let whole = Rect::from_xywh(0.0, 0.0, WIDE, HIGH).context("the card has no size")?;
    let mut color = Paint::default();
    color.set_color_rgba8(0x19, 0x1c, 0x28, 255);
    card.fill_rect(whole, &color, Transform::identity(), None);

    let middle = Point::from_xy(WIDE / 2.0, TOP + ROOM / 2.0);
    let light = |opacity: f32| Color::from_rgba(0.56, 0.59, 0.78, opacity);
    let stops = [(0.0, 0.3), (1.0, 0.0)].map(|(at, opacity)| {
        light(opacity)
            .map(|color| GradientStop::new(at, color))
            .unwrap_or(GradientStop::new(at, Color::BLACK))
    });
    let shader = RadialGradient::new(
        middle,
        0.0,
        middle,
        ROOM * 0.7,
        stops.into(),
        SpreadMode::Pad,
        Transform::identity(),
    );
    if let Some(shader) = shader {
        card.fill_rect(whole, &Paint { shader, ..Paint::default() }, Transform::identity(), None);
    }

    let picture = paint(subject, ROOM as u32)?;
    let left = (WIDE - picture.width() as f32) / 2.0;
    let top = TOP + ROOM - picture.height() as f32;
    let paint = PixmapPaint::default();
    card.draw_pixmap(left as i32, top as i32, picture.as_ref(), &paint, Transform::identity(), None);

    let has_all = |file: &[u8], text: &str| {
        let face = ttf_parser::Face::parse(file, 0);
        face.is_ok_and(|face| text.chars().all(|letter| face.glyph_index(letter).is_some()))
    };
    let system = || FONTS.iter().find_map(|name| std::fs::read(fonts()?.join(name)).ok());
    let font_for = |text: &str, ours: &'static [u8]| match has_all(ours, text) {
        true => Cow::Borrowed(ours),
        false => system().map_or(Cow::Borrowed(ours), Cow::Owned),
    };
    for (text, size, y, [r, g, b], ours) in [
        (name, 62.0, 700.0, [0xec, 0xee, 0xf8], LILITA),
        (line, 28.0, 748.0, [0xc4, 0xc9, 0xe0], FIGTREE),
        ("Clankemon", 20.0, 792.0, [0x91, 0x97, 0xb3], FIGTREE),
    ] {
        let font = font_for(text, ours);
        // Without a font, the picture alone is still nice.
        let Ok(mut face) = ttf_parser::Face::parse(&font, 0) else { continue };
        // Only a file with every weight knows this.
        _ = face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), WEIGHT);
        let Some((path, width)) = letters(&face, text, size) else { continue };
        // A long name of your own gets smaller.
        let fits = ((WIDE - 80.0) / width).min(1.0);
        let place = Transform::from_translate((WIDE - width * fits) / 2.0, y).pre_scale(fits, fits);
        let mut color = Paint { anti_alias: true, ..Paint::default() };
        color.set_color_rgba8(r, g, b, 255);
        card.fill_path(&path, &color, FillRule::Winding, place, None);
    }
    card.encode_png().context("can't make a PNG")
}

fn fonts() -> Option<std::path::PathBuf> {
    if cfg!(target_os = "macos") {
        return Some("/System/Library/Fonts".into());
    }
    Some(std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts"))
}

/// The outlines of a text that starts at 0, and how wide it is.
fn letters(face: &ttf_parser::Face, text: &str, size: f32) -> Option<(Path, f32)> {
    struct Outline {
        path: PathBuilder,
        scale: f32,
        x: f32,
    }
    impl Outline {
        fn at(&self, x: f32, y: f32) -> (f32, f32) {
            (self.x + x * self.scale, -y * self.scale)
        }
    }
    impl ttf_parser::OutlineBuilder for Outline {
        fn move_to(&mut self, x: f32, y: f32) {
            let (x, y) = self.at(x, y);
            self.path.move_to(x, y);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            let (x, y) = self.at(x, y);
            self.path.line_to(x, y);
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            let ((x1, y1), (x, y)) = (self.at(x1, y1), self.at(x, y));
            self.path.quad_to(x1, y1, x, y);
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            let ((x1, y1), (x2, y2), (x, y)) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
            self.path.cubic_to(x1, y1, x2, y2, x, y);
        }
        fn close(&mut self) {
            self.path.close();
        }
    }
    let scale = size / f32::from(face.units_per_em());
    let mut outline = Outline { path: PathBuilder::new(), scale, x: 0.0 };
    for letter in text.chars() {
        let glyph = face.glyph_index(letter).unwrap_or_default();
        face.outline_glyph(glyph, &mut outline);
        outline.x += f32::from(face.glyph_hor_advance(glyph).unwrap_or_default()) * scale;
    }
    let width = outline.x;
    Some((outline.path.finish()?, width))
}

#[cfg(test)]
mod tests {
    use clankemon_art::{Form, looks::Look};

    use super::*;

    #[test]
    fn it_stands_on_a_card() {
        let subject = Subject::Clankemon { kind: "tugg".into(), form: Form::Grown, look: Look::default() };
        let png = card(&subject, "Its name", "No. 0001").unwrap();
        let card = Pixmap::decode_png(&png).unwrap();
        assert_eq!((card.width(), card.height()), (WIDE as u32, HIGH as u32));
        let corner = card.pixel(2, 2).unwrap();
        assert_eq!((corner.red(), corner.green(), corner.blue()), (0x19, 0x1c, 0x28));
        let is_filled = |y: u32| (0..WIDE as u32).any(|x| card.pixel(x, y).unwrap().red() > 0x60);
        assert!(is_filled((TOP + ROOM) as u32 - 20), "its feet are at the bottom");
    }
}
