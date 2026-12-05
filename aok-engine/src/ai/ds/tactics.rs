//! The DS AI's tactics (ROM Findings/AI.md §6–§7): the attack decision, the battle and protect
//! projects, the attack score (`FUN_0216613c`) and retreat (`FUN_02168e58`).

use super::data::Personality;
use super::info::{Info, is_choke};
use crate::ai::paths::{DistanceField, UNREACHABLE};
use crate::command::{Command, RelicSource};
use crate::data::GameData;
use crate::data::building::BuildingKind;
use crate::data::hero_power::{PowerEffect, PowerScope};
use crate::data::map::TilePos;
use crate::data::unit::{Ability, MAX_HP, UnitCategory};
use crate::mutation::{apply_command, validate_command};
use crate::prng::PrngState;
use crate::state::{AttackTarget, GameState, PlayerId, UnitId, VictoryCondition};
use crate::systems::combat::preview_battle;
use crate::systems::movement::{effective_speed, reachable_paths};
use crate::systems::{target_tiles, visible_to};

/// Project HP thresholds (BattleProject ctor `FUN_0216e5d8`): low 30, healthy 90.
const HP_LOW: u32 = 30;
const HP_HEALTHY: u32 = 90;

/// What the military does this turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Protect project: stay home, fight what comes.
    Protect,
    /// Battle project, regrouping at the leader.
    Gather,
    /// Battle project, attacking.
    Attack,
}

/// The turn's tactical plan.
pub struct Plan {
    pub mode: Mode,
    /// Where the battle project heads: the nearest enemy Town Center, else the nearest enemy.
    pub destination: Option<TilePos>,
    /// The battle project's leader position (the member nearest the destination).
    pub gather: Option<TilePos>,
    pub home: Option<TilePos>,
}

fn is_military(state: &GameState, data: &GameData, id: UnitId) -> bool {
    let u = &state.units[&id];
    let rec = &data.units[&u.kind];
    u.pos.is_some() && rec.combat_unit && !rec.abilities.contains(Ability::Build)
}

/// Σ (attack + HP) over a side's combat units that are not Villagers (`FUN_02146358` /
/// `FUN_02146470`).
fn strength(state: &GameState, data: &GameData, me: PlayerId, own_side: bool) -> u32 {
    state
        .units
        .values()
        .filter(|u| state.are_friendly(u.owner, me) == own_side)
        .filter(|u| is_military(state, data, u.id))
        .map(|u| data.units[&u.kind].attack_stat + u.hp)
        .sum()
}

