//! `clankemon`: the clankemon on your desktop, its egg, and your collection.

// Without this, a release build would open a black console window next to it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actor;
mod arrival;
mod asking;
mod bubbles;
mod companion;
mod corner;
#[cfg_attr(not(feature = "counts"), path = "counts_off.rs")]
mod counts;
mod days;
mod diary;
#[cfg(target_os = "macos")]
mod dock;
mod fonts;
mod game;
mod home;
mod kept;
mod levels;
mod live;
mod lively;
mod log;
mod look;
mod menu;
mod menu_window;
mod motion;
mod moved;
mod music;
mod names;
mod options;
mod outline;
mod picture;
mod pictures;
mod quiet;
mod ready;
mod saving;
mod separate;
mod share;
mod sound;
mod stage;
mod terminal;
mod together;
mod tray;
mod updates;
mod work;

use anyhow::{Context as _, Result};
use clankemon_core::News;
use clankemon_events::pipe::{self, Door};
use gpui::{
    App, AppContext as _, Entity, Global, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions,
};

use crate::{
    actor::Clankemon,
    companion::{Screen, Spot},
    game::{Game, ShowWindow},
    options::Options,
};

fn main() {
    clankemon_events::we_are(clankemon_events::CLANKEMON);
    if std::env::args().skip(1).eq(["--leave"]) {
        log::set_up(false);
        std::process::exit(home::leave().map_or(1, |()| 0));
    }
    let options = match Options::read(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(problem) => {
            eprintln!("{problem}");
            std::process::exit(2);
        }
    };
    if let Some(folder) = &options.separate
        && let Err(error) = separate::set_up(folder)
    {
        eprintln!("--separate: {error:#}");
        std::process::exit(2);
    }
    let is_yours = !options.saves_nothing() && options.separate.is_none();
    let has_moved = is_yours
        && moved::folder().unwrap_or_else(|error| {
            // Without your folder, it would look as if everything was gone.
            clankemon_desktop::tell(menu::PROGRAM, &format!("{error:#}"));
            std::process::exit(1);
        });
    // Only one gets the events, and two would overwrite each other's clankemon. So the first one shows its window.
    let is_running = || {
        clankemon_desktop::let_others_come_to_front();
        pipe::ask_to_open()
    };
    if is_running() {
        eprintln!("it's already running");
        return;
    }
    log::set_up(options.saves_nothing());
    let door = Door::open();
    // A double click too many: the other one started a moment ago.
    if door.is_err() && is_running() {
        return;
    }
    log::starts(door.is_ok());
    if has_moved {
        moved::the_rest(home::hook_program());
    }
    if is_yours {
        std::thread::spawn(|| home::update_beside_prompt(None));
        if let Err(error) = clankemon_desktop::autostart::renew(menu::PROGRAM) {
            log::failed("desktop", "can't renew how it starts with the system", &error);
        }
    }
    // Our windows need a few icons.
    let program = platform().with_assets(menu_window::Icons);
    #[cfg(target_os = "macos")]
    let program = dock::start_without(program);
    program.run(move |cx: &mut App| {
        if let Err(error) = start(options, door, cx) {
            home::cant_start(error, cx);
        }
        // The last one who hears of it, so that saving can still say something.
        cx.on_app_quit(|_| {
            log::stops();
            async {}
        })
        .detach();
    });
}

#[cfg(not(target_os = "linux"))]
fn platform() -> gpui::Application {
    gpui_platform::application()
}

/// On Linux, the creature needs X11: Wayland has no way to put a window somewhere, or above the others. A desktop with
/// Wayland runs X11 programs too, so GPUI only takes Wayland where there's no X server at all, or if you ask for it.
#[cfg(target_os = "linux")]
fn platform() -> gpui::Application {
    let is_set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    if !is_set("DISPLAY") && !is_set("WAYLAND_DISPLAY") {
        // GPUI would run without any window, and nobody would know why.
        eprintln!(
            "Clankemon needs a desktop, and this terminal has none: DISPLAY and WAYLAND_DISPLAY are empty."
        );
        std::process::exit(1);
    }
    // A terminal can also name an X server that's gone, and GPUI would stop there.
    let with_x11 = !is_set("CLANKEMON_WAYLAND") && clankemon_desktop::has_x11();
    gpui_platform::linux(if with_x11 { gpui::WindowingModes::X11 } else { gpui::WindowingModes::all() })
}

struct Chosen(Options);

impl Global for Chosen {}

