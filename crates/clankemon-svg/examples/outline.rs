//! Where a drawing can be seen: left, top, right and bottom, in its own units. And how much of its width touches the
//! ground, from 0 to 1. One line for each file that's named in the input:
//! `ls *.svg | target/release/examples/outline`. With `--whole`, it looks at the whole movement, and otherwise only
//! at its start.

use std::io::BufRead as _;

use anyhow::{Context as _, Result};
use clankemon_svg::Drawing;

fn main() -> Result<()> {
    let moments = if std::env::args().any(|a| a == "--whole") { 8 } else { 1 };
    for file in std::io::stdin().lock().lines() {
        let file = file?;
        let drawing = Drawing::parse(&std::fs::read_to_string(&file)?)?;
        let player = drawing.player(120);
        let mut all: Option<[f32; 4]> = None;
        let mut touches = 0.0;
        for i in 0..moments {
            let at = drawing.seconds() * i as f32 / moments as f32;
            let Some([l, t, r, b]) = player.outline(at) else { continue };
            if i == 0 {
                touches = player.touches_ground(at, 0.07);
            }
            let [al, at, ar, ab] = all.unwrap_or([l, t, r, b]);
            all = Some([al.min(l), at.min(t), ar.max(r), ab.max(b)]);
        }
        let [l, t, r, b] = all.with_context(|| format!("{file} is empty"))?;
        println!("{l:.1} {t:.1} {r:.1} {b:.1} {touches:.3}");
    }
    Ok(())
}
