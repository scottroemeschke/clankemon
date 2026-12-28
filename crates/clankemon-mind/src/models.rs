//! Which models OpenRouter has that decide. The list is public: this sends no key, and nothing about
//! you.

use std::collections::HashSet;

use serde_json::Value;

use crate::service::{OpenRouter, Problem, look_up};

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// Such as `cloudflare/clef-flash`.
    pub id: String,
    pub name: String,
    /// What a million tokens cost, in dollars. It only reads, and writes nothing.
    pub price: f64,
}

/// Without those that keep what they get, unless you allowed it.
pub fn models(open: &OpenRouter) -> Result<Vec<Model>, Problem> {
    let keeps_nothing = match open.only_without_storage {
        true => Some(look_up(open, "endpoints/zdr")?),
        false => None,
    };
    let all = look_up(open, "models?output_modalities=decisions")?;
    Ok(read(&all, keeps_nothing.as_ref()))
}

fn read(all: &Value, keeps_nothing: Option<&Value>) -> Vec<Model> {
    let list = |value: &Value| value["data"].as_array().cloned().unwrap_or_default();
    let allowed: Option<HashSet<String>> = keeps_nothing
        .map(|v| list(v).iter().filter_map(|e| Some(e["model_id"].as_str()?.to_string())).collect());
    let mut models: Vec<_> = list(all)
        .iter()
        .filter_map(|m| {
            Some(Model {
                id: m["id"].as_str()?.into(),
                name: m["name"].as_str()?.into(),
                price: m["pricing"]["prompt"].as_str()?.parse::<f64>().ok()? * 1e6,
            })
        })
        // A price below zero means that another model is chosen each time, and nobody knows what that costs.
        .filter(|m| m.price >= 0.0 && allowed.as_ref().is_none_or(|a| a.contains(&m.id)))
        .collect();
    models.sort_by_key(|m| m.name.to_lowercase());
    models
}

/// What 1,000 turns cost, in dollars. About a month with one agent. Measured with short
/// turns and Clef Flash, and the price does the rest. Jev reads about the same.
pub fn dollars_for_1000_turns(model: &Model) -> f64 {
    const READ: f64 = 1.8;
    READ * model.price
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn it_only_lists_what_keeps_nothing() {
        let model = |id: &str, price: &str| json!({ "id": id, "name": id, "pricing": { "prompt": price, "completion": "0" } });
        let all =
            json!({ "data": [model("b/two", "0.00000002"), model("a/one", "0"), model("c/router", "-1")] });
        let ids = |list: Vec<Model>| list.into_iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(ids(read(&all, None)), ["a/one", "b/two"]);
        let zdr = json!({ "data": [{ "model_id": "b/two" }] });
        let left = read(&all, Some(&zdr));
        assert!((left[0].price - 0.02).abs() < 1e-9);
        assert_eq!(ids(left), ["b/two"]);
        assert_eq!(read(&json!({}), None), []);
    }

    #[test]
    fn ours_cost_about_seven_cents() {
        let clef = Model { id: String::new(), name: String::new(), price: 0.038 };
        let dollars = dollars_for_1000_turns(&clef);
        assert!((0.065..0.075).contains(&dollars), "{dollars}");
    }
}
