//! What went wrong, written down so that we can find out why on somebody else's computer. What a log looks like, and
//! what's never in it: `docs/program/problems.md` and `docs/program/privacy.md`.
//!
//! **Everybody may read a log.** So only write fixed words and numbers, and never what comes from you, an agent or a
//! service. [`why`] and [`clean`] are the net below that, and not a reason to write more.

use std::{
    error::Error,
    fmt::{self, Display},
    fs, io,
    io::{Read as _, Seek as _, SeekFrom, Write as _},
    panic::PanicHookInfo,
    path::PathBuf,
    sync::{
        LazyLock, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use regex::{Captures, Regex};

use crate::{Clock, clock::FROM_1601_TO_1970, date, secrets};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warn,
    Info,
    /// Only if you asked for it, see [`show_more`].
    Debug,
}

impl Level {
    fn name(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
            Self::Debug => "DEBUG",
        }
    }
}

/// Something that happened. Nobody has cleaned its text yet.
#[derive(Clone, Debug)]
pub struct Line {
    pub at: Clock,
    pub level: Level,
    /// The part of the program, in one word.
    pub part: &'static str,
    pub text: String,
}

type Sink = Box<dyn Fn(Line) + Send + Sync>;

static SINK: OnceLock<Sink> = OnceLock::new();
static MORE: AtomicBool = AtomicBool::new(false);

/// Says where the lines go. Before that, nobody hears of them. Only the first call counts.
pub fn to(sink: impl Fn(Line) + Send + Sync + 'static) {
    _ = SINK.set(Box::new(sink));
}

/// Whether what's only for a closer look is written too. `CLANKEMON_LOG=debug` always turns it on.
pub fn show_more(more: bool) {
    let asked = crate::own_variable("LOG").is_some_and(|level| level.eq_ignore_ascii_case("debug"));
    MORE.store(more || asked, Ordering::Relaxed);
}

pub fn shows_more() -> bool {
    MORE.load(Ordering::Relaxed)
}

/// `part` is a single word, such as `sound`.
pub fn write(level: Level, part: &'static str, text: impl Display) {
    if let Some(sink) = SINK.get()
        && (level < Level::Debug || shows_more())
    {
        sink(Line { at: Clock::now(), level, part, text: text.to_string() });
    }
}

pub fn error(part: &'static str, text: impl Display) {
    write(Level::Error, part, text);
}

pub fn warn(part: &'static str, text: impl Display) {
    write(Level::Warn, part, text);
}

pub fn info(part: &'static str, text: impl Display) {
    write(Level::Info, part, text);
}

pub fn debug(part: &'static str, text: impl Display) {
    write(Level::Debug, part, text);
}

/// Something didn't work, and this is why.
pub fn failed(part: &'static str, what: impl Display, error: &anyhow::Error) {
    write(Level::Error, part, format_args!("{what}: {}", why(error)));
}

/// An error without what it could quote. The usual text of an error in a file has a piece of that file in it.
pub fn why(error: &anyhow::Error) -> String {
    error.chain().map(one).collect::<Vec<_>>().join(": ")
}

