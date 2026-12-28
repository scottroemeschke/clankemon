//! Somebody starts the program while it's already running. It's its own test program, because a program can say
//! only once who it is.

use std::{process::Command, sync::mpsc::channel, time::Duration};

use clankemon_events::{
    CLANKEMON, Event, Kind,
    pipe::{self, Door, Message, Taken},
    we_are,
};

#[test]
fn the_first_one_hears_it_and_still_gets_every_event() {
    let name = format!("clankemon-second-{}", std::process::id());
    let pipe = if cfg!(windows) { name.into() } else { std::env::temp_dir().join(name) };
    let done = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "with_its_own_connection", "--ignored"])
        .env("CLANKEMON_PIPE", &pipe)
        .output()
        .unwrap();
    _ = std::fs::remove_file(pipe);
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stdout));
}

#[test]
#[ignore = "only for the test above"]
fn with_its_own_connection() {
    // Never the real one.
    assert!(std::env::var_os("CLANKEMON_PIPE").is_some());
    we_are(CLANKEMON);
    assert!(!pipe::ask_to_open(), "nobody is there");

    let door = Door::open().unwrap();
    if cfg!(windows) {
        assert!(Door::open().err().unwrap().is::<Taken>(), "there's only one");
    }
    let (sender, heard) = channel();
    std::thread::spawn(move || door.listen(|message| _ = sender.send(message)));
    let event = |at| Event {
        at,
        harness: "claude-code".into(),
        session: "s".into(),
        project: "/code/blog".into(),
        helper: None,
        processes: vec![],
        kind: Kind::SessionSeen,
    };
    pipe::send(&[event(1), event(2)]).unwrap();
    assert!(pipe::ask_to_open());
    assert!(pipe::is_taken());
    pipe::send(&[event(3)]).unwrap();
    let next = || match heard.recv_timeout(Duration::from_secs(5)).unwrap() {
        Message::Event(event) => Some(*event),
        Message::Open | Message::DoNotTrack => None,
    };
    assert_eq!([next(), next(), next(), next()], [Some(event(1)), Some(event(2)), None, Some(event(3))]);
}
