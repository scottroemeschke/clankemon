//! Draws clankemon with rare traits next to each other.
//! `looks <file.png> <traits, with commas, or -> [columns] [width] [names, such as tugg or tugg-baby]`
//! With several traits after a slash, each one gets its own picture: `looks out.png wizard/cool 3 200 tugg`.
//! A name can have its own traits instead: `looks out.png - 2 200 tugg-grown:striped kiwee-baby:dotted`.
//! `MEASURE=1` says how long they take.
//! The trait `holo` makes it one. `SHINE=0.3` moves its light, `STRONG=1` is with the mouse over it. `RISEN=0.5` is the moment when
//! it becomes one.
//! The trait `rare` stands for rare colors. `try:120:0.9:0.05` tries some: the turn, how strong and how light. After that,
//! there can be the least strength, the contrast, and one hue for everything: `try:0:1:0:0.1:1:250`.

use clankemon_art::{
    Form, Move, Pack,
    looks::{Colors, Look, holo},
};
use clankemon_core::Catalog;
use clankemon_svg::{Pixmap, put};

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [file, traits] = args.get(..2).unwrap_or_default() else {
        anyhow::bail!("it needs a file and traits")
    };
    let number = |i: usize, or: u32| args.get(i).and_then(|x| x.parse().ok()).unwrap_or(or);
    let (columns, width) = (number(2, 12), number(3, 130));
    let mut names: Vec<String> = args.iter().skip(4).cloned().collect();
    if names.is_empty() {
        let categories = Catalog::new(vec![]).categories;
        names = Pack::get().kinds(&categories)?.into_iter().map(|k| k.id).collect();
    }
    let forms = |name: &str| match name.rsplit_once('-') {
        Some((id, form)) => {
            Form::ALL.into_iter().filter(|f| f.file() == form).map(|f| (id.to_string(), f)).collect()
        }
        None => Form::ALL.map(|f| (name.to_string(), f)).to_vec(),
    };
    let mut all = Vec::new();
    for name in &names {
        let (name, traits) = name.split_once(':').unwrap_or((name, traits));
        for (id, form) in forms(name) {
            for traits in traits.split('/') {
                let traits: Vec<String> = traits.split(',').map(String::from).collect();
                let mut colors = None;
                for t in &traits {
                    if let Some(numbers) = t.strip_prefix("try:") {
                        let n: Vec<f32> = numbers.split(':').map(str::parse).collect::<Result<_, _>>()?;
                        let or = |i: usize, or| n.get(i).copied().unwrap_or(or);
                        colors = Some(Colors {
                            turn: or(0, 0.0),
                            strong: Some(or(1, 1.0)),
                            light: or(2, 0.0),
                            least: or(3, 0.0),
                            contrast: n.get(4).copied(),
                            hue: n.get(5).copied(),
                            ..Colors::default()
                        });
                    }
                }
                let look = Look {
                    has_rare_colors: traits.iter().any(|t| t == "rare"),
                    is_holo: traits.iter().any(|t| t == "holo"),
                    traits: traits
                        .into_iter()
                        .filter(|t| t != "rare" && t != "holo" && t != "-" && !t.starts_with("try:"))
                        .collect(),
                };
                all.push((id.clone(), form, look, colors));
            }
        }
    }
    let rows = (all.len() as u32).div_ceil(columns);
    let mut page = Pixmap::new(columns * width, rows * width).unwrap();
    // `ON=ffffff` shows them on something white.
    let on = std::env::var("ON").ok().and_then(|on| u32::from_str_radix(&on, 16).ok()).unwrap_or(0x5c6278);
    let [_, r, g, b] = on.to_be_bytes();
    page.fill(resvg::tiny_skia::Color::from_rgba8(r, g, b, 255));
    for (i, (id, form, look, colors)) in all.iter().enumerate() {
        let does = std::env::var("DOES").ok();
        let does = Move::ALL.into_iter().find(|m| Some(format!("{m:?}")) == does).unwrap_or(Move::Idle);
        let mut dressed = Pack::get().dressed(id, *form, does, look)?;
        if let Some(colors) = colors {
            dressed.svg = colors.paint(&dressed.svg);
        }
        let drawing = dressed.drawing()?;
        for warning in drawing.warnings() {
            eprintln!("{id}: {warning}");
        }
        let (w, h) = drawing.size();
        let fits = (width as f32 * (w / h).min(1.0)) as u32 - 4;
        let at = std::env::var("AT").ok().and_then(|x| x.parse().ok()).unwrap_or(0.4);
        let mut player = drawing.player(fits);
        if std::env::var("MEASURE").is_ok() {
            let ready = std::time::Instant::now();
            let mut player = drawing.player(fits);
            player.draw(0.0);
            let (ready, start) = (ready.elapsed().as_secs_f32(), std::time::Instant::now());
            (0..400).for_each(|i| _ = player.draw(i as f32 * 0.05));
            let each = start.elapsed().as_secs_f32() / 400.0;
            println!("{id} {:?}: {:.0} ms once, then {:.2} ms each", look.traits, ready * 1e3, each * 1e3);
        }
        let mut picture = player.draw(at).clone();
        if look.is_holo {
            let number = |name: &str, or| std::env::var(name).ok().and_then(|x| x.parse().ok()).unwrap_or(or);
            let start = std::time::Instant::now();
            holo::shine(
                &mut picture,
                number("SHINE", i as f32 * 0.13),
                number("STRONG", 1.0),
                number("RISEN", 1.0),
            );
            eprintln!("{id}: {:.2} ms", start.elapsed().as_secs_f32() * 1000.0);
        }
        let (x, y) = (i as u32 % columns * width, i as u32 / columns * width);
        let down = width.saturating_sub(picture.height());
        put(&picture, (x + (width - fits) / 2) as i32, (y + down) as i32, 1.0, &mut page);
    }
    page.save_png(file)?;
    Ok(())
}
