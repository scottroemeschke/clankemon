//! Claude Code runs `clankemon-hook hook claude-code` on each of these events and hands it JSON.
//! The format: https://code.claude.com/docs/en/hooks. What a report means is in `like_claude.rs`.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::{Value, json};

use super::{
    Harness,
    like_claude::{Own, Row},
};
use crate::event::{Event, Kind};

pub const NAME: &str = "claude-code";

pub const HARNESS: Harness = Harness {
    id: NAME,
    name: "Claude Code",
    update: "claude update",
    how: "Adds hooks to Claude Code\u{2019}s settings",
    waits: "Claude Code doesn\u{2019}t wait for the hooks.",
    after_connecting: "Open sessions may need a restart.",
    limits: "",
    answer: "",
    command: "claude",
    oldest: OLDEST,
    folder: || super::folder("CLAUDE_CONFIG_DIR", ".claude"),
    usual_folder: ".claude",
    file: "settings.json",
    connect,
    disconnect,
    is_connected,
    events,
};

const ROW: Row = Row {
    id: NAME,
    hooks: &[
        "SessionStart",
        "SessionEnd",
        "UserPromptSubmit",
        "PreToolUse",
        "PostToolUse",
        "PostToolUseFailure",
        "PermissionRequest",
        "PermissionDenied",
        "Elicitation",
        "ElicitationResult",
        "Stop",
        "StopFailure",
        "Interrupt",
        "SubagentStart",
        "SubagentStop",
        "PreCompact",
        "PostCompact",
    ],
    tools: &[],
    own: |_| Own::Same,
    // With `async`, Claude never waits for us. With `args`, no shell is started.
    hook: |command, _| {
        json!({
            "type": "command",
            "command": command.to_string_lossy(),
            "args": ["hook", NAME],
            "async": true,
        })
    },
};

/// Turns one hook into our event. Gives nothing for hooks that don't matter to us.
pub fn translate(hook: &Value, at: u64) -> Option<Event> {
    ROW.translate(hook, at)
}

fn events(hook: &Value, at: u64) -> Vec<Event> {
    let Some(event) = translate(hook, at) else { return Vec::new() };
    let tokens = tokens(hook).map(|tokens| Event { kind: Kind::TokensUsed { tokens }, ..event.clone() });
    let title = title(hook).map(|title| Event { kind: Kind::SessionNamed { title }, ..event.clone() });
    tokens.into_iter().chain(title).chain([event]).collect()
}

/// The name of the session: the one that you gave it, or the one that Claude Code did. It's written again with
/// every turn.
fn title(hook: &Value) -> Option<String> {
    const END: u64 = 2 * 1024 * 1024;
    let file = hook["transcript_path"].as_str().filter(|_| hook["hook_event_name"] == "Stop")?;
    title_in(&super::end_of(Path::new(file), END)?)
}

fn title_in(text: &str) -> Option<String> {
    let last = |kind: &str, field: &str| {
        let lines = text.lines().rev().filter(|line| line.contains(kind));
        let mut titles = lines.filter_map(|line| {
            let line: Value = serde_json::from_str(line).ok()?;
            let title = line[field].as_str().filter(|_| line["type"] == kind)?.trim();
            (!title.is_empty()).then(|| super::ends(title, 100, 0))
        });
        titles.next()
    };
    last("custom-title", "customTitle").or_else(|| last("ai-title", "aiTitle"))
}

/// How many tokens the turn used that just ended.
fn tokens(hook: &Value) -> Option<u64> {
    let file = hook["transcript_path"].as_str().filter(|_| hook["hook_event_name"] == "Stop")?;
    super::claude_code_tokens::of_last_turn(Path::new(file))
}

/// The first version that starts a hook without a shell. Versions before 2.1.101 are worse: they ignore
/// the whole settings file when they don't know the name of a hook, and with it your permission rules.
const OLDEST: [u32; 3] = [2, 1, 139];

/// The version of the command `claude`, if it's too old for our hooks. The Claude desktop app has its
/// own Claude Code, which this can't see.
pub fn too_old() -> Option<String> {
    HARNESS.too_old()
}

/// Claude Code's own settings file.
pub fn settings_file() -> Result<PathBuf> {
    HARNESS.file()
}

/// Adds our hooks to the settings file. `command` is the full path of our hook program.
pub fn connect(file: &Path, command: &Path) -> Result<()> {
    ROW.connect(file, command)
}

/// Takes out our hooks, and nothing else.
pub fn disconnect(file: &Path) -> Result<()> {
    ROW.disconnect(file)
}

