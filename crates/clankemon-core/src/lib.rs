//! The rules of Clankemon: eggs, experience, forms, breeding and dreams. No window, no network, and
//! no clock of its own. Start with [`World`].

mod catalog;
mod creature;
mod diary;
mod dream;
mod lately;
mod numbers;
mod pretend;
mod random;
mod romance;
mod species;
mod store;
#[cfg(test)]
mod testing;
mod traits;
mod world;

pub use catalog::{Breeding, Catalog, Category, Harmony, Kind, Rarity};
pub use creature::{Creature, Egg, Form, How, Id, Now, Origin, Shell, xp_for};
pub use diary::{Did, Entry, Work};
pub use dream::Dream;
pub use lately::{Grew, Happened, Moment};
pub use romance::{RANKS, own_ranks, ranks};
pub use species::Species;
pub use store::{Backup, Opened, Store, Unreadable};
pub use traits::Trait;
pub use world::{News, Pair, Stats, TURNS_A_DAY, Task, Today, World};
