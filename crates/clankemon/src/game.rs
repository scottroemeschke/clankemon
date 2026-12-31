//! Connects everything: the events of your sessions, the rules, the AI model, and the file with your
//! clankemon. The windows only show it and tell it what you want.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Arc,
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result};
use clankemon_art::Pack;
use clankemon_core::{Breeding, Catalog, Did, Id, News, Now, Pair, RANKS, Species, Store, Task, World};
use clankemon_events::{
    Clock, Event, Kind, Sessions,
    pipe::{Door, Message},
};
use clankemon_mind::{Problem, Service, Settings, Spent, ready_made};
use gpui::{Context, EventEmitter};

use crate::{
    asking::{Ask, Asking, Found},
    counts,
    diary::{Diary, Recent},
    kept, log,
    options::Scene,
    saving::{CANT_SAVE, Saving, TookCopy, Why},
    updates,
    work::{Happened, Work},
};

/// How often it looks for new events.
const PAUSE: Duration = Duration::from_millis(100);
/// How often it looks for agents that don't run anymore.
const LOOK_FOR_ENDED: Duration = Duration::from_secs(4);
/// How often it saves at most.
const SAVE: Duration = Duration::from_secs(3);
/// In the demo, a turn passes this often.
const DEMO_TURN: Duration = Duration::from_millis(1700);
/// A demo of at least this many days has something of everything.
const LONG_DEMO: u32 = 40;
/// The thread that asks is gone. If nobody noticed, every turn would wait for it.
const CRASHED: &str = "the part that asks has crashed. Start Clankemon again.";

pub struct Game {
    pub catalog: Catalog,
    pub world: World,
    pub sessions: Sessions,
    /// Which AI you chose. Change it with [`Game::use_ai`].
    ai: Settings,
    /// What didn't work the last time it asked an AI model.
    pub ai_problem: Option<Problem>,
    /// What the AI model has cost, and until when.
    pub spent: Spent,
    /// When each harness last told us something, in milliseconds since 1970.
    pub heard: HashMap<String, u64>,
    /// Every two kinds that can have a child which we can show.
    pairs: Vec<[String; 2]>,
    /// Without one, nothing is saved: it's only for trying things out.
    saving: Option<Saving>,
    /// Your clankemon are from a copy, and nobody has told you yet.
    took_copy: Option<TookCopy>,
    looked_for_ended: Instant,
    is_demo: bool,
    pub scene: Option<Scene>,
    /// In a long demo, time passes quickly: when the last turn passed.
    hurries: Option<Instant>,
    is_saved: bool,
    saved: Instant,
    pulse: Pulse,
    work: Work,
    messages: Receiver<Message>,
    asking: Asking,
    /// For the sentences in the diary.
    recent: Recent,
    ask: Sender<(Service, Ask)>,
    answers: Receiver<Result<Found, Problem>>,
}

/// Shows in the log until when everything was fine, if the program is gone later without a word.
struct Pulse {
    last: Instant,
    written: Instant,
    events: u32,
}

impl Pulse {
    const AN_HOUR: Duration = Duration::from_secs(3600);
    /// Nothing that it does takes this long.
    const STUCK: Duration = Duration::from_secs(10);

    fn new(now: Instant) -> Self {
        Self { last: now, written: now, events: 0 }
    }

    fn beat(&mut self, sessions: usize) {
        let now = Instant::now();
        let gap = now.duration_since(std::mem::replace(&mut self.last, now));
        if gap > Self::STUCK {
            let seconds = gap.as_secs();
            log::info(
                "pulse",
                format_args!("nothing moved for {seconds} s. It was stuck, or the computer slept"),
            );
        }
        if now.duration_since(self.written) > Self::AN_HOUR {
            // Most nights, nothing happens, and nobody has to read that.
            if self.events > 0 {
                log::info(
                    "pulse",
                    format_args!("{} events in the last hour, {sessions} sessions", self.events),
                );
            }
            (self.written, self.events) = (now, 0);
        }
    }
}

impl EventEmitter<News> for Game {}

/// You don't want to wait until this egg hatches by itself.
pub struct HatchNow(pub Id);

impl EventEmitter<HatchNow> for Game {}

/// You started the program again, so you want to see its window.
pub struct ShowWindow;

impl EventEmitter<ShowWindow> for Game {}

