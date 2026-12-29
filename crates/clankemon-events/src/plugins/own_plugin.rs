//! A harness that has no hooks, but loads small plugins in JavaScript. So we give it one, which follows its events
//! and hands `clankemon-hook hook ...` short reports. Every such plugin starts with `plugin.js`, and all reports look the same.

use std::path::Path;

use anyhow::{Context as _, Result, ensure};
use serde_json::Value;

use super::{
    activity, ends, files_in_patch,
    like_claude::{finished, stopped},
    replace,
};
use crate::{
    event::{Event, Failure, FailureReason, Kind, NeedReason, StuckReason},
    project,
};

pub struct Plugin {
    /// The harness, as in `Harness`.
    pub id: &'static str,
    pub name: &'static str,
    /// What comes after `plugin.js`.
    pub text: &'static str,
    /// Their names for the tools, with the ones that Claude Code has for them.
    pub tools: &'static [(&'static str, &'static str)],
}

/// The start of our file, in every version of it.
fn mark() -> String {
    format!("// Written by {}", crate::us().title)
}

impl Plugin {
    pub fn events(&self, reports: &Value) -> Vec<Event> {
        reports["reports"].as_array().into_iter().flatten().filter_map(|r| self.translate(r)).collect()
    }

    /// Turns one report of our plugin into our event.
    pub fn translate(&self, report: &Value) -> Option<Event> {
        let text = |key: &str| report[key].as_str().unwrap_or_default().to_string();
        let kind = match report["type"].as_str()? {
            "started" => Kind::SessionStart { resumed: report["resumed"] == true },
            "gone" => Kind::SessionEnd { why: text("why") },
            "seen" => Kind::SessionSeen,
            "message" => Kind::UserInput { text: ends(&text("text"), 1500, 500) },
            "tool.started" => {
                let tool = self.tool(report);
                Kind::ToolStarted {
                    activity: activity(tool),
                    tool: tool.into(),
                    summary: self.summary(report),
                }
            }
            "tool.ended" => self.completed(report)?,
            "asked" => Kind::InputRequired {
                reason: match report["reason"].as_str() {
                    Some("permission") => NeedReason::Permission,
                    Some("link") => NeedReason::OpenLink,
                    _ => NeedReason::Question,
                },
                about: self.summary(report),
            },
            "answered" => Kind::InputReceived,
            "finished" => finished(&text("answer")),
            "stopped" => stopped(),
            "failed" => Kind::ErrorOccurred {
                reason: stuck_reason(report),
                message: ends(&text("message"), 400, 100),
            },
            "helper.started" => Kind::HelperStarted { name: text("name") },
            "helper.ended" => Kind::HelperEnded { name: text("name") },
            "compacting" => Kind::Compacting,
            "tokens" => Kind::TokensUsed { tokens: report["tokens"].as_u64()? },
            _ => return None,
        };
        Some(Event {
            at: report["at"].as_u64()?,
            harness: self.id.into(),
            session: report["session"].as_str()?.into(),
            project: project::of(Path::new(report["directory"].as_str()?)).to_string_lossy().into_owned(),
            helper: report["helper"].as_str().map(Into::into),
            processes: Vec::new(),
            kind,
        })
    }

    /// The name that Claude Code has for the same tool, if there is one.
    fn tool<'a>(&self, report: &'a Value) -> &'a str {
        let theirs = report["tool"].as_str().unwrap_or_default();
        self.tools.iter().find(|(name, _)| *name == theirs).map_or(theirs, |(_, claudes)| claudes)
    }

    fn summary(&self, report: &Value) -> String {
        let input = &report["input"];
        match input["patchText"].as_str() {
            Some(patch) => files_in_patch(patch),
            None => super::summary(self.tool(report), input),
        }
    }

    /// Gives nothing when you stopped the agent while the tool was running. The end of the turn says that.
    fn completed(&self, report: &Value) -> Option<Kind> {
        let tool = self.tool(report);
        let output = report["output"].as_str().filter(|_| tool == "Bash").unwrap_or_default();
        let failure = match report["error"].as_str() {
            Some("aborted" | "Tool execution aborted") => return None,
            Some(error) => Some(why_failed(report, error)),
            None if output.contains("terminated command after exceeding timeout") => {
                Some((FailureReason::TimedOut, output))
            }
            None if report["exit"].as_i64().is_some_and(|code| code != 0) => {
                Some((FailureReason::CommandFailed, output))
            }
            None => None,
        };
        Some(Kind::ToolCompleted {
            tool: tool.into(),
            summary: self.summary(report),
            output: ends(output, 100, 500),
            failure: failure.map(|(reason, message)| Failure { reason, message: ends(message, 200, 600) }),
            took_ms: report["took"].as_u64(),
        })
    }

    /// Writes our plugin. `command` is the full path of our hook program.
    pub fn connect(&self, file: &Path, command: &Path) -> Result<()> {
        let is_free = !file.exists() || is_connected(file);
        ensure!(is_free, "{} is there already, and it isn't from us, so we don't touch it", file.display());
        let command = serde_json::to_string(&command.to_string_lossy())?;
        let start = include_str!("plugin.js")
            .replacen("// Written by Clankemon", &mark(), 1)
            .replace("OpenCode", self.name)
            .replacen("const HARNESS = \"opencode\"", &format!("const HARNESS = \"{}\"", self.id), 1)
            .replacen("const PROGRAM = \"clankemon\"", &format!("const PROGRAM = {command}"), 1);
        replace(file, &format!("{start}\n{}", self.text))
    }
}

