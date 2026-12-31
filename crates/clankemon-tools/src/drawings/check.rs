//! Whether a drawing and its `rig.json` fit together. Whoever draws one runs this until nothing is left.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::Path,
};

use anyhow::Result;

use super::{
    MOVEMENTS, blinks,
    rig::{Axis, FORMS, Form, MOST_TURN, Rig},
    svg::Element,
};
use crate::text::{pattern, short};

/// In characters.
const LONGEST: usize = 260_000;
/// Below `about.toml`'s own keys, there are also the three forms.
const ABOUT: [&str; 10] =
    ["name", "last_name", "what", "animals", "element", "tone", "colors", "size", "alt", "why"];

/// What's wrong. What starts with "Maybe" can be fine.
pub fn check(folder: &Path) -> Result<Vec<String>> {
    let (sheet, rig) = (Element::sheet(folder)?, Rig::of(folder)?);
    let about: toml::Table = toml::from_str(&fs::read_to_string(folder.join("about.toml"))?)?;
    let mut bad = about_text(&fs::read_to_string(folder.join("sheet.svg"))?, &sheet);
    let has_limb = about.get("design").and_then(toml::Value::as_integer).is_some_and(|design| design > 1);
    let mut above = HashMap::new();
    note_transforms(&sheet, false, &mut above);
    for name in FORMS {
        match (rig.forms.get(name), sheet.ids().get(name)) {
            (Some(form), Some(drawn)) => bad.extend(about_form(name, form, drawn, &above, has_limb)),
            _ => bad.push(format!("{name} is missing in the drawing or in rig.json")),
        }
    }
    bad.extend(blinks::problems(folder)?.into_iter().map(|problem| format!("Maybe: {problem}")));
    if let Some(name) = about.get("name").and_then(toml::Value::as_str)
        && !about.contains_key("baby_name")
    {
        bad.push(format!("Maybe: about.toml: baby_name is missing, so its baby is called Baby {name}"));
    }
    let missing = ABOUT.iter().chain(&FORMS).filter(|key| !about.contains_key(**key));
    bad.extend(missing.map(|key| format!("about.toml: {key} is missing")));
    Ok(bad)
}

/// For each id, whether something around it has a transform.
fn note_transforms<'a>(it: &'a Element, is_moved: bool, all: &mut HashMap<&'a str, bool>) {
    if let Some(id) = it.get("id") {
        all.insert(id, is_moved);
    }
    let is_moved = is_moved || it.get("transform").is_some();
    it.children().for_each(|child| note_transforms(child, is_moved, all));
}

