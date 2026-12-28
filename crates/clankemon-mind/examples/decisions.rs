//! Has our model sort the messages in `site/build/decisions.json`, which the website shows, and writes its answers
//! into the same file. Run it with `site/build/decisions.sh`. It costs about a cent.
//!
//! It only gets the message, because that's all that the website shows. In the program, it also gets the agent's answer.
//! With `new`, it only asks about those without answers. It never changes a number to make a message fit: it says which
//! ones don't, and somebody writes a better message.

use clankemon_core::Category;
use clankemon_mind::{Key, OpenRouter, Service, Turn, likely};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct All {
    category: Vec<Category>,
}

#[derive(Deserialize, Serialize)]
struct Decision {
    /// The name of the category that it should be.
    kind: String,
    text: String,
    /// The four strongest, from 0 to 1.
    answers: Vec<(String, f64)>,
}

fn main() {
    let key = std::env::var("OPENROUTER_API_KEY").ok().and_then(|k| Key::new(&k)).expect("a key");
    let service = Service::OpenRouter(OpenRouter { key: Some(key), ..Default::default() });
    let all: All = toml::from_str(include_str!("../../clankemon-core/data/categories.toml")).unwrap();
    let path = std::env::args().nth(1).expect("the file");
    let only_new = std::env::args().nth(2).is_some_and(|a| a == "new");
    let mut decisions: Vec<Decision> =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut dollars = 0.0;
    for it in decisions.iter_mut().filter(|it| !only_new || it.answers.is_empty()) {
        let mut turn = Turn::default();
        turn.user.push(it.text.clone());
        let (answers, cost) = likely(&service, &turn, &all.category).unwrap_or_else(|p| panic!("{p}"));
        dollars += cost;
        it.answers =
            answers.into_iter().take(4).map(|(name, how)| (name, (how * 100.0).round() / 100.0)).collect();
    }
    let lines: Vec<_> =
        decisions.iter().map(|it| format!("  {}", serde_json::to_string(it).unwrap())).collect();
    std::fs::write(&path, format!("[\n{}\n]\n", lines.join(",\n"))).unwrap();
    let wrong: Vec<_> = decisions.iter().filter(|it| it.answers[0].0 != it.kind).collect();
    for it in &wrong {
        println!("{}: \"{}\" is {:?}", it.kind, it.text, it.answers);
    }
    println!("{} of {} fit, {:.2} cents", decisions.len() - wrong.len(), decisions.len(), dollars * 100.0);
}
