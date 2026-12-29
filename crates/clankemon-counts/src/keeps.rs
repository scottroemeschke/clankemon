//! What you chose, what still has to be sent, and what's counted until the next message. It's in `counts.json`, and only
//! there. Everything that was sent is in `sent.jsonl`.

use std::{
    collections::HashSet,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::{
    crash,
    message::{AGENTS, Ai, LIST, Message, What},
    week,
};

const FILE: &str = "counts.json";
const SENT: &str = "sent.jsonl";
/// The server may be gone forever.
const MOST: usize = 10;
/// How long nobody tries again when the server can't be reached: first this long, then twice as long each time, up to
/// the second one. Your agent does something every second, and each time would be another try.
const PAUSE: (Duration, Duration) = (Duration::from_mins(10), Duration::from_hours(12));
/// An agent ran with `DO_NOT_TRACK`. We only see that while it works, so it counts for a while.
const REMEMBERS: i64 = 7;

/// What's true for sending right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// You haven't said anything yet, so nothing is sent.
    Unknown,
    Sends,
    Off,
    /// `DO_NOT_TRACK` is set, whatever you chose.
    Forbidden,
}

/// What came of sending a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Arrived,
    /// The server doesn't want this one, and never will.
    Refused,
    /// There's no internet, or the server is busy. It's worth another try.
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Choice {
    sends: bool,
    /// What you said yes to. See [`LIST`].
    list: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Waiting {
    message: Message,
    /// When it was written.
    week: String,
    /// It's in [`SENT`] already, from an earlier try.
    is_noted: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    choice: Option<Choice>,
    /// Up to which [`LIST`] you've seen the question. Whoever closes it has said no.
    asked: u32,
    /// The week in which you said yes for the first time.
    started_in: Option<String>,
    /// The last week that has a message.
    last_week: Option<String>,
    has_had_egg: bool,
    /// All of these are since the last message.
    agents: Vec<String>,
    eggs: u32,
    ended_badly: u32,
    /// The version that's running, as long as it runs.
    runs: Option<String>,
    /// On which day a few crashes were already sent, and how many.
    crashes: (i64, u32),
    forbidden_until: Option<i64>,
    waiting: Vec<Waiting>,
}

pub struct Counts {
    home: PathBuf,
    kept: Kept,
    /// `DO_NOT_TRACK` is set here.
    is_forbidden: bool,
    /// Those that are on their way right now.
    on_the_way: HashSet<String>,
    /// Until when nobody tries again, and how long this pause is. A new start tries at once.
    pause: Option<(Instant, Duration)>,
}

/// `today` always counts the days from January 1, 1970.
impl Counts {
    /// Only one program may do this at a time.
    pub fn open(home: &Path, is_forbidden: bool, today: i64) -> Self {
        let kept = fs::read(home.join(FILE)).ok().and_then(|text| serde_json::from_slice(&text).ok());
        let mut counts = Self {
            home: home.into(),
            kept: kept.unwrap_or_default(),
            is_forbidden,
            on_the_way: HashSet::new(),
            pause: None,
        };
        counts.change(today, |kept, sends| {
            let before = kept.runs.take();
            if !sends {
                return;
            }
            let version = env!("CARGO_PKG_VERSION");
            let crashes = crash::take(home);
            // An installer ends the program without asking it. Then this is another version.
            if crashes.is_empty() && before.is_some_and(|before| before == version) {
                kept.ended_badly = (kept.ended_badly + 1).min(99);
            }
            kept.runs = Some(version.into());
            let already = if kept.crashes.0 == today { kept.crashes.1 } else { 0 };
            let crashes: Vec<_> =
                crashes.into_iter().take((crash::MOST - already.min(crash::MOST)) as usize).collect();
            kept.crashes = (today, already + crashes.len() as u32);
            crashes.into_iter().for_each(|crash| kept.wait(crash, today));
        });
        crash::watch(home, counts.sends(today));
        counts
    }

    pub fn state(&self, today: i64) -> State {
        if self.is_forbidden || self.kept.forbidden_until.is_some_and(|until| today < until) {
            return State::Forbidden;
        }
        match self.kept.choice {
            None => State::Unknown,
            Some(Choice { sends: true, .. }) => State::Sends,
            Some(_) => State::Off,
        }
    }

    fn sends(&self, today: i64) -> bool {
        self.state(today) == State::Sends
    }

    /// Whether you should be asked: you never were, or you said yes to a shorter list.
    pub fn should_ask(&self, today: i64) -> bool {
        let is_open = match self.kept.choice {
            None => true,
            Some(Choice { sends, list }) => sends && list < LIST,
        };
        is_open && self.kept.asked < LIST && self.state(today) != State::Forbidden
    }

    /// You see the question now. If you close it, nobody asks again.
    pub fn asks(&mut self, today: i64) {
        self.change(today, |kept, _| kept.asked = LIST);
    }

    pub fn choose(&mut self, sends: bool, is_connected: bool, ai: Ai, today: i64) {
        self.pause = None;
        self.change(today, |kept, _| {
            kept.choice = Some(Choice { sends, list: LIST });
            kept.asked = LIST;
        });
        self.change(today, |kept, sends| {
            if !sends {
                return;
            }
            kept.runs = Some(env!("CARGO_PKG_VERSION").into());
            if kept.started_in.is_none() {
                let now = week::of(today);
                (kept.started_in, kept.last_week) = (Some(now.clone()), Some(now));
                kept.wait(Message::new(What::Started { connected: is_connected, ai }), today);
            }
        });
        crash::watch(&self.home, self.sends(today));
    }

    /// An agent works, whatever it does. The first time in a new week, that's a message.
    pub fn worked(&mut self, agent: &str, ai: Ai, today: i64) {
        // Whoever connects to us can write anything there.
        let Some(agent) = AGENTS.into_iter().find(|known| *known == agent) else { return };
        self.change(today, |kept, sends| {
            if !sends {
                return;
            }
            if !kept.agents.iter().any(|known| known == agent) {
                kept.agents.push(agent.into());
            }
            let now = week::of(today);
            // Somebody can also set the clock back.
            if let Some(started_in) = kept.started_in.clone()
                && kept.last_week.as_ref().is_none_or(|last| *last < now)
            {
                kept.last_week = Some(now);
                let agents = std::mem::take(&mut kept.agents);
                let eggs = std::mem::take(&mut kept.eggs).into();
                let ended_badly = std::mem::take(&mut kept.ended_badly);
                kept.wait(Message::new(What::Week { started_in, agents, eggs, ended_badly, ai }), today);
            }
        });
    }

    /// An egg hatched, and not only your first one, which you chose.
    pub fn hatched(&mut self, today: i64) {
        self.change(today, |kept, sends| {
            if !sends {
                return;
            }
            kept.eggs = kept.eggs.saturating_add(1);
            if !std::mem::replace(&mut kept.has_had_egg, true) {
                kept.wait(Message::new(What::FirstEgg), today);
            }
        });
    }

    /// An agent runs where `DO_NOT_TRACK` is set.
    pub fn do_not_track(&mut self, today: i64) {
        self.change(today, |kept, _| kept.forbidden_until = Some(today + REMEMBERS));
        crash::watch(&self.home, false);
    }

    /// It ends as it should.
    pub fn stops(&mut self, today: i64) {
        self.change(today, |kept, _| kept.runs = None);
    }

    /// What should go out now: its number, and the text for [`crate::send`]. First, each one is written into the file
    /// that you can look into. If that doesn't work, it isn't sent.
    pub fn take(&mut self, today: i64) -> Vec<(String, String)> {
        self.take_at(today, Instant::now())
    }

    fn take_at(&mut self, today: i64, now: Instant) -> Vec<(String, String)> {
        if !self.sends(today) || self.pause.is_some_and(|(until, _)| now < until) {
            return Vec::new();
        }
        let list = self.kept.choice.map_or(0, |choice| choice.list);
        let this_week = week::of(today);
        let (mut ready, home, on_the_way) = (Vec::new(), self.home.clone(), self.on_the_way.clone());
        self.change(today, |kept, _| {
            // A week that's over isn't sent later: it would count for the wrong one.
            let is_over = |w: &Waiting| {
                w.week != this_week && matches!(w.message.what, What::Week { .. } | What::Started { .. })
            };
            kept.waiting.retain(|w| !is_over(w) && w.message.body(list).is_some());
            for waiting in kept.waiting.iter_mut().filter(|w| !on_the_way.contains(&w.message.once)) {
                let Some(body) = waiting.message.body(list) else { continue };
                waiting.is_noted = waiting.is_noted || note(&home, &body).is_ok();
                if waiting.is_noted {
                    ready.push((waiting.message.once.clone(), body));
                }
            }
        });
        self.on_the_way.extend(ready.iter().map(|(once, _)| once.clone()));
        ready
    }

    /// What came of the message with this number.
    pub fn answered(&mut self, once: &str, answer: Answer, today: i64) {
        self.answered_at(once, answer, today, Instant::now());
    }

    fn answered_at(&mut self, once: &str, answer: Answer, today: i64, now: Instant) {
        self.on_the_way.remove(once);
        if answer != Answer::Later {
            self.pause = None;
            self.change(today, |kept, _| kept.waiting.retain(|w| w.message.once != once));
        } else if self.pause.is_none_or(|(until, _)| until <= now) {
            // The others that didn't arrive together with it don't make it longer.
            let long = self.pause.map_or(PAUSE.0, |(_, long)| (long * 2).min(PAUSE.1));
            self.pause = Some((now + long, long));
        }
    }

    /// Everything that was ever sent. Nothing, if nothing was.
    pub fn sent(&self) -> Option<PathBuf> {
        Some(self.home.join(SENT)).filter(|file| file.is_file())
    }

    /// Changes something and saves it. If it can't be saved, it's forgotten at the next start, and that's fine.
    fn change(&mut self, today: i64, change: impl FnOnce(&mut Kept, bool)) {
        let (before, sends) = (self.kept.clone(), self.sends(today));
        change(&mut self.kept, sends);
        if !self.sends(today) {
            // From here on, nothing is counted, and what still waited is gone.
            let Kept { waiting, agents, eggs, ended_badly, runs, .. } = &mut self.kept;
            waiting.clear();
            agents.clear();
            (*eggs, *ended_badly, *runs) = (0, 0, None);
        }
        if self.kept != before {
            _ = self.save();
        }
    }

    fn save(&self) -> Result<()> {
        fs::create_dir_all(&self.home)?;
        // First a new file, so that a crash never leaves half of one.
        let new = self.home.join(format!("{FILE}.new"));
        fs::write(&new, serde_json::to_vec_pretty(&self.kept)?)?;
        Ok(fs::rename(new, self.home.join(FILE))?)
    }
}

impl Kept {
    fn wait(&mut self, message: Message, today: i64) {
        self.waiting.push(Waiting { message, week: week::of(today), is_noted: false });
        let too_many = self.waiting.len().saturating_sub(MOST);
        self.waiting.drain(..too_many);
    }
}

fn note(home: &Path, body: &str) -> Result<()> {
    let mut file = fs::OpenOptions::new().create(true).append(true).open(home.join(SENT))?;
    Ok(writeln!(file, "{body}")?)
}

/// What each message looks like with your values, for whoever wants to see it first.
pub fn examples(is_connected: bool, ai: Ai, today: i64) -> [(&'static str, String); 3] {
    let week = What::Week {
        started_in: week::of(today),
        agents: vec![AGENTS[0].into()],
        eggs: 4.into(),
        ended_badly: 0,
        ai,
    };
    let (place, part) = ("crates/clankemon/src/game.rs:308".into(), "main".into());
    let reason = "index out of bounds: the len is 3 but the index is 7".into();
    let frames = ["clankemon::game::Game::tick at crates/clankemon/src/game.rs:308"];
    let frames = frames.iter().filter_map(|line| crate::message::Frame::read(line)).collect();
    let crash = What::Crash(crate::message::Crash { place, part, reason, frames });
    [
        ("Now, with your values", What::Started { connected: is_connected, ai }),
        ("Once a week, for example", week),
        ("After a crash, for example", crash),
    ]
    .map(|(title, what)| (title, Message::new(what).pretty(LIST).unwrap_or_default()))
}

#[cfg(test)]
mod tests;
