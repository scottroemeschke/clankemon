//! The window on your desktop: a clankemon or an egg, a sign above it, and a speech bubble.

use std::{
    cell::Cell,
    collections::VecDeque,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::Result;
use clankemon_art::{
    Move, Pack,
    egg::{Color, Motion, Strength},
    signs::Sign,
    summon::Throw,
};
use clankemon_core::{Creature, Id, News};
use clankemon_desktop::{Desktop, Layer, Monitor, bring_to_front, screens, tray_size};
use clankemon_events::{Clock, Session, Sessions, State, event::StuckReason, plugins, project};
use gpui::{
    AppContext as _, Bounds, Context, DisplayId, Entity, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ObjectFit, ParentElement as _, Pixels, PlatformDisplay, Point, Render, RenderImage,
    SharedString, Size, Styled as _, StyledImage as _, Subscription, Window, canvas, div, img, point,
    prelude::FluentBuilder as _, px, rgb, size,
};
use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
};

use crate::{
    actor::{Clankemon, EggOnDesk, GrowingUp, Place, SignOnDesk},
    arrival::{Arrival, Coming},
    bubbles::Bubbles,
    corner::Needs,
    game::{Game, PlayNow},
    home::{self, Page},
    kept::{self, Behind, Kept},
    levels::Levels,
    lively,
    menu::{self, Choice},
    menu_window::{self, Menus},
    motion,
    music::{self, GROW, HATCH, Music, Orb},
    names,
    options::Options,
    picture,
    quiet::{self, Quiet},
    ready::{self, Ready},
    sound,
    stage::Stage,
    terminal::{self, Shows},
    together::{Cue, Lights, Together, WIDEST, Who},
    tray::{self, Head, Icon},
};

/// You can grab it where it's at least this solid, from 0 to 255.
const SOLID: u8 = 40;
/// Room for the speech bubble above it, while there is one, and a little below its feet.
const BUBBLE: f32 = 100.0;
/// How much longer it gets when you lift it quickly.
const STRETCHES: f32 = 1.34;
const BELOW: f32 = 14.0;
/// How wide and high a sign is, when a grown-up is one pixel high.
const SIGN: f32 = 0.27;
/// How long it takes until somebody else is there.
const APPEARS: f32 = 0.3;
/// A speech bubble needs at least this width.
const NARROWEST: f32 = 300.0;
/// How long one that just hatched stays, before it goes to your collection. And how long it takes to go.
const VISIT: f32 = 12.0;
const GOES: f32 = 0.8;
pub const NORMAL: f32 = 210.0;
/// How often its eyes look for your mouse.
const LOOKS: Duration = Duration::from_millis(100);
/// How often it looks how big the icon in the tray has to be.
const LOOKS_AT_TRAY: Duration = Duration::from_secs(2);
/// How often it looks if it's still in its corner.
const LOOKS_AT_CORNER: Duration = Duration::from_millis(300);
/// After this long, somebody comes at the start, whether we know where there's room or not.
const STARTS: Duration = Duration::from_millis(800);
/// How long it stays after the last agent has ended.
const LINGERS: Duration = Duration::from_secs(5 * 60);
/// This far away from its head, it looks as far to the side as it can. When a grown-up is one pixel high.
const FAR: f32 = 1.6;

/// Whether you can see your clankemon right now, for the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Whereabouts {
    #[default]
    Out,
    /// The egg has its place.
    Egg,
    HiddenByYou,
    /// No agent runs.
    Rests,
    FullScreen,
}

/// The window asks for it with `comes_back`, and the one on your desktop does it with its next picture.
#[derive(Default)]
struct Seen {
    now: Whereabouts,
    comes_back: bool,
}

impl gpui::Global for Seen {}

pub fn whereabouts(cx: &gpui::App) -> Whereabouts {
    cx.try_global::<Seen>().map(|seen| seen.now).unwrap_or_default()
}

/// Shows it again, whatever hides it. Only another program in full screen is stronger.
pub fn come_back(cx: &mut gpui::App) {
    match whereabouts(cx) {
        Whereabouts::Egg => kept::change(cx, |kept| kept.always_clankemon = true),
        Whereabouts::Rests => kept::change(cx, |kept| kept.only_with_agents = false),
        _ => cx.default_global::<Seen>().comes_back = true,
    }
}

/// Calls you when that changes.
pub fn on_whereabouts<V: 'static>(
    cx: &mut Context<V>,
    changed: impl FnMut(&mut V, &mut Context<V>) + 'static,
) -> gpui::Subscription {
    cx.observe_global::<Seen>(changed)
}

/// Somebody who's only here for a moment, instead of your clankemon and the egg.
enum Guest {
    Nobody,
    /// It just hatched or grew up, and soon goes to your collection.
    Visitor(Box<Clankemon>, Instant),
    /// One of yours grows up. It may be the one from your desktop.
    Growing {
        it: Box<GrowingUp>,
        is_yours: bool,
    },
}

/// The music of a big moment, and what still has to happen with it. It's also there when you hear nothing, so that
/// the moment is the same without music.
struct Jingle {
    /// When you hear its first note.
    since: Instant,
    lasts: f32,
    /// It stops when this is gone.
    music: Option<Music>,
    /// When the new one chirps, and when it cheers once more. In seconds of the music.
    chirp: Option<f32>,
    cheers: Option<f32>,
}

impl Jingle {
    fn start(tune: &'static music::Tune, volume: f32, chirp: f32, cheers: Option<f32>) -> Self {
        let music = Music::play(tune, volume);
        // The speakers need a moment, so everybody else starts a bit later.
        let since = Instant::now() + Duration::from_secs_f32(music::LATE);
        Self { since, lasts: tune.lasts, music, chirp: Some(chirp), cheers }
    }

    fn seconds(&self) -> f32 {
        self.since.elapsed().as_secs_f32()
    }
}

/// There's only ever one on your desktop, unless you put two together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    Clankemon,
    Egg,
    Guest,
}

/// Everybody who needs a place in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Group {
    it: Place,
    beside: Option<Beside>,
}

/// The second one of two.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Beside {
    place: Place,
    /// How far its middle is from the middle of the first one. To the left, that's below zero.
    away: f32,
    /// The farthest that it can be away, so that the window doesn't have to change all the time.
    at_most: f32,
    /// The left and the right end of both, from the middle of the first one. Only while the lights are out.
    dark: Option<(f32, f32)>,
}

/// Where everything is in the window. The middle of the first one is always in the middle.
struct Layout {
    window: Size<Pixels>,
    /// Whoever is there.
    it: Bounds<f32>,
    beside: Option<Bounds<f32>>,
    /// A dark spot around both.
    dark: Option<Bounds<f32>>,
    /// How wide a bubble can be.
    bubble: f32,
    /// How far its middle is from the middle of whoever is there.
    aside: f32,
    /// Where it starts, if it's below the feet.
    under: Option<f32>,
    /// How far down the ground is.
    ground: f32,
    /// What's behind it, if you want that.
    behind: Bounds<f32>,
}

impl From<Place> for Group {
    fn from(it: Place) -> Self {
        Self { it, beside: None }
    }
}

/// What else needs room right now. Without any of it, the window is as small as the drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Around {
    /// A bubble, the light of a big moment, or somebody who's just here for a visit.
    is_wide: bool,
    /// How far the middle of the bubble is from the middle of the first one.
    over: f32,
    /// How far above the ground a sign goes.
    sign: Option<f32>,
    has_background: bool,
    /// Somebody who comes right now, and how far its middle is from the middle of the first one.
    comes: Option<(f32, Place)>,
    edges: Edges,
}

/// How much of the screen is left around it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Edges {
    /// From its middle to the left and the right edge of the screen.
    left: f32,
    right: f32,
    /// Above its head, there's no room for a bubble. So that goes below its feet.
    is_at_top: bool,
}

impl Default for Edges {
    fn default() -> Self {
        Self { left: f32::MAX, right: f32::MAX, is_at_top: false }
    }
}

fn layout(group: impl Into<Group>, height: f32, around: &Around) -> Layout {
    let Group { it, beside } = group.into();
    let second = beside.map(|b| b.place);
    let highest = |of: fn(&Place) -> f32| second.as_ref().map_or(0.0, of).max(of(&it));
    let (above, head) = (highest(|p| p.above), highest(|p| p.head));
    let bubble = if around.is_wide { it.width.max(it.room).max(NARROWEST) } else { it.width };
    // Near an edge of the screen, a bubble goes to the side, so that you can still read it.
    let over = around.over;
    let (left, right) = (bubble / 2.0 - around.edges.left - over, bubble / 2.0 - around.edges.right + over);
    let aside = if around.is_wide { over + left.max(0.0) - right.max(0.0) } else { 0.0 };
    let half = beside.map_or(0.0, |b| b.at_most + b.place.width / 2.0).max(bubble / 2.0 + aside.abs());
    let half = around.comes.map_or(half, |(away, it)| half.max(away.abs() + it.width / 2.0));
    let mut below = highest(|p| p.height - p.above).max(BELOW);
    if let Some((_, it)) = around.comes {
        below = below.max(it.height - it.above);
    }
    let under = (around.is_wide && around.edges.is_at_top).then_some(below);
    if under.is_some() {
        below += BUBBLE;
    }
    // The background always has room for a sign, so that it stays the same when one comes.
    let background = head + height * SIGN + 16.0;
    let mut ground = above.max(head * STRETCHES).max(around.sign.unwrap_or(0.0));
    ground = ground.max(around.comes.map_or(0.0, |(_, it)| it.above));
    if around.has_background {
        ground = ground.max(background);
    }
    if around.is_wide && under.is_none() {
        ground = ground.max(BUBBLE + above);
    }
    let dark = beside.and_then(|b| b.dark).map(|(left, right)| {
        // Its edge is soft, so it has to be bigger than both.
        let (wide, high) = ((right - left) * 1.3 + 0.2 * height, head * 1.55);
        below = below.max(high / 2.0 - head * 0.46);
        ground = ground.max(high / 2.0 + head * 0.46);
        let middle = half + (left + right) / 2.0;
        // The window doesn't get wider for it, so it can't be wider than the window.
        let wide = wide.min(2.0 * middle.min(2.0 * half - middle));
        Bounds {
            origin: point(middle - wide / 2.0, ground - head * 0.46 - high / 2.0),
            size: size(wide, high),
        }
    });
    let at = |place: &Place, middle: f32| Bounds {
        origin: point(middle - place.width / 2.0, ground - place.above),
        size: size(place.width, place.height),
    };
    let top = (ground - background).max(0.0);
    let (left, right) = beside.map_or((0.0, 0.0), |b| {
        let end = b.away + b.place.width / 2.0 * b.away.signum();
        (end.min(0.0), end.max(0.0))
    });
    let (left, right) = (half + left.min(-it.width / 2.0), half + right.max(it.width / 2.0));
    Layout {
        window: size(px(half * 2.0), px(ground + below)),
        it: at(&it, half),
        beside: beside.map(|b| at(&b.place, half + b.away)),
        dark,
        bubble,
        aside,
        under: under.map(|below| ground + below),
        ground,
        behind: Bounds { origin: point(left, top), size: size(right - left, ground + below - top) },
    }
}

/// How big the window has to be for this clankemon alone, and how much of that is below its feet.
/// A huge one is as high as this part of the screen. Above it, there's room for a bubble.
const FULL: f32 = 0.72;
/// And at most as wide as this part, for a screen that stands upright.
const FULLY_WIDE: f32 = 0.6;
/// How much of its drawing is its body. Around that is room for its movements.
const BODY: f32 = 0.7;
/// Nothing is drawn higher than this, in real pixels. Above that, it costs too much time, and the graphics card makes it
/// bigger.
const SHARPEST: f32 = 760.0;

/// How high a huge one is on a screen of this size.
fn fills(screen: Size<f32>) -> f32 {
    (screen.height * FULL).min(screen.width * FULLY_WIDE).max(380.0)
}

/// How high a grown-up is when it opens, in logical pixels.
pub fn height_at_start(kept: &Kept, cx: &gpui::App) -> f32 {
    if !kept.is_huge() {
        return kept.height.unwrap_or(NORMAL);
    }
    let all = cx.displays();
    let its = kept.anchor.as_ref().map_or(&kept.screen, |anchor| &anchor.screen);
    let its = all.iter().find(|screen| its.is_some() && name_of(&***screen) == *its).cloned();
    its.or_else(|| cx.primary_display())
        .map_or(menu::HUGE as f32, |screen| fills(screen.bounds().size.map(f32::from)))
}

/// Where its feet go so that all of it is on the screen, in the pixels of the screen.
fn inside(on: &Monitor, feet: Point<i32>, half: f32, head: f32) -> Point<i32> {
    let (half, head) = ((half * on.scale).round() as i32, (head * on.scale).round() as i32);
    let between = |at: i32, from: i32, to: i32| if from > to { (from + to) / 2 } else { at.clamp(from, to) };
    let free = on.free;
    let x = between(feet.x, free.left() + half, free.right() - half);
    // Its feet stay above the taskbar, also if it's higher than the screen.
    point(x, feet.y.max(free.top() + head).min(free.bottom()))
}

pub fn window_size(clankemon: &Clankemon, height: f32) -> (Size<Pixels>, f32) {
    let layout = layout(clankemon.place(height), height, &Around::default());
    (layout.window, f32::from(layout.window.height) - layout.ground)
}

