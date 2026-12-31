//! What may be read, and what a log says, in `~/.clankemon/config.toml`. What each line does: `docs/program/setup.md`.

use anyhow::{Context as _, Result};
use serde::Deserialize;
use toml_edit::{Array, DocumentMut, Value};

use crate::event::{Event, Kind};

const FILE: &str = "config.toml";
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub read: Read,
    pub log: Log,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Log {
    /// Whether [`crate::log`] also writes what's only for a closer look.
    pub more: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Read {
    pub projects: Vec<String>,
    pub block_projects: Vec<String>,
    pub block_tools: Vec<String>,
    pub block_commands: Vec<String>,
    /// On top of `KEY_FILES`.
    pub block_files: Vec<String>,
    /// When the settings can't be read, we don't know what's blocked. So everything is.
    #[serde(skip)]
    hide_all: bool,
}

/// Files that usually hold keys. They're always blocked.
const KEY_FILES: [&str; 12] = [
    ".env*",
    "*.pem",
    "*.key",
    "*.pfx",
    "*.p12",
    "*.keystore",
    "id_rsa*",
    "id_ed25519*",
    "credentials*",
    ".npmrc",
    ".netrc",
    ".pgpass",
];

/// What's shown and sent instead of something blocked.
pub const PRIVATE: &str = "something private";

impl Default for Read {
    fn default() -> Self {
        Self {
            projects: vec!["*".into()],
            block_projects: Vec::new(),
            block_tools: Vec::new(),
            block_commands: Vec::new(),
            block_files: Vec::new(),
            hide_all: false,
        }
    }
}

impl Settings {
    pub fn load() -> Result<Self> {
        let file = crate::home().context("this user has no home folder")?.join(FILE);
        match std::fs::read_to_string(&file) {
            Ok(text) => toml::from_str(&text).with_context(|| format!("{} has a mistake", file.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).with_context(|| format!("can't read {}", file.display())),
        }
    }
}

/// Changes one setting in `config.toml`, such as `more` in `[log]`. Comments and everything else stay.
pub fn change(table: &str, name: &str, value: impl Into<Value>) -> Result<()> {
    let value = value.into();
    rewrite(FILE, |text| with(text, table, name, value))
}

/// The same for a list, such as `block_files` in `[read]`.
pub fn change_list(table: &str, name: &str, list: &[String]) -> Result<()> {
    rewrite(FILE, |text| with_list(text, table, name, list))
}

fn with(text: &str, table: &str, name: &str, mut value: Value) -> Result<String> {
    let mut all: DocumentMut = text.parse().context("config.toml has a mistake")?;
    let table = table_in(&mut all, table)?;
    if let Some(old) = table.get(name).and_then(|old| old.as_value()) {
        // A comment behind the value belongs to it.
        *value.decor_mut() = old.decor().clone();
    }
    table.insert(name, value.into());
    Ok(all.to_string())
}

fn with_list(text: &str, table: &str, name: &str, list: &[String]) -> Result<String> {
    let mut all: DocumentMut = text.parse().context("config.toml has a mistake")?;
    let table = table_in(&mut all, table)?;
    if table.get(name).is_none_or(|old| !old.is_array()) {
        table.insert(name, toml_edit::value(Array::new()));
    }
    let array = table.get_mut(name).and_then(|a| a.as_array_mut()).context("it isn't a list")?;
    set_entries(array, list);
    Ok(all.to_string())
}

/// Entries that stay keep their comments. TOML counts a comment behind an entry as a part of the next
/// one, so we first have to find out whose it is.
fn set_entries(array: &mut Array, list: &[String]) {
    struct Entry {
        text: String,
        /// The line break, and comments above it.
        before: String,
        /// A comment behind it, on the same line.
        behind: String,
    }
    let text = |raw: Option<&toml_edit::RawString>| raw.and_then(|r| r.as_str()).unwrap_or("").to_string();
    let (mut entries, mut gap, mut start) = (Vec::<Entry>::new(), String::new(), String::new());
    let mut split = |gap: &str, entries: &mut Vec<Entry>| {
        let (behind, before) = gap.split_at(gap.find('\n').unwrap_or(0));
        *entries.last_mut().map_or(&mut start, |e| &mut e.behind) = behind.into();
        before.to_string()
    };
    for value in array.iter() {
        gap += &text(value.decor().prefix());
        let before = split(&gap, &mut entries);
        entries.push(Entry {
            text: value.as_str().unwrap_or_default().into(),
            before,
            behind: String::new(),
        });
        gap = text(value.decor().suffix());
    }
    gap += &text(Some(array.trailing()));
    let end = split(&gap, &mut entries);

    let indent =
        entries.last().and_then(|e| e.before.rsplit_once('\n')).map(|(_, spaces)| format!("\n{spaces}"));
    entries.retain(|e| list.contains(&e.text));
    for entry in list {
        if !entries.iter().any(|e| e.text == *entry) {
            let before = indent.clone().unwrap_or(" ".into());
            entries.push(Entry { text: entry.clone(), before, behind: String::new() });
        }
    }

    array.clear();
    let mut behind = start;
    // Whatever follows a comment has to be on a new line.
    let join = |behind: &str, next: &str| match behind.contains('#') && !next.starts_with('\n') {
        true => format!("{behind}\n{next}"),
        false => format!("{behind}{next}"),
    };
    for entry in entries {
        let before = if array.is_empty() && !entry.before.contains('\n') { "" } else { &entry.before };
        array.push_formatted(Value::from(entry.text).decorated(join(&behind, before), ""));
        behind = entry.behind;
    }
    let end = join(&behind, &end);
    array.set_trailing_comma(end.contains('\n') && !array.is_empty());
    array.set_trailing(end);
}

fn table_in<'a>(all: &'a mut DocumentMut, name: &str) -> Result<&'a mut dyn toml_edit::TableLike> {
    let table = all.entry(name).or_insert_with(toml_edit::table);
    table.as_table_like_mut().with_context(|| format!("`{name}` in config.toml isn't a table"))
}

