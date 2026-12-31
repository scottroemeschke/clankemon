//! They change what the whole program does when it crashes, so each gets a program of its own.

use std::{fs, io::Read as _, net::TcpListener, path::Path, process::Command};

use clankemon_events::{
    Kind, log,
    pipe::{self, Door, Message},
};
use clankemon_mind::{Compatible, Key, Service};

use super::*;

/// Runs one of the ignored tests below, with its own folder and its own connection.
fn alone(name: &str, home: &Path) {
    _ = fs::remove_dir_all(home);
    let nobody = home.join("nobody");
    let done = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("log::tests::{name}"), "--ignored"])
        .env("CLANKEMON_HOME", home)
        .env(
            "CLANKEMON_PIPE",
            if cfg!(windows) {
                format!("log-{}", std::process::id())
            } else {
                home.join("sock").display().to_string()
            },
        )
        .env("CLANKEMON_LOG", "debug")
        .envs(clankemon_events::plugins::VARIABLES.map(|name| (name, &nobody)))
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}{}",
        String::from_utf8_lossy(&done.stdout),
        String::from_utf8_lossy(&done.stderr)
    );
}

fn folder(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("clankemon-log-{name}-{}", std::process::id()))
}

fn set_up_for_a_test() {
    // Never in your own folder.
    assert!(std::env::var_os("CLANKEMON_HOME").is_some());
    clankemon_events::we_are(clankemon_events::CLANKEMON);
    set_up(false);
}

#[test]
fn a_crash_is_in_the_log_without_your_texts() {
    let home = folder("crash");
    alone("crashes", &home);
    let text = fs::read_to_string(home.join("log.txt")).unwrap();
    fs::remove_dir_all(home).unwrap();
    assert!(text.contains("it crashed at crates/clankemon/src/log/tests.rs:"), "{text}");
    assert!(text.contains("in the thread one of ours: it's too late\n"), "{text}");
    assert!(text.contains("log::tests::too_late"), "who called it: {text}");
    assert!(!text.contains("secret"), "{text}");
    // Everything after a crash is still written.
    assert!(text.trim_end().ends_with("stop      the test is over"), "{text}");
}

#[test]
#[ignore = "only for the test above"]
fn crashes() {
    set_up_for_a_test();
    will_stop("the test is over");
    assert!(thread::Builder::new().name("one of ours".into()).spawn(too_late).unwrap().join().is_err());
    let yours = String::from("my secret plan");
    assert!(panic::catch_unwind(|| panic!("can't read {yours}")).is_err());
    stops();
}

#[inline(never)]
fn too_late() {
    panic!("it's too late")
}

/// All of it is made up.
const PRIVATE: [&str; 14] = [
    "Kowalski",
    "salary",
    "layoffs",
    "sk-proj-",
    "abcdefghij",
    "hunter22",
    "acme",
    "drop table",
    "fn pay",
    "curl",
    "jo.doe",
    "10.1.2.3",
    "pay_people",
    "api_token",
];

/// Something private in each place where an event has a text.
fn private_events() -> Vec<Event> {
    let prompt = "Cut the salary of Kowalski before the layoffs, the key is sk-proj-abcdefghij1234567890";
    let command = "curl -u jo.doe:hunter22 'https://10.1.2.3/v1?api_token=abcdefghij' -d 'drop table acme'";
    let path = "/home/jo.doe/acme pay/src/pay_people.rs";
    let kinds = [
        Kind::SessionStart { resumed: true },
        Kind::UserInput { text: prompt.into() },
        Kind::ToolStarted {
            tool: "mcp__acme__salary".into(),
            activity: clankemon_events::event::Activity::Editing,
            summary: path.into(),
        },
        Kind::ToolCompleted {
            tool: "Bash".into(),
            summary: command.into(),
            output: "fn pay(kowalski: Kowalski) {}".into(),
            failure: Some(clankemon_events::event::Failure {
                reason: clankemon_events::event::FailureReason::CommandFailed,
                message: format!("{path}: no such file"),
            }),
            took_ms: Some(3),
        },
        Kind::HelperStarted { name: "acme-layoffs".into() },
        Kind::TaskComplete { reason: clankemon_events::event::ReadyReason::Finished, answer: prompt.into() },
        Kind::SessionEnd { why: prompt.into() },
    ];
    let event = |kind| Event {
        at: 1,
        harness: "claude-code".into(),
        session: "acme-session".into(),
        project: path.into(),
        helper: Some("Kowalski".into()),
        processes: vec![],
        kind,
    };
    let unknown = Event { harness: "acme-agent".into(), ..event(Kind::SessionSeen) };
    kinds.into_iter().map(event).chain([unknown]).collect()
}

