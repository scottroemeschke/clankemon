//! The clankemon's menu, in the look of our own window. It shows the same [`Entry`] list as the menu of
//! Windows, which is still there for when this one can't open.

use std::{
    borrow::Cow,
    cell::RefCell,
    collections::{HashMap, VecDeque},
    rc::Rc,
    time::{Duration, Instant},
};

use clankemon_desktop::{Entry, Menu, Near, Popup, Spot, spot};
use clankemon_events::{State, event::StuckReason};
use gpui::{
    AnyElement, App, AppContext as _, AssetSource, Bounds, BoxShadow, Context, FocusHandle, HighlightStyle,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseMoveEvent, ParentElement as _, Pixels, Point,
    Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, Task,
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, accesskit::Toggled, div, hsla, point, prelude::FluentBuilder as _, px, rgb, size,
};
use gpui_kit::{
    assets::Assets,
    component::{ActiveTheme as _, Icon, h_flex},
};

// Everything here is in logical pixels, and grows with the size of text that you chose in Windows.
const TEXT: f32 = 14.0;
const ROW: f32 = 32.0;
const LINE: f32 = 9.0;
/// Between the edge of the menu and its rows, and between the edge of a row and what's in it.
const EDGE: f32 = 6.0;
const INSIDE: f32 = 10.0;
/// An icon, a check mark or an arrow, and the room next to it.
const ICON: f32 = 16.0;
const GAP: f32 = 10.0;
const NARROWEST: f32 = 170.0;
/// A longer text ends with three dots.
const WIDEST: f32 = 460.0;

/// Room for the shadow around it.
const SHADOW: f32 = 30.0;
/// This close to it, a click doesn't go to what's behind it, because the mouse may be faster than we are.
const NEAR: f32 = 16.0;
/// How often it looks where your mouse is.
const LOOKS: Duration = Duration::from_millis(15);
/// While your mouse is on its way to an open submenu, other rows wait this long.
const WAITS: Duration = Duration::from_millis(250);

/// The usual icons, and the ones that only the menu needs.
pub struct Icons;

gpui_kit::assets::icon_assets!(
    Ours,
    [
        AppWindow,
        ArrowLeftRight,
        CameraOff,
        Check,
        ChevronRight,
        Egg,
        EyeOff,
        LogOut,
        Moon,
        Palette,
        PawPrint,
        Pencil,
        Pin,
        Power,
        Scaling,
        Sprout,
        VolumeX
    ]
);

impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        match Ours.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok([Assets.list(path)?, Ours.list(path)?].concat())
    }
}

/// By the text, because a group has no id. A new entry works without an icon too.
fn icon(text: &str) -> Option<&'static str> {
    const ICONS: [(&str, &str); 15] = [
        ("On your desktop", "egg"),
        ("View profile", "paw-print"),
        ("Nickname", "pencil"),
        ("Change", "arrow-left-right"),
        ("Evolution", "sprout"),
        ("Size", "scaling"),
        ("Background", "palette"),
        ("Quiet", "moon"),
        ("Mute all sounds", "volume-x"),
        ("Always on top", "pin"),
        ("Hide ", "camera-off"),
        ("Start with ", "power"),
        ("Open Clankemon", "app-window"),
        ("Show or hide", "eye-off"),
        ("Quit", "log-out"),
    ];
    ICONS.iter().find(|(start, _)| text.starts_with(start)).map(|(_, icon)| *icon)
}

fn draw_icon(name: &str, wide: f32) -> Icon {
    Icon::empty().path(format!("icons/{name}.svg")).size(px(wide)).flex_none()
}

/// How the menu says what a session does: these words, in this color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub words: &'static str,
    color: u32,
}

pub fn tone(state: &State) -> Tone {
    let (words, color) = match state {
        State::NeedsYou { .. } => ("needs you", 0xf5a34a),
        State::Stuck { reason: StuckReason::Crashed, .. } => ("crashed", 0xf27d7d),
        State::Stuck { .. } => ("is stuck", 0xf27d7d),
        State::Ready { asks: true, .. } => ("has a question", 0xf5a34a),
        State::Ready { .. } => ("is ready", 0x5fd0a0),
        State::Working { .. } => ("is working", 0xa99dff),
        State::Idle => ("is idle", 0x9197b3),
    };
    Tone { words, color }
}

