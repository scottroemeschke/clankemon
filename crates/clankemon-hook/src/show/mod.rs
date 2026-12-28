//! `clankemon-hook show`: plays what `clankemon` writes into its file for terminals, until you press `q` or Ctrl+C.

mod pane;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "unix.rs")]
mod system;

use std::{
    io::{IsTerminal as _, Write as _},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use clankemon_events::terminal::{self, Now, Picture, Run, VERSION, is_fresh};
use system::Terminal;

/// How often it looks for a new file, and for the size of the terminal.
const LOOKS: Duration = Duration::from_millis(250);
/// After the computer slept, the file is too old for a moment, and that's no crash.
const DOUBTS: Duration = Duration::from_secs(5);
/// It never needs more columns.
const WIDEST: usize = 30;

const ISNT_RUNNING: &str = "Clankemon isn\u{2019}t running. Start it, and it shows up here.";
const WAS_UPDATED: &str = "Clankemon was updated. Quit this with q, and start it again.";
const NOBODY: &str = "Nobody is here yet. Choose your first one in Clankemon.";
const EGG: &str = "An egg";
const HATCHES: &str = "It\u{2019}s hatching!";
const HELP: &str = "clankemon-hook show          shows your clankemon in this terminal. q closes it
clankemon-hook show --pane   the same, in a small pane beside you
clankemon-hook show --file   where the file is that it shows, for your own script";

/// Gives the number that the program ends with.
pub fn run(options: &[String]) -> i32 {
    let options: Vec<_> = options.iter().map(String::as_str).collect();
    match options[..] {
        [] => show(),
        ["--pane"] => return pane::open(),
        ["--file"] => match terminal::file() {
            Some(file) => println!("{}", seen_from_here(&file)),
            None => return 1,
        },
        ["--help" | "-h"] => println!("{HELP}"),
        _ => {
            eprintln!("{HELP}");
            return 2;
        }
    }
    0
}

/// Which colors the terminal has.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Paint {
    All,
    Some256,
    None,
}

impl Paint {
    fn here() -> Self {
        let is = |name: &str| std::env::var(name).unwrap_or_default();
        match () {
            () if !is("NO_COLOR").is_empty() => Self::None,
            () if cfg!(windows) || matches!(&*is("COLORTERM"), "truecolor" | "24bit") => Self::All,
            () => Self::Some256,
        }
    }
}

fn show() {
    let mut watched = Watched::new();
    let is_terminal = std::io::stdout().is_terminal() && std::env::var("TERM").as_deref() != Ok("dumb");
    // It puts the terminal back when it's dropped, so also if something here breaks.
    let Some(mut terminal) = is_terminal.then(Terminal::open).flatten() else {
        // Somebody else reads this, so one picture is enough.
        watched.look();
        for line in watched.lines(WIDEST, Paint::None) {
            println!("{}", line.trim_end());
        }
        return;
    };
    let paint = Paint::here();
    let (mut before, mut size) = (Vec::new(), (0, 0));
    while !terminal.is_over() {
        watched.look();
        let mut out = String::new();
        let new_size = system::size();
        if new_size != size {
            (size, before) = (new_size, Vec::new());
            out += "\x1b[0m\x1b[2J";
        }
        let lines = watched.screen(size, paint);
        out += &changes(&before, &lines);
        before = lines;
        if !out.is_empty() {
            // The console that WSL gets from Windows can't hide the cursor, so it waits in the corner.
            out += &format!("\x1b[{};{}H", size.1, size.0);
            let mut to = std::io::stdout().lock();
            if to.write_all(out.as_bytes()).and_then(|()| to.flush()).is_err() {
                // The terminal is gone.
                break;
            }
        }
        terminal.wait(watched.until_next().min(LOOKS));
    }
}

/// Only the lines that are different.
fn changes(before: &[String], now: &[String]) -> String {
    let lines = now.iter().enumerate().filter(|(y, line)| before.get(*y) != Some(line));
    lines.map(|(y, line)| format!("\x1b[{};1H\x1b[0m\x1b[K{line}", y + 1)).collect()
}

