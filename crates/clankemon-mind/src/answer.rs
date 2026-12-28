//! Reads what a model wrote. Small ones add words, forget brackets, or write a name instead of a number.

/// Some models write down their thoughts first.
pub(crate) fn without_thoughts(text: &str) -> &str {
    text.rsplit_once("</think>").map_or(text, |(_, rest)| rest).trim()
}

/// The value after a name, such as `true` for `done` in `{"done": true, "work": 12}`. It doesn't have to
/// be correct JSON.
pub(crate) fn field<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let low = text.to_ascii_lowercase();
    low.match_indices(name).find_map(|(at, _)| {
        let is_whole = !low[..at].ends_with(|c: char| c.is_alphanumeric());
        let rest = text[at + name.len()..].trim_start_matches(['"', '\'', '*', '`']).trim_start();
        let value = rest.strip_prefix(':').filter(|_| is_whole)?;
        let value = value.trim_start_matches(|c: char| c.is_whitespace() || "\"'*`[".contains(c));
        let end = value.find(['"', '\'', ',', '}', ']', '\n']).unwrap_or(value.len());
        Some(value[..end].trim())
    })
}

pub(crate) fn yes(text: &str) -> Option<bool> {
    let first = text.split(|c: char| !c.is_alphanumeric()).find(|w| !w.is_empty())?;
    match first.to_lowercase().as_str() {
        "true" | "yes" | "1" => Some(true),
        "false" | "no" | "0" => Some(false),
        _ => None,
    }
}

pub(crate) fn is_none(text: &str) -> bool {
    ["", "0", "none", "null", "nothing", "no"].contains(&plain(text).as_str())
}

/// Finds a name, an id such as `code-review`, or a number that starts at 1. Gives back its place in the
/// list.
pub(crate) fn one_of(text: &str, names: &[&str]) -> Option<usize> {
    let text = without_thoughts(text);
    let number = |word: &str| word.parse().ok().filter(|n| (1..=names.len()).contains(n)).map(|n| n - 1);
    let mut words = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    if let Some(at) = words.clone().next().and_then(number) {
        return Some(at);
    }
    let whole = format!(" {} ", plain(text));
    let named = (0..names.len()).filter(|i| whole.contains(&format!(" {} ", plain(names[*i]))));
    // "AI features and prompts" is a better match than "Product".
    named.max_by_key(|i| names[*i].len()).or_else(|| words.find_map(number))
}

/// Only its words, in small letters. So it doesn't matter how something is written.
pub(crate) fn plain(text: &str) -> String {
    let words = text.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty());
    words.collect::<Vec<_>>().join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 4] = ["Product", "Bugs", "AI features and prompts", "Git and version control"];

    #[test]
    fn an_answer_is_understood_however_a_small_model_writes_it() {
        for text in [
            r#"{"done": true, "work": 2}"#,
            "```json\n{\n  \"done\": true,\n  \"work\": \"2\"\n}\n```",
            "Sure! Here is the JSON: {'done': true, 'work': 'Bugs'}. I hope it helps, 100%.",
            r#"{"done": "yes", "work": "2. Bugs"}"#,
            r#"{"done": true, "work": ["bugs"]}"#,
            "**Done**: Yes\n**Work**: Bugs",
            r#"{"done": true, "work": 2"#,
        ] {
            assert_eq!(field(text, "done").and_then(yes), Some(true), "{text}");
            assert_eq!(field(text, "work").and_then(|w| one_of(w, &NAMES)), Some(1), "{text}");
        }
    }

    #[test]
    fn a_name_or_an_id_is_as_good_as_a_number() {
        assert_eq!(one_of("git-and-version-control", &NAMES), Some(3));
        assert_eq!(one_of("AI features and prompts, for a product", &NAMES), Some(2));
        assert_eq!(one_of("The answer is 4.", &NAMES), Some(3));
        assert_eq!(one_of("<think>1? 3?</think>2", &NAMES), Some(1));
        for text in ["0", "5", "none", "debugs", ""] {
            assert_eq!(one_of(text, &NAMES), None, "{text}");
        }
        assert!(is_none("None") && is_none("0") && !is_none("Bugs"));
    }
}
