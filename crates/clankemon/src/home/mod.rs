//! The big window: who's on your desktop, your collection, breeding, and the settings. How it looks and why is in
//! `docs/program/window.md`.

mod agents;
mod ai;
mod breeding;
mod cant_start;
mod chooser;
mod collection;
mod counting;
mod creature;
mod demo;
mod diary;
mod feedback;
mod overview;
pub mod parts;
mod settings;
mod start;
mod title_bar;
mod updating;

use std::{collections::HashMap, sync::Arc};

use clankemon_core::{Catalog, Creature, Egg, Id, News, Now, Shell, World};
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, Context, Div, Entity, FocusHandle, FontWeight,
    Global, InteractiveElement as _, IntoElement, MouseButton, NavigationDirection, ObjectFit,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    Subscription, WeakEntity, Window, WindowBounds, WindowOptions, div, img, point,
    prelude::FluentBuilder as _, px, size,
};
use gpui_kit::component::{ActiveTheme as _, alert::Alert, h_flex, scroll::ScrollableElement as _, v_flex};

pub use agents::{hook_program, leave, update_beside_prompt};
pub use cant_start::cant_start;
pub use collection::Tab;
pub use settings::Tab as SettingsTab;
pub use start::Step;

use crate::{
    actor,
    counts::Kind,
    game::Game,
    kept,
    live::{self, FILLS, Live},
    lively::Lively,
    look, names,
    options::Scene,
    pictures::{Pictures, Subject},
};
use parts::Sign;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Home,
    Collection(Tab),
    Creature(Id),
    /// Its page, and right away the field for its nickname.
    Nickname(Id),
    Breeding,
    Settings(SettingsTab),
    /// For a bug or a wish.
    Feedback(Kind),
    /// After you've chosen your first one.
    Welcome(Step),
    /// Buttons for trying things out. Only in the demo.
    Demo,
    /// *Home*, and right away the chooser on top of it.
    Chooser,
}

/// How wide the pages are, when there's room.
const WIDEST: f32 = 856.;
const SIDEBAR: f32 = 180.;
const AROUND: f32 = 32.;
const NORMAL: (f32, f32) = (1100., 720.);
const SMALLEST: (f32, f32) = (760., 520.);

pub struct Home {
    game: Entity<Game>,
    /// A click on the page gives it this. Without it, no key gets anywhere, also not the one for copying.
    focus: FocusHandle,
    page: Page,
    /// Where you came from.
    before: Vec<Page>,
    pictures: Pictures,
    /// How the eggs look, by their number of turns, and if they're special.
    eggs: HashMap<(Id, u32, bool), Arc<str>>,
    agents: agents::Agents,
    ai: ai::Ai,
    settings: settings::Settings,
    collection: collection::Collection,
    chooser: chooser::Chooser,
    creature: creature::Naming,
    feedback: feedback::Feedback,
    breeding: breeding::Breeding,
    demo: demo::Demo,
    /// Those that move, by what they show and how large. Whoever isn't shown anymore goes away.
    live: HashMap<(Subject, u32), (Entity<Live>, bool)>,
    /// The buttons for what's ready.
    lively: Vec<Entity<Lively>>,
    /// On the first page, the starter that your mouse is on.
    hovered: Option<String>,
    /// What didn't work just now.
    problem: Option<String>,
    scale: f32,
    /// You want to see what would be sent to us.
    shows_messages: bool,
    /// The switch in the step for statistics, before you go on.
    shares: bool,
    /// The other two switches in the same step.
    starts: bool,
    only_with_agents: bool,
    /// The answers in the step for the AI model that are open.
    shows_limit: bool,
    /// The entry in the diary whose sessions you see, and if you see all entries.
    open_entry: Option<usize>,
    shows_all_entries: bool,
    /// How much room a page has from left to right.
    wide: f32,
    _subscriptions: Vec<Subscription>,
}

/// The window, while it's open.
struct Opened(AnyWindowHandle, WeakEntity<Home>);

impl Global for Opened {}

