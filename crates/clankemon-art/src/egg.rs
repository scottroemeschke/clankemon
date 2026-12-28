//! The egg of each kind, put together from seven parts. A child's egg mixes the parts of both parents.
//!
//! The drawings of the parts are in `eggs/`, and which kind has which egg is in `eggs.toml`.

mod draw;
mod motion;
mod shape;

use std::{collections::BTreeMap, fmt, str::FromStr, sync::LazyLock};

use anyhow::{Context as _, bail};
use serde::{Deserialize, Serialize};

pub use draw::{HEIGHT, WIDTH};
pub use motion::{Hatching, Motion, Strength};

/// Where the ground is in its drawing.
pub const GROUND: f32 = 240.0;

/// Seven parts. Any choice for one works with any choice for the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Egg {
    pub shape: Shape,
    pub size: Size,
    /// The shell, its pattern, and what's on it.
    pub colors: [Color; 3],
    pub pattern: Pattern,
    pub surface: Surface,
    pub extra: Extra,
    pub effect: Effect,
    /// It floats above a golden light, whatever it looks like. That's never part of the egg of a kind.
    #[serde(skip)]
    pub is_special: bool,
}

/// A list of names. Each one is also the name of its drawing.
macro_rules! names {
    ($(#[$about:meta])* $name:ident { $($choice:ident),* $(,)? }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name { $($choice),* }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$choice),*];
        }
    };
    ($(#[$about:meta])* $name:ident in $folder:literal { $($choice:ident = $file:literal),* $(,)? }) => {
        names!($(#[$about])* $name { $($choice),* });

        impl $name {
            fn art(self) -> &'static str {
                match self {
                    $(Self::$choice => include_str!(concat!("../eggs/", $folder, "/", $file, ".svg"))),*
                }
            }
        }
    };
}

names!(Shape { Egg, Tall, Round, Low, Drop, Pear, Block, Gem, Turned, Bean });

names!(Size { Tiny, Small, Medium, Big, Huge });

names!(Pattern in "patterns" {
    Plain = "plain", Bands = "bands", Ragged = "ragged", Cracks = "cracks", Dots = "dots", Spots = "spots",
    Stripes = "stripes", Swirl = "swirl", Waves = "waves", Diamonds = "diamonds", Patches = "patches",
    Split = "split", Eyes = "eyes", Stars = "stars", Pixels = "pixels", Circuit = "circuit", Flames = "flames",
    Honeycomb = "honeycomb", Web = "web", Layers = "layers", Belly = "belly", Petals = "petals", Rings = "rings",
    Aurora = "aurora", Bolt = "bolt", Shards = "shards", Hearts = "hearts", Bricks = "bricks",
});

names!(Surface in "surfaces" {
    Shell = "shell", Ice = "ice", Iron = "iron", Paper = "paper", Fur = "fur", Scales = "scales", Wood = "wood",
    Glass = "glass", Stone = "stone", Quilt = "quilt", Leather = "leather", Porcelain = "porcelain",
    Chrome = "chrome", Pearl = "pearl", Knit = "knit", Jelly = "jelly", Down = "down", Velvet = "velvet",
    Straw = "straw",
});

names!(
    /// Something on it.
    Extra in "extras" {
        Ears = "ears", RoundEars = "round-ears", LongEars = "long-ears", Spines = "spines", Horns = "horns",
        RamHorns = "ram-horns", SpiralHorn = "spiral-horn", Antlers = "antlers", Fins = "fins",
        BackFin = "back-fin", Sail = "sail", Fan = "fan", Leaves = "leaves", Crystals = "crystals",
        Feathers = "feathers", Wings = "wings", MothWings = "moth-wings", Mushrooms = "mushrooms", Cap = "cap",
        Slab = "slab", Ring = "ring", Mane = "mane", Claws = "claws", Blossoms = "blossoms", Crown = "crown",
        Flame = "flame", Tusks = "tusks", Plates = "plates", Drip = "drip", Moss = "moss", Coral = "coral",
        Antennae = "antennae", Lure = "lure", Tail = "tail", Tentacles = "tentacles", Roots = "roots",
        Shell = "shell", Ribs = "ribs", Gears = "gears", Thorns = "thorns", Steps = "steps",
        Curl = "curl", Twigs = "twigs", Battlements = "battlements", Curtain = "curtain",
    }
);

names!(Effect in "effects" {
    Sparkles = "sparkles", Stars = "stars", Sparks = "sparks", Bubbles = "bubbles", Embers = "embers",
    Snow = "snow", Notes = "notes", Leaves = "leaves", Petals = "petals", Pixels = "pixels", Drops = "drops",
    Hail = "hail", Spores = "spores", Hearts = "hearts", Moons = "moons", Nuts = "nuts", Comets = "comets",
    Clouds = "clouds", Gems = "gems", Fog = "fog", Splash = "splash", Fire = "fire", Smoke = "smoke",
    Dust = "dust", Waves = "waves", Beams = "beams",
});

impl Size {
    fn factor(self) -> f32 {
        match self {
            Self::Tiny => 0.66,
            Self::Small => 0.77,
            Self::Medium => 0.88,
            Self::Big => 0.98,
            Self::Huge => 1.08,
        }
    }
}

impl Pattern {
    /// If it's stretched to the shell. The others keep their form, so that a dot stays round.
    fn stretches(self) -> bool {
        use Pattern::*;
        matches!(
            self,
            Bands | Ragged | Stripes | Waves | Split | Flames | Layers | Belly | Aurora | Bolt | Shards
        )
    }
}

impl Surface {
    /// How strong the light on it is.
    fn gloss(self) -> f32 {
        match self {
            Self::Ice | Self::Glass | Self::Porcelain | Self::Jelly | Self::Chrome => 0.9,
            Self::Pearl | Self::Iron => 0.75,
            Self::Shell | Self::Scales | Self::Quilt | Self::Leather => 0.6,
            Self::Wood | Self::Stone => 0.35,
            Self::Paper | Self::Fur | Self::Knit | Self::Down | Self::Velvet | Self::Straw => 0.0,
        }
    }
}

impl Effect {
    fn is_on_the_ground(self) -> bool {
        matches!(self, Self::Fog | Self::Splash | Self::Fire | Self::Dust)
    }

    fn is_at_the_sides(self) -> bool {
        matches!(self, Self::Waves | Self::Beams)
    }

    fn stays_upright(self) -> bool {
        matches!(self, Self::Clouds | Self::Smoke | Self::Drops | Self::Embers | Self::Bubbles | Self::Comets)
    }
}

/// Written as `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color(pub [u8; 3]);

impl Color {
    pub(crate) fn mix(self, other: Self, part: f32) -> Self {
        let mix = |i: usize| self.0[i] as f32 + (other.0[i] as f32 - self.0[i] as f32) * part;
        Self([0, 1, 2].map(|i| mix(i).round() as u8))
    }

    /// From 0 for black to 1 for white.
    pub(crate) fn light(self) -> f32 {
        let [r, g, b] = self.0.map(|c| c as f32 / 255.0);
        0.3 * r + 0.59 * g + 0.11 * b
    }

    pub(crate) fn strength(self) -> f32 {
        let [r, g, b] = self.0.map(|c| c as f32 / 255.0);
        r.max(g).max(b) - r.min(g).min(b)
    }

    fn differs(self, other: Self) -> f32 {
        let [r, g, b] = [0, 1, 2].map(|i| (self.0[i] as f32 - other.0[i] as f32) / 255.0);
        (r * r + g * g + b * b).sqrt()
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "#{r:02x}{g:02x}{b:02x}")
    }
}

impl FromStr for Color {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> anyhow::Result<Self> {
        let digits = text.strip_prefix('#').filter(|d| d.len() == 6 && d.is_ascii());
        let Some(digits) = digits else { bail!("`{text}` isn't a color such as #ff8800") };
        let part = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).with_context(|| format!("`{text}`"));
        Ok(Self([part(0)?, part(2)?, part(4)?]))
    }
}

