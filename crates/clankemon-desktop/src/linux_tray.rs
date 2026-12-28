//! The icon in the tray of a Linux desktop, and its menu. Both go over D-Bus, as a StatusNotifierItem: KDE Plasma,
//! Xfce, Cinnamon and Waybar show it by themselves, and GNOME only with an extension. If nobody shows it, nothing
//! happens, and it appears as soon as somebody does.

use std::sync::mpsc::{Receiver, Sender, channel};

use ksni::{
    MenuItem,
    blocking::{Handle, TrayMethods as _},
    menu::{CheckmarkItem, StandardItem, SubMenu},
};

use crate::Entry;

pub struct Tray {
    /// `None` without D-Bus.
    icon: Option<Handle<Icon>>,
    picked: Receiver<String>,
    needs_you: usize,
}

struct Icon {
    name: &'static str,
    entries: Vec<Entry>,
    picture: Option<Vec<u8>>,
    needs_you: usize,
    picks: Sender<String>,
}

impl Tray {
    pub fn new(name: &'static str, entries: &[Entry]) -> Self {
        let (picks, picked) = channel();
        let icon = Icon { name, entries: entries.to_vec(), picture: None, needs_you: 0, picks };
        // A tray that comes later, or after the desktop was started again, also gets it.
        let icon = icon
            .assume_sni_available(true)
            .spawn()
            .inspect_err(|error| eprintln!("no tray icon: {error}"))
            .ok();
        Self { icon, picked, needs_you: 0 }
    }

    /// The id of what you picked in its menu.
    pub fn choice(&self) -> Option<String> {
        self.picked.try_recv().ok()
    }

    /// It has an orange dot while agents need you, so you see it even when the creature is hidden.
    pub fn show(&mut self, needs_you: usize) {
        if needs_you != self.needs_you {
            self.needs_you = needs_you;
            self.change(move |icon| icon.needs_you = needs_you);
        }
    }

    pub fn set_menu(&self, entries: &[Entry]) {
        let entries = entries.to_vec();
        self.change(move |icon| icon.entries = entries);
    }

    pub fn set_picture(&self, picture: Option<Vec<u8>>) {
        self.change(move |icon| icon.picture = picture);
    }

    /// The desktop hears about it afterwards.
    fn change(&self, change: impl FnOnce(&mut Icon)) {
        if let Some(icon) = &self.icon {
            icon.update(change);
        }
    }
}

impl ksni::Tray for Icon {
    fn id(&self) -> String {
        self.name.to_lowercase()
    }

    fn title(&self) -> String {
        match self.needs_you {
            0 => self.name.into(),
            1 => "1 agent needs you".into(),
            n => format!("{n} agents need you"),
        }
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: self.title(), ..Default::default() }
    }

    fn status(&self) -> ksni::Status {
        if self.needs_you > 0 { ksni::Status::NeedsAttention } else { ksni::Status::Active }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let (pixels, side) = crate::tray::pixels(self.picture.clone(), self.needs_you > 0);
        vec![ksni::Icon { width: side as i32, height: side as i32, data: opacity_first(pixels) }]
    }

    /// Some desktops show another icon while something needs you, and it's the same one here.
    fn attention_icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon_pixmap()
    }

    /// A left click does what the first line of the menu does: it opens the window.
    fn activate(&mut self, _: i32, _: i32) {
        let first = self.entries.iter().find_map(|entry| match entry {
            Entry::Item { id, .. } => Some(id.clone()),
            _ => None,
        });
        if let Some(id) = first {
            _ = self.picks.send(id);
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        self.entries.iter().map(line).collect()
    }
}

fn line(entry: &Entry) -> MenuItem<Icon> {
    // An underscore marks the letter for the keyboard. Two of them make a real one.
    let plain = |text: &str| text.replace('_', "__");
    let picks = |id: &str| -> Box<dyn Fn(&mut Icon) + Send> {
        let id = id.to_string();
        Box::new(move |icon: &mut Icon| _ = icon.picks.send(id.clone()))
    };
    match entry {
        Entry::Item { id, text } => {
            StandardItem { label: plain(text), activate: picks(id), ..Default::default() }.into()
        }
        Entry::Check { id, text, on } => {
            CheckmarkItem { label: plain(text), checked: *on, activate: picks(id), ..Default::default() }
                .into()
        }
        Entry::Grey { text } => {
            StandardItem { label: plain(text), enabled: false, ..Default::default() }.into()
        }
        Entry::Line => MenuItem::Separator,
        Entry::Group { text, entries } => {
            SubMenu { label: plain(text), submenu: entries.iter().map(line).collect(), ..Default::default() }
                .into()
        }
    }
}

/// From red, green, blue and opacity to what a tray wants: opacity first.
fn opacity_first(mut pixels: Vec<u8>) -> Vec<u8> {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.rotate_right(1);
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tray_gets_its_colors_in_its_own_order() {
        assert_eq!(opacity_first(vec![1, 2, 3, 255, 4, 5, 6, 128]), [255, 1, 2, 3, 128, 4, 5, 6]);
    }

    #[test]
    fn the_menu_of_the_tray_has_every_kind_of_line() {
        let entries = [
            Entry::item("open", "Open_it"),
            Entry::check("mute", "Mute", true),
            Entry::grey("Nothing"),
            Entry::Line,
            Entry::group("More", vec![Entry::item("quit", "Quit")]),
        ];
        let lines: Vec<_> = entries.iter().map(line).collect();
        assert!(matches!(&lines[0], MenuItem::Standard(it) if it.label == "Open__it" && it.enabled));
        assert!(matches!(&lines[1], MenuItem::Checkmark(it) if it.checked));
        assert!(matches!(&lines[2], MenuItem::Standard(it) if !it.enabled));
        assert!(matches!(&lines[3], MenuItem::Separator));
        assert!(matches!(&lines[4], MenuItem::SubMenu(it) if it.submenu.len() == 1));
    }

    #[test]
    fn a_click_on_the_icon_picks_the_first_line() {
        let (picks, picked) = channel();
        let entries =
            vec![Entry::grey("Clankemon"), Entry::item("open", "Open"), Entry::item("quit", "Quit")];
        let mut icon = Icon { name: "Clankemon", entries, picture: None, needs_you: 0, picks };
        ksni::Tray::activate(&mut icon, 0, 0);
        let MenuItem::Standard(quit) = line(&icon.entries[2]) else { panic!("it's a plain line") };
        (quit.activate)(&mut icon);
        assert_eq!(picked.try_iter().collect::<Vec<_>>(), ["open", "quit"]);
    }
}
