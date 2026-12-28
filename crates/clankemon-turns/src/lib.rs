//! Collects what happened into turns, for whoever asks an AI model about them. No window code, and it asks nobody
//! itself.

mod turns;

pub use clankemon_events::secrets;
pub use turns::{Turn, Turns};
