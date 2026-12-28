//! pi has no hooks that run a program. It loads small plugins, so we give it one: `pi.js`.
//! The format of its events: https://docs.earendil.com/pi/latest/extensions. Checked with pi 0.80.5 and 1.12.0.

use super::{
    Harness,
    own_plugin::{self, Plugin},
};

pub const HARNESS: Harness = Harness {
    id: PLUGIN.id,
    name: PLUGIN.name,
    update: "pi update",
    how: "puts one small file next to its extensions",
    waits: "pi never waits for it.",
    after_connecting: "Sessions that are already open need a restart, or /reload.",
    limits: "",
    answer: "",
    command: "pi",
    // The first version that says when a turn is really over.
    oldest: [0, 80, 4],
    folder: || super::folder("PI_CODING_AGENT_DIR", ".pi/agent"),
    usual_folder: ".pi/agent",
    file: "extensions/{us}.js",
    connect: |file, command| PLUGIN.connect(file, command),
    disconnect: own_plugin::disconnect,
    is_connected: own_plugin::is_connected,
    events: |reports, _| PLUGIN.events(reports),
};

const PLUGIN: Plugin = Plugin {
    id: "pi",
    name: "pi",
    text: include_str!("pi.js"),
    tools: &[
        ("bash", "Bash"),
        ("powershell", "PowerShell"),
        ("read", "Read"),
        ("edit", "Edit"),
        ("write", "Write"),
        ("grep", "Grep"),
        ("find", "Glob"),
        ("ls", "LS"),
    ],
};

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::*;
    use crate::{
        plugins::own_plugin::tests::folder,
        sessions::{Sessions, State},
    };

    /// What pi 1.12.0 and 0.80.5 really said, in a terminal, with a pretend model and with a plugin that asks before
    /// a command.
    #[test]
    #[cfg(unix)]
    fn follows_both_versions() {
        use crate::plugins::{own_plugin::tests::play, testing::told};
        let told_by = |version: &str| play(&PLUGIN, "pi", version).map(|events| told(&events));
        let Some(new) = told_by("1.12") else { return };
        let turn = |lines: &[&str]| lines.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let start = turn(&[
            "session.start",
            "you: run-ok please",
            "Bash echo hello",
            "Bash done hello",
            "finished: Done with it.",
            "you: run-fail now",
            "Bash echo boom; exit 3",
            "command_failed",
            "finished: Done with it.",
            "you: run-edit now",
            "Write /home/you/shop/notes.txt",
            "Write done ",
            "finished: Done with it.",
        ]);
        let asks = |asked: bool, answer: &str| {
            let mut lines = turn(&["Bash touch needs-permission.txt"]);
            if asked {
                lines.extend(turn(&["needs question: Allow this command?", "input.received"]));
            }
            lines.extend(turn(&[answer, "finished: Done with it."]));
            lines
        };
        let end = turn(&[
            "you: run-slow now",
            "Bash sleep 20",
            "stopped_by_you: ",
            "you: run-401 now",
            "stuck: sign_in",
            "you: run-500 now",
            "stuck: service_down",
            "session.end",
            "session.start",
            "you: hello there",
            "finished: Just an answer to: hello there",
            "session.end",
        ]);
        // The old version doesn't say when a plugin asks.
        for (told, asked) in [(new, true), (told_by("0.80").unwrap(), false)] {
            let all = [
                start.clone(),
                turn(&["you: run-perm now"]),
                asks(asked, "Bash done (no output)"),
                turn(&["you: run-perm again"]),
                asks(asked, "command_failed"),
                end.clone(),
            ];
            assert_eq!(told, all.concat());
        }
    }

    #[test]
    fn a_plugin_that_asks_raises_the_hand() {
        let mut sessions = Sessions::default();
        let mut state = |kind: &str, more: serde_json::Value| {
            let mut report = json!({ "at": 5, "type": kind, "session": "s", "directory": "/tmp/project" });
            report.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            for event in PLUGIN.events(&json!({ "reports": [report] })) {
                sessions.apply(&event);
            }
            sessions.list()[0].state.clone()
        };
        state("message", json!({ "text": "Go on" }));
        let asked =
            json!({ "reason": "question", "input": { "questions": [{ "question": "Allow this?" }] } });
        assert!(matches!(state("asked", asked), State::NeedsYou { about, .. } if about == "Allow this?"));
        assert!(matches!(state("answered", json!({})), State::Working { .. }));
    }

    #[test]
    fn writes_only_its_own_file() {
        let folder = folder("pi-file");
        let file = folder.join("extensions/clankemon.js");
        (HARNESS.disconnect)(&file).unwrap();
        let program = Path::new(r"C:\O'Neil & Co\OpenCode\clankemon-hook.exe");
        for _ in 0..2 {
            (HARNESS.connect)(&file, program).unwrap();
            assert!((HARNESS.is_connected)(&file));
        }
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            text.contains(r#"const PROGRAM = "C:\\O'Neil & Co\\OpenCode\\clankemon-hook.exe""#),
            "{text}"
        );
        assert!(text.contains(r#"const HARNESS = "pi""#) && text.contains("what pi is doing"), "{text}");
        (HARNESS.disconnect)(&file).unwrap();
        assert!(!file.exists() && folder.join("extensions").is_dir());
        // One that's there already isn't ours, whatever is in it.
        std::fs::write(&file, "export default () => {").unwrap();
        assert!((HARNESS.connect)(&file, program).is_err());
        (HARNESS.disconnect)(&file).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "export default () => {");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
