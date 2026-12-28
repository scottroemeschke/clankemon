//! `clankemon-hook show --pane`: asks the terminal that you're in for a small pane, and shows it there.

use std::process::{Command, Stdio};

use super::{WIDEST, in_linux, seen_from, seen_from_here, system};

/// With fewer columns, a pane beside you would leave too little for your work, so it comes below.
const WIDE_ENOUGH: usize = 90;
/// Its picture, its name, and a line of room.
const HIGH: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Host {
    Tmux,
    Zellij,
    WezTerm,
    Kitty,
    WindowsTerminal,
}

/// The first two run inside of the others, so they come first.
const HOSTS: [(&str, Host); 5] = [
    ("TMUX", Host::Tmux),
    ("ZELLIJ", Host::Zellij),
    ("WEZTERM_PANE", Host::WezTerm),
    ("KITTY_WINDOW_ID", Host::Kitty),
    ("WT_SESSION", Host::WindowsTerminal),
];

impl Host {
    fn find(has: impl Fn(&str) -> bool) -> Option<Self> {
        HOSTS.into_iter().find(|(name, _)| has(name)).map(|(_, host)| host)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Tmux => "tmux",
            Self::Zellij => "Zellij",
            Self::WezTerm => "WezTerm",
            Self::Kitty => "kitty",
            Self::WindowsTerminal => "Windows Terminal",
        }
    }

    /// What to run, one after the other. The first one opens the pane, and the others give the focus back to you.
    fn commands(self, program: &str, (columns, rows): (usize, usize), here: &str) -> Vec<Vec<String>> {
        let is_beside = columns >= WIDE_ENOUGH;
        let pick = |beside: &'static str, below: &'static str| if is_beside { beside } else { below };
        let (long, room) = if is_beside { (WIDEST, columns) } else { (HIGH, rows) };
        let part = (long as f32 / room.max(1) as f32).clamp(0.1, 0.5);
        let (long, percent) = (long.to_string(), format!("{part:.2}"));
        let shows = [program, "show"];
        match self {
            Self::Tmux => {
                let split = ["tmux", "split-window", "-d", pick("-h", "-v"), "-l", &long, "-t", here];
                vec![words(&[&split, &shows])]
            }
            // It halves the room, and then we take some of it back, in its steps of 5%.
            Self::Zellij => {
                let to = pick("right", "down");
                let open = ["zellij", "action", "new-pane", "--close-on-exit", "--name", "Clankemon"];
                let mut all = vec![
                    words(&[&open, &["--direction", to, "--"], &shows]),
                    words(&[&["zellij", "action", "move-focus", pick("left", "up")]]),
                ];
                let steps = ((0.5 - part) / 0.05).round() as usize;
                let wider = words(&[&["zellij", "action", "resize", "increase", to]]);
                all.extend(std::iter::repeat_n(wider, steps));
                all
            }
            Self::WezTerm => {
                let split =
                    ["wezterm", "cli", "split-pane", pick("--right", "--bottom"), "--cells", &long, "--"];
                vec![
                    words(&[&split, &shows]),
                    words(&[&["wezterm", "cli", "activate-pane", "--pane-id", here]]),
                ]
            }
            Self::Kitty => {
                let place = pick("--location=vsplit", "--location=hsplit");
                let launch = ["kitty", "@", "launch", "--type=window", "--keep-focus", place];
                vec![words(&[&launch, &["--title=Clankemon"], &shows])]
            }
            Self::WindowsTerminal => {
                let split = ["wt.exe", "--window", "0", "split-pane", pick("--vertical", "--horizontal")];
                let size = ["--size", &percent, "--title", "Clankemon"];
                vec![words(&[&split, &size, &shows, &[";", "move-focus", pick("left", "up")]])]
            }
        }
    }
}

/// A tmux in WSL, for us on Windows. The command that you copy in the settings tells us about it.
struct LinuxTmux {
    distribution: String,
    /// What it has in `TMUX`: where it listens.
    listens: String,
}

impl LinuxTmux {
    fn find() -> Option<Self> {
        let get = |name| std::env::var(name).ok().filter(|value| !value.is_empty() && cfg!(windows));
        Some(Self { distribution: get("WSL_DISTRO_NAME")?, listens: get("TMUX")? })
    }

    fn command(&self, inside: Vec<String>) -> Vec<String> {
        let listens = format!("TMUX={}", self.listens);
        let start = ["wsl.exe", "--distribution", &self.distribution, "--exec", "env", &listens];
        [words(&[&start]), inside].concat()
    }
}

fn words(parts: &[&[&str]]) -> Vec<String> {
    parts.concat().into_iter().map(Into::into).collect()
}

