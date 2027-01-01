//! A bug report or a wish. You write it in the window, see what goes with it, and press *Send*. It has nothing to do with
//! the statistics: it's also there when they're off, and nothing of it is ever sent by itself. The server's side is
//! `server/src/reports.ts`, and the tests of both read `reports.json`.

use serde::{Deserialize, Serialize};

use crate::{
    Answer,
    message::{Build, once},
    send, system,
};

/// The server counts like JavaScript, where most emoji are two.
pub const LONGEST_TEXT: usize = 4_000;
const LONGEST_DETAILS: usize = 24_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bug,
    Wish,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    /// A random number for this one report, so that it isn't saved twice.
    once: String,
    version: String,
    build: Build,
    system: String,
    text: String,
    /// The end of the log. Only for a bug, and only if you leave it in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    details: Option<String>,
}

impl Report {
    pub fn new(text: &str, details: Option<&str>) -> Self {
        Self {
            once: once(),
            version: env!("CARGO_PKG_VERSION").into(),
            build: Build::OURS,
            system: system::name(),
            text: readable(text),
            details: details.map(|details| shortened(&readable(details))).filter(|d| !d.is_empty()),
        }
    }

    /// It waits for the answer, so never call it where something is drawn.
    pub fn send(&self, kind: Kind) -> Answer {
        match serde_json::to_string(self) {
            Ok(body) => send(&address(kind), &body),
            Err(_) => Answer::Refused,
        }
    }
}

/// What goes with every report: `version 0.1.0, downloaded, windows-11`.
pub fn about() -> String {
    let build = match Build::OURS {
        Build::Download => "downloaded",
        Build::Source => "built from source",
    };
    format!("version {}, {build}, {}", env!("CARGO_PKG_VERSION"), system::name())
}

/// Nobody here should get our own reports while we try things out. For that, build it with an address of your own.
pub fn is_there() -> bool {
    !crate::address().is_empty() && (!cfg!(debug_assertions) || option_env!("CLANKEMON_COUNTS").is_some())
}

/// Next to where the statistics go.
fn address(kind: Kind) -> String {
    let all = crate::address();
    let name = match kind {
        Kind::Bug => "bug",
        Kind::Wish => "wish",
    };
    format!("{}/{name}", all.strip_suffix("/send").unwrap_or(all))
}

/// How long it is for the server.
pub fn length(text: &str) -> usize {
    readable(text).encode_utf16().count()
}

/// Without the signs that nobody sees, such as those that turn the direction of a text around. The server refuses them.
pub fn readable(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let is_hidden = |c: char| {
        (c.is_ascii_control() && c != '\n' && c != '\t')
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    text.chars().filter(|c| !is_hidden(*c)).collect::<String>().trim().into()
}

fn shortened(text: &str) -> String {
    let mut room = LONGEST_DETAILS;
    let fits = |c: &char| {
        let is_in = c.len_utf16() <= room;
        room = room.saturating_sub(c.len_utf16());
        is_in
    };
    text.chars().take_while(fits).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn the_server_knows_both() {
        let all: Value = serde_json::from_str(include_str!("../reports.json")).unwrap();
        for kind in ["bug", "wish"] {
            let report: Report = serde_json::from_value(all[kind].clone()).unwrap();
            assert_eq!(serde_json::to_value(report).unwrap(), all[kind]);
        }
        assert!(address(Kind::Bug).ends_with("/bug") && address(Kind::Wish).ends_with("/wish"));
    }

    #[test]
    fn only_what_you_see_is_in_it() {
        let report = Report::new(" It\r\nhides\0\u{202e}.\n", None);
        let all = serde_json::to_value(&report).unwrap();
        assert_eq!(all["text"], json!("It\nhides."));
        let mut fields: Vec<_> = all.as_object().unwrap().keys().map(String::as_str).collect();
        fields.sort_unstable();
        assert_eq!(fields, ["build", "once", "system", "text", "version"]);
        assert_ne!(report.once, Report::new("It", None).once);
        assert_eq!(about(), format!("version {}, built from source, {}", report.version, report.system));
    }

    #[test]
    fn a_long_log_is_cut_as_the_server_counts() {
        let details = |text: &str| Report::new("a", Some(text)).details;
        assert_eq!(details(" \n"), None);
        assert_eq!(details(&"🐶".repeat(20_000)).unwrap().encode_utf16().count(), LONGEST_DETAILS);
        assert_eq!(length("🐶a\r\n"), 3);
    }
}
