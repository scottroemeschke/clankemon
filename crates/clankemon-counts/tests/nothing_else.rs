//! The whole way, from what happens to the bytes on the line, with made-up secrets everywhere. The server here only
//! listens on this computer.

use std::{
    io::{Read as _, Write as _},
    net::TcpListener,
    panic,
    process::Command,
    time::{Duration, Instant},
};

use clankemon_counts::{Ai, Answer, Counts, crashed, send};

const DAY: i64 = 20_822;
const SECRETS: [&str; 7] = [
    "secret-shop",
    "sk-or-v1-0123456789abcdef",
    "ada@example.com",
    "Ada Lovelace",
    "/home/ada/plans",
    "please fix the salaries",
    "gpt-of-ada",
];

/// Hears one whole request, and answers it. If something of it was left, Windows would throw the answer away.
fn hear(server: &TcpListener, says: &str) -> String {
    server.set_nonblocking(true).unwrap();
    let start = Instant::now();
    let mut stream = loop {
        match server.accept() {
            Ok((stream, _)) => break stream,
            Err(_) if start.elapsed().as_secs() < 10 => std::thread::sleep(Duration::from_millis(1)),
            Err(error) => panic!("nobody came: {error}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let (mut heard, mut some) = (Vec::new(), [0; 4096]);
    loop {
        let n = stream.read(&mut some).unwrap();
        assert!(n > 0, "it hung up in the middle");
        heard.extend_from_slice(&some[..n]);
        let text = String::from_utf8_lossy(&heard);
        let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
        let long = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.parse().ok());
        if body.len() >= long.unwrap_or(0) {
            stream.write_all(says.as_bytes()).unwrap();
            return text.into_owned();
        }
    }
}

#[test]
fn nothing_else_gets_out() {
    let home = std::env::temp_dir().join(format!("clankemon-nothing-else-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    // It changes what the whole program does when it crashes, so it gets a program of its own.
    let run = |what: &str| {
        let done = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", what, "--ignored"])
            .env("CLANKEMON_COUNTS_TEST", &home)
            .env("XDG_CURRENT_DESKTOP", SECRETS[3])
            .output()
            .unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stdout));
    };
    run("lives_a_life");

    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/send", server.local_addr().unwrap());
    let mut counts = Counts::open(&home, false, DAY + 7);
    counts.worked("claude-code", Ai::Other, DAY + 7);
    let ready = counts.take(DAY + 7);
    let heard: Vec<_> = std::thread::scope(|scope| {
        let hears = scope.spawn(|| {
            let says = "HTTP/1.1 204 No Content\r\nconnection: close\r\n\r\n";
            ready.iter().map(|_| hear(&server, says)).collect()
        });
        for (_, body) in &ready {
            assert_eq!(send(&address, body), Answer::Arrived);
        }
        hears.join().unwrap()
    });

    let kinds = heard.iter().map(|text| {
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        let mut names: Vec<_> =
            head.lines().skip(1).map(|line| line.split(':').next().unwrap().to_lowercase()).collect();
        names.sort();
        assert_eq!(
            names,
            ["accept", "accept-encoding", "content-length", "content-type", "host", "user-agent"]
        );
        assert!(
            head.starts_with("POST /send HTTP/1.1\r\n") && head.contains("user-agent: clankemon\r\n"),
            "{head}"
        );
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        body["message"].as_str().unwrap().to_string()
    });
    let kinds: Vec<_> = kinds.collect();
    assert_eq!(kinds, ["first-egg", "crash", "crash", "crash", "week"]);
    let everything = heard.join("\n") + &std::fs::read_to_string(home.join("sent.jsonl")).unwrap();
    std::fs::remove_dir_all(home).unwrap();
    for secret in SECRETS {
        assert!(!everything.contains(secret), "{secret} is in {everything}");
    }
    assert!(
        everything.contains("it's too late") && everything.contains("called `Result::unwrap()`"),
        "{everything}"
    );
    assert!(everything.contains("\"part\":\"unknown\""), "a thread with a strange name");
}

/// Our server may not exist yet, or not anymore. Then nothing crashes, and it's only tried again later.
#[test]
fn a_server_that_isnt_there_is_no_problem() {
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    assert_eq!(send(&format!("http://{closed}/send"), "{}"), Answer::Later, "nobody listens");
    assert_eq!(send("https://counts.clankemon.invalid/send", "{}"), Answer::Later, "no such name");
    assert_eq!(send("", "{}"), Answer::Later, "no address");

    for (says, answer) in [
        ("HTTP/1.1 503 Busy\r\ncontent-length: 0\r\n\r\n", Answer::Later),
        ("HTTP/1.1 530 No such site\r\ncontent-length: 4\r\n\r\n1016", Answer::Later),
        ("HTTP/1.1 302 Log in\r\nlocation: http://127.0.0.1:1/\r\ncontent-length: 0\r\n\r\n", Answer::Later),
        ("HTTP/1.1 404 Gone\r\ncontent-length: 13\r\n\r\n<html></html>", Answer::Refused),
        ("this isn't even HTTP\r\n\r\n", Answer::Later),
        ("", Answer::Later),
    ] {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/send", server.local_addr().unwrap());
        std::thread::scope(|scope| {
            scope.spawn(|| hear(&server, says));
            assert_eq!(send(&address, "{}"), answer, "{says:?}");
        });
    }
}

#[test]
#[ignore = "it takes 15 seconds"]
fn a_server_that_says_nothing_is_given_up() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let start = Instant::now();
    assert_eq!(send(&format!("http://{}/send", server.local_addr().unwrap()), "{}"), Answer::Later);
    assert!((14..20).contains(&start.elapsed().as_secs()), "{:?}", start.elapsed());
}

/// A week with everything that could go wrong.
#[test]
#[ignore = "only for the test above"]
fn lives_a_life() {
    let home = std::env::var_os("CLANKEMON_COUNTS_TEST").expect("a folder of its own");
    let mut counts = Counts::open(home.as_ref(), false, DAY);
    counts.choose(true, true, Ai::Other, DAY);
    for agent in SECRETS.into_iter().chain(["codex"]) {
        counts.worked(agent, Ai::Other, DAY);
    }
    counts.hatched(DAY);
    let frames = SECRETS.map(|secret| format!("reads \"{secret}\" at {secret}/main.rs:1"));
    panic::set_hook(Box::new(move |info| crashed(info, &frames)));
    let crash = |name: &str, what: fn()| {
        let thread = std::thread::Builder::new().name(name.into()).spawn(what).unwrap();
        assert!(thread.join().is_err());
    };
    crash("ai", || panic!("it's too late"));
    crash(SECRETS[4], || panic!("can't read {}", SECRETS.join(" ")));
    crash("events", || {
        let answer: Result<(), String> = std::hint::black_box(Err(SECRETS.join(" ")));
        answer.unwrap();
    });
    crash("events", || panic!("the fourth one isn't written"));
    counts.stops(DAY);
}
