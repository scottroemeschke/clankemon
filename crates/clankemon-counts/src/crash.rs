//! A crash of our own code: where, in which thread, and why, if that's a text that's always the same. It's written into
//! a file, and sent at the next start.

use std::{
    fs,
    io::Write as _,
    panic::PanicHookInfo,
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

use clankemon_events::log;

use crate::{
    message::{Crash, Frame, MOST_FRAMES, Message, What, is_part, is_place, is_reason},
    system,
};

const FILE: &str = "crash.jsonl";
/// In one run. If something crashes again and again, the first ones say enough.
pub const MOST: u32 = 3;

static HOME: OnceLock<PathBuf> = OnceLock::new();
static IS_ON: AtomicBool = AtomicBool::new(false);
static WRITTEN: AtomicU32 = AtomicU32::new(0);

/// From now on, crashes are written down, or not anymore. Then the ones that still wait are deleted.
pub fn watch(home: &Path, is_on: bool) {
    // Asking the system in the middle of a crash would be too late.
    system::name();
    _ = HOME.set(home.into());
    IS_ON.store(is_on, Ordering::Relaxed);
    if !is_on {
        _ = fs::remove_file(home.join(FILE));
    }
}

/// Every crash of the program has to arrive here, with who called whom, as it's in the log. Without your yes, nothing
/// happens.
pub fn crashed(info: &PanicHookInfo, frames: &[String]) {
    let Some(home) = HOME.get().filter(|_| IS_ON.load(Ordering::Relaxed)) else { return };
    let Some(place) = info.location().map(|at| format!("{}:{}", log::short(at.file()), at.line())) else {
        return;
    };
    // When the system called us, Rust can't go back through it, and crashes again right away because of that.
    if WRITTEN.load(Ordering::Relaxed) > 0 && place.starts_with("library/core/src/panicking.rs:") {
        return;
    }
    // Whoever built it called a folder in a strange way.
    if !is_place(&place) || WRITTEN.fetch_add(1, Ordering::Relaxed) >= MOST {
        return;
    }
    let part = std::thread::current().name().filter(|name| is_part(name)).unwrap_or("unknown").into();
    let reason =
        Some(log::why_it_crashed(info)).filter(|why| is_reason(why)).unwrap_or("a text of ours".into());
    let frames = frames.iter().filter_map(|line| Frame::read(line)).take(MOST_FRAMES).collect();
    // Somebody whose disk is full has other problems.
    _ = write(home, &Message::new(What::Crash(Crash { place, part, reason, frames })));
}

fn write(home: &Path, crash: &Message) -> anyhow::Result<()> {
    let mut file = fs::OpenOptions::new().create(true).append(true).open(home.join(FILE))?;
    Ok(writeln!(file, "{}", serde_json::to_string(crash)?)?)
}

/// The ones from the last time. They're only given out once.
pub fn take(home: &Path) -> Vec<Message> {
    let file = home.join(FILE);
    let text = fs::read_to_string(&file).unwrap_or_default();
    _ = fs::remove_file(file);
    text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect()
}