pub fn is_connected(file: &Path) -> bool {
    ROW.is_connected(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Activity, FailureReason, NeedReason, StuckReason};

    fn kind(hook: Value) -> Option<Kind> {
        let mut hook = hook;
        hook["session_id"] = "s".into();
        hook["cwd"] = "/nowhere/blog".into();
        translate(&hook, 5).map(|e| e.kind)
    }

    #[test]
    fn a_session_has_your_name_before_the_one_from_claude() {
        let own = r#"{"type":"custom-title","customTitle":"Login","sessionId":"s"}"#;
        let ai = r#"{"type":"ai-title","aiTitle":"Fix the login page","sessionId":"s"}"#;
        let said = r#"{"type":"user","message":{"content":"what is an \"ai-title\"?"}}"#;
        assert_eq!(title_in(&[own, ai, said].join("\n")).as_deref(), Some("Login"));
        assert_eq!(title_in(&[ai, said].join("\n")).as_deref(), Some("Fix the login page"));
        assert_eq!(title_in(said), None);
    }

    #[test]
    fn a_turn_that_ends_with_a_question_waits_for_you() {
        use crate::{Sessions, event::ReadyReason, sessions::State};
        let state = |answer: &str| {
            let hook = json!({ "session_id": "s", "cwd": "/nowhere/blog", "hook_event_name": "Stop",
                "stop_hook_active": false, "last_assistant_message": answer });
            let mut sessions = Sessions::default();
            sessions.apply(&translate(&hook, 5).unwrap());
            sessions.list()[0].state.clone()
        };
        let ready = |asks| State::Ready { reason: ReadyReason::Finished, asks };
        // Only both ends of a long answer arrive, and that's enough.
        assert_eq!(state(&format!("{}\n\nShould I push it?", "It works. ".repeat(900))), ready(true));
        assert_eq!(state("Why? The port was taken. It works now."), ready(false));
    }

    #[test]
    fn a_command_and_its_failure() {
        let input = json!({ "command": "npm test", "description": "Run tests" });
        let started =
            kind(json!({ "hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": input }));
        assert!(
            matches!(started, Some(Kind::ToolStarted { activity: Activity::RunningCommand, summary, .. }) if summary == "npm test")
        );
        for (error, reason) in [
            ("Exit code 1\nboom", FailureReason::CommandFailed),
            ("Command timed out after 2m 0s", FailureReason::TimedOut),
        ] {
            let hook = json!({ "hook_event_name": "PostToolUseFailure", "tool_name": "Bash", "tool_input": input, "error": error });
            assert!(
                matches!(kind(hook), Some(Kind::ToolCompleted { failure: Some(f), .. }) if f.reason == reason)
            );
        }
    }

    #[test]
    fn everything_that_needs_you() {
        let need = |hook| match kind(hook) {
            Some(Kind::InputRequired { reason, about }) => (reason, about),
            other => panic!("{other:?}"),
        };
        let ask = json!({ "hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": { "questions": [{ "question": "Which one?" }] } });
        assert_eq!(need(ask), (NeedReason::Question, "Which one?".into()));
        let permission = json!({ "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": { "command": "rm x" } });
        assert_eq!(need(permission), (NeedReason::Permission, "rm x".into()));
        let link = json!({ "hook_event_name": "Elicitation", "mode": "url", "message": "Sign in" });
        assert_eq!(need(link), (NeedReason::OpenLink, "Sign in".into()));
    }

    #[test]
    fn why_it_is_stuck() {
        for (error, reason) in [
            ("rate_limit", StuckReason::UsageLimit),
            ("server_error", StuckReason::ServiceDown),
            ("something_new", StuckReason::Other),
        ] {
            let hook = json!({ "hook_event_name": "StopFailure", "error": error });
            assert!(matches!(kind(hook), Some(Kind::ErrorOccurred { reason: r, .. }) if r == reason));
        }
    }

    #[test]
    fn unknown_and_unimportant_hooks_are_ignored() {
        assert_eq!(kind(json!({ "hook_event_name": "SomethingNew" })), None);
        assert_eq!(kind(json!({ "hook_event_name": "SessionStart", "source": "compact" })), None);
        assert_eq!(translate(&json!({}), 5), None);
    }

    #[test]
    fn connecting_and_disconnecting_leaves_everything_else_as_it_was() {
        let folder = std::env::temp_dir().join(format!("clankemon-settings-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("settings.json");
        let before = json!({
            "zebra": 1,
            "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "beep" }] }] },
            "apple": { "b": 1, "a": 2 },
        });
        let text = serde_json::to_string_pretty(&before).unwrap() + "\n";
        std::fs::write(&file, &text).unwrap();
        let command = Path::new("/opt/clankemon-hook");

        assert!(!is_connected(&file));
        connect(&file, command).unwrap();
        connect(&file, command).unwrap();
        assert!(is_connected(&file));
        let now: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(now["hooks"]["Stop"].as_array().unwrap().len(), 2, "ours only once, next to yours");
        assert_eq!(now["hooks"]["SessionStart"][0]["hooks"][0]["async"], true);

        disconnect(&file).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        std::fs::write(&file, "{ broken").unwrap();
        assert!(connect(&file, command).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ broken");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
