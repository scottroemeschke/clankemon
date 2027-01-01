//! The music: five tunes for the moment when the lights are out, one for hatching and one for growing up.
//! Somebody made them with another program, and they're in `music/` with their sound as it came and nothing else. What we cut out of each file, how
//! loud it is, and at which seconds something happens in it, is all in the tables here. The scenes take their
//! moments from these tables, so whoever swaps a file only changes its line.

use std::{
    collections::HashMap,
    io::Cursor,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use anyhow::{Context as _, Result};
use clankemon_art::{egg::Hatching, grow::Plan, summon::Throw};
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, formats::FormatOptions, io::MediaSourceStream,
    meta::MetadataOptions, probe::Hint,
};

/// What we play of one file.
pub struct Tune {
    pub name: &'static str,
    file: &'static [u8],
    /// Where our cut begins in the file, and how long it is. In seconds, like everything here.
    from: f32,
    pub lasts: f32,
    /// How long it comes in, and how long it goes out.
    fades: (f32, f32),
    /// Makes all of them equally loud for the ear. From `tools/cut.py`, in the folder that the page names.
    gain: f32,
    /// While somebody chirps, the music is quieter: from when to when in our cut.
    under_chirp: Option<(f32, f32)>,
}

macro_rules! file {
    ($name:literal) => {
        file!("music", $name)
    };
    ($folder:literal, $name:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $folder, "/", $name))
    };
}

/// A tune for the dark, and the second of our cut at which the egg is there. That's always where the bass comes
/// back after a break.
pub struct Dark {
    pub tune: Tune,
    pub egg: f32,
}

impl Dark {
    /// All five are cut to this length, so the scene is always the same.
    pub const LASTS: f32 = 9.4;

    const fn new(name: &'static str, file: &'static [u8], from: f32, gain: f32, egg: f32) -> Self {
        let tune = Tune { name, file, from, lasts: Self::LASTS, fades: (0.08, 1.5), gain, under_chirp: None };
        Self { tune, egg }
    }
}

pub static DARK: [Dark; 5] = [
    Dark::new("sax-1", file!("sax-1.mp3"), 0.69, 1.0, 4.5),
    Dark::new("sax-2", file!("sax-2.mp3"), 0.0, 0.99, 4.34),
    Dark::new("clar-1", file!("clar-1.mp3"), 0.0, 0.95, 4.44),
    Dark::new("trump-1", file!("trump-1.mp3"), 0.0, 1.11, 4.41),
    Dark::new("tromb-1", file!("tromb-1.mp3"), 0.0, 1.0, 3.83),
];

/// Which one plays for the egg with this number. Each one comes once before any comes again, in another order each
/// time, and never the same one twice in a row.
pub fn dark(egg: u64) -> &'static Dark {
    let order = |round: u64| {
        let mut order = [0, 1, 2, 3, 4];
        let mut dice = round.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66;
        for i in (1..order.len()).rev() {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            order.swap(i, (dice >> 33) as usize % (i + 1));
        }
        order
    };
    let (round, place) = (egg / 5, (egg % 5) as usize);
    let mut now = order(round);
    // A round must not begin with the one that ended the round before. Swapping the first two never changes which
    // one is last, so looking one round back is enough.
    if round > 0 && order(round - 1)[4] == now[0] {
        now.swap(0, 1);
    }
    &DARK[now[place]]
}

/// The jingle for hatching, and what happens when.
pub struct Hatch {
    pub tune: Tune,
    /// Four short chords with silence between them: somebody knocks from inside.
    knocks: [f32; 4],
    /// The band comes in.
    rocks: f32,
    /// One long chord that gets brighter, with a roll under it.
    builds: f32,
    /// The big note. The shell breaks open.
    pub hit: f32,
    /// An accent, on which the pieces of the shell land.
    lands: f32,
    /// The next accent. The baby is there.
    pub baby: f32,
    /// The band is nearly silent for a moment. The baby chirps into that.
    pub chirp: f32,
    /// Four last chords. It cheers.
    pub cheers: f32,
}

