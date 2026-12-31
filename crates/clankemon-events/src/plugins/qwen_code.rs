//! Qwen Code has the hooks of Claude Code, with its own names for the tools.
//! The format: https://qwenlm.github.io/qwen-code-docs/en/users/features/hooks/. Checked with Qwen Code 0.32.0.

use std::{path::Path, time::Duration};

use serde_json::{Value, json};

use super::{
    Harness,
    like_claude::{Own, Row, stopped},
};

pub const HARNESS: Harness = Harness {
    id: ROW.id,
    name: "Qwen Code",
    update: "npm install -g @qwen-code/qwen-code",
    how: "Adds hooks to Qwen Code\u{2019}s settings",
    waits: "Qwen Code doesn\u{2019}t wait for the hooks.",
    after_connecting: "Restart open sessions.",
    limits: "",
    answer: "",
    command: "qwen",
    // The first version that starts a hook without a shell.
    oldest: [0, 29, 2],
    folder: || super::folder("QWEN_HOME", ".qwen"),
    usual_folder: ".qwen",
    file: "settings.json",
    connect: |file, command| ROW.connect(file, command),
    disconnect: |file| ROW.disconnect(file),
    is_connected: |file| ROW.is_connected(file),
    events: |hook, at| ROW.translate(hook, at).into_iter().collect(),
};

const ROW: Row = Row {
    id: "qwen-code",
    hooks: &[
        "SessionStart",
        "SessionEnd",
        "UserPromptSubmit",
        "PreToolUse",
        "PostToolUse",
        "PostToolUseFailure",
        "PermissionRequest",
        "PermissionDenied",
        "Notification",
        "Stop",
        "StopFailure",
        "SubagentStart",
        "SubagentStop",
        "PreCompact",
    ],
    tools: &[
        ("run_shell_command", "Bash"),
        ("read_file", "Read"),
        ("list_directory", "LS"),
        ("glob", "Glob"),
        ("grep_search", "Grep"),
        ("write_file", "Write"),
        ("edit", "Edit"),
        ("notebook_edit", "NotebookEdit"),
        ("web_fetch", "WebFetch"),
        ("web_search", "WebSearch"),
        ("lsp", "LSP"),
        ("tool_search", "ToolSearch"),
        ("agent", "Agent"),
        ("ask_user_question", "AskUserQuestion"),
        ("exit_plan_mode", "ExitPlanMode"),
        ("skill", "Skill"),
        ("todo_write", "TodoWrite"),
    ],
    own: |hook| match hook["hook_event_name"].as_str() {
        // It waits for your next message. After a turn, `Stop` said that already.
        Some("Notification") => {
            (hook["notification_type"] == "idle_prompt" && was_stopped(hook)).then(stopped).into()
        }
        // You stopped it, and the next one says so.
        Some("PostToolUseFailure") if hook["is_interrupt"] == true => Own::Nothing,
        // Nothing would say that it's over.
        Some("PreCompact") if hook["trigger"] == "manual" => Own::Nothing,
        _ => Own::Same,
    },
    hook: |command, _| {
        json!({
            "type": "command",
            "command": command.to_string_lossy(),
            "args": ["hook", ROW.id],
            "async": true,
        })
    },
};