/// One of your screens.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub id: DisplayId,
    /// The id is another one after a restart, but this stays.
    pub name: Option<String>,
    pub area: Bounds<Pixels>,
    /// How far down it stands at first: above the taskbar or the Dock.
    pub ground: Pixels,
}

/// On a Mac, GPUI counts from the corner of each screen. So a place only means something together with its screen.
pub const EACH_SCREEN_STARTS_AT_0: bool = cfg!(target_os = "macos");

impl Screen {
    pub fn new(display: &dyn PlatformDisplay) -> Self {
        let area = display.bounds();
        // The Dock can have any height, or be at the side.
        let ground = match cfg!(target_os = "macos") {
            true => display.visible_bounds().bottom() - px(8.),
            false => area.bottom() - px(64.),
        };
        Self { id: display.id(), name: name_of(display), area, ground }
    }
}

fn name_of(display: &dyn PlatformDisplay) -> Option<String> {
    display.uuid().ok().map(|id| id.to_string())
}

/// Where it stands when the program starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub screen: Option<DisplayId>,
    /// The middle of its feet.
    pub feet: Point<Pixels>,
}

impl Spot {
    /// Where you put it. If that's not on a screen anymore, for example without your second monitor, it's the
    /// corner of the main one.
    pub fn new(
        kept: &Kept,
        (size, below): (Size<Pixels>, f32),
        main: Option<&Screen>,
        screens: &[Screen],
        each_starts_at_0: bool,
    ) -> Self {
        let before = kept.feet.and_then(|(x, y)| {
            // A little above the feet, so that at least the legs can be seen and grabbed.
            let legs = point(px(x), px(y - 20.));
            let all = || screens.iter().filter(|s| s.area.contains(&legs));
            let same = all().find(|s| s.name.is_some() && s.name == kept.screen);
            let screen = same.or_else(|| all().next().filter(|_| !each_starts_at_0))?;
            // GPUI only takes a place if the middle of the window is on that screen.
            let highest = screen.area.top() + px(1. - below) + size.height / 2.;
            Some(Self { screen: Some(screen.id), feet: point(px(x), px(y).max(highest)) })
        });
        before.unwrap_or_else(|| {
            let area = main.map(|s| s.area).unwrap_or_default();
            let ground = main.map(|s| s.ground).unwrap_or_default();
            let corner = point(area.right() - size.width / 2. - px(80.), ground);
            Self { screen: main.map(|s| s.id), feet: corner }
        })
    }

    /// The window around it.
    pub fn window(&self, (size, below): (Size<Pixels>, f32)) -> Bounds<Pixels> {
        let origin = point(self.feet.x - size.width / 2., self.feet.y + px(below) - size.height);
        Bounds { origin, size }
    }
}

/// An agent that needs you or can't go on, as a bubble with a button.
#[derive(Clone, PartialEq)]
struct Ask {
    session: String,
    text: SharedString,
    project: SharedString,
}

/// How it gets longer when you lift it, and flatter when it lands: a spring.
#[derive(Default)]
struct Spring {
    /// 0 is normal, and 0.1 is 10% higher.
    at: f32,
    speed: f32,
    is_held: bool,
    /// How far down the window was.
    top: f32,
}

impl Spring {
    const STIFF: f32 = 260.0;
    const DAMP: f32 = 21.0;

    fn tick(&mut self, is_held: bool, top: f32, seconds: f32) {
        if self.is_held && !is_held {
            self.speed -= 6.0;
        }
        let moved = if self.is_held && is_held { self.top - top } else { 0.0 };
        (self.is_held, self.top) = (is_held, top);
        // While it hangs there, it's a bit longer. Moving it up stretches it more, and down less.
        let wanted = if is_held { 0.11 + (moved * 0.007).clamp(-0.2, 0.2) } else { 0.0 };
        // In small steps, so that it stays calm when Windows wakes us up late.
        let step = seconds.min(0.1) / 8.0;
        for _ in 0..8 {
            self.speed += ((wanted - self.at) * Self::STIFF - self.speed * Self::DAMP) * step;
            self.at = (self.at + self.speed * step).clamp(-0.28, 0.34);
        }
    }

    /// Whatever it gains in height, it loses in width.
    fn apply(&self, b: Bounds<f32>, ground: f32) -> Bounds<f32> {
        if self.at.abs() < 0.002 {
            return b;
        }
        let (high, wide) = (1.0 + self.at, 1.0 / (1.0 + self.at));
        let width = b.size.width * wide;
        Bounds {
            origin: point(b.origin.x + (b.size.width - width) / 2.0, ground - (ground - b.origin.y) * high),
            size: size(width, b.size.height * high),
        }
    }
}

pub struct Companion {
    game: Entity<Game>,
    clankemon: Clankemon,
    /// The other one, while two are together.
    together: Option<Together>,
    /// The one of the two that you clicked for its menu.
    asked: Option<Id>,
    /// The one that matures now, also while you don't see it.
    egg: Option<EggOnDesk>,
    guest: Guest,
    /// Who still has to come to your desktop, and who comes right now.
    coming: VecDeque<Coming>,
    arrival: Option<Arrival>,
    /// What you hear of that. It goes on for a moment when it's there.
    orb: Option<Orb>,
    /// It was hidden, because you wanted that or because no agent ran. So it comes again.
    was_away: bool,
    /// Who the visitor is.
    visitor: Option<Id>,
    jingle: Option<Jingle>,
    sign: SignOnDesk,
    /// Your clankemon is there until then, although an egg matures: something just happened to it.
    stays: Option<Instant>,
    /// Who's there now, and since when.
    shown: (Shown, Instant),
    does: Move,
    /// The size that the window has, for whoever is there, and how far down the ground is in it.
    fits: Option<(Size<Pixels>, f32)>,
    edges: Edges,
    looked_at_corner: Instant,
    /// You hold it, or just let go.
    was_held: bool,
    /// Where it should go, and how many times we've tried.
    goes_to: (Point<i32>, u32),
    /// When we last saw an agent.
    last_agent: Option<Instant>,
    /// You want to see it, although no agent runs.
    is_called: bool,
    /// A light in the colors of the egg, while it hatches, and how long it stays once the new one is there.
    glow: Option<Arc<RenderImage>>,
    glow_stays: f32,
    dark: Option<Arc<RenderImage>>,
    /// The dreams that came true, and you haven't seen it yet. That needs no click.
    dreams: VecDeque<News>,
    /// What you clicked on, and it hasn't started yet.
    wanted: VecDeque<News>,
    /// What's ready. It waits for your click.
    ready: Option<Ready>,
    levels: Levels,
    /// It's happy about a new level. Of two, the other one doesn't answer then, because that makes a sound.
    is_silent: bool,
    desktop: Desktop,
    menus: Menus,
    options: Options,
    height: f32,
    started: Instant,
    old_pictures: Vec<Arc<RenderImage>>,
    /// Until the window has its first size.
    starts_at: Option<Spot>,
    /// What the window has done of what you chose. Our other window can change that, too.
    kept: Kept,
    /// You want it to be quiet, or Windows is set to "do not disturb".
    is_quiet: bool,
    ticks: u32,
    drawn: u32,
    stage: Stage,
    needs_you: usize,
    bubbles: Bubbles,
    /// Until you answer or look, this is more important than anything else that it says.
    ask: Option<Ask>,
    /// Where the bubble with the button is. You can click there.
    ask_is_at: Rc<Cell<Bounds<Pixels>>>,
    spring: Spring,
    ticked: Instant,
    /// When its eyes last looked for your mouse.
    looked: Instant,
    /// What the tray shows, and when we last looked how big it has to be there.
    icon: Option<(Icon, Instant)>,
    /// Less motion: everybody only fades from one pose to the next.
    holds_still: bool,
    _subscriptions: Vec<Subscription>,
}

impl Companion {
    pub fn new(
        game: Entity<Game>,
        clankemon: Clankemon,
        spot: Spot,
        options: Options,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let kept = kept::get(cx).clone();
        let height = options.height.unwrap_or_else(|| height_at_start(&kept, cx));
        let mut desktop = Desktop::new(
            window,
            "Clankemon",
            &menu::small(&kept, &Clock::now()),
            options.show_in_captures || !kept.hides_from_captures,
        );
        desktop.stack(layer(&kept));
        desktop.set_tray_picture(tray::ours(tray_size()).ok());
        let usual = Duration::from_secs_f32(1.0 / options.frames_per_second);
        cx.spawn_in(window, async move |this, cx| {
            let (mut next, mut pause) = (Instant::now(), usual);
            loop {
                // Windows often wakes us up late. Counting from the last plan evens that out.
                next = (next + pause).max(Instant::now());
                cx.background_executor().timer(next.saturating_duration_since(Instant::now())).await;
                let somebody_comes = this.update_in(cx, |it, window, cx| {
                    it.tick(window, cx);
                    it.arrival.is_some()
                });
                pause = match somebody_comes {
                    Ok(true) => Arrival::pause(usual),
                    Ok(false) => usual,
                    Err(_) => break,
                };
            }
        })
        .detach();
        let news = cx.subscribe_in(&game, window, |it, _, news: &News, _, cx| it.hear(news, cx));
        let plays = cx.subscribe(&game, |it, _, PlayNow(moment): &PlayNow, _| it.play_now(moment));
        // Not every Linux desktop shows a tray icon. So whoever hid it gets it back by starting the program again.
        #[cfg(target_os = "linux")]
        cx.subscribe(&game, |it, _, _: &crate::game::ShowWindow, _| it.desktop.show_again()).detach();
        cx.subscribe(&game, |it, _, _: &crate::game::ShowWindow, _| it.is_called = true).detach();
        // Somebody who's only here for a picture is there right away.
        let comes = options.show.is_none() || options.summon.is_some();
        let mut it = Self {
            game,
            clankemon,
            together: None,
            asked: None,
            egg: None,
            guest: Guest::Nobody,
            coming: VecDeque::new(),
            arrival: None,
            orb: None,
            was_away: false,
            visitor: None,
            jingle: None,
            sign: SignOnDesk::default(),
            stays: None,
            shown: (Shown::Clankemon, Instant::now()),
            does: Move::Idle,
            fits: None,
            edges: Edges::default(),
            looked_at_corner: Instant::now(),
            was_held: false,
            goes_to: (point(0, 0), 0),
            last_agent: None,
            is_called: !options.at_login,
            glow: None,
            glow_stays: 0.0,
            dark: None,
            dreams: VecDeque::new(),
            wanted: VecDeque::new(),
            ready: None,
            levels: Levels::default(),
            is_silent: false,
            desktop,
            menus: Menus::default(),
            options,
            height,
            started: Instant::now(),
            old_pictures: Vec::new(),
            starts_at: Some(spot),
            kept,
            is_quiet: false,
            ticks: 0,
            drawn: 0,
            stage: Stage::new(now()),
            needs_you: 0,
            bubbles: Bubbles::default(),
            ask: None,
            ask_is_at: Rc::default(),
            spring: Spring::default(),
            ticked: Instant::now(),
            looked: Instant::now(),
            icon: None,
            holds_still: motion::is_less(cx),
            _subscriptions: vec![news, plays],
        };
        it.keep_quiet(cx);
        it.look_for_egg(cx);
        let is_second = it.look_for_second(cx);
        if comes {
            it.comes(Who::First, false);
            if is_second {
                it.comes(Who::Second, false);
            }
        }
        it.shown.0 = it.shows();
        it.draw(window);
        it
    }

    /// Something happened in your world.
    fn hear(&mut self, news: &News, cx: &mut Context<Self>) {
        let game = self.game.read(cx);
        match news {
            News::FoundEgg { egg } => {
                let eggs = game.world.eggs();
                let is_first = eggs.first().is_some_and(|e| e.id() == *egg);
                let is_special = eggs.iter().any(|e| e.id() == *egg && e.is_special());
                self.say(match (is_first, is_special) {
                    (true, false) => "You found an egg!",
                    (true, true) => "You found a special egg!",
                    (false, false) => "You found another egg! It\u{2019}s in your queue.",
                    (false, true) => "You found a special egg! It\u{2019}s in your queue.",
                });
                self.look_for_egg(cx);
            }
            News::Hint { number, text, .. } => {
                let text = text.clone();
                self.shake(match number {
                    1 => Strength::Soft,
                    2 => Strength::Firm,
                    _ => Strength::Hard,
                });
                self.say(&text);
            }
            News::DreamCameTrue { .. } => self.dreams.push_back(news.clone()),
            News::LaidEgg { egg, .. } => {
                let egg = game.world.eggs().iter().find(|e| e.id() == *egg);
                let egg = egg.map(|egg| EggOnDesk::new(egg, &game.catalog));
                if let (Some(Ok(egg)), Some(lights)) =
                    (egg, self.together.as_mut().and_then(|t| t.lights.as_mut()))
                {
                    lights.egg = Some(egg);
                }
                self.bubbles.clear();
                self.say("New egg from breeding!");
            }
            News::Hatched { creature } => {
                let Some(it) = game.world.creature(*creature) else { return };
                let name = names::of(it, &game.catalog);
                // Nobody needs the hints anymore.
                self.bubbles.clear();
                let kind = it.species.to_string();
                let category = it.origin.category.as_ref().and_then(|c| game.catalog.category(c));
                let parents = it.parents().map(|both| both.map(|id| game.world.creature(id)));
                let text = match category {
                    Some(c) => format!("{name} hatched! Found with {}.", c.name),
                    None => format!("{name} hatched!"),
                };
                let parents = parents.and_then(|[a, b]| {
                    let [a, b] = [a?, b?].map(|parent| names::of(parent, &game.catalog));
                    Some(format!("Parents: {a} and {b}."))
                });
                if game.world.companions().contains(creature) {
                    return;
                }
                match Clankemon::new(&kind, names::form(it.form), names::look(it)) {
                    Ok(visitor) => {
                        self.guest = Guest::Visitor(Box::new(visitor), Instant::now());
                        self.visitor = Some(*creature);
                    }
                    Err(error) => crate::log::failed("draw", format_args!("can't show {kind}"), &error),
                }
                // With its music, it chirps where the band makes room for it.
                if self.jingle.is_none() {
                    sound::call(it, cx);
                }
                self.say(&text);
                if let Some(parents) = parents {
                    self.say(&parents);
                }
            }
            News::LevelUp { creature, level } => self.levels.reached(*creature, *level),
            News::CategoryComplete { category } => {
                let name = game.catalog.category(category).map(|c| c.name.clone());
                self.say(&format!("{} complete!", name.unwrap_or_default()));
            }
            News::ChangedCompanions | News::ChangedLook { .. } if self.options.show.is_none() => {
                let is_first_new = self.change(cx);
                let is_second_new = self.look_for_second(cx);
                let is_new = is_first_new || is_second_new;
                // You want to see what you've just chosen, also while there's an egg.
                if is_new && matches!(self.guest, Guest::Nobody) {
                    self.stays = Some(Instant::now() + Duration::from_secs_f32(VISIT));
                }
                // Another form of the same one didn't come to your desktop.
                if is_new && *news == News::ChangedCompanions {
                    let is_visible = self.desktop.is_visible();
                    if is_first_new {
                        self.comes(Who::First, is_visible);
                    }
                    if is_second_new {
                        self.comes(Who::Second, is_visible);
                    }
                }
            }
            _ => {}
        }
        cx.notify();
    }

