//! Static game data (ARCHITECTURE.md §4, §24): record types and the `GameData` registry.
//!
//! Open sets (units, techs, civs, terrain) are keyed by string IDs so that adding a record needs
//! no code change. Buildings are a closed enum because the placement and capture rules name them.

pub mod age;
pub mod building;
pub mod civ;
mod flags;
pub mod hero_power;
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
/// unless the match enables it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Experiment {
    Naval,
}

impl Flag for Experiment {
    const ALL: &'static [Self] = &[Experiment::Naval];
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
    /// A unit type, e.g. `"KNIGHTS"`. Keys `units.ron`.
    UnitKind
);
string_id!(
    /// A technology, e.g. `"IRON_CASTING"`. Keys `techs.ron`. System code never matches on it.
    TechId
);
string_id!(
    /// A civilization, e.g. `"FRANKS"`. Keys `civs.ron`.
    CivId
);
string_id!(
    /// A terrain type, e.g. `"PLAINS"`. Keys `terrain.ron`.
    TerrainType
);
string_id!(
    /// A map, named after its file in `Maps/` without the extension, e.g. `"arabia"`.
    MapId
);
