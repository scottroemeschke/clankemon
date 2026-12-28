//! Shows how a clankemon grows up, moment by moment, in one picture.
//! cargo run -p clankemon-art --example grow -- fulgo last out.png

use anyhow::{Context as _, Result};
use clankemon_art::{Form, GROUND, Growing, Move, Pack, egg::colors_of, grow::Standing};
use clankemon_svg::{
    Pixmap,
    skia::{Color, PixmapPaint, Transform},
};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [kind, form, out] = &args[..] else { anyhow::bail!("grow <clankemon> <grown|last> <out.png>") };
    let (old, new) = match form.as_str() {
        "last" => (Form::Grown, Form::Last),
        _ => (Form::Baby, Form::Grown),
    };
    let pack = Pack::get();
    let scale = 210.0 / 330.0;
    let standing = |form| -> Result<Standing> {
        let frame = pack.frame(kind, form)?;
        let picture =
            pack.drawing(kind, form, Move::Idle)?.player((frame[2] * scale) as u32).draw(0.0).clone();
        let feet = (frame[2] * scale / 2.0, (GROUND - frame[1]) * scale);
        let top = picture.pixels().iter().position(|p| p.alpha() > 100).unwrap_or(0) as u32 / picture.width();
        Ok(Standing { picture, feet, head: feet.1 - top as f32 })
    };
    let colors = colors_of(&pack.drawing(kind, new, Move::Idle)?).map(|c| c.0);
    let categories = clankemon_core::Category::all();
    let element = pack.kinds(&categories)?.into_iter().find(|k| k.id == *kind).context("nobody")?.element;
    let growing = Growing::new(
        standing(old)?,
        standing(new)?,
        colors,
        &element,
        new == Form::Last,
        clankemon_art::grow::Plan::PLAIN,
    );

    let (width, height) = growing.size();
    let (columns, rows) = (6, 4);
    let mut sheet = Pixmap::new(width * columns, height * rows).context("too big")?;
    sheet.fill(Color::from_rgba8(70, 84, 120, 255));
    let start = std::time::Instant::now();
    for i in 0..columns * rows {
        let picture = growing.draw(growing.seconds() * i as f32 / (columns * rows - 1) as f32);
        let (x, y) = ((i % columns * width) as i32, (i / columns * height) as i32);
        sheet.draw_pixmap(x, y, picture.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    println!("{width} × {height}, {:.1} ms for each picture", start.elapsed().as_secs_f32() * 1000.0 / 24.0);
    sheet.save_png(out)?;
    Ok(())
}
