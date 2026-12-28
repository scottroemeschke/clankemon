//! Our hooks in a harness' own JSON file. Claude Code and Codex use the same shape for it:
//! `hooks`, then the name of the event, then groups, and in each group a list of hooks.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use serde_json::{Map, Value, json};

use super::replace;
use crate::log;

/// Adds one hook for each of these events. One that's already there stays in its place.
pub fn connect(file: &Path, ours: &[(&str, Value)], is_ours: &dyn Fn(&Value) -> bool) -> Result<()> {
    let is_new = !is_connected(file, is_ours);
    change(file, is_new, |settings| {
        let hooks = settings.entry("hooks").or_insert_with(|| json!({}));
        let hooks = hooks.as_object_mut().context("`hooks` isn't an object")?;
        for (name, hook) in ours {
            let groups = hooks.entry(*name).or_insert_with(|| json!([]));
            let groups = groups.as_array_mut().with_context(|| format!("`hooks.{name}` isn't a list"))?;
            let lists = groups.iter_mut().filter_map(|g| g.get_mut("hooks")?.as_array_mut());
            match lists.flatten().find(|hook| is_ours(hook)) {
                Some(old) => *old = hook.clone(),
                None => groups.push(json!({ "hooks": [hook] })),
            }
        }
        Ok(())
    })
}

/// Takes out our hooks, and nothing else.
pub fn disconnect(file: &Path, is_ours: &dyn Fn(&Value) -> bool) -> Result<()> {
    read(file)?;
    if !is_connected(file, is_ours) {
        return Ok(());
    }
    take_out(file, |settings| {
        let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else { return Ok(()) };
        hooks.retain(|_, groups| {
            let Some(groups) = groups.as_array_mut() else { return true };
            let before = groups.len();
            groups.retain_mut(|group| {
                let Some(list) = group.get_mut("hooks").and_then(Value::as_array_mut) else { return true };
                let before = list.len();
                list.retain(|hook| !is_ours(hook));
                !list.is_empty() || before == 0
            });
            !groups.is_empty() || before == 0
        });
        if hooks.is_empty() {
            settings.shift_remove("hooks");
        }
        Ok(())
    })
}

pub fn is_connected(file: &Path, is_ours: &dyn Fn(&Value) -> bool) -> bool {
    let has_ours = |groups: &Value| {
        let mut groups = groups.as_array().into_iter().flatten();
        groups.any(|g| g["hooks"].as_array().is_some_and(|l| l.iter().any(is_ours)))
    };
    look(file).is_some_and(|s| s["hooks"].as_object().is_some_and(|h| h.values().any(has_ours)))
}

/// What's in the file, if there is one that we can read.
pub fn look(file: &Path) -> Option<Value> {
    let text = std::fs::read(file).ok()?;
    let read = serde_json::from_slice(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text));
    let problem = |e: &_| format!("the settings of an agent can't be read: {}", log::broken_json(e));
    read.inspect_err(|error| log::warn("agents", problem(error))).ok()
}

/// Changes the file, and keeps a copy of how it was before we were in it. It never leaves a half-written file.
pub fn change(
    file: &Path,
    is_new: bool,
    edit: impl FnOnce(&mut Map<String, Value>) -> Result<()>,
) -> Result<()> {
    let (old, mut settings) = read(file)?;
    edit(&mut settings)?;
    if let Some(old) = old.filter(|_| is_new) {
        std::fs::write(copy_of(file), old)?;
    }
    replace(file, &(serde_json::to_string_pretty(&settings)? + "\n"))
}

/// Takes our part out again. If the rest is as it was before, the file is too, down to every space.
pub fn take_out(file: &Path, edit: impl FnOnce(&mut Map<String, Value>) -> Result<()>) -> Result<()> {
    let (_, mut settings) = read(file)?;
    edit(&mut settings)?;
    let copy = copy_of(file);
    let is_same = |before: &Map<String, Value>| without_empty(before) == without_empty(&settings);
    match read(&copy) {
        // We made the file.
        Ok((None, _)) if settings.is_empty() => {
            std::fs::remove_file(file).with_context(|| format!("can't remove {}", file.display()))
        }
        Ok((Some(text), before)) if is_same(&before) => {
            replace(file, &text)?;
            std::fs::remove_file(copy).context("can't remove our copy")
        }
        _ => replace(file, &(serde_json::to_string_pretty(&settings)? + "\n")),
    }
}

/// An empty list of yours goes away with ours, and that's no difference.
fn without_empty(settings: &Map<String, Value>) -> String {
    let mut settings = settings.clone();
    if let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) {
        hooks.retain(|_, groups| *groups != json!([]));
        if hooks.is_empty() {
            settings.shift_remove("hooks");
        }
    }
    Value::Object(settings).to_string()
}

fn copy_of(file: &Path) -> PathBuf {
    file.with_extension(format!("json.before-{}", crate::us().name))
}

/// The text of a file, if there is one, and what it says.
fn read(file: &Path) -> Result<(Option<String>, Map<String, Value>)> {
    let old = match std::fs::read_to_string(file) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).with_context(|| format!("can't read {}", file.display())),
    };
    let text = old.as_deref().map(|t| t.trim_start_matches('\u{feff}')).filter(|t| !t.trim().is_empty());
    let settings: Value = serde_json::from_str(text.unwrap_or("{}"))
        .with_context(|| format!("{} isn't valid JSON, so we don't touch it", file.display()))?;
    match settings {
        Value::Object(settings) => Ok((old, settings)),
        _ => bail!("{} isn't a settings file, so we don't touch it", file.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ours(hook: &Value) -> bool {
        hook["command"] == "ours"
    }
    fn on(file: &Path) {
        connect(
            file,
            &[("Stop", json!({ "command": "ours" })), ("New", json!({ "command": "ours" }))],
            &ours,
        )
        .unwrap();
    }

    #[test]
    fn the_file_is_as_it_was_down_to_every_space() {
        let folder = std::env::temp_dir().join(format!("clankemon-hooks-file-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("settings.json");
        let text = "\u{feff}{ \"b\":1,\r\n    \"a\" : [ ],\"hooks\":{\"Stop\":[{\"hooks\":[{\"command\":\"beep\"}]}]}}";
        let read = || std::fs::read_to_string(&file).unwrap();
        for before in [text, "{}", "", "\n"] {
            std::fs::write(&file, before).unwrap();
            // Without ours in it, there's nothing to take out.
            disconnect(&file, &ours).unwrap();
            assert_eq!(read(), before);
            on(&file);
            on(&file);
            assert!(is_connected(&file, &ours));
            disconnect(&file, &ours).unwrap();
            assert_eq!(read(), before);
        }
        // What you changed meanwhile stays.
        std::fs::write(&file, text).unwrap();
        on(&file);
        std::fs::write(&file, read().replace("\"b\": 1", "\"b\": 2")).unwrap();
        disconnect(&file, &ours).unwrap();
        assert!(read().contains("\"b\": 2") && read().contains("beep") && !read().contains("ours"));
        // One that wasn't there is gone again.
        std::fs::remove_dir_all(&folder).unwrap();
        on(&file);
        on(&file);
        disconnect(&file, &ours).unwrap();
        assert!(!file.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
