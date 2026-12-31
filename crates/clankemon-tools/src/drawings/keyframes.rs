//! Turns what the AI model planned into keyframes. Whatever isn't possible is corrected instead of refused.

use std::collections::HashMap;

use anyhow::{Context as _, Result, ensure};
use indexmap::IndexMap;
use serde_json::{Map, Value};

use super::{
    Movement,
    rig::{Axis, Form, Joint, Pose, Poses, loose, number, of},
};
use crate::text::short;

/// How long something that plays once takes, in seconds.
const ONCE: f64 = 2.4;

/// The answer of the model.
#[derive(Debug, Default)]
pub struct Plan {
    length: Option<f64>,
    joints: IndexMap<String, Track>,
    switches: IndexMap<String, Vec<Key>>,
    hold: Option<Poses>,
    /// Whoever wrote it has seen the drawing, so it may do what it says.
    exact: bool,
}

#[derive(Debug, Default)]
struct Track {
    period: Option<f64>,
    delay: Option<f64>,
    keys: Vec<Key>,
}

/// One moment of a joint or of a switch.
#[derive(Debug, Default, Clone)]
struct Key {
    at: f64,
    pose: Pose,
    is_on: bool,
    /// How it goes on to the next key.
    ease: Option<String>,
}

impl Plan {
    pub fn read(answer: &Value) -> Result<Self> {
        let object = |name: &str| answer.get(name).and_then(Value::as_object).into_iter().flatten();
        let track = |(name, it): (&String, &Value)| {
            let track = Track {
                period: it.get("period").and_then(number),
                delay: it.get("delay").and_then(number),
                keys: keys(it.get("keys"))?,
            };
            Ok((name.clone(), track))
        };
        let hold = answer.get("hold").and_then(Value::as_object).map(|all| {
            all.iter().filter_map(|(name, it)| Some((name.clone(), loose(it.as_object()?)))).collect()
        });
        Ok(Self {
            // Nobody means a length of zero.
            length: answer.get("length").and_then(number).filter(|length| *length > 0.0),
            joints: object("joints").map(track).collect::<Result<_>>()?,
            switches: object("switches")
                .map(|(name, it)| Ok((name.clone(), keys(Some(it))?)))
                .collect::<Result<_>>()?,
            hold,
            exact: answer.get("exact").and_then(Value::as_bool).unwrap_or(false),
        })
    }

    fn times_on(&self, switch: &str) -> usize {
        self.switches.get(switch).map_or(0, |keys| keys.iter().filter(|key| key.is_on).count())
    }
}

fn keys(all: Option<&Value>) -> Result<Vec<Key>> {
    let key = |it: &Map<String, Value>| {
        let at = it.get("t").and_then(number).context("a key has no time")?;
        Ok(Key {
            at,
            pose: loose(it),
            is_on: it.get("value").and_then(number).is_some_and(|value| value > 0.5),
            ease: it.get("ease").map(ease).transpose()?,
        })
    };
    let all = all.and_then(Value::as_array).into_iter().flatten();
    all.filter_map(Value::as_object).map(key).collect()
}

/// A name, or the four numbers of a curve.
fn ease(it: &Value) -> Result<String> {
    if let Some(curve) = it.as_array() {
        let curve: Vec<_> = curve.iter().filter_map(Value::as_f64).map(|x| short(x, 3)).collect();
        ensure!(curve.len() == 4, "an ease is a name or four numbers");
        return Ok(format!("cubic-bezier({})", curve.join(",")));
    }
    Ok(match it.as_str().unwrap_or_default() {
        name @ ("linear" | "ease-in" | "ease-out" | "ease-in-out") => name,
        // It starts at full speed and brakes, such as on the way up, or after a hit.
        "out" => "cubic-bezier(0.1,0.7,0.2,1)",
        // It gets faster and faster, such as on the way down.
        "in" => "cubic-bezier(0.6,0,0.9,0.4)",
        // It goes too far, and comes back.
        "over" => "cubic-bezier(0.3,1.6,0.5,1)",
        // First a bit the other way.
        "back" => "cubic-bezier(0.5,-0.5,0.7,0.6)",
        other => anyhow::bail!("there's no ease `{other}`"),
    }
    .into())
}

/// Where something that fell over ends up, and how large it is there.
#[derive(Debug, Clone, Copy)]
pub struct Lies {
    pub dx: f64,
    pub dy: f64,
    pub size: f64,
}

