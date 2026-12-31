//! Shows how a clankemon comes to the desktop, as one picture for each moment.
//! cargo run -p clankemon-art --example summon -- ace grown gold frames 30 420

use anyhow::{Context as _, Result};
use clankemon_art::{
    Form, GROUND, Move, Pack,
    egg::colors_of,
    grow::Standing,
    summon::{Summon, Throw},
};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [kind, form, throw, out, fps, rest @ ..] = &args[..] else {
        anyhow::bail!("summon <clankemon> <baby|grown|last> <throw> <folder> <pictures a second> [height]")
    };
    let form = match form.as_str() {
        "baby" => Form::Baby,
        "last" => Form::Last,
        _ => Form::Grown,
    };
    let throw = Throw::ALL.into_iter().find(|t| t.name() == throw);
    let height = rest.first().map_or(Ok(210.0), |it| it.parse::<f32>())?;
    let (pack, scale) = (Pack::get(), height / 330.0);
    let frame = pack.frame(kind, form)?;
    let drawing = pack.drawing(kind, form, Move::Idle)?;
    let picture = drawing.player((frame[2] * scale).round() as u32).draw(0.0).clone();
    let feet = (picture.width() as f32 / 2.0, (GROUND - frame[1]) * scale);
    let top = picture.pixels().iter().position(|p| p.alpha() > 100).unwrap_or(0) as u32 / picture.width();
    let standing = Standing { head: feet.1 - top as f32, picture, feet };
    let colors = colors_of(&drawing).map(|c| c.0);
    let it = Summon::new(standing, colors, throw.context("there's no such throw")?, height, -1.0);

    std::fs::create_dir_all(out)?;
    let (start, fps) = (std::time::Instant::now(), fps.parse::<f32>()?);
    let many = (it.seconds() * fps).ceil() as usize + 1;
    let pictures: Vec<_> = (0..many).map(|i| it.draw(i as f32 / fps)).collect();
    let (width, height) = it.size();
    println!(
        "{width} × {height}, {:.1} ms for each picture",
        start.elapsed().as_secs_f32() * 1000.0 / many as f32
    );
    for (i, picture) in pictures.iter().enumerate() {
        picture.save_png(format!("{out}/{i:03}.png"))?;
    }
    Ok(())
}
