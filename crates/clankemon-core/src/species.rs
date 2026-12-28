use std::fmt;

use serde::{Deserialize, Serialize};

/// What a clankemon is: one kind, or a hybrid of two. It carries two kinds either way, and hands down one of
/// them. It's written as `fulgo`, or `fulgo+tugg`, sorted, so both orders are the same hybrid.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Species([String; 2]);

impl Species {
    pub fn pure(kind: &str) -> Self {
        Self([kind.into(), kind.into()])
    }

    pub fn of(a: &str, b: &str) -> Self {
        Self([a.min(b).into(), a.max(b).into()])
    }

    /// Both are the same if it isn't a hybrid.
    pub fn kinds(&self) -> [&str; 2] {
        [&self.0[0], &self.0[1]]
    }

    /// It's this kind, and not a hybrid.
    pub fn is_pure(&self, kind: &str) -> bool {
        self.kinds() == [kind; 2]
    }

    pub fn is_hybrid(&self) -> bool {
        self.0[0] != self.0[1]
    }

    /// What a child of the two can be. Each of the four is equally likely, and some can be the same.
    pub fn children(&self, other: &Self) -> [Self; 4] {
        let ([a, b], [x, y]) = (self.kinds(), other.kinds());
        [Self::of(a, x), Self::of(a, y), Self::of(b, x), Self::of(b, y)]
    }
}

impl fmt::Display for Species {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [a, b] = self.kinds();
        if self.is_hybrid() { write!(f, "{a}+{b}") } else { f.write_str(a) }
    }
}

impl From<String> for Species {
    fn from(text: String) -> Self {
        match text.split_once('+') {
            Some((a, b)) => Self::of(a, b),
            None => Self::pure(&text),
        }
    }
}

impl From<Species> for String {
    fn from(species: Species) -> Self {
        species.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hybrid_is_written_as_its_two_kinds_in_order() {
        assert_eq!(Species::of("tugg", "fulgo").to_string(), "fulgo+tugg");
        assert_eq!(Species::from("tugg+fulgo".to_string()), Species::of("fulgo", "tugg"));
        assert_eq!(Species::of("tugg", "tugg"), Species::pure("tugg"));
        assert_eq!(serde_json::to_string(&Species::pure("tugg")).unwrap(), r#""tugg""#);
    }

    #[test]
    fn two_hybrids_with_a_kind_in_common_can_have_a_pure_child() {
        let children = Species::of("a", "b").children(&Species::of("b", "c")).map(|s| s.to_string());
        assert_eq!(children, ["a+b", "a+c", "b", "b+c"]);
        assert!(Species::pure("a").children(&Species::pure("b")).iter().all(|c| *c == Species::of("a", "b")));
    }
}
