//! Shows whoever is on your desktop beside the prompt of Claude Code. That's a mod, in a folder of its own that Claude
//! Code loads by itself, so its settings stay as they are. What it does is in `mods/claude-code/clankemon`.

use std::path::PathBuf;

use anyhow::{Context as _, Result, ensure};
use serde_json::Value;

use super::{claude_code::HARNESS, replace};
use crate::wsl::Linux;

/// The first version that we tried it with. An older one may not know everything that it uses.
pub const OLDEST: &str = "2.1.356";

/// In the folder of Claude Code. A folder without a `SKILL.md`, but with a manifest, is a plugin there.
const FOLDER: &str = "skills/clankemon";
const MANIFEST: &str = ".claude-plugin/plugin.json";

macro_rules! file {
    ($name:literal) => {
        ($name, include_str!(concat!("../../../../mods/claude-code/clankemon/", $name)))
    };
}

/// The manifest is the last one, because without it, nobody loads the others.
const FILES: [(&str, &str); 8] = [
    file!("README.md"),
    file!("types/index.d.ts"),
    file!("hooks/file.ts"),
    file!("hooks/watch.ts"),
    file!("hooks/plays.tsx"),
    file!("hooks/clankemon.tsx"),
    file!("hooks/hooks.json"),
    file!(".claude-plugin/plugin.json"),
];

/// `None` is this computer.
pub fn is_on(linux: Option<&Linux>) -> bool {
    Place::new(linux).and_then(|place| place.read(MANIFEST)).is_ok_and(|text| is_ours(text.as_deref()))
}

/// Gives the version of Claude Code if that's too old, and then nothing has changed.
pub fn turn_on(linux: Option<&Linux>) -> Result<Option<String>> {
    let oldest = OLDEST.split('.').map_while(|n| n.parse().ok()).collect::<Vec<u32>>();
    let oldest = [oldest[0], oldest[1], oldest[2]];
    let too_old =
        linux.map_or_else(|| HARNESS.older_than(oldest), |linux| HARNESS.older_than_in(linux, oldest));
    if too_old.is_none() {
        write(&Place::new(linux)?)?;
    }
    Ok(too_old)
}

pub fn turn_off(linux: Option<&Linux>) -> Result<()> {
    let place = Place::new(linux)?;
    if is_ours(place.read(MANIFEST)?.as_deref()) { place.remove() } else { Ok(()) }
}

/// After an update of Clankemon, there's a new one.
pub fn update(linux: Option<&Linux>) -> Result<()> {
    let place = Place::new(linux)?;
    let now = place.read(MANIFEST)?;
    if is_ours(now.as_deref()) && now != Some(text_of(FILES[FILES.len() - 1])) {
        write(&place)?;
    }
    Ok(())
}

fn write(place: &Place) -> Result<()> {
    let manifest = place.read(MANIFEST)?;
    let is_free = is_ours(manifest.as_deref()) || (manifest.is_none() && !place.exists());
    ensure!(is_free, "{} is there already, and it isn't from us, so we don't touch it", place.shown());
    FILES.into_iter().try_for_each(|file| place.write(file.0, &text_of(file)))
}

/// It has the version of the Clankemon that it came with.
fn text_of((name, text): (&str, &str)) -> String {
    match name {
        MANIFEST => text.replacen("0.0.0", env!("CARGO_PKG_VERSION"), 1),
        _ => text.into(),
    }
}

fn is_ours(manifest: Option<&str>) -> bool {
    let manifest = manifest.and_then(|text| serde_json::from_str::<Value>(text).ok());
    manifest.is_some_and(|m| m["name"] == "clankemon" && m["author"]["name"] == "The Clankemon contributors")
}

/// Our folder, here or in a Linux inside of Windows.
enum Place<'a> {
    Here(PathBuf),
    There(&'a Linux, String),
}

impl<'a> Place<'a> {
    fn new(linux: Option<&'a Linux>) -> Result<Self> {
        Ok(match linux {
            Some(linux) => Self::There(linux, linux.in_home(&format!("{}/{FOLDER}", HARNESS.usual_folder))),
            None => Self::Here((HARNESS.folder)()?.join(FOLDER)),
        })
    }

    fn shown(&self) -> String {
        match self {
            Self::Here(folder) => folder.display().to_string(),
            Self::There(_, folder) => folder.clone(),
        }
    }

    fn exists(&self) -> bool {
        match self {
            Self::Here(folder) => folder.symlink_metadata().is_ok(),
            Self::There(linux, folder) => linux.has_folder(folder),
        }
    }

    fn read(&self, name: &str) -> Result<Option<String>> {
        match self {
            Self::Here(folder) => match std::fs::read_to_string(folder.join(name)) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                text => Ok(Some(text.with_context(|| format!("can't read {}", self.shown()))?)),
            },
            Self::There(linux, folder) => {
                let text = linux.read(&format!("{folder}/{name}"))?;
                Ok(text.map(|text| String::from_utf8_lossy(&text).into_owned()))
            }
        }
    }

    fn write(&self, name: &str, text: &str) -> Result<()> {
        match self {
            Self::Here(folder) => replace(&folder.join(name), text),
            Self::There(linux, folder) => linux.write(&format!("{folder}/{name}"), text.as_bytes(), None),
        }
    }

    fn remove(&self) -> Result<()> {
        match self {
            Self::Here(folder) => {
                std::fs::remove_dir_all(folder).with_context(|| format!("can't remove {}", self.shown()))
            }
            Self::There(linux, folder) => linux.remove_folder(folder),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_only_touches_its_own_folder() {
        let skills = std::env::temp_dir().join(format!("clankemon-beside-{}/skills", std::process::id()));
        let place = Place::Here(skills.join("clankemon"));
        let is_on = || is_ours(place.read(MANIFEST).unwrap().as_deref());
        std::fs::create_dir_all(skills.join("yours")).unwrap();
        assert!(!is_on());
        write(&place).unwrap();
        write(&place).unwrap();
        assert!(is_on());
        let manifest = place.read(MANIFEST).unwrap().unwrap();
        assert!(manifest.contains(&format!("\"version\": \"{}\"", env!("CARGO_PKG_VERSION"))), "{manifest}");
        // Everything that one of them imports is there, and `hooks.json` names one that's there.
        let has = |name: &str| FILES.iter().any(|(file, _)| *file == name);
        for (_, text) in FILES.iter().filter(|(name, _)| name.starts_with("hooks/")) {
            for name in text.split(['\'', '"']).filter(|part| part.starts_with("./")) {
                let name = name.replace("./", "hooks/").replace(".js", ".ts");
                assert!(has(&name), "{name}");
            }
        }
        place.remove().unwrap();
        assert!(!place.exists() && skills.join("yours").is_dir());

        // A skill of yours with the same name stays, with or without a manifest.
        for (name, text) in [("SKILL.md", "Mine"), (MANIFEST, "{\"name\": \"clankemon\"}")] {
            place.write(name, text).unwrap();
            assert!(!is_on() && write(&place).is_err());
            assert_eq!(place.read(name).unwrap().as_deref(), Some(text));
        }
        std::fs::remove_dir_all(skills.parent().unwrap()).unwrap();
    }
}
