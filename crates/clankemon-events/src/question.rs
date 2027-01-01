//! Finds out if an agent ended its turn with a question. No AI: only the last sentence counts.

/// Whether the last sentence is a question. The answers that you can choose from may follow it as a list.
pub fn is_last(answer: &str) -> bool {
    let mut lines = answer.lines().rev().map(str::trim).filter(|line| !line.is_empty());
    let Some(last) = lines.next() else { return false };
    if is_question(last) || !is_choice(last) {
        return is_question(last);
    }
    // "## What changed?" above a list is a title, and not for you.
    lines.find(|line| !is_choice(line)).is_some_and(|line| is_question(line) && !line.starts_with('#'))
}

fn is_question(line: &str) -> bool {
    // "**Should I push it?**" is one too, and so is "(or not?)".
    let around = |c: char| c.is_whitespace() || "*_`~\"')]\u{201d}\u{2019}\u{bb}".contains(c);
    line.trim_end_matches(around).ends_with(['?', '\u{ff1f}', '\u{61f}'])
}

/// One line of a list: "- Yes", "* Yes", "1. Yes", "2) No" or "A) Both".
fn is_choice(line: &str) -> bool {
    let Some((mark, _)) = line.split_once(' ') else { return false };
    let mark = mark.trim_matches('*');
    let is_short = |name: &str| {
        let is_number = !name.is_empty() && name.len() <= 2 && name.chars().all(|c| c.is_ascii_digit());
        is_number || name.len() == 1 && name.chars().all(|c| c.is_ascii_alphabetic())
    };
    // Nothing is left of "*".
    matches!(mark, "-" | "\u{2022}" | "") || mark.strip_suffix(['.', ')']).is_some_and(is_short)
}

#[cfg(test)]
mod tests {
    use super::is_last;

    #[test]
    fn these_ask_you() {
        for answer in [
            "Should I push it?",
            "All tests pass.\n\nWant me to open a pull request?\n",
            "It's done. **Should I push it?**",
            "Which one do you want? (A or B?)",
            "Which one?\n\n- The small one\n- The big one",
            "Which one?\n1. The small one\n2. The big one\n",
            "Which one?\n**A)** The small one\n**B)** The big one",
            "Two things are open:\n- Should it be red?\n- Should it be big?",
            "\u{3069}\u{3046}\u{3057}\u{307e}\u{3059}\u{304b}\u{ff1f}",
        ] {
            assert!(is_last(answer), "{answer}");
        }
    }

    #[test]
    fn these_dont() {
        for answer in [
            "",
            "Done.",
            "Why did it fail? The port was taken. I fixed it.",
            "You asked: why?\n\nBecause the port was taken.",
            "I changed three things:\n- The port\n- The name\n- The test",
            "- The port\n- The name",
            "## What changed?\n- The port\n- The name",
            "Run this:\n```sh\nls *.r?\n```",
        ] {
            assert!(!is_last(answer), "{answer}");
        }
    }
}