/// The attack decision and the battle project's mode (`FUN_0214851c` state 2, `FUN_0216d78c`).
pub fn plan(
    state: &GameState,
    data: &GameData,
    me: PlayerId,
    pers: &Personality,
    prng: &mut PrngState,
) -> Plan {
    let own = strength(state, data, me, true);
    let enemy = strength(state, data, me, false);
    let own_buildings = state.buildings.values().filter(|b| b.owner == me).count();
    let mut attack = if f64::from(enemy) * 1.2 < f64::from(own) || own_buildings == 0 {
        true
    } else if own_buildings < 3 {
        false
    } else {
        prng.pick_one(100) < pers.aggression * 100 / 256
    };
    // Wonder victory: an enemy Wonder must be fought (the Hard AI sees it through fog).
    if matches!(
        state.config.victory_condition,
        VictoryCondition::Wonder { .. }
    ) && state.buildings.values().any(|b| {
        b.kind == BuildingKind::Wonder
            && !state.are_friendly(b.owner, me)
            && (pers.hard_flag || visible_to(state, me, b.pos))
    }) {
        attack = true;
    }
    // Wait for enough units: 4 + 6 × (1 − skill).
    if attack {
        let need = 4 + (256 - pers.skill.min(256)) * 6 / 256;
        let healthy = |own_side: bool| {
            state
                .units
                .values()
                .filter(|u| state.are_friendly(u.owner, me) == own_side)
                .filter(|u| is_military(state, data, u.id) && u.hp > HP_LOW)
                .count() as u32
        };
        if healthy(true) < healthy(false).min(need) {
            attack = false;
        }
    }
    let home = state
        .buildings
        .values()
        .filter(|b| b.owner == me && b.kind == BuildingKind::TownCenter)
        .map(|b| b.pos)
        .min()
        .or_else(|| {
            state
                .buildings
                .values()
                .filter(|b| b.owner == me)
                .map(|b| b.pos)
                .min()
        });
    if !attack {
        return Plan {
            mode: Mode::Protect,
            destination: None,
            gather: None,
            home,
        };
    }
    let army: Vec<TilePos> = state
        .units
        .values()
        .filter(|u| u.owner == me && is_military(state, data, u.id) && u.hp >= HP_HEALTHY)
        .filter_map(|u| u.pos)
        .collect();
    let from = army.first().copied().or(home);
    let destination = from.and_then(|f| {
        let enemy_tc = state
            .buildings
            .values()
            .filter(|b| !state.are_friendly(b.owner, me) && b.kind == BuildingKind::TownCenter)
            .map(|b| b.pos)
            .min_by_key(|p| (state.map.manhattan(f, *p), *p));
        enemy_tc.or_else(|| {
            state
                .buildings
                .values()
                .filter(|b| !state.are_friendly(b.owner, me))
                .map(|b| b.pos)
                .chain(
                    state
                        .units
                        .values()
                        .filter(|u| !state.are_friendly(u.owner, me))
                        .filter_map(|u| u.pos),
                )
                .min_by_key(|p| (state.map.manhattan(f, *p), *p))
        })
    });
    let gather = destination.and_then(|d| {
        army.iter()
            .copied()
            .min_by_key(|p| (state.map.manhattan(*p, d), *p))
    });
    // Battle mode: attack when own > enemy × (1.5 − skill), else 10% attack, 90% regroup.
    let factor = (384.0 - f64::from(pers.skill)) / 256.0;
    let mode = if f64::from(own) > f64::from(enemy) * factor || prng.pick_one(100) < 10 {
        Mode::Attack
    } else {
        Mode::Gather
    };
    Plan {
        mode,
        destination,
        gather,
        home,
    }
}

fn unit_cost(data: &GameData, state: &GameState, id: UnitId) -> i64 {
    let r = &data.units[&state.units[&id].kind];
    i64::from(r.cost_food + r.cost_gold)
}

