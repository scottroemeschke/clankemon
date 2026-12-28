//! What a turn was about, without an AI model: by the words in it. It's often wrong, but nothing leaves the
//! computer, and it costs nothing. How to write the words is at the top of `data/guess.toml`.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::LazyLock,
};

use clankemon_turns::Turn;
use serde::Deserialize;

use crate::state;

/// What you said yourself counts more than what the agent did and answered.
const YOURS: f64 = 3.0;
const ANSWER: f64 = 1.5;
const STEPS: f64 = 2.0;
/// The agent often repeats a word of yours. That doesn't say much more.
const REPEATED: f64 = 0.5;
/// How much each list counts.
const ASKS: f64 = 9.0;
const SURE: f64 = 6.0;
const LIKELY: f64 = 3.0;
const HINT: f64 = 1.0;
const DID: f64 = 6.0;
/// The strongest word counts fully, and each further one less. So many weak words don't beat a clear one.
const NEXT: f64 = 0.7;
/// With less than that, it's better to say that we don't know. The same if the second one is nearly as likely.
const ENOUGH: f64 = 10.0;
const AHEAD: f64 = 2.0;
/// The start of a step has the tool and the file or the command.
const LONGEST_STEP: usize = 200;

#[derive(Deserialize)]
struct Category {
    id: String,
    asks: Vec<String>,
    sure: Vec<String>,
    likely: Vec<String>,
    hint: Vec<String>,
    did: Vec<String>,
}

/// One entry of a list. All its parts have to be there, in any order.
struct Word {
    text: String,
    category: usize,
    counts: f64,
    parts: Vec<Vec<Piece>>,
}

#[derive(Debug, PartialEq)]
enum Piece {
    Is(String),
    /// `docker*`
    Starts(String),
    /// `#` is any number, and `#gb` is a number with that at its end.
    Number(String),
}

/// The words of all categories, by what they start with. So each text is only read once.
struct Words {
    all: Vec<Word>,
    by_start: HashMap<String, Vec<(usize, usize)>>,
}

struct Lists {
    ids: Vec<String>,
    said: Words,
    did: Words,
}

static ALL: LazyLock<Lists> = LazyLock::new(|| {
    let mut all: HashMap<String, Vec<Category>> =
        toml::from_str(include_str!("../data/guess.toml")).expect("a test reads this file");
    Lists::new(all.remove("category").expect("a test reads this file"))
});

/// The id of a category, or `None` if no word gives it away.
pub fn guess(turn: &Turn) -> Option<&'static str> {
    let all = reasons(turn);
    let (first, second) = (all.first()?, all.get(1).map_or(0.0, |r| r.score));
    (first.score >= ENOUGH && first.score - second >= AHEAD).then_some(first.category)
}

