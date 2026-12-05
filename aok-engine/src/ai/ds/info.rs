//! The DS AI's InfoManager (ROM Findings/AI.md §4): threat maps, the danger test, choke points
//! and path lengths. Built once at the start of the AI's turn from the whole state.

use crate::data::GameData;
use crate::data::map::TilePos;
use crate::data::unit::{Ability, UnitRecord};
use crate::state::{GameState, PlayerId, UnitId, VisibilityState};
use crate::systems::movement::{effective_speed, tile_move_cost};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Per player, per tile: the largest ATK × HP among the player's combat units that can strike
/// the tile this turn (InfoManager +0x128, filled by `FUN_02160430`), and the same for melee
/// units only (+0x12c).
pub struct Info {
    width: usize,
    threat: BTreeMap<PlayerId, Vec<u32>>,
    melee: BTreeMap<PlayerId, Vec<u32>>,
}

impl Info {
    pub fn new(state: &GameState, data: &GameData) -> Self {
        let width = usize::from(state.map.width);
        let size = width * usize::from(state.map.height);
        let mut threat: BTreeMap<PlayerId, Vec<u32>> = BTreeMap::new();
        let mut melee: BTreeMap<PlayerId, Vec<u32>> = BTreeMap::new();
        for p in &state.players {
            threat.insert(p.id, vec![0; size]);
            melee.insert(p.id, vec![0; size]);
        }
        for u in state.units.values() {
            let rec = &data.units[&u.kind];
            // Combat units other than Villagers (and ships and trade carts, which this game has
            // no land equivalent of).
            if u.pos.is_none() || !rec.combat_unit || rec.abilities.contains(Ability::Build) {
                continue;
            }
            let value = rec.attack_stat * u.hp;
            let is_melee = rec.attack_range <= 1;
            for t in strike_tiles(state, data, u.id) {
                let i = usize::from(t.y) * width + usize::from(t.x);
                let cell = &mut threat.get_mut(&u.owner).expect("every player")[i];
                *cell = (*cell).max(value);
                if is_melee {
                    let cell = &mut melee.get_mut(&u.owner).expect("every player")[i];
                    *cell = (*cell).max(value);
                }
            }
        }
        Self {
            width,
            threat,
            melee,
        }
    }

    fn at(&self, map: &BTreeMap<PlayerId, Vec<u32>>, p: PlayerId, t: TilePos) -> u32 {
        map.get(&p)
            .and_then(|v| v.get(usize::from(t.y) * self.width + usize::from(t.x)))
            .copied()
            .unwrap_or(0)
    }

    pub fn threat(&self, p: PlayerId, t: TilePos) -> u32 {
        self.at(&self.threat, p, t)
    }

    pub fn melee(&self, p: PlayerId, t: TilePos) -> u32 {
        self.at(&self.melee, p, t)
    }

    /// `FUN_020cf444`: the enemy teams' threat on `t` (`FUN_020fba44`, a sum over players)
    /// exceeds the unit's DEF × HP / 10.
    pub fn dangerous(&self, state: &GameState, data: &GameData, unit: UnitId, t: TilePos) -> bool {
        let u = &state.units[&unit];
        let enemy: u32 = state
            .players
            .iter()
            .filter(|p| state.team_of(p.id) != state.team_of(u.owner))
            .map(|p| self.threat(p.id, t))
            .sum();
        enemy > data.units[&u.kind].defense_stat * u.hp / 10
    }
}

/// Tiles a unit reaches with its full move points (`FUN_020ddefc`): own-team buildings cost 1,
/// enemy buildings block, other units are ignored. Includes its own tile.
pub fn reach(state: &GameState, data: &GameData, unit: UnitId) -> BTreeSet<TilePos> {
    let u = &state.units[&unit];
    let Some(start) = u.pos else {
        return BTreeSet::new();
    };
    let rec = &data.units[&u.kind];
    let budget = effective_speed(state, data, u);
    let mut best: BTreeMap<TilePos, u32> = BTreeMap::new();
    best.insert(start, 0);
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        let spent = best[&p];
        for n in state.map.cardinal_neighbours(p) {
            if state
                .building_at(n)
                .is_some_and(|b| !state.are_friendly(b.owner, u.owner))
            {
                continue;
            }
            let Some(c) = tile_move_cost(state, data, rec, n) else {
                continue;
            };
            let total = spent + c;
            if total <= budget && best.get(&n).is_none_or(|b| total < *b) {
                best.insert(n, total);
                queue.push_back(n);
            }
        }
    }
    best.into_keys().collect()
}

/// Tiles a unit can strike this turn: within attack range of a tile it reaches.
pub fn strike_tiles(state: &GameState, data: &GameData, unit: UnitId) -> BTreeSet<TilePos> {
    let range = i32::from(data.units[&state.units[&unit].kind].attack_range.max(1));
    let mut out = BTreeSet::new();
    for p in reach(state, data, unit) {
        for dy in -range..=range {
            let span = range - dy.abs();
            for dx in -span..=span {
                if let Some(t) = state.map.offset(p, dx, dy) {
                    out.insert(t);
                }
            }
        }
    }
    out
}

/// Steps (tiles) on the shortest walk from the unit to `goal` over tiles it can enter, ignoring
/// other units (`FUN_02161b7c` / `FUN_02161c60`); `None` past `limit` steps.
pub fn steps(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    goal: TilePos,
    limit: u32,
) -> Option<u32> {
    let u = &state.units[&unit];
    let start = u.pos?;
    if start == goal {
        return Some(0);
    }
    let rec = &data.units[&u.kind];
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([(start, 0u32)]);
    while let Some((p, d)) = queue.pop_front() {
        if d >= limit {
            continue;
        }
        for n in state.map.cardinal_neighbours(p) {
            if !seen.insert(n) || tile_move_cost(state, data, rec, n).is_none() {
                continue;
            }
            if n == goal {
                return Some(d + 1);
            }
            queue.push_back((n, d + 1));
        }
    }
    None
}

/// `FUN_020cdcdc`: a tile hemmed in for this kind of unit: blocked east and west, or north and
/// south, or blocked north-west (north-east) together with any of five tiles across. Blocked =
/// impassable for it, Mountains (terrain id 2) or Swamp (5). The ROM's first test, a map point
/// with hash bebed10c (a campaign map feature), has no equivalent here.
pub fn is_choke(state: &GameState, data: &GameData, rec: &UnitRecord, t: TilePos) -> bool {
    let blocked = |dx: i32, dy: i32| -> bool {
        let Some(n) = state.map.offset(t, dx, dy) else {
            return true;
        };
        let terrain = &data.terrain[state.map.terrain(n)];
        tile_move_cost(state, data, rec, n).is_none_or(|c| !(1..=5).contains(&c))
            || matches!(terrain.terrain_id, 2 | 5)
    };
    if blocked(1, 0) && blocked(-1, 0) {
        return true;
    }
    if blocked(0, 1) && blocked(0, -1) {
        return true;
    }
    if blocked(-1, -1)
        && (blocked(1, 0) || blocked(1, 1) || blocked(0, 1) || blocked(1, -1) || blocked(-1, 1))
    {
        return true;
    }
    blocked(1, -1)
        && (blocked(-1, 0) || blocked(-1, 1) || blocked(0, 1) || blocked(-1, -1) || blocked(1, 1))
}

/// `Fog::IsExplored` for the player's team: the tile has been seen.
pub fn explored(state: &GameState, player: PlayerId, t: TilePos) -> bool {
    state
        .visibility
        .get(&state.team_of(player))
        .is_none_or(|v| v.get(&state.map, t) != VisibilityState::Blackmap)
}
