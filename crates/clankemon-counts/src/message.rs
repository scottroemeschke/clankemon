//! Everything that's ever sent. The server has the same list in `server/src/messages.ts`, and the tests of both read
//! `examples.json`.
//!
//! **There's no text in here that comes from you, an agent or a file.** Almost everything is a word from a fixed list or
//! a number. Only a crash has texts, and they're from our own code: see [`crate::crash`]. [`Message::body`] checks each
//! message once more on its way out, so a mistake somewhere else can't send anything new either.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{system, week};

/// Which list of [`FIELDS`] you've said yes to. If a message gets a new field, add 1 here, and write the new number next
/// to that field. Then everybody is asked again, and until then, the field stays at home.
pub const LIST: u32 = 1;

/// Every field that may be sent, in which message, and since which [`LIST`]. An empty name is for all of them.
const FIELDS: &[(&str, &[(&str, u32)])] = &[
    ("", &[("message", 1), ("once", 1), ("version", 1), ("build", 1), ("system", 1)]),
    ("started", &[("connected", 1), ("ai", 1)]),
    ("first-egg", &[]),
    ("week", &[("started_in", 1), ("agents", 1), ("eggs", 1), ("ended_badly", 1), ("ai", 1)]),
    ("crash", &[("place", 1), ("part", 1), ("reason", 1), ("frames", 1)]),
];

/// Which way you use AI. Neither the address nor the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ai {
    OpenRouter,
    /// On your own computer.
    Local,
    /// Another address.
    Other,
    /// You turned it off, or it isn't set up yet.
    Off,
}

/// How many eggs hatched, but not exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Eggs {
    #[serde(rename = "0")]
    None,
    #[serde(rename = "1-2")]
    Few,
    #[serde(rename = "3-5")]
    Some,
    #[serde(rename = "more")]
    More,
}

impl From<u32> for Eggs {
    fn from(number: u32) -> Self {
        match number {
            0 => Self::None,
            1..=2 => Self::Few,
            3..=5 => Self::Some,
            _ => Self::More,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Build {
    /// One that we made for everybody.
    Download,
    Source,
}

impl Build {
    /// `release.yml` says so.
    pub const OURS: Self =
        if option_env!("CLANKEMON_DOWNLOAD").is_some() { Self::Download } else { Self::Source };
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "message", rename_all = "kebab-case")]
pub enum What {
    /// Once, after you said yes.
    Started {
        connected: bool,
        ai: Ai,
    },
    /// Once.
    FirstEgg,
    /// Once in each later week, when an agent works for the first time. All of it is since the last message.
    Week {
        started_in: String,
        agents: Vec<String>,
        eggs: Eggs,
        /// How often it was gone without a goodbye, and without a crash that we know of.
        ended_badly: u32,
        ai: Ai,
    },
    Crash(Crash),
}

/// Where it crashed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crash {
    /// `crates/clankemon/src/game.rs:308`
    pub place: String,
    /// Which thread it was.
    pub part: String,
    /// Only a fixed text from the code.
    pub reason: String,
    /// Who called whom, the last one first. Without `clankemon.pdb` on Windows, there are none.
    pub frames: Vec<Frame>,
}

/// A function in our code, or in a library.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub function: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
}

impl Frame {
    /// From a line of the log: `clankemon::game::Game::tick at crates/clankemon/src/game.rs:308`. A line that's anything
    /// else is left out.
    pub fn read(line: &str) -> Option<Self> {
        let (function, place) = match line.rsplit_once(" at ") {
            Some((function, place)) => (function, Some(place)),
            None => (line, None),
        };
        // Names of closures and generics can be endless.
        let function: String = function.chars().take(LONGEST_FUNCTION).collect();
        let place = place.filter(|place| is_place(place)).map(String::from);
        is_function(&function).then_some(Self { function, place })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    #[serde(flatten)]
    pub what: What,
    /// A random number for this one message, so that it isn't counted twice. The next one has another.
    pub once: String,
    pub version: String,
    pub build: Build,
    pub system: String,
}

impl Message {
    pub fn new(what: What) -> Self {
        let version = env!("CARGO_PKG_VERSION");
        Self {
            what,
            once: once(),
            version: version.split(['-', '+']).next().unwrap_or(version).into(),
            build: Build::OURS,
            system: system::name(),
        }
    }

