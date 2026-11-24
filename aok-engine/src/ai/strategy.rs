//! The strategy layer (ARCHITECTURE.md §14.5): once per turn, on the belief state, decide the
//! posture, where the army goes, how many Villagers to keep and what to hold back for an Age Up.

use super::values::unit_value;
use super::weights::StrategyWeights;
use crate::data::building::{BuildingCategory, BuildingKind};
use crate::data::map::{ResourceTileKind, TilePos};
use crate::data::{GameData, ResourceCost};
use crate::state::{GameState, PlayerId, VictoryCondition, VisibilityState};
use crate::systems::research::techs_of_current_age;

/// TCs may not stand closer than this to one another (REQUIREMENTS.md §5.4a).
const TC_SPACING: u32 = 6;
/// Resource tiles this close to a site count toward its worth.
const SITE_RADIUS: u32 = 4;
/// Enemies this close to home put the AI on the defensive.
const DANGER_RADIUS: u32 = 8;
/// Places to search when no enemy is known, and how far apart they are.
const EXPLORE_TARGETS: usize = 6;
const EXPLORE_SPACING: u32 = 8;
/// Banked food and gold above which a player at its unit cap attacks whatever its caution:
/// it has nothing better to spend on.
const IDLE_WEALTH: u32 = 6000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posture {
    /// Gather at home and build up.
    Build,
    /// Go for the objective.
    Attack,
    /// Enemies near home: hold there.
    Defend,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub posture: Posture,
    /// The AI's first Town Center, else where its first unit stands.
    pub home: Option<TilePos>,
    /// Where an attack goes: the nearest known enemy anchor, building or unit.
    pub objective: Option<TilePos>,
    /// Where to search while no enemy is known; units spread over them.
    pub explore: Vec<TilePos>,
    pub villagers_wanted: u32,
    /// Kept back for an Age Up within reach.
    pub reserve: ResourceCost,
    /// Town Center sites, best first.
    pub town_sites: Vec<TilePos>,
    /// Build tasks go to the best-placed Villager (`ExpansionWeights::assign_builders`).
    pub assign_builders: bool,
    /// Build tasks are bought in payback order (`ExpansionWeights::planner`).
    pub planner: bool,
    /// Resource tiles this close to an own Town Center are worth a Mill or Mine.
    pub work_radius: u32,
}