/// Changes one of our files. `clankemon-hook hook` can read it at any moment, and half a file would say that
/// nothing is blocked. So the new one replaces the old one in one step.
fn rewrite(name: &str, edit: impl FnOnce(&str) -> Result<String>) -> Result<()> {
    let folder = crate::home().context("this user has no home folder")?;
    std::fs::create_dir_all(&folder)?;
    let file = folder.join(name);
    let old = match std::fs::read_to_string(&file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        text => text.with_context(|| format!("can't read {}", file.display()))?,
    };
    let new = folder.join(format!("{name}.new"));
    std::fs::write(&new, edit(&old)?)?;
    // It can be a link to another place. Then we replace what it points to.
    let to = std::fs::canonicalize(&file).unwrap_or(file);
    if let Err(error) = std::fs::rename(&new, &to) {
        _ = std::fs::remove_file(&new);
        return Err(error).with_context(|| format!("can't change {}", to.display()));
    }
    Ok(())
}

impl Read {
    /// When your settings have a mistake, we hide everything.
    pub fn nothing() -> Self {
        Self { hide_all: true, ..Default::default() }
    }

    /// Checks an event before anything else sees it. Events of a blocked project are gone. For a blocked
    /// tool, command or file, we only keep that something happened, so you still see who needs you.
    pub fn check(&self, mut event: Event) -> Option<Event> {
        let is_in = |list: &[String]| list.iter().any(|p| in_folder(p, &event.project));
        if !is_in(&self.projects) || is_in(&self.block_projects) {
            return None;
        }
        match &mut event.kind {
            Kind::ToolStarted { tool, summary, .. } => {
                if self.blocks(tool, summary) {
                    (*tool, *summary) = (PRIVATE.into(), PRIVATE.into());
                }
            }
            Kind::ToolCompleted { tool, summary, output, failure, .. } => {
                if self.blocks(tool, summary) {
                    (*tool, *summary) = (PRIVATE.into(), PRIVATE.into());
                    output.clear();
                    if let Some(failure) = failure {
                        failure.message.clear();
                    }
                }
            }
            Kind::InputRequired { about, .. } if self.blocks("", about) => *about = PRIVATE.into(),
            Kind::UserInput { text } if self.hide_all => *text = PRIVATE.into(),
            Kind::TaskComplete { answer, .. } if self.hide_all => *answer = PRIVATE.into(),
            Kind::SessionNamed { .. } if self.hide_all => return None,
            Kind::ErrorOccurred { message, .. } if self.hide_all => message.clear(),
            _ => {}
        }
        Some(event)
    }

