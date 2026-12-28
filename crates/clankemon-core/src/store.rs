//! Where the world is saved: one file, and a copy of it from each of the last three days.

use std::{
    error, fmt, fs,
    io::{ErrorKind, Write as _},
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};
use serde::Deserialize;

use crate::{Now, World, world::VERSION};

const FILE: &str = "clankemon.json";
const BACKUPS: usize = 3;

/// The folder with your world. You only get one by opening it, so nobody can save over a world that they
/// haven't read.
#[derive(Debug)]
pub struct Store {
    folder: PathBuf,
    /// The day of what's in the file now.
    saved_day: Option<i64>,
}

#[derive(Debug)]
pub struct Opened {
    pub world: World,
    /// The file was broken or gone, so this is a copy.
    pub from_backup: Option<Backup>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Backup {
    /// It's how your world was at the end of this day.
    pub day: i64,
    /// Where the broken file is now. Without one, it was gone.
    pub broken: Option<PathBuf>,
}

/// Your world is there, but nobody can read it. When it's only that the folder can't be opened, that's an
/// [`std::io::Error`] instead.
#[derive(Clone, Debug, PartialEq)]
pub enum Unreadable {
    NoBackupWorks { file: PathBuf, problem: String },
    IsNewer { file: PathBuf },
}

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NoBackupWorks { file, problem } => {
                write!(f, "can't read {}: {problem}. There's no backup that works, either", file.display())
            }
            Self::IsNewer { file } => {
                write!(f, "{} is from a newer version of Clankemon. Please update", file.display())
            }
        }
    }
}

impl error::Error for Unreadable {}

impl Store {
    /// Without a world, it's the first start. If there is one but nobody can read it, that's an error, and
    /// nothing is changed.
    pub fn open(folder: &Path) -> Result<(Self, Option<Opened>)> {
        fs::create_dir_all(folder).with_context(|| format!("can't create {}", folder.display()))?;
        let mut store = Self { folder: folder.into(), saved_day: None };
        let path = folder.join(FILE);
        let backups = store.backups()?;
        let problem = match read(&path)? {
            Read::World(world) => {
                store.saved_day = Some(world.today().day);
                return Ok((store, Some(Opened { world: *world, from_backup: None })));
            }
            Read::Nothing if backups.is_empty() => return Ok((store, None)),
            Read::Nothing => "it's gone".to_string(),
            Read::Broken(problem) => problem,
        };
        for (day, backup) in backups {
            if let Read::World(world) = read(&backup)? {
                let broken = path.exists().then(|| store.free_name_for_broken());
                if let Some(broken) = &broken {
                    fs::rename(&path, broken).context("can't move the broken world away")?;
                }
                let from_backup = Some(Backup { day, broken });
                return Ok((store, Some(Opened { world: *world, from_backup })));
            }
        }
        Err(Unreadable::NoBackupWorks { file: path, problem }.into())
    }

    /// Either all of it is saved, or nothing changes. The first time on a new day, the file from before becomes
    /// a backup.
    pub fn save(&mut self, world: &World) -> Result<()> {
        // Somebody may have deleted the whole folder while we ran.
        fs::create_dir_all(&self.folder)
            .with_context(|| format!("can't create {}", self.folder.display()))?;
        let path = self.folder.join(FILE);
        let day = world.today().day;
        let is_new_day = self.saved_day.is_some_and(|before| before != day);
        if let Some(before) = self.saved_day.filter(|before| *before != day) {
            match fs::read(&path) {
                Ok(old) => write(&self.folder.join(format!("clankemon-{before}.json")), &old)?,
                // Somebody deleted it while we ran. Then there's nothing to keep.
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(e).with_context(|| format!("can't read {}", path.display())),
            }
        }
        write(&path, &serde_json::to_vec(world)?)?;
        self.saved_day = Some(day);
        if is_new_day {
            // Your world is safe now. One old backup too many is no reason to say that it isn't.
            for (_, old) in self.backups().unwrap_or_default().into_iter().skip(BACKUPS) {
                _ = fs::remove_file(old);
            }
        }
        Ok(())
    }

    /// Starting over: the world and its backups go into their own folder next to it, so nothing is lost. The next
    /// save is the first one of the new world.
    pub fn put_away(&mut self, now: Now) -> Result<PathBuf> {
        let old = self.folder.join(format!("before-{}", now.ms));
        fs::create_dir_all(&old).with_context(|| format!("can't create {}", old.display()))?;
        let world = self.folder.join(FILE);
        // The backups first: without them, the world is still complete.
        for from in self.backups()?.into_iter().map(|(_, path)| path).chain([world]) {
            match fs::rename(&from, old.join(from.file_name().unwrap_or_default())) {
                Err(e) if e.kind() != ErrorKind::NotFound => {
                    return Err(e).with_context(|| format!("can't move {}", from.display()));
                }
                _ => {}
            }
        }
        self.saved_day = None;
        Ok(old)
    }

