//! What the program and its hook share: the events, what they say about each session, the plugins for each
//! harness, and the connection between the two. No window code.

use std::{cell::Cell, sync::OnceLock};

/// Who we are. Our folder, our connection and our hooks are named after it.
#[derive(Debug, PartialEq)]
pub struct Program {
    /// In the names of files, such as `~/.clankemon`.
    pub name: &'static str,
    /// What people call it.
    pub title: &'static str,
    /// The file that a harness runs on every event, without `.exe`.
    pub hook: &'static str,
}

pub const CLANKEMON: Program = Program { name: "clankemon", title: "Clankemon", hook: "clankemon-hook" };
/// The name that it had before. Only `moved.rs` in the program needs it, and says when this can go.
pub const BEFORE: Program = Program { name: "worklings", title: "Worklings", hook: "worklings-hook" }; // rename: keep

static US: OnceLock<Program> = OnceLock::new();

/// Says which program this is. It has to come first, and without it we're Clankemon.
pub fn we_are(program: Program) {
    _ = US.set(program);
}

pub fn us() -> &'static Program {
    if IS_BEFORE.get() { &BEFORE } else { US.get().unwrap_or(&CLANKEMON) }
}

thread_local! {
    static IS_BEFORE: Cell<bool> = const { Cell::new(false) };
}

/// Does something as the program with the old name, such as finding its folder or taking out its hooks.
pub fn as_before<T>(work: impl FnOnce() -> T) -> T {
    IS_BEFORE.set(true);
    let done = work();
    IS_BEFORE.set(false);
    done
}

/// Our own folder. Tests use another one, with `CLANKEMON_HOME`.
pub fn home() -> Option<std::path::PathBuf> {
    match own_variable("HOME") {
        Some(folder) => Some(folder.into()),
        None => Some(std::env::home_dir()?.join(format!(".{}", us().name))),
    }
}

/// Whether `DO_NOT_TRACK` is set. Many programs know it: <https://donottrack.sh>
pub fn do_not_track() -> bool {
    std::env::var_os("DO_NOT_TRACK").is_some_and(|value| is_yes(&value.to_string_lossy()))
}

fn is_yes(value: &str) -> bool {
    !matches!(value.trim().to_lowercase().as_str(), "" | "0" | "false" | "no" | "off")
}

fn own_variable(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(format!("{}_{name}", us().name.to_uppercase()))
}

mod clock;
pub mod event;
pub mod hook;
pub mod log;
pub mod pipe;
pub mod plugins;
pub mod processes;
pub mod project;
mod question;
pub mod secrets;
pub mod sessions;
pub mod settings;
pub mod terminal;
pub mod wsl;

pub use clock::{Clock, date};
pub use event::{Event, Kind};
pub use sessions::{Session, Sessions, State};
pub use settings::Settings;

#[cfg(test)]
mod tests {
    #[test]
    fn do_not_track_is_a_yes_unless_it_says_no() {
        assert!(["1", "true", "TRUE", "yes"].iter().all(|value| super::is_yes(value)));
        assert!(!["", "0", "false", " No "].iter().any(|value| super::is_yes(value)));
    }
}