    fn blocks(&self, tool: &str, summary: &str) -> bool {
        let names_a_blocked_file = || {
            // A command can name files too, such as `cat .env`.
            let words = summary.split(|c: char| c.is_whitespace() || "\"'`=;|&<>(){},:@".contains(c));
            let whole = std::iter::once(summary);
            let mut files = whole.chain(words).filter(|w| !w.is_empty());
            let own = self.block_files.iter().map(String::as_str);
            let patterns: Vec<_> = KEY_FILES.into_iter().chain(own).collect();
            files.any(|file| patterns.iter().any(|p| is_file(p, file)))
        };
        self.hide_all
            || self.block_tools.iter().any(|p| fits(p, tool))
            || self.block_commands.iter().any(|p| fits(p, summary))
            || names_a_blocked_file()
    }
}

/// A pattern without a folder is about the file's name. With one, it's about the whole path.
fn is_file(pattern: &str, path: &str) -> bool {
    let path = path.replace('\\', "/");
    match pattern.contains(['/', '\\']) {
        true => fits(&whole(pattern), &path) || fits(&format!("*/{}", whole(pattern)), &path),
        false => fits(pattern, path.rsplit('/').next().unwrap_or_default()),
    }
}

/// `~/work` also means everything inside of it.
fn in_folder(pattern: &str, path: &str) -> bool {
    let (pattern, path) = (whole(pattern), path.replace('\\', "/"));
    fits(&pattern, &path) || fits(&format!("{}/*", pattern.trim_end_matches('/')), &path)
}

fn whole(pattern: &str) -> String {
    let pattern = pattern.replace('\\', "/");
    match (pattern.strip_prefix('~'), std::env::home_dir()) {
        (Some(rest), Some(home)) => home.to_string_lossy().replace('\\', "/") + rest,
        _ => pattern,
    }
}

