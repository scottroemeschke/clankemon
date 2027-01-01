//! What went wrong, in `~/.clankemon/log.txt`. It never says what you worked on: see [`clankemon_events::log`], which has
//! the words for that. Here is where the lines are written, what's said about this computer, and what happens in a
//! crash.

use std::{
    collections::HashMap,
    io::{self, Write as _},
    panic::{self, PanicHookInfo},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

use clankemon_events::{
    Event, Settings as Rules,
    log::{Files, Level, Line, clean, crash, read, short, write},
    plugins,
};
use clankemon_mind::{Settings as Ai, Uses};
use gpui::{App, Window};

use crate::kept::{self, Kept};

pub use clankemon_events::log::{debug, failed, info, shows_more, warn};

/// The one of the program. `clankemon-hook` has its own.
const NAME: &str = "log";
const HOOK: &str = "hook";

/// Nothing where nothing is saved, such as in the demo.
static FILES: OnceLock<Option<Files>> = OnceLock::new();
static WRITER: OnceLock<SyncSender<Order>> = OnceLock::new();
/// How many lines had no room, because the disk is too slow.
static LOST: AtomicU64 = AtomicU64::new(0);
/// What's said about this computer, for a report.
static ABOUT: Mutex<Vec<(&'static str, String)>> = Mutex::new(Vec::new());
static WHY_IT_STOPS: Mutex<Option<&'static str>> = Mutex::new(None);

enum Order {
    Write(Line),
    /// Says when everything before it is written.
    Tell(SyncSender<()>),
}

/// From now on, everything is written down, also a crash. The disk may be slow, so a thread does it, and nobody who
/// draws ever waits. In the demo, nothing is saved.
pub fn set_up(is_pretend: bool) {
    let files = kept::home().ok().filter(|_| !is_pretend).map(|home| Files::new(home, NAME));
    _ = FILES.set(files.clone());
    clankemon_events::log::show_more(Rules::load().is_ok_and(|rules| rules.log.more));
    let (sender, orders) = sync_channel(1000);
    let lines = sender.clone();
    clankemon_events::log::to(move |line| {
        if lines.try_send(Order::Write(line)).is_err() {
            LOST.fetch_add(1, Ordering::Relaxed);
        }
    });
    _ = WRITER.set(sender);
    _ = thread::Builder::new().name("log".into()).spawn(move || run(&orders, files.as_ref()));
    if ::log::set_logger(&FromGpui).is_ok() {
        ::log::set_max_level(::log::LevelFilter::Warn);
    }
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        before(info);
        crashed(info);
    }));
}

/// Remembers it for the next start, and for `clankemon-hook`.
pub fn show_more(more: bool) -> anyhow::Result<()> {
    // The demo has no file, and it changes nothing of yours.
    if FILES.get().is_some_and(Option::is_some) {
        clankemon_events::settings::change("log", "more", more)?;
    }
    clankemon_events::log::show_more(more);
    Ok(())
}

/// Every crash arrives here, in whatever thread it happens. If you said yes to that, it's also kept for us.
fn crashed(info: &PanicHookInfo) {
    let frames = frames();
    write(Level::Error, "crash", format_args!("{}\n{}", crash(info), frames.join("\n")));
    finish();
    crate::counts::crashed(info, &frames);
}

fn run(orders: &Receiver<Order>, files: Option<&Files>) {
    let mut said = Said::default();
    while let Ok(order) = orders.recv() {
        let line = match order {
            Order::Write(line) => line,
            Order::Tell(done) => {
                _ = done.send(());
                continue;
            }
        };
        let lost = LOST.swap(0, Ordering::Relaxed);
        let missing =
            (lost > 0).then(|| Line { text: format!("{lost} lines are missing here"), ..line.clone() });
        for line in missing.into_iter().chain(said.once(line, Instant::now())) {
            let line = line.written();
            // Somebody whose disk is full has other problems.
            _ = writeln!(io::stderr(), "{line}");
            _ = files.map(|files| files.add(&line));
        }
    }
}

