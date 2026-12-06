//! Scripted seats for missions (`crate::mission::Controller`): dormant players, and units that
//! hold, guard or advance as their group says, so a lesson plays the same way every time. Like
//! the AI, it reads the state and returns one command at a time.

use super::paths::{DistanceField, UNREACHABLE};
use crate::command::Command;
use crate::data::GameData;
use crate::data::map::TilePos;
use crate::mission::{Behaviour, Controller, ScriptedGroup};
use crate::script::{Order, group_tiles};
use crate::state::BuildingId;
use crate::systems::building::training_offer;
use crate::mutation::validate_command;
use crate::state::{AttackTarget, GameState, PlayerId, UnitId};
use crate::systems::combat::preview_battle;
use crate::systems::movement::{effective_speed, reachable_paths};
use crate::systems::{target_tiles, visible_to};
use std::collections::VecDeque;

pub(super) struct Scripted {
    groups: Vec<ScriptedGroup>,
    /// Plays a mission script's seat: by its orders, not by groups.
    by_script: bool,
    round: u32,
    queue: VecDeque<UnitId>,
    follow_up: VecDeque<Command>,
    /// Buildings to train at this turn, when the script allows it.
    trainers: VecDeque<BuildingId>,
}

impl Scripted {
    /// `None` for a controller that is not scripted.
    pub(super) fn new(controller: &Controller) -> Option<Self> {
        let groups = match controller {
            Controller::Dormant | Controller::Script => Vec::new(),
            Controller::Scripted { groups } => groups.clone(),
            Controller::Human | Controller::Ai { .. } => return None,
        };
        Some(Self {
            groups,
            by_script: *controller == Controller::Script,
            round: 0,
            queue: VecDeque::new(),
            follow_up: VecDeque::new(),
            trainers: VecDeque::new(),
        })
    }

    pub(super) fn next_command(
        &mut self,
        state: &GameState,
        data: &GameData,
        player: PlayerId,
    ) -> Command {
        if self.round != state.round_number {
            self.round = state.round_number;
            self.follow_up.clear();
            self.queue = state
                .units
                .values()
                .filter(|u| u.owner == player && u.pos.is_some())
                .map(|u| u.id)
                .collect();
            self.trainers = state
                .buildings
                .values()
                .filter(|b| b.owner == player)
                .map(|b| b.id)
                .collect();
        }
        if self.by_script {
            return self.by_orders(state, data, player);
        }
        loop {
            if let Some(cmd) = self.follow_up.pop_front() {
                if validate_command(state, data, &cmd).is_ok() {
                    return cmd;
                }
                continue;
            }
            let Some(unit) = self.queue.pop_front() else {
                return Command::EndTurn;
            };
            let Some(u) = state.units.get(&unit).filter(|u| u.owner == player) else {
                continue;
            };
            let Some(group) = state
                .mission
                .groups
                .get(&unit)
                .and_then(|g| self.groups.get(*g))
            else {
                continue;
            };
            if state.round_number < group.from_round || u.has_acted || u.is_newly_trained {
                continue;
            }
            match &group.behaviour {
                Behaviour::Hold => {}
                Behaviour::Guard => {
                    if let Some(cmd) = best_attack(state, data, unit) {
                        return cmd;
                    }
                }
                Behaviour::Advance { to } => {
                    if let Some(cmd) = best_attack(state, data, unit) {
                        return cmd;
                    }
                    if let Some(cmds) = advance(state, data, unit, to) {
                        self.follow_up.extend(cmds);
                    }
                }
            }
        }
    }
}

impl Scripted {
    /// A script seat's next command: each unit as its order says, then training.
    fn by_orders(&mut self, state: &GameState, data: &GameData, player: PlayerId) -> Command {
        loop {
            if let Some(cmd) = self.follow_up.pop_front() {
                if validate_command(state, data, &cmd).is_ok() {
                    return cmd;
                }
                continue;
            }
            if let Some(unit) = self.queue.pop_front() {
                let Some(u) = state.units.get(&unit).filter(|u| u.owner == player) else {
                    continue;
                };
                if u.has_acted || u.is_newly_trained {
                    continue;
                }
                if let Some(cmds) = obey(state, data, unit) {
                    self.follow_up.extend(cmds);
                }
                continue;
            }
            let Some(b) = self.trainers.pop_front() else {
                return Command::EndTurn;
            };
            if let Some(cmd) = train(state, data, b) {
                return cmd;
            }
        }
    }
}