pub fn disconnect(file: &Path) -> Result<()> {
    if is_connected(file) {
        std::fs::remove_file(file).with_context(|| format!("can't remove {}", file.display()))?;
    }
    Ok(())
}

pub fn is_connected(file: &Path) -> bool {
    std::fs::read_to_string(file).is_ok_and(|text| text.starts_with(&mark()))
}

fn why_failed<'a>(report: &Value, error: &'a str) -> (FailureReason, &'a str) {
    // You refused, or a rule in its settings did.
    let refused = ["rejected permission", "declined this tool", "specified a rule which prevents"];
    let reason = if report["kind"] == "permission.rejected" || refused.iter().any(|r| error.contains(r)) {
        FailureReason::Denied
    } else if error.contains("timeout") || error.contains("timed out") {
        FailureReason::TimedOut
    } else {
        FailureReason::CommandFailed
    };
    (reason, error)
}

pub fn stuck_reason(report: &Value) -> StuckReason {
    let message = report["message"].as_str().unwrap_or_default().to_lowercase();
    let has = |parts: &[&str]| parts.iter().any(|part| message.contains(part));
    match (report["error"].as_str().unwrap_or_default(), report["status"].as_u64()) {
        _ if has(&["usage limit", "usage exceeded"]) => StuckReason::UsageLimit,
        ("provider.quota", _) | (_, Some(402)) => StuckReason::Billing,
        _ if has(&["insufficient_quota", "billing", "credit balance"]) => StuckReason::Billing,
        ("provider.rate-limit", _) | (_, Some(429)) => StuckReason::UsageLimit,
        _ if has(&["rate limit", "too many requests", "rate increased"]) => StuckReason::UsageLimit,
        ("provider.auth" | "ProviderAuthError", _) | (_, Some(401)) => StuckReason::SignIn,
        ("provider.internal" | "provider.transport" | "provider.timeout", _) | (_, Some(500..)) => {
            StuckReason::ServiceDown
        }
        _ if has(&["overloaded", "unable to connect", "connection"]) => StuckReason::ServiceDown,
        _ => StuckReason::Other,
    }
}

#[cfg(test)]
pub mod tests {
    use std::path::PathBuf;
    #[cfg(unix)]
    use std::process::Command;

    #[cfg(unix)]
    use super::*;

    pub fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("clankemon-plugin-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Lets Node play recorded events to our plugin, with a program that keeps what it gets in place of
    /// `clankemon`. Gives nothing on a computer without Node.
    #[cfg(unix)]
    pub fn play(plugin: &Plugin, name: &str, version: &str) -> Option<Vec<Event>> {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = folder(&format!("{name}-{version}"));
        let (kept, clankemon, file) =
            (folder.join("kept"), folder.join("clanke\"mon"), folder.join("clankemon.mjs"));
        let script = format!(
            "#!/bin/sh\ntest \"$*\" = 'hook {1}' && cat >> '{0}' && echo >> '{0}'\n",
            kept.display(),
            plugin.id
        );
        std::fs::write(&clankemon, script).unwrap();
        std::fs::set_permissions(&clankemon, std::fs::Permissions::from_mode(0o755)).unwrap();
        plugin.connect(&file, &clankemon).unwrap();

        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(name);
        let mut node = Command::new("node");
        node.arg(tests.join("play.mjs")).arg(&file).arg(version).arg(tests.join(format!("v{version}.jsonl")));
        let Ok(played) = node.output() else { return None };
        assert!(played.stderr.is_empty(), "{}", String::from_utf8_lossy(&played.stderr));
        let kept = std::fs::read_to_string(kept).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        let reports = kept.lines().map(|line| serde_json::from_str::<Value>(line).unwrap());
        Some(reports.flat_map(|reports| plugin.events(&reports)).collect())
    }
}
