//! One plugin for every harness that has Claude Code's kind of hooks: it starts a command on each event and hands it
//! JSON. A `Row` says what's different in one of them, and everything else is the same.
//! The format: https://code.claude.com/docs/en/hooks

use std::path::Path;

use anyhow::Result;
use serde_json::Value;

use super::{activity, ends, files_in_patch, hooks_file, is_our_program};
use crate::{
    event::{Event, Failure, FailureReason, Kind, NeedReason, ReadyReason, StuckReason},
    project,
};

pub struct Row {
    /// The harness, as in `Harness`.
    pub id: &'static str,
    /// The events that we ask for. Some warn you about a name that they don't know.
    pub hooks: &'static [&'static str],
    /// Their names for the tools, with the ones that Claude Code has for them.
    pub tools: &'static [(&'static str, &'static str)],
    /// What a report means if it isn't what it means in Claude Code.
    pub own: fn(&Value) -> Own,
    /// Our hook in their file, for one event.
    pub hook: fn(&Path, &str) -> Value,
}

pub enum Own {
    /// The same as in Claude Code.
    Same,
    Is(Kind),
    /// It doesn't matter to us.
    Nothing,
}

impl From<Option<Kind>> for Own {
    fn from(kind: Option<Kind>) -> Self {
        kind.map_or(Self::Nothing, Self::Is)
    }
}

impl Row {
    /// Turns one hook into our event. Gives nothing for hooks that don't matter to us.
    pub fn translate(&self, hook: &Value, at: u64) -> Option<Event> {
        let kind = match (self.own)(hook) {
            Own::Same => self.kind(hook)?,
            Own::Is(kind) => kind,
            Own::Nothing => return None,
        };
        Some(Event {
            at,
            harness: self.id.into(),
            session: hook["session_id"].as_str()?.into(),
            project: project::of(Path::new(hook["cwd"].as_str()?)).to_string_lossy().into_owned(),
            helper: hook["agent_id"].as_str().map(Into::into),
            processes: Vec::new(),
            kind,
        })
    }

    fn kind(&self, hook: &Value) -> Option<Kind> {
        let text = |key: &str| hook[key].as_str().unwrap_or_default().to_string();
        let tool = self.tool(hook);
        Some(match hook["hook_event_name"].as_str()? {
            "SessionStart" => match hook["source"].as_str() {
                // The same session goes on, so nothing starts.
                Some("compact") => return None,
                source => Kind::SessionStart { resumed: source == Some("resume") },
            },
            "SessionEnd" => Kind::SessionEnd { why: text("reason") },
            // The agent writes to its helpers, and that isn't you. And when one is done, the turn goes on.
            "UserPromptSubmit" | "Stop" if hook["agent_id"].is_string() => return None,
            "UserPromptSubmit" => Kind::UserInput { text: ends(&text("prompt"), 1500, 500) },
            "PreToolUse" => match tool {
                "AskUserQuestion" | "ExitPlanMode" => {
                    Kind::InputRequired { reason: NeedReason::Question, about: self.summary(hook) }
                }
                _ => Kind::ToolStarted {
                    activity: activity(tool),
                    tool: tool.into(),
                    summary: self.summary(hook),
                },
            },
            "PostToolUse" => self.completed(hook, None),
            "PostToolUseFailure" => {
                let message = text("error");
                let reason = match message.contains("timed out after") {
                    true => FailureReason::TimedOut,
                    false => FailureReason::CommandFailed,
                };
                self.completed(hook, Some(Failure { reason, message: ends(&message, 200, 600) }))
            }
            "PermissionDenied" => {
                self.completed(hook, Some(Failure { reason: FailureReason::Denied, message: text("reason") }))
            }
            // The question itself was already reported when the tool started.
            "PermissionRequest" if matches!(tool, "AskUserQuestion" | "ExitPlanMode") => return None,
            "PermissionRequest" => {
                Kind::InputRequired { reason: NeedReason::Permission, about: self.summary(hook) }
            }
            "Elicitation" => Kind::InputRequired {
                reason: if hook["mode"] == "url" { NeedReason::OpenLink } else { NeedReason::Question },
                about: text("message"),
            },
            "ElicitationResult" => Kind::InputReceived,
            "Stop" => finished(&text("last_assistant_message")),
            "Interrupt" => stopped(),
            "StopFailure" => Kind::ErrorOccurred {
                reason: match hook["error"].as_str().unwrap_or_default() {
                    "rate_limit" => StuckReason::UsageLimit,
                    "billing_error" | "account_on_hold" => StuckReason::Billing,
                    "authentication_failed" | "oauth_org_not_allowed" | "cloud_credential_error" => {
                        StuckReason::SignIn
                    }
                    "server_error" => StuckReason::ServiceDown,
                    _ => StuckReason::Other,
                },
                message: text("last_assistant_message"),
            },
            "SubagentStart" => Kind::HelperStarted { name: text("agent_type") },
            "SubagentStop" => Kind::HelperEnded { name: text("agent_type") },
            "PreCompact" => Kind::Compacting,
            _ => return None,
        })
    }

