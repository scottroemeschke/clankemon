//! Keeps track of what each clankemon uses, so that nothing repeats too often. It's in `docs/clankemon/motifs.json`.
//!
//! A new one is a JSON object in a file of its own:
//!
//! ```json
//! {"look": "White goose with a dandelion for a collar. Last: a giant gander with a dandelion clock on its shoulders",
//!  "animal": "goose", "idea": "dandelion", "part": "neck", "colors": ["white", "yellow"], "accent": "green",
//!  "temper": "grumpy", "pose": "upright", "last": "low charge", "baby": "sitting", "view": "front",
//!  "big": ["body covered in fluff"], "small": ["pointed leaves"], "design": 2}
//! ```
//!
//! - `look` has at most 25 words: what you'd tell somebody who can't see it. No story, no personality.
//! - `big` are the one to three big moves that you notice first, most of all in the last form, such as "giant tail",
//!   "several heads", "huge horns", "fan behind it", "hulk with huge arms", "body melts into mist", "legs made of
//!   lightning". Use a word from `motifs words` if it's the same thing, so that it gets counted, and better: do
//!   something new.
//! - `small` are the little style things: marks, tufts, cracks, drips, cheeks, glowing edges, see-through ends, and so
//!   on.
//! - `"second": "<id>"` allows the same animal as that one.

use std::{
    cmp::Reverse,
    collections::BTreeSet,
    fs::{self, File},
    path::Path,
    slice,
};

use anyhow::{Context as _, Result, bail, ensure};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize as _};
use serde_json::{Map, Serializer, Value, ser::PrettyFormatter};

use crate::project;

/// What gets counted.
struct Kind {
    key: &'static str,
    label: &'static str,
    /// How much of the collection may share one word: a fixed number, and a share of all.
    room: (usize, f64),
    /// Only these are fine, with commas between them. With none, everything is.
    words: &'static str,
    of: fn(&Motif) -> &[String],
}

impl Kind {
    fn most(&self, total: usize) -> usize {
        let (fixed, share) = self.room;
        fixed + (share * total as f64) as usize
    }

    /// How many have each word. The first one that somebody has comes first.
    fn count<'a>(&self, them: impl IntoIterator<Item = &'a Motif>) -> IndexMap<&'a str, usize> {
        let mut used = IndexMap::new();
        for word in them.into_iter().flat_map(self.of) {
            *used.entry(word.as_str()).or_default() += 1;
        }
        used
    }
}

const COLORS: &str = "\
    white, cream, gray, black, brown, sand, red, wine red, pink, coral, orange, yellow, gold, lime, green, \
    dark green, mint, turquoise, light blue, blue, navy, purple, lilac, silver";
const POSES: &str = "\
    upright, on all fours, sitting, lying, crouching, on its hind legs, low charge, leaning on its arms, \
    stretched out, hanging, curled up, floating, flying, swimming, on one leg, standing wide, looking back, \
    rearing up, digging in, coiled";

