//! Score weights (REQUIREMENTS.md §13.4, ARCHITECTURE.md §21).

use serde::{Deserialize, Serialize};

/// The ROM's weights (game file 0x732) are Q8; they are stored as numerators over 256 so the
/// integer formula of REQUIREMENTS.md §13.4 is exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreWeights {
    pub category_cap: u16,
    pub per_unit: u32,
    pub per_military_point: u32,
    pub per_military_tech: u32,
    pub per_damage_to_unit: u32,
    pub per_damage_to_building: u32,
    pub per_max_villager: u32,
    pub per_max_market: u32,
    pub per_economy_tech: u32,
    pub per_income: u32,
    pub per_treasury: u32,
    pub per_tech: u32,
    pub full_exploration: u32,
    pub per_ruin: u32,
}