/// Why a category could be right. `examples/guess.rs` shows it, so that you see which word to correct.
#[derive(Debug)]
pub struct Reason {
    pub category: &'static str,
    pub score: f64,
    /// With how much each one counted, the strongest first.
    pub words: Vec<(&'static str, f64)>,
}

/// All categories with at least one word, the likeliest first.
pub fn reasons(turn: &Turn) -> Vec<Reason> {
    let lists = &*ALL;
    let mut found: Vec<Vec<(&'static str, f64)>> = vec![vec![]; lists.ids.len()];
    let yours = lists.said.find(&state::user(turn).join("\n"));
    let answer = lists.said.find(&state::agent(turn));
    let steps: Vec<String> = turn.steps.iter().map(|s| s.text.chars().take(LONGEST_STEP).collect()).collect();
    for word in &yours {
        found[word.category].push((&word.text, word.counts * YOURS));
    }
    let said: HashSet<_> = yours.iter().map(|w| (w.category, w.text.as_str())).collect();
    for word in answer {
        let again = if said.contains(&(word.category, word.text.as_str())) { REPEATED } else { 1.0 };
        found[word.category].push((&word.text, word.counts * ANSWER * again));
    }
    for word in lists.did.find(&steps.join("\n")) {
        found[word.category].push((&word.text, word.counts * STEPS));
    }
    let mut all: Vec<_> = lists.ids.iter().zip(found).filter(|(_, words)| !words.is_empty()).collect();
    for (_, words) in &mut all {
        words.sort_by(|a, b| b.1.total_cmp(&a.1));
    }
    let score = |words: &[(&str, f64)]| words.iter().rev().fold(0.0, |sum, (_, counts)| sum * NEXT + counts);
    let mut all: Vec<_> =
        all.into_iter().map(|(id, words)| Reason { category: id, score: score(&words), words }).collect();
    all.sort_by(|a, b| b.score.total_cmp(&a.score));
    all
}

impl Lists {
    fn new(categories: Vec<Category>) -> Self {
        // A word that fits many categories says less about each of them.
        let mut fits: HashMap<&str, f64> = HashMap::new();
        for c in &categories {
            for word in [&c.asks, &c.sure, &c.likely, &c.hint].into_iter().flatten() {
                *fits.entry(word).or_default() += 1.0;
            }
        }
        let (mut said, mut did) = (vec![], vec![]);
        for (category, c) in categories.iter().enumerate() {
            let new =
                |text: &String, counts| Word { text: text.clone(), category, counts, parts: parts(text) };
            for (list, counts) in [(&c.asks, ASKS), (&c.sure, SURE), (&c.likely, LIKELY), (&c.hint, HINT)] {
                said.extend(list.iter().map(|w| new(w, counts / fits[w.as_str()].sqrt())));
            }
            did.extend(c.did.iter().map(|w| new(w, DID)));
        }
        let ids = categories.into_iter().map(|c| c.id).collect();
        Self { ids, said: Words::new(said), did: Words::new(did) }
    }
}

impl Words {
    fn new(all: Vec<Word>) -> Self {
        let mut by_start: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        for (w, word) in all.iter().enumerate() {
            for (p, part) in word.parts.iter().enumerate() {
                let start = match &part[0] {
                    Piece::Is(text) => text.clone(),
                    Piece::Starts(text) => format!("{text}*"),
                    Piece::Number(end) => format!("#{end}"),
                };
                by_start.entry(start).or_default().push((w, p));
            }
        }
        Self { all, by_start }
    }

    /// The words that are in a text. A place in it only counts once for each category, for the strongest word there:
    /// "docker image" isn't also "docker".
    fn find(&self, text: &str) -> Vec<&Word> {
        let text = pieces(text);
        let mut places: HashMap<usize, Vec<Vec<Range<usize>>>> = HashMap::new();
        for (at, piece) in text.iter().enumerate() {
            for (w, p) in starts(piece).iter().filter_map(|start| self.by_start.get(start)).flatten() {
                let part = &self.all[*w].parts[*p];
                let rest = text.get(at..at + part.len());
                if rest.is_some_and(|rest| part.iter().zip(rest).all(|(piece, text)| piece.fits(text))) {
                    let count = self.all[*w].parts.len();
                    places.entry(*w).or_insert_with(|| vec![vec![]; count])[*p].push(at..at + part.len());
                }
            }
        }
        let mut found: Vec<(&Word, Vec<Vec<Range<usize>>>)> = places
            .into_iter()
            .filter(|(_, parts)| parts.iter().all(|places| !places.is_empty()))
            .map(|(w, parts)| (w, together(parts)))
            .map(|(w, places)| (&self.all[w], places))
            .collect();
        let long = |places: &[Vec<Range<usize>>]| places[0].iter().map(Range::len).sum::<usize>();
        found.sort_by(|(a, at_a), (b, at_b)| {
            b.counts.total_cmp(&a.counts).then(long(at_b).cmp(&long(at_a))).then(a.text.cmp(&b.text))
        });
        let mut taken: HashSet<(usize, usize)> = HashSet::new();
        found.retain(|(word, places)| {
            let all = |place: &Vec<Range<usize>>| place.iter().cloned().flatten().collect::<Vec<_>>();
            let is_new =
                places.iter().any(|p| all(p).iter().all(|at| !taken.contains(&(word.category, *at))));
            if is_new {
                taken.extend(places.iter().flat_map(all).map(|at| (word.category, at)));
            }
            is_new
        });
        found.into_iter().map(|(word, _)| word).collect()
    }
}

/// Each place of a word. If it has several parts, only the first place of each counts.
fn together(parts: Vec<Vec<Range<usize>>>) -> Vec<Vec<Range<usize>>> {
    match parts.len() {
        1 => parts.into_iter().flatten().map(|place| vec![place]).collect(),
        _ => vec![parts.into_iter().map(|places| places[0].clone()).collect()],
    }
}

impl Piece {
    fn fits(&self, text: &str) -> bool {
        match self {
            Self::Is(this) => text == this,
            Self::Starts(this) => text.starts_with(this),
            Self::Number(end) => number_end(text) == Some(end),
        }
    }
}

/// What comes after the digits, such as "gb" in "80gb". Nothing if it doesn't start with a digit.
fn number_end(text: &str) -> Option<&str> {
    let end = text.trim_start_matches(|c: char| c.is_ascii_digit());
    (end.len() < text.len()).then_some(end)
}

/// Everything in `by_start` that a piece of a text can be.
fn starts(text: &str) -> Vec<String> {
    let mut all = vec![text.to_string()];
    all.extend(number_end(text).map(|end| format!("#{end}")));
    all.extend(text.char_indices().map(|(at, c)| format!("{}*", &text[..at + c.len_utf8()])));
    all
}

/// Whole words, single other characters, and one space for any number of them. So "ci" isn't found in "decide".
fn pieces(text: &str) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    let mut is_word = false;
    for c in text.to_lowercase().chars() {
        let c = if c.is_whitespace() { ' ' } else { c };
        match all.last_mut() {
            Some(last) if is_word && c.is_alphanumeric() => last.push(c),
            Some(last) if c == ' ' && last == " " => {}
            _ => all.push(if c == '’' { "'".into() } else { c.into() }),
        }
        is_word = c.is_alphanumeric();
    }
    all
}

fn parts(word: &str) -> Vec<Vec<Piece>> {
    let one = |part: &str| {
        let mut all: Vec<Piece> = vec![];
        for text in pieces(part) {
            match (text.as_str(), all.last_mut()) {
                ("*", Some(Piece::Is(last))) if last.ends_with(char::is_alphanumeric) => {
                    let last = std::mem::take(last);
                    all.pop();
                    all.push(Piece::Starts(last));
                }
                ("#", _) => all.push(Piece::Number(String::new())),
                (end, Some(Piece::Number(last)))
                    if last.is_empty() && end.starts_with(char::is_alphanumeric) =>
                {
                    *last = text;
                }
                _ => all.push(Piece::Is(text)),
            }
        }
        all
    };
    match word.contains(" + ") {
        true => word.split(" + ").map(|part| one(part.trim())).collect(),
        // A space at the end belongs to it: "git " isn't ".git".
        false => vec![one(word)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(text: &str) -> Turn {
        let mut turn = Turn::default();
        turn.user.push(text.into());
        turn
    }

    fn has(text: &str, word: &str) -> bool {
        let word = Word { text: word.into(), category: 0, counts: 1.0, parts: parts(word) };
        !Words::new(vec![word]).find(text).is_empty()
    }

    fn read() -> Vec<Category> {
        let mut all: HashMap<String, Vec<Category>> =
            toml::from_str(include_str!("../data/guess.toml")).unwrap();
        all.remove("category").unwrap()
    }

    #[test]
    fn there_are_words_for_every_category() {
        #[derive(Deserialize)]
        struct All {
            category: Vec<clankemon_core::Category>,
        }
        let all: All = toml::from_str(include_str!("../../clankemon-core/data/categories.toml")).unwrap();
        let mut wanted: Vec<_> = all.category.iter().map(|c| c.id.clone()).collect();
        let lists = read();
        let mut there: Vec<_> = lists.iter().map(|c| c.id.clone()).collect();
        wanted.sort_unstable();
        there.sort_unstable();
        assert_eq!(wanted, there);
        for c in &lists {
            let mut before = HashSet::new();
            for word in [&c.asks, &c.sure, &c.likely, &c.hint].into_iter().flatten() {
                assert_eq!(*word, word.to_lowercase());
                assert!(before.insert(word), "{word} is twice in {}", c.id);
                assert!(
                    parts(word).iter().all(|p| !p.is_empty() && !p.contains(&Piece::Is("*".into()))),
                    "{word}"
                );
            }
        }
    }

    #[test]
    fn it_only_finds_whole_words() {
        assert!(has("the ci is red", "ci") && !has("we decide", "ci"));
        assert!(has("Dockerfile", "docker*") && has("src/cart.test.ts", ".test."));
        assert!(has("takes  6 seconds", "takes # seconds") && has("it's 80GB", "#gb") && !has("s3", "#"));
        assert!(has("why is it so slow", "slow + why") && !has("so slow", "slow + why"));
        assert_eq!(guess(&says("The Docker image is 2 GB")), Some("containers"));
        assert_eq!(guess(&says("hm, okay")), None);
        assert_eq!(guess(&Turn::default()), None);
    }

    #[test]
    fn a_place_counts_once_and_a_word_of_many_kinds_counts_less() {
        let word = |text: &str, counts| Word { text: text.into(), category: 0, counts, parts: parts(text) };
        let words = Words::new(vec![word("docker", 1.0), word("docker image", 1.0), word("gb", 1.0)]);
        let found = |text| words.find(text).iter().map(|w| w.text.as_str()).collect::<Vec<_>>();
        assert_eq!(found("the docker image has 2 gb"), ["docker image", "gb"]);
        assert_eq!(found("the docker image, by docker"), ["docker image", "docker"]);

        let lists = |id: &str, sure: &[&str]| Category {
            id: id.into(),
            sure: sure.iter().map(|w| w.to_string()).collect(),
            asks: vec![],
            likely: vec![],
            hint: vec![],
            did: vec![],
        };
        let lists = Lists::new(vec![lists("a", &["index", "query"]), lists("b", &["index"])]);
        let counts: Vec<_> = lists.said.all.iter().map(|w| w.counts).collect();
        assert!(counts[0] < SURE && counts[1] == SURE && counts[0] == counts[2]);
    }

    /// Whoever changes the words sees with `examples/guess.rs` what's better and worse. The words were written with
    /// the first ones in mind. Nobody looked at the last ones, so they show how good it really is.
    #[test]
    fn it_is_right_often_enough() {
        right(include_str!("../examples/turns.txt"), 85);
        right(include_str!("../examples/guess-turns.txt"), 85);
        let fresh = [include_str!("../examples/fresh-turns.txt"), include_str!("../examples/last-turns.txt")];
        right(&fresh.join("\n"), 60);
    }

    fn right(turns: &str, percent: usize) {
        let (mut right, mut all) = (0, 0);
        for line in turns.lines().filter(|line| !line.is_empty() && !line.starts_with("none|")) {
            let parts: Vec<_> = line.split('|').collect();
            let mut turn = says(parts[1]);
            turn.answer = parts[2].into();
            all += 1;
            right += usize::from(guess(&turn).is_some_and(|id| parts[0].split('/').any(|p| p == id)));
        }
        println!("{right} of {all} right");
        assert!(right * 100 >= all * percent, "{right} of {all}");
    }
}
