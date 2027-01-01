//! Codex runs `clankemon-hook hook codex` on each of these events and hands it JSON.
//! The format: https://developers.openai.com/codex/hooks. Checked with Codex CLI 0.180.0.

use std::path::Path;

use anyhow::Result;
use serde_json::{Value, json};

use super::{
    Harness, ends,
    like_claude::{self, Own, Row},
};
use crate::event::{Event, Failure, FailureReason, Kind, NeedReason, StuckReason};

pub const NAME: &str = "codex";

pub const HARNESS: Harness = Harness {
    id: NAME,
    name: "Codex",
    update: "codex update",
    how: "Adds hooks to Codex",
    waits: "Codex only waits for the hooks when you quit, for three seconds at most.",
    after_connecting: "When Codex starts, it asks about new hooks. Choose \u{201c}Trust all and continue\u{201d}.",
    limits: "",
    answer: "",
    command: "codex",
    // The first version that reports each request to the model. Without it, we can't see a limit.
    oldest: [0, 164, 0],
    folder: || super::folder("CODEX_HOME", ".codex"),
    usual_folder: ".codex",
    file: "hooks.json",
    connect,
    disconnect: |file| ROW.disconnect(file),
    is_connected: |file| ROW.is_connected(file),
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
        "PermissionRequest",
        "PostModelRequest",
        "Stop",
        "Interrupt",
        "SubagentStart",
        "SubagentStop",
        "PreCompact",
    ],
    tools: &[("apply_patch", "Edit"), ("spawn_agent", "Agent"), ("view_image", "Read")],
    own: |hook| match hook["hook_event_name"].as_str() {
        Some("PreToolUse") if hook["tool_name"] == "request_user_input" => {
            Own::Is(Kind::InputRequired { reason: NeedReason::Question, about: ROW.summary(hook) })
        }
        Some("PostToolUse") => Own::Is(completed(hook)),
        Some("PostModelRequest") => after_request(hook).into(),
        _ => Own::Same,
    },
    // With `async`, Codex never waits for us. At the end of a session it can't do that.
    hook: |command, event| {
        let windows = like_claude::is_for_windows(command);
        let command = command_line(&command.to_string_lossy(), windows);
        match event {
            "SessionEnd" => json!({ "type": "command", "command": command, "timeout": 3 }),
            "Interrupt" => json!({ "type": "command", "command": command, "async": true, "timeout": 3 }),
            _ => json!({ "type": "command", "command": command, "async": true, "timeout": 10 }),
        }
    },
};

fn events(hook: &Value, at: u64) -> Vec<Event> {
    translate(hook, at).into_iter().collect()
}

/// Turns one hook into our event. Gives nothing for hooks that don't matter to us.
fn translate(hook: &Value, at: u64) -> Option<Event> {
    ROW.translate(hook, at)
}

/// Codex only calls this hook when a tool did its work. A command that ends with an error counts as that too.
fn completed(hook: &Value) -> Kind {
    let is_command = ROW.tool(hook) == "Bash";
    let output = hook["tool_response"].as_str().filter(|_| is_command).unwrap_or_default();
    let failed = is_command && exit_code(hook).is_some_and(|code| code != 0);
    Kind::ToolCompleted {
        tool: ROW.tool(hook).into(),
        summary: ROW.summary(hook),
        output: ends(output, 100, 500),
        failure: failed
            .then(|| Failure { reason: FailureReason::CommandFailed, message: ends(output, 200, 600) }),
        took_ms: None,
    }
}

/// The hook doesn't say how the command ended, but the file of the session does. Codex may change what's
/// in that file. Then we don't know it anymore, and the command counts as one that worked.
fn exit_code(hook: &Value) -> Option<i64> {
    const END: u64 = 4 * 1024 * 1024;
    let id = hook["tool_use_id"].as_str()?;
    let file = super::end_of(Path::new(hook["transcript_path"].as_str()?), END)?;
    let lines = file.lines().rev().filter(|line| line.contains("CommandExecution") && line.contains(id));
    let mut items = lines.filter_map(|line| {
        let line: Value = serde_json::from_str(line).ok()?;
        Some(line["payload"]["item"].clone())
    });
    items.find(|item| item["type"] == "CommandExecution" && item["id"] == id)?["exit_code"].as_i64()
}