    /// Shows who's on your desktop now. Says if that's something new.
    fn change(&mut self, cx: &mut Context<Self>) -> bool {
        let game = self.game.read(cx);
        let Some(it) = game.world.companions().first().and_then(|id| game.world.creature(*id)) else {
            return false;
        };
        let (kind, form, look) = (it.species.to_string(), names::form(it.look()), names::look(it));
        if (&kind, form, &look) == (&self.clankemon.kind, self.clankemon.form, &self.clankemon.look) {
            return false;
        }
        match Clankemon::new(&kind, form, look) {
            Ok(clankemon) => {
                self.clankemon = clankemon;
                self.shown.1 = Instant::now();
            }
            Err(error) => crate::log::failed("draw", format_args!("can't show {kind}"), &error),
        }
        true
    }

    /// Finds the one that you put next to it. Says if that's something new.
    fn look_for_second(&mut self, cx: &mut Context<Self>) -> bool {
        let game = self.game.read(cx);
        let second = game.world.companions().get(1).and_then(|id| game.world.creature(*id));
        let Some(it) = second.filter(|_| self.options.show.is_none()) else {
            self.clankemon.is_mirrored = false;
            self.together = None;
            self.stops_coming(Who::Second);
            return false;
        };
        let step = game.together().map_or(0, Game::closeness);
        let (kind, form, look) = (it.species.to_string(), names::form(it.look()), names::look(it));
        if let Some(t) = self.together.as_mut().filter(|t| t.id == it.id) {
            t.step = step;
            if (&kind, form, &look) == (&t.second.kind, t.second.form, &t.second.look) {
                return false;
            }
        }
        match (Clankemon::new(&kind, form, look), &mut self.together) {
            (Ok(second), Some(t)) if t.id == it.id => t.second = second,
            (Ok(second), t) => *t = Some(Together::new(it.id, second, step, sound::quiet_start_left(cx))),
            (Err(error), _) => crate::log::failed("draw", format_args!("can't show {kind}"), &error),
        }
        true
    }

    /// From now on, it's on its way.
    fn comes(&mut self, who: Who, calls: bool) {
        self.stops_coming(who);
        // In a demo, it's always the same.
        let is_demo = self.options.pretends().is_some() || self.options.show.is_some();
        let any = || if is_demo { Throw::Classic } else { Arrival::any_throw() };
        let throw = self.options.summon.unwrap_or_else(any);
        self.coming.push_back(Coming { who, calls, throw });
    }

    /// It isn't on its way anymore.
    fn stops_coming(&mut self, who: Who) {
        self.coming.retain(|c| c.who != who);
        if self.arrival.as_ref().is_some_and(|a| a.coming.who == who) {
            self.end_arrival();
        }
    }

    /// Whoever comes right now is there at once, and its sound ends too.
    fn end_arrival(&mut self) {
        self.old_pictures.extend(self.arrival.take().and_then(|a| a.picture));
        self.orb = None;
    }

    /// Whether you don't see it yet, because it's still on its way.
    fn is_coming(&self, who: Who) -> bool {
        self.coming.iter().chain(self.arrival.as_ref().map(|a| &a.coming)).any(|c| c.who == who)
    }

    /// The next one who has to come. With less motion, or while an egg is there instead, nobody makes a show of it.
    fn next_arrival(&mut self, window: &Window, cx: &Context<Self>) {
        let is_seen = !self.holds_still && self.shown.0 == Shown::Clankemon && !self.is_dark();
        // It also ends when you want it to be quiet now, and for the music of a big moment.
        if self.orb.is_some() && (sound::summon_volume(cx) == 0.0 || self.jingle.is_some() || self.is_dark())
        {
            self.orb = None;
        }
        if let Some(arrival) = &mut self.arrival {
            if arrival.calls_now() {
                let who = arrival.coming.who;
                self.call(who, cx);
            }
            if !is_seen {
                self.end_arrival();
            } else if self.arrival.as_ref().is_some_and(Arrival::is_done) {
                // Its sound goes on for a moment.
                self.old_pictures.extend(self.arrival.take().and_then(|a| a.picture));
            } else {
                return;
            }
        }
        // At the start, it takes a moment until we know where there's room for it.
        if is_seen && self.edges == Edges::default() && self.started.elapsed() < STARTS {
            return;
        }
        while let Some(coming) = self.coming.pop_front() {
            let away = self.both().map(|t| t.away(&self.clankemon, self.height, None));
            let (it, side) = match (coming.who, &self.together) {
                // It comes from where there's more room, and never through the other one.
                (Who::First, _) => {
                    let is_right = self.edges.right > self.edges.left;
                    (&self.clankemon, away.map_or(if is_right { 1.0 } else { -1.0 }, |away| -away))
                }
                (Who::Second, Some(t)) => (&t.second, away.unwrap_or(1.0)),
                (Who::Second, None) => continue,
            };
            if !is_seen {
                if coming.calls {
                    self.call(coming.who, cx);
                }
                continue;
            }
            let volume = if coming.calls { sound::summon_volume(cx) } else { 0.0 };
            let tune = music::summon(coming.throw);
            if volume > 0.0 && !music::prepare(tune) {
                // Its sound has to be ready, so that both start together.
                self.coming.push_front(coming);
                return;
            }
            let size = (self.height, self.sharp(window));
            // The one before has to be gone first, because its end would also end this one.
            self.orb = None;
            self.orb = Orb::play(tune, volume);
            self.arrival = Some(Arrival::new(coming, it, size, side, self.orb.is_some()));
            return;
        }
    }

    fn call(&self, who: Who, cx: &Context<Self>) {
        let game = self.game.read(cx);
        let it = game.world.companions().get(usize::from(who == Who::Second));
        it.and_then(|id| game.world.creature(*id)).inspect(|it| sound::call(it, cx));
    }

    /// The two on your desktop, while you see them.
    fn both(&self) -> Option<&Together> {
        self.together.as_ref().filter(|_| self.shown.0 == Shown::Clankemon)
    }

    fn is_dark(&self) -> bool {
        self.together.as_ref().is_some_and(|t| t.lights.is_some())
    }

    /// Who should be there now.
    fn shows(&self) -> Shown {
        if self.is_dark() {
            return Shown::Clankemon;
        }
        let is_at_dawn =
            self.clankemon.is_at_dawn() || self.together.as_ref().is_some_and(|t| t.second.is_at_dawn());
        let is_busy = is_at_dawn || self.stays.is_some_and(|until| Instant::now() < until);
        match (&self.guest, &self.egg) {
            (Guest::Visitor(..) | Guest::Growing { .. }, _) => Shown::Guest,
            (_, Some(egg)) if egg.is_hatching() => Shown::Egg,
            (_, Some(_)) if !self.kept.always_clankemon && !is_busy && self.options.show.is_none() => {
                Shown::Egg
            }
            _ => Shown::Clankemon,
        }
    }

    /// Finds the egg that matures now.
    fn look_for_egg(&mut self, cx: &mut Context<Self>) {
        let game = self.game.read(cx);
        match (&mut self.egg, game.world.eggs().first()) {
            (Some(shown), Some(egg)) if shown.id == egg.id() => shown.set_progress(egg.progress()),
            (shown, Some(egg)) => match EggOnDesk::new(egg, &game.catalog) {
                Ok(egg) => *shown = Some(egg),
                Err(error) => crate::log::failed("draw", "can't show an egg", &error),
            },
            (shown, None) => *shown = None,
        }
    }

    fn shake(&mut self, strength: Strength) {
        if let Some(egg) = self.egg.as_mut().filter(|egg| !egg.is_hatching() && !egg.holds_still) {
            egg.play(Motion::Shake(strength));
        }
    }

    /// You clicked on *Hatch*, *Evolve* or *Breed*, here or in the window.
    fn play_now(&mut self, moment: &News) {
        if !self.wanted.contains(moment) {
            self.wanted.push_back(moment.clone());
        }
        self.show_it();
    }

    /// Something big happens right now, or somebody is coming.
    fn is_in_a_moment(&self) -> bool {
        self.egg.as_ref().is_some_and(EggOnDesk::is_hatching)
            || self.is_dark()
            || self.clankemon.is_at_dawn()
            || self.arrival.is_some()
            || !matches!(self.guest, Guest::Nobody)
    }

    /// The bubble with the button for what's ready. Everything else that it says is short, so that comes first.
    fn offers(&self) -> Option<&Ready> {
        self.ready.as_ref().filter(|_| self.ask.is_none() && self.bubbles.text().is_none())
    }

    /// You want to see it, whether you hid it or no agent runs.
    fn show_it(&mut self) {
        self.is_called = true;
        self.desktop.rest(false);
        if self.desktop.is_hidden_by_you() {
            self.desktop.toggle_hidden();
        }
    }

    /// The next big moment: what you clicked on, or a dream that came true.
    fn next_moment(&mut self, window: &Window, cx: &mut Context<Self>) {
        let is_needed = self.needs_you > 0 || self.ask.is_some();
        let waits = is_needed || self.is_quiet;
        let Some(next) = next(&self.wanted, &self.dreams, waits).filter(|_| !self.is_in_a_moment()) else {
            return;
        };
        // Its music has to be ready, so that it starts with the first picture. That takes a moment once.
        let tune = match next {
            News::ReadyToHatch { .. } => Some(&HATCH.tune),
            News::ReadyToGrow { .. } => Some(&GROW.tune),
            _ => None,
        };
        let (is_wanted, volume) = (!self.wanted.is_empty(), sound::music_volume(cx));
        if tune.is_some_and(|tune| volume > 0.0 && !music::prepare(tune)) {
            return;
        }
        let wanted = self.wanted.pop_front().filter(|moment| {
            // You may have clicked twice, or separated the two in the meantime.
            let game = self.game.read(cx);
            game.world.waiting(&game.catalog).contains(moment)
        });
        let next = if is_wanted { wanted } else { self.dreams.pop_front() };
        match next {
            Some(News::ReadyToHatch { egg: id }) => {
                self.look_for_egg(cx);
                if let Some(egg) = &mut self.egg
                    && egg.id == id
                {
                    let jingle = Jingle::start(&HATCH.tune, volume, HATCH.chirp, Some(HATCH.cheers));
                    egg.hatch(HATCH.plan(), jingle.since);
                    self.glow = Some(picture::glow(egg.color()));
                    self.glow_stays = if egg.is_special() { 4.5 } else { 1.5 };
                    self.jingle = Some(jingle);
                }
            }
            Some(News::ReadyToGrow { creature }) => {
                if let Err(error) = self.start_growing(creature, window, cx) {
                    crate::log::failed("draw", "it can't grow up", &error);
                }
            }
            Some(News::DreamCameTrue { creature }) => {
                let game = self.game.read(cx);
                let is_here = game.world.companions().contains(&creature) && self.options.show.is_none();
                let dream = game.world.creature(creature).and_then(|c| c.dream()).filter(|_| is_here);
                let Some(dream) = dream else { return };
                match self.together.as_mut().filter(|t| t.id == creature) {
                    Some(t) => t.second.becomes_holo(),
                    None => self.clankemon.becomes_holo(),
                }
                self.stays = Some(Instant::now() + Duration::from_secs_f32(VISIT));
                self.bubbles.clear();
                self.say("Dream completed!");
                self.say(&dream.of);
            }
            Some(News::ReadyToLay { pair }) => {
                let laid = self.game.read(cx).world.stats().laid;
                if let Some(together) = &mut self.together {
                    // In the demo, it's always the same egg, but you want to hear them all.
                    let egg = u64::from(laid) + self.options.demo.map_or(0, |_| now());
                    together.lights = Some(Lights::out(pair, music::dark(egg)));
                    self.dark = Some(picture::dark());
                    self.bubbles.clear();
                }
            }
            _ => {}
        }
    }

