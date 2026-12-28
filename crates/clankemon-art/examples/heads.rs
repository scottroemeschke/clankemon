//! Draws the heads for the icon next to the clock, on a dark and a light taskbar, each one enlarged.
//! `heads <file.png> [size of the icon] [forms, such as baby,grown] [names, such as tugg]`

use clankemon_art::{
    Form, Move, Pack,
    looks::{Look, head},
};
use clankemon_svg::{Pixmap, put, skia::Color};

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let file = args.first().ok_or_else(|| anyhow::anyhow!("it needs a file"))?;
    let side: u32 = args.get(1).map_or(Ok(16), |x| x.parse())?;
    let forms = args.get(2).map_or("grown", |x| x);
    let forms: Vec<_> = Form::ALL.into_iter().filter(|f| forms.split(',').any(|x| x == f.file())).collect();
    let mut names: Vec<_> = args.iter().skip(3).map(String::as_str).collect();
    if names.is_empty() {
        names = Pack::get().ids();
    }
    let (columns, times) = (28, 64 / side);
    let cell = side * times + 6;
    let all: Vec<_> = names.iter().flat_map(|id| forms.iter().map(move |form| (*id, *form))).collect();
    let rows = (all.len() as u32).div_ceil(columns / 2);
    let mut page = Pixmap::new(columns * cell, rows * cell).unwrap();
    for (i, (id, form)) in all.into_iter().enumerate() {
        let i = i as u32;
        let look = Look { traits: std::env::var("TRAIT").into_iter().collect(), ..Look::default() };
        let svg = Pack::get().dressed(id, form, Move::Idle, &look)?;
        let icon = match head::icon(&svg, id, form, side) {
            Ok(icon) => icon,
            Err(error) => {
                eprintln!("{id} {form:?}: {error:#}");
                continue;
            }
        };
        for (half, color) in [[28, 28, 32], [238, 238, 242]].into_iter().enumerate() {
            let mut small = Pixmap::new(side, side).unwrap();
            small.fill(Color::from_rgba8(color[0], color[1], color[2], 255));
            put(&icon, 0, 0, 1.0, &mut small);
            let mut large = Pixmap::new(cell, cell).unwrap();
            large.fill(Color::from_rgba8(color[0], color[1], color[2], 255));
            for (at, p) in large.pixels_mut().iter_mut().enumerate() {
                let (x, y) = (at as u32 % cell, at as u32 / cell);
                if let Some(from) = small.pixel(x.wrapping_sub(3) / times, y.wrapping_sub(3) / times) {
                    *p = from;
                }
            }
            let (x, y) = ((i % (columns / 2) * 2 + half as u32) * cell, i / (columns / 2) * cell);
            put(&large, x as i32, y as i32, 1.0, &mut page);
        }
    }
    page.save_png(file)?;
    Ok(())
}
