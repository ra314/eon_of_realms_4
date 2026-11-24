//! The economy side of the operations layer (ARCHITECTURE.md §14.5, §14.6): what Villagers
//! build, what buildings train, what is researched and when to advance or trade.

use super::influence::Threat;
use super::paths::{DistanceField, FieldCache, UNREACHABLE};
use super::strategy::{Plan, Posture};
use super::weights::StrategyWeights;
use crate::command::{Command, Resource};
use crate::data::building::BuildingKind;
use crate::data::map::{ResourceTileKind, TilePos};
use crate::data::tech::{MatchupTarget, TechEffect, TechRecord};
use crate::data::unit::{Ability, UnitType};
use crate::data::{GameData, ResourceCost, UnitKind};
use crate::modifier::cost::{CostKind, effective_cost};
use crate::state::{BuildingId, GameState, PlayerId, UnitId, VictoryCondition};
use crate::systems::building::{
    TRADE_RECEIVE, WALL_COST, can_upgrade_walls, site_valid, trade_price, train_cost,
    training_offer,
};
use crate::systems::movement::{effective_speed, reachable_paths};
use crate::systems::research::{can_advance, can_research, techs_of_current_age};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Kept after buying a wall level outside a defence.
const WALLS_BUFFER: u32 = 600;
/// A Villager this far from home with nothing to build walks back.
const WANDER_RADIUS: u32 = 6;
/// A Villager whose tile risks more than this share of its worth falls back home.
const VILLAGER_FLEE_RISK: f32 = 0.5;

/// Sites and one-of-a-kind buildings Villagers have taken on this turn.
#[derive(Clone, Debug, Default)]
pub struct Claims {
    tiles: BTreeSet<TilePos>,
    kinds: BTreeSet<BuildingKind>,
    /// With `Plan::assign_builders`: the task index each Villager was given this turn, made
    /// at the first Villager's call.
    assigned: Option<BTreeMap<UnitId, usize>>,
    /// With `Plan::planner`: sites Villagers without a task this turn are walking to.
    heading: BTreeSet<TilePos>,
}

/// Kinds the AI builds any number of; it keeps one of every other kind, and starts at most
/// one Town Center a turn.
fn repeatable(kind: BuildingKind) -> bool {
    matches!(
        kind,
        BuildingKind::Mill | BuildingKind::Farm | BuildingKind::Mine | BuildingKind::Tower
    )
}

/// Something a Villager could build this turn.
#[derive(Clone, Debug)]
pub struct Task {
    pub kind: BuildingKind,
    pub tile: TilePos,
    pub priority: i32,
}

/// Food and gold the player can spend now, after `reserve`.
fn spendable(belief: &GameState, player: PlayerId, reserve: ResourceCost) -> ResourceCost {
    let p = belief.player(player);
    ResourceCost {
        food: p.food.saturating_sub(reserve.food),
        gold: p.gold.saturating_sub(reserve.gold),
    }
}

fn covers(have: ResourceCost, cost: ResourceCost) -> bool {
    have.food >= cost.food && have.gold >= cost.gold
}

/// Age Up, a research or a trade for the start of the turn, best first; `None` when there is
/// nothing more to do.
pub fn turn_start_command(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    plan: &Plan,
    tasks: &[Task],
    w: &StrategyWeights,
) -> Option<Command> {
    let p = belief.player(player);
    if p.pending_research.is_none()
        && let Ok(cost) = can_advance(belief, data, player)
        && covers(spendable(belief, player, ResourceCost::default()), cost)
    {
        return Some(Command::BeginAgeAdvance);
    }
    if p.pending_research.is_none()
        && let Some(cmd) = research_command(belief, data, player, plan, w)
    {
        return Some(cmd);
    }
    if let Some(cmd) = walls_command(belief, player, plan) {
        return Some(cmd);
    }
    if plan.planner {
        return budget(belief, data, player, plan, tasks, true)
            .trade
            .map(|receive| Command::TradeResources { receive });
    }
    trade_command(belief, data, player, u32::from(w.expansion.trade_gap))
}

/// The next wall level for an own Town Center (walls option): at once when defending home,
/// otherwise only with plenty left over. The TC nearest the objective goes first.
fn walls_command(belief: &GameState, player: PlayerId, plan: &Plan) -> Option<Command> {
    let buffer = if plan.posture == Posture::Defend {
        0
    } else {
        WALLS_BUFFER
    };
    let have = spendable(belief, player, plan.reserve);
    let cost = ResourceCost {
        food: WALL_COST.food + buffer,
        gold: WALL_COST.gold + buffer,
    };
    if !covers(have, cost) {
        return None;
    }
    belief
        .buildings
        .values()
        .filter(|b| b.owner == player && can_upgrade_walls(belief, b).is_ok())
        .min_by_key(|b| {
            (
                b.wall_level,
                plan.objective.map_or(0, |o| belief.map.manhattan(o, b.pos)),
                b.id,
            )
        })
        .map(|b| Command::UpgradeWalls { building_id: b.id })
}