    /// What goes over the line, with only the fields that you said yes to. Nothing, if there's anything in it that
    /// isn't on the list.
    pub fn body(&self, list: u32) -> Option<String> {
        let Value::Object(mut all) = serde_json::to_value(self).ok()? else { return None };
        let message = all.get("message")?.as_str()?.to_string();
        let since = |field: &str| {
            let mine = FIELDS.iter().filter(|(name, _)| name.is_empty() || *name == message);
            mine.flat_map(|(_, fields)| *fields).find(|(name, _)| *name == field).map(|(_, since)| *since)
        };
        if !all.iter().all(|(field, value)| since(field).is_some() && is_fine(field, value)) {
            return None;
        }
        all.retain(|field, _| since(field).is_some_and(|since| since <= list));
        serde_json::to_string(&all).ok()
    }

    /// For you to read.
    pub fn pretty(&self, list: u32) -> Option<String> {
        let body: Value = serde_json::from_str(&self.body(list)?).ok()?;
        serde_json::to_string_pretty(&body).ok()
    }
}

/// The same rules as on the server.
fn is_fine(field: &str, value: &Value) -> bool {
    let word = |words: &[&str]| value.as_str().is_some_and(|text| words.contains(&text));
    let text = |is_fine: fn(&str) -> bool| value.as_str().is_some_and(is_fine);
    let list = |most: usize, is_fine: fn(&str) -> bool| {
        value
            .as_array()
            .is_some_and(|all| all.len() <= most && all.iter().all(|one| one.as_str().is_some_and(is_fine)))
    };
    match field {
        "message" => word(&["started", "first-egg", "week", "crash"]),
        "once" => text(|t| t.len() == 32 && is_hex(t)),
        "version" => text(|t| {
            let parts: Vec<_> = t.split('.').collect();
            parts.len() == 3 && parts.iter().all(|p| (1..=3).contains(&p.len()) && is_number(p))
        }),
        "build" => word(&["download", "source"]),
        "system" => text(system::is_known),
        "connected" => value.is_boolean(),
        "ai" => word(&["openrouter", "local", "other", "off"]),
        "started_in" => text(week::is_one),
        "agents" => list(AGENTS.len(), |t| AGENTS.contains(&t)),
        "eggs" => word(&["0", "1-2", "3-5", "more"]),
        "ended_badly" => value.as_u64().is_some_and(|n| n <= 99),
        "place" => text(is_place),
        "part" => text(is_part),
        "reason" => text(is_reason),
        "frames" => value.as_array().is_some_and(|all| all.len() <= MOST_FRAMES && all.iter().all(is_frame)),
        _ => false,
    }
}

/// The ones that we can connect. Of any other, not even the name is sent.
pub const AGENTS: [&str; 7] =
    ["claude-code", "codex", "opencode", "copilot", "antigravity", "pi", "qwen-code"];
pub const MOST_FRAMES: usize = 30;
const LONGEST_FUNCTION: usize = 300;

fn is_frame(value: &Value) -> bool {
    let Some(frame) = value.as_object() else { return false };
    let is = |field: &str, is_fine: fn(&str) -> bool| frame[field].as_str().is_some_and(is_fine);
    let has_place = frame.contains_key("place");
    frame.contains_key("function")
        && frame.len() == 1 + usize::from(has_place)
        && is("function", is_function)
        && (!has_place || is("place", is_place))
}

/// `<clankemon::home::Home as gpui::Render>::render::{{closure}}`, so without quotes, slashes and @.
fn is_function(text: &str) -> bool {
    let is_sign = |c: char, signs: &str| c.is_ascii_alphanumeric() || signs.contains(c);
    text.len() <= LONGEST_FUNCTION
        && text.starts_with(|c| is_sign(c, "_<&*[({"))
        && text.chars().all(|c| is_sign(c, "_ .,:;'<>&*()[]{}=$#+-"))
}

/// A place in our code, or in a library: `gpui-0.3.0/src/window.rs:12`. Never a whole path.
pub fn is_place(text: &str) -> bool {
    let Some((file, line)) = text.rsplit_once(':') else { return false };
    let is_of_name = |c: char| c.is_ascii_alphanumeric() || "_.+-".contains(c);
    text.len() <= 160
        && (1..=6).contains(&line.len())
        && is_number(line)
        && file.ends_with(".rs")
        && file.starts_with(|c: char| c.is_ascii_alphabetic())
        && file.split('/').all(|part| !part.is_empty() && part != ".." && part.chars().all(is_of_name))
}

pub fn is_part(text: &str) -> bool {
    (1..=40).contains(&text.len())
        && text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || "_ -".contains(c))
}

/// Without quotes, slashes and @, so there's no path, address or email in it.
pub fn is_reason(text: &str) -> bool {
    (1..=200).contains(&text.len())
        && text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || " _.,:;'`()&<>=!?+-".contains(c))
}

fn is_number(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_digit())
}