pub fn make_plan(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    w: &StrategyWeights,
) -> Plan {
    let p = belief.player(player);
    let own_tcs: Vec<TilePos> = belief
        .buildings
        .values()
        .filter(|b| b.owner == player && b.kind == BuildingKind::TownCenter)
        .map(|b| b.pos)
        .collect();
    // Under Wonder victory an own Wonder is what must be held: it becomes home.
    let wonder_match = matches!(
        belief.config.victory_condition,
        VictoryCondition::Wonder { .. }
    );
    let own_wonder = belief
        .buildings
        .values()
        .find(|b| b.owner == player && b.kind == BuildingKind::Wonder)
        .map(|b| b.pos);
    // Without a TC, an own working building, Castles and Towers first: units hold and rest
    // there (REQUIREMENTS.md §7.10). Only then a unit's tile.
    let own_building = belief
        .buildings
        .values()
        .filter(|b| b.owner == player && b.is_working())
        .min_by_key(|b| {
            let fort = matches!(b.kind, BuildingKind::Castle | BuildingKind::Tower);
            (!fort, b.id)
        })
        .map(|b| b.pos);
    let home = own_wonder
        .filter(|_| wonder_match)
        .or(own_tcs.first().copied())
        .or(own_building)
        .or_else(|| {
            belief
                .units
                .values()
                .filter(|u| u.owner == player)
                .find_map(|u| u.pos)
        });

    // Military balance, from what the AI knows.
    let mut own_army = 0.0;
    let mut own_combat = 0u32;
    let mut enemy_army = 0.0;
    let mut danger = false;
    for u in belief.units.values() {
        let rec = &data.units[&u.kind];
        if !rec.combat_unit {
            continue;
        }
        if u.owner == player {
            own_army += unit_value(belief, data, u);
            own_combat += 1;
        } else if !belief.are_friendly(u.owner, player) {
            enemy_army += unit_value(belief, data, u);
            if let (Some(h), Some(pos)) = (home, u.pos) {
                danger |= belief.map.manhattan(h, pos) <= DANGER_RADIUS;
            }
        }
    }
    let own_units = belief.units.values().filter(|u| u.owner == player).count() as u32;
    let capped_and_rich = own_units + 1 >= p.unit_cap && p.food + p.gold >= IDLE_WEALTH;
    let posture = if capped_and_rich && own_combat > 0 {
        Posture::Attack
    } else if danger && own_army < enemy_army * w.attack_ratio {
        Posture::Defend
    } else if own_combat >= u32::from(w.min_attack_units) && own_army >= enemy_army * w.attack_ratio
    {
        Posture::Attack
    } else if danger {
        Posture::Defend
    } else {
        Posture::Build
    };

    let objective = pick_objective(belief, data, player, home);
    let explore = explore_targets(belief, player, home);

    // Villagers build; the army fights. As the unit cap fills, Villagers make room.
    let villagers_wanted = (own_tcs.len().max(1) as u32 * u32::from(w.villagers_per_town))
        .min(u32::from(w.max_villagers))
        .min(
            (p.unit_cap / u32::from(w.expansion.villager_cap_div.max(1)))
                .max(u32::from(w.expansion.villager_floor)),
        );

    let reserve = data
        .age_advance_from(p.age)
        .filter(|rec| {
            p.pending_research.is_none()
                && techs_of_current_age(belief, data, player) + 1 >= rec.techs_required
        })
        .map(|rec| ResourceCost {
            food: rec.cost_food * u32::from(w.age_up_reserve_pct) / 100,
            gold: rec.cost_gold * u32::from(w.age_up_reserve_pct) / 100,
        })
        .unwrap_or_default();

    let town_sites = town_sites(
        belief,
        data,
        player,
        home,
        w.expansion.first_town_distance_weight,
        w.expansion.town_distance_weight,
    );
    Plan {
        posture,
        home,
        objective,
        explore,
        villagers_wanted,
        reserve,
        town_sites,
        assign_builders: w.expansion.assign_builders || w.expansion.planner,
        planner: w.expansion.planner,
        work_radius: u32::from(w.expansion.work_radius),
    }
}

/// The nearest known enemy Town Center or Castle, else building, else unit.
fn pick_objective(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    home: Option<TilePos>,
) -> Option<TilePos> {
    let from = home?;
    let enemy = |o: PlayerId| !belief.are_friendly(o, player);
    let nearest = |tiles: &mut dyn Iterator<Item = TilePos>| {
        tiles.min_by_key(|t| belief.map.manhattan(*t, from))
    };
    // Under Wonder victory, an enemy Wonder wins the match for its owner: it comes first.
    if matches!(
        belief.config.victory_condition,
        VictoryCondition::Wonder { .. }
    ) {
        let wonders = belief
            .buildings
            .values()
            .filter(|b| enemy(b.owner) && b.kind == BuildingKind::Wonder)
            .map(|b| b.pos);
        if let Some(t) = nearest(&mut wonders.into_iter()) {
            return Some(t);
        }
    }
    let anchors = belief
        .buildings
        .values()
        .filter(|b| {
            enemy(b.owner) && matches!(b.kind, BuildingKind::TownCenter | BuildingKind::Castle)
        })
        .map(|b| b.pos);
    if let Some(t) = nearest(&mut anchors.into_iter()) {
        return Some(t);
    }
    let buildings = belief
        .buildings
        .values()
        .filter(|b| enemy(b.owner))
        .map(|b| b.pos);
    if let Some(t) = nearest(&mut buildings.into_iter()) {
        return Some(t);
    }
    let units = belief
        .units
        .values()
        .filter(|u| enemy(u.owner) && data.units[&u.kind].combat_unit)
        .filter_map(|u| u.pos);
    nearest(&mut units.into_iter())
}