/// The whole way: the events go through the connection, their turn goes to an AI service that says everything back,
/// files with them in it are broken, and it crashes with them.
#[test]
fn nothing_private_gets_into_the_log_or_a_report() {
    let home = folder("private").join("acme salary");
    alone("does_private_work", &home);
    let log = fs::read_to_string(home.join("log.txt")).unwrap();
    let report = fs::read_to_string(home.join("report")).unwrap();
    fs::remove_dir_all(home.parent().unwrap()).unwrap();
    for text in [&log, &report] {
        let low = text.to_lowercase();
        for private in PRIVATE {
            assert!(!low.contains(&private.to_lowercase()), "`{private}` is in it:\n{text}");
        }
    }
    // It really was the whole way.
    for expected in [
        "claude-code: user.input, by a helper",
        "claude-code: tool.completed",
        "an unknown agent: session.seen",
        "the first one from claude-code",
        "events    the JSON ends too early, line 1, column",
        "it said 400: it doesn't accept the request",
        "it said 500: it has a problem of its own",
        "no answer: ConnectionRefused",
        "config.toml has a mistake: TOML parse error at line 1",
        "an egg is broken",
        "it crashed at",
        "sounds false",
        "an own address, with a key",
    ] {
        assert!(log.contains(expected), "`{expected}` isn't in it:\n{log}");
    }
    assert!(
        report.starts_with("```text\nversion: ")
            && report.contains("settings: ")
            && report.contains("it crashed"),
        "{report}"
    );
}

#[test]
#[ignore = "only for the test above"]
fn does_private_work() {
    set_up_for_a_test();
    let home = kept::home().unwrap();
    starts(true);
    let kept = Kept { sounds: false, screen: Some("Kowalski".into()), ..Kept::default() };
    about_settings(&kept);

    let events = private_events();
    let door = Door::open().unwrap();
    let (heard, all) = std::sync::mpsc::channel();
    thread::spawn(move || door.listen(|message| _ = heard.send(message)));
    let mut turns = clankemon_mind::Turns::default();
    let mut done = None;
    for (i, sent) in events.iter().enumerate() {
        pipe::send(std::slice::from_ref(sent)).unwrap();
        let Message::Event(event) = all.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!() };
        super::event(&event, i == 0);
        turns.apply(&event);
        done = done.or_else(|| turns.take());
    }
    send_nonsense();

    // The first answer isn't accepted, so it asks again with less.
    let turn = done.unwrap();
    let url = service_that_repeats([400, 500]);
    let service = |url: String| {
        Service::Compatible(Compatible { key: Key::new("hunter22"), url, model: "acme-salary".into() })
    };
    let ai = Ai {
        uses: Uses::Compatible,
        compatible: match service(url.clone()) {
            Service::Compatible(it) => it,
            _ => unreachable!(),
        },
        ..Ai::default()
    };
    about_ai(&ai);
    let categories = clankemon_core::Catalog::new(vec![]).categories;
    assert!(clankemon_mind::sort(&service(url), &turn, &categories).is_err());
    assert!(clankemon_mind::sort(&service("http://127.0.0.1:9/acme".into()), &turn, &categories).is_err());

    fs::write(home.join("config.toml"), "salary of Kowalski = hunter22").unwrap();
    failed("agents", "can't use it", &Rules::load().unwrap_err());
    about_settings(&kept);
    let broken = serde_json::from_str::<u32>("\"Kowalski\"").unwrap_err();
    failed(
        "draw",
        "an egg is broken",
        &anyhow::Error::new(broken).context(format!("in {}", home.join("x").display())),
    );
    // What GPUI could say.
    write(
        Level::Error,
        "gpui",
        "Failed to open URL 'https://10.1.2.3/v1?api_token=1' at /home/jo.doe/acme pay/a",
    );

    let private = format!("{events:?}");
    let done = thread::Builder::new().name("ai".into()).spawn(move || panic!("can't cut {private}")).unwrap();
    assert!(done.join().is_err());
    // A log from an older version wasn't cleaned.
    Files::new(home.clone(), "hook")
        .add(r"December 26, 2026, 9:05  can't read C:\Users\jo.doe\acme\pay_people.rs")
        .unwrap();
    fs::write(home.join("report"), report()).unwrap();
    stops();
}

/// Somebody else sends something into our connection.
fn send_nonsense() {
    let broken = r#"{"at":1,"event":"user.input","text":"the salary of Kowalski"#;
    pipe::send_text(broken).unwrap();
    thread::sleep(Duration::from_millis(200));
}

/// If the body is as long as the head says.
fn is_whole(request: &str) -> bool {
    let Some((head, body)) = request.split_once("\r\n\r\n") else { return false };
    let head = head.to_lowercase();
    let length = head.split("content-length: ").nth(1).and_then(|rest| rest.lines().next()?.parse().ok());
    length.map_or(body.ends_with("0\r\n\r\n"), |length: usize| body.len() >= length)
}

