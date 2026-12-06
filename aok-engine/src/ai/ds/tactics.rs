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
use crate::data::unit::{Ability, UnitCategory};
use crate::mutation::{apply_command, validate_command};
use crate::prng::PrngState;
use crate::script::{ProjectKind, ScriptProject, Target};
use crate::state::map_state::VisibilityState;
use crate::state::{AttackTarget, BuildingId, GameState, PlayerId, UnitId, VictoryCondition};
use crate::systems::combat::preview_battle;
use crate::systems::movement::{effective_speed, reachable_paths};
use crate::systems::{target_tiles, visible_to};

/// Project HP thresholds (BattleProject ctor `FUN_0216e5d8`): low 30, healthy 90.
const HP_LOW: u32 = 30;
const HP_HEALTHY: u32 = 90;

/// What the military does this turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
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

/// What a unit's project knows and wants: the enemies the AI knows of (`FUN_0216d00c`, the
/// TacticalManager's list +0xa4), the project's priority targets (+0xac), its size, and whether
/// the match is a campaign mission (world +0xf0 == 1).
pub struct Squad<'a> {
    pub known: &'a [AttackTarget],
    pub priority: &'a [AttackTarget],
    pub members: usize,
    pub mission: bool,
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

fn unit_cost(data: &GameData, state: &GameState, id: UnitId) -> i64 {
    let r = &data.units[&state.units[&id].kind];
    i64::from(r.cost_food + r.cost_gold)
}

