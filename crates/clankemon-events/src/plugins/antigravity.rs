//! Antigravity CLI, which took the place of Gemini CLI, has its own kind of hooks: each program has its own part in one
//! file, and the fields have other names. We give them the names of Claude Code, and the rest is the same.
//! The format: https://antigravity.google/docs/hooks. Checked with Antigravity CLI 1.6.4, without an account.

use std::path::Path;

use anyhow::{Context as _, Result, ensure};
use serde_json::{Map, Value, json};

use super::{
    Harness, hooks_file,
    like_claude::{self, Own, Row, finished, stopped},
    own_plugin::stuck_reason,
};
use crate::event::Kind;

pub const HARNESS: Harness = Harness {
    id: ROW.id,
    name: "Antigravity",
    update: "agy update",
    how: "adds a few lines to its hooks",
    waits: "Antigravity waits until our program is done. That takes a few thousandths of a second, and never longer than \
            a second. It wants an answer, so our program says {}, which means that it has nothing to say.",
    after_connecting: "Sessions that are already open need a restart.",
    limits: "It tells us when it has a question for you, but not when it needs your permission, or when you stop it.",
    answer: "{}",
    command: "agy",
    // The first version whose reports say which event they're about.
    oldest: [1, 5, 4],
    folder: || Ok(std::env::home_dir().context("this user has no home folder")?.join(".gemini/config")),
    usual_folder: ".gemini/config",
    file: "hooks.json",
    connect,
    disconnect,
    is_connected: |file| hooks_file::look(file).is_some_and(|settings| is_ours(&settings[crate::us().name])),
    events: |hook, at| as_claude(hook).and_then(|hook| ROW.translate(&hook, at)).into_iter().collect(),
};

const ROW: Row = Row {
    id: "antigravity",
    hooks: &["SessionStart", "PreInvocation", "PreToolUse", "PostToolUse", "Stop"],
    tools: &[
        ("run_command", "Bash"),
        ("read_file", "Read"),
        ("write_file", "Write"),
        ("edit_file", "Edit"),
        ("search_web", "WebSearch"),
        ("invoke_subagent", "Agent"),
        ("ask_question", "AskUserQuestion"),
    ],
    own: |hook| match hook["hook_event_name"].as_str() {
        // "generating and executing: Error 401, Message: ..."
        Some("StopFailure") => {
            let message = hook["error"].as_str().unwrap_or_default();
            let status =
                message.split_once("Error ").and_then(|(_, rest)| rest.get(..3)?.parse::<u64>().ok());
            Own::Is(Kind::ErrorOccurred {
                reason: stuck_reason(&json!({ "message": message, "status": status })),
                message: super::ends(message, 400, 100),
            })
        }
        Some("Stop") => Own::Is(finished(&answer(hook).unwrap_or_default())),
        Some("Interrupt") => Own::Is(stopped()),
        _ => Own::Same,
    },
    hook: |command, _| {
        let windows = like_claude::is_for_windows(command);
        let line = like_claude::line(&command.to_string_lossy(), ROW.id, windows, for_cmd);
        json!({ "type": "command", "command": line, "timeout": 2 })
    },
};

/// It gives the line to `cmd.exe`, and doesn't say how. With quotes, a space only works in some of the ways, and with
/// this it works in all of them.
fn for_cmd(program: &str) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || "\\/:._-".contains(c);
    program.chars().flat_map(|c| (!is_plain(c)).then_some('^').into_iter().chain([c])).collect()
}

