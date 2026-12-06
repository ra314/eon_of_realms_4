//! Movement (REQUIREMENTS.md §4.2, §5.4b, §7.8, ARCHITECTURE.md §8.1).
//!
//! A unit moves once per turn and can act only at the end of its move; acting on its own tile
//! forgoes the move (`can_move`). A move power's refill is the one way to move twice.
//!
//! Planning (`reachable_tiles`, `find_path`, `check_path`) sees only what the mover's team sees:
//! hidden enemies do not block. `walk_path` is what really happens: the unit stops before the
//! first enemy on its path (the ambush stop).

use super::visible_to;
use crate::data::GameData;
use crate::data::map::TilePos;
use crate::data::tech::TechEffect;
use crate::data::terrain::TerrainSpecial;
use crate::data::unit::{Ability, UnitRecord, UnitType};
use crate::modifier::stack::unit_matches;
use crate::state::{GameState, UnitId, UnitInstance};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// Move points a unit of this record spends to enter `pos`, or `None` if it cannot enter.
/// A tile with a building costs 1 whatever the terrain, which also lets siege units onto
/// SIEGE_BLOCKED tiles that hold a building. SCOUT units pay 2 on ROUGH tiles.
pub fn tile_move_cost(
    state: &GameState,
    data: &GameData,
    unit: &UnitRecord,
    pos: TilePos,
) -> Option<u32> {
    let t = &data.terrain[state.map.terrain(pos)];
    let has_building = state.map.buildings.contains_key(&pos);
    let s = &t.special;
    if s.contains(TerrainSpecial::Impassable) {
        return None;
    }
    // Land units only for now: naval units arrive with the NAVAL experiment (REQUIREMENTS.md §17).
    if s.contains(TerrainSpecial::NavalOnly) {
        return None;
    }
    let blocked = match unit.unit_type {
        UnitType::Siege => s.contains(TerrainSpecial::SiegeBlocked) && !has_building,
        UnitType::Cav => s.contains(TerrainSpecial::CavalryBlocked),
        UnitType::Inf | UnitType::Rgd => false,
    };
    if blocked {
        return None;
    }
    if has_building {
        return Some(1);
    }
    if unit.abilities.contains(Ability::Scout) && s.contains(TerrainSpecial::Rough) {
        return Some(2);
    }
    t.speed_cost.map(u32::from)
}

/// Move points per turn: base speed, plus researched `MoveBonus` techs, plus a hero power's
/// move bonus (REQUIREMENTS.md §8.1, §11.2).
pub fn effective_speed(state: &GameState, data: &GameData, unit: &UnitInstance) -> u32 {
    let rec = &data.units[&unit.kind];
    let player = state.player(unit.owner);
    let techs: u32 = player
        .researched_techs
        .iter()
        .filter_map(|t| data.techs.get(t))
        .flat_map(|t| &t.effects)
        .filter_map(|e| match e {
            TechEffect::MoveBonus { target, delta } if unit_matches(target, rec, player.age) => {
                Some(u32::from(*delta))
            }
            _ => None,
        })
        .sum();
    let power = unit.stat_mod.as_ref().map_or(0, |m| m.move_delta);
    let base = state
        .mission
        .script
        .stats
        .get(&unit.id)
        .and_then(|o| o.speed)
        .unwrap_or(u32::from(rec.speed));
    (i64::from(base) + i64::from(techs) + i64::from(power)).max(0) as u32
}

/// Why a planned path is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum MoveError {
    #[error("the unit is not on the map")]
    NotOnMap,
    #[error("a newly trained unit cannot move until its owner's next turn")]
    NewlyTrained,
    #[error("the unit has acted this turn, which ends its move")]
    AlreadyActed,
    #[error("the unit has already moved this turn")]
    AlreadyMoved,
    #[error("the path is empty")]
    EmptyPath,
    #[error("the path has a gap at {0:?}")]
    NotAdjacent(TilePos),
    #[error("the unit cannot enter {0:?}")]
    Impassable(TilePos),
    #[error("an enemy holds {0:?}")]
    Blocked(TilePos),
    #[error("the path costs {cost} move points; the unit has {left}")]
    TooFar { cost: u32, left: u32 },
    #[error("another unit stands on the destination {0:?}")]
    DestinationOccupied(TilePos),
}