/// The attack score of `unit` striking `target` from where it stands in `s`
/// (`FUN_0216613c`).
fn attack_score(
    s: &GameState,
    data: &GameData,
    info: &Info,
    unit: UnitId,
    target: AttackTarget,
    mode: Mode,
    prng: &mut PrngState,
) -> Option<i64> {
    let me = s.units[&unit].owner;
    let atk_rec = &data.units[&s.units[&unit].kind];
    let r = preview_battle(s, data, unit, target);
    let atk_before = i64::from(r.breakdown.attacker.current_hp);
    let def_before = i64::from(r.breakdown.defender.current_hp);
    let dealt = def_before - i64::from(r.defender_new_hp);
    let taken = atk_before - i64::from(r.attacker_new_hp);
    if dealt <= 0 {
        return None;
    }
    let atk_cost = unit_cost(data, s, unit);
    let (target_value, building, ranged, villager, monk_relic, cost) = match target {
        AttackTarget::Unit(id) => {
            let t = &s.units[&id];
            let rec = &data.units[&t.kind];
            let cost = i64::from(rec.cost_food + rec.cost_gold);
            (
                i64::from(rec.attack_stat) + cost,
                false,
                rec.attack_range > 1 && rec.combat_unit,
                rec.category == UnitCategory::Villager,
                rec.category == UnitCategory::Monk && t.carried_relic,
                cost,
            )
        }
        AttackTarget::Building(id) => {
            let b = &s.buildings[&id];
            let rec = &data.buildings[&b.kind];
            let cost = i64::from(rec.cost_food + rec.cost_gold);
            (cost, true, false, false, false, cost)
        }
    };
    let mut score = dealt * target_value - taken * atk_cost;
    if r.attacker_killed {
        score -= 5 * atk_cost + 1000;
        if mode != Mode::Gather {
            score -= 5000;
        }
    }
    let wonder_game = matches!(s.config.victory_condition, VictoryCondition::Wonder { .. });
    let priority = matches!(target, AttackTarget::Building(id) if wonder_game && s.buildings[&id].kind == BuildingKind::Wonder);
    if priority {
        score += 200_000;
    }
    if score <= 0 {
        return Some(score);
    }
    // A ranged combat target ×3, unless the attacker is ranged and own melee units can hit
    // the target hard (InfoManager +0x12c above 2500).
    if ranged {
        let pos = match target {
            AttackTarget::Unit(id) => s.units[&id].pos,
            AttackTarget::Building(_) => None,
        };
        let melee_covers =
            atk_rec.attack_range > 1 && pos.is_some_and(|p| info.melee(me, p) > 2500);
        if !melee_covers {
            score *= 3;
        }
    }
    if !priority && (building || villager) {
        score /= 10;
    }
    if r.defender_killed {
        if building {
            score += 5000;
            if data.units[&s.units[&unit].kind].category == UnitCategory::Siege {
                score += 99_999;
            }
        } else {
            score += 30 * cost;
        }
    }
    // The target in a choke point: ×5 for its tile and each cardinal neighbour that is one.
    let target_pos = match target {
        AttackTarget::Unit(id) => s.units[&id].pos,
        AttackTarget::Building(id) => Some(s.buildings[&id].pos),
    };
    if let Some(tp) = target_pos {
        for (dx, dy) in [(0, 0), (0, 1), (1, 0), (0, -1), (-1, 0)] {
            if s.map
                .offset(tp, dx, dy)
                .is_some_and(|t| is_choke(s, data, atk_rec, t))
            {
                score *= 5;
            }
        }
    }
    if let AttackTarget::Building(id) = target
        && !priority
    {
        let b = &s.buildings[&id];
        // A Farm is worth attacking only through its Mill, a town building through its Town
        // Center: −500 / 0 when that anchor is within the side's reach this turn; an orphan is
        // never attacked while the enemy has a unit or Town Center (else −50000).
        let anchor = match b.kind {
            BuildingKind::Farm => Some((BuildingKind::Mill, -500)),
            BuildingKind::TownCenter
            | BuildingKind::Wonder
            | BuildingKind::Castle
            | BuildingKind::Mill
            | BuildingKind::Mine => None,
            _ => Some((BuildingKind::TownCenter, 0)),
        };
        if let Some((kind, covered)) = anchor {
            let found = [(0, 1), (1, 0), (-1, 0), (0, -1)]
                .iter()
                .filter_map(|(dx, dy)| s.map.offset(b.pos, *dx, *dy))
                .find_map(|t| s.building_at(t).filter(|a| a.kind == kind));
            match found {
                Some(a) => {
                    if info.threat(me, a.pos) != 0 {
                        score = covered;
                    }
                }
                None => {
                    let enemy_left = s
                        .units
                        .values()
                        .any(|u| u.pos.is_some() && s.team_of(u.owner) != s.team_of(me))
                        || s.buildings.values().any(|t| {
                            t.kind == BuildingKind::TownCenter
                                && s.team_of(t.owner) != s.team_of(me)
                        });
                    return Some(if enemy_left { -99_999 } else { -50_000 });
                }
            }
        }
        if matches!(b.kind, BuildingKind::TownCenter | BuildingKind::Mill) {
            score *= 3;
        }
    }
    if monk_relic {
        score *= 10;
    }
    if villager
        && let AttackTarget::Unit(id) = target
        && s.units[&id]
            .pos
            .and_then(|p| s.building_at(p))
            .is_some_and(|b| !b.is_complete && !s.are_friendly(b.owner, me))
    {
        score *= 10;
    }
    if score > 0 {
        let low = match target {
            AttackTarget::Building(id) => s.buildings[&id].hp < 90,
            AttackTarget::Unit(_) => false,
        };
        score += if low {
            8000
        } else {
            i64::from(prng.pick_one(8000))
        };
    }
    Some(score)
}