impl TryFrom<String> for Color {
    type Error = anyhow::Error;

    fn try_from(text: String) -> anyhow::Result<Self> {
        text.parse()
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.to_string()
    }
}

static ALL: LazyLock<BTreeMap<String, Egg>> =
    LazyLock::new(|| toml::from_str(include_str!("../eggs.toml")).expect("a test reads eggs.toml"));

impl Egg {
    /// The eggs that we chose by hand, by the id of their kind.
    pub fn all() -> &'static BTreeMap<String, Egg> {
        &ALL
    }

    /// The egg that we chose for a kind, if there's one yet.
    pub fn of(id: &str) -> Option<Self> {
        ALL.get(id).copied()
    }

    /// An egg for a kind that has none in `eggs.toml`. It's always the same one for the same id.
    pub fn for_kind(id: &str, element: &str, colors: [Color; 3]) -> Self {
        // FNV-1a, because the one in the standard library can change.
        let seed =
            id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        let mut turn = seed;
        let mut next = |count: usize| {
            turn = turn.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (turn >> 33) as usize % count
        };
        let (effects, surfaces, patterns) = fitting(element);
        let sizes = [Size::Small, Size::Medium, Size::Medium, Size::Big];
        Self {
            shape: Shape::ALL[next(Shape::ALL.len())],
            size: sizes[next(sizes.len())],
            colors,
            pattern: patterns[next(patterns.len())],
            surface: surfaces[next(surfaces.len())],
            extra: Extra::ALL[next(Extra::ALL.len())],
            effect: effects[next(effects.len())],
            is_special: false,
        }
    }

    /// A child's egg. `pick` says for each part if it's from `a`, and at least two come from each.
    pub fn mix(a: &Self, b: &Self, mut pick: impl FnMut() -> bool) -> Self {
        let mut from_a = [false; 7];
        for _ in 0..50 {
            from_a = [(); 7].map(|()| pick());
            if (2..=5).contains(&from_a.iter().filter(|a| **a).count()) {
                break;
            }
        }
        // Only when `pick` nearly always says the same.
        for i in [3, 5] {
            match from_a.iter().filter(|a| **a).count() {
                0 | 1 => from_a[i] = true,
                6 | 7 => from_a[i] = false,
                _ => {}
            }
        }
        let from = |i: usize| if from_a[i] { a } else { b };
        Self {
            shape: from(0).shape,
            size: from(1).size,
            colors: from(2).colors,
            pattern: from(3).pattern,
            surface: from(4).surface,
            extra: from(5).extra,
            effect: from(6).effect,
            is_special: false,
        }
    }

    /// The egg as an SVG that doesn't move, from 0.0 when it's new to 1.0 just before it hatches. It's
    /// 200 × 260, and stands on the ground at 100, 240.
    pub fn draw(&self, progress: f32) -> String {
        draw::build(self, progress).still()
    }

    /// The same picture with a movement for our player. It takes [`Motion::seconds`], and then starts again. Without
    /// the light of a special egg, which stays on the ground while the egg hops.
    pub fn moving(&self, progress: f32, motion: Motion) -> String {
        motion::play(&draw::build(self, progress), motion)
    }

    /// What a special egg floats above, as a picture of the same size.
    pub fn light(&self) -> Option<String> {
        let built = draw::build(self, 1.0);
        built.light.as_ref().map(|light| built.picture("", "", light))
    }
}