pub static HATCH: Hatch = Hatch {
    tune: Tune {
        name: "hatch",
        file: file!("hatch.mp3"),
        from: 0.0,
        lasts: 9.6,
        fades: (0.0, 0.3),
        gain: 0.91,
        under_chirp: None,
    },
    knocks: [0.22, 0.87, 1.2, 1.53],
    rocks: 1.74,
    builds: 2.62,
    hit: 3.7,
    lands: 4.34,
    baby: 4.99,
    chirp: 7.62,
    cheers: 8.47,
};

impl Hatch {
    pub fn plan(&self) -> Hatching {
        Hatching {
            knocks: self.knocks,
            rocks: self.rocks,
            trembles: self.builds,
            opens: self.hit,
            lands: self.lands,
            ends: self.baby,
        }
    }
}

/// The jingle for growing up, and what happens when.
pub struct Grow {
    pub tune: Tune,
    /// The second chord. It's completely white, swells and trembles.
    white: f32,
    /// The sound gets brighter. It shrinks.
    shrinks: f32,
    /// The third chord. Only a point is left.
    point: f32,
    /// The fourth chord. The point becomes a line, which is long at the next accent.
    line: (f32, f32),
    /// The chord from the beginning is back, higher and at its brightest. The pillar opens.
    pillar: f32,
    /// The sound swells once more. The new form falls.
    falls: f32,
    /// The big note: all highs are gone at once, and a deep boom is left. It lands.
    pub lands: f32,
    /// It has its colors, and chirps. The boom is only a rumble by then.
    pub chirp: f32,
    /// The file stops here, in the middle of the rumble, so we fade it out before.
    ends: f32,
}

pub static GROW: Grow = Grow {
    tune: Tune {
        name: "evolve",
        file: file!("evolve.mp3"),
        from: 0.0,
        lasts: 9.7,
        fades: (0.0, 0.6),
        gain: 1.22,
        under_chirp: Some((8.75, 9.7)),
    },
    white: 1.84,
    shrinks: 3.35,
    point: 3.86,
    line: (4.88, 5.22),
    pillar: 5.88,
    falls: 7.5,
    lands: 7.96,
    chirp: 8.8,
    ends: 9.9,
};

impl Grow {
    pub fn plan(&self) -> Plan {
        Plan {
            white: self.white,
            shrinks: self.shrinks,
            point: self.point,
            line: self.line.0,
            long: self.line.1,
            opens: self.pillar,
            wide: self.pillar + 0.6,
            falls: self.falls,
            lands: self.lands,
            fades: self.lands + 0.65,
            ends: self.ends,
        }
    }
}

/// How it sounds when somebody comes. These aren't music, but they need the same: they have to start with the first
/// picture, and a chirp comes on top of them. They're as loud as a chirp.
pub fn summon(throw: Throw) -> &'static Tune {
    const fn new(name: &'static str, file: &'static [u8], lasts: f32, gain: f32) -> Tune {
        Tune { name, file, from: 0.0, lasts, fades: (0.0, 0.3), gain, under_chirp: None }
    }
    static CLASSIC: Tune = new("summon-classic", file!("sounds", "classic.mp3"), 3.3, 1.06);
    static HEAVY: Tune = new("summon-heavy", file!("sounds", "heavy.mp3"), 4.6, 1.0);
    static DUD: Tune = new("summon-dud", file!("sounds", "dud.mp3"), 4.85, 1.0);
    static COMET: Tune = new("summon-comet", file!("sounds", "comet.mp3"), 3.75, 0.9);
    static GLITCH: Tune = new("summon-glitch", file!("sounds", "glitch.mp3"), 3.65, 1.4);
    static GOLD: Tune = new("summon-gold", file!("sounds", "gold.mp3"), 5.25, 0.68);
    match throw {
        Throw::Classic => &CLASSIC,
        Throw::Heavy => &HEAVY,
        Throw::Dud => &DUD,
        Throw::Comet => &COMET,
        Throw::Glitch => &GLITCH,
        Throw::Gold => &GOLD,
    }
}

