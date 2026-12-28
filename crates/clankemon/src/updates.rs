//! Asks GitHub once a day if there's a newer Clankemon. It says nothing about you, and it downloads nothing: there's
//! only a line on *Home*. What comes back isn't trusted, so all that's used of it is a version, and the links are ours.

use std::{io::Read as _, path::Path, time::Duration};

use clankemon_events::Clock;
use gpui::{App, AppContext as _, Entity, Global};
use serde::{Deserialize, Serialize};

use crate::{
    game::{self, Game},
    kept::{self, Kept},
    log,
};

/// Where the project is, such as `https://github.com/owner/name`. **As long as it's empty, nobody is asked, and the
/// window has no switch and no button for reports.** What else has to be done then is in `docs/program/releasing.md`.
const PROJECT: &str = "https://github.com/scottroemeschke/clankemon";

/// It starts together with everything else on your computer, so this can wait.
const FIRST: Duration = Duration::from_secs(60);
/// How often it looks at the clock. That isn't how often it asks.
const LOOKS: Duration = Duration::from_secs(600);
const DAY: u64 = 24 * 60 * 60 * 1000;
/// `DO_NOT_TRACK` where your agent runs counts for this many days. We only hear of it while the agent works.
const WEEK: i64 = 7;

/// An answer has the text about the version in it. That's never this long.
const MOST_BYTES: u64 = 512 * 1024;
const LONGEST: Duration = Duration::from_secs(10);
/// A project that has moved is at another path of the same server.
const MOST_MOVES: usize = 2;

/// To try it with a server on this computer, build it with `CLANKEMON_PROJECT=http://localhost:8791`.
fn project() -> &'static str {
    option_env!("CLANKEMON_PROJECT").unwrap_or(PROJECT)
}

/// Where people write what went wrong.
pub fn reports() -> Option<String> {
    let project = project();
    (!project.is_empty()).then(|| format!("{project}/issues"))
}

/// What we remember of it, in `window.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// In milliseconds since 1970, also when there was no answer.
    asked: Option<u64>,
    newest: Option<String>,
    /// You don't want to hear of this one anymore.
    hidden: Option<String>,
    /// The day when an agent last ran with `DO_NOT_TRACK`.
    do_not_track: Option<i64>,
}

/// Three numbers and nothing else, so that nobody can write something into our window or into a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    fn read(text: &str) -> Option<Self> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.').map(|part| {
            let is_number = (1..=5).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
            (is_number && (part == "0" || !part.starts_with('0'))).then(|| part.parse().ok())?
        });
        let version = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(Self(version))
    }

    /// `1.2.0` comes after `1.2.0-rc.1`.
    fn is_newer_than(self, ours: &str) -> bool {
        let (number, is_early) = ours.split_once('-').map_or((ours, false), |(number, _)| (number, true));
        Self::read(number).is_some_and(|ours| self > ours || (is_early && self == ours))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

/// Whether there's a switch and a line. Not in the demo, and not while developing.
struct Shared {
    is_there: bool,
    /// `DO_NOT_TRACK` is set where Clankemon runs.
    is_forbidden: bool,
}

impl Global for Shared {}

pub fn set_up(is_pretend: bool, game: &Entity<Game>, cx: &mut App) {
    let is_there = !project().is_empty() && !is_pretend && !cfg!(debug_assertions);
    cx.set_global(Shared { is_there, is_forbidden: clankemon_events::do_not_track() });
    if !is_there {
        return;
    }
    let game = game.clone();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(FIRST).await;
        loop {
            if cx.update(|cx| starts_to_ask(&game, cx)) {
                let newest = cx.background_spawn(async { ask(&address(project())) }).await;
                cx.update(|cx| hears(newest, cx));
            }
            cx.background_executor().timer(LOOKS).await;
        }
    })
    .detach();
}

/// As if there were a new version, for a picture. Nobody is asked.
pub fn pretend(cx: &mut App) {
    cx.set_global(Shared { is_there: true, is_forbidden: false });
    kept::change(cx, |kept| kept.updates.newest = Some("1.1.0".into()));
}

pub fn is_there(cx: &App) -> bool {
    cx.try_global::<Shared>().is_some_and(|shared| shared.is_there)
}

/// `DO_NOT_TRACK` is set, here or where your agent runs.
pub fn is_forbidden(cx: &App) -> bool {
    let is_set_here = cx.try_global::<Shared>().is_some_and(|shared| shared.is_forbidden);
    is_set_here || is_set_for_agent(&kept::get(cx).updates, game::now().day)
}

fn is_set_for_agent(updates: &Updates, today: i64) -> bool {
    updates.do_not_track.is_some_and(|day| (0..WEEK).contains(&(today - day)))
}

/// An agent runs with `DO_NOT_TRACK`.
pub fn do_not_track(cx: &mut App) {
    let today = game::now().day;
    kept::change(cx, |kept| kept.updates.do_not_track = Some(today));
}