/// What to open, and how.
pub struct Ask {
    pub entries: Vec<Entry>,
    /// By the id of the entry.
    pub tones: HashMap<String, Tone>,
    pub hides_from_captures: bool,
    /// For pictures: it opens there with this submenu, stays open, and leaves your keyboard alone.
    pub pretend: Option<(Point<i32>, String)>,
}

/// There's at most one menu.
#[derive(Default)]
pub struct Menus {
    picked: Rc<RefCell<Option<String>>>,
    open: Rc<RefCell<Option<WindowHandle<MenuWindow>>>>,
}

impl Menus {
    /// The id of what you picked.
    pub fn choice(&self) -> Option<String> {
        self.picked.take()
    }

    /// Opens at your mouse. If that doesn't work, `native` opens instead.
    pub fn open(&self, ask: Ask, native: Option<Menu>, cx: &mut App) {
        // Windows keeps running our other code while its own menu is open. So we can't open it from here,
        // where a window is still in use.
        let instead = move || native.iter().for_each(Menu::open);
        let Some(spot) = spot(ask.pretend.as_ref().map(|(at, _)| *at)) else {
            return cx.spawn(async move |_| instead()).detach();
        };
        let options = WindowOptions {
            // It only gets its real place when we know how long the texts are.
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(100.), px(100.)),
                size: size(px(300.), px(400.)),
            })),
            titlebar: Some(TitlebarOptions {
                title: Some("Clankemon menu".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            focus: false,
            show: false,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            inactive_frame_interval: None,
            ..Default::default()
        };
        let (started, is_pretend) = (Instant::now(), ask.pretend.is_some());
        let picked = self.picked.clone();
        let opened = cx.open_window(options, move |window, cx| {
            cx.new(|cx| MenuWindow::new(ask, spot, picked, window, cx))
        });
        let open = self.open.clone();
        cx.spawn(async move |cx| {
            let shown = match opened.await {
                Ok(menu) => menu.update(cx, |it, _, _| it.show()).map(|show| (menu, show)),
                Err(error) => Err(error),
            };
            match shown {
                Ok((menu, show)) => {
                    show();
                    if is_pretend {
                        println!("the menu took {} ms", started.elapsed().as_millis());
                    }
                    if let Some(before) = open.replace(Some(menu)) {
                        // An error only means that it's already closed.
                        _ = before.update(cx, |_, window, _| window.remove_window());
                    }
                }
                Err(error) => {
                    crate::log::failed("window", "can't open our own menu", &error);
                    instead();
                }
            }
        })
        .detach();
    }
}

/// The rows of a menu or a submenu, and how big it is.
struct Sheet {
    rows: Vec<Row>,
    size: gpui::Size<f32>,
    /// How far down the first row is.
    edge: f32,
}

struct Row {
    entry: Entry,
    top: f32,
    high: f32,
    /// What opens next to it.
    group: Option<Sheet>,
}

impl Row {
    /// A line and a grey one can't be picked.
    fn is_enabled(&self) -> bool {
        !matches!(self.entry, Entry::Line | Entry::Grey { .. })
    }
}