/// How much later you hear a sound than we start it. Windows needs that long to open the speakers. The scenes start
/// this much later than their music. Not measured yet.
pub const LATE: f32 = 0.06;
/// How quiet the music is under a chirp, and how long it takes to get there.
const UNDER: f32 = 0.4;
const DUCKS: f32 = 0.15;

struct Sound {
    /// All channels, one after the other for each moment.
    samples: Vec<i16>,
    rate: u32,
    channels: u16,
}

/// A cut that's ready to play, one that's still being read, or one that can't be read.
enum Cut {
    Coming,
    Ready(Arc<Sound>),
    Broken,
}

static CUTS: Mutex<Option<HashMap<&'static str, Cut>>> = Mutex::new(None);

/// Reading a file takes a moment, and a scene can't wait for that in the middle. So call this before the scene:
/// the first time, it starts to read, and it says yes when the music can start at once. It also says yes when the
/// music can't be played at all, because then nobody should wait for it.
pub fn prepare(tune: &'static Tune) -> bool {
    let mut cuts = CUTS.lock().unwrap_or_else(|e| e.into_inner());
    match cuts.get_or_insert_default().get(tune.name) {
        Some(Cut::Coming) => false,
        Some(_) => true,
        None => {
            cuts.get_or_insert_default().insert(tune.name, Cut::Coming);
            let read = move || {
                let cut = tune.cut().map_or_else(
                    |error| {
                        crate::log::failed("sound", format_args!("can't play {}", tune.name), &error);
                        Cut::Broken
                    },
                    |sound| Cut::Ready(Arc::new(sound)),
                );
                CUTS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(tune.name, cut);
            };
            thread::Builder::new().name("music".into()).spawn(read).is_err()
        }
    }
}

/// It plays until this is gone.
pub struct Music(Arc<AtomicBool>);

impl Music {
    /// Starts it right now, if it's [prepared](prepare). Otherwise the scene is silent: late music would be worse.
    pub fn play(tune: &'static Tune, volume: f32) -> Option<Self> {
        if volume <= 0.0 {
            return None;
        }
        clankemon_sound::play_music(ready(tune)?, volume.min(1.0));
        Some(Self(Arc::default()))
    }
}

/// Its file, if it's [prepared](prepare).
fn ready(tune: &Tune) -> Option<Vec<u8>> {
    let cuts = CUTS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(Cut::Ready(sound)) = cuts.as_ref()?.get(tune.name) else { return None };
    Some(wav(sound))
}

/// What you hear when [somebody comes](summon). It plays until this is gone. It isn't [`Music`], because it's as loud
/// as the chirps, and goes on next to the music.
pub struct Orb(());

impl Orb {
    /// Like [`Music::play`]. The one before has to be gone already, or it ends this one.
    pub fn play(tune: &'static Tune, volume: f32) -> Option<Self> {
        if volume <= 0.0 {
            return None;
        }
        clankemon_sound::play_orb(ready(tune)?, volume.min(1.0));
        Some(Self(()))
    }
}

impl Drop for Orb {
    fn drop(&mut self) {
        clankemon_sound::stop_orb();
    }
}

/// Some music from its start, so that you hear how loud it is. The settings end it after a few seconds by dropping
/// it. The first time, it starts a moment later, because reading the file takes time.
pub fn sample(volume: f32) -> Option<Music> {
    let tune = &DARK[0].tune;
    if volume <= 0.0 {
        return None;
    }
    if prepare(tune) {
        return Music::play(tune, volume);
    }
    let music = Music(Arc::default());
    let is_over = music.0.clone();
    thread::spawn(move || {
        while !prepare(tune) {
            thread::sleep(std::time::Duration::from_millis(10));
        }
        if !is_over.load(Ordering::Relaxed) {
            // It ends when the one that we gave away is gone.
            std::mem::forget(Music::play(tune, volume));
        }
    });
    Some(music)
}

