//! Whoever is on your desktop also shows in a terminal. For that, we write who it is and its pictures into a file, each
//! time that something changes. Who shows it then isn't our business: [`clankemon_events::terminal`].

use std::{
    collections::BTreeMap,
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread::JoinHandle,
    time::{Duration, SystemTime},
};

use clankemon_art::{
    Form, Move,
    looks::Look,
    typed::{self, Egg, Picture, Rgb, Typed},
};
use clankemon_events::terminal::{self, BEATS, Now, Run, VERSION};
use gpui::{App, Global};

/// All movements that somebody can do there. It has no mouth to talk with.
const MOVES: [Move; 6] =
    [Move::Idle, Move::Working, Move::NeedsYou, Move::Stuck, Move::Celebrating, Move::Sleeping];

/// How often it looks if the file is too old. A clock that stops while the computer sleeps can't tell us that, so right
/// after waking up, everybody else has to wait this long.
const LOOKS: Duration = Duration::from_secs(2);

/// What a terminal shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Shows {
    Nobody,
    /// `None` when it hatches.
    Egg(Egg, Option<Move>),
    Clankemon {
        kind: String,
        form: Form,
        look: Look,
        name: String,
        level: Option<u32>,
        /// For a moment, instead of its name.
        says: Option<String>,
        does: Move,
    },
}

#[derive(Default)]
struct Terminal {
    last: Option<Shows>,
    /// Writing can take a moment, so somebody else does it. When this is gone, they write that we're gone.
    writer: Option<(Sender<Shows>, JoinHandle<()>)>,
}

impl Global for Terminal {}

pub fn set_up(cx: &mut App) {
    // A test with its own connection runs next to your real one, and would write into its file.
    let is_set = |name: &str| std::env::var_os(name).is_some();
    let is_test = is_set("CLANKEMON_PIPE") && !is_set("CLANKEMON_HOME");
    let (sender, shows) = channel();
    let thread = std::thread::Builder::new().name("terminal".into());
    let writer = match is_test {
        true => None,
        false => thread.spawn(move || write_all(&shows)).ok().map(|thread| (sender, thread)),
    };
    cx.set_global(Terminal { last: None, writer });
    cx.on_app_quit(|cx| {
        if let Some((sender, thread)) = cx.global_mut::<Terminal>().writer.take() {
            drop(sender);
            _ = thread.join();
        }
        async {}
    })
    .detach();
}

/// Call this as often as you like. It only writes something when it's different.
pub fn show(shows: Shows, cx: &mut App) {
    if cx.global::<Terminal>().last.as_ref() == Some(&shows) {
        return;
    }
    let terminal = cx.global_mut::<Terminal>();
    if let Some((sender, _)) = &terminal.writer {
        _ = sender.send(shows.clone());
    }
    terminal.last = Some(shows);
}

