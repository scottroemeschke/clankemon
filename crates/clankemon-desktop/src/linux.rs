//! What GPUI can't do on Linux: a window that only takes clicks where the creature is, dragging it, keeping it above
//! the others, the icon in the tray, small windows that open at the mouse, and bringing another program's window to the
//! front.
//!
//! All of it needs X11, because Wayland has none of it on purpose. A desktop with Wayland runs X11 programs too, through
//! XWayland. Without any X server, the creature is an ordinary window, and everything here does nothing.

use std::{
    cell::Cell,
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

use gpui::{Bounds, Point, Window, point, size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::{
    Entry, Layer, Monitor, Near, Spot, TRAY_ICON, linux_settings,
    linux_tray::Tray,
    linux_x11::{Mouse, Part, screen_at, solid_parts, without_panels, x},
};

/// How often it looks what the other windows do.
const LOOKS: Duration = Duration::from_millis(200);
/// How often the window gets the shape of the creature. It moves all the time, and the shape has room for that.
const SHAPES: Duration = Duration::from_millis(250);
/// How fine that shape is, in logical pixels.
const CELL: f32 = 6.0;
/// On a desktop with Wayland, we can't see a click on another program. So a menu also closes when your mouse was away
/// from it for this long.
const AWAY: Duration = Duration::from_millis(2500);

/// How many real pixels a logical one has, as GPUI told us. 0 until a window of ours is on an X server.
static SCALE: AtomicU32 = AtomicU32::new(0);
/// While a menu of ours is open, the creature stays below it.
static MENUS: AtomicU32 = AtomicU32::new(0);

fn scale() -> Option<f32> {
    Some(f32::from_bits(SCALE.load(Ordering::Relaxed))).filter(|scale| *scale > 0.0)
}

/// The number of a window for the X server. Nothing if GPUI runs with Wayland.
fn number(window: &Window) -> Option<u32> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        RawWindowHandle::Xlib(handle) => u32::try_from(handle.window).ok(),
        _ => None,
    }
}

/// Whether the desktop is one with Wayland, where an X11 program only sees the mouse over X11 windows.
fn is_a_guest() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

/// Whether there's an X server that answers. With one, the creature can be on your desktop.
pub fn has_x11() -> bool {
    x().is_some()
}

pub struct Desktop {
    /// Nothing if it's a Wayland window. Then only the tray works.
    window: Option<u32>,
    tray: Tray,
    cell: i32,
    hidden_by_you: bool,
    rests: bool,
    something_is_fullscreen: bool,
    shown: bool,
    looked: Instant,
    /// The other windows, from the lowest to the one that you work in.
    order: Vec<u32>,
    shaped: Instant,
    parts: Option<Vec<Part>>,
    drag: Cell<Option<Drag>>,
    mouse: Cell<Option<(Instant, Mouse)>>,
}

/// Where your mouse and the window were when you grabbed it.
#[derive(Clone, Copy)]
struct Drag {
    mouse: Point<i32>,
    window: Point<i32>,
}

/// Linux has no menu of its own that every desktop shows. Ours is drawn by us, in a [`Popup`].
pub struct Menu;

impl Menu {
    pub fn open(&self) {}
}

impl Desktop {
    /// `name` is the program's name, for the tray icon.
    pub fn new(window: &Window, name: &'static str, tray_menu: &[Entry], _show_in_captures: bool) -> Self {
        let number = number(window).filter(|_| x().is_some());
        if number.is_some() {
            SCALE.store(window.scale_factor().to_bits(), Ordering::Relaxed);
        }
        Self {
            window: number,
            tray: Tray::new(name, tray_menu),
            cell: ((CELL * window.scale_factor()).round() as i32).max(2),
            hidden_by_you: false,
            rests: false,
            something_is_fullscreen: false,
            shown: true,
            looked: Instant::now(),
            order: Vec::new(),
            shaped: Instant::now() - SHAPES,
            parts: None,
            drag: Cell::new(None),
            mouse: Cell::new(None),
        }
    }

