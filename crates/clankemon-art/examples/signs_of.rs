//! The signs above one clankemon, for the website: `signs_of <id> <form>`. A line for each movement that has one,
//! with a tab between its name, how high it stands above the lower edge of the drawing, how wide it is (both as a
//! part of the drawing's height), and the sign as SVG.

use clankemon_art::{
    Form, GROUND, Move, Pack,
    signs::{self, Sign},
};

/// As in `companion.rs` and `actor.rs` of the program.
const SIZE: f32 = 0.27 * 330.0;

fn main() -> anyhow::Result<()> {
    let [id, form] = [1, 2].map(|i| std::env::args().nth(i).unwrap_or_default());
    let form = *Form::ALL.iter().find(|f| f.file() == form).unwrap_or(&Form::Grown);
    let (pack, color) = (Pack::get(), signs::color_of(&Pack::get().drawing(&id, form, Move::Idle)?));
    let frame = pack.frame(&id, form)?;
    for does in Move::ALL {
        let Some(sign) = Sign::of(does) else { continue };
        let above = signs::above(&pack.drawing(&id, form, does)?, frame) + frame[1] + frame[3] - GROUND;
        println!("{}\t{:.4}\t{:.4}\t{}", does.file(), above / frame[3], SIZE / frame[3], sign.draw(color));
    }
    Ok(())
}