/// What `unit` does for its script order this turn.
fn obey(state: &GameState, data: &GameData, unit: UnitId) -> Option<Vec<Command>> {
    let pos = state.units[&unit].pos?;
    match state.mission.script.orders.get(&unit) {
        None => best_attack(state, data, unit).map(|c| vec![c]),
        Some(Order::Move(area)) => {
            if let Some(c) = best_attack(state, data, unit) {
                return Some(vec![c]);
            }
            if area.contains(&pos) {
                return None;
            }
            head_for(state, data, unit, area, None)
        }
        Some(Order::Attack(tag)) => {
            let targets = group_tiles(state, data, *tag);
            if targets.is_empty() {
                return best_attack(state, data, unit).map(|c| vec![c]);
            }
            if let Some(c) = attack_among(state, data, unit, &targets) {
                return Some(vec![c]);
            }
            head_for(state, data, unit, &targets, Some(&targets))
        }
        Some(Order::Build(kind, area)) => {
            for &tile in area {
                let cmd = Command::BuildBuilding {
                    builder_id: unit,
                    kind: *kind,
                    pos: tile,
                };
                if validate_command(state, data, &cmd).is_ok() {
                    return Some(vec![cmd]);
                }
            }
            if area.contains(&pos) {
                return None;
            }
            head_for(state, data, unit, area, None)
        }
    }
}

/// The best attack on something standing on one of `targets`.
fn attack_among(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    targets: &[TilePos],
) -> Option<Command> {
    let player = state.units[&unit].owner;
    let on_target = |t: &AttackTarget| target_tiles(state, data, *t).iter().any(|p| targets.contains(p));
    let wanted: Vec<_> = super::scripted::targets(state, player)
        .into_iter()
        .filter(on_target)
        .collect();
    wanted
        .into_iter()
        .map(|target| Command::Attack {
            attacker_id: unit,
            target,
        })
        .find(|c| validate_command(state, data, c).is_ok())
}

/// A move as far toward the nearest of `goals` as the unit gets this turn; with `attack`, onto a
/// tile from which it can strike one of those tiles, and the strike.
fn head_for(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    goals: &[TilePos],
    attack: Option<&[TilePos]>,
) -> Option<Vec<Command>> {
    let u = &state.units[&unit];
    let paths = reachable_paths(state, data, unit);
    if let Some(targets) = attack {
        let range = u32::from(data.units[&u.kind].attack_range.max(1));
        let strike_from = paths.iter().find(|(p, _)| {
            targets.iter().any(|t| state.map.manhattan(**p, *t) <= range)
        });
        if let Some((_, path)) = strike_from {
            let cmd = Command::MoveUnit {
                unit_id: unit,
                path: path.clone(),
            };
            let mut out = vec![cmd.clone()];
            let mut moved = state.clone();
            if crate::mutation::apply_command(&mut moved, data, &cmd).is_ok()
                && let Some(c) = attack_among(&moved, data, unit, targets)
            {
                out.push(c);
            }
            return Some(out);
        }
    }
    let field = DistanceField::for_unit(state, data, u.kind, effective_speed(state, data, u), goals);
    let here = u.pos.map_or(UNREACHABLE, |p| field.at(p));
    let (_, path) = paths
        .iter()
        .filter(|(p, _)| field.at(**p) < here)
        .min_by_key(|(p, _)| (field.at(**p), **p))?;
    Some(vec![Command::MoveUnit {
        unit_id: unit,
        path: path.clone(),
    }])
}

