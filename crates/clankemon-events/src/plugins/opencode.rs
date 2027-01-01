//! OpenCode has no hooks that run a program. It loads small plugins in JavaScript, so we give it one:
//! `opencode.js`. That one follows OpenCode's own events, and hands `clankemon-hook hook opencode` short reports.
//! The format of its events: https://opencode.ai/docs/plugins. Checked with OpenCode 1.16.0, 1.17.13,
//! 1.19.6, and 2.6.7. Version 1 and version 2 have different events, and the plugin knows both.

use std::path::Path;

use anyhow::Result;
use serde_json::Value;

use super::{
    Harness,
    own_plugin::{Plugin, disconnect, is_connected},
};
use crate::event::Event;

pub const NAME: &str = "opencode";

pub const HARNESS: Harness = Harness {
    id: NAME,
    name: "OpenCode",
    update: "opencode upgrade",
    how: "Adds a plugin file to OpenCode",
    waits: "OpenCode doesn\u{2019}t wait for the plugin.",
    after_connecting: "Open sessions may need a restart.",
    limits: "",
    answer: "",
    command: "opencode",
    // The first version that tells a plugin when you quit.
    oldest: [1, 16, 0],
    folder: || Ok(super::folder("XDG_CONFIG_HOME", ".config")?.join("opencode")),
    usual_folder: ".config/opencode",
    file: "plugins/{us}.js",
    connect,
    disconnect,
    is_connected,
    events,
};

const PLUGIN: Plugin = Plugin {
    id: NAME,
    name: "OpenCode",
    text: include_str!("opencode.js"),
    tools: &[
        ("bash", "Bash"),
        ("shell", "Bash"),
        ("read", "Read"),
        ("edit", "Edit"),
        ("patch", "Edit"),
        ("apply_patch", "Edit"),
        ("write", "Write"),
        ("glob", "Glob"),
        ("grep", "Grep"),
        ("list", "LS"),
        ("webfetch", "WebFetch"),
        ("websearch", "WebSearch"),
        ("lsp", "LSP"),
        ("task", "Agent"),
        ("subagent", "Agent"),
        ("skill", "Skill"),
        ("todowrite", "TodoWrite"),
    ],
};

fn events(reports: &Value, _at: u64) -> Vec<Event> {
    PLUGIN.events(reports)
}

fn connect(file: &Path, command: &Path) -> Result<()> {
    PLUGIN.connect(file, command)
}

