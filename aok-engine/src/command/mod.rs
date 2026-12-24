//! Player commands and their errors (ARCHITECTURE.md §6.1, §6.2). Commands are the unit of the
//! action log and of network play. `mutation::validate_command` checks one; `apply_command`
//! checks it again and applies it.

use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::{TechId, UnitKind};
use crate::state::{AttackTarget, BuildingId, UnitId};
use crate::systems::building::{PlacementError, WallError};
use crate::systems::combat::{AttackError, BuildingAttackError};
use crate::systems::hero::HeroPowerError;
use crate::systems::monk::{MergeError, MonkError};
use crate::systems::movement::MoveError;
use crate::systems::research::ResearchError;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// `path` excludes the unit's tile.
    MoveUnit {
        unit_id: UnitId,
        path: Vec<TilePos>,
    },
    Attack {
        attacker_id: UnitId,
        target: AttackTarget,
    },
    /// A Monk heals a friendly unit (REQUIREMENTS.md §10.1).
    Heal {
        healer_id: UnitId,
        target_id: UnitId,
    },
    /// A Monk tries to convert an enemy unit (REQUIREMENTS.md §10.3).
    Convert {
        monk_id: UnitId,
        target_id: UnitId,
    },
    ActivateHeroPower {
        hero_id: UnitId,
        power_index: u8,
    },
    /// Placed on the builder's tile; Castles and Wonders on a chosen anchor whose footprint holds it.
    BuildBuilding {
        builder_id: UnitId,
        kind: BuildingKind,
        pos: TilePos,
    },
    RepairBuilding {
        builder_id: UnitId,
        target_id: BuildingId,
    },
    /// Removes the own building under the builder for part of its cost back; a Town Center takes
    /// the town buildings anchored to it along (REQUIREMENTS.md §5.11).
    DemolishBuilding {
        builder_id: UnitId,
        target_id: BuildingId,
    },
    /// Completes the unfinished building under the builder.
    FinishBuilding {
        builder_id: UnitId,
    },
    TrainUnit {
        building_id: BuildingId,
        kind: UnitKind,
    },
    /// A Tower, Castle or Town Center fires at an enemy unit, once per turn (building attacks
    /// option; REQUIREMENTS.md §9.6).
    BuildingAttack {
        building_id: BuildingId,
        target_id: UnitId,
    },
    /// Buys a Town Center's next wall level ("Build Walls" / "Upgrade Walls"; walls option,
    /// REQUIREMENTS.md §5.12).
    UpgradeWalls {
        building_id: BuildingId,
    },
    StartResearch {
        building_id: BuildingId,
        tech_id: TechId,
    },
    /// Cancels the tech or age advance chosen this turn, refunding what was paid.
    CancelResearch,
    /// Receives exactly 100 of `receive` and pays the other resource (REQUIREMENTS.md §6.3).
    TradeResources {
        receive: Resource,
    },
    /// Pays now; completes at the next StartOfTurn.
    BeginAgeAdvance,
    MergeUnit {
        initiator_id: UnitId,
        target_id: UnitId,
    },
    CaptureRelic {
        monk_id: UnitId,
        from: RelicSource,
    },
    DonateRelic {
        monk_id: UnitId,
        church_id: BuildingId,
    },
    /// Ends the unit's turn without acting: it can neither move nor act again this turn
    /// (REQUIREMENTS.md §7.8). The front end sends it when the player confirms a move, or
    /// deselects a unit that has moved.
    Wait {
        unit_id: UnitId,
    },
    EndTurn,
    /// Closes the mission script's dialogue; for a question, `yes` is the answer
    /// (`mutation::script`). Any seat may send it.
    ScriptReply {
        yes: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resource {
    Food,
    Gold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelicSource {
    /// The Monk's own tile.
    Tile,
    /// An own, completed and active Church under the Monk (REQUIREMENTS.md §10.2, §18 #15).
    Church(BuildingId),
}

/// Why a command was rejected. Nothing changes when a command is rejected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum CommandError {
    #[error("the mission is waiting for its dialogue to be answered")]
    DialogOpen,
    #[error("no dialogue is waiting")]
    NoDialog,
    #[error("the mission does not allow that now")]
    NotNow,
    #[error("the match is over")]
    MatchOver,
    #[error("it is not this player's turn")]
    NotYourTurn,
    #[error("no such unit")]
    UnknownUnit,
    #[error("no such building")]
    UnknownBuilding,
    #[error("that belongs to another player")]
    NotYours,
    #[error(transparent)]
    Move(#[from] MoveError),
    #[error(transparent)]
    Attack(#[from] AttackError),
    #[error(transparent)]
    BuildingAttack(#[from] BuildingAttackError),
    #[error(transparent)]
    Walls(#[from] WallError),
    #[error("not enough food or gold: costs {food} food / {gold} gold")]
    CannotAfford { food: u32, gold: u32 },
    #[error("trading needs an own completed Town Center or completed, active Market")]
    NoTradingPost,
    #[error(transparent)]
    Placement(#[from] PlacementError),
    #[error(transparent)]
    Research(#[from] ResearchError),
    #[error("this unit cannot build or repair")]
    NotABuilder,
    #[error("the unit has already acted this turn")]
    AlreadyActed,
    #[error("a newly trained unit cannot act until its owner's next turn")]
    NewlyTrained,
    #[error("there is no unfinished own building under the builder that can be finished now")]
    NothingToFinish,
    #[error("the builder must stand on a damaged, completed, active own building")]
    NothingToRepair,
    #[error("the builder must stand on an own building")]
    NothingToDemolish,
    #[error("the building must be completed and active")]
    BuildingNotWorking,
    #[error("this building does not offer that unit now")]
    NotOffered,
    #[error("a unit stands on the building's tile")]
    TileOccupied,
    #[error("the unit cap is reached")]
    UnitCap,
    #[error(transparent)]
    HeroPower(#[from] HeroPowerError),
    #[error(transparent)]
    Monk(#[from] MonkError),
    #[error(transparent)]
    Merge(#[from] MergeError),
    #[error("the unit was lost in the ruins")]
    LostInRuin,
}
