//! Everything of Clankemon that asks an AI model: what a turn was about, and if that was delicate. The only
//! thing that one writes is a sentence for the diary, if you want that. What it should do is in `docs/program/ai-model.md`.
//!
//! All calls wait for the answer, so the program makes them on another thread. Each one has a time
//! limit, and everything that's sent goes through `secrets::remove` first.

mod answer;
mod guess;
mod models;
mod notes;
mod question;
mod service;
mod settings;
mod sort;
mod spent;
mod state;
mod tell;
mod vault;

pub use clankemon_turns::{Turn, Turns};
pub use guess::{Reason, guess, reasons};
pub use models::{Model, dollars_for_1000_turns, models};
pub use notes::{is_delicate, ready_made};
pub use service::{Compatible, Key, OpenRouter, Problem, Service, test};
pub use settings::{Settings, Uses};
pub use sort::{Sorted, likely, sort};
pub use spent::{Limit, Per, Spent};
pub use tell::{Story, tell};
pub use vault::move_secret;
