//! What it says in its bubble, one text after the other.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use gpui::SharedString;

#[derive(Default)]
pub struct Bubbles {
    now: Option<Bubble>,
    /// The others have to wait.
    next: VecDeque<SharedString>,
}

struct Bubble {
    text: SharedString,
    until: Instant,
    /// It's about your file, and it comes only once. So nothing takes it away early.
    warns: bool,
}

impl Bubbles {
    pub fn say(&mut self, text: &str) {
        self.next.push_back(text.to_string().into());
    }

    /// Something more important comes, or you want it to be quiet.
    pub fn clear(&mut self) {
        self.next.clear();
        self.now = self.now.take().filter(|bubble| bubble.warns);
    }

    /// Goes on to the next text once this one is over. A `warning` comes before all others.
    pub fn tick(&mut self, now: Instant, warning: impl FnOnce() -> Option<String>) {
        if self.now.as_ref().is_some_and(|bubble| now <= bubble.until) {
            return;
        }
        let warning = warning().map(SharedString::from);
        let warns = warning.is_some();
        self.now = warning.or_else(|| self.next.pop_front()).map(|text| {
            let reading = Duration::from_millis(3_000 + 70 * text.chars().count() as u64);
            Bubble { text, until: now + reading, warns }
        });
    }

    /// It says nothing, and nothing waits.
    pub fn is_empty(&self) -> bool {
        self.now.is_none() && self.next.is_empty()
    }

    pub fn text(&self) -> Option<&SharedString> {
        self.now.as_ref().map(|bubble| &bubble.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warning_comes_first_and_stays_when_it_gets_quiet() {
        let start = Instant::now();
        let mut bubbles = Bubbles::default();
        let text = |bubbles: &Bubbles| bubbles.text().map(ToString::to_string);
        bubbles.say("You found an egg!");
        bubbles.tick(start, || None);
        assert_eq!(text(&bubbles).as_deref(), Some("You found an egg!"));
        bubbles.say("Something in there is crackling.");
        bubbles.clear();
        assert_eq!(text(&bubbles), None);
        bubbles.tick(start, || Some("I can't save!".into()));
        bubbles.clear();
        assert_eq!(text(&bubbles).as_deref(), Some("I can't save!"));
        bubbles.tick(start + Duration::from_secs(60), || None);
        assert_eq!(text(&bubbles), None, "and then nothing else comes");
    }
}
