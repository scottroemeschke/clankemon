use std::{
    io::{BufRead as _, BufReader, Write as _},
    net::TcpListener,
    path::PathBuf,
    thread,
};

use super::*;

/// Gives one answer after the other, and says what it was asked.
fn server(answers: Vec<String>) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = thread::spawn(move || {
        let answer = |text: &String| {
            let (mut stream, _) = listener.accept().unwrap();
            let lines = BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok);
            let asked: Vec<_> = lines.take_while(|line| !line.is_empty()).collect();
            // It may hang up before it has everything.
            _ = stream.write_all(text.as_bytes());
            asked.join("\n")
        };
        answers.iter().map(answer).collect()
    });
    (address, asked)
}

fn ok(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len())
}

fn moved(to: &str) -> String {
    format!("HTTP/1.1 301 Moved\r\nconnection: close\r\nlocation: {to}\r\ncontent-length: 0\r\n\r\n")
}

/// Only a finished one is out.
fn finished(numbers: [u32; 3]) -> Option<Newest> {
    Some(Newest { finished: Some(Version(numbers, Stage::Final)), early: None })
}

fn answer_to(body: &str) -> Option<Newest> {
    let (address, asked) = server(vec![ok(body)]);
    let newest = ask(&format!("{address}/releases"));
    asked.join().unwrap();
    newest
}

