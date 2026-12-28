//! Gives each new clankemon the next three free numbers, in `crates/clankemon-core/data/numbers.toml`. Those that have
//! some keep them forever.
//!
//! Each kind has three in a row, for the baby, the grown-up and the last form. The file only has the first one.

use std::{collections::BTreeMap, fs};

use anyhow::{Context as _, Result, ensure};
use serde::Deserialize;

use crate::{
    names::{About, everybody},
    project,
};

const FORMS: u32 = 3;
const HEAD: &str = "\
# The first number of each clankemon: its baby's. The grown-up has the next one, and the last form the one after that.
# A number never changes again. `cargo run -p clankemon-tools -- numbers` gives new ones the next three, at the end.

";

#[derive(Deserialize)]
struct Categories {
    category: Vec<Category>,
}

#[derive(Deserialize)]
struct Category {
    name: String,
}

/// The first number of everybody who has one.
pub fn all() -> Result<BTreeMap<String, u32>> {
    let file = project().join("crates/clankemon-core/data/numbers.toml");
    toml::from_str(&fs::read_to_string(&file)?).with_context(|| file.display().to_string())
}

pub fn run(args: &[&str]) -> Result<()> {
    ensure!(args.is_empty(), "numbers needs nothing else: it finds the new ones by itself");
    let data = project().join("crates/clankemon-core/data");
    let file = data.join("numbers.toml");
    let written = if file.exists() { fs::read_to_string(&file)? } else { HEAD.into() };
    let categories: Categories = toml::from_str(&fs::read_to_string(data.join("categories.toml"))?)?;
    let categories: Vec<_> = categories.category.into_iter().map(|it| it.name).collect();

    let mut numbers: BTreeMap<String, u32> = toml::from_str(&written).context("numbers.toml")?;
    let lines = add_new(&mut numbers, &everybody()?, &categories)?;
    if !lines.is_empty() {
        fs::write(file, written + &lines.concat())?;
    }
    println!("{} new ones, {} in all", lines.len(), numbers.len());
    Ok(())
}

/// The lines for the new ones, which come at the end of the file.
fn add_new(
    numbers: &mut BTreeMap<String, u32>,
    everybody: &BTreeMap<String, About>,
    categories: &[String],
) -> Result<Vec<String>> {
    let new = everybody.iter().filter(|(id, _)| !numbers.contains_key(*id));
    let (children, others): (Vec<_>, Vec<_>) = new.partition(|(id, _)| id.contains('+'));

    // The starters, then category by category.
    let place = |(id, about): (_, &About)| {
        let place = about.place.strip_suffix(", the rare one").unwrap_or(&about.place);
        let category = categories.iter().position(|it| it == place);
        ensure!(category.is_some() || place == "A starter", "{id}: \"{place}\" isn't a category");
        Ok((category, about.order, id))
    };
    let mut others = others.into_iter().map(place).collect::<Result<Vec<_>>>()?;
    others.sort_unstable();
    let mut lines = Vec::new();
    for (_, _, id) in others {
        lines.push(give(id, numbers));
    }

    // Children are in the order of their parents: first the one with the lower number, then the other one.
    let parents = |(id, _): (&String, _)| {
        let number = |parent| numbers.get(parent).with_context(|| format!("{id}: there's no {parent}"));
        let mut parents = id.split('+').map(number).collect::<Result<Vec<_>>>()?;
        parents.sort_unstable();
        Ok((parents.into_iter().copied().collect::<Vec<_>>(), id.clone()))
    };
    let mut children = children.into_iter().map(parents).collect::<Result<Vec<_>>>()?;
    children.sort_unstable();
    for (_, id) in children {
        lines.push(give(&id, numbers));
    }
    Ok(lines)
}

fn give(id: &str, numbers: &mut BTreeMap<String, u32>) -> String {
    let number = numbers.values().max().map_or(1, |last| last + FORMS);
    numbers.insert(id.to_owned(), number);
    format!("\"{id}\" = {number}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each is `id, place, order`.
    fn all(them: &[(&str, &str, i64)]) -> BTreeMap<String, About> {
        let about = |place: &str, order| {
            let text = format!("name = 'It'\nlast_name = 'Itt'\nplace = '{place}'\norder = {order}");
            toml::from_str(&text).unwrap()
        };
        them.iter().map(|(id, place, order)| ((*id).to_owned(), about(place, *order))).collect()
    }

    fn given(numbers: &str, them: &[(&str, &str, i64)]) -> Result<Vec<String>> {
        let categories = ["Bugs", "Testing"].map(String::from);
        add_new(&mut toml::from_str(numbers).unwrap(), &all(them), &categories)
    }

    #[test]
    fn who_has_a_number_keeps_it() {
        let them = [("old", "Testing", 1), ("new", "A starter", 1)];
        assert_eq!(given("old = 7", &them).unwrap(), ["\"new\" = 10\n"]);
        assert!(given("old = 7\nnew = 10", &them).unwrap().is_empty());
        assert_eq!(given(HEAD, &them[..1]).unwrap(), ["\"old\" = 1\n"]);
    }

    #[test]
    fn starters_come_first_and_children_last() {
        let them = [
            ("a+z", "A child", 1),
            ("a+b", "A child", 9),
            ("a", "Testing", 2),
            ("b", "Testing, the rare one", 1),
            ("c", "Bugs", 5),
            ("z", "A starter", 9),
        ];
        let lines = given("", &them).unwrap();
        // Of the two children, a+z has the parent with the lowest number.
        let order = ["z", "c", "b", "a", "a+z", "a+b"];
        let expected: Vec<_> =
            order.iter().zip(0..).map(|(id, n)| format!("\"{id}\" = {}\n", 1 + 3 * n)).collect();
        assert_eq!(lines, expected);
    }

    #[test]
    fn a_place_or_a_parent_that_isnt_there_stops_it() {
        assert!(given("", &[("a", "Bugz", 1)]).unwrap_err().to_string().contains("isn't a category"));
        assert!(given("", &[("a+b", "A child", 1)]).unwrap_err().to_string().contains("there's no a"));
    }
}
