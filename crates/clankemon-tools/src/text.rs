//! Small things for text.

/// A pattern that's always the same, so it's only read once.
macro_rules! pattern {
    ($text:expr) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($text).expect("it's tested"));
        &*PATTERN
    }};
}
pub(crate) use pattern;

/// A number with at most this many digits that count, and no zeros at the end.
pub fn short(x: f64, digits: usize) -> String {
    let exact = format!("{:.*e}", digits - 1, x);
    let (_, power) = exact.split_once('e').expect("it always has one");
    let power: i32 = power.parse().expect("it's a whole number");
    let text = format!("{:.*}", (digits as i32 - 1 - power).max(0) as usize, x);
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').into() } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_number_has_no_zeros_at_the_end() {
        for (x, expected) in [
            (0.0, "0"),
            (400.0, "400"),
            (0.945, "0.945"),
            (1.0499999, "1.05"),
            (12.5, "12.5"),
            (0.04, "0.04"),
        ] {
            assert_eq!(short(x, 3), expected);
        }
        assert_eq!(short(445.25, 6), "445.25");
    }
}