    /// Somebody reached a new level. That's only a small moment, so everything else comes first.
    fn next_level(&mut self, cx: &mut Context<Self>) {
        let is_visible = self.desktop.is_visible();
        let is_busy = self.needs_you > 0
            || self.ask.is_some()
            || !self.wanted.is_empty()
            || !self.dreams.is_empty()
            || self.is_in_a_moment()
            || (is_visible && !self.bubbles.is_empty());
        let Some((id, level)) = self.levels.next(self.is_quiet, is_busy) else { return };
        let game = self.game.read(cx);
        let is_here = game.world.companions().contains(&id) && self.options.show.is_none();
        // Growing up says it better.
        let Some(it) = game.world.creature(id).filter(|it| is_here && !it.will_grow()) else { return };
        let is_alone = self.together.is_none() && self.shown.0 == Shown::Clankemon;
        let text = match is_alone {
            true => format!("Level {level}!"),
            false => format!("{} is level {level}!", names::of(it, &game.catalog)),
        };
        self.levels.show(id, level, Instant::now());
        if is_visible {
            self.say(&text);
        }
        let is_second = self.together.as_ref().is_some_and(|t| t.id == id);
        if !is_second && self.does != Move::Celebrating {
            self.stage.play(Move::Celebrating, self.clankemon.seconds(Move::Celebrating), now());
            self.is_silent = true;
        }
    }

    /// Two that are together: where they stand and look, what they say to each other, and the moment in the dark.
    fn next_step_of_both(&mut self, is_free: bool, seconds: f32, cx: &mut Context<Self>) {
        let Some(together) = &mut self.together else { return };
        let now = Instant::now();
        let volume = sound::music_volume(cx);
        together.step = self.game.read(cx).together().map_or(0, Game::closeness);
        if let Some(who) = together.chats.tick(now, is_free && together.lights.is_none()) {
            let it = if who == Who::First { &self.clankemon } else { &together.second };
            let lasts = sound::play_with(&it.kind, it.form, it.look.is_holo, 1.0, cx);
            together.chats.lasts(lasts);
        }
        if volume == 0.0
            && let Some(lights) = &mut together.lights
        {
            lights.music = None;
        }
        let cue = together.lights.as_mut().and_then(Lights::cue);
        match cue {
            Some(Cue::Music) => {
                if let Some(lights) = &mut together.lights {
                    lights.music = Music::play(&lights.tune.tune, volume);
                }
            }
            Some(Cue::Egg) => {
                let pair = together.lights.as_ref().map(|lights| lights.pair);
                self.game.update(cx, |game, cx| {
                    game.play(cx, |world, catalog, now| {
                        pair.map_or(vec![], |two| world.lay(catalog, two, now))
                    });
                });
            }
            Some(Cue::End) => {
                self.old_pictures.extend(self.dark.take());
                let lights = together.lights.take();
                self.old_pictures.extend(lights.and_then(|lights| lights.egg?.picture));
            }
            None => {}
        }
        if let Some(together) = &mut self.together {
            together.tick(&mut self.clankemon, now, seconds);
        }
    }

    /// The second one stands on the left, unless there's only room on the right.
    fn choose_side(&mut self, window: &Window, cx: &Context<Self>) {
        let Some(together) = self.together.as_mut().filter(|t| t.lights.is_none()) else { return };
        let feet = window.bounds().center();
        let screens = match EACH_SCREEN_STARTS_AT_0 {
            true => window.display(cx).into_iter().collect(),
            false => cx.displays(),
        };
        let Some(screen) = screens.iter().map(|d| d.bounds()).find(|b| b.contains(&feet)) else { return };
        let needs = together.away(&self.clankemon, self.height, None).abs()
            + together.second.place(self.height).width / 4.0;
        let room = |side: f32| {
            f32::from(if side < 0.0 { feet.x - screen.left() } else { screen.right() - feet.x }) - needs
        };
        if room(together.side) < 0.0 && room(-together.side) > room(together.side) {
            together.side = -together.side;
        }
    }

    /// What the second one does. Two aren't busier than one, so it leaves your agents to the first one.
    fn second_does(&mut self) -> Move {
        let does = self.does;
        let Some(together) = &mut self.together else { return Move::Idle };
        let calls = together.chats.calls(Instant::now()).is_some_and(|(who, _)| who == Who::Second);
        let level = self.levels.of(together.id, Instant::now());
        let is_happy = level.is_some_and(|(_, since)| since < together.second.seconds(Move::Celebrating));
        match together.second.does_at_dawn() {
            _ if together.lights.is_some() => Move::Idle,
            Some(does) => does,
            None if calls => Move::Idle,
            None if is_happy => Move::Celebrating,
            None if does == Move::Sleeping => Move::Sleeping,
            None => Move::Idle,
        }
    }

    /// It grows up where your clankemon or the egg was.
    fn start_growing(&mut self, id: Id, window: &Window, cx: &mut Context<Self>) -> Result<()> {
        let game = self.game.read(cx);
        let Some(it) = game.world.creature(id).filter(|c| c.is_ready_to_grow) else { return Ok(()) };
        let Some(next) = it.form.next() else { return Ok(()) };
        let kind = it.species.to_string();
        let element = Pack::get().element(&kind).unwrap_or_default();
        let old = Clankemon::new(&kind, names::form(it.look()), names::look(it))?;
        let next = Clankemon::new(&kind, names::form(next), names::look(it))?;
        let is_yours = game.world.companions().first() == Some(&id) && self.options.show.is_none();
        let name = names::of(it, &game.catalog);
        let jingle = Jingle::start(&GROW.tune, sound::music_volume(cx), GROW.chirp, None);
        let size = (self.height, self.sharp(window));
        let growing = GrowingUp::new(id, &old, next, &element, size, (GROW.plan(), jingle.since));
        self.jingle = Some(jingle);
        self.bubbles.clear();
        self.guest = Guest::Growing { it: Box::new(growing), is_yours };
        self.say(&format!("{name} is evolving!"));
        Ok(())
    }

    /// It's done: from now on, it's really the next form.
    fn has_grown(&mut self, done: GrowingUp, is_yours: bool, cx: &mut Context<Self>) {
        let id = done.id;
        if is_yours {
            self.clankemon = done.next;
            self.stage.play(Move::Celebrating, self.clankemon.seconds(Move::Celebrating), now());
            self.stays = Some(Instant::now() + Duration::from_secs_f32(VISIT));
        } else {
            self.guest = Guest::Visitor(Box::new(done.next), Instant::now());
            self.visitor = Some(id);
            self.glow = None;
        }
        self.game.update(cx, |game, cx| game.play(cx, |world, _, now| world.grow(id, now)));
        self.look_for_second(cx);
        let game = self.game.read(cx);
        if let Some(it) = game.world.creature(id) {
            let kind = names::of_kind(&it.species.to_string(), names::form(it.form), &game.catalog);
            let text = match &it.name {
                Some(name) => format!("{name} evolved into {kind}!"),
                None => format!("It evolved into {kind}!"),
            };
            self.bubbles.clear();
            self.say(&text);
        }
    }

    /// Moves the egg and the guest on to what comes next.
    fn next_step(&mut self, cx: &mut Context<Self>) {
        if let Some(jingle) = &mut self.jingle {
            let seconds = jingle.seconds();
            let new = match &self.guest {
                Guest::Visitor(who, _) => Some(&**who),
                Guest::Growing { it, .. } => Some(&it.next),
                Guest::Nobody => None,
            };
            if sound::music_volume(cx) == 0.0 {
                jingle.music = None;
            }
            if let Some(who) = new.filter(|_| jingle.chirp.is_some_and(|at| seconds >= at)) {
                jingle.chirp = None;
                sound::play_with(&who.kind, who.form, who.look.is_holo, 1.0, cx);
            }
            if seconds >= jingle.lasts {
                self.jingle = None;
            }
        }
        match &self.guest {
            Guest::Growing { it, .. } if it.is_done() => {
                if let Guest::Growing { it, is_yours } = std::mem::replace(&mut self.guest, Guest::Nobody) {
                    self.has_grown(*it, is_yours, cx);
                }
            }
            Guest::Visitor(_, since) if since.elapsed().as_secs_f32() > VISIT => {
                self.guest = Guest::Nobody;
                self.glow = None;
            }
            _ => {}
        }
        if let Some(egg) = self.egg.take_if(|egg| egg.is_open()) {
            let id = egg.id;
            self.game
                .update(cx, |game, cx| game.play(cx, |world, catalog, now| world.hatch(catalog, id, now)));
        } else if !self.egg.as_ref().is_some_and(EggOnDesk::is_hatching) {
            self.look_for_egg(cx);
        }
    }

    fn place(&self) -> Place {
        match (&self.guest, &self.egg, self.shown.0) {
            (Guest::Growing { it, .. }, _, Shown::Guest) => it.place(),
            (Guest::Visitor(who, _), _, Shown::Guest) => who.place(self.height),
            (_, Some(egg), Shown::Egg) => egg.place(self.height),
            _ => self.clankemon.place(self.height),
        }
    }

    fn layout_is_wide(&self) -> bool {
        let is_calm = matches!(self.guest, Guest::Nobody) && self.glow.is_none();
        let is_dark = self.both().is_some_and(|t| t.lights.is_some());
        !is_calm || is_dark || self.ask.is_some() || self.ready.is_some() || self.bubbles.text().is_some()
    }

    fn layout(&self) -> Layout {
        let has_sign = self.sign.picture.is_some() || self.sign.is_shown();
        let around = Around {
            is_wide: self.layout_is_wide(),
            over: self.offers().map_or(0.0, |ready| self.middle_of(ready)),
            sign: has_sign.then(|| self.sign_above() + self.height * SIGN + 2.0),
            has_background: self.kept.behind != Behind::Nothing,
            comes: self.arrival.as_ref().map(|a| (self.away(a.coming.who), a.place())),
            edges: self.edges,
        };
        layout(self.group(), self.height, &around)
    }

    /// How far its middle is from the middle of the first one.
    fn away(&self, who: Who) -> f32 {
        let both = self.both().filter(|_| who == Who::Second);
        both.map_or(0.0, |t| t.away(&self.clankemon, self.height, None))
    }

    /// Where the bubble with the button goes: between two who breed, or above the one that evolves.
    fn middle_of(&self, ready: &Ready) -> f32 {
        match ready.moment {
            News::ReadyToLay { .. } => self.away(Who::Second) / 2.0,
            News::ReadyToGrow { creature } if self.both().is_some_and(|t| t.id == creature) => {
                self.away(Who::Second)
            }
            _ => 0.0,
        }
    }

    fn group(&self) -> Group {
        let beside = self.both().map(|t| Beside {
            place: t.second.place(self.height),
            away: t.away(&self.clankemon, self.height, None),
            at_most: t.away(&self.clankemon, self.height, Some(WIDEST)).abs(),
            dark: t.lights.is_some().then(|| t.ends(&self.clankemon, self.height)),
        });
        Group { it: self.place(), beside }
    }

    /// How far it is above the ground. Only an egg hops as a whole.
    fn lift(&self) -> f32 {
        self.egg.as_ref().filter(|_| self.shown.0 == Shown::Egg).map_or(0.0, |egg| egg.lift(self.height))
    }

    /// Whether it hides, because no agent runs. Not during the setup, and not in the middle of something.
    fn may_rest(&mut self, cx: &Context<Self>) -> bool {
        let game = self.game.read(cx);
        let now = Clock::now().now;
        if game.sessions.list().iter().any(|session| session.is_running(now)) {
            (self.last_agent, self.is_called) = (Some(Instant::now()), false);
            return false;
        }
        // Before the first agent, it would never come back.
        let had_agent = game.world.creatures().iter().any(|it| it.xp > 0.0);
        let is_busy = !self.wanted.is_empty()
            || !matches!(self.guest, Guest::Nobody)
            || self.egg.as_ref().is_some_and(EggOnDesk::is_hatching)
            || self.is_dark()
            || self.options.show.is_some();
        self.kept.only_with_agents
            && self.kept.setup.is_none()
            && !self.is_called
            && !is_busy
            && !game.is_demo()
            && had_agent
            && self.last_agent.is_none_or(|at| at.elapsed() > LINGERS)
    }

