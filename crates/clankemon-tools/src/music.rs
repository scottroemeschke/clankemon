//! Takes everything out of an MP3 that isn't sound: its title, names, links, the cover, and notes about where it's
//! from. The sound itself stays the same to the last byte.

use std::fs;

use anyhow::{Context as _, Result, bail};

pub fn run(args: &[&str]) -> Result<()> {
    let files = match args {
        ["clean", files @ ..] if !files.is_empty() => files,
        _ => bail!("clean, and one or more MP3 files"),
    };
    for path in files {
        let data = fs::read(path).with_context(|| (*path).to_owned())?;
        let sound = only_sound(&data).with_context(|| {
            format!("{path}: after its notes comes something that is not MP3 sound. Nothing was changed.")
        })?;
        let more = data.len() - sound.len();
        if more > 0 {
            fs::write(path, sound).with_context(|| (*path).to_owned())?;
        }
        println!("{path}: {more} bytes taken out");
    }
    Ok(())
}

/// The part between the notes: those at the start are called ID3, and old ones at the end TAG. Nothing if that part
/// doesn't start like MP3.
fn only_sound(data: &[u8]) -> Option<&[u8]> {
    let mut sound = data;
    while sound.starts_with(b"ID3") {
        // Its length without these ten bytes, with seven bits in each.
        let length = sound.get(6..10)?.iter().fold(0, |all, byte| all << 7 | usize::from(byte & 127));
        sound = sound.get(10 + length..)?;
    }
    if let Some((before, end)) = sound.split_last_chunk::<128>()
        && end.starts_with(b"TAG")
    {
        sound = before;
    }
    matches!(sound, [0xff, second, ..] if second & 0xe0 == 0xe0).then_some(sound)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOUND: [u8; 6] = [0xff, 0xfb, 0x90, 0, 1, 2];

    fn notes(length: usize) -> Vec<u8> {
        let size = [21, 14, 7, 0].map(|bits| (length >> bits & 127) as u8);
        [b"ID3\x04\0\0".as_slice(), &size, &vec![b'x'; length]].concat()
    }

    #[test]
    fn only_the_sound_stays() {
        let end = [b"TAG".as_slice(), &[0; 125]].concat();
        assert_eq!(only_sound(&SOUND).unwrap(), SOUND);
        assert_eq!(only_sound(&[&SOUND, end.as_slice()].concat()).unwrap(), SOUND);
        // Some files have two of them, and a cover is longer than 127 bytes.
        assert_eq!(only_sound(&[notes(300).as_slice(), &notes(5), &SOUND, &end].concat()).unwrap(), SOUND);
    }

    #[test]
    fn what_isnt_mp3_stays_as_it_is() {
        for data in [b"RIFF".to_vec(), vec![], vec![0xff], vec![0xff, 0x10], b"ID3".to_vec(), notes(20)] {
            assert_eq!(only_sound(&data), None, "{data:?}");
        }
        let mut cut_off = notes(200);
        cut_off.truncate(100);
        assert_eq!(only_sound(&cut_off), None);
    }
}