pub fn is_on(cx: &App) -> bool {
    is_there(cx) && kept::get(cx).looks_for_updates && !is_forbidden(cx)
}

fn starts_to_ask(game: &Entity<Game>, cx: &mut App) -> bool {
    // Until you've chosen your first one, the window says that nothing goes out.
    let has_started = !game.read(cx).world.companions().is_empty();
    let now = Clock::now().now;
    if !has_started || !is_on(cx) || !is_due(&kept::get(cx).updates, now) {
        return false;
    }
    // It's saved before, so that a program that starts again and again doesn't ask each time.
    kept::change(cx, |kept| kept.updates.asked = Some(now));
    kept::save_changes(true, cx);
    true
}

/// A clock that was wrong for a while may have left a day that's still to come.
fn is_due(updates: &Updates, now: u64) -> bool {
    updates.asked.is_none_or(|asked| now < asked || now - asked >= DAY)
}

fn hears(newest: Option<Version>, cx: &mut App) {
    match newest {
        Some(version) => {
            log::info("updates", format_args!("the newest version is {version}"));
            kept::change(cx, |kept| kept.updates.newest = Some(version.to_string()));
        }
        // Without internet, that's nothing special. Tomorrow is another day.
        None => log::info("updates", "can't find out which version is the newest"),
    }
}

/// The version for the line on *Home*, if there's one that you haven't got and haven't hidden.
pub fn news(cx: &App) -> Option<Version> {
    if is_on(cx) { new_one(kept::get(cx), env!("CARGO_PKG_VERSION")) } else { None }
}

fn new_one(kept: &Kept, ours: &str) -> Option<Version> {
    let updates = &kept.updates;
    // The file could have been changed by anybody, so it's read as strictly as the answer.
    let newest = Version::read(updates.newest.as_deref()?)?;
    let is_hidden = updates.hidden.as_deref().and_then(Version::read) == Some(newest);
    (newest.is_newer_than(ours) && !is_hidden).then_some(newest)
}

pub fn hide(version: Version, cx: &mut App) {
    kept::change(cx, |kept| kept.updates.hidden = Some(version.to_string()));
}

pub fn whats_new(version: Version) -> String {
    format!("{}/releases/tag/v{version}", project())
}

/// The part of the instructions for the way it was installed here.
pub fn how_to_update(version: Version) -> String {
    let program = std::env::current_exe().unwrap_or_default();
    format!("{}/blob/v{version}/docs/program/{}", project(), instructions(&program))
}

/// Pages of the version that it's about, in case something is different there.
const INSTRUCTIONS: [&str; 4] = [
    "installing.md#if-you-downloaded-it",
    "installing.md#if-you-built-it",
    "mac.md#updating-it",
    "linux.md#updating-it",
];

fn instructions(program: &Path) -> &'static str {
    let folder = program.parent().unwrap_or(program);
    let [downloaded, built, mac, linux] = INSTRUCTIONS;
    if folder.join("Uninstall.exe").is_file() {
        downloaded
    } else if folder.ends_with("Clankemon.app/Contents/MacOS") {
        mac
    } else if folder.ends_with(".local/bin") {
        linux
    } else {
        built
    }
}

/// GitHub's own address for the newest release that isn't a prerelease or a draft. It needs no login.
fn address(project: &str) -> String {
    match project.strip_prefix("https://github.com/") {
        Some(name) => format!("https://api.github.com/repos/{name}/releases/latest"),
        None => format!("{project}/releases/latest"),
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
}

/// It waits for the answer, so never call it where something is drawn. Everything that goes out is in here.
fn ask(address: &str) -> Option<Version> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(LONGEST))
        .user_agent("clankemon")
        .build()
        .into();
    let mut address = address.to_string();
    for _ in 0..=MOST_MOVES {
        let mut answer = agent.get(&address).call().ok()?;
        match answer.status().as_u16() {
            200 => {
                let mut text = Vec::new();
                answer.body_mut().as_reader().take(MOST_BYTES).read_to_end(&mut text).ok()?;
                let release: Release = serde_json::from_slice(&text).ok()?;
                let is_real = !release.prerelease && !release.draft;
                return Version::read(&release.tag_name).filter(|_| is_real);
            }
            301 | 302 | 307 | 308 => {
                address = moved_to(&address, answer.headers().get("location")?.to_str().ok()?)?;
            }
            _ => return None,
        }
    }
    None
}

/// Only to another path of the same server.
fn moved_to(from: &str, to: &str) -> Option<String> {
    let host = from.find("://")? + 3;
    let server = &from[..host + from[host..].find('/')?];
    let path = to.strip_prefix(server).unwrap_or(to);
    (path.starts_with('/') && !path.starts_with("//")).then(|| format!("{server}{path}"))
}

#[cfg(test)]
mod tests;
