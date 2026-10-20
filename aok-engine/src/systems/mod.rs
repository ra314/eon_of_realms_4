//! Pure functions over `&GameState` and `&GameData` (ARCHITECTURE.md §8). Systems never mutate
//! state; `mutation/` applies their results.

pub mod building;
pub mod combat;
pub mod hero;
pub mod income;
pub mod monk;
pub mod movement;
pub mod research;
pub mod ruin;
pub mod score;
pub mod vision;

use crate::data::map::TilePos;
use crate::state::{AttackTarget, GameState, PlayerId, VisibilityState};

/// `|dx| + |dy|`.
pub fn manhattan(a: TilePos, b: TilePos) -> u32 {
    u32::from(a.x.abs_diff(b.x)) + u32::from(a.y.abs_diff(b.y))
}

/// Whether `pos` is currently in sight of `player`'s team (REQUIREMENTS.md §4.3).
pub fn visible_to(state: &GameState, player: PlayerId, pos: TilePos) -> bool {
    let team = state.team_of(player);
    state.visibility[&team].get(&state.map, pos) == VisibilityState::Visible
}

/// The tiles a target occupies: its tile, or a building's whole footprint.
pub fn target_tiles(
    state: &GameState,
    data: &crate::data::GameData,
    target: AttackTarget,
) -> Vec<TilePos> {
    match target {
        AttackTarget::Unit(id) => state.units[&id].pos.into_iter().collect(),
        AttackTarget::Building(id) => {
            let b = &state.buildings[&id];
            state
                .map
                .footprint(b.pos, data.buildings[&b.kind].footprint)
        }
    }
}

/// The owner of a target.
pub fn target_owner(state: &GameState, target: AttackTarget) -> PlayerId {
    match target {
        AttackTarget::Unit(id) => state.units[&id].owner,
        AttackTarget::Building(id) => state.buildings[&id].owner,
    }
}

/// The current HP of a target.
pub fn target_hp(state: &GameState, target: AttackTarget) -> u32 {
    match target {
        AttackTarget::Unit(id) => state.units[&id].hp,
        AttackTarget::Building(id) => state.buildings[&id].hp,
    }
}
