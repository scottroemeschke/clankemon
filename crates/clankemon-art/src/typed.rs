//! Clankemon typed with symbols, for a terminal. Somebody typed each form once, in `data/typed.txt`, and the movements
//! are made from that one picture. `clankemon` writes them into a file, and whoever shows that only has to print it.

use crate::{
    Form, Move, Pack,
    looks::{Colors, Look, colors},
};

pub type Rgb = [u8; 3];

/// The most that one can have, with the line above it for its signs. A test looks at all of them.
pub const WIDEST: usize = 28;
pub const HIGHEST: usize = 9;

/// Which of its few colors a character has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Main,
    /// What's special about it, such as its sail or its wool.
    Special,
    Eyes,
    Extra,
}

/// Somebody who just stands there. The movements come from [`Typed::acts`].
#[derive(Clone, Debug, PartialEq)]
pub struct Typed {
    pub rows: Vec<Vec<(char, Role)>>,
    /// In the order of [`Role`].
    pub colors: [Rgb; 4],
}

/// One picture of a movement. All pictures of the same one are equally wide and high.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Without a color, a character has the one of the terminal's own text.
    pub rows: Vec<Vec<(char, Option<Rgb>)>>,
    pub seconds: f32,
}

/// For a child that's drawn, but not typed yet. A test says who that is.
const SOMEBODY: &str = "\n# somebody m=9ab e=fd6\n  .---.\n ( o o )\n  `u-u'\n~\n\n   e e\n";
const NOBODY: &str = "\n# nobody m=889\n   . - .\n '       '\n:    ?    :\n '       '\n   ' - '\n~\n";
/// All eggs have the same shape here. What's in its middle is one of the three below.
const EGG: &str = "\n# egg\n  .---.\n /     \\\n|       |\n|       |\n \\_____/\n~\n";
const WHOLE: &str = "       ";
const CRACKED: &str = "  /\\/  ";
const OPENS: &str = "/\\/\\/\\/";

/// An egg while it matures. It never says who's in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Egg {
    pub shell: Rgb,
    pub pattern: Rgb,
    /// It has a crack already, and can't lie still.
    pub is_soon: bool,
}

impl Egg {
    pub fn acts(&self, does: Move) -> Vec<Picture> {
        let crack = if self.is_soon { CRACKED } else { WHOLE };
        let lies = |right: usize, sign: &str, seconds: f32| self.picture(crack, right, false, sign, seconds);
        let hops = || self.picture(crack, 1, true, "", 0.3);
        let quick = if self.is_soon { 0.25 } else { 0.45 };
        match does {
            Move::Idle | Move::Talking if self.is_soon => {
                vec![lies(1, "", 2.0), lies(2, "", 0.15), lies(0, "", 0.15), lies(2, "", 0.15)]
            }
            Move::Idle | Move::Talking => vec![lies(1, "", 3.0)],
            Move::Working => [(1, "."), (0, ".."), (1, "..."), (2, "...")]
                .map(|(right, sign)| lies(right, sign, quick))
                .to_vec(),
            Move::NeedsYou => {
                vec![lies(1, "!", 0.3), lies(2, "!", 0.15), lies(0, "!", 0.15), lies(1, "", 0.3)]
            }
            Move::Celebrating => vec![hops(), lies(1, "*", 0.3), hops(), lies(1, " *", 0.6)],
            Move::Stuck => vec![lies(0, "?", 0.8), lies(0, " ?", 0.8)],
            Move::Sleeping => ["z", "zZ", "zZz"].map(|sign| lies(1, sign, 0.9)).to_vec(),
        }
    }

    /// It breaks open, until somebody is there.
    pub fn hatches(&self) -> Vec<Picture> {
        [1, 2, 1, 0].map(|right| self.picture(OPENS, right, false, "", 0.2)).to_vec()
    }

    fn picture(&self, crack: &str, right: usize, is_lifted: bool, sign: &str, seconds: f32) -> Picture {
        let mut egg =
            Typed { colors: [self.shell, self.pattern, self.shell, self.shell], ..Typed::ours(EGG) };
        egg.rows[2].splice(1..8, crack.chars().map(|c| (c, Role::Special)));
        for row in &mut egg.rows {
            row.splice(0..0, vec![(' ', Role::Main); right]);
            row.resize(11, (' ', Role::Main));
        }
        egg.picture(is_lifted, None, sign, seconds)
    }
}