impl Game {
    /// Your clankemon. With `demo`, it pretends that you already have some, and saves nothing. What your agents do
    /// comes through the door.
    pub fn open(demo: Option<u32>, scene: Option<Scene>, door: Door) -> Result<Self> {
        let catalog = catalog()?;
        let home = kept::home()?;
        let mut took_copy = None;
        let (store, world) = match demo {
            Some(days) => {
                let world = match scene {
                    Some(Scene::FirstDay) => {
                        let mut world = World::new(7);
                        world.choose_starter(&catalog, "tugg", now());
                        world
                    }
                    _ => {
                        let mut world = pretend(&catalog, days);
                        if scene == Some(Scene::Half) {
                            world.show_half(now());
                        } else if days >= LONG_DEMO {
                            world.show_everything(&catalog, now(), is_drawn);
                        }
                        world
                    }
                };
                (None, world)
            }
            None => {
                let (store, opened) = Store::open(&home)?;
                took_copy = opened.as_ref().and_then(|o| o.from_backup.clone()).map(TookCopy::from);
                if let Some(copy) = &took_copy {
                    log::warn("save", copy.text());
                }
                // Nobody has to be able to guess this, but everybody needs a different one.
                (Some(store), opened.map_or_else(|| World::new(Clock::now().now), |o| o.world))
            }
        };
        let ai = Settings::load(&home).unwrap_or_else(|error| {
            log::failed("ai", "the settings for the AI model can't be used", &error);
            Settings::default()
        });
        log::about_ai(&ai);

        let (sender, messages) = channel();
        // The names are for the log, if one of them crashes.
        let thread = |name: &str| std::thread::Builder::new().name(name.into());
        thread("events").spawn(move || door.listen(|message| _ = sender.send(message)))?;
        let (ask, questions) = channel::<(Service, Ask)>();
        let (answered, answers) = channel();
        let categories = catalog.categories.clone();
        thread("ai").spawn(move || {
            while let Ok((service, question)) = questions.recv() {
                if answered.send(question.now(&service, &categories)).is_err() {
                    break;
                }
            }
        })?;
        let is_demo = demo.is_some();
        let pairs = catalog.pairs().into_iter().map(|(a, b)| [a.id.clone(), b.id.clone()]);
        let pairs = pairs.filter(|[a, b]| is_drawn(&Species::of(a, b))).collect();
        let hurries = demo.filter(|days| *days >= LONG_DEMO && scene.is_none()).map(|_| Instant::now());
        let mut game = Self {
            pairs,
            scene,
            catalog,
            world,
            sessions: Sessions::default(),
            ai,
            ai_problem: None,
            spent: Spent::load(&home),
            heard: HashMap::new(),
            saving: store.map(Saving::new),
            took_copy,
            is_demo,
            hurries,
            looked_for_ended: Instant::now(),
            is_saved: false,
            saved: Instant::now(),
            pulse: Pulse::new(Instant::now()),
            work: Work::default(),
            messages,
            asking: Asking::default(),
            recent: Recent::default(),
            ask,
            answers,
        };
        game.play_scene();
        Ok(game)
    }

    fn play_scene(&mut self) {
        let (world, catalog, now) = (&mut self.world, &self.catalog, now());
        match self.scene {
            Some(Scene::New) => world.pretend_to_be_new(catalog, now),
            Some(Scene::Ready) => {
                world.pretend_to_hatch(catalog, now);
                self.ai_problem = Some(Problem::NoConnection);
            }
            Some(Scene::Special) => world.pretend_to_find_special(catalog, now),
            Some(Scene::Full) => world.pretend_to_be_full(now),
            Some(Scene::Together) => _ = world.pretend_to_be_together(catalog, now, is_drawn),
            Some(Scene::FirstDay | Scene::Half | Scene::Update | Scene::Unknown) | None => {}
        }
    }