/// The same report as Claude Code would write it. Nothing if it doesn't matter to us.
fn as_claude(hook: &Value) -> Option<Value> {
    let text = |key: &str| hook[key].as_str().unwrap_or_default();
    let id = hook["conversationId"].as_str()?;
    let session = hook["rootConversationId"].as_str().filter(|root| !root.is_empty()).unwrap_or(id);
    let is_helper = session != id;
    let cwd = Some(text("cwd")).filter(|cwd| !cwd.is_empty()).or(hook["workspacePaths"][0].as_str())?;
    let (name, more) = match text("hookEventName") {
        "SessionStart" if !is_helper => ("SessionStart", json!({})),
        // It asks the model again and again in a turn. The first time is your message.
        "PreInvocation" if !is_helper && hook["invocationNum"] == 0 && is_from_you(hook) => {
            ("UserPromptSubmit", json!({ "prompt": text("lastUserInput") }))
        }
        "PreToolUse" => ("PreToolUse", tool(hook)),
        "PostToolUse" => {
            let mut more = tool(hook);
            let (code, said) = how_it_ended(text("result"));
            let error = Some(text("error")).filter(|error| !error.is_empty());
            let error = error.or((code != 0).then_some(said));
            more["tool_response"] = json!({ "stdout": said });
            more["error"] = error.into();
            (if error.is_some() { "PostToolUseFailure" } else { "PostToolUse" }, more)
        }
        "Stop" if is_helper => return None,
        "Stop" => match (text("terminationReason"), text("error")) {
            ("USER_CANCELED", _) => ("Interrupt", json!({})),
            ("ERROR", error) => ("StopFailure", json!({ "error": error })),
            // Something may go on in the background, such as a server, but it's your turn.
            _ => ("Stop", json!({})),
        },
        _ => return None,
    };
    let mut report = json!({
        "hook_event_name": name,
        "session_id": session,
        "cwd": cwd,
        "agent_id": is_helper.then_some(id),
        "transcript_path": hook["transcriptPath"],
    });
    report.as_object_mut()?.extend(more.as_object()?.clone());
    Some(report)
}

fn tool(hook: &Value) -> Value {
    let args = &hook["toolCall"]["args"];
    let mut input = args.as_object().cloned().unwrap_or_default();
    for (theirs, claudes) in
        [("CommandLine", "command"), ("Path", "file_path"), ("Role", "description"), ("ToolName", "name")]
    {
        if let Some(value) = input.remove(theirs) {
            input.insert(claudes.into(), value);
        }
    }
    json!({ "tool_name": hook["toolCall"]["name"], "tool_input": input })
}

/// "Command exited with code 3.\n\nCommand output:\nboom". A command that ends with an error isn't one for Antigravity.
fn how_it_ended(result: &str) -> (i64, &str) {
    let ended = result.strip_prefix("Command exited with code ").and_then(|rest| {
        let (code, said) = rest.split_once('.')?;
        Some((code.parse().ok()?, said.trim_start().trim_start_matches("Command output:").trim()))
    });
    ended.unwrap_or((0, result))
}

/// When a helper in the background is done, the agent goes on by itself, and the report has your last message again.
/// Only the file of the session says who woke it. If we can't read that, it was you.
fn is_from_you(hook: &Value) -> bool {
    last_step(hook, |_| true).is_none_or(|step| step["type"] == "USER_INPUT")
}

/// The report doesn't have the answer of the agent.
fn answer(hook: &Value) -> Option<String> {
    let step = last_step(hook, |step| step["type"] == "PLANNER_RESPONSE")?;
    step["content"].as_str().map(Into::into)
}

fn last_step(hook: &Value, is_it: impl Fn(&Value) -> bool) -> Option<Value> {
    let file = hook["transcriptPath"].as_str().or(hook["transcript_path"].as_str())?;
    let end = super::end_of(Path::new(file), 256 * 1024)?;
    let mut steps = end.lines().rev().filter_map(|line| serde_json::from_str::<Value>(line).ok());
    steps.find(is_it)
}

/// Our part of the file has our name.
fn connect(file: &Path, command: &Path) -> Result<()> {
    let ours = ROW.hooks.iter().map(|event| {
        let hook = (ROW.hook)(command, event);
        let is_for_tools = event.ends_with("ToolUse");
        let list = if is_for_tools { json!([{ "matcher": "*", "hooks": [hook] }]) } else { json!([hook]) };
        (event.to_string(), list)
    });
    let ours = Value::Object(ours.collect::<Map<_, _>>());
    let name = crate::us().name;
    let before = hooks_file::look(file).unwrap_or_default();
    let is_new = before[name].is_null();
    ensure!(
        is_new || is_ours(&before[name]),
        "{} has a part with our name that isn't from us",
        file.display()
    );
    hooks_file::change(file, is_new, |settings| {
        settings.insert(name.into(), ours);
        Ok(())
    })
}

fn disconnect(file: &Path) -> Result<()> {
    if !(HARNESS.is_connected)(file) {
        return Ok(());
    }
    hooks_file::take_out(file, |settings| {
        settings.shift_remove(crate::us().name);
        Ok(())
    })
}

