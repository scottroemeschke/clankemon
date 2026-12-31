//! The fixed list of events. It doesn't depend on any harness.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// Milliseconds since 1970. Events can arrive in the wrong order.
    pub at: u64,
    pub harness: String,
    pub session: String,
    /// The folder of the project.
    pub project: String,
    /// Set when a helper did this, and not the main agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper: Option<String>,
    /// The programs that the agent runs in, from the inside out. To find its window.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub processes: Vec<u32>,
    #[serde(flatten)]
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event")]
pub enum Kind {
    #[serde(rename = "session.start")]
    SessionStart { resumed: bool },
    #[serde(rename = "session.end")]
    SessionEnd { why: String },
    #[serde(rename = "session.seen")]
    SessionSeen,
    #[serde(rename = "user.input")]
    UserInput { text: String },
    #[serde(rename = "task.complete")]
    TaskComplete { reason: ReadyReason, answer: String },
    #[serde(rename = "error.occurred")]
    ErrorOccurred { reason: StuckReason, message: String },
    #[serde(rename = "input.required")]
    InputRequired { reason: NeedReason, about: String },
    /// You answered, or it isn't needed anymore.
    #[serde(rename = "input.received")]
    InputReceived,
    #[serde(rename = "tool.started")]
    ToolStarted { tool: String, activity: Activity, summary: String },
    #[serde(rename = "tool.completed")]
    ToolCompleted {
        tool: String,
        summary: String,
        /// The end of what a command printed. Nothing for other tools.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        output: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failure: Option<Failure>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        took_ms: Option<u64>,
    },
    #[serde(rename = "subagent.started")]
    HelperStarted { name: String },
    #[serde(rename = "subagent.ended")]
    HelperEnded { name: String },
    #[serde(rename = "x-claude-code.compact")]
    Compacting,
    /// How many tokens a turn used, without the ones from the cache.
    #[serde(rename = "tokens.used")]
    TokensUsed { tokens: u64 },
    /// What the harness calls this session. It comes right before the end of a turn.
    #[serde(rename = "session.named")]
    SessionNamed { title: String },
    /// From a newer version. It's ignored.
    #[serde(other)]
    Unknown,
}

impl Kind {
    /// Such as `user.input`. It says nothing about what's in it.
    pub fn name(&self) -> String {
        let all = serde_json::to_value(self).unwrap_or_default();
        all["event"].as_str().unwrap_or("unknown").into()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub reason: FailureReason,
    pub message: String,
}

macro_rules! reasons {
    ($($(#[$doc:meta])* $name:ident { $($(#[$other:meta])* $variant:ident = $text:literal,)* })*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$other])* $variant,)* }

        impl $name {
            pub const NAMES: &'static [&'static str] = &[$($text,)*];

            /// Its name in the JSON of an event.
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $text,)* }
            }
        }
    )*};
}

reasons! {
    /// Why the agent needs you.
    NeedReason {
        Permission = "permission",
        Question = "question",
        OpenLink = "open_link",
    }
    /// Why it can't go on.
    StuckReason {
        UsageLimit = "usage_limit",
        Billing = "billing",
        SignIn = "sign_in",
        ServiceDown = "service_down",
        /// It ended in the middle of its work, without a word. No harness reports that: we notice it.
        Crashed = "crashed",
        #[serde(other)] Other = "other",
    }
    /// How its turn ended.
    ReadyReason {
        StoppedByYou = "stopped_by_you",
        #[serde(other)] Finished = "finished",
    }
    /// What it's doing.
    Activity {
        Reading = "reading",
        Editing = "editing",
        RunningCommand = "running_command",
        Helper = "helper",
        Compacting = "compacting",
        #[serde(other)] Thinking = "thinking",
    }
    /// Why a tool call didn't work.
    FailureReason {
        Denied = "denied",
        TimedOut = "timed_out",
        #[serde(other)] CommandFailed = "command_failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_from_a_newer_version_is_ignored_and_not_an_error() {
        let text =
            r#"{"at":1,"harness":"x","session":"s","project":"/p","event":"user.sneezed","loud":true}"#;
        assert_eq!(serde_json::from_str::<Event>(text).unwrap().kind, Kind::Unknown);
        assert_eq!(Kind::UserInput { text: "hello".into() }.name(), "user.input");
    }

    #[test]
    fn a_name_is_the_same_as_in_the_json() {
        for r in [StuckReason::UsageLimit, StuckReason::SignIn, StuckReason::Other] {
            assert_eq!(serde_json::to_value(r).unwrap(), r.name());
        }
        assert_eq!(serde_json::to_value(NeedReason::OpenLink).unwrap(), "open_link");
        assert_eq!(serde_json::to_value(Activity::RunningCommand).unwrap(), "running_command");
    }
}