fn research_command(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    plan: &Plan,
    w: &StrategyWeights,
) -> Option<Command> {
    let p = belief.player(player);
    let has_tc = belief
        .buildings
        .values()
        .any(|b| b.owner == player && b.kind == BuildingKind::TownCenter && b.is_working());
    if !has_tc {
        return None;
    }
    let have = spendable(belief, player, plan.reserve);
    let needed = data
        .age_advance_from(p.age)
        .is_some_and(|rec| techs_of_current_age(belief, data, player) < rec.techs_required);
    let poor = p.turn_income < u32::from(w.expansion.research_min_income);
    let mut best: Option<(f32, Command)> = None;
    for b in belief
        .buildings
        .values()
        .filter(|b| b.owner == player && b.is_working())
    {
        for t in data.techs.values().filter(|t| t.building == b.kind) {
            if can_research(belief, data, b, &t.id).is_err() {
                continue;
            }
            // Below the research income, only what the next Age Up needs.
            if poor && !(needed && t.min_age == p.age) {
                continue;
            }
            let cost = effective_cost(belief, data, player, &CostKind::Research(t.id));
            let buffered = ResourceCost {
                food: cost.food + u32::from(w.expansion.research_buffer),
                gold: cost.gold + u32::from(w.expansion.research_buffer),
            };
            if !covers(have, buffered) {
                continue;
            }
            let score = research_worth(t, needed && t.min_age == p.age)
                - (cost.food + cost.gold) as f32 / 400.0;
            if score > 1.0 && best.as_ref().is_none_or(|(s, _)| score > *s) {
                best = Some((
                    score,
                    Command::StartResearch {
                        building_id: b.id,
                        tech_id: t.id,
                    },
                ));
            }
        }
    }
    best.map(|(_, c)| c)
}

/// How much a tech is worth to the AI, before its price.
fn research_worth(t: &TechRecord, counts_toward_age_up: bool) -> f32 {
    let mut s = if counts_toward_age_up { 6.0 } else { 0.0 };
    for e in &t.effects {
        s += match e {
            TechEffect::IncomePct { .. } => 5.0,
            TechEffect::UnitStatPct { .. } => 2.5,
            TechEffect::CostFlat { .. } => 2.0,
            TechEffect::MoveBonus { .. } => 2.0,
            TechEffect::AtkVsBuildingsPct { .. } => 1.5,
            TechEffect::BuildingDefPct { .. } => 1.0,
            TechEffect::TradeRateImprovement => 1.0,
            TechEffect::SightBonus { .. } => 0.5,
            _ => 1.0,
        };
    }
    s
}

fn trade_command(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    gap: u32,
) -> Option<Command> {
    let p = belief.player(player);
    let price = trade_price(belief, data, player);
    // Balance the two: most units cost mainly food, most buildings both.
    if p.gold >= price && p.gold - price >= p.food + 100 + gap {
        return Some(Command::TradeResources {
            receive: Resource::Food,
        });
    }
    if p.food >= price && p.food - price >= p.gold + 100 + gap {
        return Some(Command::TradeResources {
            receive: Resource::Gold,
        });
    }
    None
}

