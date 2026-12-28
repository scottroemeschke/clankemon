//! For how long the eyes are shut, and a repair for blinks that never open again.
//!
//! The AI model sometimes forgets to open the eyes again. While it works, talks or needs you, a clankemon only blinks,
//! and when it's stuck, its eyes stay open. The repair makes two short blinks, or none when it's stuck. It changes what
//! `eyes-closed` shows and hides together, so the closed eyes are never on top of the open ones.
//!
//! Whoever is meant to have them shut for longer has it in `rig.json`: `"eyes-closed": {…, "long": ["working"]}`.
//! Sleeping, celebrating and just being there aren't measured.

use std::{fs, path::Path};

use anyhow::{Context as _, Result};
use regex::Regex;

use super::{
    everybody,
    rig::{Form, Rig},
};
use crate::text::{pattern, short};

/// The most that the eyes may be shut, as a share of the loop. One slow blink of 0.3 seconds is fine when it's stuck.
const MOST: [(&str, f64); 4] = [("needs-you", 0.25), ("working", 0.25), ("talking", 0.25), ("stuck", 0.12)];
/// When it blinks, as a share of the loop.
const BLINKS: [f64; 2] = [0.31, 0.74];
/// How long a blink is, and how quickly it changes, in seconds.
const SHUT: f64 = 0.16;
const CHANGE: f64 = 0.004;

/// One group that `eyes-closed` shows or hides.
struct Part<'a> {
    name: &'a str,
    /// The keyframes as they're written, and their name.
    text: String,
    frames: String,
    /// The length of the loop in seconds.
    length: f64,
    /// Points in time from 0 to 100, with how visible it is.
    seen: Vec<(f64, f64)>,
    is_shown: bool,
}

fn parts<'a>(css: &str, form: &'a Form) -> Vec<Part<'a>> {
    let Some(eyes) = form.switches.get("eyes-closed") else { return vec![] };
    let names = eyes.show.iter().map(|name| (name, true)).chain(eyes.hide.iter().map(|name| (name, false)));
    names.filter_map(|(name, is_shown)| part(css, name, is_shown)).collect()
}

fn part<'a>(css: &str, name: &'a str, is_shown: bool) -> Option<Part<'a>> {
    let named = |start: &str, name: &str, rest: &str| {
        Regex::new(&format!("{start}{}{rest}", regex::escape(name))).ok()
    };
    let rule = named("#", name, r"\s*\{[^}]*animation:\s*([\w-]+)\s+([\d.]+)s")?;
    let rule = rule.captures_iter(css).last()?;
    let text = named("@keyframes ", &rule[1], r"\s*\{((?:[^{}]*\{[^{}]*\})*)\s*\}")?.captures(css)?;
    let mut seen = Vec::new();
    for step in pattern!(r"([\d.%,\s]+)\{([^}]*)\}").captures_iter(&text[1]) {
        let opacity = pattern!(r"opacity:\s*([\d.]+)").captures(&step[2]).and_then(|it| it[1].parse().ok());
        for at in step[1].split(',') {
            seen.push((at.trim_matches([' ', '%', '\n']).parse().ok()?, opacity.unwrap_or(0.0)));
        }
    }
    seen.sort_by(|a: &(f64, f64), b| a.partial_cmp(b).expect("they're normal numbers"));
    let (text, frames, length) = (text[0].to_owned(), rule[1].to_owned(), rule[2].parse().ok()?);
    Some(Part { name, text, frames, length, seen, is_shown })
}

/// For how much of the time its eyes are closed, or the open ones are gone, from 0 to 1.
pub fn shut(css: &str, form: &Form) -> f64 {
    let share = |part: Part| {
        let most = part.seen.iter().map(|(_, seen)| *seen).fold(0.0, f64::max);
        let area: f64 = part.seen.windows(2).map(|it| (it[1].0 - it[0].0) * (it[0].1 + it[1].1) / 2.0).sum();
        let seen = area / 100.0 / if most > 0.0 { most } else { 1.0 };
        if part.is_shown { seen } else { 1.0 - seen }
    };
    parts(css, form).into_iter().map(share).fold(0.0, f64::max)
}

/// The share, and how much it may be, if it's too much for this movement.
fn too_long(css: &str, form: &Form, movement: &str) -> Option<(f64, f64)> {
    let (_, most) = MOST.into_iter().find(|(name, _)| *name == movement)?;
    if form.switches.get("eyes-closed").is_some_and(|eyes| eyes.long.iter().any(|it| it == movement)) {
        return None;
    }
    let share = shut(css, form);
    (share > most).then_some((share, most))
}