fn is_hex(text: &str) -> bool {
    text.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

pub fn once() -> String {
    let mut bytes = [0; 16];
    // Without a random number, there's none, and then it isn't sent.
    match getrandom::fill(&mut bytes) {
        Ok(()) => bytes.iter().map(|byte| format!("{byte:02x}")).collect(),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn examples() -> Vec<Value> {
        serde_json::from_str(include_str!("../examples.json")).unwrap()
    }

    #[test]
    fn the_server_knows_every_message() {
        let mut seen: Vec<String> = Vec::new();
        for example in examples() {
            let message: Message = serde_json::from_value(example.clone()).unwrap();
            let body: Value = serde_json::from_str(&message.body(LIST).unwrap()).unwrap();
            assert_eq!(body, example);
            seen.extend(example.as_object().unwrap().keys().cloned());
        }
        for (message, fields) in FIELDS {
            assert!(message.is_empty() || examples().iter().any(|e| e["message"] == *message), "{message}");
            assert!(fields.iter().all(|(field, since)| seen.contains(&(*field).into()) && *since <= LIST));
        }
        // The server refuses what it doesn't know, so somebody has to change both.
        let page =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/src/messages.ts"));
        for (field, _) in FIELDS.iter().flat_map(|(_, fields)| *fields) {
            assert!(page.as_ref().map_or(true, |page| page.contains(&format!("{field}:"))), "{field}");
        }
        for agent in clankemon_events::plugins::all().iter().map(|agent| agent.id) {
            assert!(AGENTS.contains(&agent), "{agent} isn't counted yet");
            assert!(page.as_ref().map_or(true, |page| page.contains(&format!("'{agent}'"))), "{agent}");
        }
    }

    #[test]
    fn a_new_field_stays_at_home_until_you_say_yes() {
        let message = Message::new(What::FirstEgg);
        assert!(message.body(LIST).is_some());
        assert_eq!(message.body(0).unwrap(), "{}", "everything is newer than what you said yes to");
    }

    #[test]
    fn a_message_with_anything_else_in_it_isnt_sent() {
        let crash = |place: &str, part: &str, reason: &str| {
            let (place, part, reason) = (place.into(), part.into(), reason.into());
            Message::new(What::Crash(Crash { place, part, reason, frames: vec![] })).body(LIST)
        };
        assert!(crash("crates/clankemon/src/game.rs:1", "main", "it's too late").is_some());
        for place in
            ["/home/ada/main.rs:1", "C:/ada/main.rs:1", "../ada/main.rs:1", "ada", "a.rs:x", "a b.rs:1"]
        {
            assert_eq!(crash(place, "main", "x"), None, "{place}");
        }
        for text in
            ["", "my \"plan\"", "/etc/passwd", "ada@example.com", "two\nlines", "sk-é", &"a".repeat(201)]
        {
            assert_eq!(crash("a.rs:1", "main", text), None, "{text}");
            assert_eq!(crash("a.rs:1", text, "x"), None, "{text}");
        }
        let week = |agent: &str, started_in: &str| {
            Message::new(What::Week {
                started_in: started_in.into(),
                agents: vec![agent.into()],
                eggs: 4.into(),
                ended_badly: 0,
                ai: Ai::Off,
            })
        };
        assert!(week("codex", "2027-W01").body(LIST).is_some());
        assert_eq!(week("my-agent", "2027-W01").body(LIST), None);
        assert_eq!(week("codex", "since Ada came").body(LIST), None);
        let mut message = week("codex", "2027-W01");
        message.system = "Windows of Ada".into();
        assert_eq!(message.body(LIST), None);
    }

    #[test]
    fn of_a_line_in_the_log_only_names_and_places_stay() {
        let read = |line: &str| Frame::read(line).map(|frame| (frame.function, frame.place));
        let (name, place) =
            ("<clankemon::home::Home as gpui::Render>::render::{{closure}}", "src/window.rs:12");
        assert_eq!(read(&format!("{name} at {place}")), Some((name.into(), Some(place.into()))));
        assert_eq!(read("BaseThreadInitThunk"), Some(("BaseThreadInitThunk".into(), None)));
        assert_eq!(read("main at /home/ada/main.rs:1"), Some(("main".into(), None)));
        assert_eq!(read("+0x12ab"), None);
        assert_eq!(read("reads \"my plan\""), None);
        assert_eq!(read(&"a".repeat(1000)).unwrap().0.len(), 300);
    }

    #[test]
    fn every_message_has_its_own_number() {
        let [a, b] = [(); 2].map(|()| Message::new(What::FirstEgg));
        assert!(a.once.len() == 32 && a.once != b.once);
        assert_eq!(a.build, Build::Source, "nobody downloaded this one");
    }
}