fn start(options: Options, door: Result<Door>, cx: &mut App) -> Result<()> {
    // The bubble on your desktop has a button too.
    look::set_up(cx);
    // A scene is only for looking at one page, so nobody is on the desktop and changes it.
    let scene = options.scene;
    let demo = options.pretends();
    kept::set_up(options.saves_nothing(), cx);
    if options.muted {
        kept::change(cx, |kept| kept.sounds = false);
    }
    if options.less_motion {
        kept::change(cx, |kept| kept.less_motion = motion::LessMotion::Always);
    }
    motion::set_up(cx);
    log::about_screens(cx);
    log::about_settings(kept::get(cx));
    if !options.saves_nothing() {
        log::about_agents();
    }
    let door = door?;
    counts::set_up(options.saves_nothing(), cx);
    terminal::set_up(cx);
    // Whatever only runs for a picture or a number doesn't call.
    sound::set_up(options.measure.is_some(), cx);
    let game = Game::open(demo, scene, door)?;
    let game = cx.new(|cx| {
        Game::start(cx);
        game
    });
    if options.special && options.pretends().is_some() {
        game.update(cx, |game, cx| game.pretend_to_find_special(cx));
    }
    updates::set_up(options.saves_nothing(), &game, cx);
    if scene == Some(options::Scene::Update) {
        updates::pretend(cx);
    }
    if let Some(copy) = game.read(cx).took_copy().cloned() {
        kept::change(cx, |kept| kept.took_copy = Some(copy));
    }
    cx.subscribe(&game, |game, _: &ShowWindow, cx| home::open(game, home::Page::Home, cx)).detach();
    cx.subscribe(&game, |game, news: &News, cx| {
        // The first one is the one that you chose.
        if matches!(news, News::Hatched { .. }) && game.read(cx).world.creatures().len() > 1 {
            counts::hatched(cx);
        }
    })
    .detach();
    #[cfg(target_os = "macos")]
    dock::set_up(&game, cx);
    let is_first_start = game.read(cx).world.companions().is_empty() && options.show.is_none();
    let is_demo = game.read(cx).is_demo();
    #[cfg(windows)]
    if is_first_start
        && !is_demo
        && let Err(error) = clankemon_desktop::start_menu::add(menu::PROGRAM)
    {
        log::failed("desktop", "it isn't in the start menu", &error);
    }
    let first_page =
        if is_first_start { Some(home::Page::Home) } else { is_demo.then_some(home::Page::Demo) };
    let shows = options.measure.is_none() || options.open.is_some() || is_first_start;
    let opens = options.open.or(first_page).filter(|_| shows && options.menu.is_none());
    let measure = options.measure.filter(|_| is_first_start || scene.is_some());
    cx.set_global(Chosen(options));
    if !is_first_start && scene.is_none() {
        open_companion(&game, cx)?;
    } else {
        terminal::show(terminal::Shows::Nobody, cx);
    }
    if let Some(seconds) = measure {
        cx.spawn(async move |cx| {
            cx.background_executor().timer(seconds).await;
            log::will_stop("it only had to run for a moment");
            cx.update(|cx| cx.quit());
        })
        .detach();
    }
    if let Some(page) = opens {
        home::open(game, page, cx);
    }
    Ok(())
}

/// Opens the window on your desktop, after you've chosen your first one.
pub fn show_companion(game: &Entity<Game>, cx: &mut App) {
    if let Err(error) = open_companion(game, cx) {
        log::failed("desktop", "can't show it on your desktop", &error);
    }
}

fn open_companion(game: &Entity<Game>, cx: &mut App) -> Result<()> {
    let options = cx.global::<Chosen>().0.clone();
    let kept = kept::get(cx).clone();
    let clankemon = match &options.show {
        Some(kind) => Clankemon::new(kind, options.form, options.look.clone())?,
        None => {
            let game = game.read(cx);
            let first = game.world.companions().first().and_then(|id| game.world.creature(*id));
            let first = first.context("nobody is on your desktop")?;
            Clankemon::new(&first.species.to_string(), names::form(first.look()), names::look(first))?
        }
    };
    let height = options.height.unwrap_or_else(|| companion::height_at_start(&kept, cx));
    let size = companion::window_size(&clankemon, height);
    let screens: Vec<_> = cx.displays().iter().map(|d| Screen::new(&**d)).collect();
    let main = cx.primary_display().map(|d| Screen::new(&*d));
    let spot = Spot::new(&kept, size, main.as_ref(), &screens, companion::EACH_SCREEN_STARTS_AT_0);
    let window = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(spot.window(size))),
        // Without it, GPUI takes the main screen, and puts it in the middle.
        display_id: spot.screen,
        titlebar: None,
        focus: false,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        inactive_frame_interval: None,
        ..Default::default()
    };
    let game = game.clone();
    let opened = cx.open_window(window, move |window, cx| {
        log::about_graphics(window);
        cx.new(|cx| companion::Companion::new(game, clankemon, spot, options, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            cx.update(|cx| home::cant_start(error, cx));
        }
    })
    .detach();
    Ok(())
}
