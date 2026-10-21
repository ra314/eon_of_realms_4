//! Distances over the map for planning (ARCHITECTURE.md §14.6): move points from every tile to
//! the nearest goal, for one kind of unit, ignoring other units. Rivers and mountains route
//! around, where straight-line distance would not.

use crate::data::map::TilePos;
use crate::data::{GameData, UnitKind};
use crate::state::GameState;
use crate::systems::movement::tile_move_cost;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::sync::Arc;

pub const UNREACHABLE: u32 = u32::MAX;

#[derive(Clone, Debug)]
pub struct DistanceField {
    width: u16,
    height: u16,
    dist: Vec<u32>,
}

impl DistanceField {
    /// Dijkstra outward from `goals`, with the engine's own move costs for `kind`
    /// (`tile_move_cost`). A tile costing more than `speed` can never be entered: a unit moves
    /// once a turn (REQUIREMENTS.md §7.8). Goals spread even when they cannot be entered (an
    /// enemy building, a target on rough ground).
    pub fn for_unit(
        state: &GameState,
        data: &GameData,
        kind: UnitKind,
        speed: u32,
        goals: &[TilePos],
    ) -> Self {
        let rec = &data.units[&kind];
        let (width, height) = (state.map.width, state.map.height);
        let n = usize::from(width) * usize::from(height);
        let mut dist = vec![UNREACHABLE; n];
        let mut heap = BinaryHeap::new();
        for &g in goals {
            if state.map.in_bounds(g) {
                let i = state.map.index(g);
                dist[i] = 0;
                heap.push(Reverse((0u32, i)));
            }
        }
        let cost = |p: TilePos| tile_move_cost(state, data, rec, p).filter(|c| *c <= speed);
        let w = usize::from(width);
        while let Some(Reverse((d, i))) = heap.pop() {
            if d > dist[i] {
                continue;
            }
            let pos = TilePos::new((i % w) as u16, (i / w) as u16);
            // A unit on a neighbour reaches `pos` by entering it.
            let step = cost(pos).unwrap_or(1);
            for nb in state.map.cardinal_neighbours(pos) {
                if cost(nb).is_none() {
                    continue;
                }
                let j = state.map.index(nb);
                let nd = d + step;
                if nd < dist[j] {
                    dist[j] = nd;
                    heap.push(Reverse((nd, j)));
                }
            }
        }
        Self {
            width,
            height,
            dist,
        }
    }

    /// Move points from `pos` to the nearest goal; `UNREACHABLE` if none can be reached.
    pub fn at(&self, pos: TilePos) -> u32 {
        if pos.x >= self.width || pos.y >= self.height {
            return UNREACHABLE;
        }
        self.dist[usize::from(pos.y) * usize::from(self.width) + usize::from(pos.x)]
    }
}

/// Fields computed this turn, by unit kind, speed and goal.
#[derive(Default)]
pub struct FieldCache {
    fields: BTreeMap<(UnitKind, u32, TilePos), Arc<DistanceField>>,
}

impl FieldCache {
    pub fn get(
        &mut self,
        state: &GameState,
        data: &GameData,
        kind: UnitKind,
        speed: u32,
        goal: TilePos,
    ) -> Arc<DistanceField> {
        self.fields
            .entry((kind, speed, goal))
            .or_insert_with(|| Arc::new(DistanceField::for_unit(state, data, kind, speed, &[goal])))
            .clone()
    }
}
