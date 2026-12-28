//! What `rig.json` says about a drawing: which parts can move, how far, and how it lies when it sleeps.

use std::{collections::BTreeMap, fmt, fs, path::Path};

use anyhow::{Context as _, Result};
use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::{Map, Value};

pub const FORMS: [&str; 3] = ["baby", "grown", "last"];

/// What a joint can do. All of it is as a drawing says it: `Dy` goes down, and `Deg` turns with the clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    Dx,
    Dy,
    Deg,
    Sx,
    Sy,
}

impl Axis {
    pub const ALL: [Self; 5] = [Self::Dx, Self::Dy, Self::Deg, Self::Sx, Self::Sy];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dx => "dx",
            Self::Dy => "dy",
            Self::Deg => "deg",
            Self::Sx => "sx",
            Self::Sy => "sy",
        }
    }

    /// Its value when nothing moves.
    pub fn rest(self) -> f64 {
        match self {
            Self::Sx | Self::Sy => 1.0,
            _ => 0.0,
        }
    }
}

impl fmt::Display for Axis {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Where one joint is. What isn't in here is as usual.
pub type Pose = BTreeMap<Axis, f64>;
/// Where each joint is.
pub type Poses = IndexMap<String, Pose>;

/// The value, or the usual one.
pub fn of(pose: &Pose, axis: Axis) -> f64 {
    pose.get(&axis).copied().unwrap_or(axis.rest())
}

/// Takes only what a joint can have, from an object that can also have something else.
pub fn loose(object: &Map<String, Value>) -> Pose {
    Axis::ALL.into_iter().filter_map(|axis| Some((axis, number(object.get(axis.name())?)?))).collect()
}

/// AI models also write numbers as text.
pub fn number(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_str()?.trim().parse().ok()).filter(|number: &f64| number.is_finite())
}

/// For the model and for `rig.json`: whole numbers without a point.
pub fn as_json(pose: &Pose) -> Value {
    let short = |x: f64| if x.fract() == 0.0 { Value::from(x as i64) } else { Value::from(x) };
    pose.iter().map(|(axis, x)| (axis.name().to_owned(), short(*x))).collect::<Map<_, _>>().into()
}

