//! Static game data (ARCHITECTURE.md §4, §24): record types and the `GameData` registry.
//!
//! Units, techs, civs, terrain and buildings are closed enums (`ids.rs`, `building.rs`); their
//! stats are records in `data/*.ron`. Maps are an open set, keyed by a string ID.

pub mod age;
pub mod building;
pub mod civ;
mod flags;
pub mod hero_power;
mod ids;
pub mod library;
pub mod map;
pub mod map_gen;
pub mod random;
pub mod registry;
pub mod score;
pub mod tech;
pub mod terrain;
pub mod unit;

pub use flags::{Flag, FlagSet};
pub use ids::{CivId, TechId, TerrainType, UnitKind};
pub use registry::{DataSources, GameData, LoadError};

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Age {
    Dark,
    Feudal,
    Castle,
    Imperial,
}

impl Age {
    pub const ALL: [Age; 4] = [Age::Dark, Age::Feudal, Age::Castle, Age::Imperial];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn next(self) -> Option<Age> {
        Age::ALL.get(self.index() + 1).copied()
    }
}

impl Flag for Age {
    const ALL: &'static [Self] = &Age::ALL;
    fn bit(self) -> u32 {
        1 << self as u32
    }
}

pub type AgeSet = FlagSet<Age>;

/// Experiment flags (ARCHITECTURE.md §4.3). Records tagged with an experiment are dropped at load
/// unless the match enables it. A flag may also switch a rule on (`LastTown`): saves have always
/// held the set, so older ones still load, without the rule, and replay as they were played.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Experiment {
    Naval,
    /// The match ends once only one team has a working Town Center or a Villager
    /// (REQUIREMENTS.md §13.6). Set on new matches by `mutation::use_last_town`.
    LastTown,
}

impl Flag for Experiment {
    const ALL: &'static [Self] = &[Experiment::Naval, Experiment::LastTown];
    fn bit(self) -> u32 {
        1 << self as u32
    }
}

pub type ExperimentFlags = FlagSet<Experiment>;

/// Food and gold amounts (ARCHITECTURE.md §18.6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceCost {
    pub food: u32,
    pub gold: u32,
}

impl ResourceCost {
    pub fn is_zero(self) -> bool {
        self.food == 0 && self.gold == 0
    }
}

macro_rules! string_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        /// Shared, so clones (a map has one per tile) are a reference-count bump.
        pub struct $name(pub std::sync::Arc<str>);

        impl $name {
            pub fn new(id: &str) -> Self {
                Self(id.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

string_id!(
    /// A map, named after its file in `Maps/` without the extension, e.g. `"arabia"`.
    MapId
);
