use super::*;

/// A Monday, January 4, 2027.
const MONDAY: i64 = 20_822;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("clankemon-counts-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn open(&self, today: i64) -> Counts {
        Counts::open(&self.0, false, today)
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap_or_default()
    }

    /// As a crash would leave it.
    fn leave_crashes(&self, number: usize) {
        let crash = crate::message::Crash {
            place: "crates/clankemon/src/game.rs:1".into(),
            part: "main".into(),
            reason: "it's too late".into(),
            frames: vec![],
        };
        let crash = || serde_json::to_string(&Message::new(What::Crash(crash.clone()))).unwrap();
        let lines: Vec<_> = (0..number).map(|_| crash()).collect();
        fs::write(self.0.join("crash.jsonl"), lines.join("\n")).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

/// What goes out, as if all of it arrived.
fn sent(counts: &mut Counts, today: i64) -> Vec<serde_json::Value> {
    let ready = counts.take(today);
    ready.iter().for_each(|(once, _)| counts.answered(once, Answer::Arrived, today));
    ready.iter().map(|(_, body)| serde_json::from_str(body).unwrap()).collect()
}

fn names(sent: &[serde_json::Value]) -> Vec<&str> {
    sent.iter().map(|message| message["message"].as_str().unwrap()).collect()
}

#[test]
fn nothing_is_sent_or_counted_before_you_say_yes() {
    let folder = Folder::new("before");
    folder.leave_crashes(1);
    let mut counts = folder.open(MONDAY);
    counts.worked("codex", Ai::Off, MONDAY);
    counts.hatched(MONDAY);
    assert_eq!((counts.state(MONDAY), counts.take(MONDAY)), (State::Unknown, vec![]));
    assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 0, "nothing is written either");
    assert!(counts.should_ask(MONDAY));

    // You see the question and close the window. That's a no, and nobody asks twice.
    counts.asks(MONDAY);
    let mut counts = folder.open(MONDAY + 1);
    counts.worked("codex", Ai::Off, MONDAY + 1);
    assert!(!counts.should_ask(MONDAY + 1) && counts.take(MONDAY + 1).is_empty());
    assert!(!folder.read("counts.json").contains("codex") && counts.sent().is_none());
}

#[test]
fn with_a_yes_it_sends_one_message_a_week() {
    let folder = Folder::new("weeks");
    let mut counts = folder.open(MONDAY);
    counts.choose(true, true, Ai::OpenRouter, MONDAY);
    let first = sent(&mut counts, MONDAY);
    assert_eq!(names(&first), ["started"]);
    assert_eq!((&first[0]["connected"], &first[0]["ai"]), (&true.into(), &"openrouter".into()));

    // The rest of that week only counts.
    for day in MONDAY..MONDAY + 7 {
        counts.worked("codex", Ai::OpenRouter, day);
        counts.worked("my-own-agent", Ai::OpenRouter, day);
        counts.hatched(day);
    }
    assert_eq!(names(&sent(&mut counts, MONDAY + 6)), ["first-egg"]);

    counts.worked("claude-code", Ai::Off, MONDAY + 7);
    counts.worked("claude-code", Ai::Off, MONDAY + 8);
    let week = sent(&mut counts, MONDAY + 8);
    assert_eq!(names(&week), ["week"]);
    assert_eq!(week[0]["agents"], serde_json::json!(["codex", "claude-code"]));
    let fields = ["started_in", "eggs", "ended_badly", "ai"].map(|field| week[0][field].to_string());
    assert_eq!(fields, ["\"2027-W01\"", "\"more\"", "0", "\"off\""]);

    counts.worked("codex", Ai::Off, MONDAY + 14);
    assert_eq!(sent(&mut counts, MONDAY + 14)[0]["eggs"], "0", "it's only since the last message");
    // Choosing yes once more isn't a new start.
    counts.choose(true, true, Ai::Off, MONDAY + 14);
    assert!(sent(&mut counts, MONDAY + 14).is_empty());

    let file = folder.read("sent.jsonl");
    assert_eq!(file.lines().count(), 4);
    assert_eq!(serde_json::from_str::<serde_json::Value>(file.lines().next().unwrap()).unwrap(), first[0]);
}