/// Codex asks the model again and again during a turn. When a turn ends with an error, there's no `Stop`,
/// so we take it from the last request.
fn after_request(hook: &Value) -> Option<Kind> {
    if hook["status"] == "completed" {
        let used = &hook["token_usage"];
        let count = |key: &str| used[key].as_u64().unwrap_or(0);
        let tokens =
            count("input_tokens").saturating_sub(count("cached_input_tokens")) + count("output_tokens");
        return (tokens > 0).then_some(Kind::TokensUsed { tokens });
    }
    // A helper that can't go on tells the agent. And a summary in the background can fail without harm.
    let matters = hook["agent_id"].is_null() && hook["kind"] != "background_compaction";
    if hook["status"] != "failed" || !matters {
        return None;
    }
    let message = hook["error"].as_str().unwrap_or_default();
    // It tries again after these, five times. After all others it stops at once.
    let passes = [
        "unexpected status",
        "stream disconnected",
        "rate limit exceeded",
        "timed out",
        "timeout",
        "Connection failed",
        "error sending request",
        "high demand",
        "capacity",
    ];
    let can_pass = passes.iter().any(|part| message.contains(part)) && !message.contains("status 403");
    let gave_up = hook["attempt_number"].as_u64().is_none_or(|attempt| attempt > 5);
    (gave_up || !can_pass)
        .then(|| Kind::ErrorOccurred { reason: stuck_reason(message), message: ends(message, 400, 100) })
}

/// There's only a sentence, no code for the kind of error.
fn stuck_reason(message: &str) -> StuckReason {
    let has = |parts: &[&str]| parts.iter().any(|part| message.contains(part));
    if has(&["usage limit", "rate limit", "status 429"]) {
        StuckReason::UsageLimit
    } else if has(&["credits", "spend cap", "spend limit", "Quota exceeded", "upgrade to Plus", "status 402"])
    {
        StuckReason::Billing
    } else if has(&["status 401", "sign in", "log in", "refresh token", "refreshed"]) {
        StuckReason::SignIn
    } else if has(&[
        "status 5",
        "stream disconnected",
        "timed out",
        "Connection failed",
        "error sending",
        "high demand",
        "capacity",
    ]) {
        StuckReason::ServiceDown
    } else {
        StuckReason::Other
    }
}

fn connect(file: &Path, command: &Path) -> Result<()> {
    ROW.connect(file, command)
}

/// Codex gives this line to a shell. On Windows that's `cmd` or PowerShell, so it has to work in both.
fn command_line(program: &str, windows: bool) -> String {
    like_claude::line(program, NAME, windows, |program| format!("cmd /c call \"{program}\""))
}

