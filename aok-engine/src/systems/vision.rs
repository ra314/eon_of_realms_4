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
use crate::state::{
    GameState, PlayerId, SightCache, SightIndex, SightSources, TeamId, UnitInstance, VisibilityMap,
    VisibilityState,
};
use std::collections::{BTreeSet, BinaryHeap};
use std::sync::Arc;

/// The tiles seen from `from` with `budget` sight points, `from` included.
pub fn sight_tiles(
    state: &GameState,
    data: &GameData,
    from: TilePos,
    budget: u32,
) -> BTreeSet<TilePos> {
    let mut out = BTreeSet::new();
    flood(state, data, from, budget, |p| {
        out.insert(p);
    });
    out
}

/// The sight flood fill, calling `seen` once per tile seen. Every tile but a 0-cost one costs at
/// least 1, so the fill stays within `budget` + 1 tiles of `from` (a 0-cost tile is seen but
/// does not spread); the best budgets live in a dense box of that radius.
fn flood(
    state: &GameState,
    data: &GameData,
    from: TilePos,
    budget: u32,
    mut seen: impl FnMut(TilePos),
) {
    let r = i32::try_from(budget)
        .unwrap_or(i32::MAX / 4)
        .saturating_add(1);
    let side = (2 * r + 1) as usize;
    let slot = |p: TilePos| {
        let (dx, dy) = state.map.delta(from, p);
        (dy + r) as usize * side + (dx + r) as usize
    };
    // Best remaining budget + 1 per tile; 0 = not reached.
    let mut best = vec![0u32; side * side];
    let mut heap = BinaryHeap::new();
    best[slot(from)] = budget + 1;
    seen(from);
    heap.push((budget, from));
    while let Some((left, pos)) = heap.pop() {
        if best[slot(pos)] > left + 1 {
            continue;
        }
        for next in state.map.cardinal_neighbours(pos) {
            let cost = u32::from(data.terrain[state.map.terrain(next)].sight_cost);
            let Some(rest) = left.checked_sub(cost) else {
                continue;
            };
            let b = &mut best[slot(next)];
            if *b == 0 {
                seen(next);
            }
            if rest + 1 > *b {
                *b = rest + 1;
                // A tile costing 0 is seen but stops the spread (Fov::GetSightCost).
                if cost > 0 {
                    heap.push((rest, next));
                }
            }
        }
    }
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
    let base = state
        .mission
        .script
        .stats
        .get(&unit.id)
        .and_then(|o| o.sight)
        .unwrap_or(u32::from(rec.sight));
    base + techs + tile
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
    let mut seen = BTreeSet::new();
    for_each_in_sight(state, data, team, |p| {
        seen.insert(p);
    });
    seen
}

/// Calls `seen` for every tile the team sees, possibly more than once per tile.
fn for_each_in_sight(state: &GameState, data: &GameData, team: TeamId, seen: impl FnMut(TilePos)) {
    for_each_seen_by(state, data, &sight_sources(state, data, team), seen);
}

/// Calls `seen` once per tile each source sees: a tile seen by two sources is reported twice.
pub fn for_each_seen_by(
    state: &GameState,
    data: &GameData,
    sources: &SightSources,
    mut seen: impl FnMut(TilePos),
) {
    for &(pos, budget) in &sources.floods {
        flood(state, data, pos, budget, &mut seen);
    }
    sources.spies.iter().copied().for_each(seen);
}

/// The sources in `a` and not in `b`, counting repeats (two units may share a tile and sight).
pub fn sources_minus(a: &SightSources, b: &SightSources) -> SightSources {
    fn minus<T: Ord + Copy>(a: &[T], b: &[T]) -> Vec<T> {
        let mut rest = b.to_vec();
        rest.sort_unstable();
        let mut out = Vec::new();
        for x in a {
            match rest.binary_search(x) {
                Ok(i) => {
                    rest.remove(i);
                }
                Err(_) => out.push(*x),
            }
        }
        out
    }
    SightSources {
        floods: minus(&a.floods, &b.floods),
        spies: minus(&a.spies, &b.spies),
    }
}

/// What the team sees from: its live units' tiles and sight, each tile of its live buildings,
/// and SPIES (ARCHITECTURE.md §8.2). Cheap next to the flood fills it stands for.
pub fn sight_sources(state: &GameState, data: &GameData, team: TeamId) -> SightSources {
    let mine = |p: PlayerId| state.team_of(p) == team;
    let mut floods = Vec::new();
    for u in state.units.values().filter(|u| mine(u.owner) && u.hp > 0) {
        if let Some(pos) = u.pos {
            floods.push((pos, unit_sight(state, data, u, true)));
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
            floods.push((tile, budget));
        }
    }
    let spies = state.players.iter().any(|p| {
        mine(p.id) && researched(state, data, p.id).any(|e| matches!(e, TechEffect::Spies))
    });
    let spies = if spies {
        spies_tiles(state, data, team).into_iter().collect()
    } else {
        Vec::new()
    };
    SightSources { floods, spies }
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
    visibility_from(state, data, team, sight_sources(state, data, team))
}

/// `recompute_visibility` from sources already gathered; the map remembers them.
pub fn visibility_from(
    state: &GameState,
    data: &GameData,
    team: TeamId,
    sources: SightSources,
) -> VisibilityMap {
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
    let mut counts = vec![0u16; map.tiles.len()];
    for_each_seen_by(state, data, &sources, |pos| {
        let i = state.map.index(pos);
        map.tiles[i] = VisibilityState::Visible;
        counts[i] += 1;
    });
    map.sources = SightCache(Some(Arc::new(SightIndex { sources, counts })));
    map
}

/// Every tile `Visible`: the replay viewer and a defeated human (ARCHITECTURE.md §11.4).
pub fn full_visibility_map(state: &GameState) -> VisibilityMap {
    VisibilityMap::all(VisibilityState::Visible, &state.map)
}
