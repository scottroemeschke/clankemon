//! The system's own menu, and the icon in the tray. Windows and macOS share them.

use clankemon_events::log;
use tray_icon::{
    TrayIcon, TrayIconBuilder,
    menu::{
        CheckMenuItem, IsMenuItem, Menu as NativeMenu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem,
        Submenu,
    },
};

use crate::Entry;

/// macOS makes an icon this high, whatever its pixels are. Windows only looks at the pixels.
#[cfg(target_os = "macos")]
pub const POINTS: f64 = 18.0;

pub fn menu(entries: &[Entry]) -> Result<NativeMenu, tray_icon::menu::Error> {
    let menu = NativeMenu::new();
    for entry in entries {
        menu.append(item(entry)?.as_ref())?;
    }
    Ok(menu)
}

fn item(entry: &Entry) -> Result<Box<dyn IsMenuItem>, tray_icon::menu::Error> {
    // Windows underlines the letter after a `&`. Two of them make a real one.
    let plain = |text: &str| text.replace('&', "&&");
    Ok(match entry {
        Entry::Item { id, text } => Box::new(MenuItem::with_id(MenuId::new(id), plain(text), true, None)),
        Entry::Check { id, text, on } => {
            Box::new(CheckMenuItem::with_id(MenuId::new(id), plain(text), true, *on, None))
        }
        Entry::Grey { text } => Box::new(MenuItem::new(plain(text), false, None)),
        Entry::Line => Box::new(PredefinedMenuItem::separator()),
        Entry::Group { text, entries } => {
            let group = Submenu::new(plain(text), true);
            for entry in entries {
                group.append(item(entry)?.as_ref())?;
            }
            Box::new(group)
        }
    })
}

/// The id of what you picked in a menu.
pub fn choice() -> Option<String> {
    Some(MenuEvent::receiver().try_recv().ok()?.id.0)
}

pub struct Tray {
    /// `None` if the system didn't want it.
    icon: Option<TrayIcon>,
    name: &'static str,
    picture: Option<Vec<u8>>,
    needs_you: usize,
}

impl Tray {
    pub fn new(name: &'static str, entries: &[Entry]) -> Self {
        let make = || -> anyhow::Result<_> {
            let tray = TrayIconBuilder::new().with_tooltip(name).with_icon(icon(None, false));
            Ok(tray.with_menu(Box::new(menu(entries)?)).build()?)
        };
        let icon =
            make().inspect_err(|error| log::warn("desktop", format_args!("no tray icon: {error}"))).ok();
        Self { icon, name, picture: None, needs_you: 0 }
    }

    /// It's orange while agents need you, so you see it even when the creature is hidden.
    pub fn show(&mut self, needs_you: usize) {
        let Some(tray) = self.icon.as_ref().filter(|_| needs_you != self.needs_you) else { return };
        self.needs_you = needs_you;
        let text = match needs_you {
            0 => self.name.into(),
            1 => "1 agent needs you".into(),
            n => format!("{n} agents need you"),
        };
        _ = tray.set_icon(Some(icon(self.picture.clone(), needs_you > 0)));
        _ = tray.set_tooltip(Some(text));
    }

    pub fn set_menu(&self, entries: &[Entry]) {
        let Some(tray) = &self.icon else { return };
        match menu(entries) {
            Ok(menu) => tray.set_menu(Some(Box::new(menu))),
            Err(error) => {
                log::warn("desktop", format_args!("can't change the menu of the tray icon: {error}"))
            }
        }
    }

    pub fn set_picture(&mut self, picture: Option<Vec<u8>>) {
        self.picture = picture;
        if let Some(tray) = &self.icon {
            _ = tray.set_icon(Some(icon(self.picture.clone(), self.needs_you > 0)));
        }
    }
}

fn icon(picture: Option<Vec<u8>>, needs_you: bool) -> tray_icon::Icon {
    let (pixels, side) = crate::tray::pixels(picture, needs_you);
    #[cfg(target_os = "macos")]
    let icon = tray_icon::Icon::from_rgba_with_scale(pixels, side, side, f64::from(side) / POINTS);
    #[cfg(not(target_os = "macos"))]
    let icon = tray_icon::Icon::from_rgba(pixels, side, side);
    icon.expect("a square")
}
