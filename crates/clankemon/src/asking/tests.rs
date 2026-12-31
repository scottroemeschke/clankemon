//! With a pretend service, and a clock that only goes on when the test says so.

use std::time::Duration;

use clankemon_events::{Event, Kind, event::ReadyReason};

use super::*;
use crate::{
    game::catalog,
    work::{Happened, Work},
};

/// What the service does with a question, at this second: how many seconds it takes, and what it says.
type Service = Box<dyn FnMut(u64) -> (u64, Result<Found, Problem>)>;

struct Try {
    catalog: Catalog,
    world: World,
    asking: Asking,
    service: Service,
    can_ask: bool,
    /// In seconds.
    time: u64,
    answer: Option<(u64, Result<Found, Problem>)>,
    /// When it was asked, and whether that was about a turn.
    asked: Vec<(u64, bool)>,
    eggs: usize,
    finished: u32,
}

const DAY: i64 = 20_813;

impl Try {
    fn new(dreams: bool, service: impl FnMut(u64) -> (u64, Result<Found, Problem>) + 'static) -> Self {
        let catalog = catalog().unwrap();
        let world = (0..50).map(|seed| grown_up(&catalog, seed)).find(|w| w.dreams_of_a_category() == dreams);
        let world = world.expect("somebody who dreams, or doesn't");
        let finished = world.stats().tasks;
        Self {
            catalog,
            world,
            asking: Asking::default(),
            service: Box::new(service),
            can_ask: true,
            time: 0,
            answer: None,
            asked: vec![],
            eggs: 0,
            finished,
        }
    }

    fn now(&self) -> Now {
        Now { ms: 1_000_000_000 + self.time * SECOND, day: DAY, minute: 600 }
    }

    /// You send messages until you find an egg.
    fn find_egg(&mut self) {
        let mut day = DAY - 400;
        while !self.world.has_found_egg() {
            self.world.turn(&self.catalog, Now { day, ..self.now() });
            day += 1;
        }
    }

    /// This many turns end right now.
    fn finish(&mut self, turns: usize) {
        for _ in 0..turns {
            self.asking.finished(Arc::new(done()), &self.world, self.now());
            self.finished += 1;
            self.go_on();
        }
    }

    fn go_on(&mut self) {
        let now = self.now();
        let (ask, news) = self.asking.go_on(&mut self.world, &self.catalog, now, self.can_ask);
        self.count(&news);
        if let Some(ask) = ask {
            assert!(self.answer.is_none(), "only one at a time");
            let (takes, answer) = (self.service)(self.time);
            self.asked.push((self.time, matches!(ask, Ask::Sort(_))));
            // Nobody asks for the folder of an egg in these answers.
            let answer = answer.map(|found| match ask {
                Ask::Sort(_) => found,
                Ask::IsDelicate(..) => Found::IsDelicate(false, 0.0),
                Ask::Tell(..) => Found::Told("Fixed the login.".into(), 0.0),
            });
            self.answer = Some((self.time + takes, answer));
        }
    }

    fn wait(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.time += 1;
            if let Some((_, answer)) = self.answer.take_if(|(at, _)| *at <= self.time) {
                let now = self.now();
                let news = self.asking.answered(answer, &mut self.world, &self.catalog, now);
                self.count(&news);
            }
            self.go_on();
        }
    }

    fn count(&mut self, news: &[News]) {
        self.eggs += news.iter().filter(|n| matches!(n, News::FoundEgg { .. })).count();
    }

    fn times(&self) -> Vec<u64> {
        self.asked.iter().map(|(at, _)| *at).collect()
    }

    /// Nobody waits anymore, and each turn counted once.
    fn everything_is_done(&self) {
        assert_eq!(self.asking.how_many(), 0);
        assert_eq!(self.world.stats().tasks, self.finished);
    }
}