const KINDS: [Kind; 9] = [
    Kind {
        key: "part",
        label: "Where the idea is",
        room: (3, 0.08),
        words: "\
            whole body, head, face, ears, horns, mane, neck, chest, shoulders, arms, hands, back, shell, \
            belly, legs, feet, tail, wings, feathers, fur, skin, mouth, beak, trunk, teeth, fins, spikes",
        of: |it| slice::from_ref(&it.part),
    },
    Kind {
        key: "color",
        label: "Main color",
        room: (6, 0.14),
        words: COLORS,
        of: |it| it.colors.get(..1).unwrap_or_default(),
    },
    Kind {
        key: "temper",
        label: "Temper",
        room: (3, 0.08),
        words: "\
            grumpy, sleepy, cheeky, proud, shy, goofy, calm, stern, cheerful, nervous, curious, gentle, \
            wild, bored, sly, brave, dreamy, clumsy, elegant, stubborn",
        of: |it| slice::from_ref(&it.temper),
    },
    Kind {
        key: "pose",
        label: "Pose, grown up",
        room: (4, 0.14),
        words: POSES,
        of: |it| slice::from_ref(&it.pose),
    },
    Kind {
        key: "last",
        label: "Pose, last form",
        room: (4, 0.11),
        words: POSES,
        of: |it| slice::from_ref(&it.last),
    },
    Kind { key: "baby", label: "Pose, baby", room: (4, 0.14), words: POSES, of: |it| it.baby.as_slice() },
    Kind {
        key: "view",
        label: "View, grown up",
        room: (6, 0.3),
        words: "three-quarter left, side, front, three-quarter right, from above, over its shoulder",
        of: |it| it.view.as_slice(),
    },
    Kind { key: "big", label: "Big moves", room: (2, 0.015), words: "", of: |it| &it.big },
    Kind { key: "small", label: "Small things", room: (2, 0.01), words: "", of: |it| &it.small },
];

/// What a new one has to have.
const NEEDED: [&str; 12] =
    ["look", "animal", "idea", "part", "colors", "temper", "pose", "last", "baby", "view", "big", "small"];

#[derive(Deserialize)]
struct Motif {
    look: String,
    animal: String,
    idea: String,
    part: String,
    colors: Vec<String>,
    temper: String,
    pose: String,
    last: String,
    /// Old ones have neither this nor `view`.
    baby: Option<String>,
    view: Option<String>,
    big: Vec<String>,
    small: Vec<String>,
    /// Somebody decided that it may be the same animal as this one.
    second: Option<String>,
}

type Motifs = IndexMap<String, Motif>;

pub fn run(args: &[&str]) -> Result<()> {
    for line in answer(&project().join("docs/clankemon"), args)? {
        println!("{line}");
    }
    Ok(())
}

/// Does what's asked with the file in `home`, and returns the lines to print.
fn answer(home: &Path, args: &[&str]) -> Result<Vec<String>> {
    // Two that are claimed at the same moment would both be fine, and one of them would get lost.
    let lock = File::create(home.join(".motifs.lock"))?;
    lock.lock()?;
    let file = home.join("motifs.json");
    // Kept as it is, because there's more in it than what a `Motif` has.
    let mut written: Map<String, Value> =
        if file.exists() { serde_json::from_str(&fs::read_to_string(&file)?)? } else { Map::new() };
    let every = written
        .iter()
        .map(|(id, one)| Ok((id.clone(), Motif::deserialize(one).with_context(|| id.clone())?)))
        .collect::<Result<Motifs>>()?;
    Ok(match args {
        [] => too_often(&every),
        ["list"] => every.iter().map(|(id, it)| format!("{id}: {}", it.look)).collect(),
        ["words"] => words(&every),
        [what @ ("claim" | "check"), id, new] => {
            let one = fs::read_to_string(new).with_context(|| (*new).to_owned())?;
            let one = serde_json::from_str(&one).with_context(|| (*new).to_owned())?;
            let found = problems(id, &one, &every)?;
            ensure!(found.is_empty(), "No:\n- {}", found.join("\n- "));
            if *what == "check" {
                return Ok(vec!["Yes, nobody has it.".into()]);
            }
            written.insert((*id).to_owned(), one.into());
            save(&file, written)?;
            vec!["Yes, and it's written down.".into()]
        }
        ["free", id] => {
            written.remove(*id);
            save(&file, written)?;
            vec![]
        }
        _ => bail!("list, words, claim or check <id> <file>, free <id>, or nothing"),
    })
}

/// Sorted by id, and with one space for each step, so that a change is only a few lines.
fn save(file: &Path, mut written: Map<String, Value>) -> Result<()> {
    written.sort_keys();
    let mut text = Vec::new();
    written.serialize(&mut Serializer::with_formatter(&mut text, PrettyFormatter::with_indent(b" ")))?;
    text.push(b'\n');
    Ok(fs::write(file, text)?)
}