/// Every enemy (the ROM's AI scores all world objects it can target): units, then buildings.
fn targets(state: &GameState, me: PlayerId) -> Vec<AttackTarget> {
    let units = state
        .units
        .values()
        .filter(|u| !state.are_friendly(u.owner, me) && u.pos.is_some())
        .map(|u| AttackTarget::Unit(u.id));
    let buildings = state
        .buildings
        .values()
        .filter(|b| !state.are_friendly(b.owner, me))
        .map(|b| AttackTarget::Building(b.id));
    units.chain(buildings).collect()
}

/// The best attack from any tile the unit reaches this turn: the move (if any) and the
/// attack. Protect units only strike from tiles within `leash` of home.
#[allow(clippy::too_many_arguments)]
fn best_attack(
    state: &GameState,
    data: &GameData,
    info: &Info,
    unit: UnitId,
    mode: Mode,
    home: Option<TilePos>,
    leash: u32,
    prng: &mut PrngState,
) -> Option<Vec<Command>> {
    let u = &state.units[&unit];
    let me = u.owner;
    let pos = u.pos?;
    let range = u32::from(data.units[&u.kind].attack_range.max(1));
    let mut paths = if u.has_moved {
        Default::default()
    } else {
        reachable_paths(state, data, unit)
    };
    paths.insert(pos, Vec::new());
    let mut best: Option<(i64, Vec<Command>)> = None;
    for target in targets(state, me) {
        let tiles = target_tiles(state, data, target);
        // The nearest strike tile (fewest steps) within range of the target.
        let Some((tile, path)) = paths
            .iter()
            .filter(|(t, _)| tiles.iter().any(|x| state.map.manhattan(**t, *x) <= range))
            .filter(|(t, _)| {
                home.is_none_or(|h| mode != Mode::Protect || state.map.manhattan(**t, h) <= leash)
            })
            .min_by_key(|(t, p)| (p.len(), **t))
            .map(|(t, p)| (*t, p.clone()))
        else {
            continue;
        };
        let attack = Command::Attack {
            attacker_id: unit,
            target,
        };
        let mut cmds = Vec::new();
        let score = if tile == pos {
            if validate_command(state, data, &attack).is_err() {
                continue;
            }
            attack_score(state, data, info, unit, target, mode, prng)
        } else {
            let mv = Command::MoveUnit {
                unit_id: unit,
                path,
            };
            let mut s = state.clone();
            if apply_command(&mut s, data, &mv).is_err()
                || validate_command(&s, data, &attack).is_err()
            {
                continue;
            }
            cmds.push(mv);
            attack_score(&s, data, info, unit, target, mode, prng)
        };
        let Some(score) = score else { continue };
        cmds.push(attack);
        // `FUN_021682d8`: the best target above −99999 (any damage dealt); a hero declines one
        // below −8000.
        let floor = if data.units[&u.kind].is_hero {
            -8000
        } else {
            -99_999
        };
        if score > floor && best.as_ref().is_none_or(|(b, _)| score > *b) {
            best = Some((score, cmds));
        }
    }
    best.map(|(_, c)| c)
}

/// A move as far down `goal`'s distance field as the unit gets this turn.
pub fn move_toward(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    goal: TilePos,
) -> Option<Command> {
    let u = &state.units[&unit];
    if u.has_moved {
        return None;
    }
    let pos = u.pos?;
    let field = DistanceField::for_unit(
        state,
        data,
        u.kind,
        effective_speed(state, data, u),
        &[goal],
    );
    let here = field.at(pos);
    let (_, path) = reachable_paths(state, data, unit)
        .into_iter()
        .filter(|(t, _)| field.at(*t) != UNREACHABLE && field.at(*t) < here)
        .min_by_key(|(t, _)| (field.at(*t), *t))?;
    Some(Command::MoveUnit {
        unit_id: unit,
        path,
    })
}