/// A turn in which something was done, so an egg can be guessed.
fn done() -> Done {
    let kinds = [
        Kind::UserInput { text: "Go on".into() },
        Kind::ToolCompleted {
            tool: "Bash".into(),
            summary: "ls".into(),
            output: String::new(),
            failure: None,
            took_ms: None,
        },
        Kind::TaskComplete { reason: ReadyReason::Finished, answer: "Done.".into() },
    ];
    let mut work = Work::default();
    let happened = kinds.into_iter().flat_map(|kind| {
        work.apply(&Event {
            at: 1,
            harness: "test".into(),
            session: "a".into(),
            project: "/code/blog".into(),
            helper: None,
            processes: vec![],
            kind,
        })
    });
    let done = happened.into_iter().find_map(|happened| match happened {
        Happened::Finished(done) => Some(*done),
        _ => None,
    });
    done.filter(|done| !done.turn.steps.is_empty()).unwrap()
}

fn grown_up(catalog: &Catalog, seed: u64) -> World {
    let mut world = World::new(seed);
    let at = |i: u32| Now { ms: 1, day: DAY - 800 + i64::from(i / 40), minute: 600 };
    let starters: Vec<_> = catalog.starters().map(|kind| kind.id.clone()).collect();
    world.choose_starter(catalog, &starters[seed as usize % starters.len()], at(0));
    for i in 0..600 {
        for news in finish(&mut world, catalog, &done(), None, false, at(i)).0 {
            if let News::ReadyToGrow { creature } = news {
                world.grow(creature, at(i));
            }
        }
    }
    world
}

fn sorted(category: Option<&str>) -> Result<Found, Problem> {
    let nothing_done = category.is_none();
    Ok(Found::Sorted(Sorted {
        category: category.map(String::from),
        nothing_done,
        likely_done: 1.0,
        dollars: 0.0,
    }))
}

fn works(takes: u64) -> impl FnMut(u64) -> (u64, Result<Found, Problem>) {
    move |_| (takes, sorted(Some("bugs")))
}

fn down(problem: Problem) -> impl FnMut(u64) -> (u64, Result<Found, Problem>) {
    move |_| (1, Err(problem.clone()))
}

#[test]
fn while_its_down_it_guesses_right_away_and_only_tests_now_and_then() {
    let mut it = Try::new(true, down(Problem::NoConnection));
    it.find_egg();
    it.finish(1);
    // Four tries, and then a guess.
    it.wait(68);
    assert_eq!((it.times(), it.eggs), (vec![0, 6, 22, 68], 0));
    it.wait(1);
    assert_eq!(it.eggs, 1);
    it.everything_is_done();
    // For an hour, a turn ends every 10 seconds. None of them waits for more than the one test.
    it.asked.clear();
    for _ in 0..360 {
        it.finish(1);
        it.wait(10);
        it.everything_is_done();
    }
    let minutes: Vec<_> = it.times().windows(2).map(|two| (two[1] - two[0]) / 60).collect();
    assert_eq!(minutes, [2, 4, 8, 16], "after the first minute");
    // The longest pause is half an hour.
    for _ in 0..720 {
        it.finish(1);
        it.wait(10);
    }
    let times = it.times();
    let last = times[times.len() - 1] - times[times.len() - 2];
    assert!((1800..1820).contains(&last), "{last}");
}

#[test]
fn when_its_back_everything_is_as_before() {
    let back = 200;
    let mut it = Try::new(true, move |at| match at < back {
        true => (1, Err(Problem::NoConnection)),
        false => (1, sorted(Some("bugs"))),
    });
    it.finish(1);
    it.wait(200);
    it.finish(1);
    it.wait(5);
    assert_eq!(*it.times().last().unwrap(), 200, "one test, and it works");
    // It has all of its tries again, and the next pause is a short one.
    let known = it.world.stats().categories["bugs"];
    it.finish(3);
    it.wait(10);
    assert_eq!(it.world.stats().categories["bugs"], known + 3);
    it.everything_is_done();
    it.service = Box::new(down(Problem::NoConnection));
    it.asked.clear();
    it.finish(1);
    it.wait(80);
    assert_eq!(it.asked.len(), 4);
    it.finish(1);
    it.wait(60);
    it.finish(1);
    assert_eq!(it.asked.len(), 5, "after a minute, and not two");
}