/// Whether the window is there. It isn't in the moment when it closes.
#[cfg(target_os = "macos")]
pub fn is_open(cx: &App) -> bool {
    let window = cx.try_global::<Opened>().map(|opened| opened.0.window_id());
    window.is_some_and(|id| cx.windows().iter().any(|window| window.window_id() == id))
}

#[cfg(target_os = "macos")]
pub fn close(cx: &mut App) {
    if let Some(window) = cx.try_global::<Opened>().map(|opened| opened.0) {
        // An error only means that it's already closed.
        _ = window.update(cx, |_, window, _| window.remove_window());
    }
}

/// Our windows are always dark, so the bar at the top is too, whatever the system is set to.
fn keep_title_bar_dark(window: &Window) {
    clankemon_desktop::darken_title_bar(window);
    // When you change that setting, GPUI gives the bar the new color right after it tells us. So we come later.
    let follow = window.observe_window_appearance(|window, cx| {
        let later =
            window.spawn(cx, async |cx| cx.update(|window, _| clankemon_desktop::darken_title_bar(window)));
        later.detach();
    });
    follow.detach();
}

/// Opens the window at this page. If it's already open, it comes to the front. During the setup, it's always the step
/// where you were.
pub fn open(game: Entity<Game>, page: Page, cx: &mut App) {
    let page = kept::get(cx).setup.map_or(page, Page::Welcome);
    #[cfg(target_os = "macos")]
    crate::dock::appear(cx);
    if let Some(Opened(window, home)) = cx.try_global::<Opened>() {
        let (window, home) = (*window, home.clone());
        let is_there = window.update(cx, |_, window, cx| {
            window.activate_window();
            home.update(cx, |home, cx| {
                // Somebody who just wants to see the window doesn't want to lose what they were doing in it.
                if page != Page::Home || home.has_news(cx) {
                    home.visit(page, window, cx);
                }
            })
        });
        if matches!(is_there, Ok(Ok(()))) {
            return;
        }
    }
    let wanted = cx.global::<crate::Chosen>().0.window;
    let (wide, high) = wanted.unwrap_or(NORMAL);
    let before = kept::get(cx).window.filter(|_| wanted.is_none()).map(|[x, y, w, h]| Bounds {
        origin: point(px(x), px(y)),
        size: size(px(w.max(SMALLEST.0)), px(h.max(SMALLEST.1))),
    });
    // Its top has to be somewhere where you can grab it.
    let is_visible = |b: &Bounds<_>| {
        let top = point(b.origin.x + b.size.width / 2., b.origin.y + px(10.));
        cx.displays().iter().any(|d| d.bounds().contains(&top))
    };
    let before = before.filter(is_visible);
    // Without its screen, it would open on the main one, whatever its place is.
    let screen =
        before.and_then(|b| cx.displays().iter().find(|d| d.bounds().contains(&b.center())).map(|d| d.id()));
    let bounds = before.map(WindowBounds::Windowed);
    let options = WindowOptions {
        display_id: screen,
        window_bounds: Some(
            bounds.unwrap_or_else(|| WindowBounds::centered(None, size(px(wide), px(high)), cx)),
        ),
        window_min_size: Some(size(px(SMALLEST.0), px(SMALLEST.1))),
        titlebar: Some(title_bar::options()),
        app_owns_titlebar_drag: title_bar::IS_OURS,
        // By this, a Linux desktop finds our entry in its menu of programs, and with it the icon. Others ignore it.
        app_id: Some("clankemon".into()),
        ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        keep_title_bar_dark(window);
        crate::log::about_graphics(window);
        cx.new(|cx| Home::new(game, page, window, cx))
    });
    cx.spawn(async move |cx| match opened.await {
        Ok((window, home)) => cx.update(|cx| cx.set_global(Opened(window, home.downgrade()))),
        Err(error) => {
            crate::log::failed("window", "can't open the window", &error);
            let text =
                "The window can\u{2019}t be opened. The file log.txt in the folder .clankemon says why.";
            cx.background_executor().spawn(async { clankemon_desktop::tell("Clankemon", text) }).await;
            // On the first start, there's nobody on your desktop, so nobody could quit it.
            cx.update(|cx| {
                if cx.windows().is_empty() {
                    crate::log::will_stop("no window can be opened");
                    cx.quit();
                }
            });
        }
    })
    .detach();
}

