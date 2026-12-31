//! Our own connection to the X server, next to GPUI's. X11 lets any program move and shape any window, so we only
//! need the number of ours. On a desktop with Wayland, this talks to XWayland.
//!
//! Everything is in real pixels, counted from the upper left corner of all screens together.

use std::sync::OnceLock;

use gpui::{Bounds, Point, point, size};
use x11rb::{
    connection::Connection as _,
    protocol::{
        randr::ConnectionExt as _,
        shape::{self, ConnectionExt as _},
        xproto::{
            Atom, AtomEnum, ClientMessageEvent, ClipOrdering, ConfigureWindowAux, ConnectionExt as _,
            EventMask, KeyButMask, PropMode, Rectangle, StackMode, Window,
        },
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        UTF8_STRING,
        _GTK_THEME_VARIANT,
        _KDE_NET_WM_COLOR_SCHEME,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WORKAREA,
    }
}

pub struct X {
    connection: RustConnection,
    root: Window,
    atoms: Atoms,
}

/// A box in a window, in real pixels from its upper left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
}

/// Where the mouse is, and which of its buttons are down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouse {
    pub at: Point<i32>,
    pub left_is_down: bool,
    pub any_is_down: bool,
}

/// The one connection of this program. `None` if there's no X server.
pub fn x() -> Option<&'static X> {
    static X: OnceLock<Option<X>> = OnceLock::new();
    let names_one = std::env::var_os("DISPLAY").is_some_and(|name| !name.is_empty());
    let connect =
        || X::connect().inspect_err(|error| eprintln!("the X server doesn't answer: {error:#}")).ok();
    X.get_or_init(|| names_one.then(connect).flatten()).as_ref()
}

impl X {
    fn connect() -> anyhow::Result<Self> {
        let (connection, screen) = x11rb::connect(None)?;
        let root = connection.setup().roots[screen].root;
        let atoms = Atoms::new(&connection)?.reply()?;
        Ok(Self { connection, root, atoms })
    }

    /// Requests are only sent when somebody waits for an answer, or here.
    fn send(&self) {
        _ = self.connection.flush();
    }

    pub fn mouse(&self) -> Option<Mouse> {
        let reply = self.connection.query_pointer(self.root).ok()?.reply().ok()?;
        let buttons = KeyButMask::BUTTON1 | KeyButMask::BUTTON2 | KeyButMask::BUTTON3;
        Some(Mouse {
            at: point(reply.root_x.into(), reply.root_y.into()),
            left_is_down: reply.mask.contains(KeyButMask::BUTTON1),
            any_is_down: reply.mask.intersects(buttons),
        })
    }

    /// The first one is for GNOME, Xfce and others that come from it, the second one for KDE Plasma.
    pub fn darken_title_bar(&self, window: Window) {
        let (text, atoms) = (self.atoms.UTF8_STRING, &self.atoms);
        for (name, value) in
            [(atoms._GTK_THEME_VARIANT, "dark"), (atoms._KDE_NET_WM_COLOR_SCHEME, "BreezeDark")]
        {
            _ = self.connection.change_property8(PropMode::REPLACE, window, name, text, value.as_bytes());
        }
        self.send();
    }

    /// Where a window of ours is. The desktop doesn't manage them, so they have no frame around them.
    pub fn area(&self, window: Window) -> Option<Bounds<i32>> {
        let it = self.connection.get_geometry(window).ok()?.reply().ok()?;
        Some(Bounds {
            origin: point(it.x.into(), it.y.into()),
            size: size(it.width.into(), it.height.into()),
        })
    }

    pub fn place(&self, window: Window, to: Bounds<i32>) {
        let to = ConfigureWindowAux::new()
            .x(to.origin.x)
            .y(to.origin.y)
            .width(to.size.width.max(1) as u32)
            .height(to.size.height.max(1) as u32);
        _ = self.connection.configure_window(window, &to);
        self.send();
    }

    pub fn move_to(&self, window: Window, to: Point<i32>) {
        _ = self.connection.configure_window(window, &ConfigureWindowAux::new().x(to.x).y(to.y));
        self.send();
    }

