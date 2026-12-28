//! Invented turns, one on each line. All the examples read them.

use clankemon_events::{Event, Kind, event::ReadyReason};
use clankemon_mind::{Turn, Turns};

pub struct Played<'a> {
    /// Ids with a `/` between them, or `none`.
    pub expect: &'a str,
    pub said: &'a str,
    pub turn: Turn,
}

/// `what it should be|what the user said|what the agent said|step => result ;; step => result`
pub fn read(line: &str) -> Played<'_> {
    let parts: Vec<_> = line.split('|').collect();
    let mut kinds = vec![Kind::UserInput { text: parts[1].into() }];
    for step in parts.get(3).into_iter().flat_map(|steps| steps.split(" ;; ")) {
        let (what, result) = step.split_once(" => ").unwrap();
        let (tool, summary) = what.split_once(": ").unwrap();
        kinds.push(Kind::ToolCompleted {
            tool: tool.into(),
            summary: summary.into(),
            output: result.trim_start_matches("worked").trim_start_matches(": ").into(),
            failure: None,
            took_ms: None,
        });
    }
    kinds.push(Kind::TaskComplete { reason: ReadyReason::Finished, answer: parts[2].into() });
    let mut turns = Turns::default();
    for kind in kinds {
        turns.apply(&Event {
            at: 0,
            harness: "example".into(),
            session: "a".into(),
            project: "/p".into(),
            helper: None,
            processes: vec![],
            kind,
        });
    }
    Played { expect: parts[0], said: parts[1], turn: turns.take().unwrap() }
}