/// Everything worth building now, best first (computed once per turn).
pub fn build_tasks(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    plan: &Plan,
    w: &StrategyWeights,
) -> Vec<Task> {
    let p = belief.player(player);
    let own: Vec<_> = belief
        .buildings
        .values()
        .filter(|b| b.owner == player)
        .collect();
    let count = |k: BuildingKind| own.iter().filter(|b| b.kind == k).count() as u32;
    let working_tcs: Vec<TilePos> = own
        .iter()
        .filter(|b| b.kind == BuildingKind::TownCenter && b.is_complete)
        .map(|b| b.pos)
        .collect();
    let tcs = count(BuildingKind::TownCenter);
    let e = &w.expansion;
    let mut tasks = Vec::new();
    // Adds the task if the site is valid; says whether it did.
    let mut add = |kind: BuildingKind, tile: TilePos, priority: i32| {
        let ok = site_valid(belief, data, player, kind, tile, None).is_ok();
        if ok {
            tasks.push(Task {
                kind,
                tile,
                priority,
            });
        }
        ok
    };
    let available = |k: BuildingKind| data.buildings.get(&k).is_some_and(|r| r.min_age <= p.age);

    // Town Centers: the first above all, more up to the wanted number.
    if tcs == 0 {
        for &s in plan.town_sites.iter().take(4) {
            add(BuildingKind::TownCenter, s, 100);
        }
    } else if tcs < u32::from(w.towns_wanted) || rich(p.food, p.gold) {
        for &s in plan.town_sites.iter().take(4) {
            add(BuildingKind::TownCenter, s, 50);
        }
    }
    if working_tcs.is_empty() {
        return tasks;
    }
    let near_town = |t: TilePos| {
        working_tcs
            .iter()
            .any(|c| belief.map.manhattan(*c, t) <= plan.work_radius)
    };

    // Income raises the unit cap (REQUIREMENTS.md §5.7): every Mill, Mine and Farm near an own
    // town is worth building. The first Mill and Mine come before anything else.
    let (mills, mines) = (count(BuildingKind::Mill), count(BuildingKind::Mine));
    let (mill_p, mine_p) = (i32::from(e.mill_priority), i32::from(e.mine_priority));
    for (&tile, kind) in &belief.map.resource_tiles {
        if !near_town(tile) {
            continue;
        }
        match kind {
            ResourceTileKind::Wheat => {
                add(
                    BuildingKind::Mill,
                    tile,
                    if mills == 0 { 80 } else { mill_p },
                );
            }
            ResourceTileKind::GoldDeposit => {
                add(
                    BuildingKind::Mine,
                    tile,
                    if mines == 0 { 78 } else { mine_p },
                );
            }
        }
    }
    for m in own
        .iter()
        .filter(|b| b.kind == BuildingKind::Mill && b.is_complete)
    {
        for n in belief.map.cardinal_neighbours(m.pos) {
            add(BuildingKind::Farm, n, i32::from(e.farm_priority));
        }
    }
    // Town buildings on the cardinals of own completed TCs, one of each kind.
    let town = [
        (BuildingKind::Barracks, 60),
        (BuildingKind::ArcheryRange, 45),
        (BuildingKind::Stable, 42),
        (BuildingKind::Blacksmith, 40),
        (BuildingKind::Market, 30),
        (BuildingKind::University, 30),
        (BuildingKind::SiegeWorkshop, 28),
        (BuildingKind::Church, 25),
    ];
    let rich_now = rich(p.food, p.gold);
    let eco = count(BuildingKind::Mill) + count(BuildingKind::Mine) + count(BuildingKind::Farm);
    let town_waits = eco < u32::from(e.eco_before_town) && plan.posture != Posture::Defend;
    for (kind, base) in town {
        if !available(kind) || count(kind) > 0 || town_waits {
            continue;
        }
        // Techs of the current age only this building offers: they gate the next Age Up.
        let techs = data
            .techs
            .values()
            .filter(|t| t.building == kind && t.min_age == p.age)
            .count() as i32;
        let priority = base + (techs * 10).min(40) + if rich_now { 20 } else { 0 };
        for c in &working_tcs {
            for n in belief.map.cardinal_neighbours(*c) {
                add(kind, n, priority);
            }
        }
    }
    // Another Church when a carried relic has nowhere to go: a Church holds one.
    let carried = belief
        .units
        .values()
        .filter(|u| u.owner == player && u.carried_relic)
        .count() as u32;
    let free_churches = own
        .iter()
        .filter(|b| b.kind == BuildingKind::Church && !b.has_relic)
        .count() as u32;
    if available(BuildingKind::Church) && count(BuildingKind::Church) > 0 && carried > free_churches
    {
        for c in &working_tcs {
            for n in belief.map.cardinal_neighbours(*c) {
                add(BuildingKind::Church, n, RELIC_CHURCH_PRIORITY);
            }
        }
    }
    // Towers on the diagonals.
    if available(BuildingKind::Tower)
        && count(BuildingKind::Tower) < u32::from(w.towers_per_town) * working_tcs.len() as u32
    {
        for c in &working_tcs {
            for d in [(-1i32, -1i32), (1, -1), (1, 1), (-1, 1)] {
                if let Some(t) = belief.map.offset(*c, d.0, d.1) {
                    add(BuildingKind::Tower, t, 35);
                }
            }
        }
    }
    // Castles (2×2), up to the cap of one per completed TC: near a town, on the side the
    // enemy is on when it is known.
    let castles = count(BuildingKind::Castle);
    if w.castle_priority > 0
        && available(BuildingKind::Castle)
        && castles < working_tcs.len() as u32
    {
        let mut anchors: Vec<(u32, TilePos)> = Vec::new();
        for c in &working_tcs {
            for t in ring_around(belief, *c, CASTLE_NEAR, CASTLE_FAR) {
                let toward = plan
                    .objective
                    .map_or(belief.map.manhattan(*c, t), |o| belief.map.manhattan(o, t));
                anchors.push((toward, t));
            }
        }
        anchors.sort();
        let priority = i32::from(w.castle_priority) - 10 * castles as i32;
        let mut n = 0;
        for (_, t) in anchors {
            if n == CASTLE_SITES {
                break;
            }
            n += usize::from(add(BuildingKind::Castle, t, priority));
        }
    }
    // A Wonder: what wins a Wonder match, once in the Imperial Age; otherwise income for the
    // very rich.
    let wonder_wins = matches!(
        belief.config.victory_condition,
        VictoryCondition::Wonder { .. }
    );
    if w.wonder_priority > 0
        && available(BuildingKind::Wonder)
        && count(BuildingKind::Wonder) == 0
        && (wonder_wins || (p.food >= 4000 && p.gold >= 3000))
    {
        let priority = if wonder_wins {
            i32::from(w.wonder_priority)
        } else {
            i32::from(w.wonder_priority) / 3
        };
        let mut n = 0;
        for c in &working_tcs {
            for t in ring_around(belief, *c, 2, CASTLE_FAR) {
                if n == CASTLE_SITES {
                    break;
                }
                n += usize::from(add(BuildingKind::Wonder, t, priority));
            }
        }
    }
    tasks.sort_by_key(|t| (std::cmp::Reverse(t.priority), t.tile));
    tasks
}