    /// Follows your sessions from now on.
    pub fn start(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            _ = this.update(cx, |game, cx| {
                if !game.is_demo {
                    game.follow_diary(cx);
                }
            });
        })
        .detach();
        cx.on_app_quit(|game, _| {
            if game.asking.how_many() > 0 {
                game.asking.stop(&mut game.world, &game.catalog, now());
                game.is_saved = false;
            }
            game.save();
            async {}
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PAUSE).await;
                if this.update(cx, |game, cx| game.tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Lets time pass quickly, so that you see eggs hatch.
    fn hurry(&mut self, cx: &mut Context<Self>) {
        let Some(last) = &mut self.hurries else { return };
        if last.elapsed() < DEMO_TURN {
            return;
        }
        *last = Instant::now();
        self.play(cx, |world, catalog, now| world.hurry(catalog, now));
    }

    /// It's only for trying things out, and nothing is saved.
    pub fn is_demo(&self) -> bool {
        self.is_demo
    }

    pub fn hurries(&self) -> bool {
        self.hurries.is_some()
    }

    /// Time passes quickly, and there's always an egg. Without that, there's none, so that you see your clankemon.
    pub fn let_it_hurry(&mut self, hurries: bool, cx: &mut Context<Self>) {
        self.hurries = hurries.then(Instant::now);
        if !hurries {
            self.world.remove_eggs();
        }
        cx.notify();
    }

    /// Only for the demo.
    pub fn pretend_to_find_special(&mut self, cx: &mut Context<Self>) {
        self.play(cx, |world, catalog, now| {
            world.pretend_to_find_special(catalog, now);
            vec![]
        });
    }

    /// Two are together, and with `lights_out`, they make an egg right now. Only for the demo.
    pub fn pretend_to_be_two(&mut self, lights_out: bool, cx: &mut Context<Self>) {
        self.play(cx, |world, catalog, now| match lights_out {
            true => world.pretend_to_be_close(catalog, now, is_drawn),
            false => world.pretend_to_be_together(catalog, now, is_drawn),
        });
    }

    /// Pretends that this happens in an agent. Only for the demo.
    pub fn pretend(&mut self, kind: Kind, cx: &mut Context<Self>) {
        // A turn that only took a moment is no reason to celebrate.
        let start = Event {
            at: Clock::now().now.saturating_sub(120_000),
            harness: "claude-code".into(),
            session: "demo".into(),
            project: "/code/blog".into(),
            helper: None,
            processes: Vec::new(),
            kind: Kind::UserInput { text: "Go on".into() },
        };
        if matches!(kind, Kind::TaskComplete { .. }) {
            self.sessions.apply(&start);
        }
        self.sessions.apply(&Event { at: Clock::now().now, kind, ..start });
        cx.notify();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        self.pulse.beat(self.sessions.list().len());
        self.hurry(cx);
        let mut events = Vec::new();
        for message in self.messages.try_iter() {
            match message {
                Message::Event(event) => events.push(*event),
                Message::Open => cx.emit(ShowWindow),
                Message::DoNotTrack => {
                    counts::do_not_track(cx);
                    updates::do_not_track(cx);
                }
            }
        }
        if events.is_empty() && self.looked_for_ended.elapsed() > LOOK_FOR_ENDED {
            self.looked_for_ended = Instant::now();
            if !self.sessions.list().is_empty()
                && let Some(running) = clankemon_events::processes::running()
            {
                events = self.sessions.ended(|p| running.contains_key(&p), Clock::now().now);
            }
        }
        for event in events {
            let mut is_first = false;
            if !matches!(event.kind, Kind::SessionEnd { .. }) {
                is_first = self.heard.insert(event.harness.clone(), event.at).is_none();
                counts::worked(&event.harness, &self.ai, cx);
            }
            log::event(&event, is_first);
            self.pulse.events += 1;
            changed |= self.sessions.apply(&event);
            for happened in self.work.apply(&event) {
                changed = true;
                match happened {
                    Happened::Message => {
                        self.play(cx, |world, catalog, now| world.turn(catalog, now));
                    }
                    Happened::Break => self.play(cx, |world, _, now| world.take_break(now)),
                    Happened::Finished(done) => {
                        let done = Arc::new(*done);
                        if kept::get(cx).diary == Diary::Sentences {
                            self.recent.add(&done, now());
                        }
                        self.asking.finished(done, &self.world, now());
                        // What happens next can already be about another egg.
                        self.go_on_asking(cx);
                    }
                }
            }
        }
        changed |= self.hear_answers(cx);
        changed |= self.go_on_asking(cx);
        if !self.is_saved && self.saved.elapsed() > SAVE {
            let before = self.cant_save().cloned();
            self.save();
            changed |= self.cant_save() != before.as_ref();
        }
        if changed {
            cx.notify();
        }
    }

    fn hear_answers(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        loop {
            let answer = match self.answers.try_recv() {
                Ok(answer) => answer,
                Err(TryRecvError::Disconnected) if self.asking.waits_for_answer() => {
                    Err(Problem::Other(CRASHED.into()))
                }
                Err(_) => return changed,
            };
            changed = true;
            self.hear(answer, cx);
        }
    }

    fn hear(&mut self, answer: Result<Found, Problem>, cx: &mut Context<Self>) {
        let problem = answer.as_ref().err().cloned();
        if let Ok(found) = &answer {
            self.pay(found.dollars());
        }
        let news = self.asking.answered(answer, &mut self.world, &self.catalog, now());
        // While it's asked again, nobody has to worry yet.
        if problem.is_none() || self.asking.is_paused(now().ms) {
            self.ai_problem = problem;
        }
        self.play(cx, |_, _, _| news);
    }

    /// Asks the next question, or guesses, as [`Asking`] says.
    fn go_on_asking(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        while self.asking.how_many() > 0 {
            let service = self.service();
            let before = self.asking.how_many();
            let (ask, news) = self.asking.go_on(&mut self.world, &self.catalog, now(), service.is_some());
            // Without any news, the turn still counted.
            if self.asking.how_many() < before {
                changed = true;
                self.play(cx, |_, _, _| news);
            }
            let Some((service, ask)) = service.zip(ask) else { break };
            if self.ask.send((service, ask)).is_ok() {
                break;
            }
            self.hear(Err(Problem::Other(CRASHED.into())), cx);
        }
        changed
    }

    /// The AI model, if there's one, and if you haven't reached your limit.
    fn service(&self) -> Option<Service> {
        self.ai.service().filter(|_| !self.is_over_limit())
    }

    pub fn is_over_limit(&self) -> bool {
        self.spent.reached(self.ai.limit, now().day)
    }

    fn pay(&mut self, dollars: f64) {
        if dollars > 0.0 {
            self.spent.add(now().day, dollars);
            if let Err(error) = home().and_then(|home| self.spent.save(&home)) {
                log::failed("save", "can't save what the AI model has cost", &error);
            }
        }
    }

    /// Changes your world, and tells everybody what came of it.
    pub fn play(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut World, &Catalog, Now) -> Vec<News>,
    ) {
        let news = change(&mut self.world, &self.catalog, now());
        self.is_saved = false;
        for news in news {
            if kept::get(cx).diary == Diary::Sentences
                && self.service().is_some()
                && let Some((id, what, story)) = self.recent.story(&news, &self.world)
            {
                self.asking.tell(id, what, story, now());
            }
            cx.emit(news);
        }
        cx.notify();
    }

    fn save(&mut self) {
        self.saved = Instant::now();
        let Some(saving) = &mut self.saving else { return };
        // Before you choose a starter, there's nothing to keep.
        if self.is_saved || self.world.companions().is_empty() {
            return;
        }
        self.is_saved = saving.save(&self.world);
    }

    /// Why your clankemon can't be saved right now. It keeps trying.
    pub fn cant_save(&self) -> Option<&Why> {
        self.saving.as_ref()?.problem()
    }

    /// The copy that your clankemon are from, if the program had to take one when it started.
    pub fn took_copy(&self) -> Option<&TookCopy> {
        self.took_copy.as_ref()
    }

    /// What your clankemon has to tell you about your file. Each thing only once.
    pub fn warning(&mut self) -> Option<String> {
        if self.saving.as_mut().is_some_and(Saving::is_news) {
            return Some(CANT_SAVE.into());
        }
        self.took_copy.take().map(|copy| copy.short())
    }

    /// Puts everything into a folder and starts again from nothing. Says where the old ones are.
    pub fn start_over(&mut self, cx: &mut Context<Self>) -> Result<Option<PathBuf>> {
        let old = self.saving.as_mut().map(|saving| saving.put_away(now())).transpose()?;
        kept::change(cx, |kept| kept.took_copy = None);
        self.took_copy = None;
        self.world = World::new(Clock::now().now);
        self.follow_diary(cx);
        // Until you've chosen your first one, there's nothing to save.
        self.is_saved = true;
        cx.emit(News::ChangedCompanions);
        cx.notify();
        Ok(old)
    }

    /// Hatches it on your desktop, also when it would rather wait for a better moment.
    pub fn hatch_now(&mut self, egg: Id, cx: &mut Context<Self>) {
        cx.emit(HatchNow(egg));
    }

    /// You changed what's written down.
    pub fn follow_diary(&mut self, cx: &Context<Self>) {
        let diary = kept::get(cx).diary;
        self.world.keep_diary(diary != Diary::Off);
        if diary != Diary::Sentences {
            self.recent.forget();
        }
    }

    pub fn forget_diary(&mut self, cx: &mut Context<Self>) {
        self.world.forget_diary();
        self.recent.forget();
        self.is_saved = false;
        cx.notify();
    }

    pub fn ai(&self) -> &Settings {
        &self.ai
    }

    pub fn use_ai(&mut self, ai: Settings, cx: &mut Context<Self>) -> Result<()> {
        ai.save(&home()?).context("can't save which AI you chose")?;
        log::about_ai(&ai);
        if ai.service() != self.ai.service() {
            self.asking.end_pause();
        }
        self.ai = ai;
        self.ai_problem = None;
        cx.notify();
        Ok(())
    }

    /// You tested it, and it works.
    pub fn ai_works(&mut self, cx: &mut Context<Self>) {
        self.ai_problem = None;
        self.asking.end_pause();
        cx.notify();
    }

    /// You've looked at this session.
    pub fn seen(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(session) = self.sessions.list().into_iter().find(|s| s.id == id).cloned() else { return };
        self.sessions.apply(&Event {
            at: Clock::now().now,
            harness: session.harness,
            session: session.id,
            project: session.project,
            helper: None,
            processes: Vec::new(),
            kind: Kind::SessionSeen,
        });
        cx.notify();
    }
}