fn one(error: &(dyn Error + 'static)) -> String {
    if let Some(error) = error.downcast_ref() {
        return broken_json(error);
    }
    if let Some(error) = error.downcast_ref() {
        return of_system(error);
    }
    // For TOML, the first line says where the mistake is, and the next ones show it.
    let text = error.to_string();
    let first = text.lines().next().unwrap_or_default();
    let is_toml = error.is::<toml::de::Error>() || error.is::<toml_edit::TomlError>();
    if is_toml && !first.starts_with("TOML parse error at") { "broken TOML".into() } else { first.into() }
}

/// Where it's broken, without what's there.
pub fn broken_json(error: &serde_json::Error) -> String {
    let what = match error.classify() {
        serde_json::error::Category::Io => "can't read the JSON",
        serde_json::error::Category::Syntax => "broken JSON",
        serde_json::error::Category::Data => "unexpected JSON",
        serde_json::error::Category::Eof => "the JSON ends too early",
    };
    format!("{what}, line {}, column {}", error.line(), error.column())
}

/// What the system says, always in the same words. Its own are in your language.
pub fn of_system(error: &io::Error) -> String {
    match error.raw_os_error() {
        Some(code) => format!("{:?}, system error {code}", error.kind()),
        None => format!("{:?}", error.kind()),
    }
}

/// Where it crashed, and why, if that's a fixed text. Any other text could have a part of your work in it, such as the
/// message that it couldn't cut.
pub fn crash(info: &PanicHookInfo) -> String {
    let place = info.location().map(|at| format!(" at {}:{}", short(at.file()), at.line()));
    let thread = std::thread::current().name().map(|name| format!(" in the thread {name}"));
    format!("it crashed{}{}: {}", place.unwrap_or_default(), thread.unwrap_or_default(), why_it_crashed(info))
}

/// Only what's always the same.
pub fn why_it_crashed(info: &PanicHookInfo) -> String {
    match (info.payload().downcast_ref::<&'static str>(), info.payload().downcast_ref::<String>()) {
        (Some(fixed), _) => (*fixed).to_string(),
        (_, Some(text)) => fixed_part(text),
        _ => "without a text".into(),
    }
}

/// What's always the same in the usual texts of Rust.
fn fixed_part(text: &str) -> String {
    static NUMBERS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(index out of bounds: the len is \d+ but the index is \d+|(?:range|slice) [a-z ]*index [a-z ]*\d+[a-z ]*\d*|(?:RefCell )?already (?:mutably )?borrowed)",
        )
        .expect("a valid pattern")
    });
    if let Some(found) = NUMBERS.find(text) {
        return found.as_str().into();
    }
    let starts =
        ["called `Result::unwrap()` on an `Err` value", "called `Result::unwrap_err()` on an `Ok` value"];
    let start = starts.into_iter().find(|start| text.starts_with(start));
    start.map_or("its text isn't here, because it could have a part of your work in it".into(), |s| {
        format!("{s}, which isn't shown")
    })
}

/// Without the folders of whoever built it: `gpui-0.3.0/src/window.rs`.
pub fn short(file: &str) -> String {
    let file = file.replace('\\', "/");
    if let Some((_, of_crate)) = file.split_once("/registry/src/") {
        return of_crate.split_once('/').map_or(of_crate, |(_, rest)| rest).into();
    }
    if let Some((_, of_rust)) = file.split_once("/rustc/") {
        return of_rust.split_once('/').map_or(of_rust, |(_, rest)| rest).into();
    }
    if let Some((_, ours)) = file.rsplit_once("/crates/")
        && ours.starts_with("clankemon")
    {
        return format!("crates/{ours}");
    }
    let is_whole = file.starts_with('/') || file.contains(':');
    if is_whole { file.rsplit('/').next().unwrap_or_default().into() } else { file }
}

const A_PATH: &str = "[path]";

/// The files that we work with. Everybody has them, so their names say nothing. Of any other file, not even the name
/// stays.
const KNOWN: [&str; 7] = [
    ".claude/settings.json",
    ".codex/hooks.json",
    ".config/opencode/plugins/clankemon.js",
    ".pi/agent/extensions/clankemon.js",
    ".copilot/hooks/clankemon.json",
    ".gemini/config/hooks.json",
    ".qwen/settings.json",
];

/// The last net: takes out keys, addresses, paths, whatever is in quotes, and your name.
pub fn clean(text: &str) -> String {
    struct Patterns {
        address: Regex,
        in_folders: Regex,
        quote: Regex,
        unknown: Regex,
        you: Option<Regex>,
    }
    static ALL: LazyLock<Patterns> = LazyLock::new(|| {
        let new = |pattern: &str| Regex::new(pattern).expect("a valid pattern");
        Patterns {
            address: new(r#"[A-Za-z][A-Za-z0-9+.-]*://[^\s"`<>]+"#),
            in_folders: new(r"[\w.@~+-]*(?:[\\/]+[\w.@~+-]+)+"),
            quote: new(r#""[^"\n]*(?:"|$)"#),
            unknown: new(r"(unknown (?:field|variant)) `[^`\n]*(?:`|$)"),
            you: you(),
        }
    });
    let mut text = text.to_string();
    // Yours can be somewhere else, and then nobody would recognize our own files.
    if let Some(home) = crate::home().map(|home| home.to_string_lossy().into_owned()).filter(|h| h.len() > 3)
    {
        text = text.replace(&home, OURS);
    }
    let text = ALL.address.replace_all(&text, "[address]");
    let text = secrets::remove(&text);
    let text = paths(&text);
    let text = ALL.in_folders.replace_all(&text, |found: &Captures| in_folders(&found[0]));
    let text = ALL.quote.replace_all(&text, "\"…\"");
    let text = ALL.unknown.replace_all(&text, "$1 `…`");
    match &ALL.you {
        Some(you) => you.replace_all(&text, "[you]").into_owned(),
        None => text.into_owned(),
    }
}

/// Our folder, wherever it is.
const OURS: &str = "~/.clankemon";

fn paths(text: &str) -> String {
    // It goes on until something that can't be in a path. Names of folders have spaces, so it often takes a few words
    // too many. That's better than one too few.
    static PATH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(^|[\s"'`(\[{<=,;:])((?:[A-Za-z]:[\\/]|\\\\|~[\\/]|/)[^\s"`|<>*?](?:[^\n"`:|<>*?]|:\S)*)"#,
        )
        .expect("a valid pattern")
    });
    PATH.replace_all(text, |found: &Captures| format!("{}{}", &found[1], known(&found[2]))).into_owned()
}