/// There's no event for it. But when you refuse a tool or stop it, that's the last thing in the file of the session.
/// Without that file, we don't know.
fn was_stopped(hook: &Value) -> bool {
    let Some(file) = hook["transcript_path"].as_str().map(Path::new) else { return false };
    // It's written about 50 ms after the hook starts. Until then, the last thing is the call of the tool.
    for _ in 0..6 {
        let last = last_said(file).unwrap_or_default();
        let parts = last["message"]["parts"].as_array().map(Vec::as_slice).unwrap_or_default();
        if last["type"] == "tool_result" {
            let error = parts.first().and_then(|part| part["functionResponse"]["response"]["error"].as_str());
            return error.is_some_and(|error| error.starts_with("[Operation Cancelled]"));
        }
        if !parts.iter().any(|part| part["functionCall"].is_object()) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    false
}

fn last_said(file: &Path) -> Option<Value> {
    let end = super::end_of(file, 256 * 1024)?;
    let mut lines = end.lines().rev().filter_map(|line| serde_json::from_str::<Value>(line).ok());
    lines.find(|line| line["type"] != "system")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::testing::{connects, play, told};

    #[test]
    fn follows_a_real_session() {
        assert_eq!(
            told(&play(&HARNESS)),
            [
                "session.start",
                "you: run-perm now",
                "Bash touch needs-permission.txt",
                "needs permission: touch needs-permission.txt",
                "Bash done ",
                "finished: Done with it.",
                // You refuse. The file of this session isn't here, so nothing says that it's over.
                "you: run-perm again",
                "Bash touch needs-permission.txt",
                "needs permission: touch needs-permission.txt",
                "you: run-fail now",
                "Bash echo boom; exit 3",
                "needs permission: echo boom; exit 3",
                "command_failed",
                "finished: Done with it.",
                "you: run-ask now",
                "needs question: Which color?",
                "AskUserQuestion done ",
                "finished: Done with it.",
                "you: run-edit now",
                "Write /home/you/shop/notes.txt",
                "finished: Done with it.",
                "you: run-slow now",
                "Bash tail -f /dev/null",
                "you: run-helper now",
                "ToolSearch select:agent",
                "ToolSearch done ",
                "Agent Look around",
                "needs permission: Look around",
                "  helper general-purpose",
                "Agent done ",
                "finished: Done with it.",
                "  Bash echo hello",
                "  Bash done hello",
                "  subagent.ended",
                "finished: Done with it.",
                "session.end",
            ]
        );
    }

    #[test]
    fn knows_from_the_file_of_the_session_that_you_stopped_it() {
        let file = std::env::temp_dir().join(format!("clankemon-qwen-{}.jsonl", std::process::id()));
        let last = |lines: &[&str], notification: &str| {
            std::fs::write(&file, lines.join("\n")).unwrap();
            let hook = json!({
                "hook_event_name": "Notification", "notification_type": notification,
                "session_id": "s", "cwd": "/home/you/shop", "transcript_path": file,
            });
            told(&HARNESS.events(&hook, 1))
        };
        let said = r#"{"type":"assistant","message":{"parts":[{"text":"Done with it."}]}}"#;
        let refused = r#"{"type":"tool_result","message":{"role":"user","parts":[{"functionResponse":{"id":"call_1","name":"run_shell_command","response":{"error":"[Operation Cancelled] Reason: User did not allow tool call"}}}]}}"#;
        let system = r#"{"type":"system","subtype":"file_history_snapshot"}"#;
        assert_eq!(last(&[said, refused, system, ""], "idle_prompt"), ["stopped_by_you: "]);
        assert!(last(&[said, refused], "permission_prompt").is_empty());
        assert!(last(&[refused, said], "idle_prompt").is_empty(), "it went on after that");
        assert!(last(&["not json"], "idle_prompt").is_empty());
        // The answer to the call is only written a moment later.
        let call = r#"{"type":"assistant","message":{"parts":[{"functionCall":{"id":"call_1","name":"run_shell_command"}}]}}"#;
        let (later, all) = (file.clone(), [call, refused].join("\n"));
        let writes = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            std::fs::write(later, all).unwrap();
        });
        assert_eq!(last(&[said, call], "idle_prompt"), ["stopped_by_you: "]);
        writes.join().unwrap();
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn connects_in_its_settings() {
        let connected = connects(&HARNESS, "{\"theme\":\"dark\",\"hooks\":{\"Stop\":[ ]}}");
        let hook = &connected["hooks"]["Stop"][0]["hooks"][0];
        assert_eq!(hook["command"], "/opt/a b/clankemon-hook");
        assert_eq!((&hook["args"], &hook["async"]), (&json!(["hook", "qwen-code"]), &json!(true)));
    }
}
