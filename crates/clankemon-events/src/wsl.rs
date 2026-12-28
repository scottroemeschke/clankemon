//! Linux inside of Windows. An agent that runs there has another home folder, with its own settings. But it
//! can start Windows programs, so it runs the same hook program as one that runs in Windows.
//!
//! Its files are read and written by `wsl.exe`. Windows itself can't follow a link that was made in Linux,
//! and it would forget who may read a file.

use std::{
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

use anyhow::{Context as _, Result, ensure};
use serde_json::Value;

use crate::log;

/// One Linux, as the user that it starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct Linux {
    /// Such as `Ubuntu`.
    pub name: String,
    home: String,
    /// Where our hook program is, seen from there.
    program: PathBuf,
}

/// These belong to other programs, and nobody works in them.
const NOT_FOR_PEOPLE: [&str; 3] = ["docker-desktop", "rancher-desktop", "podman-"];

/// Those that run right now. Looking at another one would start it, and that takes a while.
pub fn running(program: &Path) -> Vec<Linux> {
    find(&["--list", "--running", "--quiet"], program)
}

/// All of them. It starts those that don't run.
pub fn all(program: &Path) -> Vec<Linux> {
    find(&["--list", "--quiet"], program)
}

fn find(list: &[&str], program: &Path) -> Vec<Linux> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let answer = match wsl(list, None) {
        Ok(answer) => answer,
        // Most computers don't have it.
        Err(error) => {
            log::debug("agents", format_args!("can't ask for a Linux: {}", log::why(&error)));
            return Vec::new();
        }
    };
    let names = names_in(&answer.stdout);
    let look = |name| {
        let looked = Linux::look(name, program);
        looked.inspect_err(|e| log::failed("agents", "can't look into a Linux", e)).ok()
    };
    names.into_iter().filter_map(look).collect()
}

/// `wsl.exe` writes its own answers in UTF-16.
fn names_in(answer: &[u8]) -> Vec<String> {
    let units: Vec<_> = answer.as_chunks().0.iter().map(|two| u16::from_le_bytes(*two)).collect();
    let text = String::from_utf16_lossy(&units);
    let names = text.lines().map(|line| line.trim_matches(['\u{feff}', '\0', ' ', '\r']));
    let is_for_people = |name: &&str| !name.is_empty() && !NOT_FOR_PEOPLE.iter().any(|n| name.starts_with(n));
    names.filter(is_for_people).map(Into::into).collect()
}

