//! What a model gets to know about a turn.

use clankemon_turns::{Turn, secrets};

const LONGEST: usize = 2_000;
const MESSAGES: usize = 5;
const STEPS: usize = 12;
const LONGEST_STEP: usize = 200;
/// A shorter answer, such as "Done.", doesn't say what was done. Then the steps have to.
const SAYS_ENOUGH: usize = 40;

pub(crate) fn user(turn: &Turn) -> Vec<String> {
    let from = turn.user.len().saturating_sub(MESSAGES);
    turn.user[from..].iter().map(|text| shorten(text, LONGEST)).collect()
}

pub(crate) fn agent(turn: &Turn) -> String {
    shorten(&turn.answer, LONGEST)
}

/// As plain text. Clef Flash is much surer about it than about the same as JSON.
pub(crate) fn state(turn: &Turn) -> String {
    let mut parts: Vec<_> = user(turn).iter().map(|text| format!("The user: {text}")).collect();
    parts.push(format!("The agent, at the end: {}", agent(turn)));
    let was_stopped = turn.answer.starts_with('(');
    if !turn.steps.is_empty() && (was_stopped || turn.answer.chars().count() < SAYS_ENOUGH) {
        let from = turn.steps.len().saturating_sub(STEPS);
        let steps: Vec<_> = turn.steps[from..].iter().map(|s| shorten(&s.text, LONGEST_STEP)).collect();
        parts.push(format!("What the agent did, oldest first:\n{}", steps.join("\n")));
    }
    parts.join("\n\n")
}

/// Much shorter, for when there are many of them.
pub(crate) fn short_state(turn: &Turn) -> String {
    let asked: Vec<_> = turn.user.iter().rev().take(2).rev().map(|text| shorten(text, 300)).collect();
    format!("Asked: {}\nResult: {}", asked.join(" / "), shorten(&turn.answer, 400))
}

/// Keeps the start and the end, because long messages often have a log in the middle. Secrets go first:
/// half of a key wouldn't be recognized anymore.
fn shorten(text: &str, longest: usize) -> String {
    let text = secrets::remove(text.trim());
    let count = text.chars().count();
    if count <= longest {
        return text;
    }
    let (start, end) = (longest * 2 / 3, longest / 3);
    let first: String = text.chars().take(start).collect();
    let last: String = text.chars().skip(count - end).collect();
    format!("{first} [...] {last}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_message_keeps_its_start_and_its_end_but_no_key() {
        let key = "sk-proj-abcdefghij1234567890";
        let text = format!("why? {} {key} {} fix it", "log ".repeat(330), "log ".repeat(900));
        let short = shorten(&text, LONGEST);
        assert!(short.starts_with("why?") && short.ends_with("fix it") && short.chars().count() < 2_010);
        assert!(!short.contains("sk-proj"), "{short}");
    }
}
