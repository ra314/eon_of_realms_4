//! Civilization records (REQUIREMENTS.md §2, §8.2, ARCHITECTURE.md §18.2).

use super::building::BuildingKind;
use super::unit::UnitType;
use super::{Age, CivId, TechId, UnitKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CivRecord {
    pub id: CivId,
    pub hero_unit: UnitKind,
    pub special_unit: UnitKind,
    pub special_unit_elite: UnitKind,
    /// One entry per age (checked at load).
    pub hero_age_stats: BTreeMap<Age, HeroAgeStat>,
    pub cost_modifiers: Vec<CostModifierEntry>,
    pub resource_bonus: ResourceBonus,
}

impl CivRecord {
    pub fn hero_stats(&self, age: Age) -> &HeroAgeStat {
        &self.hero_age_stats[&age]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeroAgeStat {
    pub atk: u32,
    pub def: u32,
    /// Respawn cost in this age (REQUIREMENTS.md §8.4). Dark and Feudal are never used.
    pub cost_food: u32,
    pub cost_gold: u32,
}

/// Signed: negative is a discount, positive an upcharge (REQUIREMENTS.md §2.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostModifierEntry {
    pub target: CostModifierTarget,
    pub food_delta: i32,
    pub gold_delta: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CostModifierTarget {
    Unit(UnitKind),
    Building(BuildingKind),
    Tech(TechId),
    Type(UnitType),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceBonus {
    /// Britons, Saracens: +5 on every gold building (not relics).
    GoldIncomePct { pct: i32 },
    /// Franks, Japanese: +5 on every food building.
    FoodIncomePct { pct: i32 },
    /// Mongols: −15 food / −15 gold per research, clamped at 0. Signed: negative is a discount.
    ResearchCostFlat { delta: i32 },
}
