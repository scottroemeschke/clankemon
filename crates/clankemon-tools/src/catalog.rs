//! One page with everybody: what each one is, and where its name and its chirp come from.

use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context as _, Result, bail};

use crate::{
    names::{About, everybody, family},
    numbers, project,
};

const PAGE: &str = "docs/clankemon.md";
const HEAD: &str = "\
# All clankemon

> **Spoilers.** Everybody is in here, also those that you haven't found yet.

Each one has its three names, for the baby, the grown-up and the last form, with a link to its drawing. Below that is \
what it is, where its name comes from, and how it sounds.

This page is made by `cargo run -p clankemon-tools -- catalog`. Change the texts in \
`docs/clankemon/art/<id>/about.toml`, and those of the chirps in `crates/clankemon-sound/recipes/`.
";

pub fn run(args: &[&str]) -> Result<()> {
    let [] = args else { bail!("catalog needs nothing else") };
    let file = project().join(PAGE);
    fs::write(&file, page()?).with_context(|| file.display().to_string())?;
    println!("{PAGE} is made.");
    Ok(())
}

fn page() -> Result<String> {
    let (everybody, numbers) = (everybody()?, numbers::all()?);
    let mut order: Vec<_> = everybody.iter().collect();
    // One without a number comes last.
    order.sort_by_key(|(id, _)| (numbers.get(*id).copied().unwrap_or(u32::MAX), *id));
    let recipes = project().join("crates/clankemon-sound/recipes");
    let (mut page, mut place) = (HEAD.to_owned(), "");
    for (id, about) in order {
        let (here, is_rare) = match about.place.strip_suffix(", the rare one") {
            Some(here) => (here, true),
            None => (about.place.as_str(), false),
        };
        let here = match here {
            "A starter" => "Starters",
            _ if about.parents.is_some() => "Children",
            _ => here,
        };
        if here != place {
            page += &format!("\n## {here}\n");
            place = here;
        }
        page += &entry(id, about, numbers.get(id).copied(), is_rare, &everybody)?;
        if let Some(chirp) = chirp(&recipes.join(format!("{id}.toml")))? {
            page += &format!("- **Its chirp:** {chirp}\n");
        }
    }
    Ok(page)
}

fn entry(
    id: &str,
    about: &About,
    first: Option<u32>,
    is_rare: bool,
    everybody: &BTreeMap<String, About>,
) -> Result<String> {
    let number = first.map(|first| format!("{first:04}–{:04} · ", first + 2)).unwrap_or_default();
    let mut text = format!("\n**{number}[{}](clankemon/art/{id}/sheet.svg)**", family(about).join(", "));
    if is_rare {
        text += " · the rare one";
    }
    if let Some([one, other]) = &about.parents {
        let name =
            |id: &String| everybody.get(id).map(|it| &it.name).with_context(|| format!("there's no {id}"));
        text += &format!(" · a child of {} and {}", name(one)?, name(other)?);
    }
    text += &format!("\n- **{}.** {}\n", about.animals, about.what);
    if !about.why.is_empty() {
        text += &format!("- **Its name:** {}\n", about.why);
    }
    Ok(text)
}

/// The sentence at the top of its recipe.
fn chirp(recipe: &Path) -> Result<Option<String>> {
    if !recipe.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(recipe)?;
    let lines: Vec<_> = text.lines().map_while(|line| line.strip_prefix('#')).map(str::trim).collect();
    let said = lines.join(" ");
    let said = said.trim().trim_end_matches('.');
    Ok((!said.is_empty()).then(|| format!("{said}.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_has_everybody_as_they_are_now() {
        let written = fs::read_to_string(project().join(PAGE)).unwrap().replace("\r\n", "\n");
        assert!(written == page().unwrap(), "run `cargo run -p clankemon-tools -- catalog`");
    }
}
