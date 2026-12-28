//! What a recipe says, and how each form comes from it.

use anyhow::{Context as _, Result, ensure};
use serde::Deserialize;
use toml::Table;

use crate::{Form, points::Points, synth};

/// The numbers that make a baby, a last form or a holo.
const RULES: &str = include_str!("../rules.toml");

/// It describes the grown-up. `rules.toml` makes the other forms from it, and `[baby]`, `[grown]`, `[last]` or `[holo]`
/// change single numbers of the rule.
///
/// What each line means:
///
/// ```toml
/// length = 0.8              # seconds, for the grown-up
/// seed = 1                  # for the noise and the grains
/// levels = 15               # steps of the volume, like an old sound chip. 0 is smooth
/// echo = [0.12, 0.3]        # seconds and strength of one echo
///
/// [[voice]]                 # the first voice is the core: the baby keeps it, the last form doubles it
/// wave = "pulse"            # pulse, saw, tri (in 16 steps), sine, noise, or metal (noise that repeats)
/// at = [0.0, 1.0]           # when it plays, as shares of the length
/// pitch = [[0, 110], [1, 65]]   # Hz or a note like "A3". For noise, how fast it's clocked
/// glide = false             # the pitch jumps from point to point
/// duty = 0.25               # of a pulse. A list of points jumps, and never glides
/// vol = [[0, 0], [0.1, 1], [1, 0]]
/// gain = 0.5
/// notes = [[0, "E3"], [0.5, "B2"]]   # instead of pitch: a tune. Each note starts `vol` again, and 0 is a rest
/// bend = [[0, -5], [0.3, 0]]     # semitones inside each note, for a yip
/// line = "E3*2 G3 - E3 B2*3"     # the same as notes, written in steps: `*2` lasts two, `-` is a rest
/// only = "last"                  # a voice that only this form has, such as a bass
/// vib = [6, 0.3]            # vibrato: times per second, and semitones
/// trem = [25, 0.6]          # the same for the volume: a purr, a rolled r
/// arp = [0, 7, 12]          # semitones that it runs through, `arp_rate` times per second
/// filter = "low"            # low, band or high, with `cut` (Hz, points) and `q`
/// grain = [40, 8]           # random short bursts: how many per second, and milliseconds each
/// ```
///
/// `pitch`, `duty`, `vol`, `bend` and `cut` are a number, or a list of points `[when, value]` with `when` from 0 to 1.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Recipe {
    pub(crate) length: f64,
    pub(crate) seed: u32,
    pub(crate) levels: f64,
    pub(crate) echo: [f64; 2],
    pub(crate) voice: Vec<Voice>,
    baby: Table,
    grown: Table,
    last: Table,
    holo: Table,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Voice {
    pub wave: Wave,
    pub at: [f64; 2],
    pub pitch: Points,
    pub glide: bool,
    pub duty: Points,
    pub vol: Points,
    pub gain: f64,
    pub notes: Option<Points>,
    pub bend: Points,
    line: Option<String>,
    only: Option<Form>,
    pub vib: [f64; 2],
    pub trem: [f64; 2],
    pub arp: Vec<f64>,
    pub arp_rate: f64,
    pub filter: Filter,
    pub cut: Option<Points>,
    pub q: f64,
    pub grain: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Wave {
    Pulse,
    Saw,
    /// In 16 steps, like an old sound chip.
    Tri,
    Sine,
    Noise,
    /// Noise that repeats, so it buzzes.
    Metal,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Filter {
    Low,
    Band,
    High,
}

/// What each number does is in `rules.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    length: f64,
    pitch: f64,
    voices: f64,
    round: f64,
    vib: [f64; 2],
    bright: f64,
    noise: f64,
    layers: f64,
    fifth: f64,
    echo: Option<[f64; 2]>,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            length: 0.8,
            seed: 1,
            levels: 15.0,
            echo: [0.0; 2],
            voice: Vec::new(),
            baby: Table::new(),
            grown: Table::new(),
            last: Table::new(),
            holo: Table::new(),
        }
    }
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            wave: Wave::Pulse,
            at: [0.0, 1.0],
            pitch: 440.0.into(),
            glide: true,
            duty: 0.5.into(),
            vol: [(0.0, 0.0), (0.05, 1.0), (0.8, 0.8), (1.0, 0.0)].into(),
            gain: 1.0,
            notes: None,
            bend: 0.0.into(),
            line: None,
            only: None,
            vib: [0.0; 2],
            trem: [0.0; 2],
            arp: Vec::new(),
            arp_rate: 30.0,
            filter: Filter::Low,
            cut: None,
            q: 1.5,
            grain: [0.0; 2],
        }
    }
}

impl Wave {
    pub fn is_noisy(self) -> bool {
        matches!(self, Self::Noise | Self::Metal)
    }
}