    /// Moves it into the corner that you chose, and finds out how much room there is around it.
    fn keep_in_corner(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.desktop.is_dragging() {
            self.was_held |= self.spring.is_held;
            return;
        }
        if !self.was_held && self.looked_at_corner.elapsed() < LOOKS_AT_CORNER {
            return;
        }
        self.looked_at_corner = Instant::now();
        let (Some((size, ground)), Some(area)) = (self.fits, self.desktop.area()) else { return };
        let screens = screens();
        let anchor = self.kept.anchor.as_ref().filter(|_| matches!(self.guest, Guest::Nobody));
        let anchor = anchor.and_then(|it| Some((it, &screens[it.screen(&screens)?])));
        let stands_on = screens.iter().find(|screen| screen.area.contains(&area.center()));
        // Without its screen, such as one that you unplugged, it comes back to the one with its corner.
        let Some(here) = stands_on.or(anchor.map(|(_, on)| on)) else {
            self.was_held = false;
            return;
        };
        if self.kept.is_huge() && self.options.height.is_none() {
            // A click may have brought it to the front.
            self.desktop.stack(Layer::Behind);
            let real = here.area.size.map(|length| length as f32 / here.scale);
            if (self.height - fills(real)).abs() > 1.0 {
                self.height = fills(real);
                return;
            }
        }
        // Its new size isn't there yet.
        if stands_on.is_some() && (area.size.height as f32 - f32::from(size.height) * here.scale).abs() > 3.0
        {
            return;
        }
        let was_held = std::mem::take(&mut self.was_held);
        let below = f32::from(size.height) - ground;
        let feet = point(area.center().x, area.bottom() - (below * here.scale).round() as i32);
        let around = Around { has_background: self.kept.behind != Behind::Nothing, ..Around::default() };
        let (alone, head) = (layout(self.group(), self.height, &around), self.place().head);
        let to = anchor.map(|(anchor, on)| {
            let (half, sign) = (f32::from(alone.window.width) / 2.0, self.height * SIGN + 4.0);
            let needs = match self.kept.behind {
                Behind::Nothing => Needs { half, head, sign, foot: 0.0 },
                // Then you see the whole window, and that has the margin.
                _ => {
                    let foot = f32::from(alone.window.height) - alone.ground;
                    Needs { half, head: alone.ground, sign: 0.0, foot }
                }
            };
            (anchor.feet(on, needs), on)
        });
        let is_huge = self.kept.is_huge();
        // Without a corner, it stays where you put it. But of a huge one, half could be somewhere else.
        let all_of_it = || (inside(here, feet, self.place().room / 2.0 * BODY, head), here);
        if let Some((to, on)) = to.or_else(|| is_huge.then(all_of_it)) {
            let far = (to.x - feet.x).abs().max((to.y - feet.y).abs());
            // You dragged it somewhere else, so that's where it stays.
            if was_held && anchor.is_some() && far as f32 > 8.0 * here.scale {
                return kept::change(cx, |kept| kept.anchor = None);
            }
            if self.goes_to.0 != to {
                self.goes_to = (to, 0);
            }
            if far > 1 && self.goes_to.1 < 8 {
                self.goes_to.1 += 1;
                let real = |length: f32| (length * on.scale).round() as i32;
                let (width, height) = (real(size.width.into()), real(size.height.into()));
                let origin = point(to.x - width / 2, to.y + real(below) - height);
                let place = self.desktop.move_to(Bounds { origin, size: gpui::size(width, height) });
                cx.spawn_in(window, async move |_, _| place()).detach();
                return;
            }
            if far <= 1 {
                self.goes_to.1 = 0;
            }
        }
        // While there's a bubble, it doesn't jump to the other side. The one with the button can stay for days, so it
        // does.
        if !self.layout_is_wide() || self.offers().is_some() {
            let (left, right) = (feet.x - here.free.left(), here.free.right() - feet.x);
            let above = (feet.y - here.free.top()) as f32 / here.scale;
            self.edges = Edges {
                left: left as f32 / here.scale - 4.0,
                right: right as f32 / here.scale - 4.0,
                // A huge one has more room above its head than the screen, and doesn't need it.
                is_at_top: above < if is_huge { head } else { alone.ground } + BUBBLE * 0.7,
            };
        }
    }

    fn tell_where_it_is(&mut self, cx: &mut Context<Self>) {
        if cx.try_global::<Seen>().is_some_and(|seen| seen.comes_back) {
            cx.default_global::<Seen>().comes_back = false;
            self.show_it();
        }
        let now = match (self.desktop.is_visible(), self.shown.0) {
            (false, _) if self.desktop.is_hidden_by_you() => Whereabouts::HiddenByYou,
            (false, _) if self.desktop.rests() => Whereabouts::Rests,
            (false, _) => Whereabouts::FullScreen,
            (true, Shown::Egg) => Whereabouts::Egg,
            (true, _) => Whereabouts::Out,
        };
        // Whoever shows it only has to know when it changes.
        if whereabouts(cx) != now {
            cx.default_global::<Seen>().now = now;
        }
    }

    /// Gives the window the size that it needs. Its feet stay where they are.
    fn fit(&mut self, window: &Window, cx: &Context<Self>) {
        let (new, scale) = (self.layout(), window.scale_factor());
        let needs = (new.window, new.ground);
        // While you hold it, it follows the mouse with the size that it has.
        if self.fits == Some(needs) || (self.spring.is_held && self.desktop.is_dragging()) {
            return;
        }
        let below = |(size, ground): (Size<Pixels>, f32)| f32::from(size.height) - ground;
        // When it opens on a screen with another zoom level, Windows makes the window bigger or smaller and moves
        // its middle. So the first time, it gets its exact place.
        let is_there = |spot: &Spot| window.display(cx).map(|d| d.id()) == spot.screen;
        if let Some(spot) = self.starts_at.take().filter(is_there) {
            self.fits = Some(needs);
            let area = spot.window((new.window, below(needs)));
            let real = |length: Pixels| (f32::from(length) * scale).round() as i32;
            let (width, height) = (real(area.size.width), real(area.size.height));
            let left = (f32::from(spot.feet.x) * scale - width as f32 / 2.0).round() as i32;
            let origin = point(left, real(area.bottom()) - height);
            let place = self.desktop.place(Bounds { origin, size: size(width, height) });
            cx.spawn(async move |_, _| place()).detach();
            return;
        }
        // At the start, the window has room for the clankemon.
        let before = self.fits.unwrap_or_else(|| {
            let alone = layout(self.clankemon.place(self.height), self.height, &Around::default());
            (alone.window, alone.ground)
        });
        let lower = (below(needs) - below(before)) * scale;
        self.fits = Some(needs);
        let size = new.window;
        let resize =
            self.desktop.resize(f32::from(size.width) * scale, f32::from(size.height) * scale, lower);
        cx.spawn(async move |_, _| resize()).detach();
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.menus.choice().or_else(|| self.desktop.choice()).and_then(menu::choice) {
            Some(Choice::Quit) => {
                crate::log::will_stop("you chose Quit");
                return cx.quit();
            }
            Some(Choice::ShowOrHide) if self.desktop.rests() || self.desktop.is_hidden_by_you() => {
                self.show_it();
            }
            Some(Choice::ShowOrHide) => self.desktop.toggle_hidden(),
            Some(Choice::Open) => home::open(self.game.clone(), Page::Home, cx),
            Some(Choice::ItsPage) => {
                if let Some(id) = self.myself(cx).map(|it| it.id) {
                    home::open(self.game.clone(), Page::Creature(id), cx);
                }
            }
            Some(Choice::Nickname) => {
                if let Some(id) = self.myself(cx).map(|it| it.id) {
                    home::open(self.game.clone(), Page::Nickname(id), cx);
                }
            }
            Some(Choice::Change) => home::open(self.game.clone(), Page::Chooser, cx),
            Some(Choice::Quiet(how)) => {
                kept::change(cx, |kept| kept.quiet_until = how.until(&Clock::now()));
            }
            Some(Choice::Sounds) => kept::change(cx, |kept| kept.sounds = !kept.sounds),
            Some(Choice::Session(id)) => self.go_to(&id, cx),
            Some(Choice::Appearance(form)) => {
                if let Some(id) = self.myself(cx).map(|it| it.id) {
                    self.game.update(cx, |game, cx| game.play(cx, |world, _, _| world.choose_look(id, form)));
                }
            }
            Some(Choice::AlwaysClankemon(always)) => kept::change(cx, |kept| kept.always_clankemon = always),
            Some(Choice::Behind(behind)) => kept::change(cx, |kept| kept.behind = behind),
            Some(Choice::OnTop) => kept::change(cx, |kept| kept.on_top = !kept.on_top),
            Some(Choice::HidesFromCaptures) => {
                kept::change(cx, |kept| kept.hides_from_captures = !kept.hides_from_captures);
            }
            Some(Choice::Size(height)) => kept::change(cx, |kept| kept.height = Some(height as f32)),
            None => {}
        }
        if self.kept.quiet_until.is_some() && quiet::until(&self.kept, now()).is_none() {
            kept::change(cx, |kept| kept.quiet_until = Quiet::End.until(&Clock::now()));
        }
        self.do_what_you_chose(cx);
        self.keep_quiet(cx);
        self.show_icon(cx);
        self.holds_still = motion::is_less(cx);
        // You started over, so nobody is here until you choose your first one again.
        if self.options.show.is_none() && self.game.read(cx).world.companions().is_empty() {
            terminal::show(Shows::Nobody, cx);
            return window.remove_window();
        }
        if self.options.measure.is_some_and(|limit| self.started.elapsed() >= limit) {
            let seconds = self.started.elapsed().as_secs_f32();
            println!("{:.1} frames a second, {}", self.drawn as f32 / seconds, self.desktop.usage(seconds));
            crate::log::will_stop("it only had to run for a moment");
            return cx.quit();
        }
        self.next_level(cx);
        let game = self.game.read(cx);
        let sessions = game.sessions.list();
        let does = self.stage.update(&sessions, |does| self.clankemon.seconds(does), now());
        // A question at the end of a turn can wait for days. Once you know it, nothing has to wait with it.
        let needs_you = sessions.iter().filter(|s| match s.state {
            State::NeedsYou { .. } => true,
            State::Ready { asks, .. } => asks && self.stage.is_new(&s.id),
            _ => false,
        });
        let needs_you = needs_you.count();
        let does = self.options.does.unwrap_or(does);
        self.ask = asks(&sessions, &self.stage).filter(|_| !self.is_quiet);
        let is_free = self.wanted.is_empty() && !self.is_in_a_moment();
        let may_offer = is_free && !self.is_quiet && self.options.show.is_none();
        self.ready = may_offer.then(|| ready::first(game)).flatten();
        let shows = self.in_terminal(does, cx);
        if needs_you != self.needs_you {
            self.desktop.show_in_tray(needs_you);
            self.needs_you = needs_you;
        }
        terminal::show(shows, cx);
        self.remember(window, cx);
        let rests = self.may_rest(cx);
        self.desktop.rest(rests);
        self.tell_where_it_is(cx);
        self.was_away |= self.desktop.rests() || self.desktop.is_hidden_by_you();
        if !self.desktop.is_visible() {
            if let Some(lights) = self.together.as_mut().and_then(|t| t.lights.as_mut()) {
                lights.music = None;
            }
            if let Some(jingle) = &mut self.jingle {
                jingle.music = None;
            }
            self.end_arrival();
            return;
        }
        self.next_moment(window, cx);
        self.next_step(cx);
        let shows = self.shows();
        if shows != self.shown.0 {
            self.shown = (shows, Instant::now());
        }
        if std::mem::take(&mut self.was_away) {
            if self.holds_still {
                // Nobody makes a show of it then, so it fades in.
                self.shown.1 = Instant::now();
            }
            self.comes(Who::First, false);
            if self.together.is_some() {
                self.comes(Who::Second, false);
            }
        }
        self.next_arrival(window, cx);
        if !self.desktop.is_dragging() {
            self.choose_side(window, cx);
        }
        self.fit(window, cx);
        self.keep_in_corner(window, cx);
        // Until then, a test can pretend that there are sessions.
        if self.started.elapsed() > Duration::from_secs(3)
            && let Some(submenu) = self.options.menu.take()
        {
            let (at, scale) = (window.bounds().center(), window.scale_factor());
            let at = at.map(|x| (f32::from(x) * scale) as i32);
            self.open_menu(Some((at, submenu)), cx);
        }
        if self.options.dream && self.started.elapsed() > Duration::from_secs(3) {
            self.options.dream = false;
            self.clankemon.becomes_holo();
        }
        if self.options.level_up && self.started.elapsed() > Duration::from_secs(3) {
            // Otherwise, there would be an egg in front of it.
            if self.game.read(cx).hurries() {
                self.game.update(cx, |game, cx| game.let_it_hurry(false, cx));
            } else if self.started.elapsed() > Duration::from_secs(6) {
                self.options.level_up = false;
                self.game.update(cx, |game, cx| game.play(cx, |world, _, _| world.pretend_to_level_up()));
            }
        }
        if let Some(lights_out) = self.options.together
            && self.started.elapsed() > Duration::from_secs(if lights_out { 5 } else { 1 })
        {
            self.options.together = None;
            self.game.update(cx, |game, cx| {
                if !lights_out {
                    // Otherwise, there would always be an egg in front of them.
                    game.let_it_hurry(false, cx);
                }
                game.pretend_to_be_two(lights_out, cx);
            });
            // You asked for it when you started it, so that needs no click.
            for it in ready::all(self.game.read(cx)) {
                if lights_out && matches!(it.moment, News::ReadyToLay { .. }) {
                    self.play_now(&it.moment);
                }
            }
        }
        let was_happy = self.does == Move::Celebrating;
        self.does = match &self.guest {
            Guest::Visitor(who, since) => {
                let long = who.seconds(Move::Celebrating);
                // On the last chords of its music, it cheers once more.
                let cheers = self.jingle.as_ref().and_then(|j| Some((j.seconds(), j.cheers?)));
                let cheers = cheers.is_some_and(|(seconds, at)| (at..at + long).contains(&seconds));
                if cheers || since.elapsed().as_secs_f32() < long { Move::Celebrating } else { Move::Idle }
            }
            Guest::Growing { .. } => Move::Idle,
            Guest::Nobody => self.clankemon.does_at_dawn().unwrap_or(does),
        };
        let (now, is_held) = (Instant::now(), self.spring.is_held && self.desktop.is_dragging());
        let seconds = (now - self.ticked).as_secs_f32();
        match self.holds_still {
            true => self.spring = Spring { is_held, ..Spring::default() },
            false => self.spring.tick(is_held, window.bounds().origin.y.into(), seconds),
        }
        self.ticked = now;
        let is_calm = matches!(self.does, Move::Idle | Move::Working) && self.ask.is_none();
        let is_free = is_calm && !is_held && self.shown.0 == Shown::Clankemon;
        self.next_step_of_both(is_free, seconds, cx);
        if let Some(together) = self.together.as_mut().filter(|_| self.shown.0 == Shown::Clankemon) {
            if was_happy && self.does != Move::Celebrating && !std::mem::take(&mut self.is_silent) {
                together.chats.react(now);
            }
            if together.lights.is_some() || together.chats.is_on() {
                self.does = Move::Idle;
            }
        }
        if let Some(egg) = &mut self.egg {
            egg.does(self.does);
        }
        self.draw(window);

        let layout = self.layout();
        let scale = window.scale_factor();
        let pixels = |x: f32| (x * scale).round() as i32;
        let (left, top) = (pixels(layout.it.origin.x), pixels(layout.it.origin.y - self.lift()));
        let behind = layout.behind.map(|x| x * scale);
        let wide = (layout.it.size.width * scale).max(1.0);
        let looked_at = Cell::new(None);
        // Its eyes only need to know that a few times a second.
        let looks = self.looked.elapsed() >= LOOKS;
        if looks {
            self.looked = Instant::now();
        }
        let head = point(
            (layout.it.origin.x + layout.it.size.width / 2.0) * scale,
            (layout.ground - self.place().head * 0.75) * scale,
        );
        let far = FAR * self.height * scale;
        let mouse = Cell::new(None);
        // The same for the second one.
        let both = self.together.as_ref().filter(|_| self.shown.0 == Shown::Clankemon);
        let is_hidden = both.is_some_and(|t| t.solid() < 0.5);
        let second = both.zip(layout.beside).map(|(t, b)| {
            let head = layout.ground - t.second.place(self.height).head * 0.75;
            (&t.second, b.map(|x| x * scale), point((b.origin.x + b.size.width / 2.0) * scale, head * scale))
        });
        let (second_looked_at, second_mouse) = (Cell::new(None), Cell::new(None));
        let (clankemon, guest, egg, shown) = (&self.clankemon, &self.guest, &self.egg, self.shown.0);
        let has_background = self.kept.behind != Behind::Nothing;
        let has_button = self.ask.is_some() || self.offers().is_some();
        let ask = has_button.then(|| self.ask_is_at.get());
        let come = [Who::First, Who::Second].map(|who| self.is_coming(who) && shown == Shown::Clankemon);
        // The pictures of a huge one have fewer pixels than the screen.
        let drawn = self.sharp(window) / scale;
        self.desktop.let_clicks_through(|x, y| {
            let side = |at: i32, from: f32| ((at as f32 - from) / far).clamp(-1.0, 1.0);
            let on_picture = |at: i32| (at as f32 * drawn) as i32;
            mouse.set(Some((side(x, head.x), side(y, head.y))));
            let mut is_second = false;
            if let Some((who, b, head)) = &second {
                second_mouse.set(Some((side(x, head.x), side(y, head.y))));
                let (at_x, at_y) = (x - b.origin.x.round() as i32, y - b.origin.y.round() as i32);
                is_second = !come[1] && who.opacity_at(on_picture(at_x), on_picture(at_y)) >= SOLID;
                second_looked_at.set(is_second.then(|| at_x as f32 / b.size.width));
            }
            let (at_x, at_y) = (x - left, y - top);
            let (on_x, on_y) = (on_picture(at_x), on_picture(at_y));
            let opacity = match (guest, egg, shown) {
                (Guest::Growing { .. }, _, Shown::Guest) => 0,
                (Guest::Visitor(who, _), _, Shown::Guest) => who.opacity_at(on_x, on_y),
                (_, Some(egg), Shown::Egg) => egg.opacity_at(on_x, on_y),
                _ => clankemon.opacity_at(on_x, on_y),
            };
            let is_there = opacity >= SOLID && !come[0];
            if is_there && shown == Shown::Clankemon {
                looked_at.set(Some(at_x as f32 / wide));
            }
            let is_behind = has_background && behind.contains(&point(x as f32, y as f32));
            let is_ask = ask.is_some_and(|b| b.contains(&point(px(x as f32 / scale), px(y as f32 / scale))));
            // In the dark, there's nobody to click on.
            ((!is_there && !is_second) || is_hidden) && !is_behind && !is_ask
        });
        self.clankemon.looked_at = looked_at.get();
        if looks {
            self.clankemon.eyes_follow = mouse.get();
        }
        if let Some(together) = self.together.as_mut().filter(|_| self.shown.0 == Shown::Clankemon) {
            together.second.looked_at = second_looked_at.get();
            if looks {
                together.second.eyes_follow = second_mouse.get();
            }
            if let Some(there) = together.looks_at(Who::First, now) {
                self.clankemon.eyes_follow = Some(there);
            }
            if let Some(there) = together.looks_at(Who::Second, now) {
                together.second.eyes_follow = Some(there);
            }
        }
        let lights = self.together.as_ref().and_then(|t| t.lights.as_ref());
        if self.ask.is_some() || lights.is_some_and(|lights| lights.egg.is_none()) {
            // Whatever else it wanted to say can wait.
        } else {
            // Also while it's quiet: you have to know when your clankemon can't be saved.
            self.bubbles.tick(Instant::now(), || self.game.update(cx, |game, _| game.warning()));
        }
        cx.notify();
    }