    /// `clankemon-broken.json`, or with a number if there's already one. Each could be the only one that somebody
    /// can still repair.
    fn free_name_for_broken(&self) -> PathBuf {
        let numbered = (2..).map(|n| format!("clankemon-broken-{n}.json"));
        let mut names = std::iter::once("clankemon-broken.json".to_string()).chain(numbered);
        let free = names.find_map(|name| Some(self.folder.join(name)).filter(|path| !path.exists()));
        free.expect("there's always one more number")
    }

    /// The newest first.
    fn backups(&self) -> Result<Vec<(i64, PathBuf)>> {
        let mut backups = Vec::new();
        for entry in fs::read_dir(&self.folder)? {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let day = name.strip_prefix("clankemon-").and_then(|n| n.strip_suffix(".json")?.parse().ok());
            backups.extend(day.map(|day| (day, path.clone())));
        }
        backups.sort_by_key(|(day, _)| std::cmp::Reverse(*day));
        Ok(backups)
    }
}

enum Read {
    World(Box<World>),
    Nothing,
    Broken(String),
}

/// It's only an error if trying again could help, or a newer program.
fn read(path: &Path) -> Result<Read> {
    #[derive(Deserialize)]
    struct Version {
        version: u32,
    }
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Read::Nothing),
        Err(e) => return Err(e).with_context(|| format!("can't read {}", path.display())),
    };
    if let Ok(Version { version }) = serde_json::from_slice(&bytes)
        && version > VERSION
    {
        return Err(Unreadable::IsNewer { file: path.into() }.into());
    }
    Ok(match serde_json::from_slice(&bytes) {
        Ok(mut world) => {
            World::fill_lately(&mut world);
            Read::World(Box::new(world))
        }
        Err(e) => Read::Broken(e.to_string()),
    })
}

