use super::{PlayerId, UnitId};
use crate::data::{Age, CivId, ResourceCost, TechId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Gold and food never exceed this (REQUIREMENTS.md §8.3, §11.1).
pub const TREASURY_CAP: u32 = 999_999;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerState {
    pub id: PlayerId,
    pub civ: CivId,
    pub age: Age,
    pub food: u32,
    pub gold: u32,
    /// Includes techs granted by a later starting age and by Ruins; never the hidden civ tech.
    pub researched_techs: BTreeSet<TechId>,
    /// Recomputed after income (REQUIREMENTS.md §5.7).
    pub unit_cap: u32,
    /// Hero-power cost deltas for this turn; cleared by EndTurn (ARCHITECTURE.md §7.4).
    pub turn_cost_mods: Vec<TurnCostMod>,
    /// One tech or age advance at a time (ARCHITECTURE.md §8.6).
    pub pending_research: Option<PendingResearch>,
    /// Random-event omen: 0, +5 or −5; cleared at the player's StartOfTurn.
    pub omen_pct: i32,
    /// Round of elimination or defeat; `None` while in the game (ARCHITECTURE.md §18.1).
    pub defeated_round: Option<u32>,
    pub is_ai: bool,
    // Score inputs and results (REQUIREMENTS.md §13.4, ARCHITECTURE.md §21).
    /// Cumulative HP dealt to units, strikes and counters.
    pub damage_to_units: u32,
    /// Cumulative HP dealt to buildings.
    pub damage_to_buildings: u32,
    /// Running maxima, sampled at each score update.
    pub max_villagers: u16,
    pub max_markets: u16,
    /// This turn's income, plus random resource events and pickups this turn.
    pub turn_income: u32,
    pub ruins_explored: u8,
    pub score: Score,
    /// One entry per score update, for the score graph and the results screen.
    pub score_history: Vec<ScoreRecord>,
}

/// A hero power's cost delta for this turn (Warrior Code, Recruit for the Cause, Patron of the
/// Arts). Signed: negative is a discount. Applies only while `hero` stands on an own Town Center.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnCostMod {
    pub applies_to: CostClass,
    pub food: i32,
    pub gold: i32,
    pub hero: UnitId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CostClass {
    /// Units, buildings and repairs.
    Purchase,
    Research,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingResearch {
    pub kind: PendingKind,
    /// `round_number` at submission; resolved when `round_number > ready_after`.
    pub ready_after: u32,
    /// Exactly what was deducted: the CancelResearch refund.
    pub paid: ResourceCost,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingKind {
    Tech(TechId),
    AgeAdvance,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    pub military: u16,
    pub economy: u16,
    pub research: u16,
    pub exploration: u16,
    pub total: u16,
}

/// A score update and the day it was taken for: the day whose turn ended, or for a defeated
/// player the day the rollover closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreRecord {
    pub round: u32,
    pub score: Score,
}
