//! Technology records, tech effects and the type-advantage table (REQUIREMENTS.md §9.5, §11,
//! ARCHITECTURE.md §4.2, §7.3).

use super::building::BuildingKind;
use super::unit::UnitType;
use super::{Age, Experiment, TechId, UnitKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TechRecord {
    pub id: TechId,
    pub building: BuildingKind,
    pub cost_food: u32,
    pub cost_gold: u32,
    pub min_age: Age,
    /// Economy vs Military score (REQUIREMENTS.md §13.4); ROM flag `ba9a6bfe`.
    pub economy: bool,
    pub effects: Vec<TechEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub experiment: Option<Experiment>,
}

/// System code dispatches on these variants, never on `TechId`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TechEffect {
    UnitStatPct {
        target: UnitTargetPredicate,
        stat: StatKind,
        pct: i32,
    },
    BuildingDefPct {
        target: BuildingTargetPredicate,
        pct: i32,
    },
    /// FLAMING_ARROWS, SAPPERS.
    AtkVsBuildingsPct {
        target: UnitTargetPredicate,
        pct: i32,
    },
    /// Naval only (BOMBARDMENT).
    MatchupOverride {
        attacker: UnitTargetPredicate,
        target: MatchupTarget,
        pct: i32,
    },
    IncomePct {
        target: IncomeTarget,
        pct: i32,
    },
    /// Signed: negative is a discount.
    CostFlat {
        target: CostTarget,
        food_delta: i32,
        gold_delta: i32,
    },
    /// MERCHANTS: −25.
    MarketSurchargeDelta {
        gold: i32,
    },
    TradeRateImprovement,
    SightBonus {
        target: SightTarget,
        delta: u8,
    },
    MoveBonus {
        target: UnitTargetPredicate,
        delta: u8,
    },
    /// 2 = full unlock, 1 = half.
    UnlockUnit {
        unit: UnitKind,
        points: u8,
    },
    /// Handled by the vision system (ARCHITECTURE.md §8.2).
    Spies,
}

/// Heal and Convert are % of the unit's base `heal_amount` / `convert_rate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatKind {
    Atk,
    Def,
    Heal,
    Convert,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitTargetPredicate {
    All,
    Type(UnitType),
    /// "Age 2 Infantry": applies only while the player is in `age`.
    AgeType {
        age: Age,
        unit_type: UnitType,
    },
    Kinds(Vec<UnitKind>),
}

/// What an attack is aimed at, for type-advantage and "vs buildings" modifiers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchupTarget {
    Type(UnitType),
    AnyBuilding,
    Buildings(Vec<BuildingKind>),
}

/// One row of the type-advantage table (REQUIREMENTS.md §9.5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchupRecord {
    pub attacker: UnitType,
    pub target: MatchupTarget,
    pub pct: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IncomeTarget {
    AllFood,
    AllGold,
    Building(BuildingKind),
    Relics,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SightTarget {
    Units(UnitTargetPredicate),
    Building(BuildingKind),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CostTarget {
    Type(UnitType),
    Unit(UnitKind),
    /// WHEELBARROW, HAND_CART, TREAD_CRANE (REQUIREMENTS.md §6.4).
    Buildings(Vec<BuildingKind>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildingTargetPredicate {
    Kind(BuildingKind),
    All,
}