/// Three strong colors of a creature's drawing: the one with the most area, one that's very different, and
/// the brightest of the rest.
pub fn colors_of(drawing: &clankemon_svg::Drawing) -> [Color; 3] {
    let mut found: Vec<(Color, f32)> = Vec::new();
    let mut player = drawing.player(120);
    for pixel in player.draw(0.0).pixels().iter().filter(|p| p.alpha() == 255) {
        let color = Color([pixel.red(), pixel.green(), pixel.blue()]);
        // The outlines are nearly black in all of them.
        if color.light() < 0.16 {
            continue;
        }
        match found.iter_mut().find(|(c, _)| c.differs(color) < 0.17) {
            Some((_, area)) => *area += 1.0,
            None => found.push((color, 1.0)),
        }
    }
    let all: f32 = found.iter().map(|(_, area)| area).sum();
    let mut chosen: Vec<Color> = Vec::new();
    for by_strength in [0.6, 0.8, 2.5] {
        let worth = |(color, area): &(Color, f32)| {
            let away = chosen.iter().map(|c| c.differs(*color)).fold(1.0, f32::min);
            (area / all.max(1.0)).sqrt() * away.powf(1.5) * (0.4 + by_strength * color.strength())
        };
        let best = found.iter().max_by(|a, b| worth(a).total_cmp(&worth(b)));
        chosen.push(best.map_or(Color([200, 190, 180]), |(c, _)| *c));
    }
    [chosen[0], chosen[1], chosen[2]]
}

