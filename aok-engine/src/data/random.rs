//! Ruin outcomes and random events (REQUIREMENTS.md §12).

use super::{Age, UnitKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `ruins.ron` (REQUIREMENTS.md §12.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuinTable {
    pub outcomes: Vec<RuinOutcomeWeight>,
    pub stored_food: u32,
    pub hidden_gold: u32,
    /// The Loyal Follower unit for each age (checked at load).
    pub follower_by_age: BTreeMap<Age, UnitKind>,
}

impl RuinTable {
    pub fn follower(&self, age: Age) -> &UnitKind {
        &self.follower_by_age[&age]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuinOutcomeWeight {
    pub outcome: RuinOutcomeKind,
    pub weight: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RuinOutcomeKind {
    StoredFood,
    HiddenGold,
    LoyalFollower,
    Wisdom,
    UnitLost,
}

/// `events.ron` (REQUIREMENTS.md §12.1). One event is picked with equal odds when the roll hits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EventTable {
    /// % chance per turn.
    pub chance_pct: u8,
    /// No events before this round ("from Day 3").
    pub first_round: u32,
    pub events: Vec<RandomEventRecord>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RandomEventRecord {
    pub kind: RandomEventKind,
    pub effect: RandomEventEffect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RandomEventKind {
    Drought,
    BountifulHarvest,
    FoolsGold,
    GoldRush,
    HappySerfs,
    RebelSerfs,
    BirthBoom,
    Plague,
    GoodOmen,
    IllOmen,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RandomEventEffect {
    /// % of this turn's income of each resource, added to the stockpile.
    IncomePct { food_pct: i32, gold_pct: i32 },
    /// One unit on every own completed Town Center, at full HP and able to act.
    SpawnOnTownCenters { unit: UnitKind },
    /// Every own unit.
    HpDeltaAllOwn { amount: i32 },
    /// ATK and DEF % for the player's units until its next turn starts.
    Omen { pct: i32 },
}
