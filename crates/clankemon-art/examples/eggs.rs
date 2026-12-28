//! Draws the eggs of all kinds on one sheet.
//!
//! `cargo run -p clankemon-art --example eggs -- out.svg [how] [ids…]`, where `how` is one of:
//! - `all`: every egg, large on light and dark, and small as on a desktop
//! - `grow`: how the eggs with these ids mature
//! - `mix`: children of the first two ids
//! - `parts`: every choice for each part, on the same egg
//! - `special`: how they float, large and small
//! - `hatch` or `shake`: moments of the movement
//! - `json`: the drawing of each egg by its id, for the website
//! - `player`: a PNG of all eggs, drawn by our own player instead of a browser

use std::{fmt::Write as _, fs};

use anyhow::{Context as _, Result, bail};
use clankemon_art::egg::{Effect, Egg, Extra, Motion, Pattern, Shape, Strength, Surface};
use clankemon_svg::{Drawing, Pixmap, put};

const LIGHT: &str = "#f4f1ea";
const DARK: &str = "#1d1f2b";

struct Sheet {
    body: String,
    size: (f32, f32),
}

impl Sheet {
    fn new() -> Self {
        Self { body: String::new(), size: (0.0, 0.0) }
    }

    /// Each egg is a picture of its own, because all of them use the same names inside.
    fn egg(&mut self, svg: &str, x: f32, y: f32, height: f32, back: &str, label: &str) {
        let width = height * 200.0 / 260.0;
        let safe = svg
            .replace('%', "%25")
            .replace('#', "%23")
            .replace('"', "'")
            .replace('<', "%3C")
            .replace('>', "%3E");
        let _ = write!(
            self.body,
            r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" fill="{back}"/><image x="{x}" y="{y}" width="{width}" height="{height}" href="data:image/svg+xml,{safe}"/>"#
        );
        if !label.is_empty() {
            let ink = if back == DARK { "#cfd2e6" } else { "#4a4458" };
            let _ = write!(
                self.body,
                r#"<text x="{}" y="{}" font-size="11" text-anchor="middle" font-family="sans-serif" fill="{ink}">{label}</text>"#,
                x + width / 2.0,
                y + height - 3.0,
            );
        }
        self.size = (self.size.0.max(x + width), self.size.1.max(y + height));
    }

    fn save(self, path: &str) -> Result<()> {
        let (w, h) = self.size;
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">{}</svg>"#,
            self.body
        );
        fs::write(path, svg).with_context(|| format!("can't write {path}"))
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else { bail!("where to? For example: -- eggs.svg") };
    let how = args.get(1).map_or("all", String::as_str);
    let ids = args.get(2..).unwrap_or_default();
    let chosen: Vec<(&String, &Egg)> =
        Egg::all().iter().filter(|(id, _)| ids.is_empty() || ids.contains(id)).collect();
    if how == "player" {
        return player(path, &chosen);
    }
    if how == "json" {
        let all: std::collections::BTreeMap<_, _> =
            chosen.iter().map(|(id, egg)| (id, egg.draw(1.0))).collect();
        return Ok(fs::write(path, serde_json::to_string(&all)?)?);
    }
    let mut sheet = Sheet::new();
    match how {
        "all" => all(&mut sheet, &chosen),
        "grow" => {
            for (row, (id, egg)) in chosen.iter().enumerate() {
                for (i, progress) in [0.0, 0.15, 0.3, 0.45, 0.6, 0.75, 0.9, 1.0].into_iter().enumerate() {
                    let label = format!("{id} {:.0}%", progress * 100.0);
                    sheet.egg(
                        &egg.draw(progress),
                        i as f32 * 140.0,
                        row as f32 * 182.0,
                        182.0,
                        LIGHT,
                        &label,
                    );
                }
            }
        }
        "mix" => {
            let [(a, one), (b, other), ..] = chosen[..] else { bail!("name two kinds") };
            sheet.egg(&one.draw(1.0), 0.0, 0.0, 208.0, LIGHT, a);
            sheet.egg(&other.draw(1.0), 160.0, 0.0, 208.0, LIGHT, b);
            let mut seed = 7u32;
            for i in 0..16 {
                let child = Egg::mix(one, other, || {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    seed >> 16 & 1 == 1
                });
                let (x, y) = ((i % 8) as f32 * 160.0, 208.0 * (1 + i / 8) as f32);
                sheet.egg(&child.draw(1.0), x, y, 208.0, DARK, "");
            }
        }
        "parts" => parts(&mut sheet, chosen[0].1),
        "special" => {
            for (i, (_, egg)) in chosen.iter().enumerate() {
                let (x, egg) = (i as f32 * 150.0, Egg { is_special: true, ..**egg });
                for (y, back, progress) in [(0.0, LIGHT, 1.0), (195.0, DARK, 0.4), (390.0, DARK, 0.0)] {
                    sheet.egg(&egg.draw(progress), x, y, 195.0, back, "");
                }
                sheet.egg(&egg.draw(1.0), x, 585.0, 60.0, DARK, "");
                sheet.egg(&egg.draw(0.3), x + 60.0, 585.0, 60.0, LIGHT, "");
            }
        }
        "hatch" | "shake" => {
            let motion = if how == "hatch" {
                Motion::Hatch(clankemon_art::egg::Hatching::PLAIN)
            } else {
                Motion::Shake(Strength::Hard)
            };
            for (row, (_, egg)) in chosen.iter().enumerate() {
                let svg = egg.moving(1.0, motion);
                for i in 0..12 {
                    // A browser stops at one moment when the movement has already run for that long.
                    let at = motion.seconds()
                        * if how == "hatch" { 0.3 + i as f32 * 0.06 } else { i as f32 / 12.0 };
                    let still = svg.replace("s linear infinite", &format!("s linear -{at}s infinite paused"));
                    let still = still
                        .replace("s ease-in-out infinite", &format!("s ease-in-out -{at}s infinite paused"));
                    let back = if i % 2 == 0 { LIGHT } else { "#e9e4d8" };
                    sheet.egg(
                        &still,
                        i as f32 * 140.0,
                        row as f32 * 182.0,
                        182.0,
                        back,
                        &format!("{at:.2} s"),
                    );
                }
            }
        }
        other => bail!("`{other}` isn't one of: all, grow, mix, parts, special, hatch, shake, player"),
    }
    sheet.save(path)
}