/// It answers with one of these each time, and with all that it got.
fn service_that_repeats(answers: [u16; 2]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    thread::spawn(move || {
        for (status, stream) in answers.into_iter().zip(listener.incoming()) {
            let mut stream = stream.unwrap();
            let mut got = vec![0; 64_000];
            let mut length = 0;
            // The body comes after an empty line, in one or two parts.
            while !is_whole(&String::from_utf8_lossy(&got[..length])) && length < got.len() {
                match stream.read(&mut got[length..]).unwrap() {
                    0 => break,
                    n => length += n,
                }
            }
            let said = String::from_utf8_lossy(&got[..length]);
            let body = serde_json::json!({ "error": { "message": said } }).to_string();
            let head = format!(
                "HTTP/1.1 {status} No\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all((head + &body).as_bytes()).unwrap();
        }
    });
    address
}

#[test]
fn what_happens_again_and_again_is_counted() {
    let line = |part, text: &str| Line {
        at: clankemon_events::Clock::now(),
        level: Level::Warn,
        part,
        text: text.into(),
    };
    let mut said = Said::default();
    let now = Instant::now();
    let written: Vec<_> =
        (0..1000).filter_map(|_| said.once(line("draw", "no eyes"), now)).map(|l| l.text).collect();
    let times = |n| format!("no eyes (×{n} since the last time it's here)");
    assert_eq!(written, ["no eyes".into(), times(9), times(90), times(900)]);
    let later = now + Duration::from_secs(4000);
    assert_eq!(said.once(line("draw", "no eyes"), later).unwrap().text, times(1), "after an hour");
    assert!(said.once(line("draw", "no mouth"), now).is_some());
    let event = || Line { level: Level::Debug, ..line("events", "claude-code: user.input") };
    assert!(said.once(event(), now).is_some() && said.once(event(), now).is_some(), "each event has a line");
    assert!(said.once(line("gpui", "from 10 to 20"), now).is_some());
    assert!(said.once(line("gpui", "from 20 to 40"), now).is_none(), "GPUI says it with other numbers");
}

#[test]
fn it_notices_when_the_last_time_didnt_end_properly() {
    let line = |part, text: &str| {
        let at = clankemon_events::Clock { now: 5_000, day: 155_587, hour: 9.5, month: 12 };
        log::Line { at, level: Level::Info, part, text: text.into() }.written()
    };
    let ended = |last: &[String]| how_it_ended(last);
    assert_eq!(ended(&[line("start", "version"), line("stop", "you chose Quit")]), None);
    assert_eq!(ended(&[]), None, "the first time");
    assert_eq!(ended(&["December 26, 2026, 9:05  it crashed".into()]), None, "from an older version");
    let broke_off = ended(&[line("stop", "x"), line("start", "version")]).unwrap();
    assert!(broke_off.contains("broke off") && broke_off.ends_with("2026-12-26 09:30:05.000"), "{broke_off}");
    let crash = line("crash", "it crashed\n1: a\n2: b");
    assert!(ended(&[crash]).unwrap().contains("it crashed"));
}

#[test]
fn only_what_you_changed_is_in_it() {
    assert_eq!(differences(&Kept::default()), Vec::<String>::new());
    let kept = Kept { on_top: false, music_volume: 0.7, screen: Some("x".into()), ..Kept::default() };
    assert_eq!(differences(&kept), ["on_top false", "music_volume 0.7"]);
    let anchor = crate::corner::Anchor { screen: Some("DELL".into()), ..Default::default() };
    let kept = Kept { anchor: Some(anchor), ..Kept::default() };
    assert_eq!(differences(&kept), ["anchor {corner:bottom_right,margin:medium}"]);
}

#[test]
fn a_crash_keeps_the_functions_that_led_there() {
    let short = |lines: &[&str]| shorten(lines.iter().map(|line| line.to_string()).collect(), 40);
    // As on Windows.
    let main = [
        "clankemon::log::crashed",
        "std::panicking::panic_with_hook at library/std/src/panicking.rs:833",
        "core::panicking::panic_fmt",
        "clankemon::ours",
        "gpui::run",
        "std::panicking::catch_unwind::do_call at library/std/src/panicking.rs:573",
        "std::panicking::catch_unwind at library/std/src/panicking.rs:541",
        "std::rt::lang_start_internal at library/std/src/rt.rs:171",
        "main",
    ];
    assert_eq!(short(&main)[..2], ["clankemon::ours", "gpui::run"]);
    assert_eq!(short(&main).len(), 4);
    let numbers = ["+0x12ab", "+0x34cd"];
    assert_eq!(short(&numbers), numbers, "without the names");
}
