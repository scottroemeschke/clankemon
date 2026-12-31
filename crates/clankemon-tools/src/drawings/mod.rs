//! Makes a drawn clankemon move. How to draw one is in `docs/new-creatures.md`.
//!
//! A folder has `sheet.svg`, `rig.json` and `about.toml`. Each movement becomes one file, such as `grown-working.css`.

mod ask;
mod blinks;
mod check;
mod fall;
mod film;
mod keyframes;
mod movements;
mod rig;
mod svg;

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, bail, ensure};
use serde_json::json;

use crate::{
    pictures::{self, Item, Sheet},
    project,
    text::pattern,
};
use fall::{fall_over, lie_down};
use keyframes::{Animator, Plan};
use movements::{MOVEMENTS, Movement, movement};
use rig::{FORMS, Poses, Rig};
use svg::{Element, alone, moving, posed, slim};

/// Whether everything is fine.
pub fn run(what: &str, args: &[&str]) -> Result<bool> {
    if what == "blinks" {
        return blinks::run(args).map(|()| true);
    }
    let (folder, rest) = args.split_first().context("which folder?")?;
    let folder = Path::new(folder);
    match (what, rest) {
        ("check", []) => {
            let bad = check::check(folder)?;
            println!("{}", if bad.is_empty() { "Everything fits.".into() } else { bad.join("\n") });
            return Ok(bad.iter().all(|it| it.starts_with("Maybe")));
        }
        ("poses", [form, out]) => poses(folder, form, out, true)?,
        ("look", [form, out]) => poses(folder, form, out, false)?,
        ("falls", [out, forms @ ..]) => falls(folder, out, if forms.is_empty() { &FORMS } else { forms })?,
        ("moments", [out]) => moments(folder, out)?,
        ("animate", wanted) => ask::animate(folder, wanted)?,
        ("plan", wanted) => plan(folder, wanted)?,
        ("reel", [after, show @ ..]) => film::reel(folder, Path::new(after), show)?,
        ("film", [which, out, rest @ ..]) => film::film(folder, which, out, rest)?,
        ("forms", []) => forms(folder)?,
        _ => bail!("there's check, poses, look, falls, animate, plan, film, moments, forms and blinks"),
    }
    Ok(true)
}

fn everybody() -> Result<Vec<PathBuf>> {
    let mut all: Vec<_> =
        fs::read_dir(project().join("docs/clankemon/art"))?.flatten().map(|it| it.path()).collect();
    all.retain(|folder| folder.join("rig.json").exists());
    all.sort();
    Ok(all)
}

/// Each switch, and with `far` also each joint at both ends.
fn poses(folder: &Path, name: &str, out: &str, far: bool) -> Result<()> {
    let (sheet, rig) = (Element::sheet(folder)?, Rig::of(folder)?);
    let form = rig.form(name)?;
    let svg = alone(&sheet, form, name)?;
    let item =
        |label: String, poses: &Poses, on: &[&str]| Item::still(label, posed(&svg, form, poses, on).text());
    let mut items = vec![
        item("normal".into(), &Poses::new(), &[]),
        item("SLEEPING".into(), &form.asleep_pose(), &form.asleep_switches()),
    ];
    if far && !form.raise.is_empty() {
        items.push(item("HAND UP".into(), &form.raise, &[]));
    }
    items.extend(form.switches.keys().map(|switch| item(switch.clone(), &Poses::new(), &[switch])));
    for (joint, it) in form.joints.iter().filter(|_| far) {
        for (axis, ends) in &it.range {
            for end in ends.iter().filter(|end| **end != axis.rest()) {
                let label =
                    format!("{} {axis} {end}", joint.strip_prefix(&format!("{name}-")).unwrap_or(joint));
                items.push(item(label, &Poses::from([(joint.clone(), [(*axis, *end)].into())]), &[]));
            }
        }
    }
    let (width, columns) = if far { (190, 8) } else { (480, 3) };
    save(items, width, columns, form.size(), out)
}

fn save(items: Vec<Item>, width: u32, columns: u32, [wide, high]: [f64; 2], out: &str) -> Result<()> {
    let height = (f64::from(width) * high / wide).round() as u32;
    pictures::save(out, &Sheet { width, height, columns, items }.draw()?)
}