impl Typed {
    /// `None` if nobody has typed it.
    pub fn of(id: &str, form: Form) -> Option<Self> {
        Self::find(&Pack::get().read("typed.txt").ok()?, id, form)
    }

    /// The same from a text that looks like `data/typed.txt`.
    pub fn find(text: &str, id: &str, form: Form) -> Option<Self> {
        let mut colors = [[200; 3]; 4];
        for part in text.split("\n# ").skip(1) {
            let (first, rest) = part.split_once('\n')?;
            let mut words = first.split_whitespace();
            if words.next() != Some(id) {
                continue;
            }
            let its_form = words.next();
            // The colors are given once, mostly at the baby, and the forms after it keep them.
            read_colors(words, &mut colors);
            if its_form == Some(form.file()) {
                return Some(Self { rows: rows(rest), colors });
            }
        }
        None
    }

    /// Whoever comes in the next version, before somebody types them.
    pub fn somebody() -> Self {
        Self::ours(SOMEBODY)
    }

    /// Nobody is on your desktop yet.
    pub fn nobody() -> Self {
        Self::ours(NOBODY)
    }

    /// One of the few in this file. It has a name instead of an id and a form.
    fn ours(text: &str) -> Self {
        let (first, rest) = text.trim_start().split_once('\n').unwrap_or_default();
        let mut colors = [[200; 3]; 4];
        read_colors(first.split_whitespace(), &mut colors);
        Self { rows: rows(rest), colors }
    }

    /// With its rare colors, and those of traits such as gold. Other traits don't show here.
    pub fn looks(mut self, id: &str, look: &Look) -> Self {
        for change in Colors::of(id, look) {
            self.colors = self.colors.map(|color| change.change(color));
        }
        self
    }

    /// The pictures of a movement, made from the one where it stands there: other eyes, a sign above it, a line higher.
    /// All of them have one more line at the top, for the signs.
    pub fn acts(&self, does: Move) -> Vec<Picture> {
        let still = |eye: Option<char>, sign: &str, seconds: f32| self.picture(false, eye, sign, seconds);
        let eyes = self.rows.iter().flatten().find(|(c, role)| *role == Role::Eyes && *c != ' ');
        let shut = if eyes.is_some_and(|(c, _)| *c == '-') { '_' } else { '-' };
        match does {
            Move::Idle | Move::Talking => {
                vec![still(None, "", 3.0), still(Some(shut), "", 0.2), still(None, "", 1.6)]
            }
            Move::Working => [".", "..", "..."].map(|sign| still(None, sign, 0.45)).to_vec(),
            Move::NeedsYou => vec![still(Some('O'), "!", 0.6), still(Some('O'), "", 0.3)],
            Move::Celebrating => vec![
                self.picture(true, Some('^'), "", 0.3),
                still(Some('^'), "*", 0.3),
                self.picture(true, Some('^'), "", 0.3),
                still(Some('^'), " *", 0.6),
            ],
            Move::Stuck => vec![still(Some('x'), "?", 0.8), still(Some('x'), " ?", 0.8)],
            Move::Sleeping => ["z", "zZ", "zZz"].map(|sign| still(Some(shut), sign, 0.9)).to_vec(),
        }
    }

    fn picture(&self, is_lifted: bool, eye: Option<char>, sign: &str, seconds: f32) -> Picture {
        let widest = self.rows.iter().map(Vec::len).max().unwrap_or(0);
        let eyes = self.rows.iter().flat_map(|row| row.iter().enumerate().filter(|(_, c)| c.1 == Role::Eyes));
        // A sign has three characters at most.
        let beside = eyes.map(|(x, _)| x + 2).max().unwrap_or(widest / 2).min(WIDEST - 3);
        let mut rows = vec![vec![(' ', None); widest.max(beside + 3)]; self.rows.len() + 1];
        for (y, row) in self.rows.iter().enumerate() {
            for (x, (c, role)) in row.iter().enumerate().filter(|(_, c)| c.0 != ' ') {
                let c = eye.filter(|_| *role == Role::Eyes).unwrap_or(*c);
                rows[y + usize::from(!is_lifted)][x] = (c, Some(readable(self.colors[*role as usize])));
            }
        }
        // A sign has the color of the terminal's own text. It never covers anything.
        for (i, c) in sign.chars().enumerate().filter(|(_, c)| *c != ' ') {
            if rows[0][beside + i].0 == ' ' {
                rows[0][beside + i] = (c, None);
            }
        }
        Picture { rows, seconds }
    }
}