    /// Who's in the terminal: the same one as on your desktop, so an egg takes its place there too.
    fn in_terminal(&self, does: Move, cx: &Context<Self>) -> Shows {
        // Nobody says anything there, because it has no bubble.
        let silent = |does| if does == Move::Talking { Move::Idle } else { does };
        let game = self.game.read(cx);
        if let Some(egg) = self.egg.as_ref().filter(|_| self.shows() == Shown::Egg) {
            return Shows::Egg(egg.typed(), (!egg.is_hatching()).then(|| silent(does)));
        }
        let (it, id, does) = match &self.guest {
            Guest::Visitor(who, _) => (&**who, self.visitor, self.does),
            _ => {
                let id = game.world.companions().first().filter(|_| self.options.show.is_none());
                (&self.clankemon, id.copied(), if self.clankemon.is_at_dawn() { self.does } else { does })
            }
        };
        let creature = id.and_then(|id| game.world.creature(id));
        Shows::Clankemon {
            kind: it.kind.clone(),
            form: it.form,
            look: it.look.clone(),
            name: creature.map_or_else(
                || names::of_kind(&it.kind, it.form, &game.catalog),
                |creature| names::of(creature, &game.catalog),
            ),
            level: creature.map(Creature::level),
            says: id
                .and_then(|id| self.levels.of(id, Instant::now()))
                .map(|(level, _)| format!("Level {level}!")),
            does: silent(does),
        }
    }

    /// Whoever is there now, because somebody new may just have come.
    fn hold_still(&mut self) {
        let still = self.holds_still;
        (self.clankemon.holds_still, self.sign.holds_still) = (still, still);
        if let Some(egg) = &mut self.egg {
            egg.holds_still = still;
        }
        if let Guest::Visitor(who, _) = &mut self.guest {
            who.holds_still = still;
        }
        if let Some(together) = &mut self.together {
            (together.holds_still, together.second.holds_still) = (still, still);
            if let Some(egg) = together.lights.as_mut().and_then(|lights| lights.egg.as_mut()) {
                egg.holds_still = still;
            }
        }
    }

    /// The tray shows our logo, or the head of the one on your desktop, also while you see an egg.
    fn show_icon(&mut self, cx: &mut Context<Self>) {
        let (it, wants_head) = (&self.clankemon, self.kept.head_in_tray);
        let is_same = |icon: &Icon| match icon {
            Icon::Ours(_) => !wants_head,
            Icon::Head(head) => {
                wants_head && (&head.kind, head.form, &head.look) == (&it.kind, it.form, &it.look)
            }
        };
        if self.icon.as_ref().is_some_and(|(icon, at)| is_same(icon) && at.elapsed() < LOOKS_AT_TRAY) {
            return;
        }
        let side = tray_size();
        let icon = if wants_head {
            Icon::Head(Head { kind: it.kind.clone(), form: it.form, look: it.look.clone(), side })
        } else {
            Icon::Ours(side)
        };
        let before = self.icon.replace((icon.clone(), Instant::now()));
        if before.is_some_and(|(before, _)| before == icon) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let drawn = icon.clone();
            let picture = cx.background_spawn(async move { drawn.draw() }).await;
            _ = this.update(cx, |it, _| {
                // It may be another one in the meantime.
                if it.icon.as_ref().is_some_and(|(now, _)| *now == icon) {
                    it.desktop.set_tray_picture(picture);
                }
            });
        })
        .detach();
    }

    /// How many pixels we draw for each logical one.
    fn sharp(&self, window: &Window) -> f32 {
        window.scale_factor().min(SHARPEST / self.height)
    }

    fn draw(&mut self, window: &Window) {
        self.hold_still();
        self.ticks += 1;
        let (does, height, scale) = (self.does, self.height, self.sharp(window));
        let width = (self.place().width * scale).round() as u32;
        // Asleep, it only breathes slowly. Half the pictures are enough for that, and for an egg that waits.
        let is_even = self.ticks.is_multiple_of(2);
        let (old, color) = match (&mut self.guest, &mut self.egg, self.shown.0) {
            (Guest::Growing { it, .. }, _, Shown::Guest) => (it.draw(self.holds_still), None),
            (Guest::Visitor(who, _), _, Shown::Guest) => (who.draw(does, width), Some(who.color)),
            (_, Some(egg), Shown::Egg) => {
                let color = (!egg.is_hatching()).then(|| egg.sign_color());
                self.old_pictures.extend(egg.draw_below(width));
                (if is_even || egg.is_moving() { egg.draw(width) } else { None }, color)
            }
            _ => {
                let it = &mut self.clankemon;
                let is_needed = is_even || does != Move::Sleeping || it.is_still_changing();
                (if is_needed { it.draw(does, width) } else { None }, Some(it.color))
            }
        };
        self.drawn += u32::from(old.is_some());
        self.old_pictures.extend(old);
        if let Some(arrival) = &mut self.arrival {
            self.old_pictures.extend(arrival.draw());
        }
        let second_does = self.second_does();
        if let Some(together) = self.together.as_mut().filter(|_| self.shown.0 == Shown::Clankemon) {
            let it = &mut together.second;
            let width = (it.place(height).width * scale).round() as u32;
            // While it only stands there, half the pictures are enough.
            let is_quiet = matches!(second_does, Move::Idle | Move::Sleeping) && !it.is_still_changing();
            if is_even || !is_quiet || it.picture.is_none() {
                self.old_pictures.extend(it.draw(second_does, width));
            }
            if let Some(egg) = together.lights.as_mut().and_then(|lights| lights.egg.as_mut()) {
                let width = (egg.place(height).width * scale).round() as u32;
                self.old_pictures.extend(egg.draw(width));
            }
        }
        let sign = Sign::of(does).filter(|_| color.is_some());
        if is_even || does != Move::Sleeping || !self.sign.is_shown() {
            let old =
                self.sign.draw(sign, color.unwrap_or(Color([0; 3])), (height * SIGN * scale).round() as u32);
            self.old_pictures.extend(old);
        }
    }

    /// Where the sign is, above the ground.
    fn sign_above(&self) -> f32 {
        match (&self.guest, &self.egg, self.shown.0) {
            (Guest::Visitor(who, _), _, Shown::Guest) => who.sign_above(self.does, self.height),
            (_, Some(egg), Shown::Egg) => egg.sign_above(self.does, self.height),
            _ => self.clankemon.sign_above(self.does, self.height),
        }
    }

    /// While it's quiet, nobody gets to know it later either: *Home* shows what's new.
    fn say(&mut self, text: &str) {
        if !self.is_quiet {
            self.answer(text);
        }
    }

    /// You clicked on something, so it always tells you.
    fn answer(&mut self, text: &str) {
        self.bubbles.say(text);
    }

    /// The one on your desktop, or the one of two that you clicked. Unless it's another one because of an option.
    fn myself<'a>(&self, cx: &'a Context<Self>) -> Option<&'a Creature> {
        let world = &self.game.read(cx).world;
        let here = world.companions();
        let asked = self.asked.filter(|id| here.contains(id));
        world.creature(asked.or(here.first().copied()).filter(|_| self.options.show.is_none())?)
    }

    /// Whom you clicked, if two are there.
    fn ask_who(&mut self, at: Point<Pixels>) {
        let layout = self.layout();
        let middle = |b: Bounds<f32>| b.origin.x + b.size.width / 2.0;
        let far = |b: Bounds<f32>| (middle(b) - f32::from(at.x)).abs();
        let is_second = layout.beside.is_some_and(|b| far(b) < far(layout.it));
        self.asked = self.both().filter(|_| is_second).map(|t| t.id);
    }

    /// Brings the window where a session runs to the front. That also means that you've seen it.
    fn go_to(&mut self, id: &str, cx: &mut Context<Self>) {
        let sessions = &self.game.read(cx).sessions;
        let Some(session) = sessions.list().into_iter().find(|s| s.id == id) else { return };
        if !bring_to_front(&session.processes) {
            self.answer("That window can\u{2019}t be found.");
        }
        self.game.update(cx, |game, cx| game.seen(id, cx));
    }

    /// Finds out if it has to be quiet now. Then the bubble that's there goes, and so does whatever still waits.
    fn keep_quiet(&mut self, cx: &mut Context<Self>) {
        quiet::system_says(self.options.do_not_disturb || self.desktop.do_not_disturb(), cx);
        let is_quiet = quiet::is_on(cx);
        if std::mem::replace(&mut self.is_quiet, is_quiet) != is_quiet {
            self.bubbles.clear();
        }
    }

    fn do_what_you_chose(&mut self, cx: &Context<Self>) {
        let new = kept::get(cx);
        if *new == self.kept {
            return;
        }
        let old = std::mem::replace(&mut self.kept, new.clone());
        if layer(&self.kept) != layer(&old) {
            self.desktop.stack(layer(&self.kept));
        }
        if self.kept.hides_from_captures != old.hides_from_captures {
            self.desktop.hide_from_captures(self.kept.hides_from_captures && !self.options.show_in_captures);
        }
        if (self.kept.sounds, self.kept.quiet_until) != (old.sounds, old.quiet_until) {
            self.desktop.set_tray_menu(&menu::small(&self.kept, &Clock::now()));
        }
        if self.kept.height != old.height {
            self.height = height_at_start(&self.kept, cx);
        }
    }

    /// Saves where it stands, when that changed.
    fn remember(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.desktop.is_dragging() {
            return;
        }
        kept::save_changes(false, cx);
        let b = window.bounds();
        // While the window still gets another size, that's not where it stands.
        let Some((size, ground)) = self.fits else { return };
        if (f32::from(b.size.height) - f32::from(size.height)).abs() > 2.0 {
            return;
        }
        let feet = Some((b.center().x.into(), f32::from(b.top()) + ground));
        let screen = window.display(cx).and_then(|d| name_of(&*d));
        kept::change(cx, |kept| (kept.feet, kept.screen) = (feet, screen));
    }

    /// At your mouse, or somewhere else for a picture.
    fn open_menu(&self, pretend: Option<(Point<i32>, String)>, cx: &mut Context<Self>) {
        let it = self.myself(cx);
        let game = self.game.read(cx);
        let here = game.world.companions().iter().filter_map(|id| game.world.creature(*id));
        let name = here.map(|it| names::of(it, &game.catalog)).collect::<Vec<_>>().join(" and ");
        let name = (!name.is_empty() && it.is_some()).then_some(name);
        let sessions = &self.game.read(cx).sessions;
        let entries = menu::all(
            menu_lines(sessions),
            &name.unwrap_or("your Clankemon".into()),
            it.map(|it| (it.form, it.look())),
            self.options.height.or(self.kept.height).unwrap_or(NORMAL) as u32,
            &self.kept,
            &Clock::now(),
        );
        let tones = sessions.list().into_iter().map(|s| (menu::session(&s.id), menu_window::tone(&s.state)));
        let tones = tones.collect();
        let hides_from_captures = self.kept.hides_from_captures && !self.options.show_in_captures;
        let native = self.desktop.menu(&entries);
        self.menus.open(menu_window::Ask { entries, tones, hides_from_captures, pretend }, native, cx);
    }
}

