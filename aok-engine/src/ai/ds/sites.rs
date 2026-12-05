//! Where the DS AI builds: the site chooser `FUN_0215cf20` (BUILD projects) and the site test
//! `FUN_0215f5ac` (leaf requirements, strategy rule 5). ROM Findings/AI.md §3.

use super::data::Personality;
use super::economy::Economy;
use super::info::{Info, explored, steps};
use crate::data::GameData;
use crate::data::building::{BuildingCategory, BuildingKind};
use crate::data::map::{ResourceTileKind, TilePos};
use crate::state::{GameState, PlayerId, UnitId};
use crate::systems::building::site_valid;
use crate::systems::movement::reachable_paths;

/// The four cardinal offsets and the diagonal the TC test pairs with each (stack tables
/// +0x410 and +0x440 of `FUN_0215cf20`).
const CARDINALS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
const PAIRED_DIAGONALS: [(i32, i32); 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
/// Towers go on a Town Center's diagonals; other town buildings on its cardinals.
const DIAGONALS: [(i32, i32); 4] = [(-1, -1), (1, 1), (1, -1), (-1, 1)];

fn resource(state: &GameState, t: TilePos, want: ResourceTileKind) -> bool {
    state.map.resource_tiles.get(&t) == Some(&want)
}

fn mill_flag(state: &GameState, t: TilePos) -> bool {
    state.map.mill_flag_tiles.contains_key(&t)
}

/// The resource tiles a Mill or Mine goes on.
fn resource_kind(kind: BuildingKind) -> Option<ResourceTileKind> {
    match kind {
        BuildingKind::Mill => Some(ResourceTileKind::Wheat),
        BuildingKind::Mine => Some(ResourceTileKind::GoldDeposit),
        _ => None,
    }
}

/// The buildings a kind is placed around, and the offsets from them.
fn anchors(
    state: &GameState,
    player: PlayerId,
    kind: BuildingKind,
) -> (Vec<TilePos>, &'static [(i32, i32); 4]) {
    let anchor = if kind == BuildingKind::Farm {
        BuildingKind::Mill
    } else {
        BuildingKind::TownCenter
    };
    let offsets = if kind == BuildingKind::Tower {
        &DIAGONALS
    } else {
        &CARDINALS
    };
    let at = state
        .buildings
        .values()
        .filter(|b| b.owner == player && b.kind == anchor)
        .map(|b| b.pos)
        .collect();
    (at, offsets)
}

/// `FUN_0215f5ac`: whether `kind` has a site at all. Town Centers, Castles and Wonders always
/// do; Mills and Mines need an unclaimed resource tile (or a Mill flag); the rest a valid tile
/// next to an own Town Center (Farms: Mill).
pub fn has_site(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
    kind: BuildingKind,
    eco: &Economy,
) -> bool {
    match kind {
        BuildingKind::TownCenter | BuildingKind::Castle | BuildingKind::Wonder => true,
        BuildingKind::Mill | BuildingKind::Mine => {
            let want = resource_kind(kind).expect("Mill or Mine");
            state
                .map
                .resource_tiles
                .iter()
                .filter(|(_, k)| **k == want)
                .map(|(t, _)| *t)
                .chain(
                    state
                        .map
                        .mill_flag_tiles
                        .keys()
                        .copied()
                        .filter(|_| kind == BuildingKind::Mill),
                )
                .any(|t| state.building_at(t).is_none() && !eco.build_at(t, None))
        }
        _ => {
            let (at, offsets) = anchors(state, player, kind);
            at.iter().any(|a| {
                offsets.iter().any(|(dx, dy)| {
                    state
                        .map
                        .offset(*a, *dx, *dy)
                        .is_some_and(|t| site_valid(state, data, player, kind, t, None).is_ok())
                })
            })
        }
    }
}

/// The tiles a villager reaches this turn, its own first, in walking order.
fn walk_order(state: &GameState, data: &GameData, villager: UnitId) -> Vec<TilePos> {
    let Some(pos) = state.units[&villager].pos else {
        return Vec::new();
    };
    let mut tiles: Vec<(usize, TilePos)> = reachable_paths(state, data, villager)
        .into_iter()
        .map(|(t, p)| (p.len(), t))
        .collect();
    tiles.push((0, pos));
    tiles.sort();
    tiles.dedup();
    tiles.into_iter().map(|(_, t)| t).collect()
}

/// Nearest of `candidates` to `from`, preferring one the villager is safe on.
fn nearest_safe(
    state: &GameState,
    data: &GameData,
    info: &Info,
    villager: UnitId,
    from: TilePos,
    candidates: impl Iterator<Item = TilePos>,
) -> Option<TilePos> {
    let mut nearest: Option<(u32, TilePos)> = None;
    let mut safe: Option<(u32, TilePos)> = None;
    for t in candidates {
        let d = state.map.manhattan(from, t);
        if nearest.is_none_or(|(b, _)| d < b) {
            nearest = Some((d, t));
        }
        if safe.is_none_or(|(b, _)| d < b) && !info.dangerous(state, data, villager, t) {
            safe = Some((d, t));
        }
    }
    safe.or(nearest).map(|(_, t)| t)
}

/// `FUN_0215cf20`: the site of a BUILD project for `kind`, as seen from `villager`. `this` is
/// the project's index, whose own site does not count as taken.
#[allow(clippy::too_many_arguments)]
pub fn choose_site(
    state: &GameState,
    data: &GameData,
    info: &Info,
    pers: &Personality,
    player: PlayerId,
    kind: BuildingKind,
    villager: UnitId,
    eco: &Economy,
    this: Option<usize>,
) -> Option<TilePos> {
    let pos = state.units[&villager].pos?;
    // A Town Center or Mill goes back on its flag when one is near (rule 22's sites). Medium
    // and Hard only consider explored flags.
    if matches!(kind, BuildingKind::TownCenter | BuildingKind::Mill) {
        let flags = if kind == BuildingKind::TownCenter {
            &state.map.white_flag_tiles
        } else {
            &state.map.mill_flag_tiles
        };
        for &f in flags.keys() {
            if pers.site_flag && !explored(state, player, f) {
                continue;
            }
            let near = f == pos || steps(state, data, villager, f, 19).is_some_and(|s| s > 0);
            if near && !eco.build_at(f, this) {
                return Some(f);
            }
        }
    }
    match kind {
        BuildingKind::TownCenter => {
            // The reachable tile with the most free town-building slots around it, at least 7
            // from the Town Center nearest the villager.
            let nearest_tc = state
                .buildings
                .values()
                .filter(|b| b.kind == BuildingKind::TownCenter && b.hp > 0)
                .map(|b| b.pos)
                .min_by_key(|p| (state.map.manhattan(pos, *p), *p));
            let mut best: Option<(u32, TilePos)> = None;
            for c in walk_order(state, data, villager) {
                if site_valid(state, data, player, kind, c, Some(villager)).is_err() {
                    continue;
                }
                if nearest_tc.is_some_and(|tc| state.map.manhattan(c, tc) < 7) {
                    continue;
                }
                let free = |t: TilePos| -> bool {
                    !resource(state, t, ResourceTileKind::Wheat) && !mill_flag(state, t)
                };
                let mut slots = 0;
                for (&(dx, dy), &(ex, ey)) in CARDINALS.iter().zip(PAIRED_DIAGONALS.iter()) {
                    let clear = [(dx, dy), (2 * dx, 2 * dy), (ex, ey)]
                        .iter()
                        .all(|(x, y)| state.map.offset(c, *x, *y).is_none_or(free));
                    if !clear {
                        continue;
                    }
                    let Some(t) = state.map.offset(c, dx, dy) else {
                        continue;
                    };
                    let terrain = &data.terrain[state.map.terrain(t)];
                    if state.building_at(t).is_none()
                        && terrain.buildings_allowed.contains(BuildingCategory::Other)
                        && !info.dangerous(state, data, villager, t)
                        && free(t)
                        && !resource(state, t, ResourceTileKind::GoldDeposit)
                    {
                        slots += 1;
                    }
                }
                if best.is_none_or(|(b, _)| slots > b) {
                    best = Some((slots, c));
                    if slots == 4 {
                        break;
                    }
                }
            }
            best.map(|(_, t)| t)
        }
        BuildingKind::Mill | BuildingKind::Mine => {
            // The nearest unclaimed resource tile; Easy only knows explored ones.
            let want = resource_kind(kind).expect("Mill or Mine");
            let tiles = state
                .map
                .resource_tiles
                .iter()
                .filter(|(_, k)| **k == want)
                .map(|(t, _)| *t)
                .filter(|t| pers.site_flag || explored(state, player, *t))
                .filter(|t| state.building_at(*t).is_none() && !eco.build_at(*t, this));
            nearest_safe(state, data, info, villager, pos, tiles)
        }
        BuildingKind::Castle | BuildingKind::Wonder => {
            // The last valid tile the villager reaches, once the player has a Town Center or
            // Mill (the ROM's distance test against them never rejects a tile).
            let has_anchor = state.buildings.values().any(|b| {
                b.owner == player
                    && b.hp > 0
                    && matches!(b.kind, BuildingKind::TownCenter | BuildingKind::Mill)
            });
            if !has_anchor {
                return None;
            }
            walk_order(state, data, villager)
                .into_iter()
                .rev()
                .find(|t| site_valid(state, data, player, kind, *t, Some(villager)).is_ok())
        }
        _ => {
            let (at, offsets) = anchors(state, player, kind);
            let tiles = at
                .iter()
                .flat_map(|a| {
                    offsets
                        .iter()
                        .filter_map(move |(dx, dy)| state.map.offset(*a, *dx, *dy))
                })
                .filter(|t| site_valid(state, data, player, kind, *t, None).is_ok())
                .collect::<Vec<_>>();
            nearest_safe(state, data, info, villager, pos, tiles.into_iter())
        }
    }
}
