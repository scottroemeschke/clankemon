//! Who's on your desktop, in a file for everybody who shows it in a terminal: `clankemon-hook show`, a mod of Claude
//! Code, or your own script. It has finished pictures, so they only print them. `docs/program/terminal.md` explains it
//! to somebody who writes one.

use std::{
    collections::BTreeMap,
    fs::File,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

/// It only goes up when an old player couldn't show the new file. New fields don't change it.
pub const VERSION: u32 = 1;

/// While Clankemon runs, the file never gets older than this, also when nothing changes.
pub const BEATS: Duration = Duration::from_secs(30);
/// Somebody who's silent for this long has crashed.
const GONE: Duration = Duration::from_secs(90);

/// Everything in it is about your clankemon. Nothing of your work may ever be here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Now {
    pub version: u32,
    /// After it was quit, only this and the version are there. After a crash, see [`is_fresh`].
    pub is_running: bool,
    /// `clankemon`, `egg` or `nobody`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub who: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// A few words that are only there for a moment, such as "Level 7!". A player shows them instead of its name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    /// One of the movements.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub does: String,
    /// All pictures are this large.
    pub wide: usize,
    pub high: usize,
    pub moves: BTreeMap<String, Vec<Picture>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    /// How long it stays.
    pub ms: u64,
    pub lines: Vec<String>,
    pub colors: Vec<Run>,
}

/// So many characters next to each other have this color: the line, the column, how many, and `#rrggbb`. Whatever isn't
/// in one has the color of the terminal's own text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run(pub usize, pub usize, pub usize, pub String);

impl Now {
    /// The pictures of what it does now. A player that's older than a new movement shows how it stands there.
    pub fn pictures(&self) -> &[Picture] {
        self.moves.get(&self.does).or_else(|| self.moves.get("idle")).map_or(&[], Vec::as_slice)
    }

    /// Replaces the file, so that nobody ever reads half of it.
    pub fn write(&self) -> Result<()> {
        let file = file().context("this user has no home folder")?;
        std::fs::create_dir_all(file.parent().context("it has no folder")?)?;
        let new = file.with_extension("json.new");
        std::fs::write(&new, serde_json::to_vec(self)?)?;
        // On Windows, that doesn't work while a virus scanner looks at the old one.
        for _ in 0..5 {
            if std::fs::rename(&new, &file).is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        Ok(std::fs::rename(&new, &file)?)
    }
}

/// Says that we're still here. Only the time of the file is different.
pub fn touch() -> Result<()> {
    let file = file().context("this user has no home folder")?;
    File::options().append(true).open(file)?.set_modified(SystemTime::now())?;
    Ok(())
}

/// Whether Clankemon was still there a moment ago, from the time of the file. Right after the computer slept, it can be
/// wrong for two seconds.
pub fn is_fresh(changed: SystemTime) -> bool {
    // One from the future comes from a clock that was changed.
    !changed.elapsed().is_ok_and(|age| age > GONE)
}

/// `~/.clankemon/terminal/now.json`.
pub fn file() -> Option<PathBuf> {
    Some(crate::home()?.join("terminal/now.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_player_can_read_a_newer_file() {
        let text = r##"{"version": 1, "is_running": true, "mood": "new", "does": "dances", "wide": 3, "high": 1,
            "moves": {"idle": [{"ms": 200, "lines": ["o.o"], "colors": [[0, 0, 3, "#aabbcc"]], "sound": 1}]}}"##;
        let now: Now = serde_json::from_str(text).unwrap();
        assert_eq!(now.pictures()[0].colors, [Run(0, 0, 3, "#aabbcc".into())]);
        assert_eq!(now.name, None);
    }

    #[test]
    fn whoever_is_silent_for_too_long_is_gone() {
        let ago = |seconds| SystemTime::now() - Duration::from_secs(seconds);
        assert!(is_fresh(ago(0)) && is_fresh(ago(60)) && !is_fresh(ago(100)));
        assert!(is_fresh(SystemTime::now() + Duration::from_secs(3600)));
        assert!(BEATS * 2 < GONE, "one that comes late is no crash");
    }

    #[test]
    fn after_it_was_quit_the_file_says_so() {
        let text = serde_json::to_string(&Now { version: VERSION, ..Now::default() }).unwrap();
        assert!(text.starts_with(r#"{"version":1,"is_running":false,"#), "{text}");
    }
}
