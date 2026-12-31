//! Asks an AI model for the movements. It never sees the drawing, only the list of joints.

use std::{
    collections::HashMap,
    env, fmt, fs,
    path::Path,
    sync::LazyLock,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result, bail, ensure};
use serde_json::{Value, json};

use super::{
    MOVEMENTS, Movement, blinks,
    fall::{fall_over, lie_down},
    keyframes::{Animator, Plan},
    movement,
    rig::{FORMS, Form, Rig, all_as_json, as_json},
    svg::{Element, alone, slim},
};
use crate::{everyone, text::short};

const MODEL: &str = "deepseek/deepseek-v4.1-flash-1214";
const ADDRESS: &str = "https://openrouter.ai/api/v1/chat/completions";
/// How many movements it's asked for at once.
const AT_ONCE: usize = 8;
const RULES: &str = include_str!("rules.txt");

/// For how much of the time the eyes may be closed. Above that, it's asked again.
const MOST_SHUT: [(&str, f64); 4] = [("idle", 0.2), ("stuck", 0.2), ("working", 0.6), ("celebrating", 0.6)];

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    let patience = Some(Duration::from_secs(180));
    ureq::Agent::config_builder().user_agent("clankemon").timeout_global(patience).build().into()
});

/// Makes these movements, such as `baby` for all of the baby's, or `grown:working` for only that one.
pub fn animate(folder: &Path, wanted: &[&str]) -> Result<()> {
    let key =
        env::var("OPENROUTER_API_KEY").context("it needs a key for OpenRouter in OPENROUTER_API_KEY")?;
    let (sheet, mut rig, start) = (Element::sheet(folder)?, Rig::of(folder)?, Instant::now());
    let mut jobs = Vec::new();
    for wanted in if wanted.is_empty() { &FORMS } else { wanted } {
        match wanted.split_once(':') {
            Some((form, only)) => jobs.push((form, movement(only)?)),
            None => jobs.extend(
                MOVEMENTS
                    .iter()
                    .filter(|it| it.is_for(wanted) && it.name != "talking")
                    .map(|it| (*wanted, it)),
            ),
        }
    }
    let mut drawings = HashMap::new();
    for (name, _) in &jobs {
        if !drawings.contains_key(name) {
            let svg = slim(&alone(&sheet, rig.form(name)?, name)?);
            fs::write(folder.join(format!("{name}.svg")), &svg)?;
            drawings.insert(*name, svg);
        }
    }
    for (name, _) in jobs.iter().filter(|(_, it)| it.name == "stuck") {
        // A pose in rig.json wins over the one that's worked out.
        let form = rig.form(name)?;
        if form.fallen.is_none() {
            let fallen = fall_over(&alone(&sheet, form, name)?, form, name)?;
            rig.forms[*name].fallen = Some(fallen);
        }
    }
    let seen = half_seen(&sheet);
    let who = folder.file_name().unwrap_or_default().to_string_lossy();
    let costs = everyone::at_once(AT_ONCE, &jobs, |(name, movement)| {
        let mut problem = String::new();
        for again in 0..4 {
            thread::sleep(Duration::from_secs(3 * again));
            match one(&key, &rig, name, movement, &drawings[name], &seen) {
                Ok((style, cost)) => {
                    fs::write(folder.join(format!("{name}-{movement}.css")), style)?;
                    return Ok(cost);
                }
                Err(wrong) => problem = format!("{wrong:#}"),
            }
        }
        bail!("{name} {movement} did not work. {problem}")
    });
    let (mut sum, mut wrong) = (0.0, Vec::new());
    for cost in costs {
        match cost {
            Ok(cost) => sum += cost,
            Err(problem) => wrong.push(problem.to_string()),
        }
    }
    let seconds = start.elapsed().as_secs();
    println!("{who}: {} movements, {seconds} s, {:.2} cents", jobs.len() - wrong.len(), 100.0 * sum);
    ensure!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

/// What is half see-through stays like that when it's switched on.
pub fn half_seen(sheet: &Element) -> HashMap<String, String> {
    let ids = sheet.ids().into_iter();
    ids.filter_map(|(id, it)| {
        Some((id.to_owned(), it.get("opacity").filter(|seen| *seen != "0")?.to_owned()))
    })
    .collect()
}

/// The style of one movement, and what it cost in dollars.
fn one(
    key: &str,
    rig: &Rig,
    name: &str,
    movement: &Movement,
    svg: &str,
    seen: &HashMap<String, String>,
) -> Result<(String, f64)> {
    let form = rig.form(name)?;
    let (answer, cost) = ask(key, RULES, &question(rig, form, name, movement))?;
    let plan = Plan::read(&answer)?;
    let animator = Animator { form, name, movement, plan: &plan, seen };
    let style = match movement.name {
        "stuck" => lie_down(svg, form, |lies| animator.css(lies))?.1,
        _ => animator.css(None)?,
    };
    let most = MOST_SHUT.iter().find(|(name, _)| *name == movement.name).map_or(1.0, |(_, most)| *most);
    ensure!(blinks::shut(&style, form) <= most, "its eyes were closed most of the time");
    Ok((style, cost))
}

fn ask(key: &str, rules: &str, question: &str) -> Result<(Value, f64)> {
    let body = json!({
        "model": MODEL,
        "provider": { "zdr": true },
        "reasoning": { "enabled": false },
        "max_tokens": 9000,
        "temperature": 0.6,
        "response_format": { "type": "json_object" },
        "messages": [{ "role": "system", "content": rules }, { "role": "user", "content": question }],
    });
    let mut answer = AGENT.post(ADDRESS).header("Authorization", format!("Bearer {key}")).send_json(body)?;
    plan_in(&answer.body_mut().read_json()?)
}

/// The plan, and what it cost in dollars.
fn plan_in(answer: &Value) -> Result<(Value, f64)> {
    let text = answer["choices"][0]["message"]["content"].as_str().context("it said nothing")?;
    // Some put words or marks around it.
    let json = text.find('{').zip(text.rfind('}')).and_then(|(start, end)| text.get(start..=end));
    Ok((
        serde_json::from_str(json.context("it gave no plan")?)?,
        answer["usage"]["cost"].as_f64().unwrap_or(0.0),
    ))
}

/// Everything about one movement that the model has to know.
fn question(rig: &Rig, form: &Form, name: &str, movement: &Movement) -> String {
    let start = format!("{name}-");
    let bare = |joint: &str| joint.strip_prefix(&start).unwrap_or(joint).to_owned();
    let is = |name: &str| movement.name == name;
    let [width, height] = form.size().map(|x| short(x, 6));
    let mut lines = vec![
        format!("THE CREATURE: {}", rig.about),
        format!("THIS FORM: {}", form.about),
        format!("The drawing is {width} wide and {height} high."),
        "\nJOINTS".into(),
    ];
    for (joint, it) in &form.joints {
        let ranges = form.ranges(joint, movement.name);
        if ranges.is_empty() {
            continue;
        }
        let span =
            |(axis, [low, high]): (_, &[f64; 2])| format!("{axis} {} to {}", short(*low, 6), short(*high, 6));
        let ranges: Vec<_> = ranges.iter().map(span).collect();
        let asleep = if is("sleeping") && !it.sleep.is_empty() {
            format!(" Sleeping pose: {}.", as_json(&it.sleep))
        } else {
            String::new()
        };
        lines.push(format!("- {}: {} Range: {}.{asleep}", bare(joint), it.what, ranges.join(", ")));
    }
    lines.push("\nSWITCHES".into());
    lines.extend(
        form.switches.iter().map(|(name, it)| format!("- {name}: {}", it.what.as_ref().unwrap_or(name))),
    );
    lines.push(format!("\nANIMATE \"{movement}\": {}", movement.brief));
    if let Some(idea) = form.ideas.get(movement.name) {
        lines.push(format!("The idea for this creature: {idea}"));
    }
    let short_names = |poses: &super::rig::Poses| {
        let poses: Vec<_> = poses.iter().map(|(joint, pose)| (bare(joint), pose)).collect();
        all_as_json(poses.iter().map(|(joint, pose)| (joint.as_str(), *pose))).to_string()
    };
    let up = short_names(&form.raise);
    if !form.raise.is_empty() && is("needs-you") {
        lines.push(format!(
            "What it holds up is already decided, and stays like this by itself: {up}. Put the same into \"hold\", with \
             what belongs to it: a body that stretches, a head that tilts toward the human."
        ));
    }
    if !form.raise.is_empty() && is("celebrating") {
        lines.push(format!(
            "In this pose, a limb is up in the air: {up}. At the top of the jump it is there, and before it lands it is \
             back in its normal pose. If there is another limb like it, that one goes up too."
        ));
    }
    if is("needs-you") {
        lines.push(HOLD.into());
    }
    if let Some(fallen) = form.fallen.as_ref().filter(|_| is("stuck")) {
        lines.push(format!(
            "It lies on the floor, turned by {} degrees. How it lies there is already decided, and stays like this by \
             itself: {}\n{TWITCH}",
            short(fallen.turn, 6),
            short_names(&fallen.pose)
        ));
    }
    if !["celebrating", "needs-you", "talking"].contains(&movement.name) {
        lines.push(
            "Leave the switch \"mouth-open\" off, if it is a laugh: it only laughs when it celebrates."
                .into(),
        );
    }
    if is("sleeping") {
        lines.push(
            "Every joint is in its sleeping pose by itself, and the eyes are closed. Write down only the joints that \
             breathe or twitch, with values close to their sleeping pose."
                .into(),
        );
    }
    lines.join("\n")
}

const HOLD: &str = "\
From that idea, take only what it lifts and shows. The rest is as described above.
Write one more thing into the JSON, before \"joints\": \"hold\": {\"<name>\": {\"deg\": ...}, ...}. That is the pose it \
holds: the lifted limb at 80 to 100 percent of its range, with all joints of that limb, and the body, head and ears \
stretched up with it. It has to be a clear, different outline from its normal pose. If it has no limb to lift, it \
stretches its whole body and head up and holds the ears, tail or fins high. All these joints stay in that pose by \
themselves. In \"joints\", write only what moves around it, with values close to the pose: the small wave of the last \
joint of the limb, breathing, a small tilt of the head.";

const TWITCH: &str = "\
In \"joints\", write only what moves around that, with values close to it: one or two limbs that twitch or kick twice \
and go limp again, something that flops, and breathing. Leave out the joint \"all\".
The eyes are open and dazed, so that it never looks asleep. `eyes-closed` stays 0, except for one slow blink of 0.3 \
seconds.";

impl fmt::Display for Movement {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_is_found_between_words() {
        let says = |text: &str| json!({ "choices": [{ "message": { "content": text } }], "usage": { "cost": 0.002 } });
        let plan = plan_in(&says("Here it is:\n```json\n{\"length\": 4}\n```")).unwrap();
        assert_eq!(plan, (json!({ "length": 4 }), 0.002));
        assert!(plan_in(&says("I can't do that.")).is_err());
        assert!(plan_in(&json!({ "error": "busy" })).is_err());
    }
}
