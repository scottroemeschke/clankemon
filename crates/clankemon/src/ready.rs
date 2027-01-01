//! What's ready and waits for your click, so that you don't miss it: an egg that hatches, somebody who evolves, or
//! two who have an egg. The button is on your desktop and in the window.

use clankemon_core::News;
use gpui::SharedString;

use crate::{game::Game, home::parts::Sign, names};

/// It happens on your desktop once you click.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    pub moment: News,
    pub title: &'static str,
    /// Who it's about.
    pub who: SharedString,
    /// What the button says.
    pub label: &'static str,
    pub sign: Sign,
}

impl Ready {
    fn new(moment: News, game: &Game) -> Option<Self> {
        let name = |id| game.world.creature(id).map(|it| names::of(it, &game.catalog));
        let (title, who, label, sign) = match &moment {
            News::ReadyToHatch { .. } => ("Ready to hatch", "Your egg".to_string(), "Hatch", Sign::Egg),
            News::ReadyToGrow { creature } => ("Ready to evolve", name(*creature)?, "Evolve", Sign::Evolve),
            News::ReadyToLay { pair: [a, b] } => {
                ("Ready to breed", format!("{} and {}", name(*a)?, name(*b)?), "Breed", Sign::Pair)
            }
            _ => return None,
        };
        Some(Self { moment, title, who: who.into(), label, sign })
    }
}

/// The one that your desktop shows. The others come after it.
pub fn first(game: &Game) -> Option<Ready> {
    all(game).into_iter().next()
}

pub fn all(game: &Game) -> Vec<Ready> {
    game.world.waiting(&game.catalog).into_iter().filter_map(|moment| Ready::new(moment, game)).collect()
}
