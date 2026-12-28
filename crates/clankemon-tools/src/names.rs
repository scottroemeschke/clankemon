//! The names of all clankemon, one for each form: Lugg, Lugger, Luggernaut.
//!
//! They're in `docs/clankemon/art/<id>/about.toml`: `baby_name`, `name` for the grown-up, which also stands for the
//! whole kind, and `last_name`. An id never changes.

use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, bail, ensure};
use indexmap::IndexMap;
use serde::Deserialize;

use crate::project;

/// What the tools need of an `about.toml`. There's more in it.
#[derive(Debug, Deserialize)]
pub struct About {
    pub name: String,
    pub baby_name: Option<String>,
    pub last_name: String,
    /// "A starter", a category, or whose child it is.
    #[serde(default)]
    pub place: String,
    /// Where it stands among those of the same place.
    #[serde(default = "in_the_middle")]
    pub order: i64,
    #[serde(default)]
    pub animals: String,
    #[serde(default)]
    pub what: String,
    /// Where its name comes from.
    #[serde(default)]
    pub why: String,
    pub parents: Option<[String; 2]>,
}

/// The file in which one that isn't finished has its names.
const TAKEN: &str = "name.txt";

fn in_the_middle() -> i64 {
    100
}

pub fn run(args: &[&str]) -> Result<()> {
    let everybody = everybody()?;
    match args {
        [] => {
            let same = twice(&everybody);
            ensure!(same.is_empty(), "{}", same.join("\n"));
            println!("{} names, and no two are the same.", 3 * everybody.len());
        }
        ["list"] => {
            for (id, about) in &everybody {
                println!("{id}: {}", family(about).join(", "));
            }
        }
        ["take", folder, baby, grown, last] => take(Path::new(folder), [baby, grown, last])?,
        _ => bail!(
            "either nothing, to see if two forms have the same name, or list, or take <folder> and three names"
        ),
    }
    Ok(())
}

/// The names of its three forms. The program does the same in `pack.rs`.
pub fn family(about: &About) -> [String; 3] {
    let baby = about.baby_name.clone().filter(|name| !name.is_empty());
    [baby.unwrap_or_else(|| format!("Baby {}", about.name)), about.name.clone(), about.last_name.clone()]
}

/// Everybody with a folder in `docs/clankemon/art/`, by id.
pub fn everybody() -> Result<BTreeMap<String, About>> {
    everybody_in(&project().join("docs/clankemon/art"))
}

fn everybody_in(art: &Path) -> Result<BTreeMap<String, About>> {
    let mut all = BTreeMap::new();
    for folder in fs::read_dir(art).with_context(|| art.display().to_string())? {
        let folder = folder?;
        let file = folder.path().join("about.toml");
        if file.exists() {
            let read = || anyhow::Ok(toml::from_str(&fs::read_to_string(&file)?)?);
            let about = read().with_context(|| file.display().to_string())?;
            all.insert(folder.file_name().to_string_lossy().into_owned(), about);
        }
    }
    Ok(all)
}

/// A line for each name that two forms have, in any of all clankemon, and whose they are.
fn twice(everybody: &BTreeMap<String, About>) -> Vec<String> {
    let mut whose = IndexMap::<_, Vec<_>>::new();
    for (id, about) in everybody {
        for name in family(about) {
            whose.entry(name.to_lowercase()).or_default().push(id.as_str());
        }
    }
    let same = whose.iter().filter(|(_, ids)| ids.len() > 1);
    same.map(|(name, ids)| format!("{name}: {}", ids.join(" and "))).collect()
}