fn about_text(text: &str, sheet: &Element) -> Vec<String> {
    let mut bad = Vec::new();
    let length = text.chars().count();
    if length > LONGEST {
        bad.push(format!(
            "sheet.svg has {} KB, more than {}. Use <use>, and put stroke-linecap and stroke-linejoin once on the form",
            length / 1000,
            LONGEST / 1000
        ));
    }
    let never = ["<filter", "<image", "<script", "<style", "<text", "class="];
    bad.extend(never.iter().filter(|it| text.contains(**it)).map(|it| format!("sheet.svg has {it}")));
    let is_double = |id: &&str| text.matches(&format!(" id=\"{id}\"")).count() > 1;
    let double: Vec<_> = sheet.ids().into_keys().filter(is_double).collect();
    if !double.is_empty() {
        bad.push(format!("ids that are used twice: {}", double.join(", ")));
    }
    for path in pattern!(r#"<path[^>]*stroke="url[^>]*>"#).find_iter(text) {
        if let Some(line) = pattern!(r#"\sd="([^"]+)""#).captures(path.as_str())
            && is_straight(&line[1])
        {
            let line = line[0].trim();
            bad.push(format!(
                "A perfectly straight line can only have a plain color, no gradient. Bend it a little: {line}"
            ));
        }
    }
    bad
}

fn about_form(
    name: &str,
    form: &Form,
    drawn: &Element,
    above: &HashMap<&str, bool>,
    has_limb: bool,
) -> Vec<String> {
    let (inside, mut bad, mut moved) = (drawn.ids(), Vec::new(), HashSet::new());
    let mut turned = Vec::new();
    for place in ["head", "face", "hand"] {
        let id = format!("{name}-place-{place}");
        if !inside.contains_key(id.as_str()) {
            bad.push(format!("{id} is missing"));
        }
    }
    let [x, y, width, height] = form.frame;
    for (joint, it) in &form.joints {
        let mut say = |what: String| bad.push(format!("joint {joint}: {what}"));
        for id in form.groups(joint) {
            match inside.get(id) {
                None => say(format!("no such id {id} in {name}")),
                Some(group) if group.get("transform").is_some() => {
                    say(format!("{id} has a transform. Put it on a group around it or inside it"));
                }
                Some(_) => {}
            }
            if inside.contains_key(id) && above.get(id) == Some(&true) {
                turned.push(id);
            }
            if !moved.insert(id) {
                say(format!("{id} belongs to two joints. Put a second group around it"));
            }
        }
        let [left, top] = [it.at[0] - x, it.at[1] - y];
        if !(-50.0..=width + 50.0).contains(&left) || !(-50.0..=height + 50.0).contains(&top) {
            say("is outside of the box".into());
        }
        if it.follows.as_ref().is_some_and(|follows| !form.joints.contains_key(&follows.joint)) {
            say("follows a joint that is not there".into());
        }
        for (axis, [low, high]) in &it.range {
            if !(*low..=*high).contains(&axis.rest()) {
                let [low, high] = [low, high].map(|x| short(*x, 6));
                say(format!("{axis} {low} to {high} is not possible, or leaves out the normal value"));
            }
        }
        if it.range.get(&Axis::Deg).is_some_and(|[low, high]| high - low > MOST_TURN) {
            say("turns too far. Nothing spins, it only sways".into());
        }
    }
    if !form.joints.contains_key(&format!("{name}-all")) {
        bad.push(format!("joint {name}-all is missing"));
    }
    for switch in ["eyes-closed", "mouth-open"] {
        if !form.switches.contains_key(switch) {
            bad.push(format!("{name}: switch {switch} is missing"));
        }
    }
    for (switch, it) in &form.switches {
        let mut say = |what: String| bad.push(format!("switch {switch}: {what}"));
        for (id, shows) in it.show.iter().map(|id| (id, true)).chain(it.hide.iter().map(|id| (id, false))) {
            match inside.get(id.as_str()) {
                None => say(format!("no such id {id}")),
                Some(group) if shows && group.get("opacity") != Some("0") => {
                    say(format!("{id} needs opacity=\"0\""))
                }
                Some(_) if moved.contains(id.as_str()) => {
                    say(format!("{id} is a joint too. Use a group inside or around it"));
                }
                Some(_) => {}
            }
        }
    }
    for movement in MOVEMENTS.iter().filter(|it| it.is_for(name) && !["stuck", "talking"].contains(&it.name))
    {
        if !form.ideas.contains_key(movement.name) {
            bad.push(format!("{name}: no idea for {}", movement.name));
        }
    }
    for joint in form.raise.keys() {
        if form.joints.get(joint).is_none_or(|it| it.follows.is_some()) {
            bad.push(format!("raise: {joint} is not a joint that can be moved"));
        }
    }
    if has_limb && form.raise.is_empty() {
        bad.push(format!("{name}: `raise` is missing. What does it hold up when it needs you?"));
    }
    if !turned.is_empty() {
        bad.push(format!(
            "Maybe: {name}: these are inside of a group with a transform: {}. Then `at` has to be in the coordinates of \
             that group. Does it look right in the poses?",
            turned.join(", ")
        ));
    }
    bad
}

/// Whether a path is perfectly straight up or across. The program can't draw a gradient on such a line.
fn is_straight(path: &str) -> bool {
    let parts: Vec<_> = pattern!(r"[A-Za-z]|-?(?:\d+\.?\d*|\.\d+)(?:e-?\d+)?")
        .find_iter(path)
        .map(|it| it.as_str())
        .collect();
    let (mut xs, mut ys) = (BTreeSet::new(), BTreeSet::new());
    let (mut at, mut start, mut step, mut parts) = ([0.0; 2], [0.0; 2], 'M', parts.as_slice());
    while let Some(first) = parts.first() {
        if let Some(letter) = first.chars().next().filter(char::is_ascii_alphabetic) {
            step = letter;
            parts = &parts[1..];
        } else if step.eq_ignore_ascii_case(&'Z') {
            return false;
        }
        let from = if step.is_lowercase() { at } else { [0.0; 2] };
        let kind = step.to_ascii_uppercase();
        let count = match kind {
            'M' | 'L' | 'T' => 2,
            'H' | 'V' => 1,
            'S' | 'Q' => 4,
            'C' => 6,
            'Z' => {
                at = start;
                continue;
            }
            _ => return false,
        };
        let Some((numbers, rest)) = parts.split_at_checked(count) else { return false };
        let Ok(numbers) = numbers.iter().map(|it| it.parse::<f64>()).collect::<Result<Vec<_>, _>>() else {
            return false;
        };
        parts = rest;
        let points = match kind {
            'H' => vec![[from[0] + numbers[0], at[1]]],
            'V' => vec![[at[0], from[1] + numbers[0]]],
            _ => numbers.chunks(2).map(|it| [from[0] + it[0], from[1] + it[1]]).collect(),
        };
        for [x, y] in &points {
            xs.insert((x * 100.0).round() as i64);
            ys.insert((y * 100.0).round() as i64);
        }
        at = *points.last().expect("each step has a point");
        if kind == 'M' {
            start = at;
            step = if step.is_lowercase() { 'l' } else { 'L' };
        }
    }
    xs.len() == 1 || ys.len() == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_line_is_found() {
        for line in ["M10 5V90", "M10 5h30h-9", "m3,3 l0,8 0,9z", "M1 1C1 2 1 3 1 4"] {
            assert!(is_straight(line), "{line}");
        }
        for line in ["M10 5L11 90", "M0 0A5 5 0 0 1 0 9", "M0 0H9V9z", "M1 1C1 2 1.2 3 1 4", "M1", ""] {
            assert!(!is_straight(line), "{line}");
        }
    }

    #[test]
    fn everybody_in_here_fits() {
        let art = crate::project().join("docs/clankemon/art");
        for id in ["tugg", "gami"] {
            let bad = check(&art.join(id)).unwrap();
            assert!(bad.iter().all(|it| it.starts_with("Maybe")), "{id}: {bad:?}");
        }
    }
}