fn all(sheet: &mut Sheet, chosen: &[(&String, &Egg)]) {
    let columns = 10;
    let rows = chosen.len().div_ceil(columns);
    for (i, (id, egg)) in chosen.iter().enumerate() {
        let (column, row) = ((i % columns) as f32, (i / columns) as f32);
        let svg = egg.draw(1.0);
        sheet.egg(&svg, column * 160.0, row * 208.0, 208.0, LIGHT, id);
        let below = rows as f32 * 208.0;
        sheet.egg(&svg, column * 160.0, below + row * 208.0, 208.0, DARK, id);
        let small = 26;
        let (column, row) = ((i % small) as f32, (i / small) as f32);
        for (k, back) in [LIGHT, DARK].into_iter().enumerate() {
            let y = below * 2.0 + (row + k as f32 * chosen.len().div_ceil(small) as f32) * 90.0;
            sheet.egg(&svg, column * 61.5, y, 90.0, back, "");
        }
    }
}

fn parts(sheet: &mut Sheet, egg: &Egg) {
    let mut eggs: Vec<(String, Egg)> = Vec::new();
    let plain = Egg { pattern: Pattern::Plain, surface: Surface::Shell, ..*egg };
    eggs.extend(Shape::ALL.iter().map(|shape| (format!("{shape:?}"), Egg { shape: *shape, ..*egg })));
    eggs.extend(
        Pattern::ALL.iter().map(|pattern| (format!("{pattern:?}"), Egg { pattern: *pattern, ..plain })),
    );
    eggs.extend(
        Surface::ALL.iter().map(|surface| (format!("{surface:?}"), Egg { surface: *surface, ..plain })),
    );
    eggs.extend(Extra::ALL.iter().map(|extra| (format!("{extra:?}"), Egg { extra: *extra, ..plain })));
    eggs.extend(Effect::ALL.iter().map(|effect| (format!("{effect:?}"), Egg { effect: *effect, ..plain })));
    for (i, (name, egg)) in eggs.iter().enumerate() {
        sheet.egg(&egg.draw(1.0), (i % 12) as f32 * 160.0, (i / 12) as f32 * 208.0, 208.0, LIGHT, name);
    }
}

fn player(path: &str, chosen: &[(&String, &Egg)]) -> Result<()> {
    let (width, columns) = (100, 17);
    let height = width * 13 / 10;
    let rows = chosen.len().div_ceil(columns) as u32;
    let mut sheet = Pixmap::new(width * columns as u32, height * rows).context("no eggs")?;
    // On a dark desktop, because see-through colors look solid in a picture without a background.
    for pixel in sheet.data_mut().as_chunks_mut::<4>().0 {
        *pixel = [0x1d, 0x1f, 0x2b, 0xff];
    }
    for (i, (_, egg)) in chosen.iter().enumerate() {
        let mut player = Drawing::parse(&egg.moving(1.0, Motion::Wobble))?.player(width);
        let (x, y) = ((i % columns) as i32 * width as i32, (i / columns) as i32 * height as i32);
        put(player.draw(5.7), x, y, 1.0, &mut sheet);
    }
    Ok(sheet.save_png(path)?)
}
