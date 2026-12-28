//! The number of each clankemon. `clankemon-tools numbers` makes the list, and only
//! adds to it, so a number never changes again.

use std::{collections::HashMap, sync::LazyLock};

use crate::{Form, Species};

/// The number of its baby, by its id. The other two forms have the next two.
static FIRST: LazyLock<HashMap<String, u32>> =
    LazyLock::new(|| toml::from_str(include_str!("../data/numbers.toml")).expect("a test reads this file"));

impl Form {
    pub const ALL: [Self; 3] = [Self::Baby, Self::Grown, Self::Last];
}

impl Species {
    /// The number of one of its forms. Children have some, too. `None` only for one that's too new to have any.
    pub fn number(&self, form: Form) -> Option<u32> {
        Some(FIRST.get(&self.to_string())? + form as u32)
    }

    /// One of its three forms has this number.
    pub fn has_number(&self, number: u32) -> bool {
        Form::ALL.iter().any(|form| self.number(*form) == Some(number))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_form_has_its_own_number_without_gaps() {
        let everybody = FIRST.keys().map(|id| Species::from(id.clone()));
        let numbers = everybody.flat_map(|it| Form::ALL.map(|form| it.number(form).unwrap()));
        let mut numbers: Vec<_> = numbers.collect();
        numbers.sort_unstable();
        assert_eq!(numbers, (1..=FIRST.len() as u32 * 3).collect::<Vec<_>>());
    }

    #[test]
    fn the_starters_come_first() {
        let numbers = |id: &str| Form::ALL.map(|form| Species::pure(id).number(form).unwrap());
        assert_eq!(["tugg", "purrrl", "clay"].map(numbers), [[1, 2, 3], [4, 5, 6], [7, 8, 9]]);
    }

    #[test]
    fn a_child_is_found_by_the_number_of_any_form() {
        let child = Species::of("tugg", "clay");
        let last = child.number(Form::Last).unwrap();
        assert!(child.has_number(last) && child.has_number(last - 2) && !child.has_number(last + 1));
        assert_eq!(Species::of("nobody", "tugg").number(Form::Baby), None);
    }
}
