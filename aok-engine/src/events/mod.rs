//! Game, audio and message-log events (ARCHITECTURE.md §9). `apply_command` returns
//! `GameEvent`s; message-log entries are also kept in `GameState::message_log`.

use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::random::RandomEventKind;
use crate::data::{Age, CivId, TechId, UnitKind};
use crate::state::{BuildingId, PlayerId, TeamId, UnitId, VisibilityMap};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum GameEvent {
    Audio(AudioEvent),
    Message(MessageLogEntry),
    VisibilityUpdate {
        team: TeamId,
        map: VisibilityMap,
    },
    UnitDied {
        unit_id: UnitId,
    },
    /// REQUIREMENTS.md §7.8.
    AmbushStop {
        unit_id: UnitId,
        stopped_at: TilePos,
        blocker: TilePos,
    },
    BuildingDestroyed {
        building_id: BuildingId,
    },
    UnitConverted {
        unit_id: UnitId,
        new_owner: PlayerId,
    },
    AgeAdvanced {
        player_id: PlayerId,
        new_age: Age,
    },
    ResearchCompleted {
        player_id: PlayerId,
        tech_id: TechId,
    },
    TurnStarted {
        player_id: PlayerId,
    },
    TurnEnded {
        player_id: PlayerId,
    },
    ObjectiveStateChanged {
        objective_id: u32,
        satisfied: bool,
    },
    MatchOver {
        winner: Option<PlayerId>,
    },
}

/// Hooks for the frontend's audio (REQUIREMENTS.md §16.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioEvent {
    UnitAttack {
        attacker_kind: UnitKind,
    },
    UnitDeath {
        unit_kind: UnitKind,
    },
    BuildingDestroy {
        building_kind: BuildingKind,
    },
    /// A Tower, Castle or Town Center fires (building attacks option).
    BuildingAttack {
        building_kind: BuildingKind,
    },
    AgeAdvance,
    ResearchComplete,
    HeroPowerActivate {
        civ: CivId,
        power_index: u8,
    },
    MonkHeal {
        target_id: UnitId,
    },
    /// A Monk (or a hero) tried to convert the target.
    MonkConvert {
        target_id: UnitId,
        success: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MessageLogEntry {
    pub round: u32,
    /// The player the entry is for.
    pub player: PlayerId,
    pub kind: MessageKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MessageKind {
    TurnIncome {
        food: u32,
        gold: u32,
    },
    AttackOnOwn {
        attacker_owner: PlayerId,
        target: crate::state::AttackTarget,
        off_screen: bool,
    },
    ResearchDone {
        tech_id: TechId,
    },
    RuinExplored {
        outcome: RuinOutcome,
    },
    RandomEvent {
        event: RandomEventKind,
    },
    BuildingCaptured {
        building_id: BuildingId,
        new_owner: PlayerId,
    },
    BuildingDeactivated {
        building_id: BuildingId,
    },
    UnitCapWarning,
}

/// What a Ruin gave (REQUIREMENTS.md §12.2, ARCHITECTURE.md §8.11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuinOutcome {
    StoredFood,
    HiddenGold,
    /// `None` if no tile was free.
    LoyalFollower {
        spawned: Option<UnitKind>,
    },
    Wisdom {
        granted: TechId,
    },
    UnitLost,
}