/// Several people invent at the same time. So each new one takes its three names before it's drawn.
fn take(folder: &Path, family: [&str; 3]) -> Result<()> {
    let folder = folder.canonicalize().with_context(|| folder.display().to_string())?;
    match words()? {
        Some(words) => {
            let plain: Vec<_> =
                family.into_iter().filter(|name| words.contains(&name.to_lowercase())).collect();
            ensure!(plain.is_empty(), "{}: normal words. A name is an invented word.", plain.join(" and "));
        }
        None => println!(
            "There's no list of English words here, so look it up yourself. A name is an invented word."
        ),
    }
    let mut taken = Vec::new();
    for (id, about) in everybody()? {
        if !folder.ends_with(&id) {
            taken.push(self::family(&about).to_vec());
        }
    }
    for other in fs::read_dir(folder.parent().context("it needs a folder of its own")?)? {
        let other = other?.path();
        if other != folder
            && let Ok(names) = fs::read_to_string(other.join(TAKEN))
        {
            taken.push(names.lines().map(String::from).collect());
        }
    }
    let near: Vec<_> =
        taken.iter().filter(|other| are_close(other, family)).map(|other| other.join(", ")).collect();
    if !near.is_empty() {
        taken.sort();
        let all: Vec<_> = taken.iter().map(|names| names.join(", ")).collect();
        bail!("Taken, or too close: {}\nAll names so far: {}", near.join("; "), all.join("; "));
    }
    fs::write(folder.join(TAKEN), family.join("\n") + "\n")?;
    println!("It is yours.");
    Ok(())
}

/// Whether they share a name, or their last names end in the same way.
fn are_close(other: &[String], family: [&str; 3]) -> bool {
    let end = |name: &str| name.to_lowercase().chars().rev().take(7).collect::<String>();
    let same = |name: &String| family.iter().any(|new| new.to_lowercase() == name.to_lowercase());
    other.iter().any(same) || other.last().is_some_and(|last| end(last) == end(family[2]))
}

/// All English words, from the file in `WORDS`, our own list, or the one that many computers have.
fn words() -> Result<Option<HashSet<String>>> {
    let ours = [project().join("scripts/clankemon").join("words.txt"), "/usr/share/dict/words".into()];
    let file =
        env::var_os("WORDS").map(PathBuf::from).or_else(|| ours.into_iter().find(|file| file.exists()));
    let Some(file) = file else { return Ok(None) };
    let text = fs::read_to_string(&file).with_context(|| file.display().to_string())?;
    Ok(Some(text.lines().map(|word| word.trim().to_lowercase()).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn about(text: &str) -> About {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn a_baby_without_a_name_is_called_after_its_kind() {
        let lugg = about("baby_name = 'Lugg'\nname = 'Lugger'\nlast_name = 'Luggernaut'");
        assert_eq!(family(&lugg), ["Lugg", "Lugger", "Luggernaut"]);
        for baby in ["", "baby_name = ''\n"] {
            let lugg = about(&format!("{baby}name = 'Lugger'\nlast_name = 'Luggernaut'"));
            assert_eq!(family(&lugg), ["Baby Lugger", "Lugger", "Luggernaut"]);
        }
    }

    #[test]
    fn two_forms_with_the_same_name_are_found() {
        let mut all = BTreeMap::from([
            ("lugg".to_owned(), about("baby_name = 'Lugg'\nname = 'Lugger'\nlast_name = 'Luggernaut'")),
            ("pip".to_owned(), about("baby_name = 'Pip'\nname = 'Pipp'\nlast_name = 'Pippin'")),
        ]);
        assert!(twice(&all).is_empty());
        all.insert("tugg".into(), about("baby_name = 'LUGGER'\nname = 'Tugg'\nlast_name = 'tugg'"));
        assert_eq!(twice(&all), ["lugger: lugg and tugg", "tugg: tugg and tugg"]);
    }

    #[test]
    fn names_that_are_too_close_are_refused() {
        let taken = ["Lugg", "Lugger", "Luggernaut"].map(String::from);
        assert!(are_close(&taken, ["Lugger", "Bugger", "Buggy"]));
        assert!(are_close(&taken, ["Jugg", "Jugger", "Juggernaut"]));
        assert!(!are_close(&taken, ["Gami", "Origami", "Origamighty"]));
    }

    #[test]
    fn everybody_has_names() {
        let all = everybody().unwrap();
        assert!(!all.is_empty());
        assert_eq!(twice(&all), [""; 0]);
    }
}