impl Home {
    fn new(game: Entity<Game>, page: Page, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut subscriptions = vec![
            cx.observe(&game, |_, _, cx| cx.notify()),
            kept::on_change(cx, |_, cx| cx.notify()),
            crate::companion::on_whereabouts(cx, |_, cx| cx.notify()),
            cx.observe_window_bounds(window, |_, window, cx| {
                if let WindowBounds::Windowed(b) = window.window_bounds() {
                    let b = [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from);
                    kept::change(cx, |kept| kept.window = Some(b));
                }
            }),
        ];
        let mut home = Self {
            focus: cx.focus_handle().tab_stop(false),
            agents: agents::Agents::new(cx),
            ai: ai::Ai::new(&game, window, cx, &mut subscriptions),
            settings: settings::Settings::new(cx, &mut subscriptions),
            collection: collection::Collection::new(window, cx, &mut subscriptions),
            chooser: chooser::Chooser::new(window, cx, &mut subscriptions),
            creature: creature::Naming::new(window, cx, &mut subscriptions),
            feedback: feedback::Feedback::new(window, cx, &mut subscriptions),
            breeding: breeding::Breeding::default(),
            demo: demo::Demo::new(window, cx, &mut subscriptions),
            game,
            page: Page::Home,
            before: Vec::new(),
            pictures: Pictures::default(),
            eggs: HashMap::new(),
            live: HashMap::new(),
            lively: Vec::new(),
            hovered: None,
            problem: None,
            scale: window.scale_factor(),
            shows_messages: false,
            shares: false,
            starts: true,
            only_with_agents: true,
            shows_limit: false,
            open_entry: None,
            shows_all_entries: false,
            wide: WIDEST,
            _subscriptions: subscriptions,
        };
        match page {
            // There's no way back out of the setup.
            Page::Welcome(_) => home.go(page, window, cx),
            _ => home.visit(page, window, cx),
        }
        home.look_into_linux(cx);
        home.keep_looking_for_agents(cx);
        home
    }

