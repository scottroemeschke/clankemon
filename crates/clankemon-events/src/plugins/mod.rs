//! One module for each harness: how its reports become our events, and how to connect to it.

mod antigravity;
pub mod beside_prompt;
pub mod claude_code;
mod claude_code_tokens;
pub mod codex;
mod copilot;
mod hooks_file;
mod like_claude;
pub mod opencode;
mod own_plugin;
mod pi;
mod qwen_code;

use std::{
    ffi::OsStr,
    fs::File,
    io::{Read as _, Seek as _, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context as _, Result};
use serde_json::Value;

use crate::{
    event::{Activity, Event},
    wsl::Linux,
};

/// A harness that we can follow.
pub struct Harness {
    /// The name in commands and events, such as `claude-code`.
    pub id: &'static str,
    /// The name that people see.
    pub name: &'static str,
    /// The command that updates it.
    pub update: &'static str,
    /// What connecting does to the file, as the start of a sentence: "Connecting ...".
    pub how: &'static str,
    /// If it ever waits for us.
    pub waits: &'static str,
    /// What you still have to do after connecting it.
    pub after_connecting: &'static str,
    /// What it can't tell us, if that's something that you'd miss.
    pub limits: &'static str,
    /// What our hook prints. Nothing, unless the harness wants an answer. Then it's one that changes nothing.
    pub answer: &'static str,
    command: &'static str,
    /// The first version that has all we need.
    oldest: [u32; 3],
    folder: fn() -> Result<PathBuf>,
    /// The same in a Linux inside of Windows, from the home folder on.
    usual_folder: &'static str,
    /// The file in that folder that we change or write. `{us}` is the name of our program.
    file: &'static str,
    connect: fn(&Path, &Path) -> Result<()>,
    disconnect: fn(&Path) -> Result<()>,
    is_connected: fn(&Path) -> bool,
    events: fn(&Value, u64) -> Vec<Event>,
}

/// All harnesses, in the order in which people see them.
pub fn all() -> &'static [Harness] {
    &[
        claude_code::HARNESS,
        codex::HARNESS,
        opencode::HARNESS,
        copilot::HARNESS,
        antigravity::HARNESS,
        pi::HARNESS,
        qwen_code::HARNESS,
    ]
}

pub fn find(id: &str) -> Option<&'static Harness> {
    all().iter().find(|h| h.id == id)
}

impl Harness {
    /// The file with our part in it.
    pub fn file(&self) -> Result<PathBuf> {
        Ok((self.folder)()?.join(self.file_name()))
    }

    /// Where that file is, to show it to people.
    pub fn place(&self, linux: Option<&Linux>) -> String {
        match linux {
            Some(linux) => linux.in_home(&format!("{}/{}", self.usual_folder, self.file_name())),
            None => self.file().map(|file| file.display().to_string()).unwrap_or_default(),
        }
    }

    fn file_name(&self) -> String {
        self.file.replace("{us}", crate::us().name)
    }

    /// Whether this user has it. It's quick, because it only looks for its command and its folder.
    pub fn is_installed(&self) -> bool {
        is_on_path(self.command) || (self.folder)().is_ok_and(|folder| folder.is_dir())
    }

    pub fn is_connected(&self) -> bool {
        self.file().is_ok_and(|file| (self.is_connected)(&file))
    }

    /// Its version, if it's too old for us. It asks the harness, which can take a second.
    pub fn too_old(&self) -> Option<String> {
        self.older_than(self.oldest)
    }

    fn older_than(&self, oldest: [u32; 3]) -> Option<String> {
        version_of(self.command).filter(|version| is_older(version, oldest))
    }

    /// `command` is the full path of our hook program.
    pub fn connect(&self, command: &Path) -> Result<()> {
        (self.connect)(&self.file()?, command)
    }

    /// Takes out our part, and nothing else.
    pub fn disconnect(&self) -> Result<()> {
        (self.disconnect)(&self.file()?)
    }

    pub fn is_installed_in(&self, linux: &Linux) -> bool {
        linux.has_folder(&linux.in_home(self.usual_folder))
    }

    pub fn is_connected_in(&self, linux: &Linux) -> bool {
        self.with_copy(linux, |file| Ok((self.is_connected)(file))).unwrap_or_default()
    }

    pub fn too_old_in(&self, linux: &Linux) -> Option<String> {
        self.older_than_in(linux, self.oldest)
    }

