//! The clankemon's menu, and the smaller one of the tray icon.

use anyhow::Result;
use clankemon_core::Form;
use clankemon_desktop::{Entry, SYSTEM, autostart};
use clankemon_events::Clock;

use crate::{
    kept::{Behind, Kept},
    log,
    quiet::{self, Quiet},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Quit,
    ShowOrHide,
    Open,
    /// The page of the one on your desktop.
    ItsPage,
    /// The same page, where you can write its nickname right away.
    Nickname,
    /// Somebody else should come.
    Change,
    /// You picked a session, by its id.
    Session(String),
    /// How high you want a grown-up.
    Size(u32),
    /// One of the forms that it has reached.
    Appearance(Form),
    AlwaysClankemon(bool),
    Behind(Behind),
    /// These change to the opposite.
    OnTop,
    HidesFromCaptures,
    Sounds,
    Quiet(Quiet),
}

const QUIT: &str = "quit";
const SHOW_OR_HIDE: &str = "show-or-hide";
const OPEN: &str = "open";
const PAGE: &str = "page";
const NICKNAME: &str = "nickname";
const CHANGE: &str = "change";
const SOUNDS: &str = "sounds";
const QUIET: &str = "quiet";
const START: &str = "start-with-windows";
/// What people on a Mac expect to read. The settings have both lines too.
pub const STARTS: &str = if ON_A_MAC {
    "Start with your Mac"
} else if ON_LINUX {
    "Start with your computer"
} else {
    "Start with Windows"
};
/// The newer programs on a Mac see everything, so we don't promise it.
pub const HIDES: &str =
    if ON_A_MAC { "Hide from older screen recorders" } else { "Hide in screenshots and screen sharing" };
const ON_A_MAC: bool = cfg!(target_os = "macos");
/// Linux can't keep a window out of screenshots, and there it's always on top. So nobody is asked.
pub const ON_LINUX: bool = cfg!(target_os = "linux");
const SIZE: &str = "size";
const APPEARANCE: &str = "appearance";
const SESSION: &str = "session";
const WHO: &str = "who";
const BEHIND: &str = "behind";
const ON_TOP: &str = "on-top";
const CAPTURES: &str = "captures";
/// Its name in the list of programs that start with the computer.
pub const PROGRAM: &str = "Clankemon";

const ALL_SIZES: [(u32, &str); 6] =
    [(90, "Tiny"), (150, "Small"), (210, "Normal"), (280, "Large"), (380, "Very large"), (HUGE, "Huge")];
/// How high a grown-up is. A huge one has to be behind all windows, and Linux can't do that.
pub const SIZES: &[(u32, &str)] = if ON_LINUX { ALL_SIZES.split_at(5).0 } else { &ALL_SIZES };
/// It fills the screen that it's on, however high that is. Whoever goes back to an older version gets one of this size.
pub const HUGE: u32 = 1000;

pub const BEHINDS: [(Behind, &str); 3] =
    [(Behind::Nothing, "None"), (Behind::Light, "Light"), (Behind::Dark, "Dark")];

const FORMS: [(Form, &str); 3] = [(Form::Baby, "Baby"), (Form::Grown, "Evolved"), (Form::Last, "Final form")];

const QUIETS: [(Quiet, &str); 3] =
    [(Quiet::ForAnHour, "hour"), (Quiet::UntilTomorrow, "tomorrow"), (Quiet::End, "end")];

/// For the tray icon.
pub fn small(kept: &Kept, now: &Clock) -> Vec<Entry> {
    let mut menu = vec![Entry::item(OPEN, "Open Clankemon"), Entry::item(SHOW_OR_HIDE, "Show or hide")];
    menu.extend(quiet(kept, now));
    menu.extend([mute(kept), Entry::item(QUIT, "Quit")]);
    menu
}

/// A break from it, or its end.
fn quiet(kept: &Kept, now: &Clock) -> Vec<Entry> {
    match quiet::ends_at(kept, now) {
        Some(time) => vec![Entry::item(format!("{QUIET}:end"), format!("Quiet until {time}. Turn off"))],
        None => vec![
            Entry::item(format!("{QUIET}:hour"), "Quiet for an hour"),
            Entry::item(format!("{QUIET}:tomorrow"), "Quiet until tomorrow"),
        ],
    }
}

fn mute(kept: &Kept) -> Entry {
    Entry::check(SOUNDS, "Mute all sounds", !kept.sounds)
}

