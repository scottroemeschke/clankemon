//! The program had another name before. At the first start with the new one, everything of yours moves over: your folder,
//! the hooks in the settings of your agents, the secret that your keys are encrypted with, and "Start with Windows".
//!
//! Once nobody has the old one anymore, this file can go, and with it `BEFORE` and `as_before` in `clankemon-events`,
//! `is_there` in the three `autostart` files, and `move_secret` in `vault.rs`.

use std::{
    fs, io,
    path::{Path, PathBuf},
    thread,
};

use anyhow::{Context as _, Result, ensure};
use clankemon_desktop::autostart;
use clankemon_events::{
    BEFORE, as_before, home, log, pipe,
    plugins::{self, Harness},
    us, wsl,
};

use crate::menu::PROGRAM;

/// What one creature was called, and what it's called now. It's in a setting.
const ONE_BEFORE: &str = "workling"; // rename: keep
const ONE: &str = "clankemon";

/// Moves your folder, and says if there was one. It has to come first: even asking if we already run makes a new one.
pub fn folder() -> Result<bool> {
    let (Some(old), Some(new)) = (as_before(home), home()) else { return Ok(false) };
    if has_own_folder() != as_before(has_own_folder)
        || old == new
        || !old.is_dir()
        || new.join(world()).exists()
    {
        return Ok(false);
    }
    ensure!(
        !as_before(pipe::is_taken),
        "{PROGRAM} was called {} before, and that one is still running. Quit it from its menu, and start {PROGRAM} again.",
        BEFORE.title
    );
    move_all(&old, &new).with_context(|| {
        format!(
            "{PROGRAM} was called {} before, and what you have can't be moved to its new folder. Nothing is lost. Close \
             what may use the old one, {}, and start {PROGRAM} again",
            BEFORE.title,
            old.display()
        )
    })?;
    Ok(true)
}

/// A variable can say where the folder is, such as in a test. Then it must never take your real one, or change what
/// starts with your system.
fn has_own_folder() -> bool {
    std::env::var_os(format!("{}_HOME", us().name.to_uppercase())).is_some()
}

/// Everything else, once there's a log. Nothing here keeps the program from starting.
pub fn the_rest(hook: Result<PathBuf>) {
    log::info("moved", "your folder has the new name");
    if home().is_some_and(|home| home.join("keys.toml").exists()) {
        clankemon_mind::move_secret(BEFORE.title);
    }
    if !has_own_folder() && autostart::is_there(BEFORE.title) {
        said("the start with the system", autostart::turn(PROGRAM, true));
        said("the old start with the system", autostart::turn(BEFORE.title, false));
    }
    #[cfg(windows)]
    {
        said("the start menu", clankemon_desktop::start_menu::add(PROGRAM));
        said("the old line in the start menu", clankemon_desktop::start_menu::remove(BEFORE.title));
    }
    agents(hook);
}

/// The agents that ran our hook program under its old name run the new one.
fn agents(hook: Result<PathBuf>) {
    let hook = match hook {
        Ok(hook) => hook,
        Err(error) => return log::failed("moved", "there's no hook program for your agents", &error),
    };
    for harness in plugins::all().iter().filter(|h| as_before(|| h.is_connected())) {
        said(harness.name, harness.connect(&hook));
        said(harness.name, as_before(|| harness.disconnect()));
    }
    // It starts each Linux that you have, and that takes a while.
    _ = thread::Builder::new().name("moved".into()).spawn(move || {
        for linux in wsl::all(&hook) {
            let was_connected = |h: &&Harness| as_before(|| h.is_connected_in(&linux));
            for harness in plugins::all().iter().filter(was_connected) {
                said(harness.name, harness.connect_in(&linux));
                said(harness.name, as_before(|| harness.disconnect_in(&linux)));
            }
        }
    });
}

fn said(what: &'static str, done: Result<()>) {
    match done {
        Ok(()) => log::info("moved", what),
        Err(error) => log::failed("moved", what, &error),
    }
}

fn world() -> String {
    format!("{}.json", us().name)
}

fn new_name(name: &str) -> String {
    name.replace(BEFORE.name, us().name)
}