/// A Church for a relic in hand: it pays 200 gold a turn once in.
const RELIC_CHURCH_PRIORITY: i32 = 70;

/// Castle anchors are this many tiles from a Town Center, and this many are planned at once.
const CASTLE_NEAR: u32 = 2;
const CASTLE_FAR: u32 = 4;
const CASTLE_SITES: usize = 3;

/// The tiles at Manhattan distance `near..=far` from `c`, on the map, row-major.
fn ring_around(belief: &GameState, c: TilePos, near: u32, far: u32) -> Vec<TilePos> {
    let f = far as i32;
    let mut out = Vec::new();
    for dy in -f..=f {
        for dx in -f..=f {
            let d = (dx.abs() + dy.abs()) as u32;
            if d < near || d > far {
                continue;
            }
            if let Some(t) = belief.map.offset(c, dx, dy)
                && !out.contains(&t)
            {
                out.push(t);
            }
        }
    }
    out
}

/// The tiles a task's building would cover.
fn task_tiles(belief: &GameState, data: &GameData, t: &Task) -> Vec<TilePos> {
    belief
        .map
        .footprint(t.tile, data.buildings[&t.kind].footprint)
}

/// Enough banked to expand beyond the wanted towns.
fn rich(food: u32, gold: u32) -> bool {
    food >= 2000 && gold >= 1500
}

/// A Villager's wish for a task: its priority, less the walk.
fn task_score(belief: &GameState, pos: TilePos, t: &Task) -> i64 {
    i64::from(t.priority) * 10 - i64::from(belief.map.manhattan(pos, t.tile)) * 3
}

/// Gives each free Villager at most one task, best (Villager, task) pairs first, no two on
/// the same tiles or on the same one-of-a-kind building.
fn assign_builders(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    plan: &Plan,
    tasks: &[Task],
) -> BTreeMap<UnitId, usize> {
    let have = spendable(belief, player, plan.reserve);
    let first_tc = !belief
        .buildings
        .values()
        .any(|b| b.owner == player && b.kind == BuildingKind::TownCenter);
    let villagers: Vec<(UnitId, TilePos)> = belief
        .units
        .values()
        .filter(|u| u.owner == player && data.units[&u.kind].abilities.contains(Ability::Build))
        .filter_map(|u| u.pos.map(|p| (u.id, p)))
        .filter(|(_, p)| {
            !belief
                .building_at(*p)
                .is_some_and(|b| b.owner == player && !b.is_complete)
        })
        .collect();
    let mut pairs: Vec<(i64, UnitId, usize)> = Vec::new();
    for (i, t) in tasks.iter().enumerate() {
        let cost = effective_cost(belief, data, player, &CostKind::Build(t.kind));
        if !covers(have, cost) && !(first_tc && t.kind == BuildingKind::TownCenter) {
            continue;
        }
        for (id, pos) in &villagers {
            pairs.push((task_score(belief, *pos, t), *id, i));
        }
    }
    pairs.sort_by_key(|(s, id, i)| (std::cmp::Reverse(*s), *id, *i));
    let mut out = BTreeMap::new();
    let mut tiles: BTreeSet<TilePos> = BTreeSet::new();
    let mut kinds: BTreeSet<BuildingKind> = BTreeSet::new();
    for (_, id, i) in pairs {
        if out.contains_key(&id) {
            continue;
        }
        let t = &tasks[i];
        let footprint = task_tiles(belief, data, t);
        if footprint.iter().any(|x| tiles.contains(x)) || kinds.contains(&t.kind) {
            continue;
        }
        if footprint
            .iter()
            .any(|x| belief.unit_at(*x).is_some_and(|o| o.id != id))
        {
            continue;
        }
        tiles.extend(footprint);
        if !repeatable(t.kind) {
            kinds.insert(t.kind);
        }
        out.insert(id, i);
    }
    out
}