impl Sheet {
    /// `measure` says how wide a text is, and `zoom` how much bigger than normal everything is.
    fn new(entries: Vec<Entry>, zoom: f32, measure: &dyn Fn(&str) -> f32) -> Self {
        let mut top = EDGE * zoom;
        let mut widest = 0.0f32;
        let has_icons = entries.iter().any(has_picture);
        let row = |entry: Entry| {
            let (high, text) = match &entry {
                Entry::Line => (LINE * zoom, None),
                Entry::Item { text, .. }
                | Entry::Check { text, .. }
                | Entry::Grey { text }
                | Entry::Group { text, .. } => (ROW * zoom, Some(text)),
            };
            widest = widest.max(text.map_or(0.0, |t| measure(t).ceil() + 1.0));
            let group = match &entry {
                Entry::Group { entries, .. } => Some(Self::new(entries.clone(), zoom, measure)),
                _ => None,
            };
            top += high;
            Row { entry, top: top - high, high, group }
        };
        let rows = entries.into_iter().map(row).collect();
        let slots = if has_icons { 2.0 } else { 1.0 };
        let around = (2.0 * (EDGE + INSIDE) + slots * (ICON + GAP) + GAP) * zoom;
        let wide = (widest + around).clamp(NARROWEST * zoom, WIDEST * zoom).ceil();
        Self { rows, size: size(wide, top + EDGE * zoom), edge: EDGE * zoom }
    }

    fn has_icons(&self) -> bool {
        self.rows.iter().any(|r| has_picture(&r.entry))
    }

    /// Everything that it and its submenus could cover, when it's here.
    fn covers(&self, here: Bounds<f32>, screen: gpui::Size<f32>) -> Bounds<f32> {
        self.rows.iter().fold(here, |all, row| match &row.group {
            Some(group) => all.union(
                &group.covers(beside(here, here.top() + row.top - group.edge, group.size, screen), screen),
            ),
            None => all,
        })
    }
}

/// An icon, or the dot of a session.
fn has_picture(entry: &Entry) -> bool {
    match entry {
        Entry::Item { id, text } => id.starts_with("session:") || icon(text).is_some(),
        Entry::Check { text, .. } | Entry::Group { text, .. } => icon(text).is_some(),
        Entry::Grey { .. } | Entry::Line => false,
    }
}

/// Where the menu goes: to the right of the mouse and below it, or to the other side if there's no room.
/// The screen starts at 0.
fn at_mouse(mouse: Point<f32>, needs: gpui::Size<f32>, screen: gpui::Size<f32>) -> Bounds<f32> {
    let along = |at: f32, needs: f32, screen: f32| {
        let start = if at + needs <= screen { at } else { at - needs };
        start.min(screen - needs).max(0.0)
    };
    let size = size(needs.width.min(screen.width), needs.height.min(screen.height));
    let origin = point(along(mouse.x, size.width, screen.width), along(mouse.y, size.height, screen.height));
    Bounds { origin, size }
}

/// Where a submenu goes: next to the menu, on the right if there's room. `top` is where you'd like it to start.
fn beside(menu: Bounds<f32>, top: f32, needs: gpui::Size<f32>, screen: gpui::Size<f32>) -> Bounds<f32> {
    // It covers the edge a little, so that the mouse never leaves the menu on its way.
    const OVER: f32 = 3.0;
    let size = size(needs.width.min(screen.width), needs.height.min(screen.height));
    let (right, left) = (menu.right() - OVER, menu.left() - size.width + OVER);
    let x = if right + size.width <= screen.width || left < 0.0 && menu.left() < screen.width - menu.right() {
        right
    } else {
        left
    };
    let origin =
        point(x.min(screen.width - size.width).max(0.0), top.min(screen.height - size.height).max(0.0));
    Bounds { origin, size }
}

/// If a mouse that went from here to there is on its way to this submenu.
fn is_heading(from: Point<f32>, to: Point<f32>, submenu: Bounds<f32>) -> bool {
    const TOLERANCE: f32 = 12.0;
    let edge = if submenu.center().x > from.x { submenu.left() } else { submenu.right() };
    let (moved, needs) = (to.x - from.x, edge - from.x);
    // How often it has to move this far again until it's there.
    let times = needs / moved;
    let arrives = from.y + (to.y - from.y) * times;
    moved != 0.0
        && times > 0.0
        && (submenu.top() - TOLERANCE..=submenu.bottom() + TOLERANCE).contains(&arrives)
}

/// Another program has the keyboard, or you clicked somewhere else.
fn closes(near: Near, is_inside: bool) -> bool {
    near.left || near.clicked && !is_inside
}