/// Whether the unit may make a move now: not newly trained, not acted (acting ends the turn's
/// move), and its move not yet spent.
pub fn can_move(state: &GameState, unit: UnitId) -> Result<(), MoveError> {
    let u = &state.units[&unit];
    if u.pos.is_none() {
        return Err(MoveError::NotOnMap);
    }
    if u.is_newly_trained {
        return Err(MoveError::NewlyTrained);
    }
    if u.has_acted {
        return Err(MoveError::AlreadyActed);
    }
    if u.move_points == 0 {
        return Err(MoveError::AlreadyMoved);
    }
    Ok(())
}

/// What the mover's team believes about a tile: whether it may pass and whether it may stop.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    Free,
    /// A friendly unit: pass through, do not stop.
    PassOnly,
    /// A visible enemy unit or building.
    Blocked,
}

fn seen(state: &GameState, mover: &UnitInstance, pos: TilePos) -> Seen {
    let visible = visible_to(state, mover.owner, pos);
    let enemy_building = state
        .building_at(pos)
        .is_some_and(|b| !state.are_friendly(b.owner, mover.owner));
    match state.unit_at(pos).filter(|u| u.id != mover.id) {
        Some(u) if !state.are_friendly(u.owner, mover.owner) => {
            if visible {
                Seen::Blocked
            } else {
                Seen::Free
            }
        }
        Some(_) => Seen::PassOnly,
        None if enemy_building && visible => Seen::Blocked,
        None => Seen::Free,
    }
}

/// Every tile the unit can end its move on this turn, with the cheapest cost, within its
/// remaining move points. Its own tile is not included.
pub fn reachable_tiles(state: &GameState, data: &GameData, unit: UnitId) -> BTreeMap<TilePos, u32> {
    let (costs, _) = search(state, data, unit);
    let u = &state.units[&unit];
    costs
        .into_iter()
        .filter(|(p, _)| Some(*p) != u.pos && seen(state, u, *p) == Seen::Free)
        .collect()
}

/// The cheapest path from the unit to `target` within its move points, excluding the start
/// tile, or `None` if it cannot end there.
pub fn find_path(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    target: TilePos,
) -> Option<Vec<TilePos>> {
    let u = &state.units[&unit];
    if Some(target) == u.pos || seen(state, u, target) != Seen::Free {
        return None;
    }
    let (costs, parent) = search(state, data, unit);
    costs.get(&target)?;
    Some(trace(&parent, u.pos, target))
}

/// The tiles the unit could end a move on from where it stands with its full speed, whether or
/// not it has moved or acted: how far it reaches, shown for a unit that is done for the turn.
pub fn move_range(state: &GameState, data: &GameData, unit: UnitId) -> Vec<TilePos> {
    let u = &state.units[&unit];
    let (costs, _) = search_within(state, data, unit, effective_speed(state, data, u));
    costs
        .into_keys()
        .filter(|p| Some(*p) != u.pos && seen(state, u, *p) == Seen::Free)
        .collect()
}

/// Every tile `reachable_tiles` gives, with the path `find_path` would choose, from one search.
pub fn reachable_paths(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
) -> BTreeMap<TilePos, Vec<TilePos>> {
    let u = &state.units[&unit];
    let (costs, parent) = search(state, data, unit);
    costs
        .into_keys()
        .filter(|p| Some(*p) != u.pos && seen(state, u, *p) == Seen::Free)
        .map(|p| (p, trace(&parent, u.pos, p)))
        .collect()
}

/// The path to `target` through the search's parents, start tile excluded.
fn trace(
    parent: &BTreeMap<TilePos, TilePos>,
    start: Option<TilePos>,
    target: TilePos,
) -> Vec<TilePos> {
    let mut path = vec![target];
    let mut at = target;
    while let Some(&prev) = parent.get(&at) {
        if Some(prev) == start {
            break;
        }
        path.push(prev);
        at = prev;
    }
    path.reverse();
    path
}

/// Bounded Dijkstra from the unit's tile over tiles its team sees as passable. Ties break on
/// `TilePos` order, so the chosen path is the same on every machine.
fn search(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
) -> (BTreeMap<TilePos, u32>, BTreeMap<TilePos, TilePos>) {
    search_within(state, data, unit, state.units[&unit].move_points)
}

