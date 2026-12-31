//! "Start with your Mac": a small file in your own folder, which macOS reads when you log in. It's also in the
//! system's settings, under *Login Items*. The newer way of Apple is made for programs with a signature.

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
        Ok(text.contains(&program(&std::env::current_exe()?)))
    };
    is_for_us().unwrap_or_default()
}

/// Whether there's one with this name, for whatever program. For `moved.rs`.
pub fn is_there(name: &str) -> bool {
    file(name).is_ok_and(|file| file.exists())
}

pub fn turn(name: &str, on: bool) -> Result<()> {
    let program = std::env::current_exe()?;
    if on {
        crate::stays(&program)?;
    }
    set(&file(name)?, on.then(|| text(name, &program)))
}

/// One that starts this program, from before there was [`AT_LOGIN`], gets it. Any other stays as it is.
pub fn renew(name: &str) -> Result<()> {
    let file = file(name)?;
    let Ok(old) = fs::read_to_string(&file) else { return Ok(()) };
    renewed(&old, &std::env::current_exe()?).map_or(Ok(()), |new| set(&file, Some(new)))
}

fn renewed(old: &str, at: &Path) -> Option<String> {
    let program = program(at);
    let is_old = old.contains(&program) && !old.contains(AT_LOGIN);
    is_old.then(|| old.replacen(&program, &format!("{program}\n        <string>{AT_LOGIN}</string>"), 1))
}

/// Without a text, it takes the file away.
fn set(file: &Path, text: Option<String>) -> Result<()> {
    let done = match text {
        Some(text) => file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(file, text)),
        None => fs::remove_file(file).or_else(|error| match error.kind() {
            ErrorKind::NotFound => Ok(()),
            _ => Err(error),
        }),
    };
    done.with_context(|| format!("can't change {}", file.display()))
}

fn file(name: &str) -> Result<PathBuf> {
    let home = std::env::home_dir().context("this user has no home folder")?;
    Ok(home.join("Library/LaunchAgents").join(format!("{}.plist", id(name))))
}

/// The same as in the program's `Info.plist`, so that the system's settings show its name and its icon.
fn id(name: &str) -> String {
    format!("com.{}.desktop", name.to_lowercase())
}

fn program(program: &Path) -> String {
    let path = program.to_string_lossy();
    let path = path.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!("<string>{path}</string>")
}

fn text(name: &str, at: &Path) -> String {
    let (id, program) = (id(name), program(at));
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{id}</string>
    <key>AssociatedBundleIdentifiers</key>
    <string>{id}</string>
    <key>ProgramArguments</key>
    <array>
        {program}
        <string>{AT_LOGIN}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_can_be_turned_on_and_off() {
        // Not in the real folder.
        let folder = std::env::temp_dir().join(format!("clankemon-login-{}", std::process::id()));
        let file = folder.join("LaunchAgents/x.plist");
        let at = Path::new("/Users/me/A & B/Clankemon.app/Contents/MacOS/clankemon");
        set(&file, Some(text("Clankemon", at))).unwrap();
        let written = fs::read_to_string(&file).unwrap();
        assert!(
            written.contains("<string>/Users/me/A &amp; B/Clankemon.app/Contents/MacOS/clankemon</string>")
        );
        assert!(written.contains(&program(at)) && !written.contains(&program(Path::new("/other/clankemon"))));
        assert!(written.contains("<string>com.clankemon.desktop</string>"));
        set(&file, None).unwrap();
        assert!(!file.exists());
        set(&file, None).unwrap();
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_an_old_one_of_ours_is_renewed() {
        let at = Path::new("/Applications/Clankemon.app/Contents/MacOS/clankemon");
        let new = text("Clankemon", at);
        let old = new.replace("        <string>--at-login</string>\n", "");
        assert_ne!(old, new);
        assert_eq!(renewed(&old, at).as_ref(), Some(&new));
        assert_eq!(renewed(&new, at), None);
        assert_eq!(renewed(&old, Path::new("/other/clankemon")), None);
    }
}
