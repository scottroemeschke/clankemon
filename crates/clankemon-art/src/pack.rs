//! All clankemon that are drawn: what each one is, and its movements.

use std::{
    collections::{BTreeMap, HashMap},
    io::{Cursor, Read as _},
    sync::{LazyLock, Mutex},
};

use anyhow::{Context as _, Result};
use clankemon_core::{Category, Kind, Rarity};
use clankemon_svg::Drawing;
use serde::Deserialize;
use zip::ZipArchive;

/// Where the ground is, in the units of the drawings.
pub const GROUND: f32 = 445.0;

static FILES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/clankemon.zip"));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    Baby,
    Grown,
    Last,
}

impl Form {
    pub const ALL: [Self; 3] = [Self::Baby, Self::Grown, Self::Last];

    pub fn file(self) -> &'static str {
        match self {
            Self::Baby => "baby",
            Self::Grown => "grown",
            Self::Last => "last",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Move {
    Idle,
    Working,
    NeedsYou,
    /// It has fallen over, because an agent can't go on.
    Stuck,
    Celebrating,
    Sleeping,
    /// Nobody does it anymore: a clankemon doesn't talk, so it goes on with what it does. Older ones still have it, and
    /// `--does talks` shows it.
    Talking,
}

impl Move {
    pub const ALL: [Self; 7] = [
        Self::Idle,
        Self::Working,
        Self::NeedsYou,
        Self::Stuck,
        Self::Celebrating,
        Self::Sleeping,
        Self::Talking,
    ];

    /// How its file is called, and the movement in a terminal.
    pub fn file(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Working => "working",
            Self::NeedsYou => "needs-you",
            Self::Stuck => "stuck",
            Self::Talking => "talking",
            Self::Celebrating => "celebrating",
            Self::Sleeping => "sleeping",
        }
    }

    /// It plays once, and then it's over.
    pub fn is_short(self) -> bool {
        self == Self::Celebrating
    }
}

/// All drawings. There's only one, because it's a part of the program.
pub struct Pack {
    zip: Mutex<ZipArchive<Cursor<&'static [u8]>>>,
    names: HashMap<String, usize>,
}

static PACK: LazyLock<Pack> = LazyLock::new(|| {
    let zip = ZipArchive::new(Cursor::new(FILES)).expect("our own build made this file");
    let names = (0..zip.len()).filter_map(|i| Some((zip.name_for_index(i)?.ok()?.into_owned(), i))).collect();
    Pack { zip: Mutex::new(zip), names }
});

/// What `about.toml` says. The rest of it is for whoever reads or changes it.
#[derive(Deserialize)]
struct About {
    /// Without one, it's "Baby" and the name of the grown-up. Ask [`About::names`].
    baby_name: Option<String>,
    name: String,
    last_name: String,
    #[serde(default)]
    place: String,
    #[serde(default = "in_the_end")]
    order: u32,
    what: String,
    animals: String,
    element: String,
    tone: String,
    size: String,
    #[serde(default)]
    hints: Vec<String>,
    /// It has the better drawing and movements.
    #[serde(default)]
    refined: bool,
}

/// What a baby is called before its name, until it has one of its own: Baby Lugger.
pub const BABY: &str = "Baby ";

impl About {
    /// As a baby, grown up, and in its last form.
    fn names(&self) -> [String; 3] {
        let baby = self.baby_name.clone().unwrap_or_else(|| format!("{BABY}{}", self.name));
        [baby, self.name.clone(), self.last_name.clone()]
    }
}

fn in_the_end() -> u32 {
    100
}

impl Pack {
    pub fn get() -> &'static Self {
        &PACK
    }

    pub(crate) fn read(&self, name: &str) -> Result<String> {
        let index = *self.names.get(name).with_context(|| format!("there's no {name}"))?;
        let mut text = String::new();
        self.zip.lock().unwrap().by_index(index)?.read_to_string(&mut text)?;
        Ok(text)
    }

    /// The kinds that are drawn, in the order of the book. They belong to these categories.
    pub fn kinds(&self, categories: &[Category]) -> Result<Vec<Kind>> {
        let mut kinds = Vec::new();
        let ids = self.names.keys().filter_map(|name| name.strip_suffix("/about.toml"));
        // Children aren't kinds: `a+b` comes from both of its parents.
        for id in ids.filter(|id| !id.contains('+')) {
            let about: About = toml::from_str(&self.read(&format!("{id}/about.toml"))?)
                .with_context(|| format!("{id}/about.toml has a mistake"))?;
            kinds.push((about.order, kind(id, about, categories).with_context(|| format!("{id} is wrong"))?));
        }
        kinds.sort_by(|(a, x), (b, y)| (a, &x.id).cmp(&(b, &y.id)));
        Ok(kinds.into_iter().map(|(_, kind)| kind).collect())
    }