/// Two that are together, and their children.
impl Game {
    /// Every two kinds that can have a child which we can show.
    pub fn pairs(&self) -> &[[String; 2]] {
        &self.pairs
    }

    /// Whether these two can have a child that we can also show: both are grown up, they aren't family, and their
    /// kinds fit.
    pub fn can_have_child(&self, a: Id, b: Id) -> bool {
        let species = |id| self.world.creature(id).map(|c| &c.species);
        let (Some(x), Some(y)) = (species(a), species(b)) else { return false };
        self.world.can_breed(&self.catalog, a, b) && x.children(y).iter().all(is_drawn)
    }

    /// Both come to your desktop. If one of them is there already, it's the first one, so it stays where it is.
    pub fn put_together(&mut self, a: Id, b: Id, cx: &mut Context<Self>) {
        if self.can_have_child(a, b) {
            let two = if self.world.companions().first() == Some(&b) { [b, a] } else { [a, b] };
            self.play(cx, |world, catalog, now| world.choose_companions(catalog, &two, now));
        }
    }

    /// The first one stays. They go on where they were when you put them together again.
    pub fn separate(&mut self, cx: &mut Context<Self>) {
        self.play(cx, |world, catalog, now| world.separate(catalog, now));
    }

    /// The two on your desktop right now.
    pub fn together(&self) -> Option<&Pair> {
        self.world.together()
    }

