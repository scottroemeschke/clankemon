//! One movement as a strip of moments, drawn by the same player as in the program.

use std::{
    fs,
    io::{BufWriter, Write as _, stdout},
    path::Path,
};

use anyhow::{Context as _, Result, ensure};
use clankemon_svg::{
    Drawing, Pixmap,
    skia::{Color, Paint, PixmapPaint, Rect, Transform},
};

use super::{FORMS, rig::Rig, svg::moving};

const COLUMNS: u32 = 8;
const GAP: u32 = 6;

/// From left to right, and then the next row. The bar below each one is how far the movement is. `rest` is how many, and
/// then from when to when in seconds.
pub fn film(folder: &Path, which: &str, out: &str, rest: &[&str]) -> Result<()> {
    let (form, movement) = which.split_once(':').context("such as grown:idle")?;
    let read = |name: String| fs::read_to_string(folder.join(&name)).context(name);
    let svg = moving(&read(format!("{form}.svg"))?, &read(format!("{form}-{movement}.css"))?);
    let drawing = Drawing::parse(&svg)?;
    let all = if movement == "celebrating" { 2.4 } else { longest(&svg) };
    let numbers: Vec<f32> = rest.iter().map(|x| x.parse()).collect::<Result<_, _>>()?;
    let many = numbers.first().map_or(24, |x| *x as u32).clamp(1, 64);
    let (from, to) = (numbers.get(1).copied().unwrap_or(0.0), numbers.get(2).copied().unwrap_or(all));
    ensure!(to > from, "it has to end after it starts");
    let wide = if many <= COLUMNS { 1600 / many - GAP } else { 1600 / COLUMNS - GAP };
    let mut player = drawing.player(wide);
    let high = player.draw(0.0).height();
    let columns = many.min(COLUMNS);
    let (cell_wide, cell_high) = (wide + GAP, high + GAP + 6);
    let size = (columns * cell_wide + GAP, many.div_ceil(columns) * cell_high + GAP);
    let mut page = Pixmap::new(size.0, size.1).context("it has no size")?;
    page.fill(Color::from_rgba8(0x11, 0x13, 0x1b, 255));
    let paint = |hex: [u8; 3]| {
        let mut paint = Paint::default();
        paint.set_color_rgba8(hex[0], hex[1], hex[2], 255);
        paint
    };
    let mut times = Vec::new();
    for i in 0..many {
        let at = from + (to - from) * i as f32 / many as f32;
        times.push(format!("{at:.2}"));
        let (x, y) = (GAP + i % columns * cell_wide, GAP + i / columns * cell_high);
        let mut fill = |[x, y, w, h]: [f32; 4], hex| {
            if let Some(it) = Rect::from_xywh(x, y, w, h) {
                page.fill_rect(it, &paint(hex), Transform::identity(), None);
            }
        };
        fill([x as f32, y as f32, wide as f32, high as f32], [0x1d, 0x1f, 0x2b]);
        fill(
            [x as f32, (y + high) as f32, wide as f32 * (at / all).clamp(0.01, 1.0), 4.0],
            [0x8b, 0x7d, 0xfa],
        );
        let picture = player.draw(at);
        page.draw_pixmap(
            x as i32,
            y as i32,
            picture.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    fs::write(out, page.encode_png()?)?;
    println!("{which}, {all} s. Moments: {}", times.join(" "));
    for warning in drawing.warnings() {
        println!("Warning: {warning}");
    }
    let jumps = drawing.jumps();
    if movement != "celebrating" && !jumps.is_empty() {
        println!("These jump when the loop starts again: {}", jumps.join(", "));
    }
    Ok(())
}

/// Two versions of a creature side by side, all three forms below each other, one movement after the other. It writes raw
/// RGBA frames, for ffmpeg. `show` is such as `celebrating:6`, with how many seconds.
pub fn reel(before: &Path, after: &Path, show: &[&str]) -> Result<()> {
    const WIDE: u32 = 540;
    const HIGH: u32 = 460;
    const TOP: u32 = 100;
    const GROUND: f32 = 445.0;
    let mut out = BufWriter::new(stdout().lock());
    let rigs = [Rig::of(before)?, Rig::of(after)?];
    for part in show {
        let (movement, seconds) = part.split_once(':').context("such as idle:8")?;
        let mut all = Vec::new();
        for (row, form) in (0..).zip(FORMS) {
            let boxes = [rigs[0].form(form)?.frame, rigs[1].form(form)?.frame].map(|it| it.map(|x| x as f32));
            let fits = |[_, _, w, h]: [f32; 4]| ((WIDE - 24) as f32 / w).min((HIGH - 24) as f32 / h);
            let scale = fits(boxes[0]).min(fits(boxes[1]));
            for (column, folder) in (0..).zip([before, after]) {
                let [_, y, w, _] = boxes[column as usize];
                let svg = fs::read_to_string(folder.join(format!("{form}.svg")))?;
                let css = fs::read_to_string(folder.join(format!("{form}-{movement}.css")));
                let css = css.or_else(|_| fs::read_to_string(folder.join(format!("{form}-idle.css"))))?;
                let svg = moving(&svg, &css);
                let wide = (w * scale).round() as u32;
                let left = column * WIDE + (WIDE - wide.min(WIDE)) / 2;
                let below = ((GROUND - y) * scale).round() as i32;
                let top = (TOP + (row + 1) * HIGH) as i32 - 30 - below;
                all.push((Drawing::parse(&svg)?.player(wide), left as i32, top));
            }
        }
        let mut page = Pixmap::new(2 * WIDE, TOP + 3 * HIGH).context("it has no size")?;
        for frame in 0..(seconds.parse::<f32>()? * 30.0) as u32 {
            let time = frame as f32 / 30.0;
            // It happens once, so it rests before it does it again.
            let time = if movement == "celebrating" { (time % 3.0 - 0.4).clamp(0.0, 2.39) } else { time };
            page.fill(Color::from_rgba8(0x1d, 0x1f, 0x2b, 255));
            for (player, x, y) in &mut all {
                let picture = player.draw(time);
                page.draw_pixmap(
                    *x,
                    *y,
                    picture.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
            out.write_all(page.data())?;
        }
    }
    Ok(())
}

/// Parts can have their own time. The whole movement is as long as most of them take.
fn longest(svg: &str) -> f32 {
    let times = crate::text::pattern!(r"animation:[\w-]+ ([\d.]+)s").captures_iter(svg);
    times.filter_map(|it| it[1].parse::<f32>().ok()).fold(0.0, f32::max).max(0.1)
}
