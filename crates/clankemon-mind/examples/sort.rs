//! Asks what invented turns were about and if they're delicate, and prints what's wrong. It needs the environment
//! variable OPENROUTER_API_KEY, and costs about 3 cents.
//!
//! `cargo run -p clankemon-mind --example sort` asks ours. Another one that only decides: `-- typesafe/jev-1.16
//! decides`. With only a name, that one is asked like a model on your own computer: `-- qwen/qwen3.5-9b`.
//!
//! How the questions are asked was tuned with the clear, the messy and the tuning turns. The choosing ones then decided
//! between three versions, and the last ones only said how good it is. Whoever changes the words again needs new
//! ones for that: with the turns you tune with, everything looks better than it is.

mod read;

use std::{
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

use clankemon_core::Category;
use clankemon_mind::{Compatible, Key, OpenRouter, Service, is_delicate, sort};
use read::{Played, read};
use serde::Deserialize;

const AT_ONCE: usize = 8;

#[derive(Deserialize)]
struct All {
    category: Vec<Category>,
}

fn main() {
    let key = std::env::var("OPENROUTER_API_KEY").ok().and_then(|k| Key::new(&k)).expect("a key");
    let named = std::env::args().nth(1);
    let service = match named {
        Some(model) if std::env::args().nth(2).is_some_and(|a| a == "decides") => {
            Service::OpenRouter(OpenRouter { key: Some(key), decides: model, ..Default::default() })
        }
        Some(model) => Service::Compatible(Compatible {
            key: Some(key),
            url: "https://openrouter.ai/api/v1".into(),
            model,
        }),
        None => Service::OpenRouter(OpenRouter { key: Some(key), ..Default::default() }),
    };
    let all: All = toml::from_str(include_str!("../../clankemon-core/data/categories.toml")).unwrap();
    let mut dollars = 0.0;
    for (name, text) in [
        ("clear", include_str!("turns.txt")),
        ("messy", include_str!("messy-turns.txt")),
        ("tuning", include_str!("tuning-turns.txt")),
        ("choosing", include_str!("choosing-turns.txt")),
        ("last", include_str!("last-turns.txt")),
    ] {
        dollars += run(name, &text.lines().map(read).collect::<Vec<_>>(), &service, &all.category);
    }
    for (name, text) in [
        ("delicate", include_str!("delicate-turns.txt")),
        ("last delicate", include_str!("last-delicate-turns.txt")),
    ] {
        dollars += run_delicate(name, text, &service);
    }
    println!("{:.3} cents for all of them", dollars * 100.0);
}

fn run(name: &str, turns: &[Played], service: &Service, categories: &[Category]) -> f64 {
    let (next, results) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..AT_ONCE {
            s.spawn(|| {
                while let Some(played) = turns.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let started = Instant::now();
                    let sorted = sort(service, &played.turn, categories);
                    results.lock().unwrap().push((played, sorted, started.elapsed().as_millis()));
                }
            });
        }
    });
    let results = results.into_inner().unwrap();
    let (mut right, mut dollars, mut wrong) = (0, 0.0, vec![]);
    let (mut least_done, mut most_nothing) = (1.0f64, 0.0f64);
    for (played, sorted, _) in &results {
        let said: String = played.said.chars().take(60).collect();
        match sorted {
            Err(problem) => wrong.push(format!("{said}: {problem}")),
            Ok(sorted) => {
                dollars += sorted.dollars;
                match played.expect {
                    "none" => most_nothing = most_nothing.max(sorted.likely_done),
                    _ => least_done = least_done.min(sorted.likely_done),
                }
                let got = sorted.category.as_deref().unwrap_or("none");
                match played.expect.split('/').any(|e| e == got) {
                    true => right += 1,
                    false => wrong.push(format!(
                        "{said}: {got} instead of {} ({:.2})",
                        played.expect, sorted.likely_done
                    )),
                }
            }
        }
    }
    let mut times: Vec<_> = results.iter().map(|(.., ms)| *ms).collect();
    times.sort_unstable();
    println!("{name}: {right} of {} right, {} ms", turns.len(), times[times.len() / 2]);
    println!(
        "  something done: at least {least_done:.2} when it should be, at most {most_nothing:.2} when not"
    );
    for (played, sorted, _) in &results {
        if let Ok(sorted) = sorted
            && (0.2..0.8).contains(&sorted.likely_done)
        {
            println!(
                "  close: {} ({:.2})",
                played.said.chars().take(60).collect::<String>(),
                sorted.likely_done
            );
        }
    }
    wrong.iter().for_each(|w| println!("  {w}"));
    dollars
}

/// The same lines, but with `yes` or `no` at the start.
fn run_delicate(name: &str, text: &'static str, service: &Service) -> f64 {
    let (mut right, mut dollars, mut wrong) = (0, 0.0, vec![]);
    let turns: Vec<_> = text.lines().map(read).collect();
    for played in &turns {
        match is_delicate(service, &played.turn) {
            Err(problem) => wrong.push(format!("{}: {problem}", played.said)),
            Ok((is, cost)) => {
                dollars += cost;
                match is == (played.expect == "yes") {
                    true => right += 1,
                    false => wrong.push(format!("{}: should be {}", played.said, played.expect)),
                }
            }
        }
    }
    println!("{name}: {right} of {} right", turns.len());
    wrong.iter().for_each(|w| println!("  {w}"));
    dollars
}
