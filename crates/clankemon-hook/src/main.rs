//! `clankemon-hook`: your agent runs `clankemon-hook hook claude-code` on every event. It hands the event to
//! `clankemon`. It's its own small program, so that it starts at once.
//!
//! `clankemon-hook show` is for you: it shows the one from your desktop in a terminal.

mod show;

use clankemon_events::log;

fn main() {
    clankemon_events::we_are(clankemon_events::CLANKEMON);
    write_down_problems();
    let args: Vec<_> = std::env::args().skip(1).collect();
    match &args[..] {
        [hook, harness] if hook == "hook" => clankemon_events::hook::run(harness),
        [show, options @ ..] if show == "show" => std::process::exit(show::run(options)),
        _ => {}
    }
}

/// Into its own log, `hook.txt`. It's silent when that doesn't work, and also when it crashes: your agent would read
/// what it prints.
fn write_down_problems() {
    if let Some(home) = clankemon_events::home() {
        let files = log::Files::new(home, "hook");
        log::to(move |line| _ = files.add_or_count(&line));
        log::show_more(false);
    }
    std::panic::set_hook(Box::new(|info| log::error("crash", log::crash(info))));
}
