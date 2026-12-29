//! The real program with its real log, and made-up events full of private things.

use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let home = std::env::temp_dir().join(format!("clankemon-hook-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        Self(home)
    }

    /// The connection of this test. On Windows it's a name, and elsewhere a file.
    fn pipe(&self) -> String {
        match cfg!(windows) {
            true => self.0.file_name().unwrap().to_string_lossy().into_owned(),
            false => self.0.join("sock").display().to_string(),
        }
    }

    fn command(&self, agent: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_clankemon-hook"));
        command.args(["hook", agent]).env("CLANKEMON_HOME", &self.0).env("CLANKEMON_PIPE", self.pipe());
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        command
    }

    fn run(&self, agent: &str, says: &str) -> Output {
        let mut hook = self.command(agent).env("CLANKEMON_LOG", "debug").spawn().unwrap();
        // It doesn't read when it doesn't know the agent.
        _ = hook.stdin.take().unwrap().write_all(says.as_bytes());
        let output = hook.wait_with_output().unwrap();
        // Whatever happens, only the one that wants an answer gets one, and it says nothing.
        let answer = if agent == "antigravity" { "{}" } else { "" };
        assert!(
            output.status.success() && output.stdout == answer.as_bytes() && output.stderr.is_empty(),
            "{output:?}"
        );
        output
    }

    fn log(&self) -> String {
        fs::read_to_string(self.0.join("hook.txt")).unwrap_or_default()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn is_private(text: &str) -> Option<&'static str> {
    let private =
        ["Kowalski", "salary", "sk-proj", "abcdefghij", "hunter22", "acme", "curl", "jo.doe", "10.1.2.3"];
    let low = text.to_lowercase();
    private.into_iter().find(|private| low.contains(&private.to_lowercase()))
}

const REPORTS: [&str; 5] = [
    r#"{"session_id":"acme","cwd":"/home/jo.doe/acme","hook_event_name":"UserPromptSubmit","prompt":"The salary of Kowalski, sk-proj-abcdefghij1234567890"}"#,
    r#"{"session_id":"acme","cwd":"C:\\acme pay","hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"curl -u jo.doe:hunter22 https://10.1.2.3/acme"}}"#,
    // Broken in the middle, not what we expect, and nothing at all.
    r#"{"session_id":"acme","prompt":"The salary of Kowalski"#,
    r#""the salary of Kowalski""#,
    "",
];

#[test]
fn its_log_says_what_went_wrong_and_nothing_private() {
    let home = Home::new("private");
    let say_all = |home: &Home| {
        for agent in
            ["claude-code", "codex", "opencode", "copilot", "antigravity", "pi", "qwen-code", "acme-agent"]
        {
            REPORTS.iter().for_each(|report| _ = home.run(agent, report));
        }
    };
    say_all(&home);
    // A broken settings file, whose lines are private too.
    fs::write(home.0.join("config.toml"), "[read]\nblock_projects = [\"/home/jo.doe/acme\"").unwrap();
    home.run("claude-code", REPORTS[0]);
    fs::remove_file(home.0.join("config.toml")).unwrap();
    // Now somebody listens.
    let _door = listen(&home);
    say_all(&home);
    let log = home.log();
    assert_eq!(is_private(&log), None, "{log}");
    for expected in [
        "claude-code: can't reach the program. Is it running?: ",
        "claude-code: can't understand what the agent says, 0 bytes: the JSON ends too early",
        "an agent that we don't know started it",
        "everything is hidden, because the settings can't be read",
        "claude-code: user.input, ",
    ] {
        assert!(log.contains(expected), "`{expected}` isn't in it:\n{log}");
    }
}

/// Takes whatever comes, in a program of its own. So it's another copy of this test.
fn listen(home: &Home) -> impl Drop {
    struct Listener(std::process::Child);
    impl Drop for Listener {
        fn drop(&mut self) {
            _ = self.0.kill();
            _ = self.0.wait();
        }
    }
    let mut listener = Command::new(std::env::current_exe().unwrap());
    listener
        .args(["--exact", "listens", "--ignored"])
        .env("CLANKEMON_HOME", &home.0)
        .env("CLANKEMON_PIPE", home.pipe());
    let listener = Listener(listener.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
    let start = Instant::now();
    while !home.0.join("listens").exists() {
        assert!(start.elapsed() < Duration::from_secs(20), "nobody listens");
        std::thread::sleep(Duration::from_millis(20));
    }
    listener
}

#[test]
#[ignore = "only for the test above"]
fn listens() {
    clankemon_events::we_are(clankemon_events::CLANKEMON);
    let home = clankemon_events::home().filter(|_| std::env::var_os("CLANKEMON_HOME").is_some()).unwrap();
    let door = clankemon_events::pipe::Door::open().unwrap();
    fs::write(home.join("listens"), "").unwrap();
    door.listen(|_| {});
}

#[test]
fn many_at_once_dont_disturb_each_other_or_the_agent() {
    let home = Home::new("many");
    let start = |home: &Home| {
        let mut hook = home.command("claude-code").spawn().unwrap();
        // On a slow computer, it can have given up before it read this.
        _ = hook.stdin.take().unwrap().write_all(REPORTS[0].as_bytes());
        hook
    };
    let began = Instant::now();
    let hooks: Vec<_> = (0..40).map(|_| start(&home)).collect();
    for hook in hooks {
        let output = hook.wait_with_output().unwrap();
        assert!(
            output.status.success() && output.stdout.is_empty() && output.stderr.is_empty(),
            "{output:?}"
        );
    }
    let took = began.elapsed();
    let log = home.log();
    let says = |line: &str, what: &str| line.contains(&format!("  WARN   hook      claude-code: {what}"));
    // Whoever says the same as the line before is counted there. Around midnight, that can happen once.
    let texts: Vec<_> = log.lines().map(|line| line[23..].split(" (×").next()).collect();
    assert!(texts.windows(2).filter(|two| two[0] == two[1]).count() <= 1, "{log}");
    if took < Duration::from_secs(1) {
        // All say the same. Around midnight, that can be two lines.
        assert!((1..=2).contains(&log.lines().count()), "{log}");
        assert!(log.lines().all(|line| says(line, "can't reach the program.")), "{log}");
        assert!(log.contains("(×"), "{log}");
    } else {
        // On a slow computer, some give up after a second, as they should. They say so in between, or not even that.
        let is_known = |line| {
            says(line, "can't reach the program.") || says(line, "it gave up after a second, while it ")
        };
        assert!(log.lines().all(is_known), "{log}");
    }
}

#[test]
fn it_gives_up_after_a_second_and_says_so() {
    let home = Home::new("slow");
    let start = Instant::now();
    // Its text never ends.
    let mut hook = home.command("claude-code").spawn().unwrap();
    let text = hook.stdin.take();
    assert!(hook.wait().unwrap().success());
    let took = start.elapsed().as_secs_f32();
    drop(text);
    assert!((0.8..5.).contains(&took), "{took}");
    let log = home.log();
    // Saying so may take the last tenth of the second. On a slow computer that's too short, and then it says nothing.
    let had_no_time = took >= 1. && log.is_empty();
    assert!(
        had_no_time || log.contains("claude-code: it gave up after a second, while it "),
        "{took}: {log}"
    );
}

/// A folder that it can't write to is no reason to say anything.
#[test]
fn without_a_log_its_silent() {
    let home = Home::new("nowhere");
    let file = home.0.join("file");
    fs::write(&file, "").unwrap();
    let nowhere = |home: &Path| {
        let mut hook = Command::new(env!("CARGO_BIN_EXE_clankemon-hook"));
        hook.args(["hook", "claude-code"]).env("CLANKEMON_HOME", home).env("CLANKEMON_PIPE", "/nowhere/sock");
        hook.stdin(Stdio::null()).output().unwrap()
    };
    let output = nowhere(&file.join("inside"));
    assert!(output.status.success() && output.stdout.is_empty() && output.stderr.is_empty(), "{output:?}");
}