/// Sessions are pairs of an id and the text to show. `name` is the one of your clankemon, with its form, and how it
/// looks right now.
pub fn all(
    sessions: Vec<(String, String)>,
    name: &str,
    forms: Option<(Form, Form)>,
    height: u32,
    kept: &Kept,
    now: &Clock,
) -> Vec<Entry> {
    if kept.setup.is_some() {
        return during_setup(height, kept);
    }
    let mut menu: Vec<_> = sessions.into_iter().map(|(id, text)| Entry::item(session(&id), text)).collect();
    if !menu.is_empty() {
        menu.push(Entry::Line);
    }
    if forms.is_some() {
        menu.push(Entry::item(PAGE, "View profile"));
        menu.push(Entry::item(NICKNAME, "Nickname"));
        menu.push(Entry::item(CHANGE, "Change"));
        menu.push(Entry::Line);
    }
    let who = |always: bool, text: String| {
        Entry::check(format!("{WHO}:{always}"), text, kept.always_clankemon == always)
    };
    menu.push(Entry::group(
        "On your desktop",
        vec![who(false, "Show the egg while it matures".into()), who(true, format!("Always {name}"))],
    ));
    if let Some((reached, look)) = forms {
        let form = |(form, name): &(Form, &str)| match *form <= reached {
            true => Entry::check(format!("{APPEARANCE}:{name}"), *name, *form == look),
            false => Entry::grey(*name),
        };
        menu.push(Entry::group("Evolution", FORMS.iter().map(form).collect()));
    }
    menu.extend(looks(height, kept));
    menu.push(Entry::Line);
    menu.extend(quiet(kept, now));
    menu.push(Entry::Line);
    if !ON_LINUX {
        menu.push(on_top(kept));
        menu.push(Entry::check(CAPTURES, HIDES, kept.hides_from_captures));
    }
    menu.push(mute(kept));
    menu.push(Entry::check(START, STARTS, autostart::is_on(PROGRAM)));
    menu.push(Entry::Line);
    menu.push(Entry::item(OPEN, "Open Clankemon"));
    menu.push(Entry::item(SHOW_OR_HIDE, "Show or hide"));
    menu.push(Entry::item(QUIT, "Quit"));
    menu
}

/// Nobody could work with a huge one in front of everything.
fn on_top(kept: &Kept) -> Entry {
    match kept.is_huge() {
        true => Entry::grey("Always on top"),
        false => Entry::check(ON_TOP, "Always on top", kept.on_top),
    }
}

/// Its size, and what's behind it.
fn looks(height: u32, kept: &Kept) -> [Entry; 2] {
    let size = |(h, name): &(u32, &str)| Entry::check(format!("{SIZE}:{h}"), *name, *h == height);
    let behind =
        |(b, name): &(Behind, &str)| Entry::check(format!("{BEHIND}:{name}"), *name, *b == kept.behind);
    [
        Entry::group("Size", SIZES.iter().map(size).collect()),
        Entry::group("Background", BEHINDS.iter().map(behind).collect()),
    ]
}

/// The same lines in the same places, but whatever needs a finished setup is grey.
fn during_setup(height: u32, kept: &Kept) -> Vec<Entry> {
    let mut menu = vec![Entry::item(OPEN, "Continue setup"), Entry::Line];
    menu.extend(["View profile", "Nickname", "Change", "On your desktop", "Evolution"].map(Entry::grey));
    menu.extend(looks(height, kept));
    menu.extend([
        Entry::Line,
        Entry::grey("Quiet for an hour"),
        Entry::grey("Quiet until tomorrow"),
        Entry::Line,
    ]);
    if !ON_LINUX {
        menu.push(on_top(kept));
        menu.push(Entry::check(CAPTURES, HIDES, kept.hides_from_captures));
    }
    menu.extend([mute(kept), Entry::grey(STARTS), Entry::Line]);
    menu.extend([Entry::item(SHOW_OR_HIDE, "Show or hide"), Entry::item(QUIT, "Quit")]);
    menu
}

/// From the menu, and from the settings.
pub fn start_with_windows(on: bool) -> Result<()> {
    // The real one would lose its place.
    anyhow::ensure!(!crate::separate::is_separate(), "A test copy can\u{2019}t do that.");
    autostart::turn(PROGRAM, on).inspect_err(|error| {
        log::failed("desktop", format_args!("can't change if it starts with {SYSTEM}"), error)
    })
}

/// The id of a session's line.
pub fn session(id: &str) -> String {
    format!("{SESSION}:{id}")
}

