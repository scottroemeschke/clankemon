//! Plays on the computer's speakers: one cry, one orb and one piece of music at the same time. If that doesn't work,
//! because there are no speakers or another program keeps them for itself, then it's just silent, and the log says why.

use std::{
    sync::{
        OnceLock,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

#[cfg(any(windows, target_os = "macos"))]
use clankemon_events::log;

use crate::{
    RATE,
    voice::{Order, Sound, Voice},
};

/// Each has a thread of its own, because waking up the speakers can take a moment. It sleeps until something has
/// to be played.
struct Player {
    name: &'static str,
    /// How long it fades out when something ends it, in seconds.
    fade: f32,
    orders: OnceLock<Option<Sender<Order>>>,
}

static CRIES: Player = Player { name: "cries", fade: 0.03, orders: OnceLock::new() };
// Short, because the next orb only sounds once this one is silent, and it has to hit the ground with its picture.
static ORB: Player = Player { name: "orb", fade: 0.05, orders: OnceLock::new() };
static MUSIC: Player = Player { name: "music", fade: 0.25, orders: OnceLock::new() };

impl Player {
    fn play(&self, sound: Sound, volume: f32) {
        let orders = self.orders.get_or_init(|| {
            let (sender, orders) = channel();
            let voice = Voice::new(self.fade);
            thread::Builder::new().name(self.name.into()).spawn(move || run(&orders, voice)).ok()?;
            Some(sender)
        });
        if let Some(orders) = orders {
            _ = orders.send(Order::Play(sound, volume));
        }
    }

    /// Only for something that already plays.
    fn tell(&self, order: Order) {
        if let Some(Some(orders)) = self.orders.get() {
            _ = orders.send(order);
        }
    }
}

/// Plays a cry, and returns at once. It replaces the cry that's still playing, and music goes on next to it.
/// `volume` goes from 0 to 1.
pub fn play(samples: &[i16], volume: f32) {
    if volume > 0.0 && !samples.is_empty() {
        CRIES.play(Sound { samples: samples.to_vec(), rate: RATE, channels: 1 }, volume);
    }
}

/// Changes how loud the cry is that plays right now.
pub fn set_volume(volume: f32) {
    CRIES.tell(Order::Volume(volume));
}

/// Plays how somebody comes to the desktop, which is a whole sound file in the format of Windows. It returns at once.
/// Cries and music go on next to it, and it replaces the one before it.
pub fn play_orb(wav: Vec<u8>, volume: f32) {
    if let Some(sound) = Sound::read(&wav) {
        ORB.play(sound, volume);
    }
}

/// Changes how loud the orb is that you hear right now.
pub fn set_orb_volume(volume: f32) {
    ORB.tell(Order::Volume(volume));
}

/// Fades the orb out quickly, without a click.
pub fn stop_orb() {
    ORB.tell(Order::Stop);
}

/// Plays a piece of music, which is a whole sound file in the format of Windows. It returns at once. Cries go on
/// next to it, and it replaces the music before it.
pub fn play_music(wav: Vec<u8>, volume: f32) {
    if let Some(sound) = Sound::read(&wav) {
        MUSIC.play(sound, volume);
    }
}

/// Changes how loud the music is that plays right now. At 0, it goes on in silence.
pub fn set_music_volume(volume: f32) {
    MUSIC.tell(Order::Volume(volume));
}

/// Fades the music out quickly, without a click.
pub fn stop_music() {
    MUSIC.tell(Order::Stop);
}

/// Whether it worked. `error` is the number that the system has for the problem, and 0 is none.
#[cfg(any(windows, target_os = "macos"))]
fn works(what: &str, error: impl Into<i64>) -> Option<()> {
    let error = error.into();
    if error != 0 {
        log::warn("sound", format_args!("nobody hears it: {what}, system error {error}"));
    }
    (error == 0).then_some(())
}

/// The speakers are only open while something plays. An open one keeps the computer awake.
fn run(orders: &Receiver<Order>, mut voice: Voice) {
    while let Ok(order) = orders.recv() {
        voice.take(order);
        while let Some(format) = voice.format() {
            let worked = speakers::play(format, |out| {
                orders.try_iter().for_each(|order| voice.take(order));
                voice.fill(format, out)
            });
            if worked.is_none() {
                voice.forget();
            }
        }
    }
}

/// The oldest sound functions of Windows. They convert every format, follow you to other headphones, and each open
/// stream is mixed with the others. Their own volume is the one of the whole program, so [`Voice`] does that.
#[cfg(windows)]
mod speakers {
    use windows::{
        Win32::{
            Foundation::{CloseHandle, HANDLE},
            Media::Audio::{
                CALLBACK_EVENT, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE,
                waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
                waveOutWrite,
            },
            System::Threading::{CreateEventW, WaitForSingleObject},
        },
        core::PSTR,
    };

    use super::works;

    /// Windows gets this many parts in advance, each this long. So a new volume is heard after 0.12 seconds, and a
    /// busy computer can be late by nearly that much.
    const PARTS: usize = 4;
    const PART_SECONDS: f32 = 0.03;
    /// If no part was played for this long, in milliseconds, then the speakers are gone.
    const PATIENCE: u32 = 2000;
    const HEADER: u32 = size_of::<WAVEHDR>() as u32;

    struct Stream {
        speakers: HWAVEOUT,
        /// Windows sets it each time it's done with a part.
        done: HANDLE,
        /// Windows reads and writes both while a part waits, so they never move. The samples are what it plays.
        parts: Vec<(Box<WAVEHDR>, Box<[i16]>)>,
    }

    /// Plays what `fill` writes, until it returns false. Returns once all of it was heard, or `None` if that didn't
    /// work.
    pub fn play((rate, channels): (u32, u16), mut fill: impl FnMut(&mut [i16]) -> bool) -> Option<()> {
        let mut stream = Stream::open(rate, channels)?;
        let mut has_more = true;
        loop {
            let mut waits = false;
            for i in 0..PARTS {
                let (header, samples) = &mut stream.parts[i];
                // SAFETY: Windows changes it from its own thread, so this has to read it anew each time.
                let is_free = unsafe { (&raw const header.dwFlags).read_volatile() } & WHDR_DONE != 0;
                if is_free && has_more {
                    // At the end, one more part goes out with silence. Some speakers cut off the last moment.
                    has_more = fill(samples);
                    stream.write(i)?;
                    waits = true;
                }
                waits |= !is_free;
            }
            if !waits {
                return Some(());
            }
            // SAFETY: the event stays open as long as the stream.
            let waited = unsafe { WaitForSingleObject(stream.done, PATIENCE) };
            works("the speakers stopped", waited.0)?;
        }
    }

    impl Stream {
        fn open(rate: u32, channels: u16) -> Option<Self> {
            let block = channels * 2;
            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: channels,
                nSamplesPerSec: rate,
                nAvgBytesPerSec: rate * u32::from(block),
                nBlockAlign: block,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            // SAFETY: it has no name, and `Drop` closes it.
            let done = unsafe { CreateEventW(None, false, false, None) }.ok()?;
            let mut stream = Self { speakers: HWAVEOUT::default(), done, parts: Vec::new() };
            let speakers = Some(&raw mut stream.speakers);
            let event = Some(done.0 as usize);
            // SAFETY: Windows copies the format, and the event stays open until the speakers are closed.
            let error = unsafe { waveOutOpen(speakers, WAVE_MAPPER, &format, event, None, CALLBACK_EVENT) };
            if error != 0 {
                stream.speakers = HWAVEOUT::default();
            }
            works("the speakers can't be opened", error)?;
            let length = (rate as f32 * PART_SECONDS) as usize * usize::from(channels);
            for _ in 0..PARTS {
                let mut samples = vec![0i16; length].into_boxed_slice();
                let mut header = Box::new(WAVEHDR {
                    lpData: PSTR(samples.as_mut_ptr().cast()),
                    dwBufferLength: length as u32 * 2,
                    ..Default::default()
                });
                // SAFETY: both stay where they are until `Drop`.
                let error = unsafe { waveOutPrepareHeader(stream.speakers, &mut *header, HEADER) };
                works("the speakers take no parts", error)?;
                // Nothing in it waits, so it's free.
                header.dwFlags |= WHDR_DONE;
                stream.parts.push((header, samples));
            }
            Some(stream)
        }

        fn write(&mut self, part: usize) -> Option<()> {
            let header = &mut *self.parts[part].0;
            header.dwFlags &= !WHDR_DONE;
            // SAFETY: it's prepared, Windows doesn't have it right now, and it stays where it is.
            let error = unsafe { waveOutWrite(self.speakers, header, HEADER) };
            works("the speakers don't take a part", error)
        }
    }

    impl Drop for Stream {
        fn drop(&mut self) {
            if !self.speakers.is_invalid() {
                // SAFETY: it's open. After the reset, Windows gives back all parts, and only then they can go.
                let mut is_free = unsafe { waveOutReset(self.speakers) } == 0;
                for (header, _) in &mut self.parts {
                    // SAFETY: as above.
                    is_free &= unsafe { waveOutUnprepareHeader(self.speakers, &mut **header, HEADER) } == 0;
                }
                // SAFETY: nobody uses it after this.
                is_free &= unsafe { waveOutClose(self.speakers) } == 0;
                if !is_free {
                    // Windows may still use them. That's only when the speakers are gone.
                    std::mem::take(&mut self.parts).into_iter().for_each(std::mem::forget);
                    return;
                }
            }
            // SAFETY: only this stream used it.
            _ = unsafe { CloseHandle(self.done) };
        }
    }
}

/// An audio queue, which is the simple way of macOS: it converts every format, follows you to other headphones, and each
/// one is mixed with the others.
#[cfg(target_os = "macos")]
mod speakers {
    use std::{
        ffi::c_void,
        ptr::{NonNull, null, null_mut},
        sync::mpsc::{Sender, channel},
        time::Duration,
    };

    use objc2_audio_toolbox::{
        AudioQueueAllocateBuffer, AudioQueueBufferRef, AudioQueueDispose, AudioQueueEnqueueBuffer,
        AudioQueueNewOutput, AudioQueueRef, AudioQueueStart,
    };
    use objc2_core_audio_types::{
        AudioStreamBasicDescription, kAudioFormatLinearPCM, kLinearPCMFormatFlagIsPacked,
        kLinearPCMFormatFlagIsSignedInteger,
    };

    use super::works;

    /// The same as on Windows: a new volume is heard after 0.12 seconds, and a busy computer can be late by nearly that
    /// much.
    const PARTS: usize = 4;
    const PART_SECONDS: f32 = 0.03;
    /// If no part was played for this long, then the speakers are gone.
    const PATIENCE: Duration = Duration::from_secs(2);

    /// macOS has played this part, and it's free again. It only travels from its thread to ours.
    struct Free(AudioQueueBufferRef);
    // SAFETY: from then on, nobody else uses the part.
    unsafe impl Send for Free {}

    struct Stream {
        queue: AudioQueueRef,
        /// How many samples a part has.
        length: usize,
        /// macOS uses it until the queue is closed, so it never moves.
        _free: Box<Sender<Free>>,
    }

    /// Plays what `fill` writes, until it returns false. Returns once all of it was heard, or `None` if that didn't
    /// work.
    pub fn play((rate, channels): (u32, u16), mut fill: impl FnMut(&mut [i16]) -> bool) -> Option<()> {
        let (sender, free) = channel();
        let stream = Stream::open(rate, channels, sender)?;
        let mut has_more = true;
        let mut waiting = 0;
        for _ in 0..PARTS {
            if has_more {
                // At the end, one more part goes out with silence. Some speakers cut off the last moment.
                has_more = stream.write(stream.part()?, &mut fill)?;
                waiting += 1;
            }
        }
        // SAFETY: the queue is open. Without a time, it starts at once.
        works("the speakers don't start", unsafe { AudioQueueStart(stream.queue, null()) })?;
        while waiting > 0 {
            let Ok(Free(part)) = free.recv_timeout(PATIENCE) else {
                works("the speakers stopped", -1)?;
                return None;
            };
            waiting -= 1;
            if has_more {
                has_more = stream.write(part, &mut fill)?;
                waiting += 1;
            }
        }
        Some(())
    }

    unsafe extern "C-unwind" fn played(free: *mut c_void, _: AudioQueueRef, part: AudioQueueBufferRef) {
        // SAFETY: it's the sender from `Stream`, which lives longer than the queue. Every thread can use it.
        let free = unsafe { &*free.cast::<Sender<Free>>() };
        // Nobody listens anymore when it's about to close.
        _ = free.send(Free(part));
    }

    impl Stream {
        fn open(rate: u32, channels: u16, free: Sender<Free>) -> Option<Self> {
            let block = u32::from(channels) * 2;
            let mut format = AudioStreamBasicDescription {
                mSampleRate: rate.into(),
                mFormatID: kAudioFormatLinearPCM,
                mFormatFlags: kLinearPCMFormatFlagIsSignedInteger | kLinearPCMFormatFlagIsPacked,
                mBytesPerPacket: block,
                mFramesPerPacket: 1,
                mBytesPerFrame: block,
                mChannelsPerFrame: channels.into(),
                mBitsPerChannel: 16,
                mReserved: 0,
            };
            let free = Box::new(free);
            let mut queue: AudioQueueRef = null_mut();
            let ours = (&raw const *free).cast_mut().cast();
            // SAFETY: macOS copies the format, and `free` lives until the queue is closed. Without a loop of ours, it
            // calls `played` from a thread of its own.
            let error = unsafe {
                AudioQueueNewOutput(
                    NonNull::from(&mut format),
                    Some(played),
                    ours,
                    None,
                    None,
                    0,
                    NonNull::from(&mut queue),
                )
            };
            let length = (rate as f32 * PART_SECONDS) as usize * usize::from(channels);
            works("the speakers can't be opened", error)?;
            Some(Self { queue, length, _free: free })
        }

        /// A new part. It's gone when the queue is closed.
        fn part(&self) -> Option<AudioQueueBufferRef> {
            let mut part: AudioQueueBufferRef = null_mut();
            // SAFETY: the queue is open.
            let error = unsafe {
                AudioQueueAllocateBuffer(self.queue, self.length as u32 * 2, NonNull::from(&mut part))
            };
            (error == 0 && !part.is_null()).then_some(part)
        }

        /// Fills a free part, and hands it over. Says if there's more to come.
        fn write(
            &self,
            part: AudioQueueBufferRef,
            fill: &mut impl FnMut(&mut [i16]) -> bool,
        ) -> Option<bool> {
            // SAFETY: the part is free, so only we use it. It has room for this many samples, and macOS gives it an
            // address that's fine for them.
            let samples = unsafe {
                (*part).mAudioDataByteSize = self.length as u32 * 2;
                std::slice::from_raw_parts_mut((*part).mAudioData.as_ptr().cast::<i16>(), self.length)
            };
            samples.fill(0);
            let has_more = fill(samples);
            // SAFETY: the part belongs to this queue, and it has a fixed size, so nothing describes it.
            let error = unsafe { AudioQueueEnqueueBuffer(self.queue, part, 0, null()) };
            works("the speakers don't take a part", error)?;
            Some(has_more)
        }
    }

    impl Drop for Stream {
        fn drop(&mut self) {
            // SAFETY: it's open. After this, `played` isn't called anymore, and only then `_free` goes.
            unsafe { AudioQueueDispose(self.queue, true) };
        }
    }
}

/// Linux has several sound systems, and each has a library that's there when the system is. So we open them while
/// the program runs: first PulseAudio's, which PipeWire answers too, and then ALSA's. Both convert every format and mix
/// each stream with the others, and the first one follows you to other headphones.
#[cfg(target_os = "linux")]
mod speakers {
    use std::{
        ffi::{CStr, c_char, c_int, c_long, c_uint, c_ulong, c_void},
        ptr::{null, null_mut},
        sync::OnceLock,
    };

    use libloading::Library;

    /// The same as on Windows: a part is this long, and the system gets about four of them in advance.
    const PART_SECONDS: f32 = 0.03;
    const AHEAD_SECONDS: f32 = 0.12;
    const NAME: &CStr = c"Clankemon";

    /// Plays what `fill` writes, until it returns false. Returns once all of it was heard, or `None` if that didn't
    /// work.
    pub fn play(format: (u32, u16), mut fill: impl FnMut(&mut [i16]) -> bool) -> Option<()> {
        let mut stream = Stream::open(format)?;
        let samples = (format.0 as f32 * PART_SECONDS) as usize * usize::from(format.1);
        let mut part = vec![0i16; samples];
        loop {
            let has_more = fill(&mut part);
            // Both wait here until there's room, so that's what keeps the time.
            stream.write(&part, format.1)?;
            if !has_more {
                return stream.finish();
            }
        }
    }

    enum Stream {
        Pulse(&'static Pulse, *mut c_void),
        Alsa(&'static Alsa, *mut c_void),
    }

    impl Stream {
        fn open(format: (u32, u16)) -> Option<Self> {
            static PULSE: OnceLock<Option<Pulse>> = OnceLock::new();
            static ALSA: OnceLock<Option<Alsa>> = OnceLock::new();
            let pulse = PULSE.get_or_init(Pulse::load).as_ref().and_then(|pulse| pulse.open(format));
            pulse.or_else(|| ALSA.get_or_init(Alsa::load).as_ref()?.open(format))
        }

        fn write(&mut self, part: &[i16], channels: u16) -> Option<()> {
            match self {
                Self::Pulse(pulse, stream) => {
                    // SAFETY: the stream is open, and it reads exactly that many bytes.
                    let failed = unsafe {
                        (pulse.write)(*stream, part.as_ptr().cast(), size_of_val(part), null_mut())
                    };
                    (failed >= 0).then_some(())
                }
                Self::Alsa(alsa, stream) => {
                    let frames = (part.len() / usize::from(channels)) as c_ulong;
                    // SAFETY: the stream is open, and it reads exactly that many frames.
                    let written = unsafe { (alsa.write)(*stream, part.as_ptr().cast(), frames) };
                    // It was late once, for example after the computer slept. Then it starts again.
                    // SAFETY: the stream is still open.
                    (written >= 0 || unsafe { (alsa.recover)(*stream, written as c_int, 1) } >= 0)
                        .then_some(())
                }
            }
        }

        /// Waits until the last part was heard.
        fn finish(self) -> Option<()> {
            // SAFETY: the stream is open. `drop` closes it afterwards.
            let failed = unsafe {
                match &self {
                    Self::Pulse(pulse, stream) => (pulse.drain)(*stream, null_mut()),
                    Self::Alsa(alsa, stream) => (alsa.drain)(*stream),
                }
            };
            (failed >= 0).then_some(())
        }
    }

    impl Drop for Stream {
        fn drop(&mut self) {
            // SAFETY: it's open, and nobody uses it after this.
            unsafe {
                match self {
                    Self::Pulse(pulse, stream) => (pulse.free)(*stream),
                    Self::Alsa(alsa, stream) => _ = (alsa.close)(*stream),
                }
            }
        }
    }

    /// What PulseAudio wants to know about a stream: 16 bits as this computer has them, and how it's buffered.
    #[repr(C)]
    struct Sample {
        format: c_int,
        rate: u32,
        channels: u8,
    }

    #[repr(C)]
    struct Buffer {
        most: u32,
        ahead: u32,
        before_start: u32,
        least: u32,
        recorded: u32,
    }

    /// The simple functions of PulseAudio, from `libpulse-simple`.
    struct Pulse {
        new: unsafe extern "C" fn(
            *const c_char,
            *const c_char,
            c_int,
            *const c_char,
            *const c_char,
            *const Sample,
            *const c_void,
            *const Buffer,
            *mut c_int,
        ) -> *mut c_void,
        write: unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int,
        drain: unsafe extern "C" fn(*mut c_void, *mut c_int) -> c_int,
        free: unsafe extern "C" fn(*mut c_void),
        _library: Library,
    }

    impl Pulse {
        fn load() -> Option<Self> {
            // SAFETY: the library only prepares itself when it's opened, and the functions have these arguments in
            // every version of it.
            unsafe {
                let library = Library::new("libpulse-simple.so.0").ok()?;
                Some(Self {
                    new: *library.get(b"pa_simple_new\0").ok()?,
                    write: *library.get(b"pa_simple_write\0").ok()?,
                    drain: *library.get(b"pa_simple_drain\0").ok()?,
                    free: *library.get(b"pa_simple_free\0").ok()?,
                    _library: library,
                })
            }
        }

        fn open(&'static self, (rate, channels): (u32, u16)) -> Option<Stream> {
            const PLAYBACK: c_int = 1;
            const SIGNED_16_BITS: c_int = if cfg!(target_endian = "little") { 3 } else { 4 };
            let sample = Sample { format: SIGNED_16_BITS, rate, channels: channels as u8 };
            let ahead = (rate as f32 * AHEAD_SECONDS) as u32 * u32::from(channels) * 2;
            // The others are up to PulseAudio.
            let buffer =
                Buffer { most: u32::MAX, ahead, before_start: u32::MAX, least: u32::MAX, recorded: u32::MAX };
            // SAFETY: all of them live until the call is done, and it copies what it needs.
            let stream = unsafe {
                let (name, nothing) = (NAME.as_ptr(), null());
                (self.new)(nothing, name, PLAYBACK, nothing, name, &sample, null(), &buffer, null_mut())
            };
            (!stream.is_null()).then_some(Stream::Pulse(self, stream))
        }
    }

    /// ALSA, from `libasound`. It's on every Linux, and the last one to ask.
    struct Alsa {
        open: unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int,
        set: unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int,
        write: unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long,
        recover: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int,
        drain: unsafe extern "C" fn(*mut c_void) -> c_int,
        close: unsafe extern "C" fn(*mut c_void) -> c_int,
        _library: Library,
    }

    impl Alsa {
        fn load() -> Option<Self> {
            // SAFETY: as for PulseAudio.
            unsafe {
                let library = Library::new("libasound.so.2").ok()?;
                Some(Self {
                    open: *library.get(b"snd_pcm_open\0").ok()?,
                    set: *library.get(b"snd_pcm_set_params\0").ok()?,
                    write: *library.get(b"snd_pcm_writei\0").ok()?,
                    recover: *library.get(b"snd_pcm_recover\0").ok()?,
                    drain: *library.get(b"snd_pcm_drain\0").ok()?,
                    close: *library.get(b"snd_pcm_close\0").ok()?,
                    _library: library,
                })
            }
        }

        fn open(&'static self, (rate, channels): (u32, u16)) -> Option<Stream> {
            const PLAYBACK: c_int = 0;
            const SIGNED_16_BITS: c_int = if cfg!(target_endian = "little") { 2 } else { 3 };
            const SAMPLES_OF_ALL_CHANNELS_TOGETHER: c_int = 3;
            let mut stream = null_mut();
            // SAFETY: it writes the stream into the place that we give it.
            if unsafe { (self.open)(&raw mut stream, c"default".as_ptr(), PLAYBACK, 0) } < 0 {
                return None;
            }
            let stream = Stream::Alsa(self, stream);
            let Stream::Alsa(_, open) = &stream else { unreachable!("we just made it") };
            let ahead = (AHEAD_SECONDS * 1e6) as c_uint;
            // SAFETY: the stream is open. 1 lets ALSA convert the rate.
            let failed = unsafe {
                let how = SAMPLES_OF_ALL_CHANNELS_TOGETHER;
                (self.set)(*open, SIGNED_16_BITS, how, channels.into(), rate, 1, ahead)
            };
            (failed >= 0).then_some(stream)
        }
    }
}

/// Other systems are silent, so that `cargo check` works there.
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod speakers {
    pub fn play(_format: (u32, u16), _fill: impl FnMut(&mut [i16]) -> bool) -> Option<()> {
        None
    }
}

#[cfg(all(test, any(windows, target_os = "macos", target_os = "linux")))]
mod tests {
    use std::{thread, time::Instant};

    use super::speakers;

    /// When one of them began and ended.
    struct Played {
        start: Instant,
        /// When it wanted its fifth part. The speakers take four in advance, so by then the first was played.
        heard: Instant,
        end: Instant,
    }

    /// Silence, so nobody hears the test.
    fn play(format: (u32, u16), parts: u32) -> Option<Played> {
        let start = Instant::now();
        let (mut asked, mut heard) = (0, None);
        speakers::play(format, |out| {
            out.fill(0);
            asked += 1;
            if asked == 5 {
                heard = Some(Instant::now());
            }
            asked < parts
        })?;
        Some(Played { start, heard: heard.expect("it has more than five parts"), end: Instant::now() })
    }

    /// A busy computer can take much longer, so there's only a shortest time.
    #[test]
    fn two_play_at_the_same_time() {
        let music = thread::spawn(|| play((44_100, 2), 34));
        let cry = play((22_050, 1), 17);
        let music = music.join().unwrap();
        // A computer without speakers can't play anything, and that's fine.
        assert_eq!(cry.is_some(), music.is_some());
        let (Some(cry), Some(music)) = (cry, music) else { return };
        let [cry_took, music_took] = [&cry, &music].map(|played| (played.end - played.start).as_secs_f32());
        println!("cry: {cry_took}, music: {music_took}");
        assert!(cry_took >= 0.4, "{cry_took}");
        assert!(music_took >= 0.9, "{music_took}");
        // Neither waits until the other is over.
        assert!(cry.heard < music.end && music.heard < cry.end, "one after the other");
    }
}
