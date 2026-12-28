//! A number that can change over time.

use anyhow::{Context as _, Result, ensure};
use serde::Deserialize;

/// Points in time, from 0 to 1, each with its value. A number that never changes is one point.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "Written")]
pub struct Points(Vec<(f64, f64)>);

/// How a recipe writes it down.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Always(Value),
    Points(Vec<(f64, Value)>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Value {
    Number(f64),
    Note(String),
}

/// How the value gets from one point to the next.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Between {
    Jump,
    Line,
    /// As the ear hears it: the same time for each octave.
    Ratio,
}

impl TryFrom<Written> for Points {
    type Error = anyhow::Error;

    fn try_from(written: Written) -> Result<Self> {
        let points = match written {
            Written::Always(value) => vec![(0.0, value.number()?)],
            Written::Points(points) => {
                points.into_iter().map(|(when, value)| Ok((when, value.number()?))).collect::<Result<_>>()?
            }
        };
        ensure!(!points.is_empty(), "a list without points");
        Ok(Self(points))
    }
}

impl Value {
    fn number(self) -> Result<f64> {
        match self {
            Self::Number(number) => Ok(number),
            Self::Note(note) => hz(&note),
        }
    }
}

impl From<f64> for Points {
    fn from(value: f64) -> Self {
        Self(vec![(0.0, value)])
    }
}

impl<const N: usize> From<[(f64, f64); N]> for Points {
    fn from(points: [(f64, f64); N]) -> Self {
        Self(points.into())
    }
}

impl Points {
    /// A tune in steps, such as `E3*2 - G3`: `*2` lasts two steps, and `-` is a rest.
    pub fn from_line(line: &str) -> Result<Self> {
        let steps = line.split_whitespace().map(|step| match step.split_once('*') {
            Some((note, count)) => Ok((note, count.parse::<u32>()?)),
            None => Ok((step, 1)),
        });
        let steps = steps.collect::<Result<Vec<_>>>().with_context(|| format!("in {line:?}"))?;
        ensure!(!steps.is_empty(), "a line without notes");
        let whole = f64::from(steps.iter().map(|(_, count)| count).sum::<u32>());
        let mut at = 0;
        let notes = steps.into_iter().map(|(note, count)| {
            let when = f64::from(at) / whole;
            at += count;
            Ok((when, if note == "-" { 0.0 } else { hz(note)? }))
        });
        Ok(Self(notes.collect::<Result<_>>()?))
    }

    pub fn at(&self, t: f64, between: Between) -> f64 {
        let next = self.0.iter().position(|point| t < point.0);
        let (from, to) = match next {
            Some(0) => return self.0[0].1,
            Some(next) => (self.0[next - 1], self.0[next]),
            None => return self.0[self.0.len() - 1].1,
        };
        let share = (t - from.0) / (to.0 - from.0);
        match between {
            Between::Jump => from.1,
            Between::Line => from.1 + (to.1 - from.1) * share,
            Between::Ratio => from.1 * (to.1 / from.1).powf(share),
        }
    }

    /// The note that plays at `t`, and how much of it is over, from 0 to 1.
    pub fn note(&self, t: f64) -> (f64, f64) {
        let index = self.0.iter().rposition(|note| note.0 <= t).unwrap_or(0);
        let (begin, hz) = self.0[index];
        let until = self.0.get(index + 1).map_or(1.0, |next| next.0);
        (hz, (t - begin) / (until - begin))
    }

    pub fn map(&self, change: impl Fn(f64) -> f64) -> Self {
        Self(self.0.iter().map(|&(when, value)| (when, change(value))).collect())
    }

    pub fn all(&self) -> &[(f64, f64)] {
        &self.0
    }

    pub fn top(&self) -> f64 {
        self.0.iter().map(|point| point.1).fold(f64::MIN, f64::max)
    }
}

/// `A4` is 440. `C#5` and `Eb3` work too, and so does a plain number.
fn hz(note: &str) -> Result<f64> {
    let semitone = match note.chars().next() {
        Some('C') => 0,
        Some('D') => 2,
        Some('E') => 4,
        Some('F') => 5,
        Some('G') => 7,
        Some('A') => 9,
        Some('B') => 11,
        _ => return note.parse().with_context(|| format!("{note:?} isn't a note")),
    };
    let octave = note
        .chars()
        .last()
        .and_then(|c| c.to_digit(10))
        .with_context(|| format!("{note:?} has no octave"))?;
    let moved = semitone + note.matches('#').count() as i32 - note.matches('b').count() as i32;
    Ok(440.0 * 2f64.powf(f64::from(moved - 9) / 12.0 + f64::from(octave) - 4.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_have_the_pitch_that_musicians_expect() {
        for (note, expected) in
            [("A4", 440.0), ("C4", 261.626), ("Eb3", 155.563), ("C#5", 554.365), ("400", 400.0)]
        {
            assert!((hz(note).unwrap() - expected).abs() < 0.001, "{note}");
        }
        assert!(hz("H2").is_err() && hz("A").is_err());
    }

    #[test]
    fn a_line_shares_its_time_by_steps() {
        let line = Points::from_line("A4*3 -").unwrap();
        assert_eq!(line.note(0.5), (440.0, 0.5 / 0.75));
        assert_eq!(line.note(0.75), (0.0, 0.0));
    }
}