#[test]
fn a_service_that_wants_to_be_left_alone_is() {
    for (problem, pause) in [
        (Problem::TooMany(None), 60),
        (Problem::TooMany(Some(Duration::from_secs(20))), 20),
        (Problem::TooMany(Some(Duration::from_secs(7200))), 7200),
        (Problem::WrongKey, 60),
        (Problem::NoMoney, 60),
    ] {
        let mut it = Try::new(true, down(problem.clone()));
        it.find_egg();
        it.finish(5);
        it.wait(1);
        assert_eq!((it.asked.len(), it.eggs), (1, 1), "{problem:?}: no second try, and everybody guesses");
        it.everything_is_done();
        it.wait(pause - 1);
        it.finish(1);
        assert_eq!(it.asked.len(), 1, "{problem:?}");
        it.wait(1);
        it.finish(1);
        assert_eq!(it.asked.len(), 2, "{problem:?}");
    }
}

#[test]
fn new_settings_end_the_pause() {
    let mut it = Try::new(true, down(Problem::WrongKey));
    it.finish(1);
    it.wait(5);
    assert!(it.asking.is_paused(it.now().ms));
    it.asking.end_pause();
    it.service = Box::new(works(1));
    it.finish(1);
    it.wait(2);
    assert_eq!(it.asked.len(), 2);

    // The old key's answer comes after you entered the new one. The turn is asked about again, and there's no pause.
    it.service = Box::new(|_| (10, Err(Problem::WrongKey)));
    it.find_egg();
    it.finish(1);
    it.asking.end_pause();
    it.service = Box::new(works(1));
    it.wait(12);
    assert!(!it.asking.is_paused(it.now().ms));
    assert_eq!(it.eggs, 1);
    it.wait(2);
    it.everything_is_done();
}

#[test]
fn twenty_at_once_give_one_egg_and_a_short_line() {
    // Nobody dreams: once the egg is there, nobody has to know what the others were about.
    let mut it = Try::new(false, works(2));
    it.find_egg();
    it.finish(20);
    assert_eq!(it.asking.waiting.len(), MOST_WAITING);
    it.wait(10);
    assert_eq!((it.asked.clone(), it.eggs), (vec![(0, true), (2, false)], 1));
    it.everything_is_done();

    // With a dream, the line is asked, and the others only count as turns.
    let mut it = Try::new(true, works(2));
    it.find_egg();
    it.finish(20);
    it.wait(30);
    // The question about the egg's folder took the place of one dream.
    assert_eq!(it.asked.iter().filter(|a| a.1).count(), MOST_WAITING);
    assert_eq!((it.asked.iter().filter(|a| !a.1).count(), it.eggs), (1, 1));
    it.everything_is_done();
}

#[test]
fn when_nothing_was_done_the_next_one_in_line_gets_the_egg() {
    let mut it = Try::new(false, |at| (2, sorted((at >= 4).then_some("bugs"))));
    it.find_egg();
    it.finish(5);
    it.wait(20);
    assert_eq!((it.asked.iter().filter(|a| a.1).count(), it.eggs), (3, 1));
    it.everything_is_done();
}

#[test]
fn an_egg_goes_before_a_dream() {
    let mut it = Try::new(true, works(10));
    it.finish(1 + MOST_WAITING);
    it.find_egg();
    // The line is full, so a dream makes room.
    it.finish(1);
    assert_eq!(it.asking.waiting.len(), MOST_WAITING);
    let last = it.asking.waiting.back().unwrap();
    assert_eq!(last.rank(&it.world), 0);
    it.wait(10);
    // The one that was running opened the egg already, whatever it was asked for.
    assert_eq!(it.eggs, 1);
    it.wait(200);
    it.everything_is_done();
    assert_eq!(it.eggs, 1);
}

