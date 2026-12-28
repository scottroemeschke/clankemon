//! A strip of pictures: how one movement turns into the next. Also says how long that takes to prepare.
//!
//! `change <folder of a clankemon> <form> <old movement> <new movement> <out.png>`
use std::{fs, time::Instant};

use anyhow::Result;
use clankemon_svg::{Drawing, put, skia::Pixmap};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [folder, form, old, new, out] = args.as_slice() else { anyhow::bail!("five things are needed") };
    let read = |movement: &str| -> Result<Drawing> {
        let svg = fs::read_to_string(format!("{folder}/{form}.svg"))?;
        let style = fs::read_to_string(format!("{folder}/{form}-{movement}.css"))?;
        Drawing::parse(&svg.replace("</svg>", &format!("<style>{style}</style></svg>")))
    };
    let (old, new) = (read(old)?, read(new)?);
    let start = Instant::now();
    let between = new.after(&old)?;
    let read = start.elapsed();
    let mut player = between.player(260);
    println!("read: {read:?}, all: {:?}", start.elapsed());
    let start = Instant::now();
    let steps = 7;
    let size = player.draw(0.0).clone();
    let mut strip = Pixmap::new(size.width() * steps, size.height()).unwrap();
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        put(player.draw_from(2.0 + t * 0.5, 1.0 - t, t * 0.5), (i * size.width()) as i32, 0, 1.0, &mut strip);
    }
    println!("each picture: {:?}", start.elapsed() / steps);
    strip.save_png(out)?;
    Ok(())
}
