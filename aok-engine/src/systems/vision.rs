//! Team vision (REQUIREMENTS.md §4.3, §15.2, ARCHITECTURE.md §8.2).
//!
//! Sight is a 4-connected flood fill from the source's tile (the ROM's `Hero::SightFloodFill`):
//! entering a tile costs its terrain `sight_cost`, and a tile is seen when the budget left is
//! still ≥ 0.

use crate::data::GameData;
use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::tech::{SightTarget, TechEffect};
use crate::modifier::stack::unit_matches;
use crate::state::{GameState, PlayerId, TeamId, UnitInstance, VisibilityMap, VisibilityState};
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// The tiles seen from `from` with `budget` sight points, `from` included.
pub fn sight_tiles(
    state: &GameState,
    data: &GameData,
    from: TilePos,
    budget: u32,
) -> BTreeSet<TilePos> {
    let mut best: BTreeMap<TilePos, u32> = BTreeMap::new();
    let mut heap = BinaryHeap::new();
    best.insert(from, budget);
    heap.push((budget, from));
    while let Some((left, pos)) = heap.pop() {
        if best.get(&pos).is_some_and(|b| *b > left) {
            continue;
        }
        for next in state.map.cardinal_neighbours(pos) {
            let cost = u32::from(data.terrain[state.map.terrain(next)].sight_cost);
            let Some(rest) = left.checked_sub(cost) else {
                continue;
            };
            if best.get(&next).is_none_or(|b| rest > *b) {
                best.insert(next, rest);
                // A tile costing 0 is seen but stops the spread (Fov::GetSightCost).
                if cost > 0 {
                    heap.push((rest, next));
                }
            }
        }
    }
    best.into_keys().collect()
}

/// A unit's sight points: base sight plus researched sight techs. `on_tile` adds the terrain
/// sight bonus of its tile (team vision); hero-power "in sight" checks leave it out.
pub fn unit_sight(state: &GameState, data: &GameData, unit: &UnitInstance, on_tile: bool) -> u32 {
    let rec = &data.units[&unit.kind];
    let player = state.player(unit.owner);
    let techs: u32 = researched(state, data, unit.owner)
        .filter_map(|e| match e {
            TechEffect::SightBonus {
                target: SightTarget::Units(pred),
                delta,
            } if unit_matches(pred, rec, player.age) => Some(u32::from(*delta)),
            _ => None,
        })
        .sum();
    let tile = match (on_tile, unit.pos) {
        (true, Some(p)) => u32::from(data.terrain[state.map.terrain(p)].sight_boost),
        _ => 0,
    };
    u32::from(rec.sight) + techs + tile
}

fn building_sight(state: &GameState, data: &GameData, owner: PlayerId, kind: BuildingKind) -> u32 {
    let techs: u32 = researched(state, data, owner)
        .filter_map(|e| match e {
            TechEffect::SightBonus {
                target: SightTarget::Building(k),
                delta,
            } if *k == kind => Some(u32::from(*delta)),
            _ => None,
        })
        .sum();
    u32::from(data.buildings[&kind].sight) + techs
}

fn researched<'a>(
    state: &'a GameState,
    data: &'a GameData,
    player: PlayerId,
) -> impl Iterator<Item = &'a TechEffect> {
    state
        .player(player)
        .researched_techs
        .iter()
        .filter_map(|t| data.techs.get(t))
        .flat_map(|t| &t.effects)
}

/// Everything the team sees right now: its units' and buildings' sight, plus SPIES.
pub fn tiles_in_sight(state: &GameState, data: &GameData, team: TeamId) -> BTreeSet<TilePos> {
    let mine = |p: PlayerId| state.team_of(p) == team;
    let mut seen = BTreeSet::new();
    for u in state.units.values().filter(|u| mine(u.owner) && u.hp > 0) {
        if let Some(pos) = u.pos {
            seen.extend(sight_tiles(
                state,
                data,
                pos,
                unit_sight(state, data, u, true),
            ));
        }
    }
    // A 2×2 building sees from each of its tiles.
    for b in state
        .buildings
        .values()
        .filter(|b| mine(b.owner) && b.hp > 0)
    {
        let budget = building_sight(state, data, b.owner, b.kind);
        for tile in state
            .map
            .footprint(b.pos, data.buildings[&b.kind].footprint)
        {
            seen.extend(sight_tiles(state, data, tile, budget));
        }
    }
    let spies = state.players.iter().any(|p| {
        mine(p.id) && researched(state, data, p.id).any(|e| matches!(e, TechEffect::Spies))
    });
    if spies {
        seen.extend(spies_tiles(state, data, team));
    }
    seen
}

/// REQUIREMENTS.md §15.2 (DIVERGENCE §18 #3): every enemy Town Center complex (the TC and the
/// town buildings orthogonally next to it) and every enemy Tower, derived from the current map.
fn spies_tiles(state: &GameState, data: &GameData, team: TeamId) -> BTreeSet<TilePos> {
    let enemy = |p: PlayerId| state.team_of(p) != team;
    let mut tiles = BTreeSet::new();
    for b in state
        .buildings
        .values()
        .filter(|b| enemy(b.owner) && b.hp > 0)
    {
        match b.kind {
            BuildingKind::TownCenter => {
                tiles.insert(b.pos);
                for n in state.map.cardinal_neighbours(b.pos) {
                    let town = state.building_at(n).is_some_and(|o| {
                        o.owner == b.owner && data.buildings[&o.kind].is_town_building
                    });
                    if town {
                        tiles.insert(n);
                    }
                }
            }
            BuildingKind::Tower => {
                tiles.insert(b.pos);
            }
            _ => {}
        }
    }
    tiles
}

/// The team's new visibility map from its previous one (ARCHITECTURE.md §8.2). Tiles in sight
/// are `Visible`. Others keep their memory: seen before → `FogOfWar` (or still `Visible` with fog
/// of war off); never seen → `Blackmap` (or explored from the start with Blackmap off).
pub fn recompute_visibility(state: &GameState, data: &GameData, team: TeamId) -> VisibilityMap {
    let in_sight = tiles_in_sight(state, data, team);
    let fog = state.config.fog_of_war;
    let blackmap = state.config.blackmap;
    let remembered = if fog {
        VisibilityState::FogOfWar
    } else {
        VisibilityState::Visible
    };
    let previous = &state.visibility[&team];
    let mut map = VisibilityMap::all(VisibilityState::Blackmap, &state.map);
    for (i, tile) in map.tiles.iter_mut().enumerate() {
        *tile = match previous.tiles[i] {
            VisibilityState::Blackmap if blackmap => VisibilityState::Blackmap,
            _ => remembered,
        };
    }
    for pos in in_sight {
        let i = state.map.index(pos);
        map.tiles[i] = VisibilityState::Visible;
    }
    map
}

/// Every tile `Visible`: the replay viewer and a defeated human (ARCHITECTURE.md §11.4).
pub fn full_visibility_map(state: &GameState) -> VisibilityMap {
    VisibilityMap::all(VisibilityState::Visible, &state.map)
}
