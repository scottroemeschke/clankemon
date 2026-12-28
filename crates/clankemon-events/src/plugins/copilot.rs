//! GitHub Copilot CLI has the hooks of Claude Code when the names of the events are written as Claude Code writes them.
//! They're in a file of our own, which the agent in VS Code reads too.
//! The format: https://docs.github.com/en/copilot/reference/hooks-configuration. Checked with Copilot CLI 1.0.67 and
//! 1.0.129, without an account.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, ensure};
use serde_json::{Map, Value, json};

use super::{
    Harness, hooks_file,
    like_claude::{Own, Row, finished},
    own_plugin::stuck_reason,
    replace,
};
use crate::event::{Event, Failure, FailureReason, Kind, NeedReason};

pub const HARNESS: Harness = Harness {
    id: ROW.id,
    name: "GitHub Copilot",
    update: "copilot update",
    how: "puts one small file next to its hooks",
    waits: "Copilot waits until our program is done. That takes a few thousandths of a second, and never longer than a \
            second.",
    after_connecting: "Sessions that are already open need a restart.",
    limits: "It doesn\u{2019}t tell us when you stop it. Until your next message, it looks as if it still works.",
    answer: "",
    command: "copilot",
    // The first version where a tool goes on if a hook takes too long, and that we tried.
    oldest: [1, 0, 67],
    folder,
    usual_folder: ".copilot",
    file: "hooks/{us}.json",
    connect,
    disconnect,
    is_connected,
    events: |hook, at| events(hook, at, folder().ok().as_deref()).into_iter().collect(),
};

const ROW: Row = Row {
    id: "copilot",
    // Without `PreToolUse`: if our program is gone or fails there, Copilot refuses the tool. And without
    // `PermissionRequest`, because that one also comes when nobody is asked.
    hooks: &[
        "SessionStart",
        "SessionEnd",
        "UserPromptSubmit",
        "PostToolUse",
        "PostToolUseFailure",
        "Notification",
        "Stop",
        "ErrorOccurred",
        "PreCompact",
    ],
    // It uses the names of Claude Code by itself.
    tools: &[],
    own,
    hook: |command, _| {
        json!({
            "type": "command",
            "exec": command.to_string_lossy(),
            "args": ["hook", ROW.id],
            "timeoutSec": 2,
        })
    },
};

fn folder() -> Result<PathBuf> {
    super::folder("COPILOT_HOME", ".copilot")
}

fn own(hook: &Value) -> Own {
    let text = |key: &str| hook[key].as_str().unwrap_or_default();
    match text("hook_event_name") {
        // It tells the agent that a command in the background is done.
        "UserPromptSubmit" if text("prompt").starts_with("<system_notification>") => Own::Nothing,
        "Notification" => match text("notification_type") {
            // "Run command: npm test". The tool itself says the same without the start.
            "permission_prompt" => {
                let message = text("message");
                let about = message.split_once(": ").map_or(message, |(_, about)| about);
                Own::Is(Kind::InputRequired {
                    reason: NeedReason::Permission,
                    about: super::ends(about, 400, 100),
                })
            }
            "elicitation_dialog" => Own::Is(Kind::InputRequired {
                reason: NeedReason::Question,
                about: super::ends(text("message"), 400, 100),
            }),
            _ => Own::Nothing,
        },
        "PostToolUse" if hook["tool_name"] == "AskUserQuestion" => Own::Is(Kind::InputReceived),
        // A command that ends with an error counts as one that worked.
        "PostToolUse" => match hook["exit_code"].as_i64() {
            None | Some(0) => Own::Same,
            Some(_) => {
                let said = hook["tool_result"]["text_result_for_llm"].as_str().unwrap_or_default();
                let message = super::ends(said, 200, 600);
                let failure = Failure { reason: FailureReason::CommandFailed, message };
                Own::Is(ROW.completed(hook, Some(failure)))
            }
        },
        "Stop" => Own::Is(finished(&answer(hook).unwrap_or_default())),
        // It tries again by itself and doesn't say when it gives up. When it goes on, the next event says so.
        "ErrorOccurred" if hook["error_context"] == "model_call" => {
            let raw = hook["error"]["message"].as_str().unwrap_or_default();
            // Some services answer with JSON.
            let inner: Value = serde_json::from_str(raw).unwrap_or_default();
            let message = inner["message"].as_str().unwrap_or(raw);
            let status = inner["code"].as_u64().or(inner["status"].as_u64());
            Own::Is(Kind::ErrorOccurred {
                reason: stuck_reason(&json!({ "message": message, "status": status })),
                message: super::ends(message, 400, 100),
            })
        }
        // Nothing would say that it's over.
        "PreCompact" if hook["trigger"] == "manual" => Own::Nothing,
        "ErrorOccurred" => Own::Nothing,
        _ => Own::Same,
    }
}