/// Retreat (`FUN_02168e58`): at low HP, unless no enemy can reach it, go to the nearest own
/// Church, else the nearest own building.
fn retreat(state: &GameState, data: &GameData, unit: UnitId, mode: Mode) -> Option<Vec<Command>> {
    let u = &state.units[&unit];
    let pos = u.pos?;
    let threshold = if mode == Mode::Protect {
        HP_HEALTHY
    } else {
        HP_LOW
    };
    if u.hp > threshold.min(MAX_HP) || mode == Mode::Protect && u.hp >= HP_HEALTHY {
        return None;
    }
    let me = u.owner;
    let threatened = state.units.values().any(|e| {
        !state.are_friendly(e.owner, me)
            && e.pos.is_some_and(|p| {
                let r = &data.units[&e.kind];
                r.combat_unit
                    && state.map.manhattan(p, pos)
                        <= effective_speed(state, data, e) + u32::from(r.attack_range.max(1))
            })
    });
    if !threatened {
        return None;
    }
    let goal = state
        .buildings
        .values()
        .filter(|b| b.owner == me && b.is_complete)
        .min_by_key(|b| {
            (
                b.kind != BuildingKind::Church,
                state.map.manhattan(b.pos, pos),
                b.pos,
            )
        })
        .map(|b| b.pos)?;
    if goal == pos {
        return Some(Vec::new());
    }
    move_toward(state, data, unit, goal).map(|c| vec![c])
}

/// One military unit's commands for the turn (battle and protect projects, `FUN_0216aa98`):
/// retreat, a Monk's healing and converting, the best attack; with nothing to attack a hero
/// uses a power, and the unit heads for its project's goal.
pub fn unit_commands(
    state: &GameState,
    data: &GameData,
    info: &Info,
    unit: UnitId,
    plan: &Plan,
    prng: &mut PrngState,
) -> Vec<Command> {
    let u = &state.units[&unit];
    if u.has_acted || u.is_newly_trained || u.pos.is_none() {
        return Vec::new();
    }
    let rec = &data.units[&u.kind];
    // Each unit is in the battle project only while healthy (HP ≥ 90); else it protects.
    let mode = if plan.mode != Mode::Protect && u.hp >= HP_HEALTHY {
        plan.mode
    } else {
        Mode::Protect
    };
    if let Some(cmds) = retreat(state, data, unit, mode) {
        return cmds;
    }
    if rec.category == UnitCategory::Monk
        && let Some(cmds) = monk_commands(state, data, unit, plan, mode)
    {
        return cmds;
    }
    let leash = 8;
    if let Some(cmds) = best_attack(state, data, info, unit, mode, plan.home, leash, prng) {
        return cmds;
    }
    let mut cmds = Vec::new();
    if rec.is_hero
        && let Some(i) = choose_power(state, data, unit, mode == Mode::Attack)
    {
        cmds.push(Command::ActivateHeroPower {
            hero_id: unit,
            power_index: i,
        });
    }
    let goal = match mode {
        Mode::Attack => plan.destination,
        Mode::Gather => plan
            .gather
            .filter(|g| Some(*g) != u.pos)
            .or(plan.destination),
        Mode::Protect => plan
            .home
            .filter(|h| u.pos.is_some_and(|p| state.map.manhattan(p, *h) > 3)),
    };
    cmds.extend(goal.and_then(|g| move_toward(state, data, unit, g)));
    cmds
}

/// `HeroPower::AIChoosePower` (0x020d8250): the first usable power; when not attacking, one
/// that hits enemies or buffs friends' attack is skipped.
fn choose_power(state: &GameState, data: &GameData, hero: UnitId, attacking: bool) -> Option<u8> {
    (0..4u8).find(|&i| {
        let Ok((power, _)) = crate::systems::hero::can_activate(state, data, hero, i) else {
            return false;
        };
        if attacking {
            return true;
        }
        let enemy = matches!(
            power.scope,
            PowerScope::AdjOrDiagEnemy | PowerScope::VisibleEnemy
        );
        let friendly = !enemy && power.scope != PowerScope::SelfOnly;
        let attack_buff = power.effects.iter().any(|e| match e {
            PowerEffect::AtkPct { pct } | PowerEffect::AtkVsPct { pct, .. } => *pct > 0,
            _ => false,
        });
        !enemy && !(friendly && attack_buff)
    })
}

