//! What counts as work, from the events of your sessions: a message from you, a finished turn, a break.

use std::collections::HashMap;

use clankemon_events::{Event, Kind, event::ReadyReason};
use clankemon_mind::{Turn, Turns};

const MINUTE: u64 = 60_000;
/// No message from you for this long is a break. Anything longer than the second one is the end of a day.
const BREAK: std::ops::Range<u64> = 15 * MINUTE..4 * 60 * MINUTE;
/// After this many failed commands, a solution is worth more.
const STUBBORN: u32 = 3;

#[derive(Debug, PartialEq)]
pub enum Happened {
    /// You sent a message.
    Message,
    /// You're back after a break.
    Break,
    /// Your agent is done with what you asked for.
    Finished(Box<Done>),
}

#[derive(Debug, PartialEq)]
pub struct Done {
    pub turn: Turn,
    pub was_stubborn: bool,
    pub closed_ticket: bool,
}

#[derive(Default)]
pub struct Work {
    turns: Turns,
    last_message: Option<u64>,
    /// How many commands failed in a row, and if it worked after that. For each session.
    tries: HashMap<String, (u32, bool)>,
}

impl Work {
    pub fn apply(&mut self, event: &Event) -> Vec<Happened> {
        let mut happened = Vec::new();
        match &event.kind {
            Kind::UserInput { .. } => {
                let gap = self.last_message.replace(event.at).map(|last| event.at.saturating_sub(last));
                if gap.is_some_and(|gap| BREAK.contains(&gap)) {
                    happened.push(Happened::Break);
                }
                happened.push(Happened::Message);
            }
            // Only commands. When a file can't be read, that's not a stubborn problem.
            Kind::ToolCompleted { tool, failure, .. } if tool == "Bash" => {
                let (failed, solved) = self.tries.entry(event.session.clone()).or_default();
                match failure {
                    Some(_) => (*failed, *solved) = (*failed + 1, false),
                    None => {
                        *solved |= *failed >= STUBBORN;
                        *failed = 0;
                    }
                }
            }
            _ => {}
        }
        self.turns.apply(event);
        while let Some(turn) = self.turns.take() {
            let solved = self.tries.get_mut(&event.session).is_some_and(|t| std::mem::take(&mut t.1));
            // One that broke off or that you stopped isn't finished.
            if !matches!(event.kind, Kind::TaskComplete { reason: ReadyReason::Finished, .. }) {
                continue;
            }
            let closed_ticket = turn.steps.iter().any(|s| closes_a_ticket(&s.text));
            happened.push(Happened::Finished(Box::new(Done { turn, was_stubborn: solved, closed_ticket })));
        }
        if matches!(event.kind, Kind::SessionEnd { .. }) {
            self.tries.remove(&event.session);
        }
        happened
    }
}

/// From a step such as `Bash: gh issue close 12 → worked`.
fn closes_a_ticket(step: &str) -> bool {
    let step = step.to_lowercase();
    if step.contains("→ failed") {
        return false;
    }
    let says = |words: &[&str]| words.iter().all(|w| step.contains(w));
    if step.starts_with("bash:") {
        let commits = says(&["git commit"]) || says(&["gh pr"]);
        return says(&["gh issue close"])
            || says(&["glab issue close"])
            || commits && names_a_closed_one(&step);
    }
    let tracker = ["linear", "jira", "atlassian", "asana", "github"].iter().any(|t| step.contains(t));
    let done = ["done", "closed", "completed", "resolved"].iter().any(|d| step.contains(d));
    step.starts_with("mcp__")
        && tracker
        && done
        && ["update", "transition", "close"].iter().any(|u| step.contains(u))
}

/// "fixes #41", as GitHub and GitLab understand it.
fn names_a_closed_one(text: &str) -> bool {
    let words: Vec<_> =
        text.split(|c: char| !c.is_alphanumeric() && c != '#').filter(|w| !w.is_empty()).collect();
    let closes = ["close", "closes", "closed", "fix", "fixes", "fixed", "resolve", "resolves", "resolved"];
    words.windows(2).any(|w| closes.contains(&w[0]) && w[1].len() > 1 && w[1].starts_with('#'))
}

#[cfg(test)]
mod tests {
    use clankemon_events::event::{Failure, FailureReason};

    use super::*;

    fn then(work: &mut Work, minute: u64, kind: Kind) -> Vec<Happened> {
        work.apply(&Event {
            at: minute * MINUTE,
            harness: "test".into(),
            session: "a".into(),
            project: "/p".into(),
            helper: None,
            processes: vec![],
            kind,
        })
    }
    fn say() -> Kind {
        Kind::UserInput { text: "do it".into() }
    }
    fn done() -> Kind {
        Kind::TaskComplete { reason: ReadyReason::Finished, answer: "Done.".into() }
    }
    fn ran(what: &str, worked: bool) -> Kind {
        let failure =
            (!worked).then(|| Failure { reason: FailureReason::CommandFailed, message: "no".into() });
        Kind::ToolCompleted {
            tool: "Bash".into(),
            summary: what.into(),
            output: String::new(),
            failure,
            took_ms: None,
        }
    }
    fn finished(happened: Vec<Happened>) -> (bool, bool) {
        match &happened[..] {
            [Happened::Finished(done)] => (done.was_stubborn, done.closed_ticket),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_break_is_neither_a_minute_nor_a_night() {
        let mut w = Work::default();
        assert_eq!(then(&mut w, 0, say()), [Happened::Message]);
        assert_eq!(then(&mut w, 10, say()), [Happened::Message]);
        assert_eq!(then(&mut w, 30, say()), [Happened::Break, Happened::Message]);
        assert_eq!(then(&mut w, 900, say()), [Happened::Message]);
    }

    #[test]
    fn three_failures_and_then_a_success_are_stubborn() {
        let mut w = Work::default();
        then(&mut w, 0, say());
        for worked in [false, false, false] {
            then(&mut w, 1, ran("just test", worked));
        }
        assert_eq!(finished(then(&mut w, 2, done())), (false, false), "it isn't solved yet");
        then(&mut w, 3, say());
        then(&mut w, 3, ran("just test", true));
        assert_eq!(finished(then(&mut w, 4, done())), (true, false), "a later turn solved it");
        then(&mut w, 5, say());
        assert_eq!(finished(then(&mut w, 6, done())), (false, false), "only once");
    }

    #[test]
    fn what_you_stopped_isnt_finished() {
        let mut w = Work::default();
        then(&mut w, 0, say());
        let stopped = Kind::TaskComplete { reason: ReadyReason::StoppedByYou, answer: String::new() };
        assert_eq!(then(&mut w, 1, stopped), []);
    }

    #[test]
    fn it_sees_when_a_ticket_is_closed() {
        for step in [
            "Bash: gh issue close 12 → worked",
            "Bash: git commit -m \"Fix login (fixes #41)\" → worked",
            "mcp__linear__update_issue: ENG-4 state Done → worked",
        ] {
            assert!(closes_a_ticket(step), "{step}");
        }
        for step in [
            "Bash: gh issue view 12 → worked",
            "Bash: gh issue close 12 → FAILED: no such issue",
            "Bash: git commit -m \"Prefix #4 is gone\" → worked: done",
            "mcp__linear__get_issue: ENG-4 → worked: Done",
        ] {
            assert!(!closes_a_ticket(step), "{step}");
        }
    }
}
