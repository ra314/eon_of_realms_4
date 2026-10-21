use crate::data::TechId;
use crate::data::unit::Ability;
use serde::{Deserialize, Serialize};

/// One term of an ATK or DEF percentage sum, labelled for the battle breakdown
/// (REQUIREMENTS.md §9.2, §9.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModifierSource {
    /// The type-advantage table (§9.5), or a naval tech override of it.
    TypeAdvantage {
        pct: i32,
    },
    /// Charges, Scares Horses, Volley, Woodsman, Anti-Cavalry, and Causes Fear (negative).
    Ability {
        ability: Ability,
        pct: i32,
    },
    /// A researched tech: unit ATK / DEF, ATK vs buildings, or building DEF.
    Tech {
        tech: TechId,
        pct: i32,
    },
    Veteran {
        ribbons: u8,
        pct: i32,
    },
    /// The unit's hero-power modifier; only positive values count.
    HeroPower {
        pct: i32,
    },
    /// Striker on a Tower, Castle or TC with the garrison option on (DIVERGENCE §18 #17).
    Garrison {
        pct: i32,
    },
    /// The owner's Good / Ill Omen (§12.1).
    EventOmen {
        pct: i32,
    },
    /// The defender's tile, when the defender's owner is not the active player.
    Terrain {
        pct: i32,
    },
    /// A completed, active building on the defender's tile, replacing `Terrain`.
    BuildingTile {
        pct: i32,
    },
    /// A building's +25 per orthogonally adjacent completed, active Tower (§5.6).
    AdjacentTowers {
        count: u8,
        pct: i32,
    },
    /// Town Center walls: a TC's own levels, or those of own TCs next to a town building
    /// (§5.12, DIVERGENCE §18 #28).
    Walls {
        pct: i32,
    },
}

impl ModifierSource {
    pub fn pct(&self) -> i32 {
        match self {
            Self::TypeAdvantage { pct }
            | Self::Ability { pct, .. }
            | Self::Tech { pct, .. }
            | Self::Veteran { pct, .. }
            | Self::HeroPower { pct }
            | Self::Garrison { pct }
            | Self::EventOmen { pct }
            | Self::Terrain { pct }
            | Self::BuildingTile { pct }
            | Self::AdjacentTowers { pct, .. }
            | Self::Walls { pct } => *pct,
        }
    }
}

/// The summed percentage of a list of terms.
pub fn total_pct(sources: &[ModifierSource]) -> i32 {
    sources.iter().map(ModifierSource::pct).sum()
}
