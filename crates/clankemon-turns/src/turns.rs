//! Collects everything that happened in one turn, from your message to the agent's last answer. What
//! the AI model is asked is about a whole turn.

use std::collections::{HashMap, VecDeque};

use clankemon_events::{Event, Kind, event::ReadyReason};

/// More steps than this don't help, and only cost money.
const STEPS: usize = 60;
/// How many finished turns can wait, for example while the internet is down.
const WAITING: usize = 20;
const TRIES: u8 = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    pub project: String,
    pub session: String,
    /// What the harness calls the session, if it says that.
    pub title: Option<String>,
    /// The first message of the session, so that "are we still on it?" can be answered.
    pub started_with: String,
    pub user: Vec<String>,
    pub steps: Vec<Step>,
    pub answer: String,
    tries: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub text: String,
    /// It only touched files here. These are the first to go when there are too many.
    is_small: bool,
}

#[derive(Default)]
pub struct Turns {
    going_on: HashMap<String, Turn>,
    finished: VecDeque<Turn>,
}

impl Turns {
    pub fn apply(&mut self, event: &Event) {
        if matches!(event.kind, Kind::SessionEnd { .. }) {
            self.finish(&event.session, String::new());
            self.going_on.remove(&event.session);
            return;
        }
        let turn = self.going_on.entry(event.session.clone()).or_default();
        turn.project = event.project.clone();
        turn.session = event.session.clone();
        match &event.kind {
            Kind::SessionNamed { title } => turn.title = Some(title.clone()),
            Kind::UserInput { text } => {
                if turn.started_with.is_empty() {
                    turn.started_with = text.clone();
                }
                turn.user.push(text.clone());
            }
            Kind::ToolCompleted { tool, summary, output, failure, .. } => {
                let result = match failure {
                    Some(f) => format!("FAILED: {}", f.message),
                    None if output.is_empty() => "worked".into(),
                    None => format!("worked: {output}"),
                };
                let is_small =
                    ["Read", "Edit", "MultiEdit", "Write", "Glob", "Grep", "LS"].contains(&tool.as_str());
                turn.steps.push(Step { text: format!("{tool}: {summary} → {result}"), is_small });
                if turn.steps.len() > STEPS {
                    let first = turn.steps.iter().position(|s| s.is_small).unwrap_or(0);
                    turn.steps.remove(first);
                }
            }
            // A helper that is done doesn't end the turn.
            Kind::TaskComplete { reason, answer } if event.helper.is_none() => {
                let answer = match reason {
                    ReadyReason::StoppedByYou => "(The user stopped the agent.)".into(),
                    ReadyReason::Finished => answer.clone(),
                };
                self.finish(&event.session, answer);
            }
            Kind::ErrorOccurred { .. } => self.finish(&event.session, "(It stopped with an error.)".into()),
            _ => {}
        }
    }

    fn finish(&mut self, session: &str, answer: String) {
        let Some(turn) = self.going_on.get_mut(session) else { return };
        let (started_with, title) = (turn.started_with.clone(), turn.title.clone());
        let next = Turn { started_with, title, ..Default::default() };
        let mut done = std::mem::replace(turn, next);
        if done.user.is_empty() && done.steps.is_empty() {
            return;
        }
        done.answer = answer;
        self.finished.push_back(done);
        if self.finished.len() > WAITING {
            self.finished.pop_front();
        }
    }

    pub fn take(&mut self) -> Option<Turn> {
        self.finished.pop_front()
    }

    pub fn has_finished(&self) -> bool {
        !self.finished.is_empty()
    }

    /// Asking about it didn't work, so it's the next one again.
    pub fn try_again(&mut self, mut turn: Turn) {
        turn.tries += 1;
        if turn.tries < TRIES {
            self.finished.push_front(turn);
        }
    }

    pub fn forget_finished(&mut self) {
        self.finished.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(session: &str, helper: Option<&str>, kind: Kind) -> Event {
        Event {
            at: 1,
            harness: "t".into(),
            session: session.into(),
            project: "/p".into(),
            helper: helper.map(Into::into),
            processes: vec![],
            kind,
        }
    }
    fn says(text: &str) -> Kind {
        Kind::UserInput { text: text.into() }
    }
    fn tool(tool: &str, summary: &str) -> Kind {
        let (tool, summary) = (tool.into(), summary.into());
        Kind::ToolCompleted { tool, summary, output: String::new(), failure: None, took_ms: None }
    }
    fn done(answer: &str) -> Kind {
        Kind::TaskComplete { reason: ReadyReason::Finished, answer: answer.into() }
    }

    #[test]
    fn a_turn_goes_from_your_message_to_the_answer() {
        let mut t = Turns::default();
        t.apply(&event("a", None, says("Fix PAY-12")));
        t.apply(&event("b", None, says("hi")));
        t.apply(&event("a", Some("h"), tool("Bash", "gh issue close 12")));
        t.apply(&event("a", Some("h"), done("helper is done")));
        assert_eq!(t.take(), None, "a helper doesn't end the turn");
        t.apply(&event("a", None, done("Closed.")));
        let turn = t.take().unwrap();
        assert_eq!((turn.user.len(), turn.steps.len(), turn.answer.as_str()), (1, 1, "Closed."));
        t.apply(&event("a", None, says("thanks")));
        t.apply(&event("a", None, done("Sure.")));
        let turn = t.take().unwrap();
        assert_eq!((turn.started_with.as_str(), turn.steps.len()), ("Fix PAY-12", 0));
        t.apply(&event("a", None, done("Twice.")));
        assert_eq!(t.take(), None, "nothing happened since");
    }

    #[test]
    fn in_a_long_turn_the_edits_are_left_out_first() {
        let mut t = Turns::default();
        t.apply(&event("a", None, tool("mcp__jira__transition", "PAY-12 to Done")));
        for i in 0..100 {
            t.apply(&event("a", None, tool("Edit", &format!("{i}.ts"))));
        }
        t.apply(&event("a", None, done("")));
        let turn = t.take().unwrap();
        assert_eq!(turn.steps.len(), STEPS);
        assert!(turn.steps[0].text.contains("PAY-12") && turn.steps[1].text.contains("41.ts"));
    }

    #[test]
    fn it_gives_up_after_a_few_tries() {
        let mut t = Turns::default();
        t.apply(&event("a", None, says("x")));
        t.apply(&event("a", None, done("y")));
        for _ in 0..TRIES {
            let turn = t.take().unwrap();
            t.try_again(turn);
        }
        assert_eq!(t.take(), None);
    }
}