fn known(path: &str) -> String {
    let path = path.replace('\\', "/");
    let known = KNOWN.iter().find(|known| path.contains(&format!("/{known}")));
    if let Some(known) = known {
        return format!("~/{known}");
    }
    // Only our program makes files there. The name ends where a sentence goes on.
    let ours = path.split_once("/.clankemon").filter(|(_, rest)| rest.is_empty() || rest.starts_with('/'));
    let Some((_, rest)) = ours else { return A_PATH.into() };
    let is_of_name = |c: char| c.is_ascii_alphanumeric() || "./-".contains(c);
    let end = rest.find(|c| !is_of_name(c)).unwrap_or(rest.len());
    let (name, then) = rest.split_at(end);
    // The sentence goes on, and it can have another path.
    let then = if then.starts_with(' ') { paths(then) } else { String::new() };
    let name = name.split('/').nth(1).unwrap_or_default();
    if name.is_empty() { format!("{OURS}{then}") } else { format!("{OURS}/{name}{then}") }
}

/// `src/pay/salaries.ts`. Only the places in our own code and in our libraries stay.
fn in_folders(path: &str) -> String {
    static CODE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:crates|library|[\w-]+-\d+\.\d+\.\d+[\w.+-]*)/[\w./-]*\.rs$")
            .expect("a valid pattern")
    });
    let is_fine = path.starts_with("~/.") || CODE.is_match(path) || path.chars().all(|c| !c.is_alphabetic());
    if is_fine { path.into() } else { A_PATH.into() }
}

/// What you're called on this computer.
fn you() -> Option<Regex> {
    let home = std::env::home_dir().and_then(|home| Some(home.file_name()?.to_string_lossy().into_owned()));
    let names = ["USERNAME", "USER", "LOGNAME"].map(|name| std::env::var(name).ok());
    let mut names: Vec<_> =
        names.into_iter().flatten().chain(home).filter(|n| n.chars().count() > 2).collect();
    names.dedup();
    let names: Vec<_> = names.iter().map(|name| regex::escape(name)).collect();
    if names.is_empty() { None } else { Regex::new(&format!(r"(?i)\b(?:{})\b", names.join("|"))).ok() }
}

/// Longer ones are cut. A crash has more to say.
const LONGEST: usize = 500;
const LONGEST_CRASH: usize = 8_000;

impl Line {
    /// As it's in the file, and safe to show to everybody.
    pub fn written(&self) -> String {
        self.with(&clean(&self.text))
    }

    fn with(&self, text: &str) -> String {
        let is_crash = self.part == "crash";
        let lines = text.lines().map(str::trim_end).filter(|line| !line.trim().is_empty());
        let text = lines.collect::<Vec<_>>().join(if is_crash { "\n    " } else { " | " });
        let most = if is_crash { LONGEST_CRASH } else { LONGEST };
        let end = text.char_indices().nth(most).map_or(text.len(), |(i, _)| i);
        format!("{}  {:5}  {:8}  {}", stamp(&self.at), self.level.name(), self.part, &text[..end])
    }
}

/// `2026-12-26 09:05:12.345`, where you are.
pub fn stamp(at: &Clock) -> String {
    let (year, month, day) = date(at.day - FROM_1601_TO_1970);
    let minute = (at.hour * 60.0 + 0.001) as u32;
    let ms = at.now % 60_000;
    format!(
        "{year}-{month:02}-{day:02} {:02}:{:02}:{:02}.{:03}",
        minute / 60,
        minute % 60,
        ms / 1000,
        ms % 1000
    )
}

