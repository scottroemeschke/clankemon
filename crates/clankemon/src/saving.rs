//! The file with your clankemon: it keeps trying to save it, and says in plain words what's wrong with it.

use std::{
    io::{Error, ErrorKind},
    path::PathBuf,
};

use anyhow::Result;
use clankemon_core::{Backup, Now, Store, World};
use clankemon_desktop::SYSTEM;
use serde::{Deserialize, Serialize};

use crate::{days, log};

/// It says that it can't save after this many tries in a row. A virus scanner often holds a file for a moment.
const PATIENCE: u32 = 2;

/// Why the system doesn't let us at a file.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    Full,
    NotAllowed,
    /// Another program has the file open.
    InUse,
    /// In the words of the system.
    Other(String),
}

impl Why {
    pub fn of(error: &anyhow::Error) -> Self {
        let Some(io) = error.chain().find_map(|e| e.downcast_ref::<Error>()) else {
            return Self::Other(error.root_cause().to_string());
        };
        match io.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::Full,
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => Self::NotAllowed,
            // `ERROR_SHARING_VIOLATION` and `ERROR_LOCK_VIOLATION`. Rust has no word for them.
            _ if cfg!(windows) && matches!(io.raw_os_error(), Some(32 | 33)) => Self::InUse,
            _ => Self::Other(io.to_string()),
        }
    }

    /// The end of a sentence, and what you can do.
    pub fn text(&self) -> String {
        match self {
            Self::Full => "because the disk is full. Free up some space.".into(),
            Self::NotAllowed => {
                format!(
                    "because {SYSTEM} doesn\u{2019}t allow it. Check who may change the folder, and whether your virus \
                     scanner blocks Clankemon."
                )
            }
            Self::InUse => "because another program is using the file. Close that program.".into(),
            Self::Other(words) => format!("and {SYSTEM} says: {}.", words.trim_end_matches('.')),
        }
    }
}

/// You haven't said yet that you know: the file was broken or gone, so these are your clankemon from another day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TookCopy {
    pub day: i64,
    /// Where the broken file is. Without one, it was gone.
    pub broken: Option<PathBuf>,
}

impl From<Backup> for TookCopy {
    fn from(Backup { day, broken }: Backup) -> Self {
        Self { day, broken }
    }
}

impl TookCopy {
    fn what(&self) -> String {
        let was = if self.broken.is_some() { "broken" } else { "gone" };
        format!("The file with your clankemon was {was}, so this is the copy from {}.", days::long(self.day))
    }

    /// In the bubble.
    pub fn short(&self) -> String {
        self.what()
    }

    /// In the window.
    pub fn text(&self) -> String {
        let name = self.broken.as_ref().and_then(|file| Some(file.file_name()?.to_string_lossy()));
        let broken = name.map(|name| format!(" The broken one is still in your folder: {name}."));
        self.what() + &broken.unwrap_or_default()
    }
}

/// In the bubble. The window says why.
pub const CANT_SAVE: &str = "I can't save your clankemon! Open the window to see why.";

pub struct Saving {
    store: Store,
    /// How many times in a row it didn't work, and why the last time.
    failed: u32,
    why: Option<Why>,
    /// Nobody has told you yet.
    is_news: bool,
}

impl Saving {
    pub fn new(store: Store) -> Self {
        Self { store, failed: 0, why: None, is_news: false }
    }

    /// Says if it's saved now. If not, try again soon.
    pub fn save(&mut self, world: &World) -> bool {
        match self.store.save(world) {
            Ok(()) => {
                if self.failed > 0 {
                    let tries = self.failed + 1;
                    log::info("save", format_args!("your clankemon are saved again, after {tries} tries"));
                }
                (self.failed, self.why, self.is_news) = (0, None, false);
                true
            }
            Err(error) => {
                let why = Some(Why::of(&error));
                // It tries every few seconds, and the log would soon be full of it.
                if self.why != why {
                    log::failed("save", "can't save your clankemon", &error);
                }
                self.why = why;
                self.failed += 1;
                self.is_news |= self.failed == PATIENCE;
                false
            }
        }
    }

    /// Why it can't save, as long as it can't.
    pub fn problem(&self) -> Option<&Why> {
        self.why.as_ref().filter(|_| self.failed >= PATIENCE)
    }

    /// Whether you have to hear that it can't save. Only once, until it has worked again.
    pub fn is_news(&mut self) -> bool {
        std::mem::take(&mut self.is_news)
    }