/// What fits an element, found by the words in its name.
fn fitting(element: &str) -> (&'static [Effect], &'static [Surface], &'static [Pattern]) {
    use {Effect as E, Pattern as P, Surface as S};
    type Fitting = (&'static [&'static str], &'static [Effect], &'static [Surface], &'static [Pattern]);
    const ALL: &[Fitting] = &[
        (
            &["ice", "snow", "hail", "frost"],
            &[E::Snow, E::Hail, E::Fog],
            &[S::Ice, S::Glass],
            &[P::Cracks, P::Shards, P::Ragged],
        ),
        (
            &["fire", "flame", "ember", "lava", "volcan"],
            &[E::Embers, E::Fire],
            &[S::Stone, S::Shell],
            &[P::Flames, P::Cracks, P::Ragged],
        ),
        (
            &["lightning", "electric", "plasma", "neon", "laser"],
            &[E::Sparks, E::Beams],
            &[S::Glass, S::Iron],
            &[P::Bolt, P::Circuit],
        ),
        (
            &["fog", "smoke", "steam", "gas"],
            &[E::Fog, E::Smoke],
            &[S::Down, S::Jelly],
            &[P::Aurora, P::Swirl],
        ),
        (
            &["cloud", "wind", "storm", "rain"],
            &[E::Clouds, E::Drops],
            &[S::Down, S::Shell],
            &[P::Swirl, P::Bolt, P::Waves],
        ),
        (
            &["wave", "sea", "whirl", "tide", "bubble", "water"],
            &[E::Splash, E::Bubbles, E::Drops],
            &[S::Scales, S::Pearl],
            &[P::Waves, P::Swirl, P::Eyes],
        ),
        (
            &["star", "comet", "solar", "moon", "aurora", "light", "dream"],
            &[E::Stars, E::Moons, E::Sparkles, E::Comets],
            &[S::Velvet, S::Pearl],
            &[P::Stars, P::Aurora, P::Rings],
        ),
        (
            &["leaves", "moss", "root", "thorn", "wood", "sap"],
            &[E::Leaves, E::Spores],
            &[S::Wood, S::Leather],
            &[P::Layers, P::Patches, P::Belly],
        ),
        (
            &["pollen", "blossom", "mushroom", "honey"],
            &[E::Petals, E::Spores],
            &[S::Velvet, S::Down],
            &[P::Petals, P::Dots, P::Honeycomb],
        ),
        (
            &["iron", "metal", "magnet", "mercury", "gold", "rust"],
            &[E::Nuts, E::Sparkles],
            &[S::Iron, S::Chrome],
            &[P::Plain, P::Bands, P::Layers],
        ),
        (
            &["glass", "crystal", "salt", "porcelain", "amber", "obsidian"],
            &[E::Gems, E::Sparkles],
            &[S::Glass, S::Porcelain],
            &[P::Shards, P::Cracks, P::Diamonds],
        ),
        (
            &["stone", "rock", "meteor", "bone", "sand"],
            &[E::Dust, E::Comets],
            &[S::Stone],
            &[P::Layers, P::Cracks, P::Ragged],
        ),
        (
            &["sound", "echo", "radio", "music"],
            &[E::Notes, E::Waves],
            &[S::Leather, S::Knit],
            &[P::Rings, P::Bands],
        ),
        (
            &["pixel", "hologram", "time"],
            &[E::Pixels, E::Sparkles],
            &[S::Glass, S::Paper],
            &[P::Pixels, P::Circuit, P::Diamonds],
        ),
    ];
    let element = element.to_lowercase();
    let found = ALL.iter().find(|(words, ..)| words.iter().any(|w| element.contains(w)));
    found.map_or((Effect::ALL, Surface::ALL, Pattern::ALL), |(_, e, s, p)| (e, s, p))
}

#[cfg(test)]
mod tests;
