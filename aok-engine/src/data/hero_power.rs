//! Hero power records (REQUIREMENTS.md §8.1, §8.3, ARCHITECTURE.md §4.2).

use super::tech::MatchupTarget;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeroPowerRecord {
    /// Display name, e.g. "Inspiration".
    pub name: String,
    pub condition: PowerCondition,
    pub effects: Vec<PowerEffect>,
    pub scope: PowerScope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerCondition {
    Always,
    HasVisibleEnemies,
    /// Enemy in the 8 immediately surrounding tiles.
    HasAdjOrDiagEnemies,
    /// Own unit in the 4 cardinal tiles.
    HasAdjacentOwn,
    /// Own unit in the 8 immediately surrounding tiles.
    HasAdjDiagOwn,
    HasVisibleOwnRanged,
    IsOnTownCenter,
    HasVisibleOwn,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerEffect {
    HpDelta {
        amount: i32,
    },
    /// Negative values are stored but ignored by the modifier stack.
    AtkPct {
        pct: i32,
    },
    /// Negative values are stored but ignored by the modifier stack.
    DefPct {
        pct: i32,
    },
    MoveDelta {
        delta: i32,
    },
    RangeDelta {
        delta: i32,
    },
    ResourceDelta {
        food: i32,
        gold: i32,
    },
    /// Units, buildings and repairs this turn. Signed: negative is a discount.
    PurchaseCostDelta {
        food: i32,
        gold: i32,
    },
    /// Research this turn. Signed: negative is a discount.
    ResearchCostDelta {
        food: i32,
        gold: i32,
    },
    AtkVsPct {
        target: MatchupTarget,
        pct: i32,
    },
}

impl PowerEffect {
    /// True if the effect changes units, so activation needs at least one unit in scope.
    pub fn targets_units(&self) -> bool {
        !matches!(
            self,
            Self::ResourceDelta { .. }
                | Self::PurchaseCostDelta { .. }
                | Self::ResearchCostDelta { .. }
        )
    }
}

/// "Own" means same owner, not same team (REQUIREMENTS.md §1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerScope {
    SelfOnly,
    /// Includes the hero.
    SelfAndCardinalAdjOwn,
    /// Excludes the hero.
    CardinalAdjOwn,
    /// The whole map, hero included.
    AllOwn,
    /// Hero excluded.
    VisibleOwn,
    /// `Rgd` unit type; hero excluded.
    VisibleOwnRanged,
    /// Own units in the 8 surrounding tiles; hero excluded.
    AdjDiagOwn,
    /// Enemies in the 8 surrounding tiles.
    AdjOrDiagEnemy,
    VisibleEnemy,
}
