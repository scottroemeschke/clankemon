//! Shows the signs above some clankemon, on light and on dark: `cargo run -p clankemon-art --example signs -- out.png
//! tugg knox …`. It uses the same place as the program.

use anyhow::Result;
use clankemon_art::{
    Form, GROUND, Move, Pack,
    signs::{self, Sign},
};
use clankemon_svg::{Drawing, Pixmap, skia};

const WIDE: u32 = 190;
const HIGH: u32 = 230;

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or("signs.png".into());
    let kinds: Vec<_> = args.collect();
    let moves = [Move::NeedsYou, Move::Stuck, Move::Sleeping, Move::Celebrating];
    let forms = [Form::Baby, Form::Grown, Form::Last];
    let mut sheet = Pixmap::new(WIDE * 12, HIGH * kinds.len() as u32).unwrap();
    for (y, kind) in kinds.iter().enumerate() {
        for (x, (form, does)) in forms.iter().flat_map(|f| moves.map(|m| (*f, m))).enumerate() {
            let (left, top) = ((x as u32 * WIDE) as i32, (y as u32 * HIGH) as i32);
            let shade = if (x + y) % 2 == 0 { [244, 244, 240] } else { [28, 30, 42] };
            for py in 0..HIGH as i32 {
                for px in 0..WIDE as i32 {
                    let i = ((top + py) as u32 * sheet.width() + (left + px) as u32) as usize;
                    sheet.pixels_mut()[i] =
                        skia::ColorU8::from_rgba(shade[0], shade[1], shade[2], 255).premultiply();
                }
            }
            let pack = Pack::get();
            let drawing = pack.drawing(kind, form, does)?;
            let frame = pack.frame(kind, form)?;
            let scale = 120.0 / 330.0 * if form == Form::Last { 0.8 } else { 1.0 };
            let mut player = drawing.player((frame[2] * scale) as u32);
            let ground = top as f32 + HIGH as f32 - 12.0;
            let at = (
                left as f32 + WIDE as f32 / 2.0 - frame[2] * scale / 2.0,
                ground - (GROUND - frame[1]) * scale,
            );
            let seconds = if does == Move::Celebrating { 0.45 } else { 1.0 };
            let paint = Default::default();
            let to = skia::Transform::identity();
            sheet.draw_pixmap(at.0 as i32, at.1 as i32, player.draw(seconds).as_ref(), &paint, to, None);
            let sign = Sign::of(does).unwrap();
            let wide = 46.0;
            let color = signs::color_of(&pack.drawing(kind, form, Move::Idle)?);
            let mut mark = Drawing::parse(&sign.draw(color))?.player(wide as u32);
            let over = signs::above(&drawing, frame) * scale;
            let (sx, sy) = (left as f32 + (WIDE as f32 - wide) / 2.0, ground - over - wide);
            let when = if does == Move::Sleeping { 3.0 } else { 0.75 };
            sheet.draw_pixmap(
                sx as i32,
                sy.max(top as f32) as i32,
                mark.draw(when).as_ref(),
                &paint,
                to,
                None,
            );
        }
    }
    sheet.save_png(out)?;
    Ok(())
}