/// The rules, and after them the keyframes.
struct Style<'a> {
    movement: &'a str,
    rules: String,
    frames: String,
    many: usize,
}

impl Style<'_> {
    fn emit(
        &mut self,
        id: &str,
        [period, delay]: [f64; 2],
        origin: Option<[f64; 2]>,
        steps: &[(f64, String)],
        ease: &str,
    ) {
        let name = format!("{}-{}", self.movement, self.many);
        self.many += 1;
        let origin = origin.map(|at| at.map(|x| short(x, 6)));
        let origin = origin.map(|[x, y]| format!("transform-origin:{x}px {y}px;")).unwrap_or_default();
        let delay = if delay == 0.0 { String::new() } else { format!(" {:.2}s", delay - period) };
        let seconds = short(period, 6);
        self.rules += &format!("#{id}{{{origin}animation:{name} {seconds}s{delay} {ease} infinite}}");
        self.frames += &format!("@keyframes {name}{{");
        for (at, does) in steps {
            self.frames += &format!("{:.2}%{{{does}}}", 100.0 * at / period);
        }
        self.frames += "}";
    }
}

/// `seen` has how visible something half see-through is when it's switched on.
pub struct Animator<'a> {
    pub form: &'a Form,
    pub name: &'a str,
    pub movement: &'a Movement,
    pub plan: &'a Plan,
    pub seen: &'a HashMap<String, String>,
}