impl Drop for Music {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
        clankemon_sound::stop_music();
    }
}

impl Tune {
    /// Our cut of the file: equally loud as the others, with soft ends, and quieter under a chirp.
    fn cut(&self) -> Result<Sound> {
        let mut sound = read(self.file)?;
        let (channels, rate) = (usize::from(sound.channels), sound.rate as f32);
        let moments = |seconds: f32| (seconds * rate) as usize;
        let from = (moments(self.from) * channels).min(sound.samples.len());
        sound.samples.drain(..from);
        sound.samples.truncate(moments(self.lasts) * channels);
        anyhow::ensure!(!sound.samples.is_empty(), "it's shorter than where our cut begins");
        let all = sound.samples.len() / channels;
        for (i, moment) in sound.samples.chunks_mut(channels).enumerate() {
            let (since, left) = (i as f32 / rate, (all - i) as f32 / rate);
            let comes = if self.fades.0 > 0.0 { (since / self.fades.0).min(1.0) } else { 1.0 };
            // It goes out slowly at first, so it's gone before you notice that it leaves.
            let goes = if self.fades.1 > 0.0 { (left / self.fades.1).min(1.0).powi(2) } else { 1.0 };
            let under = self.under_chirp.map_or(1.0, |(from, to)| {
                let part = ((since - from).min(to - since) / DUCKS).clamp(0.0, 1.0);
                1.0 - (1.0 - UNDER) * part * part * (3.0 - 2.0 * part)
            });
            for x in moment {
                *x = (f32::from(*x) * self.gain * comes * goes * under) as i16;
            }
        }
        Ok(sound)
    }
}

/// A sound as a file. How loud it plays isn't in it, because you can change that while it plays.
fn wav(sound: &Sound) -> Vec<u8> {
    let bytes = sound.samples.len() as u32 * 2;
    let mut wav = Vec::with_capacity(44 + bytes as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, sound.channels].map(u16::to_le_bytes).concat());
    let block = sound.channels * 2;
    wav.extend([sound.rate, sound.rate * u32::from(block)].map(u32::to_le_bytes).concat());
    wav.extend([block, 16].map(u16::to_le_bytes).concat());
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    wav.extend(sound.samples.iter().flat_map(|x| x.to_le_bytes()));
    wav
}

fn read(file: &'static [u8]) -> Result<Sound> {
    let source = MediaSourceStream::new(Box::new(Cursor::new(file)), Default::default());
    // Programs leave a bit of silence around an mp3, and this takes it away.
    let options = FormatOptions { enable_gapless: true, ..Default::default() };
    let found = symphonia::default::get_probe().format(
        &Hint::new(),
        source,
        &options,
        &MetadataOptions::default(),
    )?;
    let mut format = found.format;
    let track = format.default_track().context("there's no sound in it")?;
    let id = track.id;
    let mut decoder =
        symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let mut sound = Sound { samples: Vec::new(), rate: 0, channels: 0 };
    // The end of the file is also an error for it.
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != id {
            continue;
        }
        // One broken part is no reason to stop.
        let Ok(part) = decoder.decode(&packet) else { continue };
        let spec = *part.spec();
        (sound.rate, sound.channels) = (spec.rate, spec.channels.count() as u16);
        let mut samples = SampleBuffer::<i16>::new(part.capacity() as u64, spec);
        samples.copy_interleaved_ref(part);
        sound.samples.extend(samples.samples());
    }
    anyhow::ensure!(!sound.samples.is_empty(), "nothing in it can be played");
    Ok(sound)
}

#[cfg(test)]
mod tests;
