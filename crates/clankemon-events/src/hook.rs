//! What a harness runs on every event. It must never disturb the agent: it prints nothing, always succeeds,
//! and gives up after a second. One harness wants an answer, and gets one that says nothing: `Harness::answer`.

use std::{
    io::{Read as _, Write as _},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result};

use crate::{Kind, Settings, log, pipe, plugins, processes, wsl};

/// Then it gives up. What's left of the second is for the log.
const PATIENCE: Duration = Duration::from_millis(900);
const FOR_THE_LOG: Duration = Duration::from_millis(100);

/// Hands on what the harness wrote to us.
pub fn run(harness: &str) {
    let start = Instant::now();
    let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let Some(harness) = plugins::find(harness) else {
        return log::warn("hook", "an agent that we don't know started it");
    };
    // Before anything can go wrong. If nobody reads it, that's fine too.
    _ = std::io::stdout().write_all(harness.answer.as_bytes()).and_then(|()| std::io::stdout().flush());
    let step = Arc::new(Mutex::new("starts"));
    let now = step.clone();
    let work = std::thread::spawn(move || {
        let does = |what| *now.lock().unwrap_or_else(|e| e.into_inner()) = what;
        match hand_on(harness, at, does) {
            Ok(sent) => log::debug("hook", format_args!("{}: {sent}, {:?}", harness.id, start.elapsed())),
            Err(error) => log::warn("hook", format_args!("{}: {}", harness.id, log::why(&error))),
        }
    });
    wait(&work, PATIENCE.saturating_sub(start.elapsed()));
    if !work.is_finished() {
        let step = *step.lock().unwrap_or_else(|e| e.into_inner());
        let id = harness.id;
        // A slow disk may be the reason, so this mustn't take long either.
        let says = std::thread::spawn(move || {
            log::warn("hook", format_args!("{id}: it gave up after a second, while it {step}"));
        });
        wait(&says, FOR_THE_LOG);
    }
}

fn wait(work: &std::thread::JoinHandle<()>, most: Duration) {
    let start = Instant::now();
    while !work.is_finished() && start.elapsed() < most {
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Says what was sent, without what's in it.
fn hand_on(harness: &plugins::Harness, at: u64, does: impl Fn(&'static str)) -> Result<String> {
    does("waited for the agent's text");
    let mut text = Vec::new();
    std::io::stdin().read_to_end(&mut text).context("can't read what the agent says")?;
    does("read your settings");
    let settings = Settings::load();
    log::show_more(settings.as_ref().is_ok_and(|settings| settings.log.more));
    let settings = settings.map(|settings| settings.read).unwrap_or_else(|error| {
        log::failed("hook", "everything is hidden, because the settings can't be read", &error);
        crate::settings::Read::nothing()
    });
    does("read the agent's text");
    let mut report = serde_json::from_slice(&text)
        .with_context(|| format!("can't understand what the agent says, {} bytes", text.len()))?;
    wsl::translate(&mut report);
    let events = harness.events(&report, at);
    let all = events.len();
    let mut events: Vec<_> = events.into_iter().filter_map(|event| settings.check(event)).collect();
    // Looking them up takes a few milliseconds, and they stay the same while a session runs.
    let mut above = None;
    for event in &mut events {
        if matches!(event.kind, Kind::SessionStart { .. } | Kind::UserInput { .. }) {
            event.processes = above.get_or_insert_with(processes::above_us).clone();
        }
    }
    if events.is_empty() {
        return Ok(
            if all == 0 { "nothing that we need" } else { "in a folder that it never looks at" }.into()
        );
    }
    does("talked to the program");
    pipe::send(&events).context("can't reach the program. Is it running?")?;
    Ok(events.iter().map(|event| event.kind.name()).collect::<Vec<_>>().join(", "))
}