    /// See [`Store::put_away`]. After that, there's nothing to save until you've chosen your first one.
    pub fn put_away(&mut self, now: Now) -> Result<PathBuf> {
        let old = self.store.put_away(now)?;
        (self.failed, self.why, self.is_news) = (0, None, false);
        Ok(old)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::*;

    /// A folder that's gone after the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("clankemon-saving-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A program's own store, and where it writes a new file before it replaces the old one.
    fn saving(folder: &Path) -> (Saving, PathBuf) {
        (Saving::new(Store::open(folder).unwrap().0), folder.join("clankemon.json.new"))
    }

    #[test]
    fn it_says_once_that_it_cant_save_and_goes_on_trying() {
        let folder = Folder::new("once");
        let (mut saving, new) = saving(&folder.0);
        assert!(saving.save(&World::new(1)) && saving.problem().is_none() && !saving.is_news());

        // Nobody can write into a folder as if it were a file.
        fs::create_dir(&new).unwrap();
        let world = World::new(2);
        assert!(!saving.save(&world));
        assert!(saving.problem().is_none() && !saving.is_news(), "once can be a virus scanner");
        assert!(!saving.save(&world));
        assert!(saving.problem().is_some() && saving.is_news());
        for _ in 0..5 {
            assert!(!saving.save(&world));
            assert!(saving.problem().is_some() && !saving.is_news(), "you know it already");
        }
        let before = Store::open(&folder.0).unwrap().1.unwrap().world;
        assert_eq!(before, World::new(1), "the old file is still complete");

        fs::remove_dir(&new).unwrap();
        assert!(saving.save(&world) && saving.problem().is_none() && !saving.is_news());
        assert_eq!(Store::open(&folder.0).unwrap().1.unwrap().world, world);

        // Another time is news again. If it works before you've heard it, it isn't.
        fs::create_dir(&new).unwrap();
        assert!(!saving.save(&world) && !saving.save(&world));
        fs::remove_dir(&new).unwrap();
        assert!(saving.save(&world) && !saving.is_news());
    }

    /// Linux has a file that's always on a full disk.
    #[cfg(target_os = "linux")]
    #[test]
    fn it_knows_a_full_disk() {
        let folder = Folder::new("full");
        let (mut saving, new) = saving(&folder.0);
        std::os::unix::fs::symlink("/dev/full", &new).unwrap();
        assert!(!saving.save(&World::new(1)) && !saving.save(&World::new(1)));
        assert_eq!(saving.problem(), Some(&Why::Full));
        assert!(!folder.0.join("clankemon.json").exists());
        fs::remove_file(new).unwrap();
        assert!(saving.save(&World::new(1)));
    }

    #[test]
    fn every_problem_has_plain_words() {
        let of =
            |error: Error| Why::of(&anyhow::Error::new(error).context("can't save it").context("really"));
        assert_eq!(of(ErrorKind::StorageFull.into()), Why::Full);
        assert_eq!(of(ErrorKind::PermissionDenied.into()), Why::NotAllowed);
        assert_eq!(of(Error::other("It broke.")), Why::Other("It broke.".into()));
        assert_eq!(Why::Other("It broke.".into()).text(), format!("and {SYSTEM} says: It broke."));
        if cfg!(windows) {
            assert_eq!(of(Error::from_raw_os_error(32)), Why::InUse);
            assert_eq!(of(Error::from_raw_os_error(112)), Why::Full);
        }
    }

    #[test]
    fn it_says_which_copy_it_took_and_where_the_broken_file_is() {
        let folder = Folder::new("copy");
        let mut world = World::new(1);
        let mut store = Store::open(&folder.0).unwrap().0;
        for day in [20_811, 20_812] {
            world.take_break(Now { day, ..Now::default() });
            store.save(&world).unwrap();
        }
        fs::write(folder.0.join("clankemon.json"), "half of").unwrap();
        let took: TookCopy = Store::open(&folder.0).unwrap().1.unwrap().from_backup.unwrap().into();
        assert_eq!(
            took.text(),
            "The file with your clankemon was broken, so this is the copy from December 24, 2026. The broken one \
             is still in your folder: clankemon-broken.json."
        );
        assert!(took.broken.is_some_and(|file| file.is_file()));

        let gone = TookCopy { day: 20_812, broken: None };
        let expected = "The file with your clankemon was gone, so this is the copy from December 25, 2026.";
        assert_eq!((gone.text(), gone.short()), (expected.into(), expected.into()));
    }
}