/// Everything that speaks against a new one. If it's designed again, it may be like it was.
fn problems(id: &str, one: &Map<String, Value>, every: &Motifs) -> Result<Vec<String>> {
    if let Some(key) = NEEDED.iter().find(|key| !one.contains_key(**key)) {
        return Ok(vec![format!("\"{key}\" is missing")]);
    }
    let one = Motif::deserialize(one)?;
    let wrong = wrong_words(&one);
    Ok(if wrong.is_empty() { repeats(id, &one, every) } else { wrong })
}

fn wrong_words(one: &Motif) -> Vec<String> {
    const SEE: &str = "See: cargo run -p clankemon-tools -- motifs words";
    let mut wrong = Vec::new();
    if one.look.split_whitespace().count() > 25 {
        wrong.push("\"look\" is too long: at most 25 words".into());
    }
    let one_of = |words: &str, word: &str| words.split(", ").any(|it| it == word);
    for kind in KINDS.iter().filter(|kind| kind.key != "color" && !kind.words.is_empty()) {
        for word in (kind.of)(one).iter().filter(|word| !one_of(kind.words, word)) {
            wrong.push(format!("\"{word}\" isn't one of the words for {}. {SEE}", kind.key));
        }
    }
    // All of them, and not only the main one, which is what's counted.
    for color in one.colors.iter().filter(|color| !one_of(COLORS, color)) {
        wrong.push(format!("\"{color}\" isn't one of the colors. {SEE}"));
    }
    wrong
}

/// What others have already, and what too many have.
fn repeats(id: &str, one: &Motif, every: &Motifs) -> Vec<String> {
    let others: Vec<_> = every.iter().filter(|(other, _)| *other != id).collect();
    let is_same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    let mut found = Vec::new();
    for (other, it) in &others {
        // Half of an old mix doesn't look like the whole animal, so it may come once more.
        let is_mix = it.animal.contains(" and ");
        // Two of the same animal are fine when somebody decided it: they have to look entirely different.
        let is_decided = one.second.as_ref() == Some(*other);
        if !is_mix && !is_decided && is_same(&one.animal, &it.animal) {
            found.push(format!("{other} is already a {}", it.animal));
        }
    }
    for (other, it) in &others {
        if is_same(&one.idea, &it.idea) {
            found.push(format!("{other} already has the idea \"{}\"", it.idea));
        }
    }
    for kind in &KINDS {
        let used = kind.count(others.iter().map(|(_, it)| *it));
        for word in (kind.of)(one) {
            let number = used.get(word.as_str()).copied().unwrap_or_default();
            if number >= kind.most(others.len() + 1) {
                let label = kind.label.to_lowercase();
                found.push(format!("\"{word}\" ({label}) is used up: {number} have it"));
            }
        }
    }
    let colors = |it: &Motif| it.colors.iter().take(2).cloned().collect::<BTreeSet<_>>();
    for (other, it) in &others {
        let same = [
            ("part", one.part == it.part),
            ("temper", one.temper == it.temper),
            ("pose", one.pose == it.pose),
            ("last", one.last == it.last),
            ("colors", colors(one) == colors(it)),
        ];
        let same: Vec<_> = same.iter().filter(|(_, is_same)| *is_same).map(|(what, _)| *what).collect();
        if same.len() >= 3 {
            found.push(format!("too close to {other}: the same {}", same.join(", ")));
        }
    }
    found
}

/// The most used first.
fn by_number(mut used: IndexMap<&str, usize>) -> IndexMap<&str, usize> {
    used.sort_by_key(|_, number| Reverse(*number));
    used
}

fn too_often(every: &Motifs) -> Vec<String> {
    let mut lines = Vec::new();
    for kind in &KINDS {
        let most = kind.most(every.len());
        for (word, number) in
            by_number(kind.count(every.values())).iter().filter(|(_, number)| **number > most)
        {
            lines.push(format!("{}: {word}, {number} times (at most {most})", kind.label));
        }
    }
    lines
}