/// `*` stands for anything. Upper and lower case are the same, as in Windows.
fn fits(pattern: &str, text: &str) -> bool {
    let (pattern, text) = (pattern.to_lowercase(), text.to_lowercase());
    let parts: Vec<_> = pattern.split('*').collect();
    let [first, middle @ .., last] = parts.as_slice() else { return pattern == text };
    let Some(mut rest) = text.strip_prefix(first).and_then(|t| t.strip_suffix(last)) else { return false };
    for part in middle {
        let Some(at) = rest.find(part) else { return false };
        rest = &rest[at + part.len()..];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Activity, NeedReason};

    fn read(text: &str) -> Read {
        toml::from_str(text).unwrap()
    }
    fn event(project: &str, kind: Kind) -> Event {
        Event {
            at: 0,
            harness: "t".into(),
            session: "a".into(),
            project: project.into(),
            helper: None,
            processes: vec![],
            kind,
        }
    }
    fn seen(read: &Read, tool: &str, summary: &str) -> String {
        let kind =
            Kind::ToolStarted { tool: tool.into(), activity: Activity::Thinking, summary: summary.into() };
        match read.check(event("/p", kind)).unwrap().kind {
            Kind::ToolStarted { summary, .. } => summary,
            _ => unreachable!(),
        }
    }

    #[test]
    fn key_files_are_always_hidden() {
        for read in [Read::default(), read(r#"block_files = ["notes/*"]"#)] {
            for private in [
                "/p/.env",
                r"C:\p\.env.local",
                "cat .env",
                "grep KEY ./app/.ENV | head",
                "cp ~/.ssh/id_rsa x",
                "FILE=server.pem run",
                "curl -d @credentials.json http://x",
            ] {
                assert_eq!(seen(&read, "Bash", private), PRIVATE, "{private}");
            }
            for fine in ["/p/environment.ts", "npm run env", "ls src", "keyboard.ts", "cat keys.ts"] {
                assert_eq!(seen(&read, "Bash", fine), fine);
            }
        }
    }

    #[test]
    fn your_own_list_works_for_tools_commands_and_files() {
        let read = read(
            r#"
            block_tools = ["mcp__slack__*"]
            block_commands = ["*production*"]
            block_files = ["salaries.csv", "legal/*"]
        "#,
        );
        assert_eq!(seen(&read, "mcp__slack__post", "hello"), PRIVATE);
        assert_eq!(seen(&read, "Bash", "deploy --to Production now"), PRIVATE);
        assert_eq!(seen(&read, "Read", "/p/salaries.csv"), PRIVATE);
        assert_eq!(seen(&read, "Read", r"C:\p\legal\a.txt"), PRIVATE);
        assert_eq!(seen(&read, "Bash", "deploy --to staging"), "deploy --to staging");
    }

    #[test]
    fn a_blocked_project_is_gone_and_the_rest_isnt() {
        let start = |p: &str| event(p, Kind::SessionStart { resumed: false });
        let read1 = read(r#"block_projects = ["/work/secret-*"]"#);
        assert!(read1.check(start("/work/secret-plan")).is_none());
        assert!(read1.check(start("/work/blog")).is_some());
        let read2 = read(r#"projects = ["/work/blog"]"#);
        assert!(read2.check(start("/work/blog")).is_some());
        assert!(read2.check(start("/work/blog-two")).is_none());
    }

    #[test]
    fn you_still_see_that_you_are_needed_but_not_for_what() {
        let kind = Kind::InputRequired { reason: NeedReason::Permission, about: "cat .env".into() };
        let Kind::InputRequired { about, .. } = Read::default().check(event("/p", kind)).unwrap().kind else {
            panic!()
        };
        assert_eq!(about, PRIVATE);
    }

    #[test]
    fn a_change_keeps_the_rest_of_the_file() {
        let before =
            "# mine\n[read]\nblock_files = [\"a\"] # why\n\n[log]\nnew = 1\nmore = false # not yet\n";
        let after = with(before, "log", "more", true.into()).unwrap();
        assert_eq!(after, before.replace("false", "true"));
        let settings: Settings = toml::from_str(&after).unwrap();
        assert!(settings.log.more && settings.read.block_files == ["a"]);

        let settings: Settings = toml::from_str(&with("", "log", "more", true.into()).unwrap()).unwrap();
        assert!(settings.log.more, "also without a file");
        assert!(!Settings::default().log.more, "off, until you turn it on");
        assert!(with("[log", "log", "more", true.into()).is_err(), "a mistake is yours to fix");
        assert!(with("log = 1", "log", "more", true.into()).is_err());
    }

    #[test]
    fn a_list_keeps_its_comments() {
        let change = |before: &str, list: &[&str]| {
            let list: Vec<_> = list.iter().map(|e| e.to_string()).collect();
            let after = with_list(before, "read", "block_files", &list).unwrap();
            assert_eq!(toml::from_str::<Settings>(&after).unwrap().read.block_files, list, "{after}");
            after
        };
        let lines = "[read]\nblock_files = [\n  \"a\", # for a\n  # above b\n  \"b\", # for b\n  \"c\" # for c\n]\nnew = 1\n";
        assert_eq!(
            change(lines, &["a", "c", "d"]),
            "[read]\nblock_files = [\n  \"a\", # for a\n  \"c\", # for c\n  \"d\",\n]\nnew = 1\n"
        );
        assert_eq!(
            change(lines, &["b"]),
            "[read]\nblock_files = [\n  # above b\n  \"b\", # for b\n]\nnew = 1\n"
        );
        let line = "[read]\nblock_files = [\"a\", \"b\"] # why\n";
        assert_eq!(change(line, &["b", "c"]), "[read]\nblock_files = [\"b\", \"c\"] # why\n");
        assert_eq!(change(line, &[]), "[read]\nblock_files = [] # why\n");
        assert_eq!(change("", &["x\"y"]), "[read]\nblock_files = ['x\"y']\n");
        // Every mix has to stay readable.
        for before in ["[ # start\n]", "[ # start\n\"a\"]", "[\"a\", # a\n \"b\" ]", "[\"a\" # a\n, \"b\", ]"]
        {
            for list in [&[][..], &["a"], &["b"], &["c"], &["a", "b", "c"]] {
                change(&format!("[read]\nblock_files = {before}\n"), list);
            }
        }
    }
}