/// The words after an id and a form, such as `m=889`.
fn read_colors<'a>(words: impl Iterator<Item = &'a str>, into: &mut [Rgb; 4]) {
    for (role, color) in words.filter_map(|word| word.split_once('=')) {
        let color = format!("#{}", color.trim_start_matches('#'));
        if let (Some(role), Some((color, _))) = ("msex".find(role), colors::parse(&color)) {
            into[role] = color;
        }
    }
}

/// The picture, a line `~`, and the same shape with a letter where a character isn't in the main color.
fn rows(text: &str) -> Vec<Vec<(char, Role)>> {
    // Some have a tongue that starts a line with `~` too.
    let art = text.lines().take_while(|line| *line != "~");
    let roles: Vec<Vec<char>> =
        text.lines().skip_while(|line| *line != "~").skip(1).map(|line| line.chars().collect()).collect();
    let role = |x: usize, y: usize| match roles.get(y).and_then(|line| line.get(x)) {
        Some('s') => Role::Special,
        Some('e') => Role::Eyes,
        Some('x') => Role::Extra,
        _ => Role::Main,
    };
    let row = |(y, line): (usize, &str)| {
        let row = line.trim_end().chars().enumerate();
        // A mark under a space does nothing.
        row.map(|(x, c)| (c, if c == ' ' { Role::Main } else { role(x, y) })).collect()
    };
    art.enumerate().map(row).collect()
}

/// A color that you can read on a dark and on a light terminal: not too dark and not too light.
pub fn readable(color: Rgb) -> Rgb {
    between(color, 0.42, 0.8)
}

fn between(color: Rgb, dark: f32, light: f32) -> Rgb {
    let color = color.map(|c| f32::from(c) / 255.0);
    let is = 0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2];
    let new = if is < dark {
        let more = (dark - is) / (1.0 - is);
        color.map(|c| c + (1.0 - c) * more)
    } else if is > light {
        color.map(|c| c * light / is)
    } else {
        color
    };
    new.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// How long each picture of a holo stays at most.
const GLIDES: f32 = 0.4;
/// Two characters next to each other have the same color, and so many steps go around the rainbow. That keeps it small.
const STEPS: usize = 12;

/// A holo: a rainbow runs over it, and is where it started when the movement starts again.
pub fn shimmers(pictures: Vec<Picture>) -> Vec<Picture> {
    let all: f32 = pictures.iter().map(|p| p.seconds).sum();
    let (mut at, mut new) = (0.0, Vec::new());
    for picture in pictures {
        let parts = (picture.seconds / GLIDES).ceil().max(1.0);
        let seconds = picture.seconds / parts;
        for _ in 0..parts as usize {
            let turn = at / all;
            let paint = |(y, row): (usize, &Vec<(char, Option<Rgb>)>)| {
                let row = row.iter().enumerate();
                row.map(|(x, (c, color))| {
                    let along = (x / 2) as f32 / 12.0 + y as f32 / 9.0 - turn;
                    (*c, color.map(|color| rainbow(color, along)))
                })
                .collect()
            };
            new.push(Picture { rows: picture.rows.iter().enumerate().map(paint).collect(), seconds });
            at += seconds;
        }
    }
    new
}

