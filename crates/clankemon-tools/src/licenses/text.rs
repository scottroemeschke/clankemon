//! Reads the texts of licenses, and tells apart what's the same for many and whom it belongs to.

use std::{fs, path::Path};

use anyhow::{Context as _, Result};

use super::sign_of;
use crate::text::pattern;

/// Some old ones aren't in UTF-8, but in what Windows used before.
pub fn read(path: &Path) -> Result<String> {
    let data = fs::read(path).with_context(|| format!("{}", path.display()))?;
    let text = match String::from_utf8(data) {
        Ok(text) => text.trim_start_matches('\u{feff}').to_owned(),
        Err(wrong) => wrong.into_bytes().into_iter().map(from_windows).collect(),
    };
    Ok(text.replace("\r\n", "\n"))
}

fn from_windows(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{fffd}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{fffd}', 'Ž', '\u{fffd}',
        '\u{fffd}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{fffd}', 'ž', 'Ÿ',
    ];
    match byte {
        0x80..0xa0 => HIGH[usize::from(byte - 0x80)],
        _ => byte.into(),
    }
}

/// Only its words, in small letters, so that two texts can be compared.
pub fn plain(text: &str) -> String {
    let words =
        pattern!("[\\s*#=_`\"\u{201c}\u{201d}-]+").replace_all(&text.to_lowercase(), " ").into_owned();
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn is_gpl(text: &str) -> bool {
    pattern!("^(gnu )?(affero |lesser |library )?general public license").is_match(&plain(text))
}

/// Whether it allows something, as licenses do. "Licensed under the MIT or…" only names one.
pub fn grants(text: &str) -> bool {
    let allows = pattern!("(?i)redistributions? (and use|in binary)|permission (is hereby|to use)");
    let names = pattern!(r"(?i)licensed under (the|an?) (mit|bsd|isc)\b( or)?");
    allows.is_match(text) || names.captures_iter(text).any(|found| found.get(3).is_none())
}

/// "Copyright 2020 Somebody", and not a sentence about copyright.
fn says_whose(line: &str) -> bool {
    let start = pattern!(r"(?i)^\W*(copyright\b|\(c\)|©)");
    let about = pattern!(r"(?i)notice|license|holders? (and|be)|owner|\[yyyy\]|\{yyyy\}|<year>");
    let whose = pattern!(r"(?i)\d{4}|\(c\)|©|authors|contributors|developers|project");
    start.find(line).is_some_and(|start| {
        let rest = &line[start.end()..];
        whose.is_match(rest) && !about.is_match(rest)
    })
}

/// Old texts also have page breaks.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\n', '\r', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}', '\u{2029}'])
}

/// Who it belongs to, and the rest, which is the same for many.
pub fn split(text: &str) -> (Vec<String>, String) {
    let top: String = text.chars().take(400).collect();
    let is_apache = sign_of("Apache-2.0").is_some_and(|sign| plain(&top).contains(sign));
    let (mut owners, mut rest) = (Vec::new(), Vec::new());
    // Only at the top: further down, it says who a part belongs to. Apache has it at the bottom.
    let mut is_top = true;
    for line in lines(text.trim_matches('\n')).map(str::trim_end) {
        if (is_apache || is_top) && owners.len() < 12 && says_whose(line) {
            let words = line.trim_matches([' ', '*', '#', '-', '/']).split_whitespace();
            owners.push(words.collect::<Vec<_>>().join(" "));
        } else {
            rest.push(line);
        }
        is_top &= !grants(line) && line.chars().count() <= 100;
    }
    let mut rest = rest.join("\n").trim_matches('\n').to_owned();
    if is_apache {
        // How to use the license for your own work.
        let how = pattern!(r"(?s)\n\s*APPENDIX: How to apply.*?limitations under the License\.");
        rest = how.replace_all(&rest, "").trim_end().to_owned();
    }
    (owners, pattern!(r"\n{3,}").replace_all(&rest, "\n\n").into_owned())
}

/// The same for two texts that only differ in their title, their spaces and their quotes.
pub fn key(text: &str) -> String {
    let words =
        pattern!("['\u{2018}\u{2019},.;:<>()\\[\\]]").replace_all(&plain(text), "").replace("https", "http");
    let title = pattern!(
        r"^(?:the )?(?:mit|isc|bsd|zlib|apache)[\w /]{0,30}?license(?: mit)?(?: all rights reserved)? (permission|redistribution|version)"
    );
    title.replace(&words, "$1").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whose_it_is_isnt_part_of_the_text() {
        let text = "The MIT License\n\n/* Copyright (c) 2020 Somebody */\n * (c) is a sign\n\n\n\nPermission is hereby granted\nCopyright 2021 Not at the top";
        let (owners, rest) = split(text);
        assert_eq!(owners, ["Copyright (c) 2020 Somebody"]);
        assert_eq!(
            rest,
            "The MIT License\n\n * (c) is a sign\n\nPermission is hereby granted\nCopyright 2021 Not at the top"
        );
    }

    #[test]
    fn a_sentence_about_copyright_names_nobody() {
        for line in [
            "Copyright [yyyy] [name of copyright owner]",
            "copyright notice 2020",
            "Copyright law",
            "Who: 2020",
        ] {
            assert!(!says_whose(line), "{line}");
        }
        assert!(says_whose("// © 2020 Somebody"));
    }

    #[test]
    fn titles_and_quotes_make_no_difference() {
        assert_eq!(
            key("# The MIT License (MIT)\n\nPermission is “granted” here."),
            key("Permission is \"granted\" here")
        );
        assert_ne!(key("Permission is granted"), key("Permission is granted twice"));
    }

    #[test]
    fn only_a_license_grants_something() {
        assert!(grants("Permission is hereby granted"));
        assert!(grants("Licensed under the MIT license."));
        assert!(!grants("Licensed under the MIT or Apache license"));
    }

    #[test]
    fn old_files_can_be_read() {
        assert_eq!([0x41, 0x93, 0xe9].map(from_windows), ['A', '“', 'é']);
    }
}