    /// From the left side, where nobody expects a way back.
    fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.before.clear();
        self.show(page, window, cx);
    }

    /// From one page to another, and *Back* comes back here.
    fn visit(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let is_here = matches!(page, Page::Nickname(id) if self.page == Page::Creature(id));
        if page != self.page && !is_here {
            self.before.push(self.page);
        }
        self.show(page, window, cx);
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(page) = self.before.pop() {
            self.show(page, window, cx);
        }
    }

    fn show(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        (self.page, self.problem, self.shows_messages) = (page, None, false);
        (self.open_entry, self.shows_all_entries) = (None, false);
        self.creature.stop();
        match page {
            Page::Creature(id) | Page::Nickname(id) => {
                self.page = Page::Creature(id);
                self.play(cx, |world, _, _| {
                    world.look_at(id);
                    vec![]
                });
                if page == Page::Nickname(id) {
                    self.write_nickname(id, window, cx);
                }
            }
            Page::Chooser => {
                self.page = Page::Home;
                self.choose_for_desktop(window, cx);
            }
            Page::Settings(_) => self.look_for_agents(cx),
            Page::Feedback(_) => self.open_feedback(cx),
            Page::Welcome(Step::Counting) => {
                self.shares = crate::counts::is_on(cx);
                if Self::has_question(cx) {
                    crate::counts::asks(cx);
                }
            }
            _ => {}
        }
        if let Page::Welcome(step) = page {
            kept::change(cx, |kept| {
                // Without one, the setup is over, and you only came back to a step.
                if kept.setup.is_some() {
                    kept.setup = Some(step).filter(|step| *step != Step::Done);
                }
            });
        }
        cx.notify();
    }

    /// Where *Back* leads.
    fn came_from(&self, cx: &App) -> Option<SharedString> {
        let game = self.game.read(cx);
        Some(match self.before.last()? {
            Page::Home | Page::Chooser | Page::Welcome(_) => "Home".into(),
            Page::Collection(_) => "Collection".into(),
            Page::Breeding => "Breeding".into(),
            Page::Settings(_) => "Settings".into(),
            Page::Feedback(_) => "Feedback".into(),
            Page::Demo => "Demo".into(),
            Page::Creature(id) | Page::Nickname(id) => {
                names::of(game.world.creature(*id)?, &game.catalog).into()
            }
        })
    }

    fn has_news(&self, cx: &App) -> bool {
        self.game.read(cx).world.new_moment(crate::game::now()).is_some()
            || self.trouble(cx).is_some_and(|trouble| trouble.tab().is_none())
    }

    fn play(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut World, &Catalog, Now) -> Vec<News>) {
        self.game.update(cx, |game, cx| game.play(cx, change));
    }

    fn put_on_desktop(&mut self, id: Id, cx: &mut Context<Self>) {
        self.play(cx, |world, catalog, now| world.choose_companions(catalog, &[id], now));
    }

    /// Whether we can show it. Most children aren't drawn yet.
    fn has_picture(it: &Creature) -> bool {
        !it.species.is_hybrid() || crate::game::is_drawn(&it.species)
    }

    /// Somebody in a square, with a quiet light behind.
    fn portrait(&mut self, subject: Subject, wide: f32, cx: &mut Context<Self>) -> Div {
        // A black shape needs more light.
        let is_shape = matches!(subject, Subject::Shape { .. });
        let (light, strong) = match is_shape {
            true => (self.pictures.shape_light.clone(), 0.38),
            false => (self.pictures.light.clone(), 0.2),
        };
        live::lit(light, wide, strong).children(self.figure(subject, wide, cx))
    }

    /// The same without a light. It lies on top of a square with this size.
    fn figure(&mut self, subject: Subject, wide: f32, cx: &mut Context<Self>) -> Option<Div> {
        let room = wide * FILLS;
        let picture =
            self.pictures.get(subject, (room * self.scale).round() as u32, |v| &mut v.pictures, cx)?;
        // Everybody stands on the same ground.
        let (width, height) = {
            let size = picture.size(0);
            let (w, h) = (i32::from(size.width) as f32, i32::from(size.height) as f32);
            let scale = room / w.max(h).max(1.0);
            (w * scale, h * scale)
        };
        let picture = img(picture).w(px(width)).h(px(height)).object_fit(ObjectFit::Fill);
        Some(
            div()
                .absolute()
                .left(px((wide - width) / 2.))
                .top(px(wide * (1. + FILLS) / 2. - height))
                .child(picture),
        )
    }

    /// Like [`Home::portrait`], but it breathes, and waves when your mouse is on it.
    fn alive(&mut self, subject: Subject, wide: f32, cx: &mut Context<Self>) -> AnyElement {
        let Subject::Clankemon { kind, form, look } = &subject else {
            return self.portrait(subject, wide, cx).into_any_element();
        };
        let light = self.pictures.light.clone();
        let (live, is_shown) = self.live.entry((subject.clone(), wide as u32)).or_insert_with(|| {
            let (kind, form, look) = (kind.clone(), *form, look.clone());
            (cx.new(|cx| Live::new(kind, form, look, wide, light, cx)), true)
        });
        *is_shown = true;
        let (live, waves) = (live.clone(), live.clone());
        div()
            .id(SharedString::from(format!("live-{kind}-{form:?}-{wide}")))
            .flex_none()
            .on_hover(move |is_there, _, cx| waves.update(cx, |live, _| live.wave(*is_there)))
            .child(live)
            .into_any_element()
    }

    /// One of yours, large. If there's no picture of it yet, it's a round place.
    fn yours(&mut self, it: &Creature, wide: f32, cx: &mut Context<Self>) -> AnyElement {
        match Self::has_picture(it) {
            true => self.alive(Subject::of(it), wide, cx),
            false => no_picture(wide, cx).into_any_element(),
        }
    }

    /// One of yours in a list, where nobody moves.
    fn yours_still(&mut self, it: &Creature, wide: f32, cx: &mut Context<Self>) -> Div {
        match Self::has_picture(it) {
            true => self.portrait(Subject::of(it), wide, cx),
            false => no_picture(wide, cx),
        }
    }

    fn egg(&mut self, egg: &Egg, high: f32, is_pale: bool, cx: &mut Context<Self>) -> Div {
        let shell = &egg.inside.shell;
        self.shell((egg.id(), egg.turns, egg.is_special()), shell, egg.progress(), high, is_pale, cx)
    }

    /// The shell of an egg, this high. `key` says which one it is, how far, and if it's special.
    fn shell(
        &mut self,
        key: (Id, u32, bool),
        shell: &Shell,
        progress: f32,
        high: f32,
        is_pale: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let room = div().flex_none().w(px(high * 0.76)).h(px(high));
        let svg = match self.eggs.get(&key) {
            Some(svg) => svg.clone(),
            None => match actor::look(shell, key.2, &self.game.read(cx).catalog) {
                Ok(look) => {
                    let svg: Arc<str> = look.draw(progress).into();
                    self.eggs.insert(key, svg.clone());
                    svg
                }
                Err(error) => {
                    crate::log::failed("window", "can't show an egg", &error);
                    return room;
                }
            },
        };
        let subject = Subject::Egg { svg, is_pale };
        let real = (high * self.scale).round() as u32;
        let Some(picture) = self.pictures.get(subject, real, |v| &mut v.pictures, cx) else { return room };
        // Otherwise it takes the shape of the picture, and a tall egg sticks out at the bottom.
        room.child(img(picture).size_full().aspect_ratio(0.76).object_fit(ObjectFit::Contain))
    }

    fn page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.page {
            Page::Home | Page::Chooser => self.overview(cx).into_any_element(),
            Page::Collection(tab) => self.collection(tab, window, cx).into_any_element(),
            Page::Creature(id) | Page::Nickname(id) => self.creature(id, cx).into_any_element(),
            Page::Breeding => self.breeding(cx).into_any_element(),
            Page::Settings(tab) => self.settings(tab, cx).into_any_element(),
            Page::Feedback(kind) => self.feedback(kind, cx).into_any_element(),
            Page::Welcome(step) => self.welcome(step, cx).into_any_element(),
            Page::Demo => self.demo(cx).into_any_element(),
        }
    }

    /// The pages on the left.
    fn sidebar(&mut self, cx: &mut Context<Self>) -> Div {
        // Whoever looks at a clankemon is still in the collection, or wherever they came from.
        let current = match self.page {
            Page::Creature(_) => {
                let place = self.before.iter().rev().find(|p| !matches!(p, Page::Creature(_)));
                place.copied().unwrap_or(Page::Collection(Tab::Kinds))
            }
            page => page,
        };
        // The picture for the website is of what everybody gets.
        let is_demo = self.game.read(cx).is_demo() && !is_scene(Scene::Half, self, cx);
        let trouble = self.trouble(cx);
        // What the settings can't fix is only on *Home*.
        let (is_at_home, tab) =
            (trouble.as_ref().is_some_and(|t| t.tab().is_none()), trouble.and_then(|t| t.tab()));
        let settings = Page::Settings(tab.unwrap_or(SettingsTab::Agents));
        let item = |label: &'static str, sign: Sign, page: Page, has_dot: bool, cx: &Context<Self>| {
            let is_open = std::mem::discriminant(&page) == std::mem::discriminant(&current);
            let theme = cx.theme();
            let (hover, secondary, quiet) = (theme.list_hover, theme.secondary, gpui::rgb(0xc9cce0));
            parts::clickable(h_flex(), label, label, cx)
                .h(px(32.))
                .w_full()
                .px(px(12.))
                .gap(px(8.))
                .rounded(px(6.))
                .text_size(px(13.5))
                .map(|d| match is_open {
                    true => d.bg(secondary).font_weight(FontWeight::BOLD),
                    false => {
                        d.font_weight(FontWeight::SEMIBOLD).text_color(quiet).hover(move |d| d.bg(hover))
                    }
                })
                .child(sign.heavy())
                .child(div().flex_1().child(label))
                .when(has_dot, |d| d.child(parts::dot(look::WARN)))
                .on_click(cx.listener(move |this, _, window, cx| this.go(page, window, cx)))
        };
        let top = v_flex()
            .gap(px(4.))
            .child(item("Home", Sign::Home, Page::Home, is_at_home, cx))
            .child(item("Collection", Sign::Grid, Page::Collection(Tab::Kinds), false, cx))
            .child(item("Breeding", Sign::Pair, Page::Breeding, false, cx));
        let demo = is_demo.then(|| item("Demo", Sign::Play, Page::Demo, false, cx));
        let feedback = crate::counts::takes_reports()
            .then(|| item("Feedback", Sign::Speech, Page::Feedback(Kind::Bug), false, cx));
        let settings = item("Settings", Sign::Sliders, settings, tab.is_some(), cx);
        let theme = cx.theme();
        v_flex()
            .w(px(SIDEBAR))
            .h_full()
            .flex_none()
            .justify_between()
            .px(px(12.))
            .py(px(14.))
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.border)
            .child(top)
            .child(v_flex().gap(px(4.)).children(demo).children(feedback).child(settings))
    }
}