fn is_ours(part: &Value) -> bool {
    let lists = part.as_object().into_iter().flat_map(|events| events.values()).filter_map(Value::as_array);
    let mut hooks = lists.flatten().flat_map(|item| match item["hooks"].as_array() {
        Some(hooks) => hooks.iter().collect(),
        None => vec![item],
    });
    hooks.any(|hook| ROW.is_ours(hook))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        plugins::testing::{connects, play, told},
        sessions::{Sessions, State},
    };

    #[test]
    fn follows_real_sessions() {
        assert_eq!(
            told(&play(&HARNESS)),
            [
                "session.start",
                "you: run-perm now",
                "Bash touch needs-permission.txt",
                "Bash done No output from the command.",
                "finished: ",
                "you: run-fail now",
                "Bash echo boom; exit 3",
                "command_failed",
                "finished: ",
                "you: run-ask now",
                "needs question: Which color?",
                "AskUserQuestion done ",
                "finished: ",
                "you: run-edit now",
                "Write /home/you/shop/notes.txt",
                "command_failed",
                "finished: ",
                "you: run-helper now",
                "Agent Role",
                "Agent done ",
                "finished: ",
                // It waits for your permission, and nothing says so.
                "  Bash echo hello",
                "you: run-401 now",
                "stuck: sign_in",
                "you: run-perm again",
                "Bash touch needs-permission.txt",
                // Another session, with a helper that needs no permission.
                "session.start",
                "you: run-helper now",
                "Agent Role",
                "Agent done ",
                "finished: ",
                "  Bash echo hello",
                "  Bash done hello",
                // The helper is done. The file of this session isn't here, so it counts as from you.
                "you: run-helper now",
                "finished: ",
            ]
        );
    }

    #[test]
    fn the_hand_is_up_until_you_answered_the_question() {
        let mut sessions = Sessions::default();
        let mut events = play(&HARNESS).into_iter();
        let mut raised = || {
            sessions.apply(&events.next().unwrap());
            matches!(sessions.list()[0].state, State::NeedsYou { .. })
        };
        let up: Vec<_> = (0..12).filter(|_| raised()).collect();
        assert_eq!(up, [10]);
    }

    #[test]
    fn the_file_of_the_session_says_who_woke_it_and_what_it_answered() {
        let file = std::env::temp_dir().join(format!("clankemon-antigravity-{}.jsonl", std::process::id()));
        let events = |name: &str, steps: &[&str]| {
            std::fs::write(&file, steps.join("\n")).unwrap();
            told(&HARNESS.events(
                &json!({
                    "hookEventName": name, "conversationId": "c", "rootConversationId": "c", "cwd": "",
                    "workspacePaths": ["/home/you/shop"], "invocationNum": 0, "lastUserInput": "Go on",
                    "terminationReason": "NO_TOOL_CALL", "transcriptPath": file,
                }),
                1,
            ))
        };
        let you = r#"{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","content":"Go on"}"#;
        let it = r#"{"step_index":3,"source":"MODEL","type":"PLANNER_RESPONSE","content":"It works now."}"#;
        assert_eq!(events("PreInvocation", &[it, you]), ["you: Go on"]);
        assert!(events("PreInvocation", &[you, it]).is_empty());
        assert_eq!(events("Stop", &[you, it]), ["finished: It works now."]);
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn has_its_own_part_in_the_file() {
        let connected = connects(&HARNESS, "{ \"lint\" : {\"Stop\":[{\"command\":\"beep\"}]} }");
        let ours = &connected["clankemon"];
        assert_eq!(ours["Stop"][0]["command"], "'/opt/a b/clankemon-hook' hook antigravity");
        assert_eq!(
            ours["PreToolUse"][0]["hooks"][0]["command"],
            "'/opt/a b/clankemon-hook' hook antigravity"
        );
        assert_eq!(ours["PreToolUse"][0]["matcher"], "*");
    }

    #[test]
    fn a_part_with_our_name_can_be_yours() {
        let file = std::env::temp_dir().join(format!("clankemon-antigravity-{}.json", std::process::id()));
        let yours = r#"{"clankemon":{"Stop":[{"command":"beep"}]}}"#;
        std::fs::write(&file, yours).unwrap();
        assert!(connect(&file, Path::new("/opt/clankemon-hook")).is_err());
        disconnect(&file).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), yours);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn a_space_in_the_path_works_in_every_way_to_start_cmd() {
        let line = like_claude::line(r"C:\Users\Jo Doe (x)\clankemon-hook.exe", "antigravity", true, for_cmd);
        assert_eq!(line, r"C:\Users\Jo^ Doe^ ^(x^)\clankemon-hook.exe hook antigravity");
        assert!(ROW.is_ours(&json!({ "command": line })));
    }
}