/// The file, and which of its pictures is there now.
struct Watched {
    file: PathBuf,
    changed: Option<SystemTime>,
    now: Now,
    /// Which picture, and since when.
    at: usize,
    since: Instant,
    /// Since when nobody has touched the file for too long.
    is_old: Option<Instant>,
}

impl Watched {
    fn new() -> Self {
        let mut it = Self {
            file: terminal::file().unwrap_or_default(),
            changed: None,
            now: Now::default(),
            at: 0,
            since: Instant::now(),
            is_old: None,
        };
        // An old one from yesterday needs no doubts.
        it.look();
        if it.is_old.is_some() {
            it.now.is_running = false;
        }
        it
    }

    /// Reads the file if it's a new one, and goes on to the next picture if it's time.
    fn look(&mut self) {
        let changed = std::fs::metadata(&self.file).and_then(|about| about.modified()).ok();
        if changed != self.changed {
            let text = std::fs::read(&self.file).ok();
            let new: Option<Now> = text.and_then(|text| serde_json::from_slice(&text).ok());
            // One that can't be read right now is tried again.
            if new.is_some() || changed.is_none() {
                let new = new.unwrap_or_default();
                if new.pictures() != self.now.pictures() {
                    (self.at, self.since) = (0, Instant::now());
                }
                (self.now, self.changed) = (new, changed);
            }
        }
        match changed.is_some_and(is_fresh) {
            true => self.is_old = None,
            false => _ = self.is_old.get_or_insert_with(Instant::now),
        }
        if let Some(ms) = self.picture().map(|p| p.ms)
            && self.since.elapsed() >= Duration::from_millis(ms)
        {
            (self.at, self.since) = ((self.at + 1) % self.now.pictures().len(), Instant::now());
        }
    }

    fn is_running(&self) -> bool {
        self.now.is_running && self.is_old.is_none_or(|since| since.elapsed() < DOUBTS)
    }

    fn picture(&self) -> Option<&Picture> {
        let is_shown = self.is_running() && self.now.version <= VERSION;
        self.now.pictures().get(self.at).filter(|_| is_shown)
    }

    fn until_next(&self) -> Duration {
        let stays = self.picture().map_or(LOOKS, |p| Duration::from_millis(p.ms));
        // Never zero, or a broken file would keep the computer busy.
        stays.saturating_sub(self.since.elapsed()).max(Duration::from_millis(20))
    }

    /// What it says below the picture.
    fn words(&self) -> String {
        match (&*self.now.who, &self.now.name, self.now.level) {
            _ if !self.is_running() => ISNT_RUNNING.into(),
            _ if self.now.version > VERSION => WAS_UPDATED.into(),
            ("egg", ..) if self.now.does == "hatching" => HATCHES.into(),
            ("egg", ..) => EGG.into(),
            ("nobody", ..) => NOBODY.into(),
            _ if self.now.says.is_some() => cut(self.now.says.as_deref().unwrap_or_default(), WIDEST),
            (_, Some(name), Some(level)) => {
                let level = format!(", level {level}");
                cut(name, WIDEST - level.len()) + &level
            }
            (_, name, _) => cut(name.as_deref().unwrap_or_default(), WIDEST),
        }
    }

    fn lines(&self, columns: usize, paint: Paint) -> Vec<String> {
        let columns = columns.min(WIDEST);
        let mut lines = Vec::new();
        if let Some(picture) = self.picture() {
            let left = columns.saturating_sub(self.now.wide) / 2;
            let one = |(y, line): (usize, &String)| {
                let colors: Vec<_> = picture.colors.iter().filter(|run| run.0 == y).collect();
                " ".repeat(left) + &painted(line, &colors, columns - left, paint)
            };
            lines.extend(picture.lines.iter().enumerate().map(one));
        }
        lines.extend(wrapped(&self.words(), columns).into_iter().map(|words| {
            let left = columns.saturating_sub(width(&words)) / 2;
            " ".repeat(left) + &words
        }));
        lines
    }