    /// The names of their ranks.
    pub fn ranks(&self, pair: &Pair) -> &'static [String; RANKS] {
        let [a, b] = pair.who.map(|id| self.world.creature(id).map(|it| &it.species));
        match (a, b) {
            (Some(a), Some(b)) => clankemon_core::ranks(a, b),
            // It isn't there anymore.
            _ => clankemon_core::ranks(&Species::pure(""), &Species::pure("")),
        }
    }

    /// Which of the ranks they've reached.
    pub fn closeness(pair: &Pair) -> usize {
        (pair.step() as usize).min(RANKS - 1)
    }
}

/// Everything that there is to find in this version.
pub fn catalog() -> Result<Catalog> {
    let mut catalog = Catalog::new(vec![]);
    catalog.kinds = Pack::get().kinds(&catalog.categories)?;
    catalog.child_hints = Pack::get().child_hints();
    // It opens step by step. This is the first one.
    catalog.breeding = Breeding::SameCategory;
    Ok(catalog)
}

/// Whether there's a picture of it. Some children have none yet.
pub fn is_drawn(species: &Species) -> bool {
    Pack::get().has(&species.to_string())
}

fn home() -> Result<PathBuf> {
    kept::home()
}

pub fn now() -> Now {
    let clock = Clock::now();
    // The clock's days start in 1601.
    Now { ms: clock.now, day: clock.day - 134_774, minute: (clock.hour * 60.0) as u32 }
}