/// The words to choose from, and how much room each one has. For what everybody makes up, the words that are there.
fn words(every: &Motifs) -> Vec<String> {
    let mut lines = Vec::new();
    for kind in &KINDS {
        let (used, most, label) = (kind.count(every.values()), kind.most(every.len() + 1), kind.label);
        if kind.words.is_empty() {
            let once: Vec<_> =
                used.iter().filter(|(_, number)| **number == 1).map(|(word, _)| *word).collect();
            let once = once.join(", ");
            let used = by_number(used);
            let several = used.iter().filter(|(_, number)| **number > 1).map(|(word, number)| {
                let end = if *number >= most { " USED UP" } else { "" };
                format!("{word} {number}{end}")
            });
            let several = several.collect::<Vec<_>>().join(", ");
            let several = if several.is_empty() { "nothing yet" } else { &several };
            lines.push(format!("{label}, at most {most} each: {several}. Once: {once}."));
        } else {
            let left = |word: &str| most.saturating_sub(used.get(word).copied().unwrap_or_default());
            let (free, gone): (Vec<_>, Vec<_>) = kind.words.split(", ").partition(|word| left(word) > 0);
            let free: Vec<_> = free.iter().map(|word| format!("{word} ({})", left(word))).collect();
            let mut line = format!("{label}: {}.", free.join(", "));
            if !gone.is_empty() {
                line += &format!(" USED UP: {}.", gone.join(", "));
            }
            lines.push(line);
        }
    }
    let sorted = |what: fn(&Motif) -> &str| {
        let mut all: Vec<_> = every.values().map(what).collect();
        all.sort_unstable();
        all.join(", ")
    };
    lines.push(format!("Animals: {}", sorted(|it| &it.animal)));
    lines.push(format!("Ideas: {}", sorted(|it| &it.idea)));
    lines
}

#[cfg(test)]
mod tests {
    use std::{env, path::PathBuf, process};

    use serde_json::json;

    use super::*;

    fn goose() -> Value {
        json!({
            "look": "White goose with a dandelion for a collar", "animal": "goose", "idea": "dandelion",
            "part": "neck", "colors": ["white", "yellow"], "accent": "green", "temper": "grumpy", "pose": "upright",
            "last": "low charge", "baby": "sitting", "view": "front", "big": ["fluff"], "small": ["leaves"],
            "design": 2,
        })
    }

    /// The goose, with some things changed.
    fn with(changes: Value) -> Map<String, Value> {
        let Value::Object(mut one) = goose() else { unreachable!() };
        one.extend(changes.as_object().unwrap().clone());
        one
    }

    fn against(changes: Value, every: &Motifs) -> Vec<String> {
        problems("new", &with(changes), every).unwrap()
    }

    fn only_goose() -> Motifs {
        [("goosey".to_owned(), Motif::deserialize(goose()).unwrap())].into()
    }

    /// Something that shares nothing with the goose.
    fn other() -> Value {
        json!({
            "animal": "fox", "idea": "lantern", "part": "tail", "colors": ["red"], "temper": "sly",
            "pose": "sitting", "last": "coiled", "baby": "lying", "view": "side", "big": ["glows"], "small": [],
        })
    }

    #[test]
    fn a_new_one_has_to_be_complete() {
        let mut one = with(json!({}));
        one.remove("small");
        one.remove("idea");
        assert_eq!(problems("new", &one, &Motifs::new()).unwrap(), ["\"idea\" is missing"]);
    }

    #[test]
    fn only_words_from_the_list_are_fine() {
        assert!(against(json!({}), &Motifs::new()).is_empty());
        let look = "word ".repeat(26);
        let wrong =
            json!({"look": look, "baby": "asleep", "colors": ["white", "beige"], "big": ["anything"]});
        let found = against(wrong, &Motifs::new());
        assert_eq!(found.len(), 3);
        assert!(found[0].contains("at most 25 words"));
        assert!(found[1].starts_with("\"asleep\" isn't one of the words for baby."));
        assert!(found[2].starts_with("\"beige\" isn't one of the colors."));
    }