/// `search` with `budget` move points instead of the unit's own.
fn search_within(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    budget: u32,
) -> (BTreeMap<TilePos, u32>, BTreeMap<TilePos, TilePos>) {
    let u = &state.units[&unit];
    let rec = &data.units[&u.kind];
    let mut costs = BTreeMap::new();
    let mut parent = BTreeMap::new();
    let Some(start) = u.pos else {
        return (costs, parent);
    };
    let mut heap = BinaryHeap::new();
    costs.insert(start, 0);
    heap.push(Reverse((0u32, start)));
    while let Some(Reverse((cost, pos))) = heap.pop() {
        if costs.get(&pos).is_some_and(|c| *c < cost) {
            continue;
        }
        for next in state.map.cardinal_neighbours(pos) {
            let Some(step) = tile_move_cost(state, data, rec, next) else {
                continue;
            };
            if seen(state, u, next) == Seen::Blocked {
                continue;
            }
            let total = cost + step;
            if total <= budget && costs.get(&next).is_none_or(|c| total < *c) {
                costs.insert(next, total);
                parent.insert(next, pos);
                heap.push(Reverse((total, next)));
            }
        }
    }
    (costs, parent)
}

/// Checks a planned path (start tile excluded) against what the mover's team sees and returns
/// its cost (REQUIREMENTS.md §7.8). The `MoveUnit` validation.
pub fn check_path(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    path: &[TilePos],
) -> Result<u32, MoveError> {
    can_move(state, unit)?;
    let u = &state.units[&unit];
    let rec = &data.units[&u.kind];
    let mut at = u.pos.ok_or(MoveError::NotOnMap)?;
    let last = *path.last().ok_or(MoveError::EmptyPath)?;
    let mut cost = 0;
    for &next in path {
        if !state.map.in_bounds(next) || state.map.manhattan(at, next) != 1 {
            return Err(MoveError::NotAdjacent(next));
        }
        cost += tile_move_cost(state, data, rec, next).ok_or(MoveError::Impassable(next))?;
        if seen(state, u, next) == Seen::Blocked {
            return Err(MoveError::Blocked(next));
        }
        at = next;
    }
    if seen(state, u, last) != Seen::Free {
        return Err(MoveError::DestinationOccupied(last));
    }
    if cost > u.move_points {
        return Err(MoveError::TooFar {
            cost,
            left: u.move_points,
        });
    }
    Ok(cost)
}

/// What happens when the unit walks a checked path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkResult {
    /// Where the unit ends: the path's end, or before an ambush.
    pub end: TilePos,
    /// Move points of the tiles up to `end`. The apply step sets the unit's move points to 0
    /// whatever this is: a unit moves once.
    pub cost: u32,
    /// The tile of the enemy that stopped the unit, if any. An ambushed unit also loses its
    /// action.
    pub ambushed_by: Option<TilePos>,
}

/// Walks `path` (already accepted by `check_path`): the unit stops before the first tile holding
/// an enemy unit or building, seen or not, backing up past tiles held by friendly units to the
/// last tile it may end on (REQUIREMENTS.md §7.8).
pub fn walk_path(state: &GameState, data: &GameData, unit: UnitId, path: &[TilePos]) -> WalkResult {
    let u = &state.units[&unit];
    let rec = &data.units[&u.kind];
    let start = u.pos.expect("checked path");
    let enemy_at = |p: TilePos| {
        state
            .unit_at(p)
            .is_some_and(|o| !state.are_friendly(o.owner, u.owner))
            || state
                .building_at(p)
                .is_some_and(|b| !state.are_friendly(b.owner, u.owner))
    };
    let blocker = path.iter().position(|p| enemy_at(*p));
    let walked = &path[..blocker.unwrap_or(path.len())];
    // The last walked tile with no other unit on it; the start tile if none.
    let stop = walked
        .iter()
        .rposition(|p| state.unit_at(*p).is_none_or(|o| o.id == u.id))
        .map(|i| i + 1)
        .unwrap_or(0);
    let cost = walked[..stop]
        .iter()
        .map(|p| tile_move_cost(state, data, rec, *p).expect("checked path"))
        .sum();
    WalkResult {
        end: if stop == 0 { start } else { walked[stop - 1] },
        cost,
        ambushed_by: blocker.map(|i| path[i]),
    }
}
