//! What a turn was about: one of the 49 categories, or nothing.

use clankemon_core::Category;
use clankemon_turns::Turn;

use crate::{
    question::{Answer, Question},
    service::{Problem, Service},
    state::state,
};

/// The words are tested, see `examples/sort.rs`. Longer meanings for the categories looked better with Clef Flash at
/// first, but not with turns that it hadn't seen.
const WORK: &str = "What kind of work did the user get done in this turn? Pick the closest. How to decide: \
    Something is wrong with your own code: Bugs. The tool itself is broken: that tool's category. Incidents only \
    if real users are affected now, or it's a look back. Only wanting to know how existing code works: \
    Understanding code. One clear kind of software: that kind, and not New features.";
const DONE: &str = "Was something done or decided in this turn?";
const YES: &str = "Yes. The agent made, changed, fixed, found out, explained, wrote, planned or decided something \
    about the user's work, or answered a question about software. Also when the user only said ok or continue, and \
    the agent then did something.";
const NO: &str = "No. It is only small talk, thanks, praise or a goodbye, or a question about the agent itself or \
    about where they stopped. Or the agent only asked back, only said what it will do, was stopped, or could not \
    do it. Repeating what was done earlier is not enough.";

#[derive(Clone, Debug, PartialEq)]
pub struct Sorted {
    /// The id of a category. Without one, the turn finds nothing.
    pub category: Option<String>,
    /// It was only small talk, or it had no result.
    pub nothing_done: bool,
    /// How likely it is that something was done, from 0 to 1.
    pub likely_done: f64,
    pub dollars: f64,
}

/// The first is about the kind of work, and the second if something got done. Clef Flash is right a bit more often in
/// this order.
fn questions(categories: &[Category]) -> [Question<'_>; 2] {
    let list = categories.iter().map(|c| (c.name.as_str(), c.meaning.as_str())).collect();
    [Question::one_of("work", WORK, list), Question::yes_no("done", DONE, YES, NO)]
}

pub fn sort(service: &Service, turn: &Turn, categories: &[Category]) -> Result<Sorted, Problem> {
    let (answers, dollars) = service.decide(state(turn), &questions(categories))?;
    let (likely_done, work) = match (answers[1], answers[0]) {
        (None, None) => return Err(Problem::BadAnswer),
        (Some(Answer::Yes(likely)), work) => (likely, work),
        // Whoever only names a category means that something was done.
        (_, Some(Answer::Number(at))) => (1.0, Some(Answer::Number(at))),
        (_, work) => (0.0, work),
    };
    let nothing_done = likely_done < 0.5 || work == Some(Answer::None);
    let category = match work {
        Some(Answer::Number(at)) if !nothing_done => categories.get(at).map(|c| c.id.clone()),
        _ => None,
    };
    Ok(Sorted { category, nothing_done, likely_done, dollars })
}

/// How likely each category is, by its name and with the strongest first, and the cost in dollars. Only a model that
/// decides says that. The website shows it.
pub fn likely(
    service: &Service,
    turn: &Turn,
    categories: &[Category],
) -> Result<(Vec<(String, f64)>, f64), Problem> {
    let (answers, dollars) = service.ask_to_decide(&state(turn), &questions(categories))?;
    let all = answers["work"]["probabilities"].as_object().ok_or(Problem::BadAnswer)?;
    let mut all: Vec<_> = all.iter().filter_map(|(name, how)| Some((name.clone(), how.as_f64()?))).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    Ok((all, dollars))
}
