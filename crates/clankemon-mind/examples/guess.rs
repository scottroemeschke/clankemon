//! How often the guess without an AI model is right. It prints how many of the invented turns in a file were right,
//! wrong and unknown.
//!
//! `cargo run -p clankemon-mind --example guess -- crates/clankemon-mind/examples/guess-turns.txt`. With `--wrong`, it
//! also lists each one that wasn't right, with the words that led there. They're in `data/guess.toml`.
//!
//! The words were written with `guess-turns.txt` in mind, and with most of the older files. With those, it looks better
//! than it is.

mod read;

use std::{collections::BTreeMap, time::Instant};

use clankemon_mind::{Reason, guess, reasons};
use read::{Played, read};

fn main() {
    let (options, files): (Vec<_>, Vec<_>) = std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let shows_wrong = options.iter().any(|o| o == "--wrong");
    assert!(!files.is_empty(), "which file? For example crates/clankemon-mind/examples/guess-turns.txt");
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a file with turns");
        let turns: Vec<_> = text.lines().filter(|line| !line.is_empty()).map(read).collect();
        println!("{file}");
        run(&turns, shows_wrong);
    }
}

fn run(turns: &[Played], shows_wrong: bool) {
    let (mut right, mut wrong, mut unknown, mut nothing, mut guessed) = (0, 0, 0, 0, 0);
    let mut kinds: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    guess(&turns[0].turn); // The first one also reads the words.
    let started = Instant::now();
    let all: Vec<_> = turns.iter().map(|played| (played, guess(&played.turn))).collect();
    let took = started.elapsed() / turns.len() as u32;
    for (played, got) in all {
        if played.expect == "none" {
            nothing += 1;
            guessed += usize::from(got.is_some());
            continue;
        }
        let is_right = got.is_some_and(|id| played.expect.split('/').any(|e| e == id));
        let kind = kinds.entry(played.expect.split('/').next().unwrap()).or_default();
        kind.1 += 1;
        match got {
            _ if is_right => (right += 1, kind.0 += 1).0,
            Some(_) => wrong += 1,
            None => unknown += 1,
        }
        if shows_wrong && !is_right {
            println!("  {} instead of {}: {}", got.unwrap_or("unknown"), played.expect, played.said);
            let reasons = reasons(&played.turn);
            let is_shown =
                |(i, r): &(usize, &Reason)| *i < 2 || played.expect.split('/').any(|e| e == r.category);
            for (_, reason) in reasons.iter().enumerate().filter(is_shown) {
                let words: Vec<_> = reason.words.iter().map(|(w, c)| format!("{w} ({c:.1})")).collect();
                println!("    {:.1} {}: {}", reason.score, reason.category, words.join(", "));
            }
        }
    }
    println!("  {right} right, {wrong} wrong, {unknown} unknown, of {}", right + wrong + unknown);
    if nothing > 0 {
        println!("  {guessed} of {nothing} where nobody could know got a guess");
    }
    println!("  {took:?} for each");
    let weak = kinds.iter().filter(|(_, (right, all))| right * 2 < *all);
    let weak: Vec<_> = weak.map(|(kind, (right, all))| format!("{kind} {right}/{all}")).collect();
    if !weak.is_empty() {
        println!("  less than half right: {}", weak.join(", "));
    }
}