#[test]
fn turning_it_off_counts_at_once_and_deletes_what_waits() {
    let folder = Folder::new("off");
    let mut counts = folder.open(MONDAY);
    counts.choose(true, false, Ai::Local, MONDAY);
    counts.hatched(MONDAY);
    folder.leave_crashes(1);
    counts.choose(false, false, Ai::Local, MONDAY);
    assert_eq!((counts.state(MONDAY), counts.take(MONDAY)), (State::Off, vec![]));
    assert!(!folder.0.join("crash.jsonl").exists() && !folder.0.join("sent.jsonl").exists());
    let mut counts = folder.open(MONDAY + 7);
    counts.worked("codex", Ai::Local, MONDAY + 7);
    assert!(counts.take(MONDAY + 7).is_empty() && !counts.should_ask(MONDAY + 7));
}

#[test]
fn do_not_track_wins_wherever_its_set() {
    let folder = Folder::new("forbidden");
    let mut counts = folder.open(MONDAY);
    counts.choose(true, true, Ai::Off, MONDAY);
    // Your agent runs with it.
    counts.do_not_track(MONDAY);
    counts.worked("codex", Ai::Off, MONDAY + 1);
    assert_eq!((counts.state(MONDAY + 1), counts.take(MONDAY + 1)), (State::Forbidden, vec![]));
    assert_eq!(folder.open(MONDAY + 6).state(MONDAY + 6), State::Forbidden, "also after a restart");
    assert_eq!(folder.open(MONDAY + 7).state(MONDAY + 7), State::Sends, "nobody sets it anymore");

    let mut here = Counts::open(&folder.0, true, MONDAY + 20);
    here.worked("codex", Ai::Off, MONDAY + 20);
    assert!(here.take(MONDAY + 20).is_empty() && !here.should_ask(MONDAY + 20));
}

#[test]
fn what_didnt_arrive_is_sent_again_but_not_a_week_thats_over() {
    let folder = Folder::new("later");
    let mut counts = folder.open(MONDAY);
    counts.choose(true, true, Ai::Off, MONDAY);
    counts.hatched(MONDAY);
    let first = counts.take(MONDAY);
    assert_eq!(first.len(), 2);
    assert!(counts.take(MONDAY).is_empty(), "they're still on their way");
    first.iter().for_each(|(once, _)| counts.answered(once, Answer::Later, MONDAY));

    let mut counts = folder.open(MONDAY + 1);
    assert_eq!(counts.take(MONDAY + 1), first, "with the same numbers, so nothing counts twice");
    let mut counts = folder.open(MONDAY + 7);
    let left = counts.take(MONDAY + 7);
    assert_eq!(left, first[1..], "the first egg has no week");
    counts.answered(&left[0].0, Answer::Refused, MONDAY + 7);
    assert!(folder.open(MONDAY + 7).take(MONDAY + 7).is_empty());
    assert_eq!(folder.read("sent.jsonl").lines().count(), 2, "each one is there once");
}

#[test]
fn while_the_server_is_gone_it_hardly_ever_tries() {
    let folder = Folder::new("gone");
    let mut counts = folder.open(MONDAY);
    counts.choose(true, true, Ai::Off, MONDAY);
    counts.hatched(MONDAY);
    // An agent that does something every second for two days.
    let (start, mut tries) = (Instant::now(), Vec::new());
    for second in 0..2 * 24 * 60 * 60 {
        let now = start + Duration::from_secs(second);
        let ready = counts.take_at(MONDAY, now);
        if !ready.is_empty() {
            assert_eq!(ready.len(), 2);
            tries.push(second / 60);
            ready.iter().for_each(|(once, _)| counts.answered_at(once, Answer::Later, MONDAY, now));
        }
    }
    assert_eq!(tries, [0, 10, 30, 70, 150, 310, 630, 1270, 1990, 2710]);
    // It's back.
    let now = start + Duration::from_hours(72);
    let ready = counts.take_at(MONDAY, now);
    ready.iter().for_each(|(once, _)| counts.answered_at(once, Answer::Arrived, MONDAY, now));
    assert!(ready.len() == 2 && counts.pause.is_none() && counts.take_at(MONDAY, now).is_empty());
}