/// Where to look for an enemy no one has seen, spread out: home mirrored through the map's
/// centre first (maps put starts opposite each other), then unexplored tiles far from home and
/// from each other, never-seen before half-remembered.
fn explore_targets(belief: &GameState, player: PlayerId, home: Option<TilePos>) -> Vec<TilePos> {
    let Some(home) = home else {
        return Vec::new();
    };
    let (w, h) = (belief.map.width, belief.map.height);
    let mirror = TilePos::new(w - 1 - home.x.min(w - 1), h - 1 - home.y.min(h - 1));
    let vis = &belief.visibility[&belief.team_of(player)];
    let mut candidates: Vec<(u32, TilePos)> = Vec::new();
    for y in (0..h).step_by(3) {
        for x in (0..w).step_by(3) {
            let p = TilePos::new(x, y);
            let worth = match vis.get(&belief.map, p) {
                VisibilityState::Visible => continue,
                VisibilityState::Blackmap => 1000,
                VisibilityState::FogOfWar => 0,
            };
            candidates.push((worth + belief.map.manhattan(p, home), p));
        }
    }
    candidates.sort_by_key(|(d, p)| (std::cmp::Reverse(*d), *p));
    let mut out: Vec<TilePos> = Vec::new();
    if vis.get(&belief.map, mirror) != VisibilityState::Visible
        && belief.map.manhattan(mirror, home) > DANGER_RADIUS
    {
        out.push(mirror);
    }
    for (_, p) in candidates {
        if out.len() >= EXPLORE_TARGETS {
            break;
        }
        if out
            .iter()
            .all(|o| belief.map.manhattan(*o, p) >= EXPLORE_SPACING)
        {
            out.push(p);
        }
    }
    out
}

/// Tiles where a new Town Center may stand (REQUIREMENTS.md §5.4, §5.4a), best first: near
/// wheat and gold, near home, explored, at the spacing from every known TC.
pub fn town_sites(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    home: Option<TilePos>,
    first_distance_weight: u8,
    later_distance_weight: u8,
) -> Vec<TilePos> {
    let tcs: Vec<TilePos> = belief
        .buildings
        .values()
        .filter(|b| b.kind == BuildingKind::TownCenter && b.hp > 0)
        .map(|b| b.pos)
        .collect();
    let has_own_tc = belief
        .buildings
        .values()
        .any(|b| b.owner == player && b.kind == BuildingKind::TownCenter);
    let vis = &belief.visibility[&belief.team_of(player)];
    let resources: Vec<(TilePos, ResourceTileKind)> = belief
        .map
        .resource_tiles
        .iter()
        .map(|(p, k)| (*p, *k))
        .collect();
    let mut sites: Vec<(i64, TilePos)> = Vec::new();
    for y in 0..belief.map.height {
        for x in 0..belief.map.width {
            let p = TilePos::new(x, y);
            if belief.config.blackmap && vis.get(&belief.map, p) == VisibilityState::Blackmap {
                continue;
            }
            let terrain = &data.terrain[belief.map.terrain(p)];
            if !terrain.buildings_allowed.contains(BuildingCategory::Other)
                || belief.map.buildings.contains_key(&p)
                || belief.map.resource_tiles.contains_key(&p)
                || belief.map.relics.contains(&p)
                || tcs.iter().any(|t| belief.map.manhattan(*t, p) < TC_SPACING)
            {
                continue;
            }
            let flag_ok = belief
                .map
                .white_flag_tiles
                .keys()
                .all(|f| *f == p || belief.map.manhattan(*f, p) >= TC_SPACING);
            if !flag_ok {
                continue;
            }
            let worth: i64 = resources
                .iter()
                .filter(|(r, _)| belief.map.manhattan(*r, p) <= SITE_RADIUS)
                .map(|(_, k)| match k {
                    ResourceTileKind::Wheat => 30,
                    ResourceTileKind::GoldDeposit => 40,
                })
                .sum();
            let near = home.map_or(0, |h| i64::from(belief.map.manhattan(h, p)));
            // A first TC belongs where the units are; later ones may go farther for resources.
            let distance_weight = if has_own_tc {
                i64::from(later_distance_weight)
            } else {
                i64::from(first_distance_weight)
            };
            sites.push((worth - near * distance_weight, p));
        }
    }
    sites.sort_by_key(|(s, p)| (std::cmp::Reverse(*s), *p));
    sites.truncate(12);
    sites.into_iter().map(|(_, p)| p).collect()
}