    fn older_than_in(&self, linux: &Linux, oldest: [u32; 3]) -> Option<String> {
        let answer = linux.ask(&format!("{} --version", self.command))?;
        // Your shell may greet you first.
        let version = answer.lines().rev().find_map(version_in)?;
        is_older(&version, oldest).then_some(version)
    }

    pub fn connect_in(&self, linux: &Linux) -> Result<()> {
        self.with_copy(linux, |file| (self.connect)(file, linux.program()))
    }

    pub fn disconnect_in(&self, linux: &Linux) -> Result<()> {
        self.with_copy(linux, self.disconnect)
    }

    /// Works on a copy of the file that's in a Linux, and brings back what changed.
    fn with_copy<T>(&self, linux: &Linux, work: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
        let name = self.file_name();
        let path = linux.in_home(&format!("{}/{name}", self.usual_folder));
        // How it was before us. Only the harnesses whose file isn't ours alone have one.
        let path_before = format!("{path}.before-{}", crate::us().name);
        let (old, before) = (linux.read(&path)?, linux.read(&path_before)?);
        let folder = std::env::temp_dir().join(format!(
            "{}-{}-{}-{}",
            crate::us().name,
            std::process::id(),
            linux.name,
            self.id
        ));
        let copy = folder.join(&name);
        let copy_before = folder.join(format!("{name}.before-{}", crate::us().name));
        let work = || {
            std::fs::create_dir_all(copy.parent().context("it has no folder")?)?;
            for (file, text) in [(&copy, &old), (&copy_before, &before)] {
                if let Some(text) = text {
                    std::fs::write(file, text)?;
                }
            }
            let result = work(&copy)?;
            let new_before = std::fs::read(&copy_before).ok();
            let keep = (new_before.is_some() && new_before != before).then_some(path_before.as_str());
            match std::fs::read(&copy).ok() {
                new if new == old => {}
                Some(new) => linux.write(&path, &new, keep)?,
                None => linux.remove(&path)?,
            }
            if new_before.is_none() && before.is_some() {
                linux.remove(&path_before)?;
            }
            Ok(result)
        };
        let result: Result<T> = work();
        _ = std::fs::remove_dir_all(folder);
        result.with_context(|| format!("it didn't work with {path} in {}", linux.name))
    }

    /// Turns what the harness handed to our hook program into our events. `at` is when it arrived.
    pub fn events(&self, report: &Value, at: u64) -> Vec<Event> {
        if !report.is_object()
            || self.is_from_another(report, |variable| std::env::var_os(variable).is_some())
        {
            return Vec::new();
        }
        (self.events)(report, at)
    }

    /// Some agents also run the hooks that you have for Claude Code or Codex. Grok Build does by itself, and Copilot
    /// when you work in your home folder. That isn't a session of Claude Code, and when you connect the other one too,
    /// everything would come twice.
    fn is_from_another(&self, report: &Value, is_set: impl Fn(&str) -> bool) -> bool {
        ["claude-code", "codex"].contains(&self.id)
            // They set these for each hook. But from WSL to Windows, variables don't come along.
            && (["GROK_HOOK_EVENT", "COPILOT_HOOK_DEPTH"].into_iter().any(is_set)
                // Claude Code and Codex say `hook_event_name`. Grok Build says both, and its window has a version too.
                || ["hookEventName", "cursor_version"].iter().any(|key| !report[*key].is_null()))
    }
}

/// The variables that move the folders of the harnesses. A test sets them all, so that it never touches your own.
/// Antigravity has none, and is always in your home folder.
pub const VARIABLES: [&str; 6] = [
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "XDG_CONFIG_HOME",
    "COPILOT_HOME",
    "PI_CODING_AGENT_DIR",
    "QWEN_HOME",
];

/// A folder that a variable can move, and that's otherwise in your home folder.
fn folder(variable: &str, usual: &str) -> Result<PathBuf> {
    match std::env::var_os(variable).filter(|folder| !folder.is_empty()) {
        Some(folder) => Ok(folder.into()),
        None => Ok(std::env::home_dir().context("this user has no home folder")?.join(usual)),
    }
}

fn is_on_path(command: &str) -> bool {
    let endings: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .any(|f| endings.iter().any(|end| f.join(format!("{command}{end}")).is_file()))
}