fn rainbow(color: Rgb, along: f32) -> Rgb {
    let step = (along.rem_euclid(1.0) * STEPS as f32) as usize % STEPS;
    let [light, ..] = colors::to_oklch(color);
    let foil = colors::from_oklch([light.clamp(0.7, 0.85), 0.15, 360.0 * step as f32 / STEPS as f32]);
    // Half of it is still its own color, so you know who it is.
    // Many light colors next to each other would be too pale on white.
    between([0, 1, 2].map(|i| u8::midpoint(color[i], foil[i])), 0.42, 0.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_is_typed_in_all_three_forms() {
        let text = Pack::get().read("typed.txt").unwrap();
        let (mut missing, mut wrong) = (Vec::new(), Vec::new());
        for id in Pack::get().ids() {
            for form in Form::ALL {
                let who = format!("{id} {}", form.file());
                let Some(typed) = Typed::find(&text, id, form) else {
                    missing.push(who);
                    continue;
                };
                let (wide, high) = (typed.rows.iter().map(Vec::len).max().unwrap_or(0), typed.rows.len());
                if !(1..=WIDEST).contains(&wide) || !(1..HIGHEST).contains(&high) {
                    wrong.push(format!("{who} is {wide} by {high}, and 28 by 8 is the most"));
                }
                if !typed.rows.iter().flatten().any(|(_, role)| *role == Role::Eyes) {
                    wrong.push(format!("{who} has no eyes"));
                }
                if !typed.rows.iter().flatten().all(|(c, _)| matches!(c, ' '..='~')) {
                    wrong.push(format!("{who} isn't only ASCII"));
                }
            }
        }
        assert!(
            missing.is_empty(),
            "nobody has typed {}. Type them into crates/clankemon-art/data/typed.txt, as docs/program/terminal.md says",
            missing.join(", ")
        );
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn every_picture_of_one_has_the_same_size() {
        let mut all = vec![Typed::somebody(), Typed::nobody()];
        all.extend(Pack::get().ids().iter().filter_map(|id| Typed::of(id, Form::Last)));
        for typed in all {
            let pictures: Vec<_> = Move::ALL.iter().flat_map(|does| typed.acts(*does)).collect();
            let size = |p: &Picture| (p.rows.len(), p.rows[0].len());
            let (high, wide) = size(&pictures[0]);
            assert!(wide <= WIDEST && high <= HIGHEST, "{wide} by {high}");
            for p in &pictures {
                assert_eq!(size(p), (high, wide));
                assert!(p.rows.iter().all(|row| row.len() == wide) && p.seconds > 0.0);
            }
        }
        for is_soon in [false, true] {
            let egg = Egg { shell: [200, 100, 50], pattern: [20, 30, 40], is_soon };
            for p in Move::ALL.iter().flat_map(|does| egg.acts(*does)).chain(egg.hatches()) {
                assert_eq!((p.rows.len(), p.rows[0].len()), (6, 11));
            }
            assert!(egg.acts(Move::NeedsYou)[0].rows[0].iter().any(|(c, _)| *c == '!'));
        }
    }

    #[test]
    fn it_does_everything_with_its_eyes_and_a_sign() {
        let text = |p: &Picture| {
            let line = |row: &Vec<(char, _)>| row.iter().map(|(c, _)| *c).collect::<String>();
            p.rows.iter().map(|row| line(row).trim_end().to_string()).collect::<Vec<_>>()
        };
        let tugg = Typed::of("tugg", Form::Baby).unwrap();
        let still = ["", "  ' _.._", " (o o)||)", "  \\_-_'/", "   U  U"];
        let first = |does| text(&tugg.acts(does)[0]);
        assert_eq!(first(Move::Idle), still);
        assert_eq!(text(&tugg.acts(Move::Idle)[1])[2], " (- -)||)");
        assert_eq!(first(Move::NeedsYou)[..3], ["      !", "  ' _.._", " (O O)||)"]);
        assert_eq!(first(Move::Stuck)[2], " (x x)||)");
        assert_eq!(text(&tugg.acts(Move::Sleeping)[2])[0], "      zZz");
        assert_eq!(first(Move::Celebrating)[..2], ["  ' _.._", " (^ ^)||)"]);
    }

    #[test]
    fn rare_colors_and_a_holo_only_change_its_colors() {
        let tugg = Typed::of("tugg", Form::Grown).unwrap();
        let look = Look { has_rare_colors: true, ..Look::default() };
        let rare = tugg.clone().looks("tugg", &look);
        assert_eq!(rare.rows, tugg.rows);
        assert_ne!(rare.colors, tugg.colors);
        let seconds = |all: &[Picture]| all.iter().map(|p| p.seconds).sum::<f32>();
        let (plain, holo) = (tugg.acts(Move::Idle), shimmers(tugg.acts(Move::Idle)));
        assert!((seconds(&plain) - seconds(&holo)).abs() < 0.01 && holo.len() > plain.len());
        assert_ne!(holo[0], holo[2]);
    }

    #[test]
    fn a_color_can_be_read_on_dark_and_on_light() {
        assert!(readable([0, 0, 0]).iter().all(|c| *c > 90));
        assert!(readable([255, 255, 255]).iter().all(|c| *c < 220));
        assert_eq!(readable([120, 160, 90]), [120, 160, 90]);
    }
}