/// Writes it next to the old one first, so there's always one that's complete.
fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let new = path.with_extension("json.new");
    let write = || {
        let mut file = fs::File::create(&new)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&new, path)
    };
    write().with_context(|| format!("can't save {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Form, Grew, Happened, testing};

    /// A folder that's gone after the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("clankemon-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&path);
            Self(path)
        }

        fn files(&self) -> Vec<String> {
            let mut files: Vec<_> = fs::read_dir(&self.0)
                .unwrap()
                .map(|f| f.unwrap().file_name().into_string().unwrap())
                .collect();
            files.sort();
            files
        }

        fn open(&self) -> (Store, Option<Opened>) {
            Store::open(&self.0).unwrap()
        }

        /// Uses it on each of these days, with two saves a day. The number of turns says which day it was.
        fn after(self, days: std::ops::Range<i64>) -> Self {
            let mut world = World::new(1);
            let mut store = self.open().0;
            let catalog = testing::catalog();
            for day in days {
                let now = Now { day, ..Now::default() };
                world.choose_starter(&catalog, "starter-1", now);
                for _ in 0..2 {
                    world.turn(&catalog, now);
                    store.save(&world).unwrap();
                }
            }
            self
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn what_was_saved_comes_back() {
        let folder = Folder::new("back");
        let (mut store, nothing) = folder.open();
        assert!(nothing.is_none());
        let world = World::new(7);
        store.save(&world).unwrap();
        let opened = folder.open().1.unwrap();
        assert_eq!((opened.world, opened.from_backup), (world, None));
        assert_eq!(folder.files(), ["clankemon.json"]);
    }

    #[test]
    fn it_keeps_the_end_of_the_last_three_days() {
        let folder = Folder::new("days").after(100..106);
        assert_eq!(
            folder.files(),
            ["clankemon-102.json", "clankemon-103.json", "clankemon-104.json", "clankemon.json"]
        );
        let Read::World(world) = read(&folder.0.join("clankemon-104.json")).unwrap() else { panic!() };
        assert_eq!(world.stats().turns, 10);
    }

    #[test]
    fn a_broken_file_falls_back_to_the_newest_backup_that_works() {
        let folder = Folder::new("broken").after(100..104);
        fs::write(folder.0.join("clankemon.json"), r#"{"version":1,"cre"#).unwrap();
        fs::write(folder.0.join("clankemon-102.json"), "").unwrap();
        let (mut store, opened) = folder.open();
        let opened = opened.unwrap();
        let broken = folder.0.join("clankemon-broken.json");
        assert_eq!(opened.from_backup, Some(Backup { day: 101, broken: Some(broken.clone()) }));
        assert_eq!(opened.world.stats().turns, 4);
        store.save(&opened.world).unwrap();
        assert_eq!(folder.open().1.unwrap().from_backup, None);

        // It happens again. The first broken one is still there.
        fs::write(folder.0.join("clankemon.json"), "again").unwrap();
        let second = folder.open().1.unwrap().from_backup.unwrap().broken.unwrap();
        assert_eq!(second, folder.0.join("clankemon-broken-2.json"));
        assert_eq!(fs::read_to_string(second).unwrap(), "again");
        assert_eq!(fs::read_to_string(broken).unwrap(), r#"{"version":1,"cre"#);
    }

    #[test]
    fn it_never_starts_over_when_there_was_a_world() {
        let folder = Folder::new("over").after(100..102);
        fs::remove_file(folder.0.join("clankemon.json")).unwrap();
        assert_eq!(folder.open().1.unwrap().from_backup, Some(Backup { day: 100, broken: None }));

        for broken in ["", "{}", "null", r#"{"version":1}"#] {
            fs::write(folder.0.join("clankemon.json"), broken).unwrap();
            fs::write(folder.0.join("clankemon-100.json"), broken).unwrap();
            let error = Store::open(&folder.0).unwrap_err();
            assert!(
                matches!(error.downcast_ref(), Some(Unreadable::NoBackupWorks { .. })),
                "{broken}: {error}"
            );
            assert_eq!(folder.files(), ["clankemon-100.json", "clankemon.json"], "{broken}");
            assert_eq!(
                fs::read_to_string(folder.0.join("clankemon.json")).unwrap(),
                broken,
                "nothing is changed"
            );
        }
    }

    #[test]
    fn it_still_saves_when_somebody_deleted_the_file() {
        let folder = Folder::new("deleted").after(100..101);
        let (mut store, opened) = folder.open();
        let mut world = opened.unwrap().world;
        fs::remove_file(folder.0.join("clankemon.json")).unwrap();
        world.turn(&testing::catalog(), Now { day: 101, ..Now::default() });
        store.save(&world).unwrap();
        assert_eq!(folder.open().1.unwrap().world, world);
    }

    #[test]
    fn a_backup_that_cant_be_removed_doesnt_stop_it_from_saving() {
        let folder = Folder::new("stuck").after(100..104);
        // Nobody can remove a folder like a file.
        fs::remove_file(folder.0.join("clankemon-100.json")).unwrap();
        fs::create_dir(folder.0.join("clankemon-100.json")).unwrap();
        let (mut store, opened) = folder.open();
        let mut world = opened.unwrap().world;
        world.turn(&testing::catalog(), Now { day: 104, ..Now::default() });
        store.save(&world).unwrap();
        assert_eq!(folder.open().1.unwrap().world, world);
        assert!(folder.files().contains(&"clankemon-103.json".to_string()));
    }

    #[test]
    fn a_world_from_a_newer_version_isnt_touched() {
        let folder = Folder::new("newer").after(100..102);
        fs::write(folder.0.join("clankemon.json"), r#"{"version":999,"something":"new"}"#).unwrap();
        let error = Store::open(&folder.0).unwrap_err();
        assert!(matches!(error.downcast_ref(), Some(Unreadable::IsNewer { .. })), "{error}");
        assert_eq!(folder.files(), ["clankemon-100.json", "clankemon.json"]);
    }

    #[test]
    fn a_world_from_an_older_version_gets_the_new_fields() {
        let mut old = serde_json::to_value(World::new(1)).unwrap();
        for new in ["companions", "pairs", "today", "luck", "stats", "lately"] {
            old.as_object_mut().unwrap().remove(new).unwrap();
        }
        assert_eq!(serde_json::from_value::<World>(old).unwrap(), World::new(1));
    }

    #[test]
    fn a_world_from_before_the_new_window_keeps_what_happened() {
        let folder = Folder::new("before").after(100..101);
        let path = folder.0.join("clankemon.json");
        let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        old.as_object_mut().unwrap().remove("lately").unwrap();
        let it = old["creatures"][0].as_object_mut().unwrap();
        it.remove("grew").unwrap();
        it.insert("personality".into(), serde_json::json!({ "seen": { "temper": "stubborn" } }));
        let grew = serde_json::json!([{ "day": 100, "what": "solved" }, { "day": 104, "what": { "grew": "grown" } }]);
        it.insert("memories".into(), grew);
        fs::write(&path, old.to_string()).unwrap();

        let world = folder.open().1.unwrap().world;
        assert_eq!(world.creatures()[0].grew, [Grew { form: Form::Grown, day: 104 }]);
        let lately: Vec<_> = world.lately().map(|m| (m.at.day, m.what.clone(), m.is_seen)).collect();
        assert_eq!(lately, [(104, Happened::Grew(Form::Grown), true), (100, Happened::Chosen, true)]);
    }

    #[test]
    fn starting_over_keeps_the_old_world_in_a_folder() {
        let folder = Folder::new("again").after(100..103);
        let mut store = folder.open().0;
        let old = store.put_away(Now { ms: 5, day: 103, minute: 0 }).unwrap();
        assert_eq!(folder.files(), ["before-5"]);
        assert_eq!(fs::read_dir(&old).unwrap().count(), 3);
        assert!(folder.open().1.is_none(), "it's like the first start");
        store.save(&World::new(2)).unwrap();
        assert_eq!(folder.files(), ["before-5", "clankemon.json"]);
    }
}