impl Render for Companion {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI keeps every picture on the graphics card until we say that it's no longer needed.
        for old in self.old_pictures.drain(..) {
            window.drop_image(old).ok();
        }
        let bubble = self.bubbles.text().map(|text| {
            div()
                .max_w_full()
                .px_3()
                .py_1()
                .rounded_lg()
                .bg(rgb(0x1b1d28))
                .border_1()
                .border_color(rgb(0x4a4e66))
                .text_sm()
                .text_color(rgb(0xf2f3fa))
                .font_family(crate::fonts::TEXT)
                .child(text.clone())
        });
        let with_button = |text: SharedString, about: SharedString, button: gpui::AnyElement| {
            let is_at = self.ask_is_at.clone();
            div()
                .relative()
                .max_w_full()
                .flex()
                .items_center()
                .gap_3()
                .pl_3()
                .pr_2()
                .py(px(6.))
                .rounded_lg()
                .bg(rgb(0x1b1d28))
                .border_1()
                .border_color(rgb(0x4a4e66))
                .text_sm()
                .text_color(rgb(0xf2f3fa))
                .font_family(crate::fonts::TEXT)
                .child(canvas(move |b, _, _| is_at.set(b), |_, (), _, _| {}).absolute().inset_0())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(div().truncate().child(text))
                        .child(div().truncate().text_xs().text_color(rgb(0xa6aac2)).child(about)),
                )
                .child(div().flex_none().child(button))
                // Otherwise, you'd grab the clankemon.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        };
        let ask = self.ask.clone().map(|ask| {
            let open = Button::new("open-session").primary().small().label("Open");
            let open = open.on_click(cx.listener(move |it, _, _, cx| it.go_to(&ask.session, cx)));
            with_button(ask.text, ask.project, open.into_any_element())
        });
        let ready = self.offers().cloned().map(|ready| {
            let at = (!self.holds_still).then(|| lively::seconds(self.started));
            let moment = ready.moment.clone();
            let play = cx.listener(move |it, _, _, _| it.play_now(&moment));
            let play = lively::button(&ready, true, at, cx, play);
            with_button(ready.title.into(), ready.who, play.into_any_element())
        });
        let place = self.place();
        let layout = self.layout();
        let now = Instant::now();
        let put = |picture: Arc<RenderImage>, b: Bounds<f32>| {
            img(picture)
                .absolute()
                .left(px(b.origin.x))
                .top(px(b.origin.y))
                .w(px(b.size.width))
                .h(px(b.size.height))
                .object_fit(ObjectFit::Fill)
        };
        let middle = layout.it.origin.x + layout.it.size.width / 2.0;
        // How bright the light is, and how solid whoever is there is.
        let since = self.shown.1.elapsed().as_secs_f32();
        let (light, solid) = match (&self.guest, &self.egg) {
            (Guest::Visitor(_, since), _) => {
                let seconds = since.elapsed().as_secs_f32();
                let (light, comes) =
                    if self.holds_still { (0.0, 0.8) } else { (1.0 - seconds / self.glow_stays, 0.4) };
                (light, (seconds / comes).min((VISIT - seconds) / GOES))
            }
            // It starts exactly where the one before it stood.
            (Guest::Growing { .. }, _) => (0.0, 1.0),
            (_, Some(egg)) if self.shown.0 == Shown::Egg => (egg.light(), (since / APPEARS).min(egg.solid())),
            _ => (0.0, since / APPEARS),
        };
        let glow = self.glow.clone().filter(|_| light > 0.0).map(|glow| {
            let wide = 1.4 * self.height;
            let origin = point(middle - wide / 2.0, layout.ground - place.head * 0.4 - wide / 2.0);
            put(glow, Bounds { origin, size: size(wide, wide) }).opacity(light.min(1.0))
        });
        let picture = match (&self.guest, &self.egg, self.shown.0) {
            (Guest::Growing { it, .. }, _, Shown::Guest) => &it.picture,
            (Guest::Visitor(who, _), _, Shown::Guest) => &who.picture,
            (_, Some(egg), Shown::Egg) => &egg.picture,
            _ => &self.clankemon.picture,
        };
        let mut at = layout.it;
        at.origin.y -= self.lift();
        let both = self.both().zip(layout.beside);
        let pose = |b: Bounds<f32>, who: Who| {
            let Some((together, _)) = both else { return b };
            let (leans, wide, high) = together.pose(who, self.height, now);
            let (width, height) = (b.size.width * wide, b.size.height * high);
            let left = b.origin.x + leans + (b.size.width - width) / 2.0;
            let top = layout.ground - (layout.ground - b.origin.y) * high;
            Bounds { origin: point(left, top), size: size(width, height) }
        };
        let at = self.spring.apply(pose(at, Who::First), layout.ground);
        let solid = solid.clamp(0.0, 1.0) * both.map_or(1.0, |(t, _)| t.solid());
        // Until it's there, you only see how it comes.
        let hides = |who: Who| self.shown.0 == Shown::Clankemon && self.is_coming(who);
        let arrives = self.arrival.as_ref().and_then(|a| {
            let (place, middle) = (a.place(), middle + self.away(a.coming.who));
            let origin = point(middle - place.width / 2.0, layout.ground - place.above);
            Some(put(a.picture.clone()?, Bounds { origin, size: size(place.width, place.height) }))
        });
        let it = picture.clone().filter(|_| !hides(Who::First)).map(|p| put(p, at).opacity(solid));
        let below = self.egg.as_ref().filter(|_| self.shown.0 == Shown::Egg).and_then(EggOnDesk::below);
        let below = below.map(|(light, bright)| {
            put(light, self.spring.apply(layout.it, layout.ground)).opacity(solid * bright)
        });
        let second = both.filter(|_| !hides(Who::Second)).and_then(|(t, b)| {
            let at = self.spring.apply(pose(b, Who::Second), layout.ground);
            Some(put(t.second.picture.clone()?, at).opacity(solid * t.arrival()))
        });
        let lights = both.and_then(|(t, _)| Some((t, t.lights.as_ref()?)));
        let laid = lights.and_then(|(t, lights)| {
            let (egg, picture) = lights.egg.as_ref().and_then(|egg| Some((egg, egg.picture.clone()?)))?;
            let place = egg.place(self.height);
            let left = middle + t.between(&self.clankemon, self.height) - place.width / 2.0;
            // A bit in front of them.
            let top = layout.ground + self.height * 0.02 - place.above;
            let b = Bounds { origin: point(left, top), size: size(place.width, place.height) };
            Some(put(picture, self.spring.apply(b, layout.ground)).opacity(lights.egg_solid()))
        });
        let dark = lights.and_then(|(_, lights)| {
            Some(put(self.dark.clone()?, layout.dark?).opacity(lights.darkness(self.holds_still)))
        });
        let head = both.map_or(place.head, |(t, _)| t.second.place(self.height).head.max(place.head));
        let mut bubble_ends = layout.ground - head - 10.0;
        let sign = self.sign.picture.clone().filter(|_| !hides(Who::First)).map(|picture| {
            let wide = self.height * SIGN;
            let top = (layout.ground - self.sign_above() - wide).max(0.0);
            bubble_ends = bubble_ends.min(top - 2.0);
            put(picture, Bounds { origin: point(middle - wide / 2.0, top), size: size(wide, wide) })
        });
        let behind = match self.kept.behind {
            Behind::Nothing => None,
            Behind::Light => Some((0xf6f5f1, 0xd9d6cc)),
            Behind::Dark => Some((0x1b1d28, 0x3a3e52)),
        };
        let behind = behind.map(|(color, edge)| {
            let b = layout.behind;
            div()
                .absolute()
                .left(px(b.origin.x))
                .top(px(b.origin.y))
                .w(px(b.size.width))
                .h(px(b.size.height))
                .rounded_xl()
                .bg(rgb(color))
                .border_1()
                .border_color(rgb(edge))
        });
        // Until the window has the size that it needs, everybody still stands at the right place in it.
        let real = window.viewport_size();
        let inside = div()
            .absolute()
            .left((real.width - layout.window.width) / 2.0)
            .top(real.height - layout.window.height)
            .w(layout.window.width)
            .h(layout.window.height);
        div()
            .size_full()
            .relative()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|it, event: &MouseDownEvent, _, cx| match event.click_count {
                    2 => home::open(it.game.clone(), Page::Home, cx),
                    _ => {
                        it.stage.note();
                        it.spring.is_held = true;
                        it.desktop.start_drag();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|it, event: &MouseDownEvent, _, cx| {
                    it.ask_who(event.position);
                    it.open_menu(None, cx);
                }),
            )
            .child(
                inside
                    .children(behind)
                    .children(glow)
                    .children(second)
                    .children(below)
                    .children(it)
                    .children(arrives)
                    .children(laid)
                    .children(sign)
                    .children(dark)
                    .child(
                        div()
                            .absolute()
                            .left(px(middle + layout.aside - layout.bubble / 2.0))
                            .w(px(layout.bubble))
                            .flex()
                            .flex_col()
                            .map(|d| match layout.under {
                                Some(top) => d.top(px(top)).h(px(BUBBLE)),
                                None => d.top_0().h(px(bubble_ends.max(34.0))).justify_end(),
                            })
                            .items_center()
                            .map(|d| match ask.or(ready) {
                                Some(with_button) => d.child(with_button),
                                None => d.children(bubble),
                            }),
                    ),
            )
    }
}

/// A huge one would hide everything, so it's always behind it.
fn layer(kept: &Kept) -> Layer {
    match kept.on_top {
        _ if kept.is_huge() => Layer::Behind,
        true => Layer::Top,
        false => Layer::Normal,
    }
}

/// The next big moment. What you clicked on comes first, and never waits.
fn next<'a>(wanted: &'a VecDeque<News>, dreams: &'a VecDeque<News>, waits: bool) -> Option<&'a News> {
    wanted.front().or_else(|| dreams.front().filter(|_| !waits))
}