    /// Linux has no way to keep a window out of screenshots.
    pub fn hide_from_captures(&self, _: bool) {}

    /// A window that the desktop doesn't manage is always above the others.
    pub fn stack(&mut self, _: Layer) {}

    pub fn menu(&self, _: &[Entry]) -> Option<Menu> {
        None
    }

    /// The id of what you picked in the menu of the tray icon.
    pub fn choice(&self) -> Option<String> {
        self.tray.choice()
    }

    /// Adds an orange dot to the icon while agents need you, so you see it even when the creature is hidden.
    pub fn show_in_tray(&mut self, needs_you: usize) {
        self.tray.show(needs_you);
    }

    pub fn set_tray_menu(&self, entries: &[Entry]) {
        self.tray.set_menu(entries);
    }

    /// The creature itself, as red, green, blue and opacity for each pixel. It has to be a square.
    pub fn set_tray_picture(&mut self, picture: Option<Vec<u8>>) {
        self.tray.set_picture(picture);
    }

    /// Hides it while nothing happens, without changing what you chose.
    pub fn rest(&mut self, rests: bool) {
        self.rests = rests;
    }

    pub fn rests(&self) -> bool {
        self.rests
    }

    /// Where the window is, in the pixels of [`screens`].
    pub fn area(&self) -> Option<Bounds<i32>> {
        x()?.area(self.window?)
    }

