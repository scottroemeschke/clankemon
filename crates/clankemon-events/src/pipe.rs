//! The connection between the hook and the program: a named pipe on Windows, a socket
//! elsewhere. It only exists on this computer. Each event is one line of JSON.
//!
//! Whoever starts the program a second time uses it too, to ask the first one for its window.

use std::{
    fmt,
    io::{BufRead as _, BufReader, Read as _, Write as _},
};

use anyhow::{Context as _, Result};
use interprocess::local_socket::{
    GenericFilePath, GenericNamespaced, Listener, ListenerOptions, Name, Stream, prelude::*,
};
use serde::{Deserialize, Serialize};

use crate::{Event, log};

/// More than any real event. It stops a broken program from filling up the memory.
const LONGEST: u64 = 16 * 1024 * 1024;

/// What arrives.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Event(Box<Event>),
    /// Somebody started the program again, and wants to see its window.
    Open,
    /// The events after this one are from an agent that runs where [`crate::do_not_track`] is set.
    DoNotTrack,
}

/// How [`Message::Open`] is written. It isn't an event, so an older program only says that it's broken, and
/// goes on.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
enum Ask {
    Open,
    DoNotTrack,
}

fn name() -> Result<Name<'static>> {
    // For tests, so that they don't talk to the real one.
    let own = crate::own_variable("PIPE").and_then(|name| name.into_string().ok());
    if cfg!(windows) {
        let user = std::env::var("USERNAME").unwrap_or_default();
        Ok(own.unwrap_or(format!("{}-{user}", crate::us().name)).to_ns_name::<GenericNamespaced>()?)
    } else {
        let home = std::env::home_dir().context("this user has no home folder")?;
        let path = own.map_or_else(|| home.join(format!(".{}/runtime.sock", crate::us().name)), Into::into);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        Ok(path.to_fs_name::<GenericFilePath>()?)
    }
}

pub fn send(events: &[Event]) -> Result<()> {
    let mut lines = Vec::new();
    // A program from the start menu doesn't see what's only set in a terminal, so it has to hear it from here.
    if crate::us() == &crate::CLANKEMON && crate::do_not_track() {
        serde_json::to_writer(&mut lines, &Ask::DoNotTrack)?;
        lines.push(b'\n');
    }
    for event in events {
        serde_json::to_writer(&mut lines, event)?;
        lines.push(b'\n');
    }
    write(&lines)
}

/// Sends any text, as somebody else could. Only for tests.
#[doc(hidden)]
pub fn send_text(text: &str) -> Result<()> {
    write(format!("{text}\n").as_bytes())
}

/// Asks the one that's already running to show its window. Says if there is one.
pub fn ask_to_open() -> bool {
    serde_json::to_vec(&Ask::Open).is_ok_and(|mut line| {
        line.push(b'\n');
        write(&line).is_ok()
    })
}

fn write(lines: &[u8]) -> Result<()> {
    let mut stream = Stream::connect(name()?)?;
    stream.write_all(lines)?;
    stream.flush()?;
    Ok(())
}

/// Whether the program runs already.
pub fn is_taken() -> bool {
    name().is_ok_and(|name| Stream::connect(name).is_ok())
}

/// Waits for events and hands them over, one by one. It only returns when that's impossible, for
/// example because another one already listens.
pub fn listen(mut on_event: impl FnMut(Event)) -> Result<()> {
    Door::open()?.listen(|message| {
        if let Message::Event(event) = message {
            on_event(*event);
        }
    });
    Ok(())
}

/// Our end of the connection. On Windows, only one program at a time can have it, so whoever has it knows that
/// it's the only one.
pub struct Door(Listener);

/// Nobody can have the [`Door`] now.
#[derive(Debug, PartialEq)]
pub struct Taken;

impl fmt::Display for Taken {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("another one is already running")
    }
}

impl Door {
    /// From now on, what others send waits until [`Door::listen`].
    pub fn open() -> Result<Self> {
        let options = ListenerOptions::new().name(name()?).try_overwrite(true);
        Ok(Self(options.create_sync().context(Taken)?))
    }

    /// Hands over what arrives, one by one, as long as the program runs.
    pub fn listen(self, mut hear: impl FnMut(Message)) {
        for stream in self.0.incoming() {
            let stream = match stream {
                Ok(stream) => stream,
                Err(error) => {
                    log::warn("events", format_args!("somebody can't connect: {}", log::of_system(&error)));
                    continue;
                }
            };
            for line in BufReader::new(stream.take(LONGEST)).lines() {
                let line = match line {
                    Ok(line) => line,
                    Err(error) => {
                        log::warn("events", format_args!("an event broke off: {}", log::of_system(&error)));
                        break;
                    }
                };
                match read(&line) {
                    Ok(message) => hear(message),
                    Err(error) => log::warn("events", log::broken_json(&error)),
                }
            }
        }
    }
}

fn read(line: &str) -> serde_json::Result<Message> {
    serde_json::from_str(line).map(|event| Message::Event(Box::new(event))).or_else(|error| {
        match serde_json::from_str(line) {
            Ok(Ask::Open) => Ok(Message::Open),
            Ok(Ask::DoNotTrack) => Ok(Message::DoNotTrack),
            // An event is more likely, so its problem says more.
            Err(_) => Err(error),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_for_the_window_is_no_event() {
        let ask = serde_json::to_string(&Ask::Open).unwrap();
        assert_eq!(ask, r#"{"ask":"open"}"#);
        assert_eq!(read(&ask).unwrap(), Message::Open);
        assert_eq!(read(r#"{"ask":"do_not_track"}"#).unwrap(), Message::DoNotTrack);
        // That's all that an older program looks for.
        assert!(serde_json::from_str::<Event>(&ask).is_err());

        let event = r#"{"at":1,"harness":"x","session":"s","project":"/p","event":"session.seen"}"#;
        assert!(matches!(read(event).unwrap(), Message::Event(_)));
        assert!(read(r#"{"ask":"dance"}"#).is_err() && read("open").is_err());
    }
}