/// How each form lies when it's stuck, without asking the model. It prints the poses, to copy them into `rig.json` and
/// change them.
fn falls(folder: &Path, out: &str, wanted: &[&str]) -> Result<()> {
    let (sheet, mut rig) = (Element::sheet(folder)?, Rig::of(folder)?);
    let still = Plan::read(&json!({ "length": 4 }))?;
    let mut items = Vec::new();
    for name in wanted {
        let svg = alone(&sheet, rig.form(name)?, name)?;
        let form = &mut rig.forms[*name];
        let whose = if form.fallen.is_some() { "your own" } else { "worked out" };
        if form.fallen.is_none() {
            form.fallen = Some(fall_over(&svg, form, name)?);
        }
        let (form, svg) = (&*form, slim(&svg));
        let animator = Animator { form, name, movement: movement("stuck")?, plan: &still, seen: &[].into() };
        let (high, style) = lie_down(&svg, form, |lies| animator.css(lies))?;
        let label = format!("{name}, {whose}, {:.0}% as high as standing", high * 100.0);
        items.push(Item::still(label, moving(&svg, &style)));
        if let Some(fallen) = &form.fallen {
            let pose = rig::all_as_json(fallen.pose.iter().map(|(joint, pose)| (joint.as_str(), pose)));
            println!("{name}: \"fallen\": {{\"turn\": {}, \"pose\": {pose}}}", fallen.turn);
        }
    }
    save(items, 420, 3, rig.form(wanted[0])?.size(), out)
}

/// Makes movements from what somebody wrote down in `plans/<form>-<movement>.json`, without asking a model.
fn plan(folder: &Path, wanted: &[&str]) -> Result<()> {
    let (sheet, mut rig) = (Element::sheet(folder)?, Rig::of(folder)?);
    let seen = ask::half_seen(&sheet);
    for name in FORMS {
        let svg = slim(&alone(&sheet, rig.form(name)?, name)?);
        for movement in MOVEMENTS.iter().filter(|it| it.is_for(name)) {
            let (which, file) = (format!("{name}:{}", movement.name), format!("{name}-{}", movement.name));
            let source = folder.join("plans").join(format!("{file}.json"));
            let is_wanted = wanted.is_empty() || wanted.iter().any(|it| *it == name || *it == which);
            if !is_wanted || !source.exists() {
                continue;
            }
            if movement.name == "stuck" && rig.form(name)?.fallen.is_none() {
                rig.forms[name].fallen =
                    Some(fall_over(&alone(&sheet, rig.form(name)?, name)?, rig.form(name)?, name)?);
            }
            let form = rig.form(name)?;
            let read = || -> Result<String> {
                let plan = Plan::read(&serde_json::from_str(&fs::read_to_string(&source)?)?)?;
                let animator = Animator { form, name, movement, plan: &plan, seen: &seen };
                match movement.name {
                    "stuck" => Ok(lie_down(&svg, form, |lies| animator.css(lies))?.1),
                    _ => animator.css(None),
                }
            };
            fs::write(folder.join(format!("{file}.css")), read().with_context(|| which.clone())?)?;
            println!("made {which}");
        }
    }
    Ok(())
}

/// A few moments of each movement.
fn moments(folder: &Path, out: &str) -> Result<()> {
    let mut items = Vec::new();
    for form in FORMS {
        for movement in MOVEMENTS {
            let file = folder.join(format!("{form}-{movement}.css"));
            if !file.exists() {
                continue;
            }
            let svg =
                moving(&fs::read_to_string(folder.join(format!("{form}.svg")))?, &fs::read_to_string(file)?);
            let times = if movement.loops { [0.4, 1.2, 2.0, 3.0] } else { [0.3, 0.7, 1.1, 1.6] };
            items.extend(times.map(|at| Item {
                label: format!("{form} {movement} {at}"),
                svg: svg.clone(),
                at,
            }));
        }
    }
    ensure!(!items.is_empty(), "it has no movements yet");
    save(items, 170, 12, [1.0, 1.0], out)
}

/// Makes the three drawings from `sheet.svg` again. The movements stay.
fn forms(folder: &Path) -> Result<()> {
    let (sheet, rig) = (Element::sheet(folder)?, Rig::of(folder)?);
    let mut made = Vec::new();
    for name in FORMS {
        let svg = alone(&sheet, rig.form(name)?, name)?;
        let (ids, mut lost) = (svg.ids(), Vec::new());
        for movement in MOVEMENTS {
            let Ok(css) = fs::read_to_string(folder.join(format!("{name}-{movement}.css"))) else { continue };
            let moved = pattern!(r"(?:^|\})\s*#([\w-]+)").captures_iter(&css);
            lost.extend(moved.filter(|it| !ids.contains_key(&it[1])).map(|it| it[1].to_owned()));
        }
        lost.sort();
        lost.dedup();
        ensure!(lost.is_empty(), "{name}: the movements need these ids: {}", lost.join(", "));
        made.push((folder.join(format!("{name}.svg")), slim(&svg)));
    }
    for (file, svg) in made {
        fs::write(file, svg)?;
    }
    println!("Made all three forms again.");
    Ok(())
}