/// The parts of a line from a file: when, and which part of the program. Nothing for a line that goes on.
pub fn read(line: &str) -> Option<(&str, &str)> {
    let (at, rest) = (line.get(..STAMP)?, line.get(STAMP..)?);
    let is_stamp = at.chars().zip("0000-00-00 00:00:00.000".chars());
    let is_stamp =
        is_stamp.into_iter().all(|(c, like)| if like == '0' { c.is_ascii_digit() } else { c == like });
    let part = rest.split_whitespace().nth(1)?;
    is_stamp.then_some((at, part))
}

/// How long a [`stamp`] is.
const STAMP: usize = 23;
/// Then a new file starts, and the one before is kept.
const MOST: u64 = 1_000_000;
/// This much is read from the end, to find the last lines.
const END: u64 = 64_000;

/// A log, and the one before. Both together never have more than about 2 MB.
#[derive(Clone, Debug)]
pub struct Files {
    folder: PathBuf,
    name: &'static str,
}

impl Files {
    /// `name` is without its ending, such as `log`.
    pub fn new(folder: PathBuf, name: &'static str) -> Self {
        Self { folder, name }
    }

    pub fn now(&self) -> PathBuf {
        self.folder.join(format!("{}.txt", self.name))
    }

    pub fn before(&self) -> PathBuf {
        self.folder.join(format!("{}-before.txt", self.name))
    }

    pub fn add(&self, line: &str) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        self.make_room()?;
        let mut file = fs::OpenOptions::new().create(true).append(true).open(self.now())?;
        // In one piece, so that nobody writes in the middle of it.
        file.write_all(format!("{line}\n").as_bytes())
    }

    fn make_room(&self) -> io::Result<()> {
        match fs::metadata(self.now()) {
            Ok(file) if file.len() > MOST => fs::rename(self.now(), self.before()),
            _ => Ok(()),
        }
    }

    /// For a program that only lives for a moment, and that runs many times at once. If the last line says the same
    /// and is from today, it's counted there. It never waits long: without its turn, the line is lost.
    pub fn add_or_count(&self, line: &Line) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        self.make_room()?;
        let mut file =
            fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(self.now())?;
        let mut tries = 0;
        while file.try_lock().is_err() {
            tries += 1;
            if tries > 25 {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        let length = file.metadata()?.len();
        let start = length.saturating_sub(4_000);
        file.seek(SeekFrom::Start(start))?;
        let mut end = Vec::new();
        file.read_to_end(&mut end)?;
        // Half a line, if a computer went off in the middle of it, isn't ours to count.
        let last = end.strip_suffix(b"\n").and_then(|end| {
            let from = end.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
            Some((from, str::from_utf8(&end[from..]).ok()?))
        });
        // What's in the file is clean. So if this is the same, it's clean too, and that saves some time.
        let again = |new: &str| last.and_then(|(from, last)| Some((from, again(last, new, &line.at)?)));
        let (at, new) = again(&line.with(&line.text))
            .or_else(|| again(&line.written()))
            .map_or_else(|| (length, line.written()), |(from, new)| (start + from as u64, new));
        file.seek(SeekFrom::Start(at))?;
        file.write_all(format!("{new}\n").as_bytes())
    }

    /// The last ones, the oldest first.
    pub fn last(&self, lines: usize) -> Vec<String> {
        let read = || {
            let mut file = fs::File::open(self.now())?;
            let start = file.metadata()?.len().saturating_sub(END);
            file.seek(SeekFrom::Start(start))?;
            let mut text = Vec::new();
            file.read_to_end(&mut text)?;
            io::Result::Ok((start > 0, String::from_utf8_lossy(&text).into_owned()))
        };
        let Ok((is_cut, text)) = read() else { return Vec::new() };
        let all: Vec<_> = text.lines().skip(usize::from(is_cut)).map(String::from).collect();
        all[all.len().saturating_sub(lines)..].to_vec()
    }
}