#[test]
fn a_slow_service_doesnt_answer_questions_from_long_ago() {
    // As slow as a model at home may be.
    let mut it = Try::new(true, works(90));
    it.finish(9);
    it.wait(1000);
    assert_eq!(it.times(), [0, 90, 180, 270]);
    it.everything_is_done();

    // Nobody says what was done, so the egg waits until the last one is too old, and then it's a guess.
    let mut it = Try::new(true, |_| (90, sorted(None)));
    it.find_egg();
    it.finish(9);
    it.wait(299);
    assert_eq!(it.eggs, 0);
    it.wait(200);
    assert_eq!(it.times(), [0, 90, 180, 270]);
    assert_eq!(it.eggs, 0, "somebody did answer: nothing was done");
    assert!(it.world.has_found_egg(), "so it waits for the next turn");
    it.everything_is_done();
}

#[test]
fn hundreds_of_agents_dont_ask_hundreds_of_times() {
    let mut it = Try::new(true, works(0));
    for _ in 0..7200 {
        it.finish(3);
        it.wait(1);
    }
    let most = |long: u64| {
        let times = it.times();
        times.iter().map(|start| times.iter().filter(|at| (*start..start + long).contains(at)).count()).max()
    };
    assert_eq!(most(60), Some(IN_A_MINUTE));
    assert_eq!(most(3600), Some(IN_AN_HOUR));
    it.wait(TOO_OLD / SECOND + 1);
    it.everything_is_done();
    // An egg doesn't wait for the next hour.
    it.asking.asked = (0..IN_AN_HOUR).map(|_| it.now().ms).collect();
    let eggs = it.eggs;
    it.find_egg();
    it.finish(5);
    it.wait(TOO_OLD / SECOND + 1);
    assert_eq!(it.eggs, eggs + 1);
    it.everything_is_done();
}

#[test]
fn without_a_service_or_money_nobody_waits() {
    let mut it = Try::new(true, works(5));
    it.find_egg();
    it.finish(4);
    // The limit is reached while three are in line.
    it.can_ask = false;
    it.wait(5);
    assert_eq!((it.asked.len(), it.eggs), (1, 1));
    it.wait(5);
    it.everything_is_done();
}

#[test]
fn when_it_ends_the_turns_count_and_the_egg_waits() {
    let mut it = Try::new(true, works(50));
    it.find_egg();
    it.finish(5);
    let now = it.now();
    it.asking.stop(&mut it.world, &it.catalog, now);
    it.everything_is_done();
    assert!(it.world.has_found_egg() && it.eggs == 0);
}

#[test]
fn a_clock_that_is_set_back_doesnt_stop_it() {
    let mut it = Try::new(true, down(Problem::NoMoney));
    it.time = 100_000;
    it.finish(1);
    it.wait(1);
    assert!(it.asking.is_paused(it.now().ms));
    it.time = 50_000;
    it.service = Box::new(works(1));
    it.finish(1);
    it.wait(2);
    assert_eq!(it.asked.len(), 2);
    it.everything_is_done();
}

#[test]
fn a_sentence_that_fails_is_only_missing_and_stops_nothing() {
    let catalog = catalog().unwrap();
    let mut world = grown_up(&catalog, 1);
    let id = world.companions()[0];
    let now = Now { ms: 1_000_000_000, day: DAY, minute: 600 };
    let mut asking = Asking::default();
    let story = || Story::Lines(vec!["Fixed a bug.".into()]);
    for problem in [Problem::NoSuchModel("x".into()), Problem::NoConnection, Problem::TooMany(None)] {
        asking.tell(id, Did::Level(9), story(), now);
        let (ask, _) = asking.go_on(&mut world, &catalog, now, true);
        assert!(matches!(ask, Some(Ask::Tell(..))));
        asking.answered(Err(problem), &mut world, &catalog, now);
        assert!(!asking.is_paused(now.ms) && asking.how_many() == 0);
    }
}
