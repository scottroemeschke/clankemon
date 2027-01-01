//! One of the three things that can sound at once: a cry, an orb, or a piece of music. Here is what it plays and how
//! loud, without the computer's speakers.

/// So long takes a change of the volume, in seconds. A sudden jump clicks.
const RAMP: f32 = 0.03;

pub struct Sound {
    /// All channels, one after the other for each moment.
    pub samples: Vec<i16>,
    pub rate: u32,
    pub channels: u16,
}

impl Sound {
    /// Reads a sound file in the format of Windows, with plain samples of 16 bits.
    pub fn read(wav: &[u8]) -> Option<Self> {
        let mut parts = wav.strip_prefix(b"RIFF")?.get(4..)?.strip_prefix(b"WAVE")?;
        let mut format = None;
        loop {
            let (name, rest) = parts.split_first_chunk::<4>()?;
            let (size, rest) = rest.split_first_chunk::<4>()?;
            let size = u32::from_le_bytes(*size) as usize;
            if name == b"data" {
                let (rate, channels) = format?;
                let samples = rest.get(..size).unwrap_or(rest).as_chunks::<2>().0;
                let samples = samples.iter().map(|x| i16::from_le_bytes(*x)).collect();
                return Some(Self { samples, rate, channels });
            }
            if name == b"fmt " {
                let number = |at: usize| Some(u16::from_le_bytes([*rest.get(at)?, *rest.get(at + 1)?]));
                let rate = u32::from_le_bytes(rest.get(4..8)?.try_into().ok()?);
                let is_plain = number(0)? == 1 && number(14)? == 16;
                format = (is_plain && rate > 0).then_some((rate, number(2)?)).filter(|(_, c)| *c > 0);
            }
            // Each part has an even length.
            parts = rest.get(size + size % 2..)?;
        }
    }

    pub fn format(&self) -> (u32, u16) {
        (self.rate, self.channels)
    }
}

pub enum Order {
    /// It replaces what sounds right now.
    Play(Sound, f32),
    Volume(f32),
    Stop,
}

/// What sounds now, and what comes right after it.
pub struct Voice {
    now: Option<Playing>,
    next: Option<(Sound, f32)>,
    /// How long it fades out when something ends it, in seconds.
    fade: f32,
}

struct Playing {
    sound: Sound,
    /// The next sample.
    at: usize,
    volume: f32,
    /// The volume moves there.
    goal: f32,
    is_ending: bool,
}

impl Voice {
    pub fn new(fade: f32) -> Self {
        Self { now: None, next: None, fade }
    }

    pub fn take(&mut self, order: Order) {
        match order {
            Order::Play(sound, volume) => {
                self.end();
                self.next = Some((sound, volume.clamp(0.0, 1.0)));
                self.go_on();
            }
            Order::Volume(volume) => match (&mut self.next, &mut self.now) {
                (Some(next), _) => next.1 = volume.clamp(0.0, 1.0),
                (None, Some(now)) if !now.is_ending => now.goal = volume.clamp(0.0, 1.0),
                _ => {}
            },
            Order::Stop => {
                self.end();
                self.next = None;
            }
        }
    }

    fn end(&mut self) {
        if let Some(now) = &mut self.now {
            (now.goal, now.is_ending) = (0.0, true);
        }
    }

    fn go_on(&mut self) {
        if self.now.is_none()
            && let Some((sound, volume)) = self.next.take()
        {
            self.now = Some(Playing { sound, at: 0, volume, goal: volume, is_ending: false });
        }
    }

    /// The rate and the channels of what sounds now. `None` while it's silent.
    pub fn format(&self) -> Option<(u32, u16)> {
        self.now.as_ref().map(|now| now.sound.format())
    }

    /// There are no speakers.
    pub fn forget(&mut self) {
        (self.now, self.next) = (None, None);
    }

    /// Fills `out` with what comes next, and with silence after the end. Returns false if there's nothing more in
    /// this format.
    pub fn fill(&mut self, format: (u32, u16), out: &mut [i16]) -> bool {
        let mut done = 0;
        while done < out.len() && self.format() == Some(format) {
            done += self.now.as_mut().map_or(0, |now| now.fill(&mut out[done..], self.fade));
            if self.now.as_ref().is_some_and(Playing::is_over) {
                self.now = None;
                self.go_on();
            }
        }
        out[done..].fill(0);
        done > 0
    }
}

impl Playing {
    fn is_over(&self) -> bool {
        let faded = self.is_ending && self.volume <= 0.0;
        faded || self.at + usize::from(self.sound.channels) > self.sound.samples.len()
    }