    /// Every line of the terminal. It stands at the bottom, where your prompt is too.
    fn screen(&self, (columns, rows): (usize, usize), paint: Paint) -> Vec<String> {
        let mut lines = self.lines(columns, paint);
        // Its name goes first when there's no room, and then what's above its head.
        let high = self.picture().map_or(usize::MAX, |p| p.lines.len());
        while lines.len() > rows && lines.len() > high {
            lines.pop();
        }
        let hidden = lines.len().saturating_sub(rows);
        let above = rows.saturating_sub(lines.len());
        [vec![String::new(); above], lines.split_off(hidden)].concat()
    }
}

/// One line with its colors.
fn painted(line: &str, colors: &[&Run], columns: usize, paint: Paint) -> String {
    let (mut out, mut last) = (String::new(), None);
    for (x, c) in line.trim_end().chars().take(columns).enumerate() {
        let run = colors.iter().find(|run| x >= run.1 && x - run.1 < run.2);
        let color = run.and_then(|run| rgb(&run.3)).filter(|_| paint != Paint::None);
        if color != last {
            out += &match (color, paint) {
                (Some([r, g, b]), Paint::All) => format!("\x1b[38;2;{r};{g};{b}m"),
                (Some(color), _) => format!("\x1b[38;5;{}m", of_256(color)),
                (None, _) => "\x1b[39m".into(),
            };
            last = color;
        }
        out.push(if c.is_control() { ' ' } else { c });
    }
    if last.is_some() {
        out += "\x1b[39m";
    }
    out
}

fn rgb(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

/// The closest of the 240 colors that every terminal with 256 has the same. The first 16 differ from one to the next.
fn of_256(color: [u8; 3]) -> u8 {
    let steps = [0u8, 95, 135, 175, 215, 255];
    let all = (16..=255u8).map(|n| match n {
        16..=231 => (n, [(n - 16) / 36, (n - 16) / 6 % 6, (n - 16) % 6].map(|i| steps[usize::from(i)])),
        _ => (n, [8 + 10 * (n - 232); 3]),
    });
    let far = |c: [u8; 3]| (0..3).map(|i| (i32::from(c[i]) - i32::from(color[i])).pow(2)).sum::<i32>();
    all.min_by_key(|(_, c)| far(*c)).map_or(0, |(n, _)| n)
}

/// How many columns it needs. Letters from Asia and emojis need two, and you can call yours anything.
fn width(text: &str) -> usize {
    text.chars().map(|c| if c < '\u{1100}' || ('\u{2000}'..'\u{2070}').contains(&c) { 1 } else { 2 }).sum()
}

fn cut(text: &str, columns: usize) -> String {
    let mut text: String = text.chars().filter(|c| !c.is_control()).collect();
    if width(&text) <= columns {
        return text;
    }
    while width(&text) >= columns.max(1) {
        text.pop();
    }
    text + "\u{2026}"
}

/// In lines, between the words.
fn wrapped(text: &str, columns: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if width(line) + 1 + width(word) <= columns => *line += &format!(" {word}"),
            _ => lines.push(cut(word, columns)),
        }
    }
    lines
}

/// If a shell or an agent in WSL started us, Windows says so in the name of our folder. Then it's the path that Linux
/// has for it.
fn seen_from_here(path: &Path) -> String {
    let folder = std::env::current_dir().unwrap_or_default();
    seen_from(&folder.to_string_lossy(), &path.to_string_lossy())
}