/// The attack score of `unit` striking `target` from where it stands in `s`
/// (`FUN_0216613c`).
#[allow(clippy::too_many_arguments)]
fn attack_score(
    s: &GameState,
    data: &GameData,
    info: &Info,
    unit: UnitId,
    target: AttackTarget,
    mode: Mode,
    priority_targets: &[AttackTarget],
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
    let listed = priority_targets.contains(&target);
    // A project with priority targets leaves other buildings and Villagers alone.
    if !priority_targets.is_empty() && !listed && (building || villager) {
        return Some(-99_999);
    }
    let mut score = dealt * target_value - taken * atk_cost;
    if r.attacker_killed {
        score -= 5 * atk_cost + 1000;
        if mode != Mode::Gather {
            score -= 5000;
        }
    }
    let wonder_game = matches!(s.config.victory_condition, VictoryCondition::Wonder { .. });
    let priority = listed
        || matches!(target, AttackTarget::Building(id) if wonder_game && s.buildings[&id].kind == BuildingKind::Wonder);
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
pub fn targets(state: &GameState, me: PlayerId) -> Vec<AttackTarget> {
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
/// attack.
#[allow(clippy::too_many_arguments)]
fn best_attack(
    state: &GameState,
    data: &GameData,
    info: &Info,
    unit: UnitId,
    mode: Mode,
    squad: &Squad,
    prng: &mut PrngState,
) -> Option<Vec<Command>> {
    best_attack_on(
        state,
        data,
        info,
        unit,
        mode,
        squad,
        squad.known,
        prng,
    )
}

/// `best_attack` among `candidates` only.
#[allow(clippy::too_many_arguments)]
fn best_attack_on(
    state: &GameState,
    data: &GameData,
    info: &Info,
    unit: UnitId,
    mode: Mode,
    squad: &Squad,
    candidates: &[AttackTarget],
    prng: &mut PrngState,
) -> Option<Vec<Command>> {
    // `FUN_021682d8`: the best target above −99999 (any damage dealt); a hero declines one
    // below −8000.
    let floor = if data.units[&state.units[&unit].kind].is_hero {
        -8000
    } else {
        -99_999
    };
    let mut best: Option<(i64, Vec<Command>)> = None;
    for (_, score, cmds) in strikes(
        state, data, info, unit, mode, squad, candidates, prng,
    ) {
        if score > floor && best.as_ref().is_none_or(|(b, _)| score > *b) {
            best = Some((score, cmds));
        }
    }
    best.map(|(_, c)| c)
}

/// Each of `candidates` the unit can strike this turn, in order: its attack score from the
/// nearest tile within range (fewest steps), and the move and attack. Protect units only
#[allow(clippy::too_many_arguments)]
fn strikes(
    state: &GameState,
    data: &GameData,
    info: &Info,
    unit: UnitId,
    mode: Mode,
    squad: &Squad,
    candidates: &[AttackTarget],
    prng: &mut PrngState,
) -> Vec<(AttackTarget, i64, Vec<Command>)> {
    let u = &state.units[&unit];
    let Some(pos) = u.pos else {
        return Vec::new();
    };
    let range = u32::from(data.units[&u.kind].attack_range.max(1));
    let mut paths = if u.has_moved {
        Default::default()
    } else {
        reachable_paths(state, data, unit)
    };
    paths.insert(pos, Vec::new());
    let mut out = Vec::new();
    for &target in candidates {
        // The list was made at turn start; some have fallen since.
        if target_pos(state, target).is_none() {
            continue;
        }
        let tiles = target_tiles(state, data, target);
        let Some((tile, path)) = paths
            .iter()
            .filter(|(t, _)| tiles.iter().any(|x| state.map.manhattan(**t, *x) <= range))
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
            attack_score(state, data, info, unit, target, mode, squad.priority, prng)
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
            attack_score(&s, data, info, unit, target, mode, squad.priority, prng)
        };
        let Some(score) = score else { continue };
        cmds.push(attack);
        out.push((target, score, cmds));
    }
    out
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
fn retreat(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    mode: Mode,
    squad: &Squad,
) -> Option<Vec<Command>> {
    mission_retreat(state, data, unit, mode, squad)
}

/// A hero or campaign character (`FUN_020cc5b4`: the hero class, or one of the ten `C_` units).
pub fn is_character(state: &GameState, data: &GameData, unit: UnitId) -> bool {
    data.units[&state.units[&unit].kind].is_hero || state.mission.script.names.contains_key(&unit)
}

/// `BattleProject::Retreat` (`FUN_02168e58`). Attacking, a unit retreats at
/// HP ≤ 30, a hero or character at ≤ 49, and in a campaign mission at ≤ 69 when its project has at most 3 members;
/// regrouping (or guarding), at HP < 90. A side with no buildings does not retreat, except, in a
/// mission, its heroes and characters. A unit that is not a hero stays when the enemy's whole strength is
/// below its HP × DEF ("decided not to get heal").
fn mission_retreat(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    mode: Mode,
    squad: &Squad,
) -> Option<Vec<Command>> {
    let u = &state.units[&unit];
    let pos = u.pos?;
    let me = u.owner;
    let hero = is_character(state, data, unit);
    if !(hero && squad.mission) && !state.buildings.values().any(|b| b.owner == me) {
        return None;
    }
    let attacking = mode == Mode::Attack;
    let low = (u.hp <= HP_LOW && attacking)
        || (u.hp < HP_HEALTHY && !attacking)
        || (hero && u.hp <= 49 && attacking)
        || (squad.mission && hero && u.hp <= 69 && attacking && squad.members <= 3);
    if !low {
        return None;
    }
    let enemy = strength(state, data, me, false);
    if !hero && enemy < u.hp * data.units[&u.kind].defense_stat {
        return None;
    }
    retreat_to(state, data, unit, me, pos)
}

/// The retreat itself: unless no enemy can reach the unit, to the nearest own Church, else the
/// nearest own building.
fn retreat_to(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    me: PlayerId,
    pos: TilePos,
) -> Option<Vec<Command>> {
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
    squad: &Squad,
    prng: &mut PrngState,
) -> Vec<Command> {
    let u = &state.units[&unit];
    if u.has_acted || u.is_newly_trained || u.pos.is_none() {
        return Vec::new();
    }
    let rec = &data.units[&u.kind];
    let mode = plan.mode;
    if let Some(cmds) = retreat(state, data, unit, mode, squad) {
        return cmds;
    }
    if rec.category == UnitCategory::Monk
        && let Some(cmds) = monk_commands(state, data, unit, plan, mode)
    {
        return cmds;
    }
    if let Some(cmds) = best_attack(state, data, info, unit, mode, squad, prng) {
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

// --- Script projects (ROM Findings/AI.md §9) -----------------------------------------------------

/// A project's turn: its mode (`BattleProject::Update` state 0), its priority targets and, for a
/// guard project, the point it guards. Where its units head is worked out for each unit as it
/// acts (`project_destination`), since it follows the leader.
pub struct ProjectPlan {
    pub plan: Plan,
    pub priority: Vec<AttackTarget>,
    pub guard: Option<TilePos>,
    /// A move order's point: the GROUP_MOVE project heads there, not to `FUN_0216bb7c`'s goal.
    pub move_to: Option<TilePos>,
    /// No enemy known: the units explore (`FUN_0216af4c`).
    pub explore: bool,
}

pub fn attack_target(t: Target) -> AttackTarget {
    match t {
        Target::Unit(id) => AttackTarget::Unit(id),
        Target::Building(id) => AttackTarget::Building(id),
    }
}

/// The enemy teams' threat on `t` (`Player::EnemyThreatAt`): the sum of their InfoManager maps.
fn enemy_threat(state: &GameState, info: &Info, me: PlayerId, t: TilePos) -> u32 {
    state
        .players
        .iter()
        .map(|p| p.id)
        .filter(|p| !state.are_friendly(*p, me))
        .map(|p| info.threat(p, t))
        .sum()
}

fn target_pos(state: &GameState, t: AttackTarget) -> Option<TilePos> {
    match t {
        AttackTarget::Unit(id) => state.units.get(&id).and_then(|u| u.pos),
        AttackTarget::Building(id) => state.buildings.get(&id).map(|b| b.pos),
    }
}

/// The plan of a script project for this turn.
#[allow(clippy::too_many_arguments)]
pub fn project_plan(
    state: &GameState,
    data: &GameData,
    info: &Info,
    me: PlayerId,
    pers: &Personality,
    project: &ScriptProject,
    known: &[AttackTarget],
    prng: &mut PrngState,
) -> ProjectPlan {
    let priority: Vec<AttackTarget> = match &project.kind {
        ProjectKind::Battle { targets } => targets
            .iter()
            .filter(|t| t.alive(state))
            .map(|t| attack_target(*t))
            .collect(),
        _ => Vec::new(),
    };
    let guard = match &project.kind {
        ProjectKind::Protect { object, point } => object.and_then(|o| o.pos(state)).or(*point),
        _ => None,
    };
    let move_to = match &project.kind {
        ProjectKind::GroupMove { to, .. } => Some(*to),
        _ => None,
    };
    let mode = if move_to.is_some() {
        Mode::Gather
    } else {
        group_mode(state, data, info, me, pers, &project.members, known, false, prng)
    };
    let explore = known.is_empty() && move_to.is_none();
    ProjectPlan {
        plan: Plan {
            mode,
            destination: None,
            gather: None,
            home: guard,
        },
        priority,
        guard,
        move_to,
        explore,
    }
}

/// The plan of one of the AI's own groups (TacticalManager +0xb8..+0xcc) for this turn.
#[allow(clippy::too_many_arguments)]
pub fn group_plan(
    state: &GameState,
    data: &GameData,
    info: &Info,
    me: PlayerId,
    pers: &Personality,
    members: &[UnitId],
    known: &[AttackTarget],
    home: bool,
    prng: &mut PrngState,
) -> ProjectPlan {
    let mode = group_mode(state, data, info, me, pers, members, known, home, prng);
    ProjectPlan {
        plan: Plan {
            mode,
            destination: None,
            gather: None,
            home: None,
        },
        priority: Vec::new(),
        guard: None,
        move_to: None,
        explore: known.is_empty(),
    }
}

/// `BattleProject::Update` state 0. The home group (+0x10c clear) attacks only when an own
/// building is threatened (`FUN_0216cc1c`). Any other attacks when an enemy stands where own melee
/// units can strike; else when own strength > enemy × (384 − aggression)/256, or an own building
/// is threatened, or a member is threatened (`FUN_0216cb4c`) and own > enemy × (307 −
/// aggression)/256; else 10% attack, 90% regroup. Both factors read personality +0x20.
#[allow(clippy::too_many_arguments)]
fn group_mode(
    state: &GameState,
    data: &GameData,
    info: &Info,
    me: PlayerId,
    pers: &Personality,
    members: &[UnitId],
    known: &[AttackTarget],
    home: bool,
    prng: &mut PrngState,
) -> Mode {
    let building_threatened = state
        .buildings
        .values()
        .filter(|b| state.are_friendly(b.owner, me))
        .any(|b| enemy_threat(state, info, me, b.pos) > 10);
    if home {
        return if building_threatened {
            Mode::Attack
        } else {
            Mode::Gather
        };
    }
    let near = known.iter().any(|t| {
        target_pos(state, *t).is_some()
            && target_tiles(state, data, *t)
                .iter()
                .any(|p| info.melee(me, *p) > 0)
    });
    if near {
        return Mode::Attack;
    }
    let own = u64::from(strength(state, data, me, true));
    let enemy = u64::from(strength(state, data, me, false));
    let aggr = u64::from(pers.aggression.min(256));
    if own > enemy * (384 - aggr) / 256 || building_threatened {
        return Mode::Attack;
    }
    let member_threatened = members
        .iter()
        .filter_map(|m| state.units.get(m).and_then(|u| u.pos))
        .any(|p| enemy_threat(state, info, me, p) > 10);
    if member_threatened && own > enemy * (307 - aggr) / 256 {
        return Mode::Attack;
    }
    if prng.pick_one(100) < 10 {
        Mode::Attack
    } else {
        Mode::Gather
    }
}

/// A project's leader (`FUN_0216cf1c`, worked out afresh on every use by `FUN_0216cfdc`): the
/// last member with HP > 30 and more than 5 move points left, else the first member.
pub fn leader(state: &GameState, members: &[UnitId]) -> Option<UnitId> {
    let on_map: Vec<&crate::state::unit_state::UnitInstance> = members
        .iter()
        .filter_map(|m| state.units.get(m))
        .filter(|u| u.pos.is_some())
        .collect();
    on_map
        .iter()
        .rev()
        .find(|u| u.hp > HP_LOW && u.move_points > 5)
        .or(on_map.first())
        .map(|u| u.id)
}

/// Where a battle project's unit heads (`FUN_0216bb7c`). Outside missions, a regrouping project
/// with no buildings holds at the leader and with fewer than 6 gathers at the first own building;
/// in Wonder-victory games it heads for the leading Wonder. Then: the leader's tile
/// when the leader has moved or acted, or when no own unit of ATK > 50 that has not moved stands
/// within 3 tiles of it; else the first priority target the side can see (any, at Hard); else
/// the nearest known enemy unit that is not a Villager, else the known enemy the list scan
/// settles on; else the group's target building (+0x110); else the leader's tile.
#[allow(clippy::too_many_arguments)]
pub fn project_destination(
    state: &GameState,
    data: &GameData,
    me: PlayerId,
    pers: &Personality,
    members: &[UnitId],
    priority: &[AttackTarget],
    known: &[AttackTarget],
    target: Option<BuildingId>,
    mode: Mode,
    mission: bool,
) -> Option<TilePos> {
    let lead = &state.units[&leader(state, members)?];
    let at = lead.pos?;
    if !mission {
        // Regrouping outside missions: with no buildings at the leader, with fewer than 6 at
        // the first own building.
        if mode == Mode::Gather {
            let mut own = state.buildings.values().filter(|b| b.owner == me);
            let first = own.next().map(|b| b.pos);
            match own.count() + usize::from(first.is_some()) {
                0 => return Some(at),
                n if n < 6 => return first,
                _ => {}
            }
        }
        // Wonder victory: the leading Wonder, whoever's.
        if let Some(w) = leading_wonder(state, me, pers) {
            return Some(w.pos);
        }
    }
    if lead.has_moved || lead.has_acted {
        return Some(at);
    }
    let escorted = state.units.values().any(|u| {
        u.owner == lead.owner
            && !u.has_moved
            && u.pos.is_some_and(|p| state.map.manhattan(p, at) < 4)
            && data.units[&u.kind].attack_stat > 50
    });
    if !escorted {
        return Some(at);
    }
    let is_villager = |t: &AttackTarget| match t {
        AttackTarget::Unit(id) => {
            data.units[&state.units[id].kind].abilities.contains(Ability::Build)
        }
        AttackTarget::Building(_) => false,
    };
    // The scan of the known list: a closer object replaces the pick, and so does any object while
    // the pick is a building; the nearest non-Villager unit, if any, wins.
    let mut pick: Option<(AttackTarget, u32)> = None;
    let mut soldier: Option<(AttackTarget, u32)> = None;
    for t in known.iter().copied() {
        if state.are_friendly(target_owner(state, t).unwrap_or(me), me) {
            continue;
        }
        let Some(p) = target_pos(state, t) else {
            continue;
        };
        let d = state.map.manhattan(at, p);
        if pick.is_none_or(|(b, bd)| d < bd || matches!(b, AttackTarget::Building(_))) {
            pick = Some((t, d));
        }
        if matches!(t, AttackTarget::Unit(_))
            && !is_villager(&t)
            && soldier.is_none_or(|(_, sd)| d < sd)
        {
            soldier = Some((t, d));
        }
    }
    let mut goal = soldier.or(pick).map(|(t, _)| t);
    if let Some(t) = priority.iter().copied().find(|t| {
        pers.hard_flag || target_pos(state, *t).is_some_and(|p| visible_to(state, me, p))
    }) {
        goal = Some(t);
    }
    let goal = goal.or_else(|| {
        target
            .filter(|b| {
                state
                    .buildings
                    .get(b)
                    .is_some_and(|b| !state.are_friendly(b.owner, me))
            })
            .map(AttackTarget::Building)
    });
    Some(goal.and_then(|t| target_pos(state, t)).unwrap_or(at))
}

fn target_owner(state: &GameState, t: AttackTarget) -> Option<PlayerId> {
    match t {
        AttackTarget::Unit(id) => state.units.get(&id).map(|u| u.owner),
        AttackTarget::Building(id) => state.buildings.get(&id).map(|b| b.owner),
    }
}

/// The Wonder with the most progress the side can see (all of them at Hard), in Wonder-victory
/// games (`FUN_0214851c` state 2, `FUN_0216bb7c`; object +0x5c): complete before unfinished,
/// then rounds counted, then HP; the first built wins a tie.
fn leading_wonder<'a>(
    state: &'a GameState,
    me: PlayerId,
    pers: &Personality,
) -> Option<&'a crate::state::building_state::BuildingInstance> {
    if !matches!(
        state.config.victory_condition,
        VictoryCondition::Wonder { .. }
    ) {
        return None;
    }
    let elapsed = |id: BuildingId| {
        state
            .wonder_timers
            .values()
            .find(|t| t.building_id == id)
            .map_or(0, |t| t.rounds_elapsed)
    };
    state
        .buildings
        .values()
        .filter(|b| b.kind == BuildingKind::Wonder)
        .filter(|b| pers.hard_flag || visible_to(state, me, b.pos))
        .max_by_key(|b| {
            (
                b.is_complete,
                elapsed(b.id),
                b.hp,
                std::cmp::Reverse(b.id),
            )
        })
}

/// The attack decision (`FUN_0214851c` state 2). Attack when own strength > 1.2 × enemy.
/// Otherwise, in a campaign mission (world +0xf0 == 1): attack with no buildings, else with
/// chance aggression × 100/256. Outside: attack with no buildings and no Villagers; with fewer
/// than 3 buildings, not; else the chance. Not when a group broke up this turn; but outside
/// missions, always when the leading Wonder is an enemy's. Then not while the own units that
/// count (non-Villager, HP > 30, in a project or HP > 90) are fewer than both the enemy's
/// (non-Villager, HP > 30) and 4 + (256 − aggression) × 6/256.
#[allow(clippy::too_many_arguments)]
pub fn attack_decision(
    state: &GameState,
    data: &GameData,
    me: PlayerId,
    pers: &Personality,
    mission: bool,
    broke_up: bool,
    in_project: &dyn Fn(UnitId) -> bool,
    prng: &mut PrngState,
) -> bool {
    let own = strength(state, data, me, true);
    let enemy = strength(state, data, me, false);
    let own_buildings = state.buildings.values().filter(|b| b.owner == me).count();
    let villagers = state
        .units
        .values()
        .any(|u| u.owner == me && data.units[&u.kind].abilities.contains(Ability::Build));
    let aggr = pers.aggression.min(256);
    let mut attack = if f64::from(enemy) * 1.2 < f64::from(own)
        || own_buildings == 0 && (mission || !villagers)
    {
        true
    } else if own_buildings < 3 && !mission {
        false
    } else {
        prng.pick_one(100) < aggr * 100 / 256
    };
    if broke_up {
        attack = false;
    }
    if !mission && leading_wonder(state, me, pers).is_some_and(|w| !state.are_friendly(w.owner, me))
    {
        attack = true;
    }
    if attack {
        let cap = (256 - aggr) * 6 / 256 + 4;
        let (mut mine, mut theirs) = (0u32, 0u32);
        for u in state.units.values() {
            if !is_military(state, data, u.id) || u.hp <= HP_LOW {
                continue;
            }
            if state.are_friendly(u.owner, me) {
                if in_project(u.id) || u.hp > HP_HEALTHY {
                    mine += 1;
                }
            } else {
                theirs += 1;
            }
        }
        if mine < theirs.min(cap) {
            attack = false;
        }
    }
    attack
}

/// A guard project's unit (`BattleProject::InterceptUpdate`, `FUN_02164bf4`): retreat; a Monk's
/// own logic; else each known enemy combat unit it can strike this turn is scored, ×10 when
/// the enemy can strike the guarded point, ×5 when it is nearer the point than the unit; one
/// that is neither is skipped when the unit would go more than 5 tiles round. The last enemy
/// scoring above −99999 is attacked; with none, at HP < 30 the best attack, else back to the
/// point.
#[allow(clippy::too_many_arguments)]
pub fn guard_commands(
    state: &GameState,
    data: &GameData,
    info: &Info,
    unit: UnitId,
    plan: &ProjectPlan,
    squad: &Squad,
    prng: &mut PrngState,
) -> Vec<Command> {
    let u = &state.units[&unit];
    let Some(pos) = u.pos else {
        return Vec::new();
    };
    if u.has_acted || u.is_newly_trained {
        return Vec::new();
    }
    let mode = plan.plan.mode;
    if let Some(cmds) = retreat(state, data, unit, mode, squad) {
        return cmds;
    }
    if data.units[&u.kind].category == UnitCategory::Monk
        && let Some(cmds) = monk_commands(state, data, unit, &plan.plan, mode)
    {
        return cmds;
    }
    let Some(point) = plan.guard else {
        return Vec::new();
    };
    let enemies: Vec<AttackTarget> = squad
        .known
        .iter()
        .copied()
        .filter(|t| match t {
            AttackTarget::Unit(id) => state
                .units
                .get(id)
                .is_some_and(|e| data.units[&e.kind].combat_unit),
            AttackTarget::Building(_) => false,
        })
        .collect();
    let du = state.map.manhattan(point, pos);
    let mut pick: Option<Vec<Command>> = None;
    for (target, score, cmds) in strikes(
        state, data, info, unit, mode, squad, &enemies, prng,
    ) {
        let Some(e) = target_pos(state, target) else {
            continue;
        };
        let AttackTarget::Unit(id) = target else {
            continue;
        };
        let range = u32::from(data.units[&state.units[&id].kind].attack_range.max(1));
        let threatening = state.map.manhattan(e, point) <= range;
        let de = state.map.manhattan(point, e);
        if !threatening && de >= du && du + state.map.manhattan(e, pos) > 5 {
            continue;
        }
        let mut score = score;
        if threatening {
            score = score.saturating_mul(10);
        }
        if de < du {
            score = score.saturating_mul(5);
        }
        if score > -99_999 {
            pick = Some(cmds);
        }
    }
    if let Some(cmds) = pick {
        return cmds;
    }
    if u.hp < HP_LOW
        && let Some(cmds) = best_attack(state, data, info, unit, mode, squad, prng)
    {
        return cmds;
    }
    if pos == point {
        return Vec::new();
    }
    move_toward(state, data, unit, point).into_iter().collect()
}

/// A project's unit when the side knows no enemy (`FUN_0216af4c`): retreat; else toward the
/// nearest remembered sighting it cannot see now (`FUN_0214b22c`); else, unless `site_flag`
/// (TacticalManager +0xd9), to the farthest tile it reaches this turn that it has never explored,
/// else the farthest it cannot see, else the farthest (`FUN_020cc778`).
pub fn explore_commands(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    mode: Mode,
    sightings: &[TilePos],
    site_flag: bool,
    squad: &Squad,
) -> Vec<Command> {
    let u = &state.units[&unit];
    let Some(pos) = u.pos else {
        return Vec::new();
    };
    if u.has_acted || u.has_moved || u.is_newly_trained {
        return Vec::new();
    }
    if let Some(cmds) = retreat(state, data, unit, mode, squad) {
        return cmds;
    }
    let me = u.owner;
    if let Some(goal) = sightings
        .iter()
        .copied()
        .filter(|p| !visible_to(state, me, *p))
        .min_by_key(|p| (state.map.manhattan(pos, *p), *p))
    {
        return move_toward(state, data, unit, goal).into_iter().collect();
    }
    if site_flag {
        return Vec::new();
    }
    let team = state.team_of(me);
    let paths = reachable_paths(state, data, unit);
    let farthest = |keep: &dyn Fn(TilePos) -> bool| {
        paths
            .keys()
            .copied()
            .filter(|p| keep(*p))
            .filter(|p| state.map.manhattan(pos, *p) > 0)
            .max_by_key(|p| (state.map.manhattan(pos, *p), std::cmp::Reverse(*p)))
    };
    let goal = farthest(&|p| {
        state.visibility[&team].get(&state.map, p) == VisibilityState::Blackmap
    })
    .or_else(|| farthest(&|p| !visible_to(state, me, p)))
    .or_else(|| farthest(&|_| true));
    let Some(goal) = goal else {
        return Vec::new();
    };
    vec![Command::MoveUnit {
        unit_id: unit,
        path: paths[&goal].clone(),
    }]
}
