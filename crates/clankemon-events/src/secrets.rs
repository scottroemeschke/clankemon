//! Takes out what looks like a key or a password, before anything is sent or gets into a log. It can miss things. So
//! files that usually hold keys are never read in the first place, see [`crate::settings`].

use std::sync::LazyLock;

use regex::{Captures, Regex};

const REMOVED: &str = "[removed]";

static PATTERNS: LazyLock<Vec<(Regex, String)>> = LazyLock::new(|| {
    let all = [
        (r"-----BEGIN[\s\S]*?(-----END[^\n]*|$)", REMOVED.to_string()),
        // Keys that say what they are.
        (
            r"\b(?:sk|pk|rk|ghp|gho|ghs|ghu|github_pat|glpat|xox[a-z]|AKIA|ASIA|AIza|eyJ|whsec|npm|phc|phx|sntrys?|sbp|hf)[-_A-Za-z0-9.]{14,}",
            REMOVED.into(),
        ),
        (r"(?i)\b(bearer|basic)\s+[^\s\x22']{8,}", format!("$1 {REMOVED}")),
        // PASSWORD=x, "api_key": "x", --token x
        (
            r#"(?i)((?:key|token|secret|passw(?:or)?d|pwd|auth|cookie|credential|dsn)[\w-]*["']?(?:\s*[:=]\s*|\s+)["']?)([^\s"',;]{6,})"#,
            String::new(),
        ),
        // https://user:password@host
        (r"(\w+://)[^/\s:@]+:[^/\s@]+@", format!("$1{REMOVED}@")),
        (r"[\w.+-]+@[A-Za-z][\w-]*\.[\w.]+", "[email]".into()),
        (r"\b(?:\d[ -]?){14,18}\d\b", "[number]".into()),
        (r"[A-Za-z0-9+_=-]{24,}", String::new()),
    ];
    all.into_iter().map(|(p, with)| (Regex::new(p).expect("a valid pattern"), with)).collect()
});

pub fn remove(text: &str) -> String {
    let mut text = text.to_string();
    for (i, (pattern, with)) in PATTERNS.iter().enumerate() {
        text = match (with.is_empty(), i) {
            (false, _) => pattern.replace_all(&text, with.as_str()).into_owned(),
            (true, 3) => pattern.replace_all(&text, after_a_name).into_owned(),
            (true, _) => pattern.replace_all(&text, long_and_random).into_owned(),
        };
    }
    text
}

/// "The token expired" is a normal sentence. A value has a sign before it, or a number or symbol in it.
fn after_a_name(found: &Captures) -> String {
    let (name, value) = (&found[1], &found[2]);
    let is_set = name.contains([':', '=']);
    let is_odd = value.chars().any(|c| c.is_ascii_digit()) && value.chars().any(char::is_alphabetic);
    if is_set || is_odd { format!("{name}{REMOVED}") } else { found[0].into() }
}

/// Long names of files and functions have words in them. Random text switches between kinds of letters.
fn long_and_random(found: &Captures) -> String {
    let text = &found[0];
    let kind = |c: char| match c {
        '0'..='9' => 0,
        'a'..='z' => 1,
        'A'..='Z' => 2,
        _ => 3,
    };
    let kinds: Vec<_> = text.chars().map(kind).filter(|k| *k != 3).collect();
    let switches = kinds.windows(2).filter(|w| w[0] != w[1]).count();
    let has_digits = kinds.contains(&0);
    if has_digits && switches * 4 >= kinds.len() { REMOVED.into() } else { text.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_passwords_are_removed() {
        // All of them are made up.
        for (text, secret) in [
            ("export OPENAI_KEY=sk-proj-abcdefghij1234567890", "abcdefghij"),
            ("Authorization: Bearer abc.def-123456", "def-123456"),
            ("curl -H 'Authorization: Basic dXNlcjpwYXNz' x", "dXNlcjpw"),
            (r#"{"password": "hunter22"}"#, "hunter22"),
            ("mysql --password s3cretpw db", "s3cretpw"),
            ("postgres://admin:letmein@db/x", "letmein"),
            ("token ghp_aB3dE5fG7hI9jK1lM3nO5pQ7", "aB3dE5"),
            ("id a8F3kd92LsP0qWz71MnBv5Tx", "a8F3kd92"),
            ("write to jo.doe@example.com", "jo.doe"),
            ("card 4111 1111 1111 1111", "1111 1111"),
            ("-----BEGIN PRIVATE KEY-----\nMIIabc\n-----END PRIVATE KEY-----", "MIIabc"),
        ] {
            let clean = remove(text);
            assert!(!clean.contains(secret), "{text} became {clean}");
        }
    }

    #[test]
    fn ordinary_text_stays() {
        for text in [
            "The token expired again, so the login test fails",
            "npm test: 1 failed, 47 passed in 3.2s",
            "Read: src/components/NavigationSidebarContainer.tsx",
            "cargo test it_falls_asleep_and_wakes_up_after_30_minutes",
            "git push --force origin main",
            "keyboard shortcuts: press the key twice",
        ] {
            assert_eq!(remove(text), text);
        }
    }
}