pub fn all_as_json<'a>(poses: impl IntoIterator<Item = (&'a str, &'a Pose)>) -> Value {
    poses.into_iter().map(|(name, pose)| (name.to_owned(), as_json(pose))).collect::<Map<_, _>>().into()
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rig {
    pub about: String,
    pub forms: IndexMap<String, Form>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Form {
    pub about: String,
    /// Left, top, width and height of the picture, in the units of the sheet.
    #[serde(rename = "box")]
    pub frame: [f64; 4],
    pub joints: IndexMap<String, Joint>,
    #[serde(default)]
    pub switches: IndexMap<String, Switch>,
    /// For a movement, what it does.
    #[serde(default)]
    pub ideas: IndexMap<String, String>,
    /// What it lifts when it needs you.
    #[serde(default)]
    pub raise: Poses,
    /// How it lies when it's stuck. Without this, we work it out.
    pub fallen: Option<Fallen>,
    /// More switches that are on while it sleeps.
    #[serde(default)]
    pub asleep: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Joint {
    #[serde(default)]
    pub what: String,
    /// The groups that it moves. Without this, it's the one with its name.
    #[serde(default)]
    ids: Vec<String>,
    pub at: [f64; 2],
    #[serde(default)]
    pub range: BTreeMap<Axis, [f64; 2]>,
    #[serde(default)]
    pub sleep: Pose,
    pub follows: Option<Follows>,
}

/// It moves by itself with another one.
#[derive(Debug, Clone, Deserialize)]
pub struct Follows {
    pub joint: String,
    #[serde(flatten)]
    factors: BTreeMap<Axis, Factor>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Factor {
    /// As much of the same.
    Same(f64),
    /// From what the other one does, such as less height when it turns.
    From(BTreeMap<Axis, f64>),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Switch {
    pub what: Option<String>,
    #[serde(default)]
    pub show: Vec<String>,
    #[serde(default)]
    pub hide: Vec<String>,
    /// The movements in which its eyes may stay shut for long.
    #[serde(default)]
    pub long: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Fallen {
    /// In degrees. 180 is on its back.
    pub turn: f64,
    pub pose: Poses,
}

impl Rig {
    pub fn of(folder: &Path) -> Result<Self> {
        let file = folder.join("rig.json");
        let text = fs::read_to_string(&file).with_context(|| format!("{}", file.display()))?;
        serde_json::from_str(&text).with_context(|| format!("{}", file.display()))
    }

    pub fn form(&self, form: &str) -> Result<&Form> {
        self.forms.get(form).with_context(|| format!("there's no {form} in rig.json"))
    }
}

impl Form {
    pub fn size(&self) -> [f64; 2] {
        [self.frame[2], self.frame[3]]
    }

    pub fn groups<'a>(&'a self, name: &'a str) -> Vec<&'a str> {
        match self.joints.get(name) {
            Some(joint) if !joint.ids.is_empty() => joint.ids.iter().map(String::as_str).collect(),
            _ => vec![name],
        }
    }

    pub fn asleep_switches(&self) -> Vec<&str> {
        ["eyes-closed"].into_iter().chain(self.asleep.iter().map(String::as_str)).collect()
    }

    pub fn asleep_pose(&self) -> Poses {
        let sleeps = self.joints.iter().filter(|(_, joint)| !joint.sleep.is_empty());
        sleeps.map(|(name, joint)| (name.clone(), joint.sleep.clone())).collect()
    }

    /// Also those that move by themselves with one of these.
    pub fn with_followers(&self, poses: &Poses) -> Poses {
        let mut all = poses.clone();
        for (name, joint) in &self.joints {
            let Some(follows) = &joint.follows else { continue };
            let Some(leader) = poses.get(&follows.joint) else { continue };
            let mut pose = follows.follow(leader);
            pose.extend(poses.get(name).into_iter().flatten());
            all.insert(name.clone(), pose);
        }
        all
    }

    /// How far a joint may go. The limb that asks for you may go further up there, and when it celebrates.
    pub fn ranges(&self, name: &str, movement: &str) -> BTreeMap<Axis, [f64; 2]> {
        let mut all = self.joints[name].range.clone();
        // Some of the oldest ones were made to spin. Nothing does that anymore.
        if let Some([low, high]) = all.get_mut(&Axis::Deg)
            && *high - *low > MOST_TURN
        {
            (*low, *high) = (low.max(-40.0), high.min(40.0));
        }
        let mut reach = |pose: Option<&Pose>| {
            for (axis, x) in pose.into_iter().flatten() {
                let [low, high] = all.entry(*axis).or_insert([axis.rest(); 2]);
                (*low, *high) = (low.min(*x), high.max(*x));
            }
        };
        if ["needs-you", "celebrating", "stuck"].contains(&movement) {
            reach(self.raise.get(name));
        }
        // How it lies there is already decided, so what twitches can reach that, too.
        if movement == "stuck" {
            reach(self.fallen.as_ref().and_then(|fallen| fallen.pose.get(name)));
        }
        all
    }
}

/// In degrees.
pub const MOST_TURN: f64 = 165.0;

impl Follows {
    pub fn follow(&self, leader: &Pose) -> Pose {
        let change = |axis: Axis| of(leader, axis) - axis.rest();
        let each = |(axis, factor): (&Axis, &Factor)| {
            let sum = match factor {
                Factor::Same(much) => much * change(*axis),
                Factor::From(all) => all.iter().map(|(from, much)| much * change(*from)).sum(),
            };
            (*axis, axis.rest() + sum)
        };
        self.factors.iter().map(each).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> Form {
        serde_json::from_str(
            r#"{"about": "", "box": [0, 0, 10, 10], "raise": {"arm": {"deg": 90}}, "joints": {
                "arm": {"at": [1, 1], "range": {"deg": [-10, 20]}, "sleep": {"dy": 4}},
                "hand": {"at": [2, 2], "ids": ["a", "b"], "follows": {"joint": "arm", "deg": 0.5, "sy": {"dy": 0.1}}}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn who_follows_moves_along() {
        let all = form().with_followers(&form().asleep_pose());
        assert_eq!(all["hand"], Pose::from([(Axis::Deg, 0.0), (Axis::Sy, 1.4)]));
        assert_eq!(form().groups("hand"), ["a", "b"]);
        assert_eq!(form().groups("arm"), ["arm"]);
    }

    #[test]
    fn a_limb_only_goes_far_up_when_it_should() {
        assert_eq!(form().ranges("arm", "idle")[&Axis::Deg], [-10.0, 20.0]);
        assert_eq!(form().ranges("arm", "needs-you")[&Axis::Deg], [-10.0, 90.0]);
    }

    #[test]
    fn a_wrong_name_is_said() {
        let wrong = r#"{"at": [1, 1], "range": {"rot": [-10, 20]}}"#;
        assert!(serde_json::from_str::<Joint>(wrong).unwrap_err().to_string().contains("rot"));
    }
}