fn write_all(shows: &Receiver<Shows>) {
    let (mut last, mut beat) = (Now::default(), SystemTime::now());
    loop {
        let done = match shows.recv_timeout(LOOKS) {
            Ok(mut new) => {
                // Only the last one counts.
                while let Ok(newer) = shows.try_recv() {
                    new = newer;
                }
                last = now(&new);
                last.write()
            }
            // Somebody may have deleted the file.
            Err(RecvTimeoutError::Timeout)
                if last.is_running && beat.elapsed().map_or(true, |age| age >= BEATS) =>
            {
                terminal::touch().or_else(|_| last.write())
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        beat = SystemTime::now();
        failed(done);
    }
    failed(Now { version: VERSION, ..Now::default() }.write());
}

fn failed(done: anyhow::Result<()>) {
    if let Err(error) = done {
        crate::log::failed("terminal", "can't write what a terminal shows", &error);
    }
}

fn now(shows: &Shows) -> Now {
    let now = Now { version: VERSION, is_running: true, ..Now::default() };
    let idle = Move::Idle.file().to_string();
    match shows {
        Shows::Nobody => {
            let still = Typed::nobody().acts(Move::Idle).into_iter().take(1).collect();
            with(Now { who: "nobody".into(), does: idle, ..now }, vec![("idle", still)])
        }
        Shows::Egg(egg, does) => {
            let mut all = MOVES.map(|does| (does.file(), egg.acts(does))).to_vec();
            all.push(("hatching", egg.hatches()));
            let does = does.map_or("hatching", Move::file);
            with(Now { who: "egg".into(), does: does.into(), ..now }, all)
        }
        Shows::Clankemon { kind, form, look, name, level, says, does } => {
            let typed = Typed::of(kind, *form).unwrap_or_else(Typed::somebody).looks(kind, look);
            let all = MOVES.map(|does| {
                let pictures = typed.acts(does);
                (does.file(), if look.is_holo { typed::shimmers(pictures) } else { pictures })
            });
            // You can call it anything, but it mustn't give orders to your terminal.
            let name = name.chars().filter(|c| !c.is_control()).collect();
            let now = Now {
                who: "clankemon".into(),
                kind: Some(kind.clone()),
                form: Some(form.file().into()),
                name: Some(name),
                level: *level,
                says: says.clone(),
                does: does.file().into(),
                ..now
            };
            with(now, all.into())
        }
    }
}

fn with(now: Now, moves: Vec<(&str, Vec<Picture>)>) -> Now {
    let moves: BTreeMap<_, Vec<_>> =
        moves.into_iter().map(|(does, all)| (does.to_string(), all.iter().map(picture).collect())).collect();
    let first = moves.values().flatten().next();
    let high = first.map_or(0, |p: &clankemon_events::terminal::Picture| p.lines.len());
    let wide = first.and_then(|p| p.lines.first()).map_or(0, String::len);
    Now { wide, high, moves, ..now }
}

fn picture(picture: &Picture) -> clankemon_events::terminal::Picture {
    let mut colors: Vec<Run> = Vec::new();
    for (y, row) in picture.rows.iter().enumerate() {
        let mut last: Option<Rgb> = None;
        for (x, (c, color)) in row.iter().enumerate() {
            match color {
                // You don't see the color of a space, so it doesn't end anything.
                _ if *c == ' ' => {}
                None => last = None,
                Some(color) if last == Some(*color) => {
                    if let Some(run) = colors.last_mut() {
                        run.2 = x + 1 - run.1;
                    }
                }
                Some([r, g, b]) => {
                    colors.push(Run(y, x, 1, format!("#{r:02x}{g:02x}{b:02x}")));
                    last = *color;
                }
            }
        }
    }
    let lines = picture.rows.iter().map(|row| row.iter().map(|(c, _)| *c).collect());
    clankemon_events::terminal::Picture {
        ms: (picture.seconds * 1000.0).round() as u64,
        lines: lines.collect(),
        colors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tugg(is_holo: bool) -> Shows {
        Shows::Clankemon {
            kind: "tugg".into(),
            form: Form::Last,
            look: Look { is_holo, ..Look::default() },
            name: "Bo\u{1b}[31m".into(),
            level: Some(38),
            says: Some("Level 38!".into()),
            does: Move::NeedsYou,
        }
    }

    #[test]
    fn everybody_is_in_it_with_every_movement() {
        let egg = Egg { shell: [200, 80, 40], pattern: [20, 200, 90], is_soon: true };
        let eggs = [Shows::Egg(egg, None), Shows::Egg(egg, Some(Move::NeedsYou))];
        for shows in eggs.into_iter().chain([Shows::Nobody, tugg(false), tugg(true)]) {
            let now = now(&shows);
            assert!(now.is_running && now.wide <= typed::WIDEST && now.high <= typed::HIGHEST);
            assert!(now.moves.contains_key("idle") && now.moves.contains_key(&now.does), "{shows:?}");
            for p in now.moves.values().flatten() {
                assert!(p.ms > 0 && p.lines.len() == now.high);
                assert!(p.lines.iter().all(|line| line.is_ascii() && line.len() == now.wide));
                for Run(line, column, count, _) in &p.colors {
                    assert!(*line < now.high && column + count <= now.wide && *count > 0);
                }
            }
            let size = serde_json::to_vec(&now).unwrap().len();
            assert!(size < 80_000, "{size} bytes for {shows:?}");
        }
    }

    #[test]
    fn an_egg_doesnt_say_whos_in_it() {
        let egg = Egg { shell: [200, 80, 40], pattern: [20, 200, 90], is_soon: false };
        let now = now(&Shows::Egg(egg, Some(Move::Working)));
        assert_eq!((&*now.who, &*now.does), ("egg", "working"));
        assert_eq!((now.kind, now.form, now.name, now.level, now.says), (None, None, None, None, None));
    }

    #[test]
    fn a_name_gives_no_orders_to_the_terminal() {
        let now = now(&tugg(false));
        assert_eq!((now.name.as_deref(), now.level, &*now.does), (Some("Bo[31m"), Some(38), "needs-you"));
        assert_eq!(now.says.as_deref(), Some("Level 38!"));
        assert_eq!(now.moves.len(), 6);
    }
}