fn version_of(command: &str) -> Option<String> {
    let ask = |name: &OsStr| {
        let mut command = Command::new(name);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            // CREATE_NO_WINDOW: a black window would open for a moment, when we have none ourselves.
            command.creation_flags(0x0800_0000);
        }
        #[cfg(target_os = "macos")]
        if let Some(path) = path_with_usual_places() {
            command.env("PATH", path);
        }
        command.arg("--version").output().ok()
    };
    let shim = format!("{command}.cmd");
    let answer = ask(command.as_ref()).or_else(|| if cfg!(windows) { ask(shim.as_ref()) } else { None })?;
    version_in(&String::from_utf8_lossy(&answer.stdout))
}

/// A program that you open in the Finder doesn't know the `PATH` of your terminal, but only the system's own folders.
/// These are the ones where the harnesses and Node are installed.
#[cfg(target_os = "macos")]
fn path_with_usual_places() -> Option<std::ffi::OsString> {
    let home = std::env::home_dir()?;
    let before = std::env::var_os("PATH").unwrap_or_default();
    let ours =
        [".local/bin", ".opencode/bin", ".bun/bin", ".volta/bin", ".npm-global/bin"].map(|f| home.join(f));
    let all = std::env::split_paths(&before).chain(ours);
    std::env::join_paths(all.chain(["/opt/homebrew/bin".into(), "/usr/local/bin".into()])).ok()
}

/// They answer `2.1.358 (Claude Code)`, `codex-cli 0.180.0`, or `opencode v2.6.7`.
fn version_in(answer: &str) -> Option<String> {
    let mut words = answer.split_whitespace().map(|word| word.trim_start_matches('v'));
    words.find(|word| numbers(word).len() >= 3).map(Into::into)
}

fn numbers(version: &str) -> Vec<u32> {
    version.split(['.', '-']).map_while(|part| part.parse().ok()).collect()
}

fn is_older(version: &str, oldest: [u32; 3]) -> bool {
    let numbers = numbers(version);
    numbers.len() >= 3 && numbers[..3] < oldest[..]
}

/// What a tool does. The names are the ones of Claude Code. The other plugins translate theirs, so that
/// `Bash` is a command and `Edit` a changed file, whichever harness it comes from.
fn activity(tool: &str) -> Activity {
    match tool {
        "Read" | "Grep" | "Glob" | "LS" | "WebFetch" | "WebSearch" | "LSP" | "ToolSearch" => {
            Activity::Reading
        }
        "Edit" | "Write" | "NotebookEdit" | "MultiEdit" => Activity::Editing,
        "Bash" | "PowerShell" => Activity::RunningCommand,
        "Agent" | "Task" | "Workflow" => Activity::Helper,
        _ => Activity::Thinking,
    }
}

/// The part of a tool call that says what it's about, such as the command or the file.
fn summary(tool: &str, input: &Value) -> String {
    const KEYS: [&str; 12] = [
        "command",
        "file_path",
        "filePath",
        "notebook_path",
        "pattern",
        "url",
        "query",
        "description",
        "path",
        "reason",
        "message",
        "name",
    ];
    let question = &input["questions"][0]["question"];
    let text = KEYS.iter().find_map(|key| input[key].as_str()).or(question.as_str()).unwrap_or(tool);
    ends(text, 400, 100)
}

/// The files that a patch is about. Codex and OpenCode change files with the same kind of patch.
fn files_in_patch(patch: &str) -> String {
    let file = |line: &str| {
        let (what, file) = line.strip_prefix("*** ")?.split_once(": ")?;
        matches!(what, "Add File" | "Update File" | "Delete File" | "Move to")
            .then(|| file.trim().to_string())
    };
    ends(&patch.lines().filter_map(file).collect::<Vec<_>>().join(", "), 400, 100)
}

/// Only the start and the end of a long text.
fn ends(text: &str, start: usize, end: usize) -> String {
    let text = text.trim();
    let length = text.chars().count();
    if length <= start + end {
        return text.into();
    }
    let first: String = text.chars().take(start).collect();
    let last: String = text.chars().skip(length - end).collect();
    format!("{first} \u{2026} {last}")
}

/// Whether this is the name of our hook program.
fn is_our_program(name: &str) -> bool {
    name.strip_suffix(".exe").unwrap_or(name) == crate::us().hook
}

