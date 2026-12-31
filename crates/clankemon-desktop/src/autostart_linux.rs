//! "Start with your computer": a small file in `~/.config/autostart`, which GNOME, KDE Plasma, Xfce and most other
//! desktops read when you log in. Sway, Hyprland and i3 don't, unless you run a tool for it, such as `dex`.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};

use crate::AT_LOGIN;

pub fn is_on(name: &str) -> bool {
    let is_for_us = || -> Result<bool> {
        let text = fs::read_to_string(file(name)?)?;
        let exec = format!("Exec={}", quoted(&std::env::current_exe()?));
        // Before the program could tell who started it, there was only its path.
        let ours =
            |line: &str| line.strip_prefix(&exec).is_some_and(|rest| ["", AT_LOGIN].contains(&rest.trim()));
        Ok(text.lines().any(ours))
    };
    is_for_us().unwrap_or_default()
}

/// Whether there's one with this name, for whatever program. For `moved.rs`.
pub fn is_there(name: &str) -> bool {
    file(name).is_ok_and(|file| file.exists())
}

pub fn turn(name: &str, on: bool) -> Result<()> {
    let program = std::env::current_exe()?;
    set(&file(name)?, on.then(|| text(name, &program)))
}

/// One that starts this program, from before there was [`AT_LOGIN`], gets it. Any other stays as it is.
pub fn renew(name: &str) -> Result<()> {
    let file = file(name)?;
    let Ok(old) = fs::read_to_string(&file) else { return Ok(()) };
    renewed(&old, &std::env::current_exe()?).map_or(Ok(()), |new| set(&file, Some(new)))
}

/// Only that line changes, because some desktops write into the file that you turned it off.
fn renewed(old: &str, program: &Path) -> Option<String> {
    let exec = format!("Exec={}", quoted(program));
    let new = |line| if line == exec { format!("{line} {AT_LOGIN}\n") } else { format!("{line}\n") };
    old.lines().any(|line| line == exec).then(|| old.lines().map(new).collect())
}

/// Without a text, it takes the file away.
fn set(file: &Path, text: Option<String>) -> Result<()> {
    let done = match text {
        Some(text) => fs::create_dir_all(file.parent().context("it's in a folder")?)
            .and_then(|()| fs::write(file, text)),
        None => match fs::remove_file(file) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            done => done,
        },
    };
    done.with_context(|| format!("can't change {}", file.display()))
}

fn file(name: &str) -> Result<PathBuf> {
    let home = || std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"));
    let chosen = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    let folder = chosen.or_else(home).context("you have no home folder")?;
    Ok(folder.join("autostart").join(format!("{}.desktop", name.to_lowercase())))
}

fn text(name: &str, program: &Path) -> String {
    let exec = quoted(program);
    let icon = name.to_lowercase();
    format!(
        "[Desktop Entry]\nType=Application\nName={name}\nExec={exec} {AT_LOGIN}\nIcon={icon}\nTerminal=false\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

/// The way such a file wants a path: in quotes, with a backslash before what would mean something else. And a
/// percent sign twice.
fn quoted(program: &Path) -> String {
    let mut quoted = String::from('"');
    for letter in program.to_string_lossy().chars() {
        match letter {
            '"' | '`' | '$' | '\\' => quoted.extend(['\\', letter]),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(letter),
        }
    }
    quoted + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_starts_exactly_this_program() {
        let text = text("Clankemon", Path::new("/home/me/.local/bin/clankemon"));
        assert!(text.starts_with("[Desktop Entry]\nType=Application\nName=Clankemon\n"), "{text}");
        assert!(text.contains("\nExec=\"/home/me/.local/bin/clankemon\" --at-login\n"), "{text}");
        assert!(text.contains("\nIcon=clankemon\n"), "{text}");
    }

    #[test]
    fn only_an_old_one_of_ours_is_renewed() {
        let program = Path::new("/home/me/clankemon");
        let new = text("Clankemon", program) + "Hidden=true\n";
        let old = new.replace(" --at-login", "");
        assert_eq!(renewed(&old, program).as_ref(), Some(&new));
        assert_eq!(renewed(&new, program), None);
        assert_eq!(renewed(&old, Path::new("/home/me/other")), None);
    }

    #[test]
    fn a_strange_folder_cant_start_something_else() {
        assert_eq!(quoted(Path::new("/home/a b/50%/$x\"y")), "\"/home/a b/50%%/\\$x\\\"y\"");
    }

    #[test]
    fn turning_it_off_twice_is_fine() {
        let folder = std::env::temp_dir().join(format!("clankemon-autostart-{}", std::process::id()));
        let file = folder.join("autostart").join("clankemon.desktop");
        set(&file, Some("x".into())).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "x");
        set(&file, None).unwrap();
        set(&file, None).unwrap();
        assert!(!file.exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