/// The most important agent that needs you or is stuck, if you don't know that yet.
fn asks(sessions: &[&Session], stage: &Stage) -> Option<Ask> {
    let new: Vec<_> = sessions.iter().filter(|s| stage.is_new(&s.id)).collect();
    let first = new.first()?;
    let name = plugins::find(&first.harness).map_or("Your agent", |h| h.name);
    let text = match &first.state {
        State::Stuck { reason, .. } => match reason {
            StuckReason::UsageLimit => format!("{name} reached its usage limit"),
            StuckReason::Billing => format!("{name} has a billing problem"),
            StuckReason::SignIn => format!("{name} needs you to sign in"),
            StuckReason::ServiceDown => format!("{name} can't reach its service"),
            StuckReason::Crashed => format!("{name} crashed"),
            StuckReason::Other => format!("{name} stopped with an error"),
        },
        State::Ready { .. } => format!("{name} has a question"),
        _ => format!("{name} needs you"),
    };
    let more = match new.len() - 1 {
        0 => String::new(),
        1 => ", and 1 more agent".into(),
        n => format!(", and {n} more agents"),
    };
    let project = format!("{}{more}", project::name(&first.project));
    Some(Ask { session: first.id.clone(), text: text.into(), project: project.into() })
}

/// One line for each session: its id, and what the menu shows.
fn menu_lines(sessions: &Sessions) -> Vec<(String, String)> {
    let list = sessions.list();
    let line = |s: &&Session| {
        let state = menu_window::tone(&s.state).words;
        let mut text = format!("{} {state}", project::name(&s.project));
        if list.iter().filter(|other| other.project == s.project).count() > 1
            && let Some(message) = &s.first_message
        {
            let words = message.split_whitespace().collect::<Vec<_>>().join(" ");
            text += &format!(": \u{201c}{}\u{201d}", words.chars().take(40).collect::<String>());
        }
        (s.id.clone(), text)
    };
    list.iter().map(line).collect()
}

fn now() -> u64 {
    Clock::now().now
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_swings_back_after_you_let_it_go() {
        let mut spring = Spring { is_held: true, ..Default::default() };
        for _ in 0..20 {
            spring.tick(true, 0.0, 0.05);
        }
        assert!((0.09..0.13).contains(&spring.at), "it hangs there: {}", spring.at);
        spring.tick(false, 0.0, 0.05);
        spring.tick(false, 0.0, 0.05);
        assert!(spring.at < -0.08, "it lands: {}", spring.at);
        // It doesn't swing for long: half a second later, it stands still.
        for _ in 0..10 {
            spring.tick(false, 0.0, 0.05);
        }
        assert!(spring.at.abs() < 0.01, "and stands still: {}", spring.at);
        let b = Bounds { origin: point(10.0, 100.0), size: size(100.0, 200.0) };
        let flat = Spring { at: -0.2, ..Default::default() }.apply(b, 300.0);
        assert_eq!((flat.origin.y, flat.bottom(), flat.size.width), (140.0, 300.0, 125.0));
    }

    #[test]
    fn a_dream_waits_while_its_quiet_and_a_click_never_does() {
        let none = VecDeque::new();
        let dreams = VecDeque::from([News::DreamCameTrue { creature: Id(1) }]);
        let wanted = VecDeque::from([News::ReadyToHatch { egg: Id(2) }]);
        assert_eq!(next(&none, &dreams, false), dreams.front());
        assert_eq!(next(&none, &dreams, true), None, "an agent needs you, or it's quiet");
        for waits in [false, true] {
            assert_eq!(next(&wanted, &dreams, waits), wanted.front(), "you've clicked on it");
            assert_eq!(next(&none, &none, waits), None);
        }
    }

    #[test]
    fn a_huge_one_fills_its_screen_and_is_behind_everything() {
        assert_eq!(fills(size(1920.0, 1080.0)), 1080.0 * FULL);
        assert_eq!(fills(size(1080.0, 1920.0)), 1080.0 * FULLY_WIDE, "a screen that stands upright");
        let area = Bounds { origin: point(1920, 0), size: size(2560, 1440) };
        let free = Bounds { origin: area.origin, size: size(2560, 1400) };
        let on = Monitor { name: "b".into(), area, free, scale: 1.0, is_main: false };
        let at = |x, y| inside(&on, point(x, y), 600.0, 1000.0);
        assert_eq!(at(3000, 1390), point(3000, 1390), "all of it is there");
        assert_eq!(at(4470, 1390), point(4480 - 600, 1390));
        assert_eq!(at(1930, 200), point(1920 + 600, 1000));
        assert_eq!(inside(&on, point(2000, 1390), 1400.0, 1000.0).x, 3200, "too wide, so it's in the middle");
        let kept = |height, on_top| Kept { height: Some(height), on_top, ..Kept::default() };
        assert_eq!(layer(&kept(menu::HUGE as f32, true)), Layer::Behind);
        assert_eq!([true, false].map(|on_top| layer(&kept(90.0, on_top))), [Layer::Top, Layer::Normal]);
    }

    #[test]
    fn a_bubble_stays_on_the_screen() {
        let it = Place { width: 160.0, height: 220.0, above: 200.0, head: 190.0, room: 160.0 };
        let near = |left, right, is_at_top| {
            let edges = Edges { left, right, is_at_top };
            layout(it, 210.0, &Around { is_wide: true, edges, ..Around::default() })
        };
        let free = near(500.0, 500.0, false);
        assert_eq!((free.aside, free.under), (0.0, None));
        let corner = near(100.0, 1800.0, true);
        assert_eq!(corner.aside, corner.bubble / 2.0 - 100.0, "it starts where the screen does");
        assert!(f32::from(corner.window.width) / 2.0 >= corner.aside + corner.bubble / 2.0, "it fits in");
        assert!(corner.under.unwrap() > corner.ground, "above, there's no room");
        assert!(corner.ground < free.ground);
        assert!(near(1800.0, 100.0, false).aside < 0.0);
        // Between two, or moved so that it's still on the screen.
        for (over, side) in [(-80.0, -1.0), (80.0, 1.0)] {
            let at = |left, right| {
                let edges = Edges { left, right, is_at_top: false };
                layout(it, 210.0, &Around { is_wide: true, over, edges, ..Around::default() })
            };
            assert_eq!(at(900.0, 900.0).aside, over);
            let near = if side < 0.0 { at(120.0, 1800.0) } else { at(1800.0, 120.0) };
            assert_eq!(near.aside, side * (120.0 - near.bubble / 2.0));
            assert!(f32::from(near.window.width) / 2.0 >= near.aside.abs() + near.bubble / 2.0, "it fits in");
        }
    }

    #[test]
    fn whoever_comes_has_room_and_the_other_one_stays_where_it_is() {
        let it = Place { width: 160.0, height: 220.0, above: 200.0, head: 190.0, room: 160.0 };
        let orb = Place { width: 600.0, height: 420.0, above: 360.0, head: 190.0, room: 600.0 };
        let with = |away| layout(it, 210.0, &Around { comes: Some((away, orb)), ..Around::default() });
        let (calm, alone, beside) = (layout(it, 210.0, &Around::default()), with(0.0), with(150.0));
        assert_eq!((f32::from(alone.window.width), f32::from(beside.window.width)), (600.0, 900.0));
        assert_eq!((alone.ground, f32::from(alone.window.height)), (360.0, 420.0));
        for wide in [&alone, &beside] {
            assert_eq!(wide.it.center().x, f32::from(wide.window.width) / 2.0, "in the middle");
            assert_eq!(wide.ground - wide.it.origin.y, calm.ground - calm.it.origin.y, "on the ground");
        }
    }

    #[test]
    fn it_starts_on_the_screen_where_you_put_it() {
        let screen = |id: u64, left: f32, wide: f32| Screen {
            id: DisplayId::new(id),
            name: Some(format!("screen {id}")),
            area: Bounds { origin: point(px(left), px(0.)), size: size(px(wide), px(1000.)) },
            ground: px(936.),
        };
        let window = (size(px(300.), px(400.)), 20.0);
        let kept = |x, y, id: Option<u64>| Kept {
            feet: Some((x, y)),
            screen: id.map(|id| format!("screen {id}")),
            ..Kept::default()
        };
        // The second one has another zoom level, so a part of it has the same numbers as the main one.
        let both = [screen(1, 0., 1900.), screen(2, 1300., 1300.)];
        let start = |kept: &Kept, screens: &[Screen]| {
            let spot = Spot::new(kept, window, screens.first(), screens, false);
            (spot.screen, (f32::from(spot.feet.x), f32::from(spot.feet.y)))
        };
        let on = |id| Some(DisplayId::new(id));
        assert_eq!(
            start(&kept(2000., 900., None), &both),
            (on(2), (2000., 900.)),
            "from before screens had names"
        );
        assert_eq!(start(&kept(1500., 900., Some(2)), &both), (on(2), (1500., 900.)));
        assert_eq!(start(&kept(1500., 900., Some(1)), &both), (on(1), (1500., 900.)));
        assert_eq!(start(&kept(1500., 900., Some(7)), &both), (on(1), (1500., 900.)), "it can still be seen");
        // The second one is gone.
        let corner = (on(1), (1670., 936.));
        assert_eq!(start(&kept(2000., 900., Some(2)), &both[..1]), corner);
        assert_eq!(start(&Kept::default(), &both), corner);
        // Its window has to have its middle on the screen.
        let high = Spot::new(&kept(2000., 50., Some(2)), window, both.first(), &both, false);
        assert_eq!(high.window(window).center(), point(px(2000.), px(1.)));
    }

    #[test]
    fn on_a_mac_a_place_belongs_to_its_screen() {
        let screen = |id: u64, wide: f32| Screen {
            id: DisplayId::new(id),
            name: Some(format!("screen {id}")),
            area: Bounds { origin: point(px(0.), px(0.)), size: size(px(wide), px(1000.)) },
            ground: px(910.),
        };
        let (both, window) = ([screen(1, 1900.), screen(2, 1300.)], (size(px(300.), px(400.)), 20.0));
        let start = |name: &str, screens: &[Screen]| {
            let kept = Kept { feet: Some((500., 900.)), screen: Some(name.into()), ..Kept::default() };
            let spot = Spot::new(&kept, window, screens.first(), screens, true);
            (spot.screen, (f32::from(spot.feet.x), f32::from(spot.feet.y)))
        };
        assert_eq!(start("screen 2", &both), (Some(DisplayId::new(2)), (500., 900.)));
        // The same numbers are also on the main one, but that's another place.
        assert_eq!(start("screen 2", &both[..1]), (Some(DisplayId::new(1)), (1670., 910.)), "above the Dock");
    }

    #[test]
    fn everybody_stands_on_the_same_ground() {
        let it = Place { width: 200.0, height: 220.0, above: 200.0, head: 150.0, room: 200.0 };
        let egg = Place { width: 80.0, height: 104.0, above: 96.0, head: 90.0, room: 300.0 };
        for (place, width) in [(it, NARROWEST), (egg, 300.0)] {
            let calm = layout(place, 210.0, &Around::default());
            assert_eq!(f32::from(calm.window.width), place.width, "nothing around it");
            assert!(calm.ground < 1.4 * place.head, "and nothing above it");
            assert_eq!(calm.it.origin.y + place.above, calm.ground);
            let around = Around { is_wide: true, has_background: true, ..Around::default() };
            let layout = layout(place, 210.0, &around);
            assert_eq!(f32::from(layout.window.width), width, "with room for the bubble and its light");
            assert_eq!(layout.it.origin.x + place.width / 2.0, width / 2.0, "its feet are in the middle");
            assert_eq!(layout.it.origin.y + place.above, layout.ground);
            assert!(layout.behind.origin.y < layout.ground - place.head, "there's room for a sign");
            assert_eq!(layout.behind.bottom(), f32::from(layout.window.height));
        }
    }

    #[test]
    fn the_first_one_stays_in_the_middle_when_somebody_comes() {
        let it = Place { width: 200.0, height: 220.0, above: 200.0, head: 150.0, room: 200.0 };
        let big = Place { width: 300.0, height: 320.0, above: 290.0, head: 250.0, room: 300.0 };
        for away in [-160.0, 160.0] {
            let beside = Beside { place: big, away, at_most: 220.0, dark: None };
            let group = Group { it, beside: Some(beside) };
            let around = Around { is_wide: true, has_background: true, ..Around::default() };
            let both = layout(group, 210.0, &around);
            let width = f32::from(both.window.width);
            let second = both.beside.unwrap();
            assert_eq!(both.it.origin.x + 100.0, width / 2.0);
            assert_eq!(second.origin.x + 150.0, width / 2.0 + away);
            assert_eq!((both.it.bottom(), second.bottom()), (both.ground + 20.0, both.ground + 30.0));
            assert!(second.origin.x >= 0.0 && second.right() <= width && second.origin.y >= BUBBLE);
            assert!(both.behind.origin.x <= second.origin.x && both.behind.right() >= second.right());
            // The dark is around both, and there's room for its soft edge.
            let ends = (away.min(0.0) - 90.0, away.max(0.0) + 90.0);
            let group = Group { it, beside: Some(Beside { dark: Some(ends), ..beside }) };
            let out = layout(group, 210.0, &around);
            let dark = out.dark.unwrap();
            assert!(dark.origin.x <= out.it.origin.x.min(width / 2.0 + ends.0));
            assert!(dark.origin.x >= 0.0 && dark.right() <= f32::from(out.window.width));
            assert!(dark.origin.y >= 0.0 && dark.bottom() <= f32::from(out.window.height));
        }
    }
}