/// Which submenus are open, and which row you're on.
struct Way {
    root: Sheet,
    /// The row of each open submenu, from the outside to the inside.
    open: Vec<usize>,
    /// The submenu, counted from the outside, and the row in it.
    at: Option<(usize, usize)>,
}

impl Way {
    fn sheet(&self, level: usize) -> &Sheet {
        self.open[..level].iter().fold(&self.root, |sheet, row| {
            sheet.rows[*row].group.as_ref().expect("only groups are ever open")
        })
    }

    fn row(&self, (level, row): (usize, usize)) -> &Row {
        &self.sheet(level).rows[row]
    }

    /// Your mouse is on this row now. Says if anything changed.
    fn point(&mut self, level: usize, row: usize) -> bool {
        let before = (self.open.clone(), self.at);
        self.open.truncate(level);
        let it = self.row((level, row));
        let (is_enabled, is_group) = (it.is_enabled(), it.group.is_some());
        if is_group {
            self.open.push(row);
        }
        self.at = is_enabled.then_some((level, row));
        before != (self.open.clone(), self.at)
    }

    /// To the next row that you can pick, and from the last one to the first one.
    fn step(&mut self, down: bool) {
        let level = self.at.map_or(self.open.len(), |(level, _)| level);
        self.open.truncate(level);
        let rows = &self.sheet(level).rows;
        let count = rows.len();
        let start = match self.at {
            Some((_, row)) => row,
            None if down => count.saturating_sub(1),
            None => 0,
        };
        let next = (1..=count).map(|n| if down { start + n } else { start + count * 2 - n } % count.max(1));
        let next = next.into_iter().find(|row| rows[*row].is_enabled());
        self.at = next.map(|row| (level, row));
    }

    /// Opens the submenu of this row, with its first row chosen.
    fn go_in(&mut self) -> bool {
        let Some((level, row)) = self.at.filter(|at| self.row(*at).group.is_some()) else { return false };
        self.open.truncate(level);
        self.open.push(row);
        self.at = None;
        self.step(true);
        true
    }

    /// Back to the row from which this submenu opened.
    fn go_out(&mut self) -> bool {
        match self.at {
            Some((level, _)) if level > 0 => {
                self.at = Some((level - 1, self.open[level - 1]));
                self.open.truncate(level - 1);
                true
            }
            _ => false,
        }
    }

    /// What you pick with Enter or a click. A submenu only opens.
    fn pick(&self) -> Option<String> {
        match &self.row(self.at?).entry {
            Entry::Item { id, .. } | Entry::Check { id, .. } => Some(id.clone()),
            _ => None,
        }
    }
}

pub struct MenuWindow {
    way: Way,
    tones: HashMap<String, Tone>,
    popup: Popup,
    picked: Rc<RefCell<Option<String>>>,
    spot: Spot,
    /// Where the outermost menu is on the screen, and how big the screen is.
    first: Bounds<f32>,
    screen: gpui::Size<f32>,
    /// Where the window is on the screen: in real pixels, and in ours.
    window: Bounds<i32>,
    is_at: Bounds<f32>,
    is_pretend: bool,
    /// How far each open one is scrolled.
    scrolls: Vec<ScrollHandle>,
    focus: FocusHandle,
    /// Where your mouse was in the last moments.
    trail: VecDeque<Point<f32>>,
    was_inside: bool,
    /// Another row that opens if your mouse is still there in a moment.
    waiting: Option<Task<()>>,
}