/// Waits until everything is written, but not for long.
fn finish() {
    let (done, is_done) = sync_channel(1);
    let start = Instant::now();
    let Some(writer) = WRITER.get() else { return };
    while writer.try_send(Order::Tell(done.clone())).is_err() {
        if start.elapsed() > Duration::from_secs(1) {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    _ = is_done.recv_timeout(Duration::from_secs(1));
}

/// Some things go wrong in every picture. They're written the first time, then the 10th, the 100th and so on, and at
/// least once an hour.
#[derive(Default)]
struct Said(HashMap<(&'static str, String), Again>);

struct Again {
    times: u64,
    /// When it was last written, and how often it had happened by then.
    written: (Instant, u64),
}

impl Said {
    const AN_HOUR: Duration = Duration::from_secs(3600);

    fn once(&mut self, mut line: Line, now: Instant) -> Option<Line> {
        // Whoever wants to see more wants to see when each one came.
        if line.level == Level::Debug {
            return Some(line);
        }
        // GPUI has numbers in its texts that are different each time.
        let text = match line.part {
            FromGpui::PART => line.text.chars().filter(|c| !c.is_ascii_digit()).collect(),
            _ => line.text.clone(),
        };
        if self.0.len() > 500 {
            self.0.clear();
        }
        let Some(again) = self.0.get_mut(&(line.part, text.clone())) else {
            self.0.insert((line.part, text), Again { times: 1, written: (now, 1) });
            return Some(line);
        };
        again.times += 1;
        let is_round = again.times >= 10 && again.times == 10u64.pow(again.times.ilog10());
        if !is_round && now.duration_since(again.written.0) < Self::AN_HOUR {
            return None;
        }
        let since = again.times - again.written.1;
        line.text += &format!(" (×{since} since the last time it's here)");
        again.written = (now, again.times);
        Some(line)
    }
}

/// GPUI says what goes wrong with windows and the graphics card. The other libraries are left out: they could have
/// addresses or your texts in what they say.
struct FromGpui;

impl FromGpui {
    const PART: &str = "gpui";
}

impl ::log::Log for FromGpui {
    fn enabled(&self, about: &::log::Metadata) -> bool {
        about.level() <= ::log::Level::Warn && about.target().starts_with("gpui")
    }

    fn log(&self, record: &::log::Record) {
        if self.enabled(record.metadata()) {
            let level = if record.level() == ::log::Level::Error { Level::Error } else { Level::Warn };
            write(level, Self::PART, record.args());
        }
    }

    /// GPUI calls it when Windows signs you out.
    fn flush(&self) {
        finish();
    }
}

/// Who called whom, from the crash on. On Windows, the names are in `clankemon.pdb`. Without that file, there's only how
/// far it is from the start of the program: `llvm-symbolizer --relative-address --obj=clankemon.exe 0x12ab` finds the
/// place in the same build.
fn frames() -> Vec<String> {
    const MOST: usize = 40;
    let trace = backtrace::Backtrace::new();
    let mut lines = Vec::new();
    for frame in trace.frames() {
        for symbol in frame.symbols() {
            let Some(name) = symbol.name() else { continue };
            let place = symbol.filename().zip(symbol.lineno());
            let place = place.map(|(file, line)| format!(" at {}:{line}", short(&file.to_string_lossy())));
            lines.push(format!("{name:#}{}", place.unwrap_or_default()));
        }
        if frame.symbols().iter().all(|symbol| symbol.name().is_none()) {
            let start = frame.module_base_address();
            lines.extend(start.map(|start| format!("+{:#x}", frame.ip().addr() - start.addr())));
        }
    }
    shorten(lines, MOST)
}

/// Without the lines at both ends that are the same in every crash: how Rust comes to us, and how it starts a thread.
fn shorten(mut lines: Vec<String>, most: usize) -> Vec<String> {
    let is_start = |line: &String| {
        ["__rust_begin_short_backtrace", "std::rt::lang_start"].iter().any(|start| line.contains(start))
    };
    if let Some(end) = lines.iter().position(is_start) {
        lines.truncate(end);
    }
    // `catch_unwind` is in the same place as those, but it's at the other end.
    let is_crash = |line: &String| {
        !line.contains("catch_unwind")
            && ["core::panicking::", "std::panicking::", "rust_begin_unwind"].iter().any(|p| line.contains(p))
    };
    let start = lines.iter().take(most).rposition(is_crash).map_or(0, |i| i + 1);
    lines.into_iter().skip(start).take(most).collect()
}

/// The first lines of each start. `is_only_one` is false when another Clankemon may still be running, which writes into
/// the same file.
pub fn starts(is_only_one: bool) {
    if let Some(files) = FILES.get().and_then(Option::as_ref).filter(|_| is_only_one)
        && let Some(end) = how_it_ended(&files.last(200))
    {
        warn("start", end);
    }
    let build = if cfg!(debug_assertions) { ", for developing" } else { "" };
    about("version", format!("{} ({}){build}", env!("CARGO_PKG_VERSION"), env!("CLANKEMON_COMMIT")));
    about("system", clankemon_desktop::about::system());
}

/// If the last time didn't end properly.
fn how_it_ended(last: &[String]) -> Option<String> {
    let (at, part) = last.iter().rev().find_map(|line| read(line))?;
    let how = match part {
        "stop" => return None,
        "crash" => "crashed",
        _ => "was ended from outside, or broke off",
    };
    Some(format!("the last time, it {how}. Its last line is from {at}"))
}

/// Something about this computer. It's written down, and it's in a report too.
pub fn about(what: &'static str, text: impl Into<String>) {
    let text = text.into();
    info("start", format_args!("{what}: {text}"));
    let mut all = ABOUT.lock().unwrap_or_else(|e| e.into_inner());
    match all.iter_mut().find(|(known, _)| *known == what) {
        Some((_, old)) => *old = text,
        None => all.push((what, text)),
    }
}

pub fn about_screens(cx: &App) {
    let main = cx.primary_display().map(|screen| screen.id());
    let screens = cx.displays().into_iter().map(|screen| {
        let area = screen.bounds();
        let [left, top, wide, high] =
            [area.origin.x, area.origin.y, area.size.width, area.size.height].map(|x| f32::from(x).round());
        let is_main = if Some(screen.id()) == main { ", the main one" } else { "" };
        format!("{wide}×{high} at {left},{top}{is_main}")
    });
    let screens: Vec<_> = screens.collect();
    about("screens", if screens.is_empty() { "none".into() } else { screens.join("; ") });
}

/// Only a window knows it. The first one says it for all.
pub fn about_graphics(window: &Window) {
    static IS_KNOWN: AtomicBool = AtomicBool::new(false);
    if IS_KNOWN.swap(true, Ordering::Relaxed) {
        return;
    }
    let card = window.gpu_specs().map_or("unknown".into(), |card| {
        let is_slow = if card.is_software_emulated { ", without a graphics card" } else { "" };
        // Some have a slash in their name, and that looks like a path.
        let name = card.device_name.replace(['/', '\\'], " ");
        format!("{name}, driver {}{is_slow}", card.driver_info)
    });
    about("graphics", format!("{card}, scaling {:.0}%", window.scale_factor() * 100.0));
}

/// Which agents are connected. Looking takes a moment, so it doesn't wait for that.
pub fn about_agents() {
    _ = thread::Builder::new().name("agents".into()).spawn(|| {
        let agents =
            plugins::all().iter().filter_map(|agent| match (agent.is_connected(), agent.is_installed()) {
                (true, _) => Some(format!("{} is connected", agent.id)),
                (false, true) => Some(format!("{} isn't", agent.id)),
                (false, false) => None,
            });
        let agents: Vec<_> = agents.collect();
        about("agents", if agents.is_empty() { "none on this computer".into() } else { agents.join(", ") });
    });
}

/// Never its address or the name of a model: you may have typed something private.
pub fn about_ai(ai: &Ai) {
    let usual = Ai::default();
    let key = |has: bool| if has { "with a key" } else { "without a key" };
    let what = match ai.uses {
        Uses::Nothing => "off".into(),
        Uses::OpenRouter => {
            let is_usual = ai.openrouter.decides == usual.openrouter.decides;
            let model = if is_usual { "the usual model" } else { "another model" };
            format!("OpenRouter, {model}, {}", key(ai.openrouter.key.is_some()))
        }
        Uses::Local => {
            format!("on this computer{}", if ai.local.is_complete() { "" } else { ", incomplete" })
        }
        Uses::Compatible => {
            let is_complete = if ai.compatible.is_complete() { "" } else { ", incomplete" };
            format!("an own address, {}{is_complete}", key(ai.compatible.key.is_some()))
        }
    };
    let limit = ai
        .limit
        .dollars
        .map_or("no limit".into(), |most| format!("at most ${most} a {}", ai.limit.per.name()));
    about("AI model", format!("{what}, {limit}"));
}

/// Only what's different from the beginning.
pub fn about_settings(kept: &Kept) {
    let mut all = differences(kept);
    if let Ok(rules) = Rules::load() {
        let read = rules.read;
        for (list, what) in [
            (&read.block_projects, "folders"),
            (&read.block_tools, "tools"),
            (&read.block_commands, "commands"),
            (&read.block_files, "files"),
        ] {
            if !list.is_empty() {
                all.push(format!("never looks at {} {what}", list.len()));
            }
        }
    } else {
        all.push("config.toml can't be read".into());
    }
    about("settings", if all.is_empty() { "as at the beginning".into() } else { all.join(", ") });
}

fn differences(kept: &Kept) -> Vec<String> {
    let all = |kept: &Kept| match serde_json::to_value(kept) {
        Ok(serde_json::Value::Object(mut all)) => {
            // The name of a screen says which one you have.
            if let Some(anchor) = all.get_mut("anchor").and_then(|anchor| anchor.as_object_mut()) {
                anchor.remove("screen");
            }
            all
        }
        _ => serde_json::Map::new(),
    };
    let usual = all(&Kept::default());
    let new = all(kept).into_iter().filter(|(name, value)| usual.get(name) != Some(value));
    // Places of windows and what we know of updates say nothing here, and the copy has a path.
    let new =
        new.filter(|(name, _)| !["feet", "screen", "window", "took_copy", "updates"].contains(&&**name));
    let new = new.map(|(name, value)| match value.as_f64() {
        Some(number) => format!("{name} {}", (number * 100.0).round() / 100.0),
        None => format!("{name} {}", value.to_string().replace('"', "")),
    });
    new.collect()
}

/// What an agent did, without what it was about.
pub fn event(event: &Event, is_first: bool) {
    let agent = plugins::find(&event.harness).map_or("an unknown agent", |agent| agent.id);
    if is_first {
        info("events", format_args!("the first one from {agent}"));
    }
    if shows_more() {
        let helper = if event.helper.is_some() { ", by a helper" } else { "" };
        debug("events", format_args!("{agent}: {}{helper}", event.kind.name()));
    }
}

/// Call it before the program quits, so that the log can say how it ended.
pub fn will_stop(why: &'static str) {
    WHY_IT_STOPS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(why);
}

/// The last line. Without it, the next start says that something went wrong.
pub fn stops() {
    let why = *WHY_IT_STOPS.lock().unwrap_or_else(|e| e.into_inner());
    info("stop", why.unwrap_or("its last window was closed, or the system ended it"));
    finish();
}

/// The same as [`details`], ready to paste. Pages such as GitHub leave the lines as they are between these.
pub fn report() -> String {
    format!("```text\n{}\n```\n", details())
}

/// Everything that helps with a problem. It's cleaned once more, because older versions were less careful.
pub fn details() -> String {
    finish();
    let mut text: Vec<_> = {
        let about = ABOUT.lock().unwrap_or_else(|e| e.into_inner());
        about.iter().map(|(what, text)| format!("{what}: {text}")).collect()
    };
    for (name, title, lines) in [(NAME, "The program", 60), (HOOK, "What your agents run", 15)] {
        let last = match (FILES.get(), kept::home()) {
            (Some(Some(_)), Ok(home)) => Files::new(home, name).last(lines),
            _ => Vec::new(),
        };
        text.push(format!("\n{title}:"));
        text.extend(if last.is_empty() { vec!["nothing".into()] } else { last });
    }
    let text: Vec<_> = text.iter().map(|line| clean(line).replace("```", "")).collect();
    text.join("\n")
}

/// You sent a bug report or a wish. What you wrote isn't in the log.
pub fn about_report(has_arrived: bool) {
    match has_arrived {
        true => info("report", "sent"),
        false => warn("report", "didn't arrive"),
    }
}

/// The newest file, if there is one.
pub fn file() -> Option<std::path::PathBuf> {
    kept::home().ok().map(|home| Files::new(home, NAME).now()).filter(|file| file.is_file())
}

#[cfg(test)]
mod tests;