/// A build task's payback for the planner: income per food and gold spent for Mills, Mines
/// and Farms (a Mill also counts half a Farm's income for each free tile beside it, where
/// Farms will go); the first Town Center above all; any other building after every
/// income building, in its priority order.
fn payback(belief: &GameState, data: &GameData, player: PlayerId, plan: &Plan, t: &Task) -> f32 {
    let rec = &data.buildings[&t.kind];
    let cost = effective_cost(belief, data, player, &CostKind::Build(t.kind));
    let spent = (cost.food + cost.gold).max(1) as f32;
    match t.kind {
        BuildingKind::Mill | BuildingKind::Mine | BuildingKind::Farm => {
            let mut income = (rec.food_income + rec.gold_income) as f32;
            if t.kind == BuildingKind::Mill {
                let farm = data.buildings[&BuildingKind::Farm].food_income as f32;
                let free = belief
                    .map
                    .cardinal_neighbours(t.tile)
                    .into_iter()
                    .filter(|n| {
                        !belief.map.buildings.contains_key(n)
                            && !belief.map.resource_tiles.contains_key(n)
                    })
                    .count() as f32;
                income += free * farm;
            }
            income / spent
        }
        _ if t.priority >= 100 => 100.0,
        BuildingKind::TownCenter => {
            // What the new town brings into reach: free resource tiles no own Town Center
            // reaches yet, each worth the income it will carry (a Mill and its four Farms, or
            // a Mine), counted at a fifth for the turns until it is built (so Farms and Mines in reach come first).
            let towns: Vec<TilePos> = belief
                .buildings
                .values()
                .filter(|b| b.owner == player && b.kind == BuildingKind::TownCenter)
                .map(|b| b.pos)
                .collect();
            let farm = data.buildings[&BuildingKind::Farm].food_income;
            let mill = data.buildings[&BuildingKind::Mill].food_income + 4 * farm;
            let mine = data.buildings[&BuildingKind::Mine].gold_income;
            let new: u32 = belief
                .map
                .resource_tiles
                .iter()
                .filter(|(r, _)| {
                    !belief.map.buildings.contains_key(r)
                        && belief.map.manhattan(**r, t.tile) <= plan.work_radius
                        && towns
                            .iter()
                            .all(|c| belief.map.manhattan(*c, **r) > plan.work_radius)
                })
                .map(|(_, k)| match k {
                    ResourceTileKind::Wheat => mill,
                    ResourceTileKind::GoldDeposit => mine,
                })
                .sum();
            (rec.food_income + rec.gold_income) as f32 / spent + new as f32 / 5.0 / spent
        }
        _ => t.priority as f32 / 10_000.0,
    }
}

/// Payback this low or lower is not worth a trade (trades give 100 for 250).
const TRADE_WORTH: f32 = 0.1;

/// The planner's turn: which Villager builds which task, and the first trade it needs.
pub struct Budget {
    pub assigned: BTreeMap<UnitId, usize>,
    pub trade: Option<Resource>,
}

/// Buys the build tasks the free Villagers can reach this turn, best payback first, each by
/// the nearest such Villager, while the money (and, with `trades`, the spare resource
/// traded for the short one) lasts.
pub fn budget(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    plan: &Plan,
    tasks: &[Task],
    trades: bool,
) -> Budget {
    let mut have = spendable(belief, player, plan.reserve);
    let price = trade_price(belief, data, player);
    let first_tc = !belief
        .buildings
        .values()
        .any(|b| b.owner == player && b.kind == BuildingKind::TownCenter);
    let villagers: Vec<(UnitId, TilePos, BTreeSet<TilePos>)> = belief
        .units
        .values()
        .filter(|u| u.owner == player && data.units[&u.kind].abilities.contains(Ability::Build))
        .filter_map(|u| u.pos.map(|p| (u.id, p)))
        .filter(|(_, p)| {
            !belief
                .building_at(*p)
                .is_some_and(|b| b.owner == player && !b.is_complete)
        })
        .map(|(id, p)| {
            let mut reach: BTreeSet<TilePos> =
                reachable_paths(belief, data, id).into_keys().collect();
            reach.insert(p);
            (id, p, reach)
        })
        .collect();
    let mut order: Vec<(f32, usize)> = tasks
        .iter()
        .enumerate()
        .map(|(i, t)| (payback(belief, data, player, plan, t), i))
        .collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out = Budget {
        assigned: BTreeMap::new(),
        trade: None,
    };
    let mut tiles: BTreeSet<TilePos> = BTreeSet::new();
    let mut kinds: BTreeSet<BuildingKind> = BTreeSet::new();
    for (worth, i) in order {
        let t = &tasks[i];
        let footprint = task_tiles(belief, data, t);
        if footprint.iter().any(|x| tiles.contains(x)) || kinds.contains(&t.kind) {
            continue;
        }
        let builder = villagers
            .iter()
            .filter(|(id, _, reach)| {
                !out.assigned.contains_key(id)
                    && footprint.iter().any(|x| reach.contains(x))
                    && !footprint
                        .iter()
                        .any(|x| belief.unit_at(*x).is_some_and(|o| o.id != *id))
            })
            .min_by_key(|(id, p, _)| (belief.map.manhattan(*p, t.tile), *id));
        let Some((id, _, _)) = builder else {
            continue;
        };
        let cost = effective_cost(belief, data, player, &CostKind::Build(t.kind));
        if !covers(have, cost) {
            if first_tc && t.kind == BuildingKind::TownCenter {
                out.assigned.insert(*id, i);
                tiles.extend(footprint);
                kinds.insert(t.kind);
                continue;
            }
            if !trades || worth <= TRADE_WORTH {
                continue;
            }
            // Trade the spare resource for the short one, 100 at a time, if what is left
            // still pays for the task.
            let short_food = cost.food.saturating_sub(have.food);
            let short_gold = cost.gold.saturating_sub(have.gold);
            let (receive, short, spare, spare_cost) = match (short_food > 0, short_gold > 0) {
                (true, false) => (Resource::Food, short_food, have.gold, cost.gold),
                (false, true) => (Resource::Gold, short_gold, have.food, cost.food),
                _ => continue,
            };
            let n = short.div_ceil(TRADE_RECEIVE);
            if spare < spare_cost + n * price {
                continue;
            }
            out.trade.get_or_insert(receive);
            match receive {
                Resource::Food => {
                    have.gold -= n * price;
                    have.food += n * TRADE_RECEIVE;
                }
                Resource::Gold => {
                    have.food -= n * price;
                    have.gold += n * TRADE_RECEIVE;
                }
            }
        }
        have.food -= cost.food.min(have.food);
        have.gold -= cost.gold.min(have.gold);
        out.assigned.insert(*id, i);
        tiles.extend(footprint);
        if !repeatable(t.kind) {
            kinds.insert(t.kind);
        }
    }
    out
}

