//! Only for a Mac: the icon in the Dock and the menu at the top of the screen. Both are only there while our window is
//! open. Otherwise, the creature and its head in the menu bar are enough.

use clankemon_desktop::on_reopen;
use gpui::{
    ActivationPolicy, App, Application, Entity, KeyBinding, Menu, MenuItem, QuitMode, WindowingRequest,
    actions,
};

use crate::{
    game::Game,
    home::{self, Page},
    menu::PROGRAM,
};

actions!(clankemon, [Quit, Hide, CloseWindow]);

/// The start without an icon in the Dock. And when the last window closes before you've chosen your first clankemon, it
/// ends, as on Windows.
pub fn start_without(program: Application) -> Application {
    // Despite its name, windows are still drawn.
    program.with_windowing(WindowingRequest::Headless).with_quit_mode(QuitMode::LastWindowClosed)
}

pub fn set_up(game: &Entity<Game>, cx: &mut App) {
    cx.on_action(|_: &Quit, cx| {
        crate::log::will_stop("you chose Quit");
        cx.quit();
    });
    // The creature stays.
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &CloseWindow, cx| home::close(cx));
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
    ]);
    cx.set_menus([
        Menu::new(PROGRAM).items([
            MenuItem::action(format!("Hide {PROGRAM}"), Hide),
            MenuItem::separator(),
            MenuItem::action(format!("Quit {PROGRAM}"), Quit),
        ]),
        Menu::new("Window").items([MenuItem::action("Close", CloseWindow)]),
    ]);
    cx.on_window_closed(|cx, _| {
        if !home::is_open(cx) {
            cx.set_activation_policy(ActivationPolicy::Accessory);
        }
    })
    .detach();
    let (game, cx) = (game.clone(), cx.to_async());
    on_reopen(move || cx.update(|cx| home::open(game.clone(), Page::Home, cx)));
}

/// Our window opens, so there's an icon, and we're the active program.
pub fn appear(cx: &mut App) {
    cx.set_activation_policy(ActivationPolicy::Regular);
    cx.activate(true);
}