fn events(hook: &Value, at: u64, folder: Option<&Path>) -> Option<Event> {
    let mut hook = hook.clone();
    // A question from inside of a helper comes in its other format.
    if hook["session_id"].is_null() {
        hook["session_id"] = hook["sessionId"].take();
    }
    if hook["agent_id"].is_string() {
        // A helper has its own session, and says who started it. That can be another helper, and then we don't know whose
        // session it is. What it does counts as the work of the agent, because its questions come as yours to answer too.
        let parent = hook["parent_agent_id"].as_str()?.to_string();
        let is_yours = folder.is_some_and(|f| f.join("session-state").join(&parent).is_dir());
        if !is_yours
            || !matches!(hook["hook_event_name"].as_str(), Some("PostToolUse" | "PostToolUseFailure"))
        {
            return None;
        }
        hook["session_id"] = parent.into();
        hook["agent_id"].take();
    }
    // How a command ended is only in the text, at the end: `<shellId: 2 completed with exit code 3>`.
    let said = hook["tool_result"]["text_result_for_llm"].as_str().unwrap_or_default().trim_end();
    if let Some((said, note)) = said.rsplit_once("<shellId: ")
        && let Some((_, code)) = note.trim_end_matches('>').split_once(" completed with exit code ")
        && let Ok(code) = code.parse::<i64>()
    {
        let said = said.to_string();
        hook["exit_code"] = code.into();
        hook["tool_result"]["text_result_for_llm"] = said.into();
    }
    ROW.translate(&hook, at)
}

/// The answer of the agent isn't in the hook, but in the file of the session.
fn answer(hook: &Value) -> Option<String> {
    let end = super::end_of(Path::new(hook["transcript_path"].as_str()?), 1024 * 1024)?;
    let lines = end.lines().rev().filter(|line| line.contains("\"assistant.message\""));
    let mut lines = lines.filter_map(|line| serde_json::from_str::<Value>(line).ok());
    let last = lines.find(|line| line["type"] == "assistant.message" && line["agentId"].is_null())?;
    last["data"]["content"].as_str().map(Into::into)
}

fn connect(file: &Path, command: &Path) -> Result<()> {
    let is_free = !file.exists() || is_connected(file);
    ensure!(is_free, "{} is there already, and it isn't from us, so we don't touch it", file.display());
    let hooks = ROW.hooks.iter().map(|name| (name.to_string(), json!([(ROW.hook)(command, name)])));
    let ours = json!({ "version": 1, "hooks": hooks.collect::<Map<_, _>>() });
    replace(file, &(serde_json::to_string_pretty(&ours)? + "\n"))
}

fn disconnect(file: &Path) -> Result<()> {
    if is_connected(file) {
        std::fs::remove_file(file).with_context(|| format!("can't remove {}", file.display()))?;
    }
    Ok(())
}