impl Animator<'_> {
    pub fn css(&self, lies: Option<Lies>) -> Result<String> {
        let Self { form, plan, movement, .. } = self;
        let planned = plan.length.unwrap_or(5.0);
        let length = if movement.loops { planned.clamp(1.0, 10.0) } else { ONCE };
        let hold = self.hold()?;
        match movement.name {
            "celebrating" => ensure!(plan.times_on("mouth-open") > 0, "it doesn't laugh"),
            "talking" => ensure!(plan.times_on("mouth-open") >= 4, "it doesn't talk"),
            _ => {}
        }
        let mut style =
            Style { movement: movement.name, rules: String::new(), frames: String::new(), many: 0 };
        if self.is_stuck() {
            self.lie(&mut style, length, lies)?;
        }
        let all = format!("{}-all", self.name);
        let tracks: HashMap<_, _> = plan
            .joints
            .iter()
            .map(|(name, track)| (self.full(name), track))
            .filter(|(name, _)| !(self.is_stuck() && *name == all))
            .collect();
        let asleep = if self.is_asleep() { form.with_followers(&form.asleep_pose()) } else { Poses::new() };
        let still = Track::default();
        for (name, joint) in &form.joints {
            let leader = joint.follows.as_ref().map(|follows| follows.joint.as_str());
            let base = if self.is_asleep() { asleep.get(name) } else { hold.get(name) };
            let base = base.cloned().unwrap_or_default();
            let track = tracks.get(leader.unwrap_or(name)).copied().unwrap_or(&still);
            let (period, delay) = if movement.loops {
                let period = track.period.filter(|it| *it != 0.0).unwrap_or(length).clamp(1.0, 12.0);
                (period, track.delay.unwrap_or(0.0).rem_euclid(period))
            } else {
                (length, 0.0)
            };
            let mut keys = self.timed(&track.keys, period);
            let is_as_drawn = Axis::ALL.iter().all(|axis| of(&base, *axis) == axis.rest());
            let is_led = self.holds() && leader.is_some_and(|leader| hold.contains_key(leader));
            if keys.is_empty() {
                if is_as_drawn && !is_led {
                    continue;
                }
                keys = [0.0, period].map(|at| Key { at, ..Key::default() }).to_vec();
            }
            // Our player needs the same transforms in every step.
            let value = |key: &Key| Axis::ALL.map(|axis| self.value(name, joint, &base, &hold, key, axis));
            let steps: Vec<_> = keys.iter().map(|key| (key.at, value(key))).collect();
            let scales = steps.iter().any(|(_, [.., sx, sy])| [*sx, *sy] != [1.0, 1.0]);
            let text = |[dx, dy, deg, sx, sy]: [f64; 5]| {
                let scale =
                    if scales { format!(" scale({},{})", short(sx, 3), short(sy, 3)) } else { String::new() };
                format!("transform:translate({dx:.1}px,{dy:.1}px) rotate({deg:.1}deg){scale}")
            };
            let eases = keys.iter().map(|key| match &key.ease {
                Some(ease) => format!(";animation-timing-function:{ease}"),
                None => String::new(),
            });
            let steps: Vec<_> =
                steps.into_iter().zip(eases).map(|((at, values), ease)| (at, text(values) + &ease)).collect();
            for id in form.groups(name) {
                style.emit(id, [period, delay], Some(joint.at), &steps, "ease-in-out");
            }
        }
        self.switch(&mut style, length);
        Ok(style.rules + &style.frames)
    }

    fn is_asleep(&self) -> bool {
        self.movement.name == "sleeping"
    }

    fn is_stuck(&self) -> bool {
        self.movement.name == "stuck"
    }

    /// Whether it stays in one pose the whole time, and only moves a little around it.
    fn holds(&self) -> bool {
        self.is_stuck() || self.movement.name == "needs-you"
    }

    /// The model knows the joints without the name of the form in front.
    fn full(&self, joint: &str) -> String {
        let start = format!("{}-", self.name);
        if joint.starts_with(&start) { joint.into() } else { start + joint }
    }

    fn hold(&self) -> Result<Poses> {
        let mut hold = Poses::new();
        if self.is_stuck() {
            hold.extend(self.form.fallen.as_ref().context("nobody knows how it lies")?.pose.clone());
        } else if self.holds() {
            for (name, pose) in self.plan.hold.as_ref().context("it says no pose")? {
                let name = self.full(name);
                let Some(joint) = self.form.joints.get(&name).filter(|joint| !joint.range.is_empty()) else {
                    continue;
                };
                let reach = joint.range.iter();
                let pose = reach
                    .filter_map(|(axis, [low, high])| Some((*axis, pose.get(axis)?.max(*low).min(*high))));
                hold.insert(name, pose.collect());
            }
            for (name, pose) in &self.form.raise {
                hold.entry(name.clone()).or_default().extend(pose.iter().map(|(axis, x)| (*axis, *x)));
            }
            ensure!(!hold.is_empty(), "it holds no pose");
        }
        Ok(hold)
    }

    fn lie(&self, style: &mut Style, length: f64, lies: Option<Lies>) -> Result<()> {
        let turn = self.form.fallen.as_ref().context("nobody knows how it lies")?.turn;
        let Lies { dx, dy, size } = lies.unwrap_or(Lies { dx: 0.0, dy: 0.0, size: 1.0 });
        let [x, y, width, height] = self.form.frame;
        // It landed hard, so it's a bit flat.
        let (flat, broad) = (size * 0.9, size * 1.05);
        let is_on_its_side = (45.0..=135.0).contains(&turn.abs());
        let [sx, sy] = if is_on_its_side { [flat, broad] } else { [broad, flat] }.map(|x| short(x, 3));
        // It rocks a little, as if it had just fallen.
        let steps = [(0.0, -0.7), (0.5, 0.7), (1.0, -0.7)].map(|(at, more)| {
            let turn = turn + more;
            (
                length * at,
                format!("transform:translate({dx:.1}px,{dy:.1}px) rotate({turn:.1}deg) scale({sx},{sy})"),
            )
        });
        let middle = [x + width / 2.0, y + height / 2.0];
        style.emit(self.name, [length, 0.0], Some(middle), &steps, "ease-in-out");
        Ok(())
    }

    /// The keys in order, from the start to the end. A loop ends as it starts, and everything else starts and ends as
    /// it's drawn.
    fn timed(&self, keys: &[Key], period: f64) -> Vec<Key> {
        let loops = self.movement.loops;
        let stretch = if loops { 1.0 } else { ONCE / self.plan.length.unwrap_or(5.0) };
        let exact = |at: f64| format!("{:.3}", at * stretch).parse().unwrap_or(at);
        let mut keys: Vec<_> = keys.iter().map(|key| Key { at: exact(key.at), ..key.clone() }).collect();
        keys.sort_by(|a, b| a.at.total_cmp(&b.at));
        keys.dedup_by(|next, before| next.at <= before.at);
        keys.retain(|key| (0.0..=period).contains(&key.at));
        let Some(first) = keys.first() else { return keys };
        let same = if loops { first.clone() } else { Key::default() };
        if first.at > 0.0 {
            keys.insert(0, Key { at: 0.0, ..same.clone() });
        }
        if keys.last().is_some_and(|last| last.at < period) {
            keys.push(same.clone());
        }
        if let Some(last) = keys.last_mut() {
            *last = Key { at: period, ..same };
        }
        if !loops {
            keys[0] = Key::default();
        }
        keys
    }

    fn value(&self, name: &str, joint: &Joint, base: &Pose, hold: &Poses, key: &Key, axis: Axis) -> f64 {
        if let Some(follows) = &joint.follows {
            let leader = follows.joint.as_str();
            if self.is_asleep() {
                if !self.plan.exact {
                    return of(base, axis);
                }
                // It goes along with what its leader does on top of the sleeping pose.
                let (asleep, mut now) = (self.form.asleep_pose(), Pose::new());
                let asleep = asleep.get(leader).cloned().unwrap_or_default();
                now.extend(asleep.iter().map(|(axis, x)| (*axis, *x)));
                now.extend(key.pose.iter().map(|(axis, x)| (*axis, *x)));
                return of(base, axis) + of(&follows.follow(&now), axis) - of(&follows.follow(&asleep), axis);
            }
            let mut axes: Vec<_> = self.form.ranges(leader, self.movement.name).into_keys().collect();
            axes.extend(hold.get(leader).into_iter().flat_map(Pose::keys));
            let pose = axes.into_iter().map(|axis| (axis, self.near(leader, hold, key, axis))).collect();
            return of(&follows.follow(&pose), axis);
        }
        if self.holds() {
            return self.near(name, hold, key, axis);
        }
        let value = key.pose.get(&axis).copied().unwrap_or(of(base, axis));
        if self.plan.exact {
            return value;
        }
        let [mut low, mut high] = self.range(name, axis);
        if self.is_asleep() {
            let room = (high - low) * 0.17;
            (low, high) = (of(base, axis) - room, of(base, axis) + room);
        }
        value.max(low).min(high)
    }

    fn range(&self, name: &str, axis: Axis) -> [f64; 2] {
        self.form.ranges(name, self.movement.name).get(&axis).copied().unwrap_or([axis.rest(); 2])
    }

    /// A value of one joint. While it holds a pose, it stays close to that.
    fn near(&self, name: &str, hold: &Poses, key: &Key, axis: Axis) -> f64 {
        let [low, high] = self.range(name, axis);
        let held = hold.get(name).map_or(axis.rest(), |pose| of(pose, axis));
        let value = key.pose.get(&axis).copied().unwrap_or(held);
        if self.plan.exact {
            return value;
        }
        let close = |room: f64| value.max(held - room).min(held + room);
        let turns = axis == Axis::Deg;
        if self.is_stuck() {
            // What's just limp may go further than its range.
            return close(((high - low) * 0.35).max(if turns { 12.0 } else { 0.0 }));
        }
        let value = if self.holds() {
            let room = (high - low) * 0.22;
            close(if turns { room.min(14.0) } else { room })
        } else {
            value
        };
        value.max(low).min(high)
    }

    fn switch(&self, style: &mut Style, length: f64) {
        for (name, switch) in &self.form.switches {
            if name == "mouth-open" && !["celebrating", "talking"].contains(&self.movement.name) {
                continue;
            }
            let keys = if !self.is_asleep() {
                self.timed(self.plan.switches.get(name).map_or(&[], Vec::as_slice), length)
            } else if self.form.asleep_switches().contains(&name.as_str()) {
                [0.0, length].map(|at| Key { at, is_on: true, ..Key::default() }).to_vec()
            } else {
                continue;
            };
            if !keys.iter().any(|key| key.is_on) {
                continue;
            }
            // It changes at once, so the old value stays until just before.
            let mut steps: Vec<(f64, bool)> = Vec::new();
            for Key { at, is_on, .. } in keys {
                if let Some((before, was_on)) = steps.last().copied()
                    && was_on != is_on
                {
                    steps.push(((at - 0.004).max(before), was_on));
                }
                steps.push((at, is_on));
            }
            let ids = switch.show.iter().map(|id| (id, true)).chain(switch.hide.iter().map(|id| (id, false)));
            for (id, shows) in ids {
                let seen = self.seen.get(id).map_or("1", String::as_str);
                let opacity = |is_on: bool| format!("opacity:{}", if is_on == shows { seen } else { "0" });
                let steps: Vec<_> = steps.iter().map(|(at, is_on)| (*at, opacity(*is_on))).collect();
                style.emit(id, [length, 0.0], None, &steps, "linear");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{super::movement, *};

    fn form() -> Form {
        serde_json::from_value(json!({
            "about": "", "box": [0, 0, 100, 100],
            "joints": {
                "baby-all": {"at": [50, 100], "range": {"dy": [-40, 0]}},
                "baby-arm": {"at": [20, 50], "range": {"deg": [-10, 10]}, "sleep": {"deg": 8}},
                "baby-hand": {"at": [10, 50], "follows": {"joint": "baby-arm", "deg": 0.5}},
            },
            "switches": {"eyes-closed": {"show": ["shut"], "hide": ["open"]}, "mouth-open": {"show": ["laugh"]}},
            "raise": {"baby-arm": {"deg": 90}},
            "fallen": {"turn": 180, "pose": {"baby-arm": {"deg": -75}}},
        }))
        .unwrap()
    }

    fn css(name: &str, plan: Value) -> Result<String> {
        let (form, plan, seen) = (form(), Plan::read(&plan)?, HashMap::from([("open".into(), "0.8".into())]));
        Animator { form: &form, name: "baby", movement: movement(name)?, plan: &plan, seen: &seen }.css(None)
    }

    #[test]
    fn nothing_goes_further_than_it_can() {
        let plan = json!({"length": 4, "joints": {"arm": {"keys": [{"t": 0}, {"t": "2", "deg": 80}]}}});
        assert_eq!(
            css("idle", plan).unwrap(),
            "#baby-arm{transform-origin:20px 50px;animation:idle-0 4s ease-in-out infinite}\
             #baby-hand{transform-origin:10px 50px;animation:idle-1 4s ease-in-out infinite}\
             @keyframes idle-0{0.00%{transform:translate(0.0px,0.0px) rotate(0.0deg)}\
             50.00%{transform:translate(0.0px,0.0px) rotate(10.0deg)}\
             100.00%{transform:translate(0.0px,0.0px) rotate(0.0deg)}}\
             @keyframes idle-1{0.00%{transform:translate(0.0px,0.0px) rotate(0.0deg)}\
             50.00%{transform:translate(0.0px,0.0px) rotate(5.0deg)}\
             100.00%{transform:translate(0.0px,0.0px) rotate(0.0deg)}}"
        );
    }

    #[test]
    fn it_keeps_its_arm_up_while_it_needs_you() {
        let up = css(
            "needs-you",
            json!({"hold": {"arm": {"deg": 5}}, "joints": {"arm": {"keys": [{"t": 1, "deg": 0}]}}}),
        );
        assert!(up.unwrap().contains("rotate(76.0deg)"), "at most 14 degrees lower");
        assert!(css("needs-you", json!({})).is_err());
    }

    #[test]
    fn who_celebrates_has_to_laugh() {
        assert!(css("celebrating", json!({"length": 2.4})).is_err());
        let laughs = json!({"length": 4.8, "switches": {"mouth-open": [{"t": 2.4, "value": 1}, {"t": 3.6, "value": 0}]}});
        let laughs = css("celebrating", laughs).unwrap();
        assert!(laughs.contains("#laugh{animation:celebrating-0 2.4s linear infinite}"), "{laughs}");
        assert!(laughs.contains("50.00%{opacity:1}"), "a plan that's too long gets quicker: {laughs}");
    }

    #[test]
    fn who_sleeps_has_closed_eyes() {
        let css = css("sleeping", json!({"length": 5})).unwrap();
        assert!(css.contains("0.00%{opacity:1}100.00%{opacity:1}"));
        assert!(css.contains("rotate(8.0deg)") && css.contains("rotate(4.0deg)"), "{css}");
    }

    #[test]
    fn who_is_stuck_lies_on_its_back() {
        let css =
            css("stuck", json!({"length": 4, "joints": {"all": {"keys": [{"t": 1, "dy": -40}]}}})).unwrap();
        assert!(css.starts_with("#baby{transform-origin:50px 50px;"), "{css}");
        assert!(css.contains("rotate(180.7deg) scale(1.05,0.9)") && !css.contains("-40.0px"), "{css}");
    }
}