#[cfg(test)]
fn is_ours(hook: &Value) -> bool {
    ROW.is_ours(hook)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        event::{Activity, ReadyReason},
        sessions::{Sessions, State},
    };

    /// One hook, with what every hook has.
    fn hook(name: &str, more: Value) -> Value {
        let mut hook = json!({
            "session_id": "01a2af4a-a12c-7011-98f3-48b6aae7c78d",
            "turn_id": "01a2af4a-a14a-7682-9f1d-d013fbba4195",
            "transcript_path": "/tmp/codex/sessions/rollout.jsonl",
            "cwd": "/tmp/project",
            "hook_event_name": name,
            "model": "gpt-5",
            "permission_mode": "default",
        });
        hook.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        hook
    }
    fn kind(name: &str, more: Value) -> Option<Kind> {
        translate(&hook(name, more), 1).map(|event| event.kind)
    }
    fn command(name: &str, command: &str) -> Value {
        hook(
            name,
            json!({ "tool_name": "Bash", "tool_input": { "command": command }, "tool_use_id": "call_1" }),
        )
    }
    fn failed(attempt: u64, error: &str) -> Option<Kind> {
        kind(
            "PostModelRequest",
            json!({ "kind": "sampling", "attempt_number": attempt, "status": "failed", "error": error, "token_usage": null }),
        )
    }
    fn after(hooks: &[(u64, Value)]) -> State {
        let mut sessions = Sessions::default();
        for (at, hook) in hooks {
            events(hook, *at).iter().for_each(|event| _ = sessions.apply(event));
        }
        sessions.list()[0].state.clone()
    }

    #[test]
    fn translates_what_you_and_the_agent_say() {
        let start = translate(&hook("SessionStart", json!({ "source": "resume" })), 7).unwrap();
        assert_eq!((start.at, start.harness.as_str(), start.project.as_str()), (7, "codex", "/tmp/project"));
        assert_eq!(start.kind, Kind::SessionStart { resumed: true });
        assert_eq!(kind("SessionStart", json!({ "source": "compact" })), None);
        assert_eq!(
            kind("UserPromptSubmit", json!({ "prompt": "fix the tests" })),
            Some(Kind::UserInput { text: "fix the tests".into() })
        );
        assert_eq!(
            kind("Stop", json!({ "stop_hook_active": false, "last_assistant_message": "It works." })),
            Some(Kind::TaskComplete { reason: ReadyReason::Finished, answer: "It works.".into() })
        );
        assert_eq!(
            kind("Interrupt", json!({})),
            Some(Kind::TaskComplete { reason: ReadyReason::StoppedByYou, answer: String::new() })
        );
        assert_eq!(
            kind("SessionEnd", json!({ "reason": "other" })),
            Some(Kind::SessionEnd { why: "other".into() })
        );
        assert_eq!(kind("SomethingNew", json!({})), None);
    }

    #[test]
    fn a_patch_is_an_edit_of_its_files() {
        let patch = "*** Begin Patch\n*** Add File: new.txt\n+hello\n*** End Patch";
        let call = json!({ "tool_name": "apply_patch", "tool_input": { "command": patch } });
        assert_eq!(
            kind("PreToolUse", call),
            Some(Kind::ToolStarted {
                tool: "Edit".into(),
                activity: Activity::Editing,
                summary: "new.txt".into()
            })
        );
    }

    #[test]
    fn a_question_needs_you_until_you_answered() {
        let question = json!({
            "tool_name": "request_user_input",
            "tool_input": { "questions": [{ "id": "q", "header": "Color", "question": "Which color?" }] },
        });
        let asked = (10_000, hook("PreToolUse", question.clone()));
        let about = "Which color?".to_string();
        assert_eq!(
            after(std::slice::from_ref(&asked)),
            State::NeedsYou { reason: NeedReason::Question, about }
        );
        let answered = (20_000, hook("PostToolUse", question));
        assert_eq!(after(&[asked, answered]), State::Working { activity: Activity::Thinking });
    }

    #[test]
    fn helpers_are_not_you() {
        let helper = json!({ "agent_id": "h1", "agent_type": "default", "prompt": "look around" });
        assert_eq!(kind("UserPromptSubmit", helper.clone()), None);
        assert_eq!(
            kind("SubagentStart", helper.clone()),
            Some(Kind::HelperStarted { name: "default".into() })
        );
        assert_eq!(translate(&hook("SubagentStop", helper), 1).unwrap().helper.as_deref(), Some("h1"));
        let call = json!({ "tool_name": "spawn_agent", "tool_input": { "message": "look around", "task_name": "look" } });
        assert_eq!(
            kind("PreToolUse", call),
            Some(Kind::ToolStarted {
                tool: "Agent".into(),
                activity: Activity::Helper,
                summary: "look around".into()
            })
        );
    }

    #[test]
    fn reads_in_the_file_of_the_session_how_a_command_ended() {
        let folder = std::env::temp_dir().join(format!("clankemon-codex-session-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("rollout.jsonl");
        let item = |id: &str, code: i64| {
            json!({ "type": "event_msg", "payload": { "type": "item_completed",
                "item": { "type": "CommandExecution", "id": id, "status": "failed", "exit_code": code } } })
        };
        std::fs::write(&file, format!("{}\n{}\nnot json\n", item("call_1", 3), item("call_2", 0))).unwrap();
        let ended = |id: &str| {
            let mut hook = command("PostToolUse", "npm test");
            hook["tool_use_id"] = json!(id);
            hook["transcript_path"] = json!(file);
            hook["tool_response"] = json!("out\nboom\n");
            match translate(&hook, 1).unwrap().kind {
                Kind::ToolCompleted { output, failure, .. } => (output, failure),
                other => panic!("{other:?}"),
            }
        };
        let failure = Failure { reason: FailureReason::CommandFailed, message: "out\nboom".into() };
        assert_eq!(ended("call_1"), ("out\nboom".into(), Some(failure)));
        assert_eq!(ended("call_2").1, None);
        assert_eq!(ended("call_3").1, None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn counts_tokens_without_the_ones_from_the_cache() {
        let used = json!({ "input_tokens": 100, "cached_input_tokens": 40, "output_tokens": 20, "total_tokens": 120 });
        let request = json!({ "kind": "sampling", "attempt_number": 1, "status": "completed", "error": null, "token_usage": used });
        assert_eq!(kind("PostModelRequest", request), Some(Kind::TokensUsed { tokens: 80 }));
    }

    #[test]
    fn is_stuck_only_when_codex_gives_up() {
        let reason = |attempt, error| match failed(attempt, error) {
            Some(Kind::ErrorOccurred { reason, .. }) => Some(reason),
            None => None,
            other => panic!("{other:?}"),
        };
        let limit = "You\u{2019}ve hit your usage limit. Upgrade to Pro (https://chatgpt.com/explore/pro), visit https://chatgpt.com/settings/usage to purchase more credits or try again later.";
        assert_eq!(reason(1, limit), Some(StuckReason::UsageLimit));
        assert_eq!(
            reason(1, "Your workspace is out of credits. Add credits to continue."),
            Some(StuckReason::Billing)
        );
        assert_eq!(
            reason(1, "Codex ran out of room in the model's context window."),
            Some(StuckReason::Other)
        );
        for (error, expected) in [
            ("unexpected status 401 Unauthorized: x, url: http://localhost", StuckReason::SignIn),
            ("unexpected status 402 Payment Required: x, url: http://localhost", StuckReason::Billing),
            ("unexpected status 500 Internal Server Error: x", StuckReason::ServiceDown),
            ("stream disconnected before completion: x", StuckReason::ServiceDown),
        ] {
            assert_eq!(reason(1, error), None);
            assert_eq!(reason(6, error), Some(expected));
        }
        let helper = json!({ "agent_id": "h1", "attempt_number": 1, "status": "failed", "error": limit });
        assert_eq!(kind("PostModelRequest", helper), None);
        assert_eq!(kind("PostModelRequest", json!({ "status": "cancelled", "error": null })), None);
    }

    #[test]
    fn hooks_in_the_wrong_order_dont_change_what_it_does() {
        let prompt = || hook("UserPromptSubmit", json!({ "prompt": "go" }));
        let start = || hook("SessionStart", json!({ "source": "startup" }));
        // Codex runs these two in the same moment.
        assert!(matches!(after(&[(1000, prompt()), (1002, start())]), State::Working { .. }));
        assert!(matches!(after(&[(1000, start()), (1000, prompt())]), State::Working { .. }));
        let stop = || hook("Stop", json!({ "last_assistant_message": "Done." }));
        let late = after(&[(1000, prompt()), (5000, stop()), (5003, command("PostToolUse", "ls"))]);
        assert_eq!(late, State::Ready { reason: ReadyReason::Finished, asks: false });
    }

    #[test]
    fn a_permission_is_over_when_the_command_ran_or_you_refused() {
        let ask = [(10_000, command("PreToolUse", "rm x")), (10_002, command("PermissionRequest", "rm x"))];
        assert_eq!(after(&ask), State::NeedsYou { reason: NeedReason::Permission, about: "rm x".into() });
        let with = |next: Value| after(&[&ask[..], &[(20_000, next)]].concat());
        assert!(matches!(with(command("PostToolUse", "rm x")), State::Working { .. }));
        assert_eq!(
            with(hook("Interrupt", json!({}))),
            State::Ready { reason: ReadyReason::StoppedByYou, asks: false }
        );
    }

    #[test]
    fn the_command_works_in_each_shell() {
        assert_eq!(command_line("/opt/clankemon-hook", false), "/opt/clankemon-hook hook codex");
        assert_eq!(
            command_line("/opt/it's me/clankemon-hook", false),
            r"'/opt/it'\''s me/clankemon-hook' hook codex"
        );
        assert_eq!(command_line(r"C:\x\clankemon-hook.exe", true), r"C:\x\clankemon-hook.exe hook codex");
        assert_eq!(
            command_line(r"C:\a b\clankemon-hook.exe", true),
            r#"cmd /c call "C:\a b\clankemon-hook.exe" hook codex"#
        );
        for (program, windows) in [
            ("/opt/clankemon-hook", false),
            ("/opt/it's me/clankemon-hook", false),
            (r"C:\x\clankemon-hook.exe", true),
            (r"C:\a b\clankemon-hook.exe", true),
        ] {
            assert!(is_ours(&json!({ "command": command_line(program, windows) })));
        }
        assert!(!is_ours(&json!({ "command": "/opt/other hook codex" })));
        assert!(!is_ours(&json!({ "command": "clankemon-hook hook claude-code" })));
    }

    #[test]
    fn connecting_keeps_your_own_hooks_and_what_you_trusted() {
        let folder = std::env::temp_dir().join(format!("clankemon-codex-hooks-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("hooks.json");
        let yours = json!({
            "description": "mine",
            "hooks": {
                "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }],
                "PreToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "check" }] }],
            },
        });
        std::fs::write(&file, serde_json::to_string_pretty(&yours).unwrap() + "\n").unwrap();
        let read = || std::fs::read_to_string(&file).unwrap();
        let before = read();

        connect(&file, Path::new("/opt/clankemon-hook")).unwrap();
        assert!((HARNESS.is_connected)(&file));
        let connected = read();
        let hooks: Value = serde_json::from_str(&connected).unwrap();
        // Codex trusts a hook at its place in the list, so ours come after yours.
        assert_eq!(hooks["hooks"]["Stop"][0], yours["hooks"]["Stop"][0]);
        assert_eq!(hooks["hooks"]["Stop"][1]["hooks"][0]["command"], "/opt/clankemon-hook hook codex");
        assert!(hooks["hooks"]["SessionEnd"][0]["hooks"][0]["async"].is_null());

        connect(&file, Path::new("/opt/clankemon-hook")).unwrap();
        assert_eq!(read(), connected);
        (HARNESS.disconnect)(&file).unwrap();
        assert_eq!(read(), before);
        assert!(!(HARNESS.is_connected)(&file));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
