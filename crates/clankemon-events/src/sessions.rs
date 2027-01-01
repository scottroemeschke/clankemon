//! What each session is doing right now, worked out from the events. No AI and no guessing.

use std::collections::HashMap;

use crate::{
    event::{Activity, Event, Kind, NeedReason, ReadyReason, StuckReason},
    question,
};

/// The order matters: with several sessions, a clankemon shows the highest one.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    NeedsYou {
        reason: NeedReason,
        about: String,
    },
    Stuck {
        reason: StuckReason,
        message: String,
    },
    /// Its turn is over. `asks` means that its last sentence is a question, so it waits for you all the same.
    Ready {
        reason: ReadyReason,
        asks: bool,
    },
    Working {
        activity: Activity,
    },
    Idle,
}

impl State {
    /// The agent does something, or waits for you.
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Working { .. } | Self::NeedsYou { .. })
    }

    pub fn rank(&self) -> u8 {
        match self {
            Self::NeedsYou { .. } => 0,
            Self::Ready { asks: true, .. } => 1,
            Self::Stuck { .. } => 2,
            Self::Ready { .. } => 3,
            Self::Working { .. } => 4,
            Self::Idle => 5,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Session {
    pub id: String,
    pub harness: String,
    /// The folder where it started. It stays the same when the agent moves to another one.
    pub project: String,
    /// Your first message, to tell two sessions of one project apart.
    pub first_message: Option<String>,
    pub state: State,
    /// Since when, in milliseconds since 1970.
    pub since: u64,
    /// The programs it runs in, from the inside out.
    pub processes: Vec<u32>,
    /// The innermost of them that stays. The ones before it only ran for the hook.
    agent: Option<u32>,
    /// How long the last turn took, in milliseconds.
    pub last_turn: u64,
    turn_started: u64,
    last_event: u64,
    /// The tool call that a permission or question is about.
    asked: Option<Asked>,
}

#[derive(Clone, Debug)]
struct Asked {
    at: u64,
    helper: Option<String>,
    about: String,
}

/// Hooks run at the same time, so one about a tool can arrive just after the one that ends the turn.
const LATE: u64 = 1500;
/// After this time, everything that only ran for a hook has ended.
const HOOK_IS_OVER: u64 = 5000;
/// How long a session that crashed is still there, if you don't say that you've seen it.
const CRASHED: u64 = 10 * 60_000;

/// How long a session counts as running when we can't see its program.
const UNKNOWN: u64 = 30 * 60_000;

#[derive(Default)]
pub struct Sessions {
    all: HashMap<String, Session>,
}

impl Sessions {
    /// Takes in an event. Says if anything changed.
    pub fn apply(&mut self, event: &Event) -> bool {
        if matches!(event.kind, Kind::Unknown) {
            return false;
        }
        if matches!(event.kind, Kind::SessionEnd { .. }) {
            return self.all.remove(&event.session).is_some();
        }
        // A session that already ran before we started is as good as a new one.
        let is_new = !self.all.contains_key(&event.session);
        let session = self.all.entry(event.session.clone()).or_insert_with(|| Session {
            id: event.session.clone(),
            harness: event.harness.clone(),
            project: event.project.clone(),
            first_message: None,
            state: State::Idle,
            since: event.at,
            processes: Vec::new(),
            agent: None,
            last_turn: 0,
            turn_started: event.at,
            last_event: event.at,
            asked: None,
        });
        session.apply(event) || is_new
    }

    /// When you close a terminal, its agent can't say goodbye, and neither when it crashes. So this looks for those
    /// that don't run anymore, and says it for them. If it was working and its terminal is still there, it crashed.
    /// Give the events to everybody who wants to know. Ask now and then.
    pub fn ended(&mut self, is_running: impl Fn(u32) -> bool, now: u64) -> Vec<Event> {
        let mut ended = Vec::new();
        for s in self.all.values_mut() {
            match s.agent {
                Some(agent) if !is_running(agent) => {
                    let mut around = s.processes.iter().skip_while(|p| **p != agent).skip(1);
                    let kind = match s.state {
                        // You should have a chance to notice it.
                        _ if s.has_crashed() && now < s.since + CRASHED => continue,
                        State::Working { .. } if around.next().is_some_and(|p| is_running(*p)) => {
                            Kind::ErrorOccurred { reason: StuckReason::Crashed, message: String::new() }
                        }
                        _ => Kind::SessionEnd { why: "it doesn't run anymore".into() },
                    };
                    ended.push(Event {
                        at: now,
                        harness: s.harness.clone(),
                        session: s.id.clone(),
                        project: s.project.clone(),
                        helper: None,
                        processes: Vec::new(),
                        kind,
                    });
                }
                None if now > s.last_event + HOOK_IS_OVER => {
                    s.agent = s.processes.iter().copied().find(|p| is_running(*p));
                }
                _ => {}
            }
        }
        ended
    }

    /// All sessions, the most important ones first. Among equals, the one that has waited longest.
    pub fn list(&self) -> Vec<&Session> {
        let mut list: Vec<_> = self.all.values().collect();
        list.sort_by_key(|s| (s.state.rank(), s.since));
        list
    }
}

impl Session {
    pub fn last_event(&self) -> u64 {
        self.last_event
    }

    /// Whether its agent still runs. Of some we can't know that, and those count for a while after their last event.
    /// One that crashed doesn't, although it's still in the list.
    pub fn is_running(&self, now: u64) -> bool {
        !self.has_crashed() && (self.agent.is_some() || now < self.last_event + UNKNOWN)
    }

    fn has_crashed(&self) -> bool {
        matches!(self.state, State::Stuck { reason: StuckReason::Crashed, .. })
    }

    fn apply(&mut self, event: &Event) -> bool {
        self.last_event = self.last_event.max(event.at);
        if !event.processes.is_empty() {
            self.processes = event.processes.clone();
            self.agent = None;
        }
        let by_helper = event.helper.is_some();
        let next = match &event.kind {
            // It can arrive just after the message that you started the session with.
            Kind::SessionStart { .. } if self.just_started_working(event.at) => return false,
            Kind::SessionStart { .. } => State::Idle,
            Kind::UserInput { text } => {
                self.first_message.get_or_insert_with(|| text.clone());
                self.turn_started = event.at;
                State::Working { activity: Activity::Thinking }
            }
            Kind::TaskComplete { reason, answer } => {
                self.last_turn = event.at.saturating_sub(self.turn_started);
                State::Ready { reason: *reason, asks: question::is_last(answer) }
            }
            Kind::ErrorOccurred { reason, message } => {
                State::Stuck { reason: *reason, message: message.clone() }
            }
            Kind::InputRequired { reason, about } => {
                self.asked = Some(Asked { at: event.at, helper: event.helper.clone(), about: about.clone() });
                let state = State::NeedsYou { reason: *reason, about: about.clone() };
                return self.set(state, event.at);
            }
            Kind::InputReceived => {
                if self.asked.is_none() {
                    return false;
                }
                State::Working { activity: Activity::Thinking }
            }
            Kind::SessionSeen => match self.state {
                State::Ready { .. } | State::Stuck { .. } => State::Idle,
                _ => return false,
            },
            Kind::ToolStarted { activity, .. } => {
                if self.is_late(event.at) || !self.asked_is_over(event, None) {
                    return false;
                }
                // What a helper does is the helper's work. The agent itself waits for it.
                State::Working { activity: if by_helper { Activity::Helper } else { *activity } }
            }
            Kind::ToolCompleted { summary, .. } => {
                if self.is_late(event.at) || !self.asked_is_over(event, Some(summary)) {
                    return false;
                }
                State::Working { activity: if by_helper { Activity::Helper } else { Activity::Thinking } }
            }
            Kind::Compacting => {
                if self.asked.is_some() {
                    return false;
                }
                State::Working { activity: Activity::Compacting }
            }
            // The tool call that starts a helper already says all of this.
            Kind::HelperStarted { .. } | Kind::HelperEnded { .. } => return false,
            Kind::SessionEnd { .. } | Kind::TokensUsed { .. } | Kind::SessionNamed { .. } | Kind::Unknown => {
                return false;
            }
        };
        self.asked = None;
        self.set(next, event.at)
    }

    fn set(&mut self, state: State, at: u64) -> bool {
        if self.state == state {
            return false;
        }
        // "Working for 5 minutes" is more useful than "reading for 2 seconds".
        let goes_on = matches!((&self.state, &state), (State::Working { .. }, State::Working { .. }));
        if !goes_on {
            self.since = at;
        }
        self.state = state;
        true
    }

    fn just_started_working(&self, at: u64) -> bool {
        matches!(self.state, State::Working { .. }) && at < self.turn_started + LATE
    }

    fn is_late(&self, at: u64) -> bool {
        matches!(self.state, State::Ready { .. } | State::Stuck { .. }) && at < self.since + LATE
    }

    /// Claude Code doesn't tell us that you answered. We see it from what happens next.
    fn asked_is_over(&self, event: &Event, finished: Option<&str>) -> bool {
        let Some(asked) = &self.asked else { return true };
        if asked.helper != event.helper {
            return false;
        }
        match finished {
            // Another tool that ran at the same time can finish while this one still waits for you.
            Some(summary) => summary == asked.about,
            // Tools that start together do so at once. A later one means that the agent went on.
            None => event.at > asked.at + LATE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(at: u64, kind: Kind) -> Event {
        Event {
            at,
            harness: "test".into(),
            session: "a".into(),
            project: "/p".into(),
            helper: None,
            processes: vec![],
            kind,
        }
    }
    fn say(at: u64) -> Event {
        event(at, Kind::UserInput { text: format!("message {at}") })
    }
    fn start(at: u64, summary: &str) -> Event {
        let activity = Activity::RunningCommand;
        event(at, Kind::ToolStarted { tool: "Bash".into(), activity, summary: summary.into() })
    }
    fn end(at: u64, summary: &str) -> Event {
        event(
            at,
            Kind::ToolCompleted {
                tool: "Bash".into(),
                summary: summary.into(),
                output: String::new(),
                failure: None,
                took_ms: None,
            },
        )
    }
    fn ask(at: u64, about: &str) -> Event {
        event(at, Kind::InputRequired { reason: NeedReason::Permission, about: about.into() })
    }
    fn done(at: u64) -> Event {
        event(at, Kind::TaskComplete { reason: ReadyReason::Finished, answer: String::new() })
    }
    fn after(events: &[Event]) -> State {
        let mut sessions = Sessions::default();
        for e in events {
            sessions.apply(e);
        }
        sessions.list()[0].state.clone()
    }
    fn needs_you(state: &State) -> bool {
        matches!(state, State::NeedsYou { .. })
    }

    #[test]
    fn a_normal_turn() {
        assert_eq!(after(&[say(1)]), State::Working { activity: Activity::Thinking });
        assert_eq!(after(&[say(1), start(2, "ls")]), State::Working { activity: Activity::RunningCommand });
        assert_eq!(
            after(&[say(1), start(2, "ls"), end(3, "ls"), done(4)]),
            State::Ready { reason: ReadyReason::Finished, asks: false }
        );
    }

    #[test]
    fn a_session_that_starts_with_a_message_is_working() {
        let start = |at| event(at, Kind::SessionStart { resumed: false });
        assert!(matches!(after(&[start(1000), say(1000)]), State::Working { .. }));
        assert!(matches!(after(&[say(1000), start(1001)]), State::Working { .. }));
        // Much later, it's you who started again.
        assert_eq!(after(&[say(1000), start(60_000)]), State::Idle);
    }

    #[test]
    fn a_permission_stays_until_that_command_is_done() {
        let asked = [say(1), start(10_000, "rm x"), ask(10_010, "rm x")];
        assert!(needs_you(&after(&asked)));
        let other_one_finishes = [&asked[..], &[start(10_020, "ls"), end(11_000, "ls")]].concat();
        assert!(needs_you(&after(&other_one_finishes)));
        let answered = [&asked[..], &[end(15_000, "rm x")]].concat();
        assert!(!needs_you(&after(&answered)));
    }

    #[test]
    fn a_permission_that_you_refused_is_over_when_the_agent_goes_on() {
        assert!(!needs_you(&after(&[start(1, "rm x"), ask(2, "rm x"), start(20_000, "ls")])));
    }

    #[test]
    fn a_helper_doesnt_hide_that_the_agent_waits_for_you() {
        let mut other = start(60_000, "ls");
        other.helper = Some("h1".into());
        assert!(needs_you(&after(&[ask(1, "rm x"), other])));
    }

    #[test]
    fn a_late_hook_doesnt_wake_up_a_finished_turn() {
        assert_eq!(
            after(&[say(1), done(5000), end(4990, "ls")]),
            State::Ready { reason: ReadyReason::Finished, asks: false }
        );
        assert_eq!(
            after(&[say(1), done(5000), end(5200, "ls")]),
            State::Ready { reason: ReadyReason::Finished, asks: false }
        );
        // But a background task can wake the agent up again.
        assert!(matches!(after(&[say(1), done(5000), start(60_000, "ls")]), State::Working { .. }));
    }

    #[test]
    fn a_turn_that_ends_with_a_question_asks_until_you_looked_or_answered() {
        let asks = |at| {
            let answer = "It works now.\n\nShould I push it?".into();
            event(at, Kind::TaskComplete { reason: ReadyReason::Finished, answer })
        };
        let is_asking = State::Ready { reason: ReadyReason::Finished, asks: true };
        assert_eq!(after(&[say(1), asks(5000)]), is_asking);
        // A late hook from before the end changes nothing.
        assert_eq!(after(&[say(1), asks(5000), end(5200, "ls")]), is_asking);
        assert_eq!(after(&[say(1), asks(5000), event(9000, Kind::SessionSeen)]), State::Idle);
        assert!(matches!(after(&[say(1), asks(5000), say(9000)]), State::Working { .. }));
    }

    #[test]
    fn ready_stays_until_you_looked() {
        assert_eq!(after(&[say(1), done(5000), event(9000, Kind::SessionSeen)]), State::Idle);
        assert!(needs_you(&after(&[ask(1, "rm x"), event(2, Kind::SessionSeen)])));
    }

    #[test]
    fn working_counts_from_the_start_of_the_turn() {
        let mut sessions = Sessions::default();
        for e in [say(1000), start(2000, "ls"), end(3000, "ls"), start(4000, "ls")] {
            sessions.apply(&e);
        }
        assert_eq!(sessions.list()[0].since, 1000);
    }

    #[test]
    fn what_needs_you_comes_first_and_then_what_waited_longest() {
        let mut sessions = Sessions::default();
        for (id, e) in
            [("working", say(1)), ("new", ask(900, "x")), ("ready", done(2)), ("old", ask(100, "x"))]
        {
            sessions.apply(&Event { session: id.into(), ..e });
        }
        let order: Vec<_> = sessions.list().iter().map(|s| s.id.as_str()).collect();
        assert_eq!(order, ["old", "new", "ready", "working"]);
    }

    #[test]
    fn a_closed_terminal_ends_its_session() {
        let mut sessions = Sessions::default();
        let asks = Kind::InputRequired { reason: NeedReason::Permission, about: "Bash: rm".into() };
        // 1 and 2 only ran for the hook, 3 is the agent, and 4 is a terminal with other tabs.
        sessions.apply(&Event { processes: vec![1, 2, 3, 4], ..event(0, asks) });
        assert!(sessions.ended(|p| p >= 2, 1000).is_empty(), "it's too early to know who stays");
        assert!(sessions.ended(|p| p >= 3, 6000).is_empty());
        assert!(sessions.ended(|p| p >= 3, 9000).is_empty(), "it still waits for you");
        let ended = sessions.ended(|p| p >= 4, 12_000);
        assert_eq!(ended.len(), 1);
        assert!(sessions.apply(&ended[0]) && sessions.list().is_empty());

        // Without any known programs, such as on Linux, it stays.
        sessions.apply(&event(20_000, Kind::UserInput { text: "Hi".into() }));
        for now in [30_000, 40_000] {
            assert!(sessions.ended(|_| false, now).is_empty());
        }
    }

    #[test]
    fn an_agent_that_crashes_is_stuck_until_you_have_seen_it() {
        let mut sessions = Sessions::default();
        // 3 is the agent, and 4 its terminal.
        sessions.apply(&Event { processes: vec![2, 3, 4], ..say(0) });
        assert!(sessions.ended(|p| p >= 3, 6000).is_empty());
        assert!(sessions.list()[0].is_running(8000));
        let crashed = sessions.ended(|p| p >= 4, 9000);
        assert!(sessions.apply(&crashed[0]));
        assert!(matches!(sessions.list()[0].state, State::Stuck { reason: StuckReason::Crashed, .. }));
        assert!(!sessions.list()[0].is_running(9000), "you still see it, but it doesn't run");
        assert!(sessions.ended(|p| p >= 4, 20_000).is_empty(), "it's only said once");
        sessions.apply(&event(21_000, Kind::SessionSeen));
        let ended = sessions.ended(|p| p >= 4, 24_000);
        assert!(sessions.apply(&ended[0]) && sessions.list().is_empty());
        // Without its terminal, you closed it yourself.
        sessions.apply(&Event { processes: vec![2, 3, 4], ..say(30_000) });
        assert!(sessions.ended(|p| p >= 3, 40_000).is_empty());
        assert!(matches!(sessions.ended(|_| false, 44_000)[0].kind, Kind::SessionEnd { .. }));
    }

    #[test]
    fn it_keeps_the_first_project_and_message_and_forgets_ended_sessions() {
        let mut sessions = Sessions::default();
        sessions.apply(&say(1));
        sessions.apply(&Event { project: "/other".into(), ..say(2) });
        let s = sessions.list()[0];
        assert_eq!((s.project.as_str(), s.first_message.as_deref()), ("/p", Some("message 1")));
        assert!(sessions.apply(&event(3, Kind::SessionEnd { why: "exit".into() })));
        assert!(sessions.list().is_empty());
    }
}