/// A Villager's commands this turn (at most a move and a build), claiming its site in `claims`.
#[allow(clippy::too_many_arguments)]
pub fn villager_commands(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    unit: UnitId,
    plan: &Plan,
    tasks: &[Task],
    claims: &mut Claims,
    threat: &Threat,
    fields: &mut FieldCache,
) -> Vec<Command> {
    let u = &belief.units[&unit];
    let Some(pos) = u.pos else {
        return Vec::new();
    };
    // On an own unfinished building: stay, so it completes at the next turn start.
    if belief
        .building_at(pos)
        .is_some_and(|b| b.owner == player && !b.is_complete)
    {
        return Vec::new();
    }
    let rec = &data.units[&u.kind];
    if threat.risk(pos, rec.defense_stat) > VILLAGER_FLEE_RISK
        && let Some(cmds) = retreat(belief, data, unit, plan, threat, fields)
    {
        return cmds;
    }
    let have = spendable(belief, player, plan.reserve);
    let first_tc = !belief
        .buildings
        .values()
        .any(|b| b.owner == player && b.kind == BuildingKind::TownCenter);
    if plan.assign_builders && claims.assigned.is_none() {
        claims.assigned = Some(if plan.planner {
            budget(belief, data, player, plan, tasks, false).assigned
        } else {
            assign_builders(belief, data, player, plan, tasks)
        });
    }
    let given = claims
        .assigned
        .as_ref()
        .and_then(|a| a.get(&unit))
        .map(|&i| &tasks[i]);
    // With assignments, a Villager considers only its own task (none: nothing was left for it).
    let candidates: Vec<&Task> = if plan.assign_builders {
        given.into_iter().collect()
    } else {
        tasks.iter().collect()
    };
    let mut best: Option<(i64, &Task)> = None;
    for t in candidates {
        let tiles = task_tiles(belief, data, t);
        if tiles.iter().any(|x| claims.tiles.contains(x)) || claims.kinds.contains(&t.kind) {
            continue;
        }
        if tiles
            .iter()
            .any(|x| belief.unit_at(*x).is_some_and(|o| o.id != unit))
        {
            continue;
        }
        // The first TC may be walked to before it is affordable; it is the whole economy.
        let cost = effective_cost(belief, data, player, &CostKind::Build(t.kind));
        if !covers(have, cost) && !(first_tc && t.kind == BuildingKind::TownCenter) {
            continue;
        }
        let score = task_score(belief, pos, t);
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, t));
        }
    }
    if best.is_none() && plan.planner {
        // Nothing to build this turn: walk toward the best site no one else is taking, to
        // build there next turn.
        let taken: BTreeSet<usize> = claims
            .assigned
            .as_ref()
            .map(|a| a.values().copied().collect())
            .unwrap_or_default();
        let target = tasks
            .iter()
            .enumerate()
            .filter(|(i, t)| !taken.contains(i) && !claims.heading.contains(&t.tile))
            .map(|(_, t)| {
                let worth = payback(belief, data, player, plan, t);
                let near = belief.map.manhattan(pos, t.tile) as f32;
                (worth * 100.0 - near, t.tile)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        if let Some((_, tile)) = target {
            claims.heading.insert(tile);
            return move_toward(belief, data, unit, tile, threat, fields)
                .into_iter()
                .collect();
        }
    }
    let Some((_, task)) = best else {
        // Nothing to build: drift back toward home.
        return match plan.home {
            Some(h) if belief.map.manhattan(pos, h) > WANDER_RADIUS => {
                move_toward(belief, data, unit, h, threat, fields)
                    .into_iter()
                    .collect()
            }
            _ => Vec::new(),
        };
    };
    let tiles = task_tiles(belief, data, task);
    claims.tiles.extend(tiles.iter().copied());
    if !repeatable(task.kind) {
        claims.kinds.insert(task.kind);
    }
    let build = Command::BuildBuilding {
        builder_id: unit,
        kind: task.kind,
        pos: task.tile,
    };
    // The builder stands on the site: any tile of a 2×2 footprint (REQUIREMENTS.md §5.4).
    if tiles.contains(&pos) {
        return vec![build];
    }
    let paths = reachable_paths(belief, data, unit);
    if let Some(path) = tiles.iter().find_map(|t| paths.get(t)) {
        return vec![
            Command::MoveUnit {
                unit_id: unit,
                path: path.clone(),
            },
            build,
        ];
    }
    move_toward(belief, data, unit, task.tile, threat, fields)
        .into_iter()
        .collect()
}

/// A move to the reachable tile nearest `goal` (by move points around obstacles), avoiding
/// danger; `None` when no tile is nearer than where the unit stands.
pub fn move_toward(
    belief: &GameState,
    data: &GameData,
    unit: UnitId,
    goal: TilePos,
    threat: &Threat,
    fields: &mut FieldCache,
) -> Option<Command> {
    let field = unit_field(belief, data, unit, goal, fields)?;
    move_along(belief, data, unit, &field, threat)
}

/// The distance field toward `goal` for the unit's kind and speed.
pub fn unit_field(
    belief: &GameState,
    data: &GameData,
    unit: UnitId,
    goal: TilePos,
    fields: &mut FieldCache,
) -> Option<Arc<DistanceField>> {
    let u = belief.units.get(&unit)?;
    let speed = effective_speed(belief, data, u);
    Some(fields.get(belief, data, u.kind, speed, goal))
}

/// A move down `field` toward its goal, avoiding danger.
pub fn move_along(
    belief: &GameState,
    data: &GameData,
    unit: UnitId,
    field: &DistanceField,
    threat: &Threat,
) -> Option<Command> {
    let u = &belief.units[&unit];
    let pos = u.pos?;
    let def = data.units[&u.kind].defense_stat;
    let here = field.at(pos);
    let score = |t: TilePos| -> f32 {
        let d = field.at(t);
        if d == UNREACHABLE {
            return f32::MIN;
        }
        -(d as f32) - threat.risk(t, def) * 10.0
    };
    let (tile, path) = reachable_paths(belief, data, unit)
        .into_iter()
        .max_by(|(a, _), (b, _)| score(*a).total_cmp(&score(*b)).then(b.cmp(a)))?;
    (field.at(tile) < here).then_some(Command::MoveUnit {
        unit_id: unit,
        path,
    })
}

fn retreat(
    belief: &GameState,
    data: &GameData,
    unit: UnitId,
    plan: &Plan,
    threat: &Threat,
    fields: &mut FieldCache,
) -> Option<Vec<Command>> {
    let u = &belief.units[&unit];
    let def = data.units[&u.kind].defense_stat;
    let home = plan
        .home
        .and_then(|h| unit_field(belief, data, unit, h, fields));
    let (_, path) = reachable_paths(belief, data, unit)
        .into_iter()
        .min_by(|(a, _), (b, _)| {
            let key = |t: &TilePos| {
                threat.risk(*t, def) * 100.0
                    + home
                        .as_ref()
                        .map_or(0.0, |h| h.at(*t).min(10_000) as f32 * 0.1)
            };
            key(a).total_cmp(&key(b)).then(a.cmp(b))
        })?;
    Some(vec![Command::MoveUnit {
        unit_id: unit,
        path,
    }])
}

/// What one building should train now, if anything.
#[allow(clippy::too_many_arguments)]
pub fn training_command(
    belief: &GameState,
    data: &GameData,
    player: PlayerId,
    building: BuildingId,
    plan: &Plan,
    w: &StrategyWeights,
    military_left: &mut u32,
) -> Option<Command> {
    let b = &belief.buildings[&building];
    if b.owner != player || !b.is_working() || belief.unit_at(b.pos).is_some() {
        return None;
    }
    let p = belief.player(player);
    let own_units: Vec<_> = belief
        .units
        .values()
        .filter(|u| u.owner == player)
        .collect();
    if own_units.len() as u32 >= p.unit_cap {
        return None;
    }
    let villagers = own_units
        .iter()
        .filter(|u| data.units[&u.kind].abilities.contains(Ability::Build))
        .count() as u32;
    let have = spendable(belief, player, plan.reserve);
    let offer = training_offer(belief, data, b);
    let cmd = |kind: UnitKind| Command::TrainUnit {
        building_id: building,
        kind,
    };
    // A dead hero comes back first; then Villagers up to the wanted number.
    if let Some(hero) = offer.iter().find(|k| data.units[k].is_hero)
        && covers(have, train_cost(belief, data, b, hero))
    {
        return Some(cmd(*hero));
    }
    if b.kind == BuildingKind::TownCenter {
        return offer
            .iter()
            .find(|k| data.units[k].abilities.contains(Ability::Build))
            .filter(|k| {
                villagers < plan.villagers_wanted && covers(have, train_cost(belief, data, b, k))
            })
            .map(|k| cmd(*k));
    }
    // The army: only once some economy stands, unless in danger.
    let economy_up = villagers >= plan.villagers_wanted.min(2)
        && belief
            .buildings
            .values()
            .any(|x| x.owner == player && x.kind == BuildingKind::TownCenter && x.is_complete);
    if !economy_up && plan.posture != Posture::Defend {
        return None;
    }
    let monks = own_units
        .iter()
        .filter(|u| data.units[&u.kind].heal_amount > 0)
        .count();
    let monks_wanted = if belief.map.relics.is_empty() {
        1
    } else {
        usize::from(w.max_monks)
    };
    // While relics wait and a Church could train Monks, soldiers leave it a slot under the cap.
    let church = belief
        .buildings
        .values()
        .any(|x| x.owner == player && x.kind == BuildingKind::Church && x.is_working());
    let keep_slot = church && monks < monks_wanted && !belief.map.relics.is_empty();
    let mix = enemy_mix(belief, data, player);
    let mut best: Option<(f32, UnitKind, u32)> = None;
    for kind in offer {
        let rec = &data.units[&kind];
        if rec.is_hero || rec.abilities.contains(Ability::Build) {
            continue;
        }
        if rec.heal_amount > 0 && monks >= monks_wanted {
            continue;
        }
        // Relics on the map are worth more than a soldier: a Monk first.
        if rec.heal_amount > 0
            && !belief.map.relics.is_empty()
            && covers(have, train_cost(belief, data, b, &kind))
        {
            return Some(cmd(kind));
        }
        if rec.heal_amount == 0 && keep_slot && own_units.len() as u32 + 1 >= p.unit_cap {
            continue;
        }
        let cost = train_cost(belief, data, b, &kind);
        let total = cost.food + cost.gold;
        if !covers(have, cost) || (total > *military_left && plan.posture != Posture::Defend) {
            continue;
        }
        let score =
            unit_worth(data, kind, &mix, plan.posture == Posture::Attack, w) / total.max(1) as f32;
        if best.is_none_or(|(s, _, _)| score > s) {
            best = Some((score, kind, total));
        }
    }
    let (_, kind, total) = best?;
    *military_left = military_left.saturating_sub(total);
    Some(cmd(kind))
}

/// Shares of the enemy army the AI knows of, by combat type; even shares when it knows none.
fn enemy_mix(belief: &GameState, data: &GameData, player: PlayerId) -> Vec<(UnitType, f32)> {
    let types = [UnitType::Inf, UnitType::Rgd, UnitType::Cav, UnitType::Siege];
    let mut v = [0.0f32; 4];
    for u in belief.units.values() {
        if belief.are_friendly(u.owner, player) {
            continue;
        }
        let rec = &data.units[&u.kind];
        if rec.combat_unit {
            let i = types.iter().position(|t| *t == rec.unit_type).unwrap_or(0);
            v[i] += (rec.cost_food + rec.cost_gold) as f32;
        }
    }
    let total: f32 = v.iter().sum();
    if total <= 0.0 {
        return types[..3].iter().map(|t| (*t, 1.0 / 3.0)).collect();
    }
    types.iter().zip(v).map(|(t, x)| (*t, x / total)).collect()
}

/// A unit's fighting worth against the mix: ATK and DEF, range and speed, and the type table
/// (both ways), with buildings counted when the AI is attacking.
fn unit_worth(
    data: &GameData,
    kind: UnitKind,
    mix: &[(UnitType, f32)],
    attacking: bool,
    w: &StrategyWeights,
) -> f32 {
    let rec = &data.units[&kind];
    let matchup = |a: UnitType, t: MatchupTarget| -> f32 {
        data.matchups
            .iter()
            .filter(|m| m.attacker == a && m.target == t)
            .map(|m| m.pct as f32 / 100.0)
            .sum()
    };
    let power = ((rec.attack_stat * rec.defense_stat) as f32).sqrt()
        * (1.0 + 0.15 * f32::from(rec.attack_range.saturating_sub(1)))
        * (f32::from(rec.speed) / 7.0).sqrt();
    let mut edge: f32 = mix
        .iter()
        .map(|(t, share)| {
            share
                * (matchup(rec.unit_type, MatchupTarget::Type(*t))
                    - matchup(*t, MatchupTarget::Type(rec.unit_type)))
        })
        .sum();
    if attacking {
        edge += 0.3 * matchup(rec.unit_type, MatchupTarget::AnyBuilding);
    }
    // Abilities (REQUIREMENTS.md §7.4), worth as the weights say.
    let cavalry: f32 = mix
        .iter()
        .filter(|(t, _)| *t == UnitType::Cav)
        .map(|(_, s)| *s)
        .sum();
    for a in rec.abilities.iter() {
        let pct = w.ability_worth.get(&a).copied().unwrap_or(0.0) / 100.0;
        edge += match a {
            Ability::AntiCavalry | Ability::ScaresHorses => pct * cavalry * 3.0,
            Ability::BuildingsOnly if attacking => 0.0,
            _ => pct,
        };
    }
    power * (1.0 + edge).max(0.2)
}