    /// The name that Claude Code has for the same tool, if there is one.
    pub fn tool<'a>(&self, hook: &'a Value) -> &'a str {
        let theirs = hook["tool_name"].as_str().unwrap_or_default();
        self.tools.iter().find(|(name, _)| *name == theirs).map_or(theirs, |(_, claudes)| claudes)
    }

    pub fn summary(&self, hook: &Value) -> String {
        let input = &hook["tool_input"];
        match hook["tool_name"].as_str() {
            Some("apply_patch") => files_in_patch(input["command"].as_str().unwrap_or_default()),
            _ => super::summary(self.tool(hook), input),
        }
    }

    pub fn completed(&self, hook: &Value, failure: Option<Failure>) -> Kind {
        // Tests and builds say at the end how it went. Files and web pages aren't passed on.
        let output = match self.tool(hook) {
            "Bash" | "PowerShell" => ends(&said(hook), 100, 500),
            _ => String::new(),
        };
        Kind::ToolCompleted {
            tool: self.tool(hook).into(),
            summary: self.summary(hook),
            output,
            failure,
            took_ms: hook["duration_ms"].as_u64(),
        }
    }

    /// Adds our hooks. `command` is the full path of our hook program.
    pub fn connect(&self, file: &Path, command: &Path) -> Result<()> {
        let ours: Vec<_> = self.hooks.iter().map(|name| (*name, (self.hook)(command, name))).collect();
        hooks_file::connect(file, &ours, &|hook| self.is_ours(hook))
    }

    /// Takes out our hooks, and nothing else.
    pub fn disconnect(&self, file: &Path) -> Result<()> {
        hooks_file::disconnect(file, &|hook| self.is_ours(hook))
    }

    pub fn is_connected(&self, file: &Path) -> bool {
        hooks_file::is_connected(file, &|hook| self.is_ours(hook))
    }

    /// Ours is written in one of two ways: a program and its arguments, or one line for a shell.
    pub fn is_ours(&self, hook: &Value) -> bool {
        let Some(command) = hook["exec"].as_str().or(hook["command"].as_str()) else { return false };
        if let Some(args) = hook["args"].as_array() {
            return *args == ["hook", self.id] && is_our_program(project::name(command));
        }
        let program = command.strip_suffix(self.id).and_then(|line| line.strip_suffix(" hook "));
        let program = program.map(|program| program.trim_end_matches(['"', '\'']));
        program.is_some_and(|p| p.rsplit(['/', '\\', ' ']).next().is_some_and(is_our_program))
    }
}

pub fn finished(answer: &str) -> Kind {
    Kind::TaskComplete { reason: ReadyReason::Finished, answer: ends(answer, 1000, 1000) }
}

pub fn stopped() -> Kind {
    Kind::TaskComplete { reason: ReadyReason::StoppedByYou, answer: String::new() }
}

/// What a command printed. Everybody has their own field for it.
fn said(hook: &Value) -> String {
    let answer = &hook["tool_response"];
    let text = |value: &Value| value.as_str().unwrap_or_default().trim().to_string();
    let theirs = [&answer["returnDisplay"], &hook["tool_result"]["text_result_for_llm"]];
    match theirs.into_iter().find(|text| text.is_string()) {
        Some(theirs) => text(theirs),
        None => format!("{}\n{}", text(&answer["stdout"]), text(&answer["stderr"])),
    }
}

/// One line for a shell. `quoted` is how Windows wants a program with a space or something like it in its path.
pub fn line(program: &str, id: &str, windows: bool, quoted: fn(&str) -> String) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || "/._-".contains(c) || (windows && "\\:".contains(c));
    let program = if program.chars().all(is_plain) {
        program.into()
    } else if windows {
        quoted(program)
    } else {
        format!("'{}'", program.replace('\'', r"'\''"))
    };
    format!("{program} hook {id}")
}

/// Whether the shell for this program is one of Windows. A harness in a Linux starts ours from there.
pub fn is_for_windows(program: &Path) -> bool {
    cfg!(windows) && !program.starts_with("/")
}
