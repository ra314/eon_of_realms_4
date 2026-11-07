//! Building rules (REQUIREMENTS.md §5, ARCHITECTURE.md §8.9, §8.10, §19.1): placement, training
//! offers and Market offers.

use crate::data::building::{BuildingKind, BuildingRecord};
use crate::data::map::{ResourceTileKind, TilePos};
use crate::data::tech::TechEffect;
use crate::data::unit::Ability;
use crate::data::{Age, GameData, ResourceCost, UnitKind};
use crate::modifier::{CostKind, demolish_refund, effective_cost};
use crate::prng::PrngState;
use crate::state::{
    BuildingId, BuildingInstance, GameState, MarketOffer, PlayerId, VisibilityState,
};
use serde::{Deserialize, Serialize};

/// Minimum Manhattan distance between Town Centers, and from white flags (REQUIREMENTS.md §5.4a).
pub const TC_SPACING: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum PlacementError {
    #[error("this unit cannot build")]
    NotABuilder,
    #[error("the builder has already acted this turn")]
    AlreadyActed,
    #[error("a newly trained unit cannot build until its owner's next turn")]
    NewlyTrained,
    #[error("the building must be placed on the builder's tile")]
    NotOnBuilderTile,
    #[error("not available in this age")]
    WrongAge,
    #[error("a Town Center must be built first")]
    NeedsTownCenter,
    #[error("the building cap is reached")]
    CapReached,
    #[error("the terrain does not allow this building")]
    Terrain,
    #[error("a tile is off the map")]
    OffMap,
    #[error("a tile already holds a building or another unit")]
    Occupied,
    #[error("the tile has not been explored")]
    Unexplored,
    #[error("town buildings go beside an own completed Town Center")]
    NotBesideTownCenter,
    #[error("Farms go beside an own completed Mill")]
    NotBesideMill,
    #[error("Mills go on wheat and Mines on gold")]
    NeedsResource,
    #[error("too close to another Town Center or a white flag")]
    TooCloseToTownCenter,
    #[error("Town Centers cannot go on wheat, gold or relics")]
    ResourceTile,
}

/// Whether `builder` may place `kind` anchored at `pos` (REQUIREMENTS.md §5.4–§5.7,
/// ARCHITECTURE.md §19.1). Affordability is checked by the command.
pub fn placement_valid(
    state: &GameState,
    data: &GameData,
    builder: crate::state::UnitId,
    kind: BuildingKind,
    pos: TilePos,
) -> Result<(), PlacementError> {
    let u = &state.units[&builder];
    let player = u.owner;
    if !data.units[&u.kind].abilities.contains(Ability::Build) {
        return Err(PlacementError::NotABuilder);
    }
    if u.has_acted {
        return Err(PlacementError::AlreadyActed);
    }
    if u.is_newly_trained {
        return Err(PlacementError::NewlyTrained);
    }
    let rec = data.buildings.get(&kind).ok_or(PlacementError::WrongAge)?;
    if state.map.in_bounds(pos)
        && let Some(footprint) = footprint_tiles(state, rec, pos)
    {
        let builder_pos = u.pos.ok_or(PlacementError::NotOnBuilderTile)?;
        if !footprint.contains(&builder_pos) {
            return Err(PlacementError::NotOnBuilderTile);
        }
    }
    site_valid(state, data, player, kind, pos, Some(builder))
}

/// How many of `kind` `player` may own, unfinished ones included; `None` for no cap
/// (REQUIREMENTS.md §5.7): 4 Town Centers (3 in a 4-player game), one Castle per completed Town
/// Center, one Wonder.
pub fn building_cap(state: &GameState, player: PlayerId, kind: BuildingKind) -> Option<usize> {
    match kind {
        BuildingKind::TownCenter => Some(if state.config.player_configs.len() == 4 {
            3
        } else {
            4
        }),
        BuildingKind::Castle => Some(
            state
                .buildings
                .values()
                .filter(|b| {
                    b.owner == player && b.kind == BuildingKind::TownCenter && b.is_complete
                })
                .count(),
        ),
        BuildingKind::Wonder => Some(1),
        _ => None,
    }
}