#[test]
fn it_says_nothing_about_you() {
    let (address, asked) =
        server(vec![ok(r#"[{"tag_name": "v1.2.3", "body": "<b>New</b>", "prerelease": false}]"#)]);
    assert_eq!(ask(&format!("{address}/releases")), finished([1, 2, 3]));
    let asked = asked.join().unwrap().remove(0).to_lowercase();
    let mut lines = asked.lines();
    assert_eq!(lines.next(), Some("get /releases http/1.1"));
    for line in lines {
        let (name, value) = line.split_once(": ").unwrap();
        match name {
            "host" => assert!(address.ends_with(value)),
            "user-agent" => assert_eq!(value, "clankemon"),
            "accept" => assert_eq!(value, "*/*"),
            "accept-encoding" => assert!(["gzip", "gzip, br"].contains(&value), "{value}"),
            _ => panic!("it also sends \"{line}\""),
        }
    }
}

#[test]
fn only_a_version_is_taken() {
    assert_eq!(answer_to(r#"[{"tag_name": "2.0.0"}]"#), finished([2, 0, 0]));
    for body in [
        r#"[{"tag_name": "v2.0.0", "draft": true}]"#,
        r#"[{"tag_name": "v2.0.0-evil.1"}]"#,
        r#"[{"tag_name": "v2.0.0-beta.1/../../evil"}]"#,
        r#"[{"tag_name": "v2.0.0/../../evil"}]"#,
        r#"[{"tag_name": 2}]"#,
        r#"{"tag_name": "v2.0.0"}"#,
        "[]",
        "<html>",
        "",
    ] {
        assert_eq!(answer_to(body), None, "{body}");
    }
    let long = format!(r#"[{{"body": "{}", "tag_name": "v2.0.0"}}]"#, "a".repeat(MOST_BYTES as usize));
    assert_eq!(answer_to(&long), None);
    let (address, asked) =
        server(vec!["HTTP/1.1 403 No\r\nconnection: close\r\ncontent-length: 0\r\n\r\n".into()]);
    assert_eq!(ask(&format!("{address}/releases")), None);
    asked.join().unwrap();
}

#[test]
fn an_early_one_only_counts_if_its_newer_than_the_finished_one() {
    let newest = |tags: &[&str]| {
        let releases: Vec<_> = tags.iter().map(|tag| format!(r#"{{"tag_name": "{tag}"}}"#)).collect();
        let Newest { finished, early } = answer_to(&format!("[{}]", releases.join(","))).unwrap();
        [finished, early].map(|version| version.map(|it| it.to_string()).unwrap_or_default())
    };
    assert_eq!(newest(&["v0.1.0-beta.1", "v0.1.0-prealpha.3"]), ["", "0.1.0-beta.1"]);
    assert_eq!(newest(&["v0.1.0-beta.2", "v0.1.0", "v0.1.0-rc.1"]), ["0.1.0", ""]);
    assert_eq!(newest(&["v1.0.1", "v1.1.0-beta.9", "v1.1.0-beta.10", "nightly"]), ["1.0.1", "1.1.0-beta.10"]);
}

#[test]
fn it_only_follows_on_the_same_server() {
    let new = ok(r#"[{"tag_name": "v3.0.1"}]"#);
    let (address, asked) = server(vec![moved("/repositories/7/releases"), new.clone()]);
    assert_eq!(ask(&format!("{address}/releases")), finished([3, 0, 1]));
    assert!(asked.join().unwrap()[1].starts_with("GET /repositories/7/releases "));

    // Nobody asks this one, or it would wait forever, so it isn't joined.
    let (other, _) = server(vec![new]);
    let (address, asked) = server(vec![moved(&format!("{other}/releases"))]);
    assert_eq!(ask(&format!("{address}/releases")), None);
    asked.join().unwrap();

    let (address, asked) = server(vec![moved("/again"); MOST_MOVES + 1]);
    assert_eq!(ask(&format!("{address}/releases")), None);
    assert_eq!(asked.join().unwrap().len(), MOST_MOVES + 1);

    let from = "https://api.github.com/repos/a/b/releases";
    let to = |to: &str| moved_to(from, to);
    assert_eq!(to("https://api.github.com/repositories/7").unwrap(), "https://api.github.com/repositories/7");
    for bad in [
        "https://api.github.com.evil.com/a",
        "https://api.github.com@evil.com/a",
        "http://api.github.com/a",
        "https://evil.com/",
        "//evil.com/a",
        "https://api.github.com//evil.com",
        "evil",
        "",
    ] {
        assert_eq!(to(bad), None, "{bad}");
    }
}

#[test]
fn versions_are_read_strictly_and_compared_as_numbers() {
    let read = |text| Version::read(text);
    assert_eq!(read("v1.10.0"), Some(Version([1, 10, 0], Stage::Final)));
    assert_eq!(read("v1.10.0-beta.2"), Some(Version([1, 10, 0], Stage::Beta(2))));
    for bad in [
        "1.2",
        "1.2.3.4",
        "vv1.2.3",
        "1.02.3",
        "1.2.3 ",
        "1.2.+3",
        "1.2.-3",
        "1..3",
        "1.2.123456",
        "1.2.3-",
        "1.2.3-beta",
        "1.2.3-beta.0",
        "1.2.3-beta.01",
        "1.2.3-beta.1.1",
        "1.2.3-Beta.1",
        "",
        "١.٢.٣",
    ] {
        assert_eq!(read(bad), None, "{bad}");
    }
    let is_newer = |new, ours| read(new).unwrap().is_newer_than(ours);
    assert!(is_newer("1.10.0", "1.9.9") && is_newer("2.0.0", "1.99.99"));
    assert!(!is_newer("1.0.0", "1.0.0") && !is_newer("0.9.0", "1.0.0"));
    // Each comes before the next, and the name says nothing about that.
    let all = ["1.0.0-prealpha.3", "1.0.0-alpha.1", "1.0.0-beta.1", "1.0.0-beta.10", "1.0.0-rc.1", "1.0.0"];
    for pair in all.windows(2) {
        assert!(is_newer(pair[1], pair[0]) && !is_newer(pair[0], pair[1]), "{pair:?}");
    }
    assert!(all.iter().all(|version| read(version).unwrap().to_string() == *version));
    assert!(is_newer("1.0.0", "1.0.0-rc.1") && !is_newer("1.0.0", "1.0.1-rc.1"));
    assert!(read(env!("CARGO_PKG_VERSION")).is_some(), "or it never hears of a newer one");
}

#[test]
fn it_asks_once_a_day() {
    let asked = |at| Updates { asked: at, ..Updates::default() };
    assert!(is_due(&asked(None), 5));
    assert!(!is_due(&asked(Some(DAY)), DAY) && !is_due(&asked(Some(DAY)), 2 * DAY - 1));
    assert!(is_due(&asked(Some(DAY)), 2 * DAY));
    assert!(is_due(&asked(Some(DAY)), DAY - 1), "the clock was wrong");
}

#[test]
fn a_hidden_version_stays_away_until_the_next_one() {
    let some = |text: &str| (!text.is_empty()).then(|| text.to_string());
    let with = |newest: &str, early: &str, hidden: &str, hidden_early: &str, ours: &str| {
        let updates = Updates {
            newest: some(newest),
            early: some(early),
            hidden: some(hidden),
            hidden_early: some(hidden_early),
            ..Updates::default()
        };
        let all: Vec<_> = new_ones(&updates, ours).iter().map(ToString::to_string).collect();
        all.join(" ")
    };
    assert_eq!(with("", "", "", "", "1.0.0"), "");
    assert_eq!(with("1.1.0", "", "", "", "1.0.0"), "1.1.0");
    assert_eq!(with("1.1.0", "", "1.1.0", "", "1.0.0"), "");
    assert_eq!(with("1.2.0", "", "1.1.0", "", "1.0.0"), "1.2.0");
    // Both, and each can be hidden.
    assert_eq!(with("1.1.0", "1.2.0-beta.1", "", "", "1.0.0"), "1.1.0 1.2.0-beta.1");
    assert_eq!(with("1.1.0", "1.2.0-beta.1", "1.1.0", "", "1.0.0"), "1.2.0-beta.1");
    assert_eq!(with("1.1.0", "1.2.0-beta.2", "", "1.2.0-beta.1", "1.0.0"), "1.1.0 1.2.0-beta.2");
    assert_eq!(with("", "0.1.0-beta.2", "", "", "0.1.0-beta.1"), "0.1.0-beta.2");
    // After you've updated, or if somebody wrote into the file.
    assert_eq!(with("1.0.0", "1.0.0-rc.1", "", "", "1.0.0"), "");
    assert_eq!(with("<b>9.0.0", "9.0.0-<b>.1", "", "", "1.0.0"), "");
}

#[test]
fn an_agent_with_do_not_track_counts_for_a_week() {
    let updates = Updates { do_not_track: Some(100), ..Updates::default() };
    assert!(is_set_for_agent(&updates, 100) && is_set_for_agent(&updates, 106));
    assert!(!is_set_for_agent(&updates, 107) && !is_set_for_agent(&Updates::default(), 100));
}

#[test]
fn the_address_is_one_of_github() {
    assert_eq!(address("https://github.com/a/b"), "https://api.github.com/repos/a/b/releases?per_page=10");
    let name = PROJECT.strip_prefix("https://github.com/").unwrap_or_default();
    assert!(PROJECT.is_empty() || name.split('/').filter(|part| !part.is_empty()).count() == 2, "{PROJECT}");
    assert!(!PROJECT.ends_with('/') && !PROJECT.ends_with(".git"));
}

#[test]
fn each_way_of_installing_has_its_part_of_the_instructions() {
    assert_eq!(instructions(Path::new("/home/a/.local/bin/clankemon")), INSTRUCTIONS[3]);
    assert_eq!(instructions(Path::new("/home/a/.cargo/bin/clankemon")), INSTRUCTIONS[1]);
    let mac = "/Users/a/Applications/Clankemon.app/Contents/MacOS/clankemon";
    assert_eq!(instructions(Path::new(mac)), INSTRUCTIONS[2]);
    let folder = std::env::temp_dir().join(format!("clankemon-updates-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Uninstall.exe"), "").unwrap();
    assert_eq!(instructions(&folder.join("clankemon.exe")), INSTRUCTIONS[0]);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// On Windows, only the code is there.
fn page(name: &str) -> Option<String> {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(name)).ok()
}

#[test]
fn the_instructions_are_there() {
    for link in INSTRUCTIONS {
        let (name, part) = link.split_once('#').unwrap();
        let Some(page) = page(&format!("docs/program/{name}")) else { continue };
        let is_title = |line: &str| {
            line.starts_with('#') && line.to_lowercase().replace(' ', "-").ends_with(&format!("#-{part}"))
        };
        assert!(page.lines().any(is_title), "{link}");
    }
}

/// Whoever reads that nothing goes out would be angry about this.
#[test]
fn our_pages_say_that_it_asks() {
    for name in ["site/index.html", "README.md", "docs/program/privacy.md"] {
        let Some(page) = page(name) else { continue };
        assert!(page.contains("asks GitHub once a day"), "{name}");
        assert!(!page.contains("nothing leaves your computer"), "{name}");
    }
}