/// A Monk carrying a relic takes it to the nearest own Church without one.
pub fn carry_relic(state: &GameState, data: &GameData, unit: UnitId) -> Option<Vec<Command>> {
    let u = &state.units[&unit];
    let pos = u.pos?;
    let church = state
        .buildings
        .values()
        .filter(|b| {
            b.owner == u.owner && b.kind == BuildingKind::Church && b.is_complete && !b.has_relic
        })
        .min_by_key(|b| (state.map.manhattan(b.pos, pos), b.pos))?;
    let donate = Command::DonateRelic {
        monk_id: unit,
        church_id: church.id,
    };
    if validate_command(state, data, &donate).is_ok() {
        return Some(vec![donate]);
    }
    let paths = reachable_paths(state, data, unit);
    if let Some(path) = paths.get(&church.pos) {
        return Some(vec![
            Command::MoveUnit {
                unit_id: unit,
                path: path.clone(),
            },
            donate,
        ]);
    }
    move_toward(state, data, unit, church.pos).map(|c| vec![c])
}

/// The CAPTURE_RELIC project: walk to the relic and pick it up.
pub fn fetch_relic(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    relic: TilePos,
) -> Vec<Command> {
    let capture = Command::CaptureRelic {
        monk_id: unit,
        from: RelicSource::Tile,
    };
    if state.units[&unit].pos == Some(relic) {
        return vec![capture];
    }
    let paths = reachable_paths(state, data, unit);
    if let Some(path) = paths.get(&relic) {
        return vec![
            Command::MoveUnit {
                unit_id: unit,
                path: path.clone(),
            },
            capture,
        ];
    }
    move_toward(state, data, unit, relic).into_iter().collect()
}

/// A Monk in a battle or protect project (`FUN_02167d9c`): heal the nearest member below
/// 20 HP, else below 50; else, attacking, convert the enemy worth most (HP × cost); else heal
/// the nearest below 90. The ROM's members are the project's; here, every own unit within
/// the Monk's reach, and the enemies within it.
fn monk_commands(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    plan: &Plan,
    mode: Mode,
) -> Option<Vec<Command>> {
    let u = &state.units[&unit];
    let pos = u.pos?;
    let me = u.owner;
    let reach =
        effective_speed(state, data, u) + u32::from(data.units[&u.kind].attack_range.max(1));
    let near = |p: Option<TilePos>| p.is_some_and(|p| state.map.manhattan(p, pos) <= reach);
    let wounded = |below: u32| {
        state
            .units
            .values()
            .filter(|f| f.owner == me && f.id != unit && f.hp < below && near(f.pos))
            .min_by_key(|f| (state.map.manhattan(f.pos.expect("near"), pos), f.id))
            .map(|f| f.id)
    };
    let mut heal = wounded(20).or_else(|| wounded(50));
    let mut convert = None;
    if heal.is_none() && mode == Mode::Attack && plan.mode == Mode::Attack {
        convert = state
            .units
            .values()
            .filter(|e| !state.are_friendly(e.owner, me) && near(e.pos))
            .max_by_key(|e| {
                (
                    e.hp * unit_cost(data, state, e.id) as u32,
                    std::cmp::Reverse(e.id),
                )
            })
            .map(|e| e.id);
    }
    if heal.is_none() && convert.is_none() {
        heal = wounded(90);
    }
    let (target, cmd) = match (heal, convert) {
        (Some(t), _) => (
            t,
            Command::Heal {
                healer_id: unit,
                target_id: t,
            },
        ),
        (None, Some(t)) => (
            t,
            Command::Convert {
                monk_id: unit,
                target_id: t,
            },
        ),
        (None, None) => return None,
    };
    if validate_command(state, data, &cmd).is_ok() {
        return Some(vec![cmd]);
    }
    let goal = state.units[&target].pos?;
    let paths = reachable_paths(state, data, unit);
    let mut tiles: Vec<(u32, usize, TilePos)> = paths
        .iter()
        .map(|(t, p)| (state.map.manhattan(*t, goal), p.len(), *t))
        .collect();
    tiles.sort();
    for (_, _, t) in tiles.into_iter().take(8) {
        let mv = Command::MoveUnit {
            unit_id: unit,
            path: paths[&t].clone(),
        };
        let mut s = state.clone();
        if apply_command(&mut s, data, &mv).is_ok() && validate_command(&s, data, &cmd).is_ok() {
            return Some(vec![mv, cmd]);
        }
    }
    move_toward(state, data, unit, goal).map(|c| vec![c])
}
