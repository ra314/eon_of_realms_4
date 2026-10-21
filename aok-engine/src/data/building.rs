//! Building records and Market pools (REQUIREMENTS.md §5, ARCHITECTURE.md §4.2).

use super::{Age, Experiment, Flag, UnitKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BuildingKind {
    TownCenter,
    Barracks,
    Stable,
    /// Naval experiment only (REQUIREMENTS.md §17).
    Port,
    Mill,
    Farm,
    Mine,
    Tower,
    ArcheryRange,
    Blacksmith,
    Market,
    Church,
    SiegeWorkshop,
    Castle,
    University,
    Wonder,
}

/// Which terrain `buildings_allowed` flag a building needs (REQUIREMENTS.md §4.2: F, M, C, O).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BuildingCategory {
    Farm,
    Mine,
    Castle,
    Other,
}

impl Flag for BuildingCategory {
    const ALL: &'static [Self] = &[Self::Farm, Self::Mine, Self::Castle, Self::Other];
    fn bit(self) -> u32 {
        1 << self as u32
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildingRecord {
    pub kind: BuildingKind,
    pub min_age: Age,
    pub is_town_building: bool,
    pub food_income: u32,
    pub gold_income: u32,
    /// % DEF for a unit standing on the building.
    pub defense_boost: u8,
    pub defense_stat: u32,
    pub cost_food: u32,
    pub cost_gold: u32,
    pub sight: u8,
    /// Military score points (REQUIREMENTS.md §13.4).
    pub military_score: u8,
    /// Read only with `MatchConfig.garrison_bonus` (DIVERGENCE §18 #17; ROM value 0).
    pub garrison_atk_pct: u8,
    /// The ROM's `attack_range_bonus`; read only with `MatchConfig.garrison_bonus`.
    pub garrison_range_bonus: u8,
    /// ATK of the building's own shot; read only with `MatchConfig.building_attacks`
    /// (DIVERGENCE §18 #27). The ROM has no such value; 0 = the building never fires.
    pub attack_stat: u32,
    /// The ROM's `attack_range` (3 for Tower, Castle and Town Center).
    pub attack_range: u8,
    /// 1 = 1×1, 2 = 2×2.
    pub footprint: u8,
    /// The terrain `buildings_allowed` flag it needs; `None`: no terrain check (Mill, Tower,
    /// as in the ROM's placement rules; REQUIREMENTS.md §5.4, §19 #20).
    pub building_category: Option<BuildingCategory>,
    /// Units trainable in each age (REQUIREMENTS.md §5.2a). Not cumulative: each age lists its
    /// full set. Bonus units and tech-locked units are included; training offers filter them.
    pub unit_roster: BTreeMap<Age, Vec<UnitKind>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub experiment: Option<Experiment>,
}

/// One age's Market hire pools (REQUIREMENTS.md §5.9).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MarketPool {
    pub regular: Vec<UnitKind>,
    pub mercenary: Vec<UnitKind>,
    /// % chance per draw to use the mercenary pool.
    pub mercenary_chance: u8,
}