/// Whether `player` may have `kind` anchored at `pos`, whoever builds it: age, caps, terrain,
/// occupancy, exploration, town and Mill adjacency, resources and Town Center spacing
/// (REQUIREMENTS.md §5.4–§5.7). `builder` is the unit that would stand on the site; `None`
/// plans without one (the AI), and then units on the site do not count as occupying it.
pub fn site_valid(
    state: &GameState,
    data: &GameData,
    player: crate::state::PlayerId,
    kind: BuildingKind,
    pos: TilePos,
    builder: Option<crate::state::UnitId>,
) -> Result<(), PlacementError> {
    let rec = data.buildings.get(&kind).ok_or(PlacementError::WrongAge)?;
    if rec.min_age > state.player(player).age {
        return Err(PlacementError::WrongAge);
    }
    if !state.map.in_bounds(pos) {
        return Err(PlacementError::OffMap);
    }
    let footprint = footprint_tiles(state, rec, pos).ok_or(PlacementError::OffMap)?;

    let own = |b: &&BuildingInstance| b.owner == player;
    let own_tcs: Vec<&BuildingInstance> = state
        .buildings
        .values()
        .filter(own)
        .filter(|b| b.kind == BuildingKind::TownCenter)
        .collect();
    let completed_tcs: Vec<&BuildingInstance> =
        own_tcs.iter().copied().filter(|b| b.is_complete).collect();
    if kind != BuildingKind::TownCenter && completed_tcs.is_empty() {
        return Err(PlacementError::NeedsTownCenter);
    }

    // Caps (§5.7); unfinished buildings count.
    let count = |k: BuildingKind| {
        state
            .buildings
            .values()
            .filter(own)
            .filter(|b| b.kind == k)
            .count()
    };
    if building_cap(state, player, kind).is_some_and(|c| count(kind) >= c) {
        return Err(PlacementError::CapReached);
    }

    for t in &footprint {
        let terrain = &data.terrain[state.map.terrain(*t)];
        if rec
            .building_category
            .is_some_and(|c| !terrain.buildings_allowed.contains(c))
        {
            return Err(PlacementError::Terrain);
        }
        let unit_in_way = builder.is_some_and(|b| state.unit_at(*t).is_some_and(|o| o.id != b));
        if state.map.buildings.contains_key(t) || unit_in_way {
            return Err(PlacementError::Occupied);
        }
    }
    let team = state.team_of(player);
    if state.config.blackmap
        && state.visibility[&team].get(&state.map, pos) == VisibilityState::Blackmap
    {
        return Err(PlacementError::Unexplored);
    }

    // Anchors and resources.
    if rec.is_town_building {
        let diagonal = kind == BuildingKind::Tower;
        let beside = completed_tcs
            .iter()
            .any(|tc| is_beside(state, tc.pos, pos, diagonal));
        if !beside {
            return Err(PlacementError::NotBesideTownCenter);
        }
    }
    let resource = state.map.resource_tiles.get(&pos);
    match kind {
        BuildingKind::Farm => {
            let mill = state.buildings.values().filter(own).any(|b| {
                b.kind == BuildingKind::Mill && b.is_complete && is_beside(state, b.pos, pos, false)
            });
            if !mill {
                return Err(PlacementError::NotBesideMill);
            }
        }
        BuildingKind::Mill if resource != Some(&ResourceTileKind::Wheat) => {
            return Err(PlacementError::NeedsResource);
        }
        BuildingKind::Mine if resource != Some(&ResourceTileKind::GoldDeposit) => {
            return Err(PlacementError::NeedsResource);
        }
        BuildingKind::TownCenter => {
            if resource.is_some() || state.map.relics.contains(&pos) {
                return Err(PlacementError::ResourceTile);
            }
            let near_tc = state.buildings.values().any(|b| {
                b.kind == BuildingKind::TownCenter
                    && b.hp > 0
                    && state.map.manhattan(b.pos, pos) < TC_SPACING
            });
            let near_flag = state.map.white_flag_tiles.keys().any(|f| {
                let d = state.map.manhattan(*f, pos);
                d != 0 && d < TC_SPACING
            });
            if near_tc || near_flag {
                return Err(PlacementError::TooCloseToTownCenter);
            }
        }
        _ => {}
    }
    Ok(())
}

/// The footprint of a building anchored at `pos`, or `None` if a tile is off the map.
fn footprint_tiles(state: &GameState, rec: &BuildingRecord, pos: TilePos) -> Option<Vec<TilePos>> {
    let tiles = state.map.footprint(pos, rec.footprint);
    (tiles.len() == usize::from(rec.footprint) * usize::from(rec.footprint)).then_some(tiles)
}

/// `b` is orthogonally (or, with `diagonal`, diagonally) next to `a`.
fn is_beside(state: &GameState, a: TilePos, b: TilePos, diagonal: bool) -> bool {
    let (dx, dy) = state.map.delta(a, b);
    let (dx, dy) = (dx.unsigned_abs(), dy.unsigned_abs());
    if diagonal {
        dx == 1 && dy == 1
    } else {
        dx + dy == 1
    }
}