    /// Returns how many samples it wrote.
    fn fill(&mut self, out: &mut [i16], fade: f32) -> usize {
        let lasts = if self.is_ending { fade } else { RAMP };
        let step = 1.0 / (lasts * self.sound.rate as f32);
        let channels = usize::from(self.sound.channels);
        let mut done = 0;
        for moment in out.chunks_exact_mut(channels) {
            if self.is_over() {
                break;
            }
            self.volume += (self.goal - self.volume).clamp(-step, step);
            for (x, sample) in moment.iter_mut().zip(&self.sound.samples[self.at..]) {
                *x = (f32::from(*sample) * self.volume) as i16;
            }
            self.at += channels;
            done += channels;
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMAT: (u32, u16) = (1000, 1);

    fn plain(seconds: usize) -> Sound {
        Sound { samples: vec![10_000; seconds * 1000], rate: 1000, channels: 1 }
    }

    fn sounds(voice: &mut Voice, milliseconds: usize) -> Vec<i16> {
        let mut out = vec![7; milliseconds];
        voice.fill(FORMAT, &mut out);
        out
    }

    /// The largest step from one sample to the next. A large one clicks.
    fn jump(samples: &[i16]) -> i32 {
        samples.windows(2).map(|x| (i32::from(x[1]) - i32::from(x[0])).abs()).max().unwrap_or(0)
    }

    #[test]
    fn it_plays_once_at_its_volume_and_then_its_silent() {
        let mut voice = Voice::new(0.1);
        voice.take(Order::Play(plain(1), 0.5));
        assert_eq!(sounds(&mut voice, 1000), vec![5000; 1000]);
        assert_eq!(voice.format(), None);
        assert!(!voice.fill(FORMAT, &mut [7; 10]));
        assert_eq!(sounds(&mut voice, 10), [0; 10]);
    }

    #[test]
    fn the_volume_changes_while_it_plays_and_never_jumps() {
        let mut voice = Voice::new(0.1);
        voice.take(Order::Play(plain(1), 0.2));
        let mut all = sounds(&mut voice, 100);
        voice.take(Order::Volume(1.0));
        all.extend(sounds(&mut voice, 100));
        assert_eq!((all[0], all[199]), (2000, 10_000));
        voice.take(Order::Volume(0.0));
        all.extend(sounds(&mut voice, 100));
        assert_eq!(all[299], 0);
        assert!(voice.format().is_some(), "without a volume, it goes on in silence, and can come back");
        voice.take(Order::Volume(0.4));
        all.extend(sounds(&mut voice, 100));
        assert_eq!(all[399], 4000);
        assert!(jump(&all) <= 340, "{}", jump(&all));
    }

    #[test]
    fn stopping_fades_it_out() {
        let mut voice = Voice::new(0.1);
        voice.take(Order::Play(plain(1), 1.0));
        let mut all = sounds(&mut voice, 50);
        voice.take(Order::Stop);
        voice.take(Order::Volume(1.0));
        all.extend(sounds(&mut voice, 200));
        assert!(jump(&all) <= 101 && all[100] > 4000 && all[155] == 0, "{}", jump(&all));
        assert_eq!(voice.format(), None, "nothing brings it back");
    }

    #[test]
    fn the_next_one_starts_once_the_one_before_has_faded() {
        let mut voice = Voice::new(0.1);
        voice.take(Order::Play(plain(1), 1.0));
        sounds(&mut voice, 50);
        voice.take(Order::Play(plain(9), 0.1));
        voice.take(Order::Play(plain(1), 0.5));
        voice.take(Order::Volume(0.3));
        let all = sounds(&mut voice, 2000);
        let start = all.iter().position(|x| *x < 100).unwrap();
        assert!((98..=101).contains(&start), "{start}");
        assert_eq!(
            (all[start + 5], all[start + 990], all[start + 1005]),
            (3000, 3000, 0),
            "only the last one"
        );
    }

    #[test]
    fn another_format_needs_the_speakers_anew() {
        let mut voice = Voice::new(0.1);
        voice.take(Order::Play(plain(1), 1.0));
        sounds(&mut voice, 50);
        voice.take(Order::Play(Sound { samples: vec![10_000; 400], rate: 2000, channels: 2 }, 1.0));
        assert_eq!(sounds(&mut voice, 500)[200..], [0; 300]);
        assert_eq!(voice.format(), Some((2000, 2)));
        assert!(!voice.fill(FORMAT, &mut [7; 10]));
        let mut out = [7; 600];
        assert!(voice.fill((2000, 2), &mut out));
        assert_eq!((out[399], out[400]), (10_000, 0));
    }

    #[test]
    fn only_a_whole_sound_file_can_be_read() {
        let mut wav = b"RIFF\0\0\0\0WAVELIST\x03\0\0\0abc\0fmt \x10\0\0\0\x01\0\x02\0".to_vec();
        wav.extend([44_100u32, 176_400].map(u32::to_le_bytes).concat());
        wav.extend(b"\x04\0\x10\0data\x04\0\0\0\x01\0\x02\0more");
        let sound = Sound::read(&wav).unwrap();
        assert_eq!((sound.format(), sound.samples), ((44_100, 2), vec![1, 2]));
        assert!((0..wav.len() - 8).all(|end| Sound::read(&wav[..end]).is_none()));
        assert!(Sound::read(b"not a sound").is_none());
    }
}