pub fn open() -> i32 {
    let Ok(program) = std::env::current_exe() else { return 1 };
    let as_you_type_it = seen_from_here(&program);
    let is_set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    let Some(host) = Host::find(is_set) else {
        eprintln!("{}", without(&as_you_type_it, starts_in_linux()));
        return 1;
    };
    let here = match host {
        Host::Tmux => std::env::var("TMUX_PANE"),
        Host::WezTerm => std::env::var("WEZTERM_PANE"),
        _ => Ok(String::new()),
    };
    let (program, here) = (program.to_string_lossy(), here.unwrap_or_default());
    let commands = match LinuxTmux::find() {
        Some(tmux) => {
            let all = host.commands(&in_linux(&program), system::size(), &here).into_iter();
            all.map(|command| tmux.command(command)).collect()
        }
        None => host.commands(&program, system::size(), &here),
    };
    for (i, command) in commands.iter().enumerate() {
        let mut run = Command::new(&command[0]);
        let done = run.args(&command[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        // After the first one, the pane is there, even if the rest doesn't work.
        if !done.status().is_ok_and(|status| status.success()) && i == 0 {
            let why = match host {
                Host::Kitty => " It only does if `allow_remote_control yes` is in your kitty.conf.",
                _ => "",
            };
            eprintln!("{} didn\u{2019}t open a pane.{why}\n{}", host.name(), without(&as_you_type_it, false));
            return 1;
        }
    }
    0
}

/// Somebody typed our name in WSL, so we don't know if they're in tmux.
fn starts_in_linux() -> bool {
    let folder = std::env::current_dir().unwrap_or_default();
    seen_from(&folder.to_string_lossy(), r"C:\").starts_with("/mnt")
}

/// What you can do yourself.
fn without(program: &str, is_in_linux: bool) -> String {
    let mut text = format!(
        "To see your clankemon beside you, open a second terminal or a split, and start this there:\n  \
         \"{program}\" show"
    );
    if is_in_linux {
        text += &format!("\nIn tmux, this does it:\n  tmux split-window -dh -l {WIDEST} \"{program}\" show");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(host: Host, size: (usize, usize)) -> Vec<String> {
        host.commands("/opt/hook", size, "7").iter().map(|words| words.join(" ")).collect()
    }

    #[test]
    fn the_innermost_one_opens_the_pane() {
        let find = |names: &[&str]| Host::find(|name| names.contains(&name));
        assert_eq!(find(&["WT_SESSION", "TMUX"]), Some(Host::Tmux));
        assert_eq!(find(&["WT_SESSION"]), Some(Host::WindowsTerminal));
        assert_eq!(find(&["KITTY_WINDOW_ID", "ZELLIJ"]), Some(Host::Zellij));
        assert_eq!(find(&[]), None);
    }

    #[test]
    fn the_pane_is_small_and_you_keep_the_focus() {
        assert_eq!(lines(Host::Tmux, (200, 50)), ["tmux split-window -d -h -l 30 -t 7 /opt/hook show"]);
        assert_eq!(lines(Host::Tmux, (80, 50)), ["tmux split-window -d -v -l 11 -t 7 /opt/hook show"]);
        let wezterm = lines(Host::WezTerm, (200, 50));
        assert_eq!(wezterm[0], "wezterm cli split-pane --right --cells 30 -- /opt/hook show");
        assert_eq!(wezterm[1], "wezterm cli activate-pane --pane-id 7");
        let windows = lines(Host::WindowsTerminal, (200, 50));
        assert!(
            windows[0].starts_with("wt.exe --window 0 split-pane --vertical --size 0.15 "),
            "{windows:?}"
        );
        assert!(windows[0].ends_with("/opt/hook show ; move-focus left"), "{windows:?}");
        let zellij = lines(Host::Zellij, (120, 50));
        assert_eq!(zellij.len(), 2 + 5);
        assert!(zellij[1].ends_with("move-focus left") && zellij[2].ends_with("resize increase right"));
        assert!(lines(Host::Kitty, (200, 50))[0].contains("--keep-focus"));
    }

    #[test]
    fn a_tmux_in_wsl_is_asked_from_windows() {
        let tmux = LinuxTmux { distribution: "Ubuntu".into(), listens: "/tmp/tmux-1000/default,7,0".into() };
        let command = tmux.command(vec!["tmux".into(), "split-window".into()]).join(" ");
        assert_eq!(
            command,
            "wsl.exe --distribution Ubuntu --exec env TMUX=/tmp/tmux-1000/default,7,0 tmux split-window"
        );
    }

    #[test]
    fn without_any_of_them_it_says_what_to_do() {
        let text = without("/mnt/c/x/clankemon-hook.exe", true);
        assert!(text.contains("\"/mnt/c/x/clankemon-hook.exe\" show") && text.contains("tmux split-window"));
        assert!(!without("x", false).contains("tmux"));
    }
}