impl MenuWindow {
    fn new(
        ask: Ask,
        spot: Spot,
        picked: Rc<RefCell<Option<String>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let style = window.text_style();
        let measure = |text: &str| -> f32 {
            let runs = [style.to_run(text.len())];
            window.text_system().layout_line(text, px(TEXT * spot.text), &runs, None).width.into()
        };
        let root = Sheet::new(ask.entries, spot.text, &measure);
        let logical = |x: i32| x as f32 / spot.scale;
        let screen = spot.screen.size.map(logical);
        let mouse = point(logical(spot.at.x - spot.screen.left()), logical(spot.at.y - spot.screen.top()));
        let first = at_mouse(mouse, root.size, screen);
        let needs = root.covers(first, screen).dilate(SHADOW);
        let needs = needs.intersect(&Bounds { origin: point(0.0, 0.0), size: screen });
        let real = |x: f32| (x * spot.scale) as i32;
        let from = needs.origin.map(real);
        let to = needs.bottom_right().map(|x| (x * spot.scale).ceil() as i32);
        let place = Bounds { origin: from + spot.screen.origin, size: size(to.x - from.x, to.y - from.y) };

        let mut way = Way { root, open: Vec::new(), at: None };
        if let Some((_, opens)) = &ask.pretend {
            let row = way.root.rows.iter().position(
                |r| matches!(&r.entry, Entry::Group { text, .. } if text.eq_ignore_ascii_case(opens)),
            );
            if let Some(row) = row {
                way.point(0, row);
            }
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOKS).await;
                if this.update_in(cx, |it, window, cx| it.look(window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            way,
            tones: ask.tones,
            popup: Popup::new(window, ask.hides_from_captures),
            picked,
            spot,
            first,
            screen,
            window: place,
            is_at: Bounds { origin: from.map(logical), size: place.size.map(logical) },
            is_pretend: ask.pretend.is_some(),
            scrolls: Vec::new(),
            focus,
            trail: VecDeque::new(),
            was_inside: false,
            waiting: None,
        }
    }

    fn show(&self) -> impl FnOnce() + use<> {
        self.popup.show(self.window, !self.is_pretend)
    }

    /// Where each open one is in the window, from the outside to the inside.
    fn places(&self) -> Vec<Bounds<f32>> {
        let mut places = vec![self.first];
        for (level, row) in self.way.open.iter().enumerate() {
            let (sheet, menu) = (self.way.sheet(level), places[level]);
            let row = &sheet.rows[*row];
            let scrolled = self.scrolls.get(level).map_or(0.0, |s| f32::from(s.offset().y));
            let group = row.group.as_ref().expect("only groups are ever open");
            let top = menu.top() + row.top + scrolled - group.edge;
            let mut place = beside(menu, top, group.size, self.screen);
            // The window has room for each one next to its row before you scroll.
            let last = self.is_at.bottom() - place.size.height;
            place.origin.y = place.origin.y.min(last).max(self.is_at.top());
            places.push(place);
        }
        places.into_iter().map(|b| b - self.is_at.origin).collect()
    }

    /// Looks where the mouse is, also when it isn't on the window.
    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(near) = self.popup.near() else { return };
        let mouse = near.mouse.map(|x| x as f32 / window.scale_factor());
        let places = self.places();
        let is_inside = places.iter().any(|b| b.contains(&mouse));
        self.popup.let_clicks_through(!places.iter().any(|b| b.dilate(NEAR).contains(&mouse)));
        if self.is_pretend {
            return;
        }
        if closes(near, is_inside) {
            return window.remove_window();
        }
        // When your mouse leaves, nothing is chosen anymore, except for the row of an open submenu.
        if self.was_inside && !is_inside && self.way.at.is_some_and(|(level, _)| level == self.way.open.len())
        {
            self.way.at = None;
            self.waiting = None;
            cx.notify();
        }
        self.was_inside = is_inside;
    }