    pub fn raise(&self, window: Window) {
        _ = self.connection.configure_window(window, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
        self.send();
    }

    pub fn show(&self, window: Window, shows: bool) {
        _ = match shows {
            true => self.connection.map_window(window),
            false => self.connection.unmap_window(window),
        };
        self.send();
    }

    /// Only these parts of the window get clicks. Everything else goes to whatever is behind it.
    pub fn take_clicks(&self, window: Window, parts: &[Part]) {
        let (how, what) = (shape::SO::SET, shape::SK::INPUT);
        let parts: Vec<_> =
            parts.iter().map(|p| Rectangle { x: p.x, y: p.y, width: p.width, height: p.height }).collect();
        _ = self.connection.shape_rectangles(how, what, ClipOrdering::UNSORTED, window, 0, 0, &parts);
        self.send();
    }

    /// All screens, the main one first.
    pub fn screens(&self) -> Vec<Bounds<i32>> {
        self.named_screens().into_iter().map(|(_, area)| area).collect()
    }

    /// The same, with the name of where each one is plugged in, such as "DP-1". It stays when its size or its place
    /// changes. Without RandR, it's one big screen without a name.
    pub fn named_screens(&self) -> Vec<(String, Bounds<i32>)> {
        let name = |atom: Atom| Some(self.connection.get_atom_name(atom).ok()?.reply().ok()?.name);
        let monitors = self.connection.randr_get_monitors(self.root, true).ok().and_then(|c| c.reply().ok());
        let mut screens: Vec<_> = monitors.map(|m| m.monitors).unwrap_or_default();
        screens.sort_by_key(|screen| !screen.primary);
        let screens: Vec<_> = screens
            .iter()
            .map(|s| {
                let area = Bounds {
                    origin: point(s.x.into(), s.y.into()),
                    size: size(s.width.into(), s.height.into()),
                };
                (String::from_utf8_lossy(&name(s.name).unwrap_or_default()).into_owned(), area)
            })
            .collect();
        match screens.is_empty() {
            true => self.area(self.root).map(|area| (String::new(), area)).into_iter().collect(),
            false => screens,
        }
    }

    /// What the panels leave free, of all screens together. There's one for each virtual desktop, and we take the
    /// first, because they usually have the same panels.
    pub fn free_area(&self) -> Option<Bounds<i32>> {
        let all = self.numbers(self.root, self.atoms._NET_WORKAREA, AtomEnum::CARDINAL);
        let [x, y, width, height] = all.first_chunk()?.map(|n| n as i32);
        Some(Bounds { origin: point(x, y), size: size(width, height) })
    }

    /// Something changes here whenever the desktop puts another window on top.
    pub fn order_of_windows(&self) -> Vec<u32> {
        let mut order = self.numbers(self.root, self.atoms._NET_CLIENT_LIST_STACKING, AtomEnum::WINDOW);
        order.extend(self.active());
        order
    }

    fn active(&self) -> Option<Window> {
        let active = self.numbers(self.root, self.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW);
        active.first().copied().filter(|window| *window != 0)
    }

    /// Whether the window that you work in fills the whole screen. Of a Wayland program, we can't know that.
    pub fn something_is_fullscreen(&self) -> bool {
        let Some(active) = self.active() else { return false };
        let state = self.numbers(active, self.atoms._NET_WM_STATE, AtomEnum::ATOM);
        state.contains(&self.atoms._NET_WM_STATE_FULLSCREEN)
    }

    /// Brings the window of the nearest of these programs to the front. Says if there is one. Only X11 programs
    /// have windows that we can see.
    pub fn bring_to_front(&self, processes: &[u32]) -> bool {
        let windows = self.numbers(self.root, self.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW);
        let owners = windows.iter().filter_map(|window| {
            let owner = *self.numbers(*window, self.atoms._NET_WM_PID, AtomEnum::CARDINAL).first()?;
            Some((processes.iter().position(|process| *process == owner)?, *window))
        });
        let Some((_, window)) = owners.min_by_key(|(distance, _)| *distance) else { return false };
        // 2 says that a tool asks, and not a program for itself. Desktops then don't refuse it.
        let ask = ClientMessageEvent::new(32, window, self.atoms._NET_ACTIVE_WINDOW, [2, 0, 0, 0, 0]);
        let to = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let sent = self.connection.send_event(false, self.root, to, ask).is_ok();
        self.send();
        sent
    }

    fn numbers(&self, window: Window, name: Atom, kind: AtomEnum) -> Vec<u32> {
        let reply = self.connection.get_property(false, window, name, kind, 0, 4096);
        let reply = reply.ok().and_then(|cookie| cookie.reply().ok());
        reply.and_then(|r| r.value32().map(Iterator::collect)).unwrap_or_default()
    }
}

/// The parts of a window where something is, as rows of boxes. `is_empty` is asked in the middle of each cell of a
/// grid, and each box is one cell bigger on all sides: so the edge of a drawing is inside, and it still fits when the
/// creature has moved a little since then.
pub fn solid_parts(area: gpui::Size<i32>, cell: i32, is_empty: impl Fn(i32, i32) -> bool) -> Vec<Part> {
    let mut parts = Vec::new();
    let short = |length: i32| length.clamp(0, i32::from(u16::MAX)) as u16;
    for top in (0..area.height).step_by(cell as usize) {
        let mut start = None;
        for left in (0..area.width + cell).step_by(cell as usize) {
            let is_solid = left < area.width && !is_empty(left + cell / 2, top + cell / 2);
            match (start, is_solid) {
                (None, true) => start = Some(left),
                (Some(from), false) => {
                    parts.push(Part {
                        x: (from - cell).max(0) as i16,
                        y: (top - cell).max(0) as i16,
                        width: short(left - from + 2 * cell),
                        height: short(3 * cell),
                    });
                    start = None;
                }
                _ => {}
            }
        }
    }
    parts
}

/// The screen where this point is, or else the first one.
pub fn screen_at(screens: &[Bounds<i32>], at: Point<i32>) -> Option<Bounds<i32>> {
    screens.iter().find(|screen| screen.contains(&at)).or(screens.first()).copied()
}

/// This screen without its panels. If hardly anything of it would be left, `free` isn't about this screen.
pub fn without_panels(screen: Bounds<i32>, free: Option<Bounds<i32>>) -> Bounds<i32> {
    let rest = free.map_or(screen, |free| screen.intersect(&free));
    let is_most = rest.size.width > screen.size.width / 2 && rest.size.height > screen.size.height / 2;
    if is_most { rest } else { screen }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_isnt_free() {
        let area = |x, y, width, height| Bounds { origin: point(x, y), size: size(width, height) };
        let (first, second) = (area(0, 0, 1920, 1080), area(1920, 0, 1280, 1024));
        let free = Some(area(0, 30, 3200, 1010));
        assert_eq!(without_panels(first, free), area(0, 30, 1920, 1010));
        assert_eq!(without_panels(second, free), area(1920, 30, 1280, 994));
        assert_eq!(
            without_panels(second, Some(area(0, 30, 1920, 1050))),
            second,
            "that's only the first one"
        );
        assert_eq!(without_panels(first, None), first);
    }

    #[test]
    fn clicks_only_go_where_something_is() {
        // A square of 20 pixels in the middle of a window of 60.
        let is_empty = |x: i32, y: i32| !(20..40).contains(&x) || !(20..40).contains(&y);
        let parts = solid_parts(size(60, 60), 10, is_empty);
        let rows = |y: i16| Part { x: 10, y, width: 40, height: 30 };
        assert_eq!(parts, [rows(10), rows(20)], "one cell more on each side");
        let takes = |x: i16, y: i16| {
            parts.iter().any(|p| {
                (p.x..p.x + p.width as i16).contains(&x) && (p.y..p.y + p.height as i16).contains(&y)
            })
        };
        assert!(takes(30, 30) && takes(12, 12));
        assert!(!takes(5, 30) && !takes(30, 55));
        assert_eq!(
            solid_parts(size(60, 60), 10, |_, _| true),
            [],
            "nobody there, so every click goes through"
        );
    }

    #[test]
    fn a_window_is_shaped_up_to_its_edges() {
        let parts = solid_parts(size(25, 10), 10, |_, _| false);
        assert_eq!(parts, [Part { x: 0, y: 0, width: 50, height: 30 }]);
    }

    #[test]
    fn a_menu_opens_on_the_screen_with_the_mouse() {
        let screen = |x: i32| Bounds { origin: point(x, 0), size: size(1920, 1080) };
        let screens = [screen(0), screen(1920)];
        assert_eq!(screen_at(&screens, point(2000, 500)), Some(screen(1920)));
        assert_eq!(screen_at(&screens, point(-5, 5000)), Some(screen(0)), "nowhere, so it's the main one");
        assert_eq!(screen_at(&[], point(0, 0)), None);
    }
}
