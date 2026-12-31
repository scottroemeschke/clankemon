//! Has invented work told in one sentence, as in the activity history, and prints the sentences. It needs the
//! environment variable OPENROUTER_API_KEY, and costs less than a cent.
//!
//! `cargo run -p clankemon-mind --example tell`

use clankemon_mind::{Key, OpenRouter, Service, Story, Turn, tell};

fn main() {
    let key = std::env::var("OPENROUTER_API_KEY").ok().and_then(|k| Key::new(&k)).expect("a key");
    let service = Service::OpenRouter(OpenRouter { key: Some(key), ..Default::default() });
    let turns: Vec<Turn> = include_str!("fresh-turns.txt")
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('|').skip(1);
            let (asked, answer) = (parts.next()?, parts.next()?);
            let mut turn = Turn::default();
            (turn.user, turn.answer) = (vec![asked.into()], answer.into());
            Some(turn)
        })
        .collect();
    let (mut lines, mut dollars) = (Vec::new(), 0.0);
    // One turn, a few, and as many as for a level.
    for from_to in [0..1, 4..5, 19..20, 28..32, 40..44, 0..12, 24..36] {
        let started = std::time::Instant::now();
        match tell(&service, &Story::Turns(turns[from_to.clone()].to_vec())) {
            Ok((line, cost)) => {
                println!("{from_to:?}, {} ms: {line}", started.elapsed().as_millis());
                lines.push(line);
                dollars += cost;
            }
            Err(problem) => println!("{from_to:?}: {}", problem.plain()),
        }
    }
    match tell(&service, &Story::Lines(lines)) {
        Ok((line, cost)) => println!("a new form: {line}\n${:.6}", dollars + cost),
        Err(problem) => println!("a new form: {}", problem.plain()),
    }
}