#[test]
fn without_the_file_that_shows_it_nothing_is_sent() {
    let folder = Folder::new("unseen");
    let mut counts = folder.open(MONDAY);
    counts.choose(true, true, Ai::Off, MONDAY);
    fs::create_dir(folder.0.join("sent.jsonl")).unwrap();
    assert!(counts.take(MONDAY).is_empty());
    fs::remove_dir(folder.0.join("sent.jsonl")).unwrap();
    assert_eq!(counts.take(MONDAY).len(), 1);
}

#[test]
fn it_sends_three_crashes_a_day() {
    let folder = Folder::new("crashes");
    folder.open(MONDAY).choose(true, true, Ai::Off, MONDAY);
    folder.leave_crashes(2);
    assert_eq!(names(&sent(&mut folder.open(MONDAY), MONDAY)), ["started", "crash", "crash"]);
    folder.leave_crashes(2);
    assert_eq!(names(&sent(&mut folder.open(MONDAY), MONDAY)), ["crash"]);
    folder.leave_crashes(1);
    assert!(sent(&mut folder.open(MONDAY), MONDAY).is_empty());
    folder.leave_crashes(5);
    assert_eq!(sent(&mut folder.open(MONDAY + 1), MONDAY + 1).len(), 3);
}

#[test]
fn it_knows_when_it_was_gone_without_a_goodbye() {
    let folder = Folder::new("goodbye");
    folder.open(MONDAY).choose(true, true, Ai::Off, MONDAY);
    // Gone, then properly ended, then gone, then a crash that we know of, then another version.
    folder.open(MONDAY).stops(MONDAY);
    drop(folder.open(MONDAY));
    drop(folder.open(MONDAY));
    folder.leave_crashes(1);
    drop(folder.open(MONDAY));
    let file = folder.0.join("counts.json");
    let older = fs::read_to_string(&file).unwrap();
    let older = older.replace(&format!("\"runs\": \"{}\"", env!("CARGO_PKG_VERSION")), "\"runs\": \"0.0.1\"");
    fs::write(&file, older).unwrap();
    let mut counts = folder.open(MONDAY + 7);
    counts.worked("codex", Ai::Off, MONDAY + 7);
    let week = sent(&mut counts, MONDAY + 7);
    assert_eq!(week.last().unwrap()["ended_badly"], 2);
}

#[test]
fn a_longer_list_asks_again_and_the_old_yes_stays() {
    let folder = Folder::new("list");
    let mut counts = folder.open(MONDAY);
    counts.choose(true, true, Ai::Off, MONDAY);
    // As if we had added something since then.
    (counts.kept.choice, counts.kept.asked) = (Some(Choice { sends: true, list: LIST - 1 }), LIST - 1);
    assert!(counts.should_ask(MONDAY) && counts.state(MONDAY) == State::Sends);
    counts.asks(MONDAY);
    assert!(!counts.should_ask(MONDAY));
    assert_eq!(counts.kept.choice.unwrap().list, LIST - 1, "seeing it isn't a yes");
    counts.choose(false, true, Ai::Off, MONDAY);
    assert!(!counts.should_ask(MONDAY));
}

#[test]
fn everybody_can_see_what_would_be_sent() {
    let [(_, now), (_, week), (_, crash)] = examples(true, Ai::Local, MONDAY);
    assert!(now.contains("\"connected\": true") && now.contains("\"ai\": \"local\""), "{now}");
    assert!(week.contains("2027-W01") && crash.contains("game.rs:308"));
}

#[test]
fn a_broken_file_is_like_no_answer() {
    let folder = Folder::new("broken");
    fs::write(folder.0.join("counts.json"), "half of").unwrap();
    assert_eq!(folder.open(MONDAY).state(MONDAY), State::Unknown);
}