impl Voice {
    /// The same voice at another pitch.
    fn tuned(&self, factor: f64) -> Self {
        Self {
            pitch: self.pitch.map(|hz| hz * factor),
            notes: self.notes.as_ref().map(|notes| notes.map(|hz| hz * factor)),
            ..self.clone()
        }
    }
}

impl Recipe {
    pub fn read(text: &str) -> Result<Self> {
        let mut recipe: Self = toml::from_str(text)?;
        ensure!(!recipe.voice.is_empty(), "a recipe needs a voice");
        for voice in &mut recipe.voice {
            if let Some(line) = &voice.line {
                voice.notes = Some(Points::from_line(line)?);
            }
        }
        Ok(recipe)
    }

    /// What a sound card plays, at [`RATE`](crate::RATE).
    pub fn samples(&self, form: Form, holo: bool) -> Result<Vec<i16>> {
        Ok(synth::samples(&self.derive(form, holo)?))
    }

    /// Seconds, for the grown-up.
    pub fn length(&self) -> f64 {
        self.length
    }

    /// How many voices all forms share.
    pub fn voices(&self) -> usize {
        self.voice.iter().filter(|voice| voice.only.is_none()).count()
    }

    /// Each voice of the grown-up by itself: the name of its wave, and its samples.
    pub fn layers(&self) -> Result<Vec<(String, Vec<f64>)>> {
        let grown = self.derive(Form::Grown, false)?;
        let names = grown.voice.iter().map(|voice| format!("{:?}", voice.wave).to_lowercase());
        Ok(names.zip(synth::layers(&grown)).collect())
    }

    /// The tunes of the grown-up that are written as a `line`: when each note starts, from 0 to 1, and its pitch in Hz.
    pub fn lines(&self) -> Result<Vec<Vec<(f64, f64)>>> {
        let grown = self.derive(Form::Grown, false)?;
        let written = grown.voice.iter().filter(|voice| voice.line.is_some() && !voice.wave.is_noisy());
        Ok(written.filter_map(|voice| Some(voice.notes.as_ref()?.all().to_vec())).collect())
    }

    fn rule(&self, form: Form, holo: bool) -> Result<Rule> {
        let mut rules: Table = toml::from_str(RULES)?;
        let mut rule = Table::new();
        let own = match form {
            Form::Baby => ("baby", &self.baby),
            Form::Grown => ("grown", &self.grown),
            Form::Last => ("last", &self.last),
        };
        let holo = holo.then_some(("holo", &self.holo));
        for (name, own) in [("plain", &Table::new()), own].into_iter().chain(holo) {
            let shared = rules.remove(name).and_then(|rule| rule.try_into::<Table>().ok());
            rule.extend(shared.with_context(|| format!("no rule for {name}"))?);
            rule.extend(own.clone());
        }
        Ok(rule.try_into()?)
    }

    /// The recipe of one form: the grown-up's, changed by the rule.
    fn derive(&self, form: Form, holo: bool) -> Result<Self> {
        let rule = self.rule(form, holo)?;
        let mut voices = Vec::new();
        for voice in self.voice.iter().filter(|voice| voice.only.is_none_or(|only| only == form)) {
            let factor = if voice.wave.is_noisy() { rule.noise } else { 2f64.powf(rule.pitch / 12.0) };
            let mut voice = voice.tuned(factor);
            voice.duty = voice.duty.map(|duty| duty + (0.5 - duty) * rule.round);
            for wobble in [&mut voice.vib, &mut voice.trem] {
                *wobble = [wobble[0] * rule.vib[0], wobble[1] * rule.vib[1]];
            }
            voice.cut = voice.cut.map(|cut| cut.map(|hz| hz * rule.bright));
            voices.push(voice);
        }
        voices.truncate(((voices.len() as f64 * rule.voices).ceil() as usize).max(1));

        let core = voices.first().context("no voice for this form")?.clone();
        let gain = core.gain * rule.layers;
        if rule.layers > 0.0 && core.wave.is_noisy() {
            voices.push(Voice { gain: gain * 0.6, ..core.tuned(0.5) });
        } else if rule.layers > 0.0 {
            // Nobody hears an octave below a voice that's this deep.
            let under = if core.notes.as_ref().unwrap_or(&core.pitch).top() >= 110.0 { 0.5 } else { 0.993 };
            voices.push(Voice { wave: Wave::Saw, gain: gain * 0.5, ..core.tuned(under) });
            voices.push(Voice { wave: Wave::Saw, gain: gain * 0.35, ..core.tuned(1.007) });
        }
        if rule.fifth > 0.0 {
            let clear = voices.iter().filter(|voice| !voice.wave.is_noisy());
            let above: Vec<_> =
                clear.map(|voice| Voice { gain: voice.gain * rule.fifth, ..voice.tuned(1.5) }).collect();
            voices.extend(above);
        }
        Ok(Self {
            length: self.length * rule.length,
            echo: rule.echo.unwrap_or(self.echo),
            voice: voices,
            ..self.clone()
        })
    }
}
