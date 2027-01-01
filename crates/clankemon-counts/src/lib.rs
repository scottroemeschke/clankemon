//! Counts how many people use Clankemon, and sends where it crashed, if you said yes. Everything that's ever sent is in
//! [`message`], and why is in `docs/program/analytics.md`. No window code, and nobody else sends anything about you.
//! What you write and send yourself is in [`report`].
//!
//! Without the feature `counts` of `clankemon`, nothing of this is in the program.

mod crash;
mod keeps;
mod message;
mod report;
mod send;
mod system;
mod week;

pub use crash::{crashed, watch};
pub use keeps::{Answer, Counts, State, examples};
pub use message::{Ai, LIST, Message};
pub use report::{
    Kind, LONGEST_TEXT, Report, about as about_report, is_there as takes_reports, length as length_of_report,
};
pub use send::send;

/// Our server, with `/send` at its end. **If it's empty, nobody is asked, nothing is counted and nothing is sent.** A test
/// here says which texts are wrong then. How to start the server is in `docs/program/releasing.md`.
const ADDRESS: &str = "https://counts.clankemon.dev/send";

/// To try it with a server on this computer, build it with `CLANKEMON_COUNTS=http://localhost:8790/send`.
pub fn address() -> &'static str {
    option_env!("CLANKEMON_COUNTS").unwrap_or(ADDRESS)
}

/// Whether you're asked at all. In the demo, nothing is real, and what we do while developing says nothing about you.
pub fn is_there(is_pretend: bool) -> bool {
    !address().is_empty() && !is_pretend && !cfg!(debug_assertions)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// What our pages may only say while there's no address. `docs/program/analytics.md` has both versions. The window
    /// changes by itself.
    const WITHOUT: [(&str, &str); 6] = [
        ("site/index.html", "We have no server"),
        ("site/index.html", "counts nobody"),
        ("site/llms.txt", "We have no server"),
        ("docs/program/privacy.md", "We don't have a server, so we never see anything."),
        ("docs/program/privacy.md", "It doesn't count users, doesn't report crashes"),
        ("AGENTS.md", "The only other thing is a question to GitHub"),
    ];

    #[test]
    fn the_texts_are_true() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (file, text) in WITHOUT {
            // On Windows, only the code is there.
            let Ok(page) = std::fs::read_to_string(root.join(file)) else { continue };
            let says_so = page.contains(text);
            assert_eq!(says_so, ADDRESS.is_empty(), "{file} says \"{text}\": {says_so}");
        }
    }

    #[test]
    fn nothing_is_sent_while_we_develop_or_pretend() {
        assert!(!is_there(true) && (!cfg!(debug_assertions) || !is_there(false)));
        assert!(ADDRESS.is_empty() || (ADDRESS.starts_with("https://") && ADDRESS.ends_with("/send")));
    }
}