fn seen_from(folder: &str, path: &str) -> String {
    let folder = folder.to_lowercase();
    let is_linux = [r"\\wsl.localhost\", r"\\wsl$\", r"\\?\unc\wsl"].iter().any(|s| folder.starts_with(s));
    if is_linux { in_linux(path) } else { path.into() }
}

fn in_linux(path: &str) -> String {
    match path.split_once(r":\").filter(|(drive, _)| drive.len() == 1) {
        Some((drive, rest)) => format!("/mnt/{}/{}", drive.to_lowercase(), rest.replace('\\', "/")),
        None => path.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watched(who: &str) -> Watched {
        let picture = Picture {
            ms: 500,
            lines: vec!["   !".into(), "(o o".into(), " UU ".into()],
            colors: vec![Run(1, 0, 4, "#112233".into()), Run(2, 1, 2, "#ff8800".into())],
        };
        let now = Now {
            version: 1,
            is_running: true,
            who: who.into(),
            name: Some("Bo".into()),
            level: Some(7),
            does: "idle".into(),
            wide: 4,
            high: 3,
            moves: [("idle".to_string(), vec![picture.clone(), picture])].into(),
            ..Now::default()
        };
        let (file, changed, at, since) = (PathBuf::new(), None, 0, Instant::now());
        Watched { file, changed, now, at, since, is_old: None }
    }

    #[test]
    fn it_stands_at_the_bottom_with_its_name() {
        let screen = |size| watched("clankemon").screen(size, Paint::None);
        assert_eq!(screen((12, 6)), ["", "", "       !", "    (o o", "     UU", "Bo, level 7"]);
        assert_eq!(screen((12, 3)), ["       !", "    (o o", "     UU"]);
        assert_eq!(screen((3, 2)), ["(o ", " UU"]);
        assert!(screen((0, 0)).is_empty());
    }

    #[test]
    fn a_new_level_takes_the_place_of_its_name() {
        let mut it = watched("clankemon");
        it.now.says = Some("Level 7!".into());
        assert_eq!(it.screen((12, 4), Paint::None)[3], "  Level 7!");
        it.now.is_running = false;
        assert_eq!(it.words(), ISNT_RUNNING);
    }

    #[test]
    fn it_says_in_words_what_to_do() {
        let mut it = watched("nobody");
        let text = |it: &Watched| it.lines(80, Paint::None).join(" ");
        let words = |it: &Watched| text(it).split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(words(&it).ends_with(NOBODY));
        it.now.version = VERSION + 1;
        assert_eq!(words(&it), WAS_UPDATED);
        it.now.is_running = false;
        assert_eq!(words(&it), ISNT_RUNNING);
        assert!(it.lines(80, Paint::None).iter().all(|line| width(line) <= WIDEST));
    }

    #[test]
    fn an_old_file_is_only_a_crash_after_a_moment() {
        let mut it = watched("clankemon");
        it.is_old = Some(Instant::now());
        assert!(it.is_running(), "the computer may have slept");
        it.is_old = Instant::now().checked_sub(DOUBTS);
        assert!(!it.is_running() && it.picture().is_none());
    }

    #[test]
    fn a_color_is_only_written_when_it_changes() {
        let it = watched("clankemon");
        let all = it.lines(4, Paint::All);
        assert_eq!(all[0], "   !");
        assert_eq!(all[1], "\x1b[38;2;17;34;51m(o o\x1b[39m");
        assert_eq!(it.lines(4, Paint::Some256)[2], " \x1b[38;5;208mUU\x1b[39m");
        assert!(!it.lines(4, Paint::None).concat().contains('\x1b'));
    }

    #[test]
    fn only_what_changed_is_drawn() {
        let [a, b, c] = ["a", "b", "c"].map(String::from);
        assert_eq!(changes(&[a.clone(), b.clone()], &[a.clone(), b.clone()]), "");
        assert_eq!(changes(&[a.clone(), b], &[a, c]), "\x1b[2;1H\x1b[0m\x1b[Kc");
    }

    #[test]
    fn a_long_name_and_one_from_far_away_fit() {
        assert_eq!(cut("Bartholomew", 6), "Barth\u{2026}");
        assert_eq!((cut("Bo", 6), cut("Bo\x1b[2J", 9)), ("Bo".into(), "Bo[2J".into()));
        assert!(width(&cut("\u{30d4}\u{30ab}\u{30c1}\u{30e5}\u{30a6}", 6)) <= 6);
        assert_eq!(wrapped("one two three", 7), ["one two", "three"]);
        assert_eq!(wrapped("one", 0).len(), 1);
    }

    #[test]
    fn a_path_is_the_one_of_where_you_are() {
        let file = r"C:\Users\you\.clankemon\terminal\now.json";
        let in_linux = "/mnt/c/Users/you/.clankemon/terminal/now.json";
        assert_eq!(seen_from(r"\\wsl.localhost\Ubuntu\home\you", file), in_linux);
        assert_eq!(seen_from(r"C:\code", file), file);
        assert_eq!(seen_from("/home/you", "/home/you/.clankemon/x"), "/home/you/.clankemon/x");
    }
}