/// The last part of a file. The files of a session can get very big.
fn end_of(file: &Path, bytes: u64) -> Option<String> {
    let mut file = File::open(file).ok()?;
    let start = file.metadata().ok()?.len().saturating_sub(bytes);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut text = Vec::new();
    file.read_to_end(&mut text).ok()?;
    Some(String::from_utf8_lossy(&text).into_owned())
}

/// Writes a new file, and then replaces the old one with it. So there's never half a file.
fn replace(file: &Path, text: &str) -> Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // It can be a link to another place. Then we replace what it points to.
    let file = std::fs::canonicalize(file).unwrap_or_else(|_| file.into());
    let mut new = file.clone().into_os_string();
    new.push(".new-from-us");
    std::fs::write(&new, text).with_context(|| format!("can't write {}", Path::new(&new).display()))?;
    if let Err(error) = std::fs::rename(&new, &file) {
        _ = std::fs::remove_file(&new);
        return Err(error).with_context(|| format!("can't change {}", file.display()));
    }
    Ok(())
}

/// What the tests of several plugins need.
#[cfg(test)]
mod testing {
    use super::*;
    use crate::event::Kind;

    /// Short lines, without the numbers.
    pub fn told(events: &[Event]) -> Vec<String> {
        let line = |e: &Event| {
            let what = match &e.kind {
                Kind::TokensUsed { .. } => return None,
                Kind::ToolStarted { tool, summary, .. } => format!("{tool} {summary}"),
                Kind::ToolCompleted { tool, output, failure: None, .. } => format!("{tool} done {output}"),
                Kind::ToolCompleted { failure: Some(f), .. } => f.reason.name().into(),
                Kind::UserInput { text } => format!("you: {text}"),
                Kind::InputRequired { reason, about } => format!("needs {}: {about}", reason.name()),
                Kind::TaskComplete { reason, answer } => format!("{}: {answer}", reason.name()),
                Kind::ErrorOccurred { reason, .. } => format!("stuck: {}", reason.name()),
                Kind::HelperStarted { name } => format!("helper {name}"),
                other => serde_json::to_value(other).unwrap()["event"].as_str().unwrap().into(),
            };
            Some(format!("{}{what}", if e.helper.is_some() { "  " } else { "" }))
        };
        events.iter().filter_map(line).collect()
    }

    /// Plays the hooks that a real session made, in `tests/hooks`, one in each line. They were recorded in a terminal,
    /// with a pretend model.
    pub fn play(harness: &Harness) -> Vec<Event> {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/hooks/{}.jsonl", harness.id));
        let hooks = std::fs::read_to_string(file).unwrap();
        let hooks = hooks.lines().map(|line| serde_json::from_str::<Value>(line).unwrap());
        hooks.enumerate().flat_map(|(i, hook)| harness.events(&hook, i as u64)).collect()
    }

