//! The AI's view of the state (ARCHITECTURE.md §14.3): what a human of its team could know.
//! All AI reasoning reads a belief state, never the real one.

use crate::data::GameData;
use crate::prng::PrngState;
use crate::state::{BuildingId, BuildingInstance, GameState, PlayerId};
use crate::systems::visible_to;
use std::collections::BTreeMap;

/// Enemy buildings as the AI last saw them. A human remembers a building seen in fog; the engine
/// does not store what each team saw.
#[derive(Clone, Debug, Default)]
pub struct EnemyMemory {
    pub buildings: BTreeMap<BuildingId, BuildingInstance>,
}

impl EnemyMemory {
    /// Updates the memory from what `player`'s team sees now in `state`: buildings in sight are
    /// remembered as they are, and remembered ones whose tile is in sight but which are gone (or
    /// changed hands to a friend) are forgotten.
    pub fn observe(&mut self, state: &GameState, data: &GameData, player: PlayerId) {
        self.buildings.retain(|id, b| {
            let tiles = state
                .map
                .footprint(b.pos, data.buildings[&b.kind].footprint);
            let seen = tiles.iter().any(|t| visible_to(state, player, *t));
            !seen
                || state
                    .buildings
                    .get(id)
                    .is_some_and(|now| !state.are_friendly(now.owner, player))
        });
        for b in state.buildings.values() {
            if state.are_friendly(b.owner, player) {
                continue;
            }
            let tiles = state
                .map
                .footprint(b.pos, data.buildings[&b.kind].footprint);
            if tiles.iter().any(|t| visible_to(state, player, *t)) {
                self.buildings.insert(b.id, b.clone());
            }
        }
    }
}

/// A copy of `state` as `player` may know it:
/// - enemy units out of sight are removed;
/// - enemy buildings are the ones in sight, plus those `memory` last saw where they are not;
/// - the game PRNG is replaced by a draw from `prng`, so simulations cannot see future rolls.
///
/// The copy is the AI's own; it writes it directly, outside the mutation module.
pub fn belief_state(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
    memory: &EnemyMemory,
    prng: &mut PrngState,
) -> GameState {
    let mut b = state.clone();
    b.prng = PrngState::from_seed(prng.next_u64());
    let hidden_units: Vec<_> = b
        .units
        .values()
        .filter(|u| {
            !b.are_friendly(u.owner, player) && !u.pos.is_some_and(|p| visible_to(state, player, p))
        })
        .map(|u| (u.id, u.pos))
        .collect();
    for (id, pos) in hidden_units {
        b.units.remove(&id);
        if let Some(p) = pos {
            b.map.units.remove(&p);
        }
    }
    let footprint = |b: &GameState, x: &BuildingInstance| {
        b.map.footprint(x.pos, data.buildings[&x.kind].footprint)
    };
    let hidden_buildings: Vec<_> = b
        .buildings
        .values()
        .filter(|x| {
            !b.are_friendly(x.owner, player)
                && !footprint(&b, x)
                    .iter()
                    .any(|t| visible_to(state, player, *t))
        })
        .cloned()
        .collect();
    for x in hidden_buildings {
        for t in footprint(&b, &x) {
            b.map.buildings.remove(&t);
        }
        b.buildings.remove(&x.id);
    }
    for x in memory.buildings.values() {
        let tiles = footprint(&b, x);
        let free = tiles.iter().all(|t| b.map.buildings.get(t).is_none());
        if b.buildings.contains_key(&x.id) || !free {
            continue;
        }
        for t in tiles {
            b.map.buildings.insert(t, x.id);
        }
        b.buildings.insert(x.id, x.clone());
    }
    b
}
