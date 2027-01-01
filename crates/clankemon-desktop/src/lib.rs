//! What GPUI can't do on each system: letting clicks through, dragging a window without a title bar, the
//! tray icon and menus, small windows that open at the mouse, and bringing another program's window to the front.

pub mod about;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
#[cfg_attr(target_os = "macos", path = "autostart_mac.rs")]
#[cfg_attr(target_os = "linux", path = "autostart_linux.rs")]
pub mod autostart;
/// The one for a Mac is only text and a file, so its tests run on Linux too.
#[cfg(all(test, not(any(windows, target_os = "macos"))))]
#[allow(dead_code)]
#[path = "autostart_mac.rs"]
mod autostart_mac;
#[cfg(target_os = "linux")]
mod linux_settings;
#[cfg(target_os = "linux")]
mod linux_tray;
#[cfg(target_os = "linux")]
mod linux_x11;
#[cfg(any(windows, target_os = "macos"))]
mod native;
#[cfg(windows)]
pub mod start_menu;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "macos", path = "mac.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(not(any(windows, target_os = "macos", target_os = "linux")), path = "other.rs")]
mod system;
#[cfg(any(windows, target_os = "macos", target_os = "linux", test))]
mod tray;

use std::path::Path;

use gpui::{Bounds, Point};

#[cfg(target_os = "linux")]
pub use system::has_x11;
#[cfg(target_os = "macos")]
pub use system::on_reopen;

pub use system::{
    Desktop, Menu, Popup, bring_to_front, darken_title_bar, has_animations, let_others_come_to_front,
    screens, spot, tell, tray_size,
};

/// What people call the system that this runs on.
pub const SYSTEM: &str = if cfg!(windows) {
    "Windows"
} else if cfg!(target_os = "macos") {
    "macOS"
} else {
    "Linux"
};

/// Whether other programs find us in the same place tomorrow. A Mac runs a downloaded program from a secret place that
/// changes each time, until somebody drags it to another folder. And a disk image is soon gone.
pub fn stays(program: &Path) -> anyhow::Result<()> {
    anyhow::ensure!(
        !cfg!(target_os = "macos") || !is_in_passing(program),
        "Clankemon has to be in your Applications folder first. Quit it, drag it there, and open it again."
    );
    Ok(())
}

fn is_in_passing(program: &Path) -> bool {
    program.starts_with("/Volumes") || program.components().any(|part| part.as_os_str() == "AppTranslocation")
}

/// The program gets this when the system starts it, and not you.
pub const AT_LOGIN: &str = "--at-login";

/// How wide and high the tray icon is, if nobody asks [`tray_size`].
pub const TRAY_ICON: u32 = 32;

/// One line of a menu. What you pick comes back as its id, from [`Desktop::choice`].
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Item {
        id: String,
        text: String,
    },
    Check {
        id: String,
        text: String,
        on: bool,
    },
    /// You can see it, but not pick it.
    Grey {
        text: String,
    },
    Line,
    Group {
        text: String,
        entries: Vec<Entry>,
    },
}

impl Entry {
    pub fn item(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self::Item { id: id.into(), text: text.into() }
    }

    pub fn check(id: impl Into<String>, text: impl Into<String>, on: bool) -> Self {
        Self::Check { id: id.into(), text: text.into(), on }
    }

    pub fn grey(text: impl Into<String>) -> Self {
        Self::Grey { text: text.into() }
    }

    pub fn group(text: impl Into<String>, entries: Vec<Entry>) -> Self {
        Self::Group { text: text.into(), entries }
    }
}

/// Where a menu opens, and the screen that's there. In real pixels. A Mac has the same numbers for all screens, however
/// sharp each one is, so there `scale` is 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Point<i32>,
    /// Without the taskbar.
    pub screen: Bounds<i32>,
    /// How many real pixels a logical one has on this screen.
    pub scale: f32,
    /// How much bigger you want text everywhere, from the settings of Windows. 1 is normal.
    pub text: f32,
}

/// How it's stacked with the windows of other programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Above all of them.
    Top,
    /// Like any other window.
    Normal,
    /// Below all of them, but above what's on the desktop.
    Behind,
}

/// One of your screens, in the same pixels as [`Spot`].
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    /// It stays the same after a restart.
    pub name: String,
    pub area: Bounds<i32>,
    /// Without the taskbar or the Dock.
    pub free: Bounds<i32>,
    /// How many of these pixels a logical one has on this screen.
    pub scale: f32,
    pub is_main: bool,
}

/// What the mouse does near a [`Popup`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    /// From the top left corner of the window, in real pixels.
    pub mouse: Point<i32>,
    /// A button went down since the last time, anywhere on the screen.
    pub clicked: bool,
    /// It had the keyboard, but now another window has it.
    pub left: bool,
}

/// "Start with Windows". Only the systems that we know can do it.
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub mod autostart {
    pub fn is_on(_: &str) -> bool {
        false
    }
    pub fn is_there(_: &str) -> bool {
        false
    }
    pub fn turn(_: &str, _: bool) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn renew(_: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mac_shouldnt_remember_a_place_that_changes() {
        let secret =
            "/private/var/folders/x/T/AppTranslocation/3F-1/d/Clankemon.app/Contents/MacOS/clankemon";
        assert!(is_in_passing(Path::new(secret)));
        assert!(is_in_passing(Path::new("/Volumes/Clankemon/Clankemon.app/Contents/MacOS/clankemon")));
        for place in ["/Applications", "/Users/me/Applications", "/Users/me/.cargo/bin"] {
            assert!(!is_in_passing(&Path::new(place).join("clankemon")));
        }
    }
}