    /// Connects, connects again, and disconnects, with a file that isn't there, one with your own things in it, and
    /// one that's broken. Gives what's in the file when it's connected.
    pub fn connects(harness: &Harness, yours: &str) -> Value {
        let folder =
            std::env::temp_dir().join(format!("clankemon-connects-{}-{}", harness.id, std::process::id()));
        let file = folder.join(harness.file_name());
        let read = || std::fs::read_to_string(&file).unwrap();
        let connect = |program: &str| (harness.connect)(&file, Path::new(program));
        let is_connected = || (harness.is_connected)(&file);

        (harness.disconnect)(&file).unwrap();
        assert!(!is_connected() && !file.exists());
        connect("/opt/a b/clankemon-hook").unwrap();
        connect("/opt/a b/clankemon-hook").unwrap();
        assert!(is_connected());
        let connected = serde_json::from_str(&read()).unwrap();
        (harness.disconnect)(&file).unwrap();
        assert!(!is_connected() && !file.exists(), "it's gone, because it wasn't there before");

        std::fs::write(&file, yours).unwrap();
        connect("/opt/old/clankemon-hook").unwrap();
        connect("/opt/clankemon-hook").unwrap();
        assert!(is_connected() && !read().contains("/opt/old"), "only the last one: {}", read());
        (harness.disconnect)(&file).unwrap();
        assert_eq!(read(), yours);

        for broken in ["{ \"hooks\": ", "[]"] {
            std::fs::write(&file, broken).unwrap();
            assert!(connect("/opt/clankemon-hook").is_err());
            assert!(!is_connected());
            _ = (harness.disconnect)(&file);
            assert_eq!(read(), broken);
        }
        std::fs::remove_dir_all(folder).unwrap();
        connected
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn every_harness_has_its_own_names_and_file() {
        for harness in all() {
            assert_eq!(find(harness.id).unwrap().name, harness.name);
            assert!(harness.file().unwrap().ends_with(harness.file.replace("{us}", "clankemon")));
            assert!(harness.events(&serde_json::json!({}), 1).is_empty());
        }
        assert!(find("something-else").is_none());
    }

    /// Grok Build runs the hooks in Claude Code's settings by itself. These have the fields of its docs and its source.
    #[test]
    fn a_hook_that_another_agent_starts_says_nothing() {
        let names = ["SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "Notification", "Stop"];
        for id in ["claude-code", "codex"] {
            let harness = find(id).unwrap();
            for name in names {
                let real = json!({
                    "hook_event_name": name, "session_id": "s", "cwd": "/home/you/shop", "prompt": "Go on",
                    "tool_name": "Bash", "tool_input": { "command": "npm test" }, "stop_hook_active": false,
                    "notification_type": "permission_prompt", "message": "Allow?", "source": "startup",
                    "something_new": { "x": [1, null] },
                });
                assert!(!harness.is_from_another(&real, |_| false), "{id} {name}");
                assert!(harness.is_from_another(&real, |variable| variable == "GROK_HOOK_EVENT"));
                assert!(harness.is_from_another(&real, |variable| variable == "COPILOT_HOOK_DEPTH"));

                let mut terminal = real.clone();
                for (key, value) in
                    [("hookEventName", name), ("sessionId", "s"), ("workspaceRoot", "/home/you")]
                {
                    terminal[key] = value.into();
                }
                assert!(harness.events(&terminal, 1).is_empty(), "{id} {name}");

                let mut window = real;
                window["conversation_id"] = "s".into();
                window["cursor_version"] = "3.9.1".into();
                assert!(harness.events(&window, 1).is_empty(), "{id} {name}");
            }
        }
        // For the others, it's how they are.
        let started = |variable: &str| variable == "COPILOT_HOOK_DEPTH";
        assert!(!find("copilot").unwrap().is_from_another(&json!({ "hookEventName": "Stop" }), started));
    }

    #[test]
    fn nothing_in_a_report_makes_it_crash() {
        let odd =
            [json!(null), json!(7), json!("\u{e9}: "), json!([]), json!([{ "a": 1 }]), json!({ "b": null })];
        for harness in all() {
            let file =
                Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/hooks/{}.jsonl", harness.id));
            let text = std::fs::read_to_string(file).unwrap_or_default();
            for line in text.lines() {
                let report: Value = serde_json::from_str(line).unwrap();
                for (key, value) in report.as_object().unwrap() {
                    for odd in &odd {
                        let mut report = report.clone();
                        report[key] = odd.clone();
                        harness.events(&report, 1);
                        for inner in value.as_object().into_iter().flat_map(|value| value.keys()) {
                            report[key] = value.clone();
                            report[key][inner] = odd.clone();
                            harness.events(&report, 1);
                        }
                    }
                }
            }
            for odd in &odd {
                harness.events(odd, 1);
            }
        }
    }

    #[test]
    fn finds_the_version_in_each_answer() {
        for (answer, version) in [
            ("2.1.358 (Claude Code)\n", "2.1.358"),
            ("codex-cli 0.180.0\n", "0.180.0"),
            ("opencode v2.6.7\n", "2.6.7"),
            ("1.17.13\n", "1.17.13"),
        ] {
            assert_eq!(version_in(answer).as_deref(), Some(version));
        }
        assert_eq!(version_in("something else"), None);
    }

    #[test]
    fn knows_which_versions_are_too_old() {
        let is_too_old = |version| is_older(version, [2, 1, 139]);
        assert!(is_too_old("2.1.3") && is_too_old("2.1.138") && is_too_old("1.9.200"));
        assert!(!is_too_old("2.1.139") && !is_too_old("2.1.358") && !is_too_old("3.0.0-beta.1"));
        assert!(!is_too_old("something else"));
    }

    #[test]
    fn a_patch_is_about_its_files() {
        let patch = "*** Begin Patch\n*** Update File: src/a.rs\n*** Move to: src/b.rs\n@@\n-*** Add File: no\n+x\n*** Delete File: old.rs\n*** End Patch";
        assert_eq!(files_in_patch(patch), "src/a.rs, src/b.rs, old.rs");
    }
}