/// What you picked. [`STARTS`] is done right here.
pub fn choice(id: String) -> Option<Choice> {
    if id == START {
        // The check mark shows what came of it, and the log says why.
        _ = start_with_windows(!autostart::is_on(PROGRAM));
        return None;
    }
    match id.split_once(':') {
        Some((SESSION, id)) => Some(Choice::Session(id.into())),
        Some((SIZE, height)) => height.parse().ok().map(Choice::Size),
        Some((APPEARANCE, name)) => FORMS.iter().find(|f| f.1 == name).map(|f| Choice::Appearance(f.0)),
        Some((WHO, always)) => Some(Choice::AlwaysClankemon(always == "true")),
        Some((BEHIND, name)) => BEHINDS.iter().find(|b| b.1 == name).map(|b| Choice::Behind(b.0)),
        Some((QUIET, how)) => QUIETS.iter().find(|q| q.1 == how).map(|q| Choice::Quiet(q.0)),
        _ if id == ON_TOP => Some(Choice::OnTop),
        _ if id == CAPTURES => Some(Choice::HidesFromCaptures),
        _ if id == OPEN => Some(Choice::Open),
        _ if id == PAGE => Some(Choice::ItsPage),
        _ if id == NICKNAME => Some(Choice::Nickname),
        _ if id == CHANGE => Some(Choice::Change),
        _ if id == SOUNDS => Some(Choice::Sounds),
        _ if id == QUIT => Some(Choice::Quit),
        _ if id == SHOW_OR_HIDE => Some(Choice::ShowOrHide),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_menus_say_once_if_all_sounds_are_off() {
        for sounds in [true, false] {
            let kept = Kept { sounds, ..Kept::default() };
            let mute = Entry::check(SOUNDS, "Mute all sounds", !sounds);
            let now = Clock::now();
            for menu in [small(&kept, &now), all(vec![], "Your clankemon", None, 210, &kept, &now)] {
                assert_eq!(menu.iter().filter(|entry| **entry == mute).count(), 1, "{menu:?}");
            }
        }
        assert_eq!(choice(SOUNDS.into()), Some(Choice::Sounds));
    }

    #[test]
    fn both_menus_begin_the_quiet_and_end_it() {
        let now = Clock { now: 1_798_209_600_000, day: 155_586, hour: 14.0 + 40.0 / 60.0, month: 12 };
        let lines = |kept: &Kept| {
            let menus = [small(kept, &now), all(vec![], "Your clankemon", None, 210, kept, &now)];
            menus.map(|menu| {
                let quiet = menu.into_iter().filter_map(|entry| match entry {
                    Entry::Item { id, text } if text.starts_with("Quiet") => Some((text, choice(id))),
                    _ => None,
                });
                quiet.collect::<Vec<_>>()
            })
        };
        let begins = vec![
            ("Quiet for an hour".into(), Some(Choice::Quiet(Quiet::ForAnHour))),
            ("Quiet until tomorrow".into(), Some(Choice::Quiet(Quiet::UntilTomorrow))),
        ];
        assert_eq!(lines(&Kept::default()), [begins.clone(), begins]);
        let kept = Kept { quiet_until: Quiet::ForAnHour.until(&now), ..Kept::default() };
        let ends = vec![("Quiet until 15:40. Turn off".into(), Some(Choice::Quiet(Quiet::End)))];
        assert_eq!(lines(&kept), [ends.clone(), ends]);
    }

    #[test]
    fn during_the_setup_only_its_looks_and_the_basics_work() {
        let kept = Kept { setup: Some(crate::home::Step::Ai), ..Kept::default() };
        let forms = Some((Form::Baby, Form::Baby));
        let menu = all(vec![("1".into(), "a session".into())], "Lugg", forms, 210, &kept, &Clock::now());
        let works = |entry: &Entry| match entry {
            Entry::Item { text, .. } | Entry::Check { text, .. } | Entry::Group { text, .. } => {
                Some(text.clone())
            }
            Entry::Grey { .. } | Entry::Line => None,
        };
        let works: Vec<_> = menu.iter().filter_map(works).collect();
        let mut expected = vec!["Continue setup", "Size", "Background"];
        if !ON_LINUX {
            expected.extend(["Always on top", HIDES]);
        }
        expected.extend(["Mute all sounds", "Show or hide", "Quit"]);
        assert_eq!(works, expected);
        assert_eq!(choice(OPEN.into()), Some(Choice::Open));
    }

    #[test]
    fn a_form_that_it_hasnt_reached_is_grey() {
        let forms = Some((Form::Grown, Form::Baby));
        let menu = all(vec![], "Your clankemon", forms, 210, &Kept::default(), &Clock::now());
        let Some(Entry::Group { entries, .. }) =
            menu.iter().find(|e| matches!(e, Entry::Group { text, .. } if text == "Evolution"))
        else {
            panic!("{menu:?}")
        };
        let expected = [
            Entry::check("appearance:Baby", "Baby", true),
            Entry::check("appearance:Evolved", "Evolved", false),
            Entry::grey("Final form"),
        ];
        assert_eq!(entries, &expected);
        assert_eq!(choice("appearance:Baby".into()), Some(Choice::Appearance(Form::Baby)));
    }
}
