//! How many tokens the last turn used. The hooks don't say it, but Claude Code writes it into its file of
//! the session. We only take the numbers from there.

use std::{collections::HashMap, path::Path};

use serde_json::Value;

/// A session's file can get very big. The last turn is at its end.
const END: u64 = 8 * 1024 * 1024;

pub fn of_last_turn(session_file: &Path) -> Option<u64> {
    let used = count(&super::end_of(session_file, END)?);
    (used > 0).then_some(used)
}

fn count(text: &str) -> u64 {
    // One answer is spread over several lines, which all have the same numbers.
    let mut answers = HashMap::new();
    for line in text.lines().rev() {
        // Only these two kinds matter, and reading all the others would take too long.
        let (is_answer, is_yours) = (line.contains("\"usage\""), line.contains("\"type\":\"user\""));
        if !is_answer && !is_yours {
            continue;
        }
        let Ok(entry) = serde_json::from_str::<Value>(line) else { continue };
        match entry["type"].as_str() {
            Some("assistant") => {
                let message = &entry["message"];
                let usage = &message["usage"];
                // What comes from the cache costs almost nothing, and would hide everything else.
                let kinds = ["input_tokens", "cache_creation_input_tokens", "output_tokens"];
                let tokens: u64 = kinds.iter().filter_map(|k| usage[k].as_u64()).sum();
                answers.entry(message["id"].as_str().unwrap_or_default().to_string()).or_insert(tokens);
            }
            Some("user") if is_your_message(&entry) => break,
            _ => {}
        }
    }
    answers.values().sum()
}

/// Results of tools are also marked as coming from the user.
fn is_your_message(entry: &Value) -> bool {
    let is_result = |part: &Value| part["type"] == "tool_result";
    let content = &entry["message"]["content"];
    entry["isMeta"] != true && !content.as_array().is_some_and(|parts| parts.iter().any(is_result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_each_answer_of_the_last_turn_once() {
        let answer = |id: &str, new: u64, out: u64| {
            format!(
                r#"{{"type":"assistant","message":{{"id":"{id}","content":[],"usage":{{"input_tokens":{new},"cache_creation_input_tokens":100,"cache_read_input_tokens":99999,"output_tokens":{out}}}}}}}"#
            )
        };
        let text = [
            r#"{"type":"user","message":{"content":"first"}}"#.into(),
            answer("old", 5_000, 5_000),
            r#"{"type":"user","message":{"content":[{"type":"text","text":"second"}]}}"#.into(),
            answer("a", 1, 20),
            answer("a", 1, 20),
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}}"#.into(),
            r#"{"type":"user","isMeta":true,"message":{"content":"a reminder"}}"#.into(),
            answer("b", 2, 30),
            "{\"half a line with \"usage\"".into(),
        ];
        assert_eq!(count(&text.join("\n")), 121 + 132);
        assert_eq!(count(""), 0);
    }
}