    /// Everybody who's drawn, also the children, in the order of their ids.
    pub fn ids(&self) -> Vec<&str> {
        let mut ids: Vec<_> = self.names.keys().filter_map(|name| name.strip_suffix("/about.toml")).collect();
        ids.sort_unstable();
        ids
    }

    /// What somebody is called as a baby, grown up, and in its last form. Also for children, such as `clay+tugg`.
    /// `None` if it isn't drawn yet.
    pub fn names(&self, id: &str) -> Option<[String; 3]> {
        Some(self.about(id)?.names())
    }

    /// What each child's egg says, by its id. Children without their own hints aren't in it.
    pub fn child_hints(&self) -> BTreeMap<String, Vec<String>> {
        let ids = self.names.keys().filter_map(|name| name.strip_suffix("/about.toml"));
        ids.filter(|id| id.contains('+'))
            .filter_map(|id| Some((id.to_string(), self.about(id)?.hints)))
            .filter(|(_, hints)| !hints.is_empty())
            .collect()
    }

    /// What somebody is made of, such as "Mended china". Also for children.
    pub fn element(&self, id: &str) -> Option<String> {
        Some(self.about(id)?.element)
    }

    /// Where it comes in a list: the starters first.
    pub fn order(&self, id: &str) -> Option<u32> {
        Some(self.about(id)?.order)
    }

    /// What it is, which animals, and what it's made of, in one text. Also for children.
    pub fn words(&self, id: &str) -> Option<String> {
        let about = self.about(id)?;
        Some(format!("{}. {}. {}", about.what, about.animals, about.element))
    }

    fn about(&self, id: &str) -> Option<About> {
        toml::from_str(&self.read(&format!("{id}/about.toml")).ok()?).ok()
    }

    /// Whether somebody is drawn at all.
    pub fn has(&self, id: &str) -> bool {
        Form::ALL.iter().all(|form| self.names.contains_key(&format!("{id}/{}.svg", form.file())))
    }

    /// The part of the sheet that one form needs: left, top, width and height. All forms stand on the same
    /// ground, at [`GROUND`].
    pub fn frame(&self, id: &str, form: Form) -> Result<[f32; 4]> {
        let svg = self.read(&format!("{id}/{}.svg", form.file()))?;
        let numbers = svg.split_once("viewBox=\"").and_then(|(_, rest)| rest.split_once('"'));
        let numbers = numbers.context("the drawing has no viewBox")?.0.split_whitespace();
        let numbers: Vec<f32> = numbers.map(str::parse).collect::<Result<_, _>>()?;
        numbers.try_into().map_err(|_| anyhow::anyhow!("a viewBox has four numbers"))
    }

    /// One form while it does something. Babies can't do everything yet, so they just sit there instead.
    pub fn drawing(&self, id: &str, form: Form, does: Move) -> Result<Drawing> {
        Drawing::parse(&self.svg(id, form, does)?)
    }

    pub fn svg(&self, id: &str, form: Form, does: Move) -> Result<String> {
        let form = form.file();
        let drawing = self.read(&format!("{id}/{form}.svg"))?;
        let style = self
            .read(&format!("{id}/{form}-{}.css", does.file()))
            .or_else(|_| self.read(&format!("{id}/{form}-idle.css")))?;
        let end = drawing.rfind("</svg>").context("the drawing has no end")?;
        Ok(format!("{}<style>{style}</style></svg>", &drawing[..end]))
    }
}

fn kind(id: &str, about: About, categories: &[Category]) -> Result<Kind> {
    let (place, is_rare) = match about.place.strip_suffix(", the rare one") {
        Some(place) => (place, true),
        None => (about.place.as_str(), false),
    };
    let is_starter = place == "A starter";
    let category = categories.iter().find(|c| c.name == place).map(|c| c.id.clone());
    if !is_starter && category.is_none() {
        anyhow::bail!("there's no category `{place}`");
    }
    let rarity = match (is_starter, is_rare) {
        (true, _) => Rarity::Starter,
        (_, true) => Rarity::Rare,
        _ => Rarity::Common,
    };
    let tones = about.tone.split(',').filter_map(tone).collect();
    let [baby_name, name, last_name] = about.names();
    Ok(Kind {
        id: id.into(),
        baby_name,
        name,
        last_name,
        category,
        rarity,
        what: about.what,
        animals: about.animals,
        element: about.element,
        tones,
        cm: number_before(&about.size, "cm").context("its size has no cm")?,
        // Some weigh nothing at all, because they float.
        kg: number_before(&about.size, "kg")
            .or_else(|| number_before(&about.size, "g").map(|g| g / 1000.0))
            .unwrap_or(0.0),
        hints: about.hints,
        is_refined: about.refined,
    })
}

