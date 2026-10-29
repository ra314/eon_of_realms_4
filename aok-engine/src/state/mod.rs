//! Mutable match state (ARCHITECTURE.md §5, §18). Everything is `Serialize + Deserialize`, and
//! every map or set is a `BTreeMap` / `BTreeSet`, so a state serializes to the same bytes on
//! every machine.

pub mod building_state;
pub mod game_state;
pub mod journal;
pub mod map_state;
pub mod player_state;
pub mod unit_state;

pub use building_state::{BuildingInstance, MarketOffer};
pub use game_state::{
    AiCheats, AiPersonality, Difficulty, GameState, HoldOutRule, MatchConfig, MatchMode,
    MatchOutcome, MissionProgress, PlayerConfig, VictoryCondition, WonderTimer,
};
pub use map_state::{
    MapState, SightCache, SightIndex, SightSources, TileGrid, VisibilityMap, VisibilityState,
};
pub use player_state::{
    CostClass, PendingKind, PendingResearch, PlayerState, Score, ScoreRecord, TurnCostMod,
};
pub use unit_state::{StatMod, UnitInstance};

use serde::{Deserialize, Serialize};

/// 0 is a sentinel; real IDs start at 1 (`GameState::alloc_unit_id`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct UnitId(pub u32);

/// 0 is a sentinel; real IDs start at 1 (`GameState::alloc_building_id`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BuildingId(pub u32);

/// Index into `GameState::players` and `MatchConfig::player_configs`; turn order follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PlayerId(pub u8);

impl PlayerId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// Players sharing a non-zero `PlayerConfig::team` share a team; a player with team 0 is a team
/// of one (ARCHITECTURE.md §18.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TeamId {
    Team(u8),
    Solo(PlayerId),
}

/// A unit or building, as the target of an attack or the subject of a stat query.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackTarget {
    Unit(UnitId),
    Building(BuildingId),
}