impl Render for Home {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = parts::selectable(|| self.content(window, cx));
        v_flex()
            .track_focus(&self.focus)
            .size_full()
            .bg(cx.theme().background)
            .children(title_bar::title_bar(cx))
            .child(div().flex_1().min_h_0().w_full().child(content))
    }
}

impl Home {
    /// Everything below the bar at the top.
    fn content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.scale = window.scale_factor();
        // Whoever wasn't shown the last time isn't needed anymore.
        self.live.retain(|_, (_, is_shown)| std::mem::take(is_shown));
        let room = f32::from(window.viewport_size().width) - SIDEBAR - 2. * AROUND;
        // The collection uses all the room there is.
        self.wide = if matches!(self.page, Page::Collection(_)) { room } else { room.min(WIDEST) };
        let (background, foreground) = (cx.theme().background, cx.theme().foreground);
        let base = h_flex()
            .size_full()
            .items_stretch()
            .bg(background)
            .text_color(foreground)
            .text_size(px(13.))
            .line_height(px(19.))
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _, window, cx| this.back(window, cx)),
            );
        if self.game.read(cx).world.companions().is_empty() {
            return base.child(self.start(window, cx));
        }
        let page = self.page(window, cx);
        if matches!(self.page, Page::Welcome(_)) {
            return base.child(page);
        }
        let problem = self.problem.clone().map(|text| Alert::error("problem", text));
        let problem = problem.map(|problem| div().pb(px(16.)).child(problem));
        let sidebar = self.sidebar(cx);
        // Its lists scroll, and its top stays.
        if matches!(self.page, Page::Collection(_)) {
            let page = v_flex().flex_1().min_w_0().h_full().pt(px(28.)).children(problem).child(page);
            return base.child(sidebar).child(page);
        }
        base.child(sidebar).child(
            // Each page starts at its top, so each one has its own place to scroll.
            div()
                .id(SharedString::from(format!("{:?}", self.page)))
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scrollbar()
                .child(
                    v_flex()
                        .w(px(self.wide + 2. * AROUND))
                        .px(px(AROUND))
                        .pt(px(28.))
                        .pb(px(32.))
                        .children(problem)
                        .child(page),
                ),
        )
    }
}

/// Whether the page should look as if this had just happened. Only in the demo.
fn is_scene(scene: Scene, home: &Home, cx: &App) -> bool {
    home.game.read(cx).scene == Some(scene)
}

fn no_picture(wide: f32, cx: &App) -> Div {
    let room = h_flex().w(px(wide)).h(px(wide)).flex_none().justify_center();
    room.child(parts::unknown((wide * 0.62).round(), cx))
}