/// The building's anchor for a new or captured building: the own completed TC it stands beside
/// (town buildings; Towers diagonally) or the own completed Mill (Farms).
pub fn anchor_for(
    state: &GameState,
    data: &GameData,
    owner: PlayerId,
    kind: BuildingKind,
    pos: TilePos,
) -> Option<BuildingId> {
    let (anchor_kind, diagonal) = if data.buildings[&kind].is_town_building {
        (BuildingKind::TownCenter, kind == BuildingKind::Tower)
    } else if kind == BuildingKind::Farm {
        (BuildingKind::Mill, false)
    } else {
        return None;
    };
    state
        .buildings
        .values()
        .find(|b| {
            b.kind == anchor_kind
                && b.owner == owner
                && b.is_complete
                && is_beside(state, b.pos, pos, diagonal)
        })
        .map(|b| b.id)
}

/// What demolishing `building` removes, the town buildings anchored to a Town Center first and
/// the building last, and what they give back together (REQUIREMENTS.md §5.11).
pub fn demolition(
    state: &GameState,
    data: &GameData,
    building: BuildingId,
) -> (Vec<BuildingId>, ResourceCost) {
    let b = &state.buildings[&building];
    let mut ids: Vec<_> = state
        .buildings
        .values()
        .filter(|d| {
            b.kind == BuildingKind::TownCenter && d.anchor_id == Some(b.id) && d.owner == b.owner
        })
        .map(|d| d.id)
        .collect();
    ids.push(building);
    let mut refund = ResourceCost::default();
    for id in &ids {
        let r = demolish_refund(state, data, b.owner, *id);
        refund.food += r.food;
        refund.gold += r.gold;
    }
    (ids, refund)
}

/// Unlock points a player's researched techs give a unit (REQUIREMENTS.md §7.5).
pub fn unlock_points(state: &GameState, data: &GameData, player: PlayerId, unit: &UnitKind) -> u32 {
    state
        .player(player)
        .researched_techs
        .iter()
        .filter_map(|t| data.techs.get(t))
        .flat_map(|t| &t.effects)
        .filter_map(|e| match e {
            TechEffect::UnlockUnit { unit: u, points } if u == unit => Some(u32::from(*points)),
            _ => None,
        })
        .sum()
}

/// What a building offers to train now (REQUIREMENTS.md §5.2a, §5.3a, §8.4, §5.9). Rosters are
/// filtered: bonus units only with the bonus-units option, locked units only once unlocked, civ
/// units only for their civ (all five specials with civ specials off). A Church also offers the
/// owner's hero when it has none alive; a Market offers its current hire offer.
pub fn training_offer(
    state: &GameState,
    data: &GameData,
    building: &BuildingInstance,
) -> Vec<UnitKind> {
    let player = state.player(building.owner);
    if building.kind == BuildingKind::Market {
        return building
            .market_offer
            .as_ref()
            .map(|o| o.units.to_vec())
            .unwrap_or_default();
    }
    let rec = &data.buildings[&building.kind];
    let mut offer: Vec<UnitKind> = rec
        .unit_roster
        .get(&player.age)
        .into_iter()
        .flatten()
        .filter(|k| {
            let u = &data.units[*k];
            (state.config.bonus_units || !u.bonus_unit)
                && (!u.locked || unlock_points(state, data, player.id, k) >= 2)
                && (!state.config.civ_specials
                    || u.civ_exclusive.as_ref().is_none_or(|c| *c == player.civ))
        })
        .cloned()
        .collect();
    if building.kind == BuildingKind::Church
        && state.config.heroes_enabled
        && !state.config.mode.is_campaign()
    {
        let hero = &data.civs[&player.civ].hero_unit;
        let alive = state
            .units
            .values()
            .any(|u| u.owner == player.id && data.units[&u.kind].is_hero);
        if !alive {
            offer.push(*hero);
        }
    }
    offer
}

/// A fresh hire offer for a Market of `owner` (REQUIREMENTS.md §5.9): for each of 3 slots, the
/// mercenary pool with its chance, else the regular pool; uniform, without repeats within the
/// offer. `None` before the Feudal Age.
pub fn refresh_market_offer(
    state: &GameState,
    data: &GameData,
    owner: PlayerId,
    prng: &mut PrngState,
) -> Option<MarketOffer> {
    let pool = data.market_pool(state.player(owner).age);
    if pool.regular.is_empty() {
        return None;
    }
    let mut picked: Vec<UnitKind> = Vec::with_capacity(3);
    for _ in 0..3 {
        let mercenary =
            pool.mercenary_chance > 0 && prng.roll_percent(u32::from(pool.mercenary_chance));
        let list = if mercenary {
            &pool.mercenary
        } else {
            &pool.regular
        };
        let left: Vec<&UnitKind> = list.iter().filter(|k| !picked.contains(k)).collect();
        let unit = *left[prng.pick_one(left.len() as u32) as usize];
        picked.push(unit);
    }
    Some(MarketOffer {
        units: [picked[0], picked[1], picked[2]],
    })
}

