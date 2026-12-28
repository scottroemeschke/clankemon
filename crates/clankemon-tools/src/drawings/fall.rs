//! How somebody lies on the floor after it fell over: as low, as wide and with as much of it on the ground as possible.

use anyhow::{Context as _, Result};
use clankemon_svg::Drawing;

use super::{
    keyframes::Lies,
    rig::{Axis, Fallen, Form, Pose, Poses},
    svg::{Element, moving, posed},
};
use crate::{everyone, text::pattern};

/// Where a drawing can be seen, and how much of its width touches the ground, from 0 to 1.
#[derive(Debug, Clone, Copy)]
struct Outline {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    touches: f32,
}

impl Outline {
    /// Of the whole movement, or only of its start.
    fn of(svg: &str, whole: bool) -> Result<Self> {
        let drawing = Drawing::parse(svg)?;
        let player = drawing.player(120);
        let moments = if whole { 8 } else { 1 };
        let mut all: Option<Self> = None;
        for i in 0..moments {
            let at = drawing.seconds() * i as f32 / moments as f32;
            let Some([left, top, right, bottom]) = player.outline(at) else { continue };
            let it = all.get_or_insert_with(|| Self {
                left,
                top,
                right,
                bottom,
                touches: player.touches_ground(at, 0.07),
            });
            (it.left, it.top) = (it.left.min(left), it.top.min(top));
            (it.right, it.bottom) = (it.right.max(right), it.bottom.max(bottom));
        }
        all.context("the drawing is empty")
    }

    fn all(svgs: &[String]) -> Result<Vec<Self>> {
        everyone::each(svgs, |svg| Self::of(svg, false)).into_iter().collect()
    }

    fn width(self) -> f64 {
        (self.right - self.left).into()
    }

    fn height(self) -> f64 {
        (self.bottom - self.top).into()
    }
}

/// The smallest of these, and where it is.
fn best(scores: impl IntoIterator<Item = f64>) -> Option<(usize, f64)> {
    scores.into_iter().enumerate().min_by(|a, b| a.1.total_cmp(&b.1))
}

/// It tries each joint in all directions, and measures.
pub fn fall_over(svg: &Element, form: &Form, name: &str) -> Result<Fallen> {
    let [x, y, width, height] = form.frame;
    let joints: Vec<_> = form
        .joints
        .iter()
        .filter(|(joint, it)| it.follows.is_none() && **joint != format!("{name}-all"))
        .map(|(joint, _)| joint.as_str())
        .collect();
    let asleep = form.asleep_switches();
    let lying = |turn: f64, poses: &Poses| {
        let middle = [x + width / 2.0, y + height / 2.0];
        posed(svg, form, poses, &asleep).grouped(format!("rotate({turn} {} {})", middle[0], middle[1])).text()
    };
    let stands = Outline::of(&svg.text(), false)?;
    let worth = |it: Outline| {
        let wide = (it.width() / stands.width()).min(1.7);
        it.height() / stands.height() - 0.8 * f64::from(it.touches) - 0.25 * wide
    };

    let mut found: Option<(f64, Fallen)> = None;
    // Upside down is the funniest. On its belly, it looks asleep, so that's only for those that can't lie any other way.
    for (turn, bonus) in [(180.0, 0.12), (90.0, 0.0), (-90.0, 0.0), (0.0, -0.8)] {
        let on_belly = turn == 0.0;
        // On its belly, it starts like asleep, and then its limbs are flung out.
        let mut poses = if on_belly { form.asleep_pose() } else { Poses::new() };
        poses.retain(|joint, _| joints.contains(&joint.as_str()));
        let mut lowest = None;
        for joint in joints.iter().cycle().take(joints.len() * 2) {
            let ways = ways(form, name, joint, on_belly);
            if ways.len() < 2 {
                continue;
            }
            let with = |way: &Pose| {
                let mut poses = poses.clone();
                poses.insert((*joint).into(), way.clone());
                poses
            };
            let tries: Vec<_> = ways.iter().map(with).collect();
            let drawn: Vec<_> = tries.iter().map(|poses| lying(turn, poses)).collect();
            let Some((at, score)) = best(Outline::all(&drawn)?.into_iter().map(worth)) else { continue };
            // Only what really helps. The rest stays as it's drawn.
            if lowest.is_none_or(|lowest| score < lowest - 0.004) {
                (poses, lowest) = (tries[at].clone(), Some(score));
            }
        }
        let more: &[f64] =
            if on_belly { &[-4.0, -2.0, 0.0, 2.0, 4.0] } else { &[-12.0, -8.0, -4.0, 0.0, 4.0, 8.0, 12.0] };
        let drawn: Vec<_> = more.iter().map(|more| lying(turn + more, &poses)).collect();
        let (at, score) = best(Outline::all(&drawn)?.into_iter().map(worth)).context("nothing was tried")?;
        if found.as_ref().is_none_or(|(before, _)| score - bonus < *before) {
            poses.retain(|_, pose| !pose.is_empty());
            let turn = (turn + more[at] + 180.0).rem_euclid(360.0) - 180.0;
            found = Some((score - bonus, Fallen { turn, pose: poses }));
        }
    }
    Ok(found.context("nothing was tried")?.1)
}

