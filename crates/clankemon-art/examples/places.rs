//! Measures the heads of all clankemon, for `data/places.toml`. Run it again when a drawing changed.
//! With names, it only shows those.

use std::{collections::BTreeMap, fs};

use clankemon_art::{Form, Move, Pack, looks::places::measure};

fn main() -> anyhow::Result<()> {
    let only: Vec<_> = std::env::args().skip(1).collect();
    let mut all = BTreeMap::new();
    for id in Pack::get().ids() {
        for form in Form::ALL {
            let name = format!("{id}-{}", form.file());
            if !only.is_empty() && !only.iter().any(|name| name == id) {
                continue;
            }
            match measure(&Pack::get().svg(id, form, Move::Idle)?, form) {
                Ok(places) => _ = all.insert(name, places),
                Err(error) => eprintln!("{name}: {error:#}"),
            }
        }
    }
    let text = toml::to_string(&all)?;
    match only.is_empty() {
        true => fs::write("crates/clankemon-art/data/places.toml", text)?,
        false => println!("{text}"),
    }
    println!("{} drawings", all.len());
    Ok(())
}