/// The `musical` in "a bit musical".
fn tone(text: &str) -> Option<String> {
    let mut words = text.split_whitespace().filter(|w| !["a", "bit", "and"].contains(w));
    words.next().map(str::to_lowercase)
}

/// The 40 in "Medium: about 40 cm, 5 kg".
fn number_before(text: &str, unit: &str) -> Option<f32> {
    let words: Vec<_> = text.split([' ', ',']).filter(|w| !w.is_empty()).collect();
    let at = words.iter().position(|w| *w == unit)?;
    words.get(at.checked_sub(1)?)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn categories() -> Vec<Category> {
        #[derive(Deserialize)]
        struct File {
            category: Vec<Category>,
        }
        let file = include_str!("../../clankemon-core/data/categories.toml");
        toml::from_str::<File>(file).unwrap().category
    }

    #[test]
    fn a_baby_without_a_name_of_its_own_is_called_after_the_grown_up() {
        let names = |baby: &str| {
            let rest = "name = 'Lugger'\nlast_name = 'Luggernaut'\nwhat = ''\nanimals = ''\nelement = ''\ntone = ''\nsize = ''";
            toml::from_str::<About>(&format!("{baby}\n{rest}")).unwrap().names()
        };
        assert_eq!(names("baby_name = 'Lugg'"), ["Lugg", "Lugger", "Luggernaut"]);
        assert_eq!(names(""), ["Baby Lugger", "Lugger", "Luggernaut"]);
    }

    #[test]
    fn everybody_has_a_number() {
        let has =
            |id: &&str| clankemon_core::Species::from(id.to_string()).number(Default::default()).is_some();
        let without: Vec<_> = Pack::get().ids().into_iter().filter(|id| !has(id)).collect();
        assert_eq!(without, [""; 0], "run `cargo run -p clankemon-tools -- numbers`");
    }

    #[test]
    fn every_clankemon_has_all_its_facts() {
        let kinds = Pack::get().kinds(&categories()).unwrap();
        assert!(kinds.len() >= 78, "only {}", kinds.len());
        assert_eq!(kinds.iter().filter(|k| k.rarity == Rarity::Starter).count(), 3);
        for k in &kinds {
            let same = |other: &&Kind| k.category.is_some() && other.category == k.category;
            let same: Vec<_> = kinds.iter().filter(same).collect();
            // Four each, and two that would fit anywhere had to go somewhere.
            assert!(same.len() <= 5, "{} is one of {} in its category", k.id, same.len());
            let alike = same.iter().filter(|other| other.rarity == k.rarity).count();
            assert!(alike <= 3, "{} is the fourth one like it in its category", k.id);
            assert!(
                !k.tones.is_empty() && k.tones.iter().all(|t| !t.contains(' ')),
                "{}: {:?}",
                k.id,
                k.tones
            );
        }
    }

    #[test]
    fn everybody_has_a_dream() {
        let ids = Pack::get().ids();
        let without: Vec<_> = ids.iter().filter(|id| clankemon_core::Dream::of(id).is_none()).collect();
        assert!(without.is_empty(), "write one in clankemon-core/data/dreams.toml for {without:?}");
    }

    #[test]
    fn every_movement_can_be_played() {
        let pack = Pack::get();
        let ids = pack.ids();
        assert!(ids.iter().any(|id| id.contains('+')), "children move too");
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(4, Into::into) {
                scope.spawn(|| {
                    while let Some(&id) = ids.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        for form in Form::ALL {
                            for does in Move::ALL {
                                let drawing = pack.drawing(id, form, does).unwrap();
                                let warnings = drawing.warnings();
                                assert!(warnings.is_empty(), "{id} {form:?} {does:?}: {warnings:?}");
                                assert!(drawing.moving() > 0, "{id} {form:?} {does:?} doesn't move");
                            }
                        }
                    }
                });
            }
        });
    }
}