    /// Puts it there, in the pixels of [`screens`]. When you call what you get is the same as for `resize`.
    pub fn move_to(&self, to: Bounds<i32>) -> impl FnOnce() + 'static {
        self.place(to)
    }

    /// You chose *Show or hide*, and not something else that hides it for a while.
    pub fn is_hidden_by_you(&self) -> bool {
        self.hidden_by_you
    }

    pub fn toggle_hidden(&mut self) {
        self.hidden_by_you = !self.hidden_by_you;
    }

    /// Not every desktop shows a tray icon. So when somebody starts the program again, it's back.
    pub fn show_again(&mut self) {
        self.hidden_by_you = false;
    }

    /// Hides or shows the window when needed, and says if it can be seen now. It hides while an X11 program is in
    /// full screen.
    pub fn is_visible(&mut self) -> bool {
        let (Some(x), Some(window)) = (x(), self.window) else { return !self.hidden_by_you && !self.rests };
        let looks = self.looked.elapsed() > LOOKS;
        if looks {
            self.looked = Instant::now();
            self.something_is_fullscreen = x.something_is_fullscreen();
        }
        let show = !self.hidden_by_you && !self.rests && !self.something_is_fullscreen;
        if show != self.shown {
            self.shown = show;
            x.show(window, show);
        }
        if looks && show {
            self.stay_on_top(window);
        }
        show
    }

    /// Most desktops keep such a window on top by themselves. Simple ones put whatever you click on above it, so then
    /// it goes up again. Not all the time: it would cover the menus of other programs, and the screen when it's locked.
    fn stay_on_top(&mut self, window: u32) {
        let Some(x) = x() else { return };
        let order = x.order_of_windows();
        if order != self.order && MENUS.load(Ordering::Relaxed) == 0 {
            self.order = order;
            x.raise(window);
        }
    }

    pub fn do_not_disturb(&self) -> bool {
        false
    }

    /// Asked several times in a moment, and the answer has to come from the X server each time.
    fn mouse(&self) -> Option<Mouse> {
        if let Some((_, mouse)) = self.mouse.get().filter(|(at, _)| at.elapsed() < Duration::from_millis(4)) {
            return Some(mouse);
        }
        let mouse = x()?.mouse()?;
        self.mouse.set(Some((Instant::now(), mouse)));
        Some(mouse)
    }

    pub fn is_dragging(&self) -> bool {
        self.window.is_some() && self.mouse().is_some_and(|mouse| mouse.left_is_down)
    }

    /// From now on, [`Self::let_clicks_through`] moves the window along with the mouse. Call it while the button
    /// goes down.
    pub fn start_drag(&self) {
        let (Some(x), Some(window)) = (x(), self.window) else { return };
        if let (Some(mouse), Some(area)) = (x.mouse(), x.area(window)) {
            self.drag.set(Some(Drag { mouse: mouse.at, window: area.origin }));
        }
    }

    /// Lets clicks through where the drawing is empty: the window gets the shape of what's in it. `is_empty` also
    /// hears where the mouse is, as on the other systems. Call it for every picture, because it also drags the window.
    pub fn let_clicks_through(&mut self, is_empty: impl Fn(i32, i32) -> bool) {
        let (Some(x), Some(window)) = (x(), self.window) else { return };
        let (Some(mouse), Some(area)) = (self.mouse(), x.area(window)) else { return };
        if let Some(drag) = self.drag.get().filter(|_| mouse.left_is_down) {
            return x.move_to(window, drag.window + (mouse.at - drag.mouse));
        }
        self.drag.set(None);
        if mouse.left_is_down {
            return;
        }
        if self.shaped.elapsed() >= SHAPES {
            self.shaped = Instant::now();
            let parts = solid_parts(area.size, self.cell, &is_empty);
            if self.parts.as_ref() != Some(&parts) {
                x.take_clicks(window, &parts);
                self.parts = Some(parts);
            }
        }
        // Last, so that what it remembers is about the real mouse.
        is_empty(mouse.at.x - area.origin.x, mouse.at.y - area.origin.y);
    }

    /// Gives the window exactly this size, in real pixels. Its middle stays where it is, and its lower edge goes down
    /// by `lower`, for when there's more room below the feet than before.
    pub fn resize(&self, width: f32, height: f32, lower: f32) -> impl FnOnce() + 'static {
        let window = self.window;
        let [width, height, lower] = [width, height, lower].map(|x| x.round() as i32);
        move || {
            let (Some(x), Some(window)) = (x(), window) else { return };
            let Some(old) = x.area(window) else { return };
            let left = old.origin.x + (old.size.width - width) / 2;
            let top = old.origin.y + old.size.height + lower - height;
            x.place(window, Bounds { origin: point(left, top), size: size(width, height) });
        }
    }

    /// Puts the window exactly there, in real pixels.
    pub fn place(&self, to: Bounds<i32>) -> impl FnOnce() + 'static {
        let window = self.window;
        move || {
            if let (Some(x), Some(window)) = (x(), window) {
                x.place(window, to);
            }
        }
    }

    /// Memory and CPU since the start, for tests.
    pub fn usage(&self, seconds: f32) -> String {
        // SAFETY: zeros are fine for this plain struct, and the call only fills it in.
        let usage = unsafe {
            let mut usage: libc::rusage = std::mem::zeroed();
            libc::getrusage(libc::RUSAGE_SELF, &raw mut usage);
            usage
        };
        let time = |t: libc::timeval| t.tv_sec as f32 + t.tv_usec as f32 / 1e6;
        format!(
            "{:.1}% of one core, at most {:.0} MB of memory",
            (time(usage.ru_utime) + time(usage.ru_stime)) / seconds * 100.0,
            usage.ru_maxrss as f32 / 1024.0,
        )
    }
}

/// Brings the window of the nearest of these programs to the front. Says if there is one. A Wayland program has no
/// window that another program can see or move, so then it's `false`.
pub fn bring_to_front(processes: &[u32]) -> bool {
    x().is_some_and(|x| x.bring_to_front(processes))
}

/// Asks the desktop for a dark title bar, also when it's set to light. Some don't listen.
pub fn darken_title_bar(window: &Window) {
    if let (Some(x), Some(window)) = (x(), number(window)) {
        x.darken_title_bar(window);
    }
}

/// Only Windows needs that.
pub fn let_others_come_to_front() {}