impl Linux {
    fn look(name: String, program: &Path) -> Result<Self> {
        let mut linux = Self { name, home: String::new(), program: PathBuf::new() };
        let program = program.to_string_lossy();
        let answer = linux.run(r#"printf '%s\n' "$HOME" && wslpath -a "$1""#, &[&program], None)?;
        ensure!(answer.status.success(), "it doesn't answer");
        let text = String::from_utf8(answer.stdout)?;
        let (home, program) = text.trim_end().split_once('\n').context("it answers something else")?;
        // Tests use another one, with `CLANKEMON_LINUX_HOME`.
        let home =
            crate::own_variable("LINUX_HOME").map_or(home.into(), |h| h.to_string_lossy().into_owned());
        (linux.home, linux.program) = (home, program.into());
        Ok(linux)
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The full path of something in the home folder.
    pub fn in_home(&self, path: &str) -> String {
        format!("{}/{path}", self.home)
    }

    pub fn has_folder(&self, path: &str) -> bool {
        self.run(r#"test -d "$1""#, &[path], None).is_ok_and(|answer| answer.status.success())
    }

    /// Gives nothing when there's no such file.
    pub fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        let answer = self.run(r#"[ -e "$1" ] || exit 44; cat -- "$1""#, &[path], None)?;
        match answer.status.code() {
            Some(0) => Ok(Some(answer.stdout)),
            Some(44) => Ok(None),
            _ => Err(problem(&answer)).with_context(|| format!("can't read {path} in {}", self.name)),
        }
    }

    /// Writes a new file and then replaces the old one, so there's never half a file. If it's a link, then
    /// what it points to is replaced. `copy` is where the old one stays, if it should.
    pub fn write(&self, path: &str, text: &[u8], copy: Option<&str>) -> Result<()> {
        let script = r#"set -e
            file=$(readlink -f -- "$1" || printf '%s' "$1")
            mkdir -p -- "$(dirname -- "$file")"
            new=$file.new-from-us
            if [ -e "$file" ]; then cp -p -- "$file" "$new"; [ -z "$2" ] || cp -p -- "$file" "$2"; fi
            cat > "$new"
            mv -- "$new" "$file""#;
        self.change(script, &[path, copy.unwrap_or_default()], Some(text), path)
    }

    pub fn remove(&self, path: &str) -> Result<()> {
        self.change(r#"rm -f -- "$1""#, &[path], None, path)
    }

    /// Everything in it too.
    pub fn remove_folder(&self, path: &str) -> Result<()> {
        self.change(r#"rm -rf -- "$1""#, &[path], None, path)
    }

    /// What a command prints, in the shell that you use there. It knows where your programs are.
    pub fn ask(&self, command: &str) -> Option<String> {
        let answer = self.run(r#"exec "${SHELL:-sh}" -lic "$1""#, &[command], None).ok()?;
        Some(String::from_utf8_lossy(&answer.stdout).into_owned())
    }

    fn change(&self, script: &str, args: &[&str], input: Option<&[u8]>, path: &str) -> Result<()> {
        let answer = self.run(script, args, input)?;
        if answer.status.success() {
            return Ok(());
        }
        Err(problem(&answer)).with_context(|| format!("can't change {path} in {}", self.name))
    }

    fn run(&self, script: &str, args: &[&str], input: Option<&[u8]>) -> Result<Output> {
        let start = ["--distribution", &self.name, "--exec", "sh", "-c", script, "sh"];
        wsl(&[&start[..], args].concat(), input)
    }
}

fn problem(answer: &Output) -> anyhow::Error {
    anyhow::anyhow!("{}", String::from_utf8_lossy(&answer.stderr).trim())
}

fn wsl(args: &[&str], input: Option<&[u8]>) -> Result<Output> {
    let mut command = Command::new("wsl.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // CREATE_NO_WINDOW: a black window would open for a moment.
        command.creation_flags(0x0800_0000);
    }
    command.args(args).stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() });
    let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    if let (Some(input), Some(mut into)) = (input, child.stdin.take()) {
        into.write_all(input)?;
    }
    Ok(child.wait_with_output()?)
}

/// The agent reports paths of its Linux. Here they become the ones of Windows, so that we find the project
/// and the file of the session.
pub fn translate(report: &mut Value) {
    if !cfg!(windows) {
        return;
    }
    let linux = std::env::current_dir().ok().and_then(|folder| linux_of(&folder.to_string_lossy()));
    translate_from(report, linux.as_deref());
}

fn translate_from(report: &mut Value, linux: Option<&str>) {
    for key in ["cwd", "transcript_path", "agent_transcript_path", "transcriptPath", "directory"] {
        if let Some(path) = report[key].as_str().and_then(|path| windows_path(path, linux)) {
            report[key] = path.into();
        }
    }
    for folder in report.get_mut("workspacePaths").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(path) = folder.as_str().and_then(|path| windows_path(path, linux)) {
            *folder = path.into();
        }
    }
    for report in report.get_mut("reports").and_then(Value::as_array_mut).into_iter().flatten() {
        translate_from(report, linux);
    }
}

/// When a program is started from Linux, Windows says that it's in `\\wsl.localhost\Ubuntu\home\you`.
fn linux_of(folder: &str) -> Option<String> {
    let path = folder.strip_prefix(r"\\?\UNC\").or_else(|| folder.strip_prefix(r"\\"))?;
    let mut parts = path.split('\\');
    let is_wsl = parts.next().is_some_and(|p| ["wsl.localhost", "wsl$"].contains(&&*p.to_lowercase()));
    parts.next().filter(|name| is_wsl && !name.is_empty()).map(Into::into)
}

fn windows_path(path: &str, linux: Option<&str>) -> Option<String> {
    let rest = path.strip_prefix('/')?;
    if let Some(rest) = rest.strip_prefix("mnt/") {
        let (drive, rest) = rest.split_once('/').unwrap_or((rest, ""));
        if drive.len() == 1 && drive.chars().all(|c| c.is_ascii_alphabetic()) {
            return Some(format!(r"{}:\{}", drive.to_uppercase(), rest.replace('/', r"\")));
        }
    }
    Some(format!(r"\\wsl.localhost\{}\{}", linux?, rest.replace('/', r"\")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_the_list_of_wsl() {
        let text = "Ubuntu\r\ndocker-desktop\r\ndocker-desktop-data\r\nDebian 13\r\n";
        let bytes: Vec<_> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(names_in(&bytes), ["Ubuntu", "Debian 13"]);
        assert!(names_in(b"").is_empty());
    }

    #[test]
    fn knows_in_which_linux_it_was_started() {
        assert_eq!(linux_of(r"\\wsl.localhost\Ubuntu\home\you").as_deref(), Some("Ubuntu"));
        assert_eq!(linux_of(r"\\wsl$\Debian").as_deref(), Some("Debian"));
        assert_eq!(linux_of(r"\\?\UNC\wsl.localhost\Ubuntu\").as_deref(), Some("Ubuntu"));
        for other in [r"C:\code", r"\\server\share", r"\\wsl.localhost\"] {
            assert_eq!(linux_of(other), None, "{other}");
        }
    }

    #[test]
    fn paths_become_the_ones_of_windows() {
        let mut report = json!({
            "cwd": "/home/you/blog",
            "transcript_path": "/home/you/.claude/projects/x/s.jsonl",
            "workspacePaths": ["/home/you/shop"],
            "tool_input": { "file_path": "/home/you/blog/a.md" },
            "reports": [{ "directory": "/mnt/c/code/shop" }, { "directory": r"D:\games" }],
        });
        translate_from(&mut report, Some("Ubuntu"));
        assert_eq!(report["cwd"], r"\\wsl.localhost\Ubuntu\home\you\blog");
        assert_eq!(report["workspacePaths"], json!([r"\\wsl.localhost\Ubuntu\home\you\shop"]));
        assert_eq!(report["transcript_path"], r"\\wsl.localhost\Ubuntu\home\you\.claude\projects\x\s.jsonl");
        assert_eq!(report["tool_input"]["file_path"], "/home/you/blog/a.md", "people know this one");
        assert_eq!(
            report["reports"],
            json!([{ "directory": r"C:\code\shop" }, { "directory": r"D:\games" }])
        );
        // It was started in a folder of Windows, so nobody knows which Linux it is.
        assert_eq!(windows_path("/home/you", None), None);
        assert_eq!(windows_path("/mnt/c", None).as_deref(), Some(r"C:\"));
        assert_eq!(windows_path("/mnt/data/x", Some("A")).as_deref(), Some(r"\\wsl.localhost\A\mnt\data\x"));
    }
}