const LIMB: &str = "leg|arm|paw|hand|foot|wing|tail|(^|[^a-z])ear|fin|flipper|claw|tentacle|whisker|antenna|horn|crest|mane|\
                feather|scarf|vine|strand";

/// What this joint could do. On its belly, most of them already lie flat like asleep. Otherwise, folded legs would look
/// like a table.
fn ways(form: &Form, name: &str, joint: &str, on_belly: bool) -> Vec<Pose> {
    let part = joint.strip_prefix(name).and_then(|rest| rest.strip_prefix('-')).unwrap_or(joint);
    if pattern!("eye|pupil|iris|lid|mouth|jaw|brow").is_match(part) {
        return vec![Pose::new()];
    }
    let range = form.ranges(joint, "stuck").get(&Axis::Deg).copied();
    let mut turns = range.map(Vec::from).unwrap_or_default();
    if pattern!(LIMB).is_match(part) {
        // A limb that's just limp goes further than one that moves by itself.
        if range.is_some_and(|[low, high]| low != high) {
            turns.extend([-75.0, -45.0, 45.0, 75.0]);
        }
    } else if pattern!("head|neck").is_match(part) {
        turns.extend([-40.0, -20.0, 20.0, 40.0]);
    }
    turns.retain(|turn| *turn != 0.0);
    let sleep = Some(&form.joints[joint].sleep).filter(|sleep| on_belly && !sleep.is_empty());
    let mut ways = vec![Pose::new()];
    ways.extend(sleep.cloned());
    ways.extend(turns.iter().map(|turn| Pose::from([(Axis::Deg, *turn)])));
    if let Some(sleep) = sleep.filter(|sleep| sleep.contains_key(&Axis::Dy)) {
        ways.extend(turns.iter().map(|turn| {
            let mut pose = sleep.clone();
            pose.insert(Axis::Deg, *turn);
            pose
        }));
    }
    ways
}

/// Puts something that fell over where it normally stands, in the middle, a bit flat from the fall. Gives back how high
/// it is, compared with standing, and its style.
pub fn lie_down(
    svg: &str,
    form: &Form,
    style: impl Fn(Option<Lies>) -> Result<String>,
) -> Result<(f64, String)> {
    let (stands, lies) = (Outline::of(svg, true)?, Outline::of(&moving(svg, &style(None)?), true)?);
    let [width, height] = form.size();
    let [left, right, bottom, floor] = [lies.left, lies.right, lies.bottom, stands.bottom].map(f64::from);
    let size = ((width - 8.0) / lies.width()).min(1.0);
    let (dx, dy) =
        (-(left + right - width) / 2.0 * size, floor - height / 2.0 - (bottom - height / 2.0) * size);
    Ok((lies.height() * size / stands.height(), style(Some(Lies { dx, dy, size }))?))
}