/// What a purchase costs the player who makes it now.
pub fn train_cost(
    state: &GameState,
    data: &GameData,
    building: &BuildingInstance,
    unit: &UnitKind,
) -> crate::data::ResourceCost {
    effective_cost(
        state,
        data,
        building.owner,
        &CostKind::Train {
            building: building.kind,
            unit: *unit,
        },
    )
}

/// Trade: 100 received for 250 given, 25 less per improvement (REQUIREMENTS.md §6.3).
pub const TRADE_RECEIVE: u32 = 100;
const TRADE_BASE_GIVE: u32 = 250;
const TRADE_STEP: u32 = 25;

/// What `player` gives for `TRADE_RECEIVE` of the other resource now: one improvement per
/// trade-rate tech and one for an own completed, active Market.
pub fn trade_price(state: &GameState, data: &GameData, player: PlayerId) -> u32 {
    let p = state.player(player);
    let techs = p
        .researched_techs
        .iter()
        .filter_map(|t| data.techs.get(t))
        .flat_map(|t| &t.effects)
        .filter(|e| matches!(e, TechEffect::TradeRateImprovement))
        .count() as u32;
    let market = state
        .buildings
        .values()
        .any(|b| b.owner == player && b.kind == BuildingKind::Market && b.is_working());
    TRADE_BASE_GIVE.saturating_sub(TRADE_STEP * (techs + u32::from(market)))
}

/// Town Center wall levels (REQUIREMENTS.md §5.12, DIVERGENCE §18 #28). The ROM's prices and
/// bonus were never filled in; these are our own.
pub const WALL_MAX_LEVEL: u8 = 3;
/// Price of each level, the same as a Tower.
pub const WALL_COST: ResourceCost = ResourceCost {
    food: 225,
    gold: 150,
};
/// DEF % per level for the Town Center and the own town buildings around it.
pub const WALL_DEF_PCT: i32 = 25;

/// Why a Town Center cannot buy its next wall level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum WallError {
    #[error("Town Center walls are off in this match")]
    Disabled,
    #[error("only a Town Center can build walls")]
    NotTownCenter,
    #[error("the Town Center must be completed")]
    NotComplete,
    #[error("the walls are at their highest level")]
    MaxLevel,
    #[error("the next wall level needs the {0:?} Age")]
    WrongAge(Age),
}

/// The age the next wall level needs: level 1 Feudal, 2 Castle, 3 Imperial.
pub fn wall_age(level: u8) -> Age {
    Age::ALL[usize::from(level).min(Age::ALL.len() - 1)]
}

/// Whether `building` may buy its next wall level now; its price if so. Ownership and
/// affordability are the command's checks.
pub fn can_upgrade_walls(
    state: &GameState,
    building: &BuildingInstance,
) -> Result<ResourceCost, WallError> {
    if !state.config.tc_walls {
        return Err(WallError::Disabled);
    }
    if building.kind != BuildingKind::TownCenter {
        return Err(WallError::NotTownCenter);
    }
    if !building.is_complete || building.hp == 0 {
        return Err(WallError::NotComplete);
    }
    if building.wall_level >= WALL_MAX_LEVEL {
        return Err(WallError::MaxLevel);
    }
    let age = wall_age(building.wall_level + 1);
    if state.player(building.owner).age < age {
        return Err(WallError::WrongAge(age));
    }
    Ok(WALL_COST)
}

/// The DEF % a building gets from Town Center walls: a TC its own levels; a town building
/// (not a Mill, Mine or Farm) the levels of every own TC among its 8 neighbours.
pub fn wall_def_pct(state: &GameState, building: &BuildingInstance) -> i32 {
    match building.kind {
        BuildingKind::TownCenter => i32::from(building.wall_level) * WALL_DEF_PCT,
        BuildingKind::Mill | BuildingKind::Mine | BuildingKind::Farm => 0,
        _ => state
            .map
            .neighbours8(building.pos)
            .into_iter()
            .filter_map(|t| state.building_at(t))
            .filter(|tc| {
                tc.kind == BuildingKind::TownCenter && tc.owner == building.owner && tc.hp > 0
            })
            .map(|tc| i32::from(tc.wall_level) * WALL_DEF_PCT)
            .sum(),
    }
}