/// The last line with one more on its count, if the new one says the same on the same day.
fn again(last: &str, new: &str, at: &Clock) -> Option<String> {
    const TIMES: &str = " (×";
    let (first, count) = match last.rsplit_once(TIMES) {
        Some((first, rest)) => (first, rest.split(',').next()?.parse::<u64>().ok()?),
        None => (last, 1),
    };
    let is_same = first.get(..10)? == new.get(..10)? && first.get(STAMP..)? == new.get(STAMP..)?;
    is_same.then(|| format!("{first}{TIMES}{}, until {})", count + 1, &stamp(at)[11..19]))
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Context as _;

    use super::*;

    fn line(minute: u64, text: &str) -> Line {
        let at =
            Clock { now: minute * 60_000 + 7_045, day: 155_587, hour: 9.0 + minute as f64 / 60.0, month: 12 };
        Line { at, level: Level::Warn, part: "hook", text: text.into() }
    }

    /// A folder that's gone after the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("clankemon-log-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn nothing_of_yours_is_left() {
        for (text, clean_text) in [
            ("can't read /home/jo/code/acme pay/salaries.ts: NotFound", "can't read [path]: NotFound"),
            (r"can't read C:\Users\Jo Doe\Acme\plan.md: NotFound", "can't read [path]: NotFound"),
            (r"it's in \\wsl.localhost\Ubuntu\home\jo\acme", "it's in [path]"),
            ("it's in ~/acme", "it's in [path]"),
            ("can't change src/pay/salaries.ts now", "can't change [path] now"),
            (r"can't change src\pay\salaries.ts now", "can't change [path] now"),
            ("Failed to open https://jo:pw@acme.example/v1?key=abc: no", "Failed to open [address] no"),
            ("the service at http://10.0.0.7:8080/v1 is gone", "the service at [address] is gone"),
            (
                r#"invalid type: string "Fix the pay of Jo", expected u32"#,
                r#"invalid type: string "…", expected u32"#,
            ),
            (r#"it said "half of it"#, r#"it said "…""#),
            ("unknown field `acme`, expected `a`", "unknown field `…`, expected `a`"),
            ("mail jo@acme.example", "mail [email]"),
            ("the key sk-proj-abcdefghij1234567890", "the key [removed]"),
        ] {
            assert_eq!(clean(text), clean_text);
            assert_eq!(clean(clean_text), clean_text, "a report cleans it again");
        }
    }

    #[test]
    fn what_helps_us_stays() {
        for text in [
            "it crashed at crates/clankemon/src/game.rs:12 in the thread main: it's too late",
            "gpui-0.3.0/src/window.rs:81",
            "can't read ~/.clankemon/ai.toml: PermissionDenied, system error 5",
            "NVIDIA GeForce RTX 5080, driver 32.0.15.6614, scaling 150%",
            "TOML parse error at line 3, column 7",
            "1707×960 at -1920,0",
        ] {
            assert_eq!(clean(text), text);
        }
        for (text, clean_text) in [
            (r"can't change C:\Users\jo\.claude\settings.json: x", "can't change ~/.claude/settings.json: x"),
            (
                "can't change /home/jo/.config/opencode/plugins/clankemon.js",
                "can't change ~/.config/opencode/plugins/clankemon.js",
            ),
            (
                "~/.clankemon/ai.toml has a mistake, not /home/jo/x: no",
                "~/.clankemon/ai.toml has a mistake, not [path]: no",
            ),
            (r"can't read C:\Users\jo\.clankemon\keys.toml: x", "can't read ~/.clankemon/keys.toml: x"),
            ("can't read /home/jo/.claude/projects/-home-jo-acme/1.jsonl: x", "can't read [path]: x"),
        ] {
            assert_eq!(clean(text), clean_text);
        }
    }

    #[test]
    fn your_name_isnt_in_it() {
        let Some(home) = std::env::home_dir() else { return };
        let name = home.file_name().unwrap().to_string_lossy();
        assert!(!clean(&format!("can't ask {name} for it")).contains(&*name));
        assert!(!clean(&format!("can't open {}: x", home.join("x").display())).contains(&*name));
    }

    #[test]
    fn an_error_doesnt_quote_the_file() {
        let toml = toml::from_str::<toml::Table>("a = 1\nkey = my secret").unwrap_err();
        let toml = why(&anyhow::Error::new(toml).context("config.toml has a mistake"));
        assert!(toml.starts_with("config.toml has a mistake: TOML parse error at line 2"), "{toml}");
        let edit = "key = my secret".parse::<toml_edit::DocumentMut>().unwrap_err();
        let json = serde_json::from_str::<u32>(r#""my secret""#).unwrap_err();
        let own = toml::Value::String("secret".into()).try_into::<u32>().unwrap_err();
        let all = [toml, why(&edit.into()), why(&json.into()), why(&own.into())];
        assert!(all.iter().all(|text| !text.contains("secret")), "{all:?}");
        let io = Err::<(), _>(io::Error::other("secret")).context("can't save it").unwrap_err();
        assert_eq!(why(&io), "can't save it: Other");
    }

    #[test]
    fn a_crash_only_says_what_is_always_the_same() {
        assert_eq!(
            fixed_part("index out of bounds: the len is 3 but the index is 5"),
            "index out of bounds: the len is 3 but the index is 5"
        );
        assert!(
            fixed_part("range end index 9 out of range for slice of length 4")
                .starts_with("range end index 9")
        );
        for text in [
            "called `Result::unwrap()` on an `Err` value: \"secret\"",
            "byte index 1 is not a char boundary; it is inside 'ü' (bytes 0..2) of `secret`",
            "can't read secret",
        ] {
            assert!(!fixed_part(text).contains("secret"), "{text}");
        }
    }

    #[test]
    fn nobody_sees_where_it_was_built() {
        let from = r"C:\Users\me\.cargo\registry\src\index.crates.io-1949\gpui-0.3.0\src\window.rs";
        assert_eq!(short(from), "gpui-0.3.0/src/window.rs");
        assert_eq!(short(r"C:\Users\ada\wl\crates\clankemon\src\game.rs"), "crates/clankemon/src/game.rs");
        assert_eq!(
            short("/rustc/17067e9ac6d/library/core/src/panicking.rs"),
            "library/core/src/panicking.rs"
        );
        assert_eq!(short(r"C:\code\secret\main.rs"), "main.rs");
        assert_eq!(short(r"crates\clankemon\src\game.rs"), "crates/clankemon/src/game.rs");
    }

    #[test]
    fn a_line_has_its_time_level_and_part() {
        let text = line(5, "one\n\n  two").written();
        assert_eq!(text, "2026-12-26 09:05:07.045  WARN   hook      one |   two");
        assert_eq!(read(&text), Some(("2026-12-26 09:05:07.045", "hook")));
        assert_eq!(read("    12: gpui::app::App::run"), None);
        assert_eq!(read("December 26, 2026, 9:05  it crashed"), None, "from an older version");
        assert!(line(1, &"x".repeat(9000)).written().len() < 600);
    }

    #[test]
    fn the_same_again_is_only_counted() {
        let folder = Folder::new("again");
        let files = Files::new(folder.0.clone(), "hook");
        for (minute, text) in [
            (1, "it isn't there"),
            (2, "it isn't there"),
            (3, "it isn't there"),
            (4, "no"),
            (5, "it isn't there"),
        ] {
            files.add_or_count(&line(minute, text)).unwrap();
        }
        let mut tomorrow = line(5, "it isn't there");
        tomorrow.at.day += 1;
        files.add_or_count(&tomorrow).unwrap();
        // It isn't clean, so it's written differently, and still the same.
        files.add_or_count(&line(6, "in /home/jo")).unwrap();
        files.add_or_count(&line(7, "in /home/jo")).unwrap();
        let expected = [
            "2026-12-26 09:01:07.045  WARN   hook      it isn't there (×3, until 09:03:07)",
            "2026-12-26 09:04:07.045  WARN   hook      no",
            "2026-12-26 09:05:07.045  WARN   hook      it isn't there",
            "2026-12-27 09:05:07.045  WARN   hook      it isn't there",
            "2026-12-26 09:06:07.045  WARN   hook      in [path] (×2, until 09:07:07)",
        ];
        assert_eq!(files.last(10), expected);
        assert_eq!(files.last(1), expected[4..]);
    }

    #[test]
    fn it_never_fills_the_disk() {
        let folder = Folder::new("size");
        let files = Files::new(folder.0.clone(), "log");
        let long = "x".repeat(9_999);
        (0..350).for_each(|_| files.add(&long).unwrap());
        let size = |file: PathBuf| fs::metadata(file).unwrap().len();
        assert!(size(files.now()) <= MOST + 10_000 && size(files.before()) <= MOST + 10_000);
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 2);
    }
}