/// One file after the other, and the one with your world last: if it stops in the middle, the next start goes on.
fn move_all(old: &Path, new: &Path) -> Result<()> {
    fs::create_dir_all(new)?;
    let mut names = fs::read_dir(old)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<Vec<_>>>()?;
    names.sort_by_key(|name| new_name(name) == world());
    for name in names {
        let (from, to) = (old.join(&name), new.join(new_name(&name)));
        if from.is_dir() {
            move_all(&from, &to)?;
        } else if name.ends_with(".sock") {
            fs::remove_file(from)?;
        } else if name == "window.json" {
            // A setting has our name in it, and so has the name of a broken file.
            fs::write(&to, new_name(&fs::read_to_string(&from)?).replace(ONE_BEFORE, ONE))?;
            fs::remove_file(from)?;
        } else {
            fs::rename(from, to)?;
        }
    }
    Ok(fs::remove_dir(old)?)
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use clankemon_events::{CLANKEMON, we_are};

    use super::*;

    /// It says who it is, so it gets a program of its own, and a home folder of its own.
    #[test]
    fn everything_moves_over_once() {
        if BEFORE == CLANKEMON {
            return;
        }
        let home = std::env::temp_dir().join(format!("moved-{}", std::process::id()));
        _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        let mut alone = Command::new(std::env::current_exe().unwrap());
        for name in [BEFORE.name, CLANKEMON.name].map(str::to_uppercase) {
            alone.env_remove(format!("{name}_HOME")).env(format!("{name}_PIPE"), home.join(&name));
        }
        let done = alone
            .args(["--exact", "moved::tests::moves_over", "--ignored"])
            .envs(["HOME", "USERPROFILE"].map(|name| (name, &home)))
            .envs(plugins::VARIABLES.map(|name| (name, home.join(name))))
            .output()
            .unwrap();
        fs::remove_dir_all(home).unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stdout));
    }

    #[test]
    #[ignore = "`everything_moves_over_once` runs it"]
    fn moves_over() {
        we_are(CLANKEMON);
        let user = std::env::home_dir().unwrap();
        // Never your own.
        assert!(user.starts_with(std::env::temp_dir()));
        let (old, new) = (as_before(home).unwrap(), home().unwrap());
        assert!(old.starts_with(&user) && new.starts_with(&user) && old != new);
        assert!(!folder().unwrap(), "there's nothing to move");

        let name = BEFORE.name;
        fs::create_dir_all(old.join("before-5")).unwrap();
        let files = [
            format!("{name}.json"),
            format!("{name}-102.json"),
            format!("{name}-broken.json"),
            format!("before-5/{name}.json"),
            "keys.toml".into(),
            "log.txt".into(),
        ];
        for file in &files {
            fs::write(old.join(file), file).unwrap();
        }
        fs::write(old.join("runtime.sock"), "").unwrap();
        let window = |name, one| {
            format!(r#"{{"always_{one}":true,"took_copy":{{"day":1,"broken":"{name}-broken.json"}}}}"#)
        };
        fs::write(old.join("window.json"), window(name, ONE_BEFORE)).unwrap();

        // All are connected, only Codex isn't.
        let [claude, codex, opencode] =
            ["claude-code", "codex", "opencode"].map(|id| plugins::find(id).unwrap());
        let connected = || plugins::all().iter().filter(|h| h.id != codex.id);
        for harness in connected() {
            as_before(|| harness.connect(Path::new("/opt/old").join(BEFORE.hook).as_path())).unwrap();
        }
        let old_plugin = as_before(|| opencode.file()).unwrap();
        assert!(old_plugin.exists() && !claude.is_connected());

        // The demo was there first, and made our folder.
        fs::create_dir_all(&new).unwrap();
        assert!(folder().unwrap());
        assert!(!old.exists());
        for file in &files {
            assert_eq!(fs::read_to_string(new.join(new_name(file))).unwrap(), *file);
        }
        assert!(!new.join("runtime.sock").exists());
        assert_eq!(fs::read_to_string(new.join("window.json")).unwrap(), window(CLANKEMON.name, ONE));
        assert!(
            serde_json::from_str::<crate::kept::Kept>(&window(CLANKEMON.name, ONE)).unwrap().always_clankemon
        );

        agents(Ok(Path::new("/opt/new").join(CLANKEMON.hook)));
        for harness in connected() {
            assert!(harness.is_connected() && !as_before(|| harness.is_connected()), "{}", harness.name);
        }
        assert!(!codex.is_connected() && !codex.file().unwrap().exists() && !old_plugin.exists());
        let settings = fs::read_to_string(claude.file().unwrap()).unwrap();
        assert!(settings.contains("/opt/new") && !settings.contains("/opt/old"), "{settings}");

        // Somebody starts the old program again. What's in the new folder stays.
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join(format!("{name}.json")), "another").unwrap();
        assert!(!folder().unwrap());
        assert_eq!(fs::read_to_string(new.join(world())).unwrap(), files[0]);
    }
}
