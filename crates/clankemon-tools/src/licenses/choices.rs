//! What `license = "MIT OR (ISC AND Zlib)"` means.

use std::{iter::Peekable, vec::IntoIter};

type Words = Peekable<IntoIter<String>>;

/// Every set of licenses that's enough. The one above is `[[MIT], [ISC, Zlib]]`.
pub fn choices(license: &str) -> Option<Vec<Vec<String>>> {
    let spaced = license.replace('/', " OR ").replace('(', " ( ").replace(')', " ) ");
    let words: Vec<_> = spaced.split_whitespace().map(String::from).collect();
    let mut words = words.into_iter().peekable();
    let found = either(&mut words)?;
    words.next().is_none().then_some(found)
}

fn either(words: &mut Words) -> Option<Vec<Vec<String>>> {
    let mut found = both(words)?;
    while words.next_if(|word| word == "OR").is_some() {
        found.extend(both(words)?);
    }
    Some(found)
}

fn both(words: &mut Words) -> Option<Vec<Vec<String>>> {
    let mut found = one(words)?;
    while words.next_if(|word| word == "AND").is_some() {
        let more = one(words)?;
        let with = |a: &Vec<String>| more.iter().map(|b| joined(a, b)).collect::<Vec<_>>();
        found = found.iter().flat_map(with).collect();
    }
    Some(found)
}

fn joined(a: &[String], b: &[String]) -> Vec<String> {
    let mut all = [a, b].concat();
    all.sort();
    all.dedup();
    all
}

fn one(words: &mut Words) -> Option<Vec<Vec<String>>> {
    let mut word = words.next()?;
    if word == "(" {
        let found = either(words)?;
        return (words.next()? == ")").then_some(found);
    }
    if words.next_if(|word| word == "WITH").is_some() {
        word = format!("{word} WITH {}", words.next()?);
    }
    Some(vec![vec![word]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_way_to_have_a_fine_license_is_found() {
        for (license, expected) in [
            ("MIT", vec!["MIT"]),
            ("MIT/Apache-2.0", vec!["MIT", "Apache-2.0"]),
            ("MIT OR (Zlib AND ISC)", vec!["MIT", "ISC+Zlib"]),
            ("(MIT OR Apache-2.0) AND Unicode-3.0", vec!["MIT+Unicode-3.0", "Apache-2.0+Unicode-3.0"]),
            ("Apache-2.0 WITH LLVM-exception", vec!["Apache-2.0 WITH LLVM-exception"]),
        ] {
            let found: Vec<_> = choices(license).unwrap().iter().map(|choice| choice.join("+")).collect();
            assert_eq!(found, expected, "{license}");
        }
    }

    #[test]
    fn what_makes_no_sense_isnt_a_license() {
        for license in ["", "MIT OR", "(MIT", "MIT ISC", "MIT WITH"] {
            assert_eq!(choices(license), None, "{license}");
        }
    }
}
