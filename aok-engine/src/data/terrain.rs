//! Terrain records (REQUIREMENTS.md §4.2, ARCHITECTURE.md §4.2).

use super::building::BuildingCategory;
use super::{Flag, FlagSet, TerrainType};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainRecord {
    pub kind: TerrainType,
    /// Move points to enter. `None`: no land unit may enter (OCEAN, RIVER, CHASM).
    pub speed_cost: Option<u8>,
    pub sight_cost: u8,
    /// Percentage points of DEF for a unit standing here (OCEAN stores −1).
    pub defense_boost: i8,
    /// Applies only to units whose range is at least 2 (REQUIREMENTS.md §9.1).
    pub range_boost: i8,
    pub sight_boost: u8,
    /// Rendering hint; the ROM terrain id.
    pub terrain_id: u8,
    pub buildings_allowed: FlagSet<BuildingCategory>,
    pub special: FlagSet<TerrainSpecial>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TerrainSpecial {
    NavalOnly,
    SiegeBlocked,
    /// CAV units only; horse archers are RGD and may enter.
    CavalryBlocked,
    /// Gate for PLAINS_CHARGE.
    PlainsChargeBonus,
    /// Gate for DESERT_CHARGE.
    DesertChargeBonus,
    /// Gate for WOODSMAN; checked on the defending unit's tile.
    WoodsmanBonus,
    /// A SCOUT unit's move cost here is 2, replacing `speed_cost`.
    Rough,
    /// No unit may enter.
    Impassable,
}

impl Flag for TerrainSpecial {
    const ALL: &'static [Self] = &[
        Self::NavalOnly,
        Self::SiegeBlocked,
        Self::CavalryBlocked,
        Self::PlainsChargeBonus,
        Self::DesertChargeBonus,
        Self::WoodsmanBonus,
        Self::Rough,
        Self::Impassable,
    ];
    fn bit(self) -> u32 {
        1 << self as u32
    }
}