    fn mouse(&mut self, level: usize, row: usize, to: Point<Pixels>, cx: &mut Context<Self>) {
        let to = to.map(f32::from);
        // Windows also says that it moved when a window opens below it.
        if self.trail.back() == Some(&to) {
            return;
        }
        let from = *self.trail.front().unwrap_or(&to);
        self.trail.push_back(to);
        if self.trail.len() > 5 {
            self.trail.pop_front();
        }
        let submenu = self.places().get(level + 1).copied();
        let is_open = self.way.open.get(level) == Some(&row);
        if !is_open && submenu.is_some_and(|b| is_heading(from, to, b)) {
            self.waiting = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(WAITS).await;
                _ = this.update(cx, |it, cx| it.point(level, row, cx));
            }));
        } else {
            self.point(level, row, cx);
        }
    }

    fn point(&mut self, level: usize, row: usize, cx: &mut Context<Self>) {
        self.waiting = None;
        // The submenu may have closed while this row waited.
        if level <= self.way.open.len() && self.way.point(level, row) {
            cx.notify();
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.waiting = None;
        match event.keystroke.key.as_str() {
            "down" => self.way.step(true),
            "up" => self.way.step(false),
            "right" => _ = self.way.go_in(),
            "left" => _ = self.way.go_out(),
            "enter" | "space" => {
                if !self.way.go_in() {
                    self.pick(window);
                }
            }
            "escape" => {
                if !self.way.go_out() {
                    window.remove_window();
                }
            }
            _ => return,
        }
        if let Some((level, row)) = self.way.at
            && let Some(scroll) = self.scrolls.get(level)
        {
            scroll.scroll_to_item(row);
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn pick(&mut self, window: &mut Window) {
        if let Some(id) = self.way.pick() {
            self.picked.replace(Some(id));
            window.remove_window();
        }
    }

    fn row(&self, level: usize, index: usize, has_icons: bool, cx: &mut Context<Self>) -> AnyElement {
        let zoom = self.spot.text;
        let row = self.way.row((level, index));
        let theme = cx.theme();
        let (text, on) = match &row.entry {
            Entry::Line => {
                return h_flex()
                    .flex_none()
                    .h(px(row.high))
                    .px(px(INSIDE * zoom))
                    .child(div().w_full().h(px(1.)).bg(theme.input))
                    .into_any_element();
            }
            Entry::Check { text, on, .. } => (text, Some(*on)),
            Entry::Item { text, .. } | Entry::Grey { text } | Entry::Group { text, .. } => (text, None),
        };
        let is_group = row.group.is_some();
        let is_open = self.way.open.get(level) == Some(&index);
        let is_at = self.way.at == Some((level, index));
        let color = if row.is_enabled() { theme.foreground } else { rgb(0x7f86a3).into() };
        let tone = match &row.entry {
            Entry::Item { id, .. } => self.tones.get(id),
            _ => None,
        };
        let slot = || h_flex().flex_none().justify_center().w(px(ICON * zoom)).h(px(ICON * zoom));
        let picture = has_icons.then(|| match (tone, icon(text).filter(|_| row.is_enabled())) {
            (Some(tone), _) => {
                slot().child(div().w(px(9. * zoom)).h(px(9. * zoom)).rounded_full().bg(rgb(tone.color)))
            }
            (_, Some(name)) => slot().text_color(theme.muted_foreground).child(draw_icon(name, ICON * zoom)),
            _ => slot(),
        });
        // The words that say what a session does have the color of its dot.
        let words = tone.and_then(|t| text.find(t.words).map(|at| (at..at + t.words.len(), t.color)));
        let words = words.map(|(range, color)| (range, HighlightStyle::color(rgb(color).into())));
        let label = StyledText::new(text.clone()).with_highlights(words);
        let end = match on {
            Some(true) => slot().text_color(theme.ring).child(draw_icon("check", ICON * zoom)),
            _ if is_group => {
                slot().text_color(theme.muted_foreground).child(draw_icon("chevron-right", ICON * zoom))
            }
            _ => slot(),
        };
        let role = if on.is_some() { Role::MenuItemCheckBox } else { Role::MenuItem };
        h_flex()
            .id(("row", level * 10_000 + index))
            .role(role)
            .aria_label(text.clone())
            .when_some(on, |d, on| d.aria_toggled(if on { Toggled::True } else { Toggled::False }))
            .when(is_group, |d| d.aria_expanded(is_open))
            .when(is_at, |d| d.aria_active_descendant())
            .flex_none()
            .h(px(row.high))
            .px(px(INSIDE * zoom))
            .gap(px(GAP * zoom))
            .rounded(px(7.))
            .text_color(color)
            .when(is_at || is_open, |d| d.bg(theme.secondary_active))
            .children(picture)
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(end)
            .on_mouse_move(cx.listener(move |it, event: &MouseMoveEvent, _, cx| {
                it.mouse(level, index, event.position, cx);
            }))
            .when(row.is_enabled(), |d| {
                d.on_click(cx.listener(move |it, _, window, cx| {
                    it.point(level, index, cx);
                    it.pick(window);
                }))
            })
            .into_any_element()
    }

    fn panel(&self, level: usize, place: Bounds<f32>, cx: &mut Context<Self>) -> impl IntoElement {
        let sheet = self.way.sheet(level);
        let has_icons = sheet.has_icons();
        let rows: Vec<_> = (0..sheet.rows.len()).map(|row| self.row(level, row, has_icons, cx)).collect();
        let scroll = &self.scrolls[level];
        // Only when it's higher than the screen: how much of it you see, and where you are.
        let seen = place.size.height / sheet.size.height;
        let bar = (seen < 0.999).then(|| {
            let from = -f32::from(scroll.offset().y) / sheet.size.height * place.size.height;
            div()
                .absolute()
                .right(px(2.))
                .top(px(from))
                .w(px(3.))
                .h(px(place.size.height * seen))
                .rounded_full()
                .bg(rgb(0x5a6080))
        });
        let theme = cx.theme();
        let shadow = |y: f32, blur: f32, dark: f32| BoxShadow {
            color: hsla(0., 0., 0., dark),
            offset: point(px(0.), px(y)),
            blur_radius: px(blur),
            spread_radius: px(0.),
            inset: false,
        };
        div()
            .absolute()
            .left(px(place.left()))
            .top(px(place.top()))
            .w(px(place.size.width))
            .h(px(place.size.height))
            .occlude()
            .rounded(px(11.))
            .bg(theme.muted)
            .shadow(vec![shadow(8., 22., 0.38), shadow(2., 5., 0.28)])
            .child(
                div()
                    .id(("menu", level))
                    .role(Role::Menu)
                    .size_full()
                    .flex()
                    .flex_col()
                    .p(px(EDGE * self.spot.text))
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .children(rows),
            )
            // On top, so that it needs no room of its own.
            .child(div().absolute().inset_0().rounded(px(11.)).border_1().border_color(theme.input))
            .children(bar)
    }
}

impl Render for MenuWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.scrolls.resize_with(self.way.open.len() + 1, ScrollHandle::new);
        let panels: Vec<_> = self
            .places()
            .into_iter()
            .enumerate()
            .map(|(level, place)| self.panel(level, place, cx).into_any_element())
            .collect();
        div()
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .font_family(crate::fonts::TEXT)
            .text_size(px(TEXT * self.spot.text))
            .children(panels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::menu::{HIDES, STARTS};

    const SCREEN: gpui::Size<f32> = gpui::Size { width: 1000.0, height: 800.0 };

    fn way() -> Way {
        let size = Entry::group("Size", vec![Entry::grey("Tiny"), Entry::check("size:210", "Normal", true)]);
        let entries =
            vec![Entry::item("session:a", "blog needs you"), Entry::Line, size, Entry::item("quit", "Quit")];
        Way { root: Sheet::new(entries, 1.0, &|text| text.len() as f32 * 7.0), open: vec![], at: None }
    }

    #[test]
    fn it_opens_at_the_mouse_and_flips_at_the_edges() {
        let needs = size(200.0, 300.0);
        let origin = |x, y| at_mouse(point(x, y), needs, SCREEN).origin;
        assert_eq!(origin(100.0, 100.0), point(100.0, 100.0));
        assert_eq!(origin(900.0, 100.0), point(700.0, 100.0), "to the left");
        assert_eq!(origin(100.0, 790.0), point(100.0, 490.0), "and up");
        // There's no room above or below it either.
        assert_eq!(at_mouse(point(0.0, 400.0), size(200.0, 700.0), SCREEN).origin.y, 0.0);
        let high = at_mouse(point(0.0, 400.0), size(200.0, 2000.0), SCREEN);
        assert_eq!((high.origin.y, high.size.height), (0.0, 800.0), "never higher than the screen");
    }

    #[test]
    fn a_submenu_goes_where_theres_room_and_the_window_covers_it() {
        let (needs, menu) =
            (size(200.0, 100.0), |x| Bounds { origin: point(x, 700.0), size: size(150.0, 90.0) });
        let right = beside(menu(100.0), 720.0, needs, SCREEN);
        assert!((240.0..250.0).contains(&right.left()), "{right:?}");
        assert_eq!(right.bottom(), SCREEN.height, "it moves up at the lower edge");
        let left = beside(menu(840.0), 720.0, needs, SCREEN);
        assert!((840.0..850.0).contains(&left.right()), "{left:?}");

        let way = way();
        let first = at_mouse(point(990.0, 790.0), way.root.size, SCREEN);
        let all = way.root.covers(first, SCREEN);
        assert!(all.left() < first.left() - 100.0, "{all:?}");
        assert!(all.is_contained_within(&Bounds { origin: point(0.0, 0.0), size: SCREEN }), "{all:?}");
    }

    #[test]
    fn the_keyboard_skips_what_you_cant_pick() {
        let mut w = way();
        w.step(true);
        assert_eq!(w.pick().as_deref(), Some("session:a"));
        w.step(true);
        assert_eq!(w.at, Some((0, 2)), "not the line");
        assert_eq!(w.pick(), None, "a submenu only opens");
        assert!(w.go_in());
        assert_eq!((w.at, w.pick().as_deref()), (Some((1, 1)), Some("size:210")), "not the grey one");
        assert!(!w.go_in());
        assert!(w.go_out());
        assert_eq!((w.at, w.open.len()), (Some((0, 2)), 0));
        assert!(!w.go_out(), "now, Escape closes everything");
        w.step(true);
        w.step(true);
        assert_eq!(w.at, Some((0, 0)), "from the last one to the first one");
        w.step(false);
        assert_eq!(w.pick().as_deref(), Some("quit"));
    }

    #[test]
    fn a_mouse_on_its_way_to_the_submenu_can_cross_other_rows() {
        let submenu = Bounds { origin: point(200.0, 100.0), size: size(150.0, 200.0) };
        let from = point(100.0, 110.0);
        assert!(is_heading(from, point(110.0, 125.0), submenu));
        assert!(!is_heading(from, point(101.0, 125.0), submenu), "down");
        assert!(!is_heading(from, point(90.0, 112.0), submenu), "away from it");
        assert!(!is_heading(from, from, submenu));
        let left = Bounds { origin: point(-100.0, 100.0), ..submenu };
        assert!(is_heading(from, point(90.0, 112.0), left));

        let mut w = way();
        assert!(w.point(0, 2) && w.open == [2]);
        assert!(!w.point(0, 2));
        assert!(w.point(1, 1) && w.open == [2]);
        assert!(w.point(0, 1) && w.open.is_empty() && w.at.is_none(), "a line closes it, and isn't chosen");
    }

    #[test]
    fn it_closes_when_you_do_something_else() {
        let near = |clicked, left| Near { mouse: point(0, 0), clicked, left };
        assert!(!closes(near(false, false), false), "only moving away isn't enough");
        assert!(!closes(near(true, false), true));
        assert!(closes(near(true, false), false));
        assert!(closes(near(false, true), true));
    }

    #[test]
    fn all_its_icons_are_there() {
        for name in
            ["Size", "Quit", "View profile", "Nickname", "Mute all sounds", "Evolution", STARTS, HIDES]
        {
            let path = format!("icons/{}.svg", icon(name).unwrap());
            assert!(matches!(Icons.load(&path), Ok(Some(_))), "{path}");
        }
        assert!(matches!(Icons.load("icons/check.svg"), Ok(Some(_))));
        assert!(matches!(Icons.load("icons/sun.svg"), Ok(Some(_))), "the ones of our other windows too");
    }
}