/// Only when nothing else is in the file.
fn is_connected(file: &Path) -> bool {
    let settings = hooks_file::look(file).unwrap_or_default();
    let Some(hooks) = settings["hooks"].as_object().filter(|hooks| !hooks.is_empty()) else { return false };
    hooks.values().all(|list| list.as_array().is_some_and(|list| list.iter().all(|h| ROW.is_ours(h))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        plugins::testing::{play, told},
        sessions::{Sessions, State},
    };

    #[test]
    fn follows_a_real_session() {
        assert_eq!(
            told(&play(&HARNESS)),
            [
                "session.start",
                "you: run-perm now",
                "needs permission: touch needs-permission.txt",
                "Bash done ",
                "finished: ",
                "you: run-fail now",
                "command_failed",
                "finished: ",
                "you: run-ask now",
                "needs question: Information requested",
                "input.received",
                "finished: ",
                "you: run-edit now",
                "command_failed",
                "finished: ",
                // What the agent writes to its helper isn't from you, and when the helper is done, the turn goes on.
                "you: run-helper now",
                "Agent done ",
                "finished: ",
                "you: run-401 now",
                "stuck: sign_in",
                "stuck: sign_in",
                "stuck: sign_in",
                "you: run-perm again",
                "needs permission: touch needs-permission.txt",
                "session.end",
                "session.start",
                "you: run-helper now",
                "needs permission: touch needs-permission.txt",
                "Agent done ",
                "finished: ",
                "session.end",
            ]
        );
    }

    /// When the hand goes up and down in the recording, and why.
    fn hand(events: impl Iterator<Item = Event>) -> Vec<(bool, String)> {
        let mut sessions = Sessions::default();
        let mut is_up = false;
        let mut all = Vec::new();
        for event in events {
            sessions.apply(&event);
            let now = sessions.list().iter().any(|s| matches!(s.state, State::NeedsYou { .. }));
            if std::mem::replace(&mut is_up, now) != now {
                all.push((now, event.kind.name()));
            }
        }
        all
    }

    #[test]
    fn the_hand_goes_down_when_you_answered() {
        let folder = std::env::temp_dir().join(format!("clankemon-copilot-home-{}", std::process::id()));
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hooks/copilot.jsonl");
        let text = std::fs::read_to_string(file).unwrap();
        let hooks: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        let events = || {
            let events = hooks.iter().enumerate().map(|(i, hook)| events(hook, i as u64, Some(&folder)));
            events.flatten().collect::<Vec<_>>()
        };
        let raised = |down: &str| [(true, "input.required".to_string()), (false, down.to_string())];
        let start = [raised("tool.completed"), raised("input.received"), raised("session.end")].concat();
        // Without the folder of the session, nobody knows whose helper it is. So the hand stays up until the end.
        assert_eq!(hand(events().into_iter()), [start.clone(), raised("task.complete").to_vec()].concat());
        let ids: std::collections::HashSet<_> = events().into_iter().map(|e| e.session).collect();
        assert_eq!(ids.len(), 2, "no session of a helper");
        for id in ids {
            std::fs::create_dir_all(folder.join("session-state").join(id)).unwrap();
        }
        assert_eq!(hand(events().into_iter()), [start, raised("tool.completed").to_vec()].concat());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn finds_the_answer_in_the_file_of_the_session() {
        let file = std::env::temp_dir().join(format!("clankemon-copilot-{}.jsonl", std::process::id()));
        let lines = [
            r#"{"type":"assistant.message","data":{"content":"I'll look."}}"#,
            r#"{"type":"assistant.message","data":{"content":"It works now."}}"#,
            r#"{"type":"assistant.message","agentId":"a","data":{"content":"I'm a helper."}}"#,
            r#"{"type":"assistant.turn_end","data":{}}"#,
        ];
        std::fs::write(&file, lines.join("\n")).unwrap();
        let hook = json!({
            "hook_event_name": "Stop", "session_id": "s", "cwd": "/home/you/shop", "transcript_path": file,
        });
        assert_eq!(told(&HARNESS.events(&hook, 1)), ["finished: It works now."]);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn only_you_start_a_turn() {
        let hook = json!({
            "hook_event_name": "UserPromptSubmit", "session_id": "s", "cwd": "/home/you/shop",
            "prompt": "<system_notification>\nShell command (shellId: 3) has completed.\n</system_notification>",
        });
        assert!(HARNESS.events(&hook, 1).is_empty());
    }

    #[test]
    fn writes_only_its_own_file() {
        let folder = std::env::temp_dir().join(format!("clankemon-copilot-{}", std::process::id()));
        let file = folder.join("hooks/clankemon.json");
        disconnect(&file).unwrap();
        for program in ["/opt/old/clankemon-hook", r"C:\a b\clankemon-hook.exe"] {
            connect(&file, Path::new(program)).unwrap();
            assert!(is_connected(&file));
        }
        let now: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(now["hooks"]["Stop"].as_array().unwrap().len(), 1);
        assert_eq!(now["hooks"]["Stop"][0]["exec"], r"C:\a b\clankemon-hook.exe");
        assert!(now["hooks"]["PreToolUse"].is_null(), "a failing one would stop your tools");
        disconnect(&file).unwrap();
        assert!(!file.exists() && folder.join("hooks").is_dir());
        // Broken, or with something else in it, it isn't ours.
        for other in ["{", "{}", r#"{"hooks":{"Stop":[{"type":"command","bash":"beep"}]}}"#] {
            std::fs::write(&file, other).unwrap();
            assert!(connect(&file, Path::new("/opt/clankemon-hook")).is_err() && !is_connected(&file));
            disconnect(&file).unwrap();
            assert_eq!(std::fs::read_to_string(&file).unwrap(), other);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