/// A plain message, for when we can't open a window of our own. Each desktop has another tool for it. It waits until you
/// close it, so it needs a thread of its own.
pub fn tell(title: &str, text: &str) {
    let tools: [(&str, &[&str]); 3] = [
        ("zenity", &["--warning", "--no-markup", "--title", title, "--text", text]),
        ("kdialog", &["--title", title, "--sorry", text]),
        ("xmessage", &["-center", text]),
    ];
    let shown = tools.iter().any(|(tool, words)| Command::new(tool).args(*words).status().is_ok());
    if !shown {
        eprintln!("{title}: {text}");
    }
}

/// The screen at this place, or where your mouse is. In real pixels. Nothing without X11: a Wayland window can't open
/// at the mouse.
pub fn spot(at: Option<Point<i32>>) -> Option<Spot> {
    let (x, scale) = (x()?, scale()?);
    let at = at.or_else(|| Some(x.mouse()?.at))?;
    Some(Spot { at, screen: screen_at(&x.screens(), at)?, scale, text: 1.0 })
}

/// All of your screens, the main one first. Nothing without X11.
pub fn screens() -> Vec<Monitor> {
    let (Some(x), Some(scale)) = (x(), scale()) else { return Vec::new() };
    let free = x.free_area();
    let all = x.named_screens().into_iter().enumerate();
    let about =
        |(i, (name, area))| Monitor { name, area, free: without_panels(area, free), scale, is_main: i == 0 };
    all.map(about).collect()
}

/// Whether the desktop shows animations.
pub fn has_animations() -> bool {
    linux_settings::has_animations()
}

/// A tray makes the icon as small as it needs. On a sharp screen, it has more pixels to start from.
pub fn tray_size() -> u32 {
    if scale().is_some_and(|scale| scale > 1.25) { 2 * TRAY_ICON } else { TRAY_ICON }
}

/// A small window that's only there for a moment, such as a menu. It takes every click on it, also where it's empty:
/// so a click next to the menu closes it.
pub struct Popup {
    window: Option<u32>,
    a_button_is_down: bool,
    /// Since when your mouse isn't near what's drawn in it.
    away: Option<Instant>,
}

impl Popup {
    /// GPUI has already shown the window, somewhere. It's hidden until it has its place.
    pub fn new(window: &Window, _hides_from_captures: bool) -> Self {
        let window = number(window).filter(|_| x().is_some());
        if let (Some(x), Some(window)) = (x(), window) {
            x.show(window, false);
            MENUS.fetch_add(1, Ordering::Relaxed);
        }
        Self { window, a_button_is_down: true, away: None }
    }

    /// Shows it above everything else, in real pixels. It never takes the keyboard: the desktop doesn't give it to
    /// a window that it doesn't manage.
    pub fn show(&self, to: Bounds<i32>, _takes_keyboard: bool) -> impl FnOnce() + use<> {
        let window = self.window;
        move || {
            if let (Some(x), Some(window)) = (x(), window) {
                x.place(window, to);
                x.show(window, true);
                x.raise(window);
            }
        }
    }

    pub fn near(&mut self) -> Option<Near> {
        let (x, window) = (x()?, self.window?);
        let (mouse, area) = (x.mouse()?, x.area(window)?);
        let clicked = !self.a_button_is_down && mouse.any_is_down;
        self.a_button_is_down = mouse.any_is_down;
        let left = is_a_guest() && self.away.is_some_and(|since| since.elapsed() > AWAY);
        Some(Near { mouse: mouse.at - area.origin, clicked, left })
    }

    /// For one that's only there to be seen: every click goes to whatever is below it.
    pub fn never_takes_clicks(&self) {
        if let (Some(x), Some(window)) = (x(), self.window) {
            x.take_clicks(window, &[]);
        }
    }

    /// Clicks don't go through it. This only hears if your mouse is away from the menu.
    pub fn let_clicks_through(&mut self, through: bool) {
        self.away = through.then(|| self.away.unwrap_or_else(Instant::now));
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        if self.window.is_some() {
            MENUS.fetch_sub(1, Ordering::Relaxed);
        }
    }
}
