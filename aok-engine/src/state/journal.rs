//! The undo journal (ARCHITECTURE.md §6.3b): while recording, every write to the large parts of
//! the state (units, buildings, tile grids, map features, visibility) logs the value it replaced,
//! so `mutation::undo` can put them back without a copy of the state.

use super::map_state::{SightSources, TakenUnseen, VisibilityMap, VisibilityState};
use super::{BuildingId, BuildingInstance, TeamId, UnitId, UnitInstance};
use crate::data::map::{PickupKind, TilePos};

/// One replaced value. Undo restores them in reverse order, so a value written twice comes back
/// to what it was before the first write.
#[derive(Clone, Debug)]
pub enum Change {
    /// The unit before the write; `None` if it did not exist.
    Unit(UnitId, Option<UnitInstance>),
    Building(BuildingId, Option<BuildingInstance>),
    UnitTile(TilePos, Option<UnitId>),
    BuildingTile(TilePos, Option<BuildingId>),
    /// Whether the tile held a relic.
    Relic(TilePos, bool),
    Ruin(TilePos, bool),
    Pickup(TilePos, Option<PickupKind>),
    /// The tile's entry in `MapState::taken_unseen` before.
    TakenUnseen(TilePos, Option<TakenUnseen>),
    /// A tile's previous visibility, by index into the team's map.
    VisibilityTile(TeamId, u32, VisibilityState),
    /// A tile's previous sighting count.
    SightCount(TeamId, u32, u16),
    /// The sources the team's sight index held before.
    SightSources(TeamId, SightSources),
    /// The whole map, before a full recompute replaced it.
    VisibilityMap(TeamId, VisibilityMap),
}

/// Off unless a caller is recording (`mutation::apply_command_undoable`). Not state: never
/// saved, and equal to any other journal.
#[derive(Clone, Debug, Default)]
pub struct Journal {
    pub(crate) recording: bool,
    pub(crate) changes: Vec<Change>,
}

impl Journal {
    pub(crate) fn record(&mut self, change: impl FnOnce() -> Change) {
        if self.recording {
            self.changes.push(change());
        }
    }
}

impl PartialEq for Journal {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
