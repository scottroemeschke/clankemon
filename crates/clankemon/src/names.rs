//! What a creature is called.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};

use clankemon_art::{Form, Pack, looks::Look};
use clankemon_core::{self as core, Catalog, Creature, Species};

/// Its own name if you gave it one, and otherwise that of its form: Lugg, Lugger, Luggernaut.
pub fn of(creature: &Creature, catalog: &Catalog) -> String {
    creature
        .name
        .clone()
        .unwrap_or_else(|| of_kind(&creature.species.to_string(), form(creature.form), catalog))
}

/// What everybody of a kind is called in this form.
pub fn of_kind(kind: &str, form: Form, catalog: &Catalog) -> String {
    let Some([baby, grown, last]) = all_of(kind, catalog) else { return of_parents(kind, catalog) };
    match form {
        Form::Baby => baby,
        Form::Grown => grown,
        Form::Last => last,
    }
}

/// The names of all three forms, also of a child. `None` for a child that isn't drawn yet.
pub fn all_of(kind: &str, catalog: &Catalog) -> Option<[String; 3]> {
    match catalog.kind(kind) {
        Some(k) => Some([k.baby_name.clone(), k.name.clone(), k.last_name.clone()]),
        None => of_child(kind),
    }
}

/// A child gets its own name with its drawings. Until then, it has the names of its parents.
fn of_parents(species: &str, catalog: &Catalog) -> String {
    let name = |id: &str| catalog.kind(id).map_or(id.to_string(), |k| k.name.clone());
    match species.split_once('+') {
        Some((a, b)) => format!("Hybrid of {} and {}", name(a), name(b)),
        None => species.into(),
    }
}

/// Our window asks for names all the time, so each file is only read once.
fn of_child(species: &str) -> Option<[String; 3]> {
    static KNOWN: LazyLock<Mutex<HashMap<String, Option<[String; 3]>>>> = LazyLock::new(Default::default);
    let mut known = KNOWN.lock().ok()?;
    known.entry(species.into()).or_insert_with(|| Pack::get().names(species)).clone()
}

/// The number of one of its forms, such as "0042".
pub fn number(species: &Species, form: core::Form) -> Option<String> {
    species.number(form).map(|number| format!("{number:04}"))
}

/// The number that you're looking for, with "7", "0007", "#7" or "No. 7".
pub fn searched_number(text: &str) -> Option<u32> {
    let text = text.trim().to_lowercase();
    let text =
        text.strip_prefix("no").map_or(text.as_str(), |rest| rest.trim_start_matches('.').trim_start());
    text.strip_prefix('#').unwrap_or(text).parse().ok()
}

/// Its rare colors and traits, and if it shimmers.
pub fn look(creature: &Creature) -> Look {
    Look {
        has_rare_colors: creature.has_rare_colors,
        is_holo: creature.is_holo(),
        traits: creature.traits.clone(),
    }
}

pub fn form(form: core::Form) -> Form {
    match form {
        core::Form::Baby => Form::Baby,
        core::Form::Grown => Form::Grown,
        core::Form::Last => Form::Last,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names themselves may change at any time, so none is written here.
    #[test]
    fn every_form_has_the_name_from_its_file() {
        let mut catalog = Catalog::new(vec![]);
        catalog.kinds = Pack::get().kinds(&catalog.categories).unwrap();
        for id in Pack::get().ids() {
            let names = Form::ALL.map(|form| of_kind(id, form, &catalog));
            assert_eq!(Some(&names), Pack::get().names(id).as_ref(), "{id}");
            assert!(names.iter().all(|name| !name.trim().is_empty()), "{id}: {names:?}");
        }
    }

    #[test]
    fn a_child_that_isnt_drawn_yet_is_named_after_its_parents() {
        let mut catalog = Catalog::new(vec![]);
        catalog.kinds = Pack::get().kinds(&catalog.categories).unwrap();
        let grown = of_kind("tugg", Form::Grown, &catalog);
        assert_eq!(of_kind("nobody+tugg", Form::Baby, &catalog), format!("Hybrid of nobody and {grown}"));
    }

    #[test]
    fn your_own_name_stays_in_every_form() {
        let catalog = crate::game::catalog().unwrap();
        let mut world = core::World::new(1);
        world.choose_starter(&catalog, "tugg", crate::game::now());
        let mut it = world.creatures()[0].clone();
        it.name = Some("Baby Bo".into());
        for form in [core::Form::Baby, core::Form::Grown, core::Form::Last] {
            it.form = form;
            assert_eq!(of(&it, &catalog), "Baby Bo");
        }
    }

    #[test]
    fn a_number_has_four_digits_and_is_found_without_them() {
        assert_eq!(number(&Species::pure("purrrl"), core::Form::Last).as_deref(), Some("0006"));
        assert_eq!(["7", "0007", "#7", "#0007", "No. 7"].map(searched_number), [Some(7); 5]);
        assert_eq!(["", "#", "nod", "7 dwarfs", "-7"].map(searched_number), [None; 5]);
    }

    #[test]
    fn every_trait_that_somebody_can_get_has_a_look() {
        let known: Vec<_> = Look::known().collect();
        for t in core::Trait::all() {
            assert_ne!(t.is_later, known.contains(&t.id.as_str()), "{}", t.id);
        }
    }
}