/// The dearest unit `building` offers that the seat can train now.
fn train(state: &GameState, data: &GameData, building: BuildingId) -> Option<Command> {
    let b = state.buildings.get(&building)?;
    let mut offer = training_offer(state, data, b);
    offer.sort_by_key(|k| {
        let r = &data.units[k];
        std::cmp::Reverse((r.cost_food + r.cost_gold, *k))
    });
    offer
        .into_iter()
        .map(|kind| Command::TrainUnit {
            building_id: building,
            kind,
        })
        .find(|c| validate_command(state, data, c).is_ok())
}

/// Enemies `unit`'s owner can see: units, then buildings.
fn targets(state: &GameState, player: PlayerId) -> Vec<AttackTarget> {
    let units = state
        .units
        .values()
        .filter(|u| !state.are_friendly(u.owner, player))
        .filter(|u| u.pos.is_some_and(|p| visible_to(state, player, p)))
        .map(|u| AttackTarget::Unit(u.id));
    let buildings = state
        .buildings
        .values()
        .filter(|b| !state.are_friendly(b.owner, player) && visible_to(state, player, b.pos))
        .map(|b| AttackTarget::Building(b.id));
    units.chain(buildings).collect()
}

/// The attack from where `unit` stands that hurts the enemy most for the least damage taken;
/// units before buildings when they tie.
fn best_attack(state: &GameState, data: &GameData, unit: UnitId) -> Option<Command> {
    let player = state.units[&unit].owner;
    targets(state, player)
        .into_iter()
        .map(|target| Command::Attack {
            attacker_id: unit,
            target,
        })
        .filter(|c| validate_command(state, data, c).is_ok())
        .max_by_key(|c| {
            let Command::Attack { target, .. } = c else {
                unreachable!()
            };
            let r = preview_battle(state, data, unit, *target);
            let unit_first = matches!(target, AttackTarget::Unit(_));
            (-r.defender_hp_delta() + r.attacker_hp_delta(), unit_first)
        })
}

/// A move toward the goal, and the attack to try at its end: onto a tile beside a target if
/// one is in reach, else as close to the goal as the unit gets this turn.
fn advance(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    to: &[TilePos],
) -> Option<Vec<Command>> {
    let u = &state.units[&unit];
    let player = u.owner;
    let paths = reachable_paths(state, data, unit);
    let range = u32::from(data.units[&u.kind].attack_range.max(1));
    let enemies = targets(state, player);
    let in_reach = |p: &TilePos| {
        enemies.iter().any(|t| {
            target_tiles(state, data, *t)
                .iter()
                .any(|e| state.map.manhattan(*p, *e) <= range)
        })
    };
    if let Some((_, path)) = paths.iter().find(|(p, _)| in_reach(p)) {
        let mut moved = state.clone();
        let cmd = Command::MoveUnit {
            unit_id: unit,
            path: path.clone(),
        };
        let mut out = vec![cmd.clone()];
        if crate::mutation::apply_command(&mut moved, data, &cmd).is_ok()
            && let Some(attack) = best_attack(&moved, data, unit)
        {
            out.push(attack);
        }
        return Some(out);
    }
    let goal = goal(state, player, u.pos?, to)?;
    let field = DistanceField::for_unit(
        state,
        data,
        u.kind,
        effective_speed(state, data, u),
        &[goal],
    );
    let here = u.pos.map_or(UNREACHABLE, |p| field.at(p));
    let (_, path) = paths
        .iter()
        .filter(|(p, _)| field.at(**p) < here)
        .min_by_key(|(p, _)| (field.at(**p), **p))?;
    Some(vec![Command::MoveUnit {
        unit_id: unit,
        path: path.clone(),
    }])
}

/// The first of `to` holding an enemy building, else the enemy unit in sight nearest `from`.
fn goal(state: &GameState, player: PlayerId, from: TilePos, to: &[TilePos]) -> Option<TilePos> {
    to.iter()
        .copied()
        .find(|p| {
            state
                .building_at(*p)
                .is_some_and(|b| !state.are_friendly(b.owner, player))
        })
        .or_else(|| {
            state
                .units
                .values()
                .filter(|u| !state.are_friendly(u.owner, player))
                .filter_map(|u| u.pos)
                .filter(|p| visible_to(state, player, *p))
                .min_by_key(|p| (state.map.manhattan(from, *p), *p))
        })
}