    #[test]
    fn nobody_gets_the_same_animal_or_idea() {
        let every = only_goose();
        assert!(against(other(), &every).is_empty());
        let mut same = other();
        same["animal"] = "Goose".into();
        same["idea"] = "Dandelion".into();
        let found = against(same.clone(), &every);
        assert_eq!(found, ["goosey is already a goose", "goosey already has the idea \"dandelion\""]);
        same["second"] = "goosey".into();
        assert_eq!(against(same, &every), ["goosey already has the idea \"dandelion\""]);
    }

    #[test]
    fn half_of_a_mix_may_come_again() {
        let mut every = only_goose();
        every["goosey"].animal = "goose and fox".into();
        let mut same = other();
        same["animal"] = "goose and fox".into();
        assert!(against(same, &every).is_empty());
    }

    #[test]
    fn a_word_gets_used_up() {
        let several = |number: usize| -> Motifs {
            let one = |i| (format!("it{i}"), Motif::deserialize(Value::Object(with(other()))).unwrap());
            (0..number).map(one).collect()
        };
        let glows = json!({"big": ["glows"]});
        assert!(against(glows.clone(), &several(1)).is_empty());
        assert_eq!(against(glows, &several(2)), ["\"glows\" (big moves) is used up: 2 have it"]);
        assert_eq!(too_often(&several(3))[..], ["Big moves: glows, 3 times (at most 2)"]);
    }

    #[test]
    fn three_things_in_common_are_too_close() {
        let mut near = other();
        near["pose"] = "upright".into();
        near["colors"] = json!(["yellow", "white", "red"]);
        assert!(against(near.clone(), &only_goose()).is_empty());
        near["part"] = "neck".into();
        assert_eq!(against(near, &only_goose()), ["too close to goosey: the same part, pose, colors"]);
    }

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let folder = env::temp_dir().join(format!("clankemon-motifs-{name}-{}", process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn a_claim_is_written_down_until_its_freed() {
        let home = Home::new("claim");
        let new = home.file("new.json");
        fs::write(&new, goose().to_string()).unwrap();
        let new = new.to_str().unwrap();
        let ask = |args: &[&str]| answer(&home.0, args);

        assert_eq!(ask(&["check", "goosey", new]).unwrap(), ["Yes, nobody has it."]);
        assert!(ask(&["list"]).unwrap().is_empty());
        assert_eq!(ask(&["claim", "goosey", new]).unwrap(), ["Yes, and it's written down."]);
        assert_eq!(ask(&["list"]).unwrap(), ["goosey: White goose with a dandelion for a collar"]);
        assert!(
            ask(&["claim", "other", new]).unwrap_err().to_string().starts_with("No:\n- goosey is already")
        );
        ask(&["claim", "goosey", new]).unwrap();
        assert!(ask(&["free", "goosey"]).unwrap().is_empty());
        assert_eq!(fs::read_to_string(home.file("motifs.json")).unwrap(), "{}\n");
        assert!(ask(&["claim", "goosey"]).is_err());
    }

    #[test]
    fn what_it_doesnt_know_stays_in_the_file() {
        let home = Home::new("save");
        let written = json!({"b": {"z": "é \"\u{1}\"", "a": []}, "a": {"own": 2}});
        save(&home.file("it.json"), written.as_object().unwrap().clone()).unwrap();
        assert_eq!(
            fs::read_to_string(home.file("it.json")).unwrap(),
            "{\n \"a\": {\n  \"own\": 2\n },\n \"b\": {\n  \"z\": \"é \\\"\\u0001\\\"\",\n  \"a\": []\n }\n}\n"
        );
    }
}