fn repair(css: &str, form: &Form, movement: &str, svg: &str) -> String {
    let mut css = css.to_owned();
    for part in parts(&css, form) {
        // What is half see-through stays like that when it's visible.
        let drawn = || {
            let pattern = format!(r#"<[^>]*\bid="{}"[^>]*?\sopacity="([\d.]+)""#, regex::escape(part.name));
            Regex::new(&pattern).ok()?.captures(svg)?[1].parse().ok()
        };
        let most = part.seen.iter().map(|(_, seen)| *seen).fold(0.0, f64::max);
        let is_seen = |x: &f64| *x > 0.0;
        let seen = Some(most).filter(is_seen).or_else(|| drawn().filter(is_seen)).unwrap_or(1.0);
        let (still, blink) = if part.is_shown { (0.0, seen) } else { (seen, 0.0) };
        let mut steps = vec![(0.0, still)];
        for start in BLINKS.into_iter().filter(|_| movement != "stuck") {
            let (end, change) = (start + SHUT / part.length, CHANGE / part.length);
            steps.extend([(start - change, still), (start, blink), (end, blink), (end + change, still)]);
        }
        steps.push((1.0, still));
        let steps: String = steps
            .iter()
            .map(|(at, seen)| format!("{:.2}%{{opacity:{}}}", 100.0 * at, short(*seen, 6)))
            .collect();
        css = css.replace(&part.text, &format!("@keyframes {}{{{steps}}}", part.frames));
    }
    css
}

/// Does something with each movement of one: its form, its name and its style.
fn each(folder: &Path, mut does: impl FnMut(&str, &Form, &str, String) -> Result<()>) -> Result<()> {
    let rig = Rig::of(folder)?;
    let mut files: Vec<_> = fs::read_dir(folder)?.flatten().map(|it| it.path()).collect();
    files.sort();
    for file in files.iter().filter(|file| file.extension().is_some_and(|kind| kind == "css")) {
        let name = file.file_stem().and_then(|name| name.to_str()).unwrap_or_default();
        if let Some((name, movement)) = name.split_once('-')
            && let Some(form) = rig.forms.get(name)
        {
            does(name, form, movement, fs::read_to_string(file)?)?;
        }
    }
    Ok(())
}

/// What `drawings check` says about it.
pub fn problems(folder: &Path) -> Result<Vec<String>> {
    let mut bad = Vec::new();
    each(folder, |name, form, movement, css| {
        if let Some((share, most)) = too_long(&css, form, movement) {
            bad.push(format!(
                "{name}: its eyes are shut for {:.0}% of `{movement}`, more than {:.0}%. Repair it with \
                 `drawings blinks --repair <folder>`",
                share * 100.0,
                most * 100.0
            ));
        }
        Ok(())
    })?;
    Ok(bad)
}

/// Measures everybody, or only these folders.
pub fn run(args: &[&str]) -> Result<()> {
    let repairs = args.contains(&"--repair");
    let mut folders: Vec<_> =
        args.iter().filter(|arg| **arg != "--repair").map(|it| Path::new(it).to_owned()).collect();
    if folders.is_empty() {
        folders = everybody()?;
    }
    let (mut measured, mut found) = (0, 0);
    for folder in folders {
        let who = folder.file_name().context("which one?")?.to_string_lossy();
        each(&folder, |name, form, movement, css| {
            measured += 1;
            let Some((share, _)) = too_long(&css, form, movement) else { return Ok(()) };
            found += 1;
            println!("{who} {name} {movement}: {:.0}%", share * 100.0);
            if repairs {
                let svg = fs::read_to_string(folder.join(format!("{name}.svg")))?;
                fs::write(folder.join(format!("{name}-{movement}.css")), repair(&css, form, movement, &svg))?;
            }
            Ok(())
        })?;
    }
    println!("{measured} movements measured, {found} {}", if repairs { "repaired" } else { "too long" });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> Form {
        serde_json::from_str(
            r#"{"about": "", "box": [0, 0, 9, 9], "joints": {}, "switches":
                {"eyes-closed": {"show": ["shut"], "hide": ["open"], "long": ["talking"]}}}"#,
        )
        .unwrap()
    }

    const FORGOT: &str = "#shut{animation:a 4s linear infinite}#open{animation:b 4s linear infinite}\
        @keyframes a{0%{opacity:0}40%{opacity:0}40.1%{opacity:0.5}100%{opacity:0.5}}\
        @keyframes b{0%{opacity:1}40%{opacity:1}40.1%{opacity:0}100%{opacity:0}}";

    #[test]
    fn eyes_that_never_open_again_are_repaired() {
        assert!((shut(FORGOT, &form()) - 0.6).abs() < 0.01);
        assert!(too_long(FORGOT, &form(), "working").is_some());
        let css = repair(FORGOT, &form(), "working", "");
        let share = shut(&css, &form());
        assert!(share > 0.05 && share < 0.1, "{share}");
        assert!(css.contains("opacity:0.5"), "half see-through stays like that");
        assert_eq!(shut(&repair(FORGOT, &form(), "stuck", ""), &form()), 0.0);
    }

    #[test]
    fn some_are_meant_to_be_shut() {
        assert!(too_long(FORGOT, &form(), "talking").is_none());
        assert!(too_long(FORGOT, &form(), "sleeping").is_none());
    }
}
