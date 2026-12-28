//! The note about where a creature was found, such as "looking for a bug". It continues "Found while". All of them
//! are ready-made, one for each category. The model only decides if the folder may be seen.

use std::{collections::HashMap, sync::LazyLock};

use clankemon_turns::Turn;

use crate::{
    question::{Answer, Question},
    service::{Problem, Service},
    state::state,
};

static READY: LazyLock<HashMap<String, String>> =
    LazyLock::new(|| toml::from_str(include_str!("../data/ready-notes.toml")).expect("a correct file"));

/// The line for a category that is always true and never says too much.
pub fn ready_made(category: &str) -> &'static str {
    READY.get(category).map_or("working on something", String::as_str)
}

/// From here on, it's delicate. A small model isn't always sure, and a folder too much is worse than one too few.
const CAREFUL: f64 = 0.3;

/// If it would be delicate when somebody else learned what this work was about. Then the name of its folder can
/// give away too much. The second part is the cost in dollars.
pub fn is_delicate(service: &Service, turn: &Turn) -> Result<(bool, f64), Problem> {
    // One question about everything is too much for a small model. The last one is for what the others forgot.
    let questions = [
        Question::yes_no(
            "people",
            "Is this about managing, judging or helping certain people?",
            "Yes. It is about the performance, ratings, reviews, pay, health or behavior of people in a team, \
             about hiring or dismissing somebody, or about the user's own private life.",
            "No. It is about software, texts, designs, data or plans, even when somebody is mentioned in \
             passing.",
        ),
        Question::yes_no(
            "company",
            "Would it harm the company or a customer if this work became known?",
            "Yes. It is about layoffs, a takeover, investors, a contract, money trouble, a legal conflict, or \
             an unhappy customer.",
            "No. It is ordinary work that anybody may know about.",
        ),
        Question::yes_no(
            "security",
            "Is this about a real security problem?",
            "Yes. There is a hole, a leak, an attack, a stolen key, or a report of such findings.",
            "No. Everything else, also building a login or updating a package.",
        ),
        Question::yes_no(
            "delicate",
            "Would it be delicate if colleagues or strangers learned what this work was about?",
            "Yes. It is about a certain person, their health, pay or performance, about layoffs, a deal, a \
             security problem, trouble with a customer, or something else that is meant to stay private.",
            "No. It is ordinary work on software, texts, designs, data or plans, even when somebody is \
             mentioned in passing.",
        ),
    ];
    let (answers, cost) = service.decide(state(turn), &questions)?;
    let is_yes = |answer: &Option<Answer>| matches!(answer, Some(Answer::Yes(likely)) if *likely >= CAREFUL);
    match answers.iter().any(is_yes) {
        true => Ok((true, cost)),
        // Without an answer to one of them, nobody knows.
        false if answers.iter().any(Option::is_none) => Err(Problem::BadAnswer),
        false => Ok((false, cost)),
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[test]
    fn every_category_has_a_note_and_none_is_left_over() {
        #[derive(Deserialize)]
        struct All {
            category: Vec<clankemon_core::Category>,
        }
        let all: All = toml::from_str(include_str!("../../clankemon-core/data/categories.toml")).unwrap();
        assert_eq!((all.category.len(), READY.len()), (49, 49));
        for category in all.category {
            let note = READY.get(&category.id).unwrap_or_else(|| panic!("nothing for {}", category.id));
            let words = note.split_whitespace().count();
            assert!((2..=14).contains(&words) && !note.ends_with('.'), "{note}");
            assert!(note.starts_with(char::is_lowercase), "{note}");
        }
        assert_eq!(ready_made("something-new"), "working on something");
    }
}