/// A session, and what an AI model could say about it.
fn pretend_work(i: usize) -> (clankemon_core::Work, &'static str) {
    const ALL: [(&str, &str, &str); 6] = [
        (
            "Fix the login redirect",
            "checkout-api",
            "Fixed the login redirect and added tests for expired sessions.",
        ),
        (
            "Invoice export",
            "checkout-api",
            "Added a CSV export for invoices with filters for month and customer.",
        ),
        ("Slow search", "blog", "Found the slow search query and cut it from 900 to 40 ms with an index."),
        ("Release 2.4", "checkout-api", "Prepared release 2.4 and wrote the changelog."),
        ("Dark mode", "blog", "Added dark mode and fixed the contrast of code blocks."),
        ("Flaky payment test", "checkout-api", "Tracked down a flaky payment test to a shared clock."),
    ];
    let (title, folder, line) = ALL[i % ALL.len()];
    let session = title.to_lowercase();
    let (title, folder) = (Some(title.into()), Some(folder.into()));
    (clankemon_core::Work { session, title, folder, turns: 1 }, line)
}

/// What you'd have after this many days with 48 turns each, about eight things a day. Today has only just begun.
fn pretend(catalog: &Catalog, days: u32) -> World {
    let mut world = World::new(7);
    world.keep_diary(true);
    let today = now();
    for ago in (0..=i64::from(days)).rev() {
        let at = |minute: u32| Now {
            ms: (today.ms as i64 - ago * 86_400_000) as u64,
            day: today.day - ago,
            minute,
        };
        if world.companions().is_empty() {
            world.choose_starter(catalog, "tugg", at(540));
        }
        for turn in 0..if ago == 0 { 12 } else { 48u32 } {
            let (i, minute) = (turn / 6, 540 + turn * 10);
            let category =
                &catalog.categories[(ago as usize * 5 + i as usize * 3) % catalog.categories.len()].id;
            let task = Task {
                category: Some(category.clone()),
                folder: Some("checkout-api".into()),
                note: Some(ready_made(category).into()),
                work: Some(pretend_work(ago as usize * 5 + i as usize).0),
                was_stubborn: turn % 6 == 5 && ago > 5 && (ago + i64::from(i)) % 11 == 0,
                ..Task::default()
            };
            let mut news = world.turn(catalog, at(minute));
            news.extend(world.finish_task(catalog, &task, at(minute + 5)));
            for news in news {
                let entry = match news {
                    News::LevelUp { creature, level } => Some((creature, Did::Level(level))),
                    News::Grew { creature, form } => Some((creature, Did::Grew(form))),
                    News::FoundEgg { egg } => Some((egg, Did::Found)),
                    News::Hatched { creature } => Some((creature, Did::Hatched)),
                    News::DreamCameTrue { creature } => Some((creature, Did::DreamCameTrue)),
                    _ => None,
                };
                if let Some((creature, what)) = entry {
                    let line = pretend_work(ago as usize * 5 + i as usize).1;
                    world.write_line(creature, what, line);
                }
                match news {
                    News::ReadyToHatch { egg } => _ = world.hatch(catalog, egg, at(minute + 6)),
                    // Today, you can watch it.
                    News::ReadyToGrow { creature } if ago > 0 => _ = world.grow(creature, at(minute + 6)),
                    _ => {}
                }
            }
        }
    }
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{asking::finish, work::Done};

    #[test]
    fn tuggs_dream_comes_true_and_an_egg_doesnt_tell_the_folder() {
        let catalog = catalog().unwrap();
        let mut world = World::new(7);
        let start = now();
        world.choose_starter(&catalog, "tugg", start);
        let mut turn = clankemon_mind::Turn::default();
        turn.project = "/home/me/secret-shop".into();
        let done = Done { turn, was_stubborn: false, closed_ticket: false };
        let (mut dreams, mut eggs) = (0, 0);
        for i in 0..400 {
            let at = Now { day: start.day + i / 40, ..start };
            let category = Some(catalog.categories[i as usize % 5].id.clone());
            world.turn(&catalog, at);
            let (news, egg) = finish(&mut world, &catalog, &done, category, false, at);
            for news in &news {
                // Only a grown-up dreams.
                if let News::ReadyToGrow { creature } = news {
                    world.grow(*creature, at);
                }
            }
            dreams += news.iter().filter(|n| matches!(n, News::DreamCameTrue { .. })).count();
            eggs += usize::from(egg.is_some());
        }
        assert_eq!(dreams, 1);
        assert!(eggs > 0 && world.eggs().iter().all(|e| e.inside.origin.folder.is_none()));
        assert!(world.eggs().iter().all(|e| e.inside.origin.note.is_some()));
    }

    #[test]
    fn a_pretend_collection_has_something_of_everything() {
        let catalog = catalog().unwrap();
        assert_eq!(catalog.mistakes(), Vec::<String>::new());
        let mut world = pretend(&catalog, 40);
        let found = world.creatures().len();
        assert!(found > 25, "only {found}");
        world.show_everything(&catalog, now(), is_drawn);
        assert!(world.creatures().len() > found && !world.eggs().is_empty());
        let children: Vec<_> = world.creatures().iter().filter(|c| c.parents().is_some()).collect();
        assert_eq!(children.len(), 8);
        assert!(children.iter().all(|c| is_drawn(&c.species)));
        assert!(!world.pretend_to_be_together(&catalog, now(), is_drawn).is_empty(), "a pair is left");
        // On which days it's growing right now.
        let is_growing = |days: &u32| {
            let world = pretend(&catalog, *days);
            world.waiting(&catalog).iter().any(|n| matches!(n, News::ReadyToGrow { .. }))
        };
        assert_eq!((1..20).filter(is_growing).collect::<Vec<_>>(), [5], "only on the fifth day");
    }

    /// Everything that a child needs: an egg from both, a hint, a name, and all of its movements.
    #[test]
    fn every_couple_with_a_drawn_child_has_its_own_ranks() {
        let catalog = catalog().unwrap();
        let missing = catalog.pairs().into_iter().filter(|(a, b)| {
            let [a, b] = [a, b].map(|kind| Species::pure(&kind.id));
            is_drawn(&Species::of(a.kinds()[0], b.kinds()[0])) && clankemon_core::own_ranks(&a, &b).is_none()
        });
        let missing: Vec<_> = missing.map(|(a, b)| format!("{}+{}", a.id, b.id)).collect();
        assert!(missing.is_empty(), "write them in romance.toml, the rules are at the top: {missing:?}");
    }

    #[test]
    fn every_child_that_somebody_can_have_can_be_shown() {
        let catalog = catalog().unwrap();
        let mut world = pretend(&catalog, 40);
        world.show_everything(&catalog, now(), is_drawn);
        let is_shown = |c: &clankemon_core::Creature| is_drawn(&c.species);
        assert!(world.creatures().iter().all(is_shown) && world.eggs().iter().all(|e| is_shown(&e.inside)));
        let open = catalog.pairs().into_iter().filter(|(a, b)| is_drawn(&Species::of(&a.id, &b.id)));
        let (mut seen, mut together) = (0, 0);
        for (a, b) in open {
            let child = Species::of(&a.id, &b.id);
            assert!(!catalog.hint(&child, 1).is_empty() && Pack::get().element(&child.to_string()).is_some());
            assert!(
                !crate::names::of_kind(&child.to_string(), clankemon_art::Form::Baby, &catalog)
                    .contains(" of ")
            );
            seen += 1;
        }
        assert!(seen >= 27, "only {seen}");
        // They make eggs again and again, and each one hatches like any other.
        for _ in 0..5 {
            let news = world.pretend_to_be_close(&catalog, now(), is_drawn);
            let Some(News::ReadyToLay { pair }) = news.last().cloned() else { panic!("{news:?}") };
            let [News::LaidEgg { egg, .. }] = world.lay(&catalog, pair, now())[..] else { panic!("no egg") };
            let laid = world.eggs().iter().find(|e| e.id() == egg).unwrap();
            crate::actor::EggOnDesk::new(laid, &catalog).unwrap();
            let parts = &laid.inside.shell.0;
            assert!(parts.iter().any(|part| *part != parts[0]), "it looks like both: {parts:?}");
            while world.creature(egg).is_none() {
                world.pretend_to_hatch(&catalog, now());
                let first = world.eggs()[0].id();
                world.hatch(&catalog, first, now());
            }
            let child = world.creature(egg).unwrap();
            assert!(is_shown(child) && child.parents() == Some(pair));
            crate::actor::Clankemon::new(
                &child.species.to_string(),
                clankemon_art::Form::Baby,
                crate::names::look(child),
            )
            .unwrap();
            together += 1;
        }
        assert_eq!(together, 5);
    }
}