#[cfg(test)]
fn translate(report: &Value) -> Option<Event> {
    PLUGIN.translate(report)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    #[cfg(unix)]
    use crate::plugins::{own_plugin::tests::play, testing::told};
    use crate::{
        event::{Activity, FailureReason, Kind, NeedReason, ReadyReason, StuckReason},
        plugins::own_plugin::{stuck_reason, tests::folder},
        sessions::{Sessions, State},
    };

    fn kind(kind: &str, more: Value) -> Option<Kind> {
        let mut report = json!({ "at": 5, "type": kind, "session": "ses_1", "directory": "/tmp/project" });
        report.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        translate(&report).map(|event| event.kind)
    }

    #[test]
    #[cfg(unix)]
    fn follows_version_1() {
        let Some(events) = play(&PLUGIN, "opencode", "1") else { return };
        assert_eq!(
            told(&events),
            [
                "session.start",
                "you: run-perm now",
                "Bash touch needs-permission.txt",
                "needs permission: touch needs-permission.txt",
                "input.received",
                "Bash done (no output)",
                "finished: Done with it.",
                "you: run-perm again",
                "needs permission: touch needs-permission.txt",
                "Bash touch needs-permission.txt",
                "input.received",
                "denied",
                "stopped_by_you: ",
                "you: run-ask now",
                "needs question: Which color?",
                "input.received",
                "finished: You chose.",
                "you: run-slow now",
                "Bash sleep 20",
                "stopped_by_you: ",
                "you: run-helper now",
                "  helper general",
                "Agent Look",
                "  Bash echo child",
                "  Bash done child",
                "  subagent.ended",
                "Agent done ",
                "finished: The helper is done.",
                "you: run-401 now",
                "stuck: sign_in",
                "you: run-429 now",
                "stuck: usage_limit",
                "session.end",
            ]
        );
    }

    #[test]
    #[cfg(unix)]
    fn follows_version_2() {
        let Some(events) = play(&PLUGIN, "opencode", "2") else { return };
        assert_eq!(
            told(&events),
            [
                "session.start",
                "you: run-perm now",
                "Bash touch needs-permission.txt",
                "needs permission: touch needs-permission.txt",
                "input.received",
                "Bash done (no output, exit code 0)",
                "finished: Done with it.",
                "session.seen",
                "you: run-perm again",
                "Bash touch needs-permission.txt",
                "needs permission: touch needs-permission.txt",
                "input.received",
                "denied",
                "stopped_by_you: ",
                "session.seen",
                "you: run-slow now",
                "Bash sleep 20",
                "stopped_by_you: ",
                "session.seen",
                "you: run-helper now",
                "Agent Look",
                "  helper general",
                "Agent done ",
                "  Bash echo child",
                "  Bash done child",
                "finished: The helper is done.",
                "session.seen",
                "  subagent.ended",
                "finished: The helper is done.",
                "session.seen",
                "you: ask me",
                "needs question: Which color?",
                "input.received",
                "needs open_link: Sign in to Linear",
                "input.received",
                "finished: Then without it.",
                "stuck: sign_in",
                "session.end",
            ]
        );
    }

    #[test]
    fn tools_have_the_same_names_as_in_claude_code() {
        let call = json!({ "tool": "shell", "input": { "command": "npm test", "description": "Runs it" } });
        assert_eq!(
            kind("tool.started", call),
            Some(Kind::ToolStarted {
                tool: "Bash".into(),
                activity: Activity::RunningCommand,
                summary: "npm test".into()
            })
        );
        let patch = "*** Begin Patch\n*** Update File: src/a.rs\n@@\n-a\n+b\n*** End Patch";
        let call = json!({ "tool": "apply_patch", "input": { "patchText": patch } });
        assert_eq!(
            kind("tool.started", call),
            Some(Kind::ToolStarted {
                tool: "Edit".into(),
                activity: Activity::Editing,
                summary: "src/a.rs".into()
            })
        );
        assert_eq!(kind("something.new", json!({})), None);
    }

    #[test]
    fn says_why_a_tool_didnt_work() {
        let failure = |more: Value| {
            let mut report = json!({ "tool": "bash", "input": { "command": "npm test" }, "took": 20 });
            report.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            match kind("tool.ended", report) {
                Some(Kind::ToolCompleted { failure, took_ms: Some(20), .. }) => failure.map(|f| f.reason),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(failure(json!({ "output": "1 failed", "exit": 1 })), Some(FailureReason::CommandFailed));
        assert_eq!(failure(json!({ "output": "all passed", "exit": 0 })), None);
        let late = "<shell_metadata>\nshell tool terminated command after exceeding timeout 120000 ms.";
        assert_eq!(failure(json!({ "output": late, "exit": null })), Some(FailureReason::TimedOut));
        let rule = "The user has specified a rule which prevents you from using this specific tool call.";
        assert_eq!(failure(json!({ "error": rule })), Some(FailureReason::Denied));
        assert_eq!(kind("tool.ended", json!({ "tool": "bash", "error": "Tool execution aborted" })), None);
    }

    #[test]
    fn says_why_it_cant_go_on() {
        let reason = |report: Value| stuck_reason(&report);
        for (report, expected) in [
            (json!({ "error": "APIError", "status": 402, "message": "x" }), StuckReason::Billing),
            (
                json!({ "error": "APIError", "status": 529, "message": "Overloaded" }),
                StuckReason::ServiceDown,
            ),
            (json!({ "error": "provider.rate-limit", "message": "slow down" }), StuckReason::UsageLimit),
            (json!({ "error": "provider.quota", "message": "x" }), StuckReason::Billing),
            (json!({ "message": "Free usage exceeded, subscribe to Go" }), StuckReason::UsageLimit),
            (json!({ "error": "ProviderAuthError", "message": "no key" }), StuckReason::SignIn),
            (json!({ "error": "ContextOverflowError", "message": "too long" }), StuckReason::Other),
        ] {
            assert_eq!(reason(report.clone()), expected, "{report}");
        }
    }

    #[test]
    fn a_permission_can_arrive_before_its_tool() {
        let report = |at: u64, kind: &str| {
            json!({
                "at": at, "type": kind, "reason": "permission", "session": "ses_1", "directory": "/tmp/project",
                "tool": "bash", "input": { "command": "rm x" },
            })
        };
        let mut sessions = Sessions::default();
        let mut state_after = |reports: Value| {
            for event in events(&json!({ "reports": reports }), 0) {
                sessions.apply(&event);
            }
            sessions.list()[0].state.clone()
        };
        let asked = State::NeedsYou { reason: NeedReason::Permission, about: "rm x".into() };
        assert_eq!(state_after(json!([report(10_000, "asked"), report(10_003, "tool.started")])), asked);
        assert!(matches!(state_after(json!([report(20_000, "answered")])), State::Working { .. }));
        let end = json!([report(30_000, "stopped"), report(30_001, "tool.ended")]);
        assert_eq!(state_after(end), State::Ready { reason: ReadyReason::StoppedByYou, asks: false });
    }

    #[test]
    fn only_touches_its_own_file() {
        let folder = folder("connect");
        let file = folder.join("plugins/clankemon.js");
        connect(&file, Path::new(r"C:\a b\clankemon-hook.exe")).unwrap();
        assert!(is_connected(&file));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains(r#"const PROGRAM = "C:\\a b\\clankemon-hook.exe""#));
        let all: Vec<_> = std::fs::read_dir(folder.join("plugins")).unwrap().collect();
        assert_eq!(all.len(), 1, "nothing else may stay there, because OpenCode loads what it finds");
        connect(&file, Path::new("/opt/clankemon-hook")).unwrap();
        disconnect(&file).unwrap();
        assert!(!file.exists());
        disconnect(&file).unwrap();

        std::fs::write(&file, "export default {}").unwrap();
        assert!(!is_connected(&file));
        assert!(connect(&file, Path::new("/opt/clankemon-hook")).is_err());
        disconnect(&file).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "export default {}");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
