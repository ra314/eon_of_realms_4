//! The tactical layer (ARCHITECTURE.md §14.7): one unit's move and action, by simulate and
//! score. Candidates are (end tile, action) pairs, pre-filtered by cheap tests; each is applied
//! to the belief state with `apply_command_undoable`, scored by the evaluation plus progress
//! toward the unit's objective, and undone.

use super::economy::unit_field;
use super::eval::Evaluator;
use super::features::extract_features;
use super::influence::Threat;
use super::paths::{DistanceField, FieldCache, UNREACHABLE};
use super::strategy::{Plan, Posture};
use super::values::unit_value;
use super::weights::{AiSearch, StrategyWeights};
use crate::command::{Command, RelicSource};
use crate::data::GameData;
use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::mutation::{apply_command_undoable, undo, validate_command};
use crate::prng::PrngState;
use crate::query::{building_attack_targets, hero_powers};
use crate::state::{AttackTarget, BuildingId, GameState, PlayerId, StatMod, UnitId};
use crate::systems::combat::resolve_building_strike;
use crate::systems::hero::hero_civ;
use crate::systems::monk::{convert_chance, hero_converts};
use crate::systems::movement::reachable_paths;

/// Units within this many tiles of home count as home when gathering.
const HOME_RADIUS: u32 = 4;

pub struct Tactics<'a> {
    pub data: &'a GameData,
    pub player: PlayerId,
    pub plan: &'a Plan,
    pub threat: &'a Threat,
    pub eval: &'a dyn Evaluator,
    pub search: &'a AiSearch,
    pub w: &'a StrategyWeights,
}

impl Tactics<'_> {
    /// The unit's best commands this turn (none: stay and do nothing).
    pub fn decide(
        &self,
        belief: &mut GameState,
        unit: UnitId,
        prng: &mut PrngState,
        fields: &mut FieldCache,
    ) -> Vec<Command> {
        let Some(u) = belief.units.get(&unit) else {
            return Vec::new();
        };
        let Some(pos) = u.pos else {
            return Vec::new();
        };
        let worth = unit_value(belief, self.data, u) / 100.0;
        let goal = self
            .goal(belief, unit, pos)
            .and_then(|g| unit_field(belief, self.data, unit, g, fields));
        let goal = goal.as_deref();
        let base = self.score(belief);
        let mut best: (f32, Vec<Command>) = (self.noise(prng, worth), Vec::new());
        for cmds in self.candidates(belief, unit, pos, goal) {
            let Some(after) = self.simulate(belief, &cmds) else {
                continue;
            };
            let end = belief.units.get(&unit).and_then(|u| u.pos);
            let end = cmds
                .iter()
                .find_map(|c| match c {
                    Command::MoveUnit { path, .. } => path.last().copied(),
                    _ => None,
                })
                .or(end)
                .unwrap_or(pos);
            let progress = goal.map_or(0.0, |g| progress(g, pos, end));
            let s = after - base + progress * self.w.progress * worth + self.noise(prng, worth);
            if s > best.0 {
                best = (s, cmds);
            }
        }
        best.1
    }

    /// The fastest own combat unit (lowest id on ties) searches for the enemy.
    fn is_scout(&self, belief: &GameState, unit: UnitId) -> bool {
        let speed = |u: &crate::state::UnitInstance| self.data.units[&u.kind].speed;
        belief
            .units
            .values()
            .filter(|u| {
                u.owner == self.player
                    && self.data.units[&u.kind].combat_unit
                    && !self.data.units[&u.kind].is_hero
            })
            .max_by_key(|u| (speed(u), std::cmp::Reverse(u.id)))
            .is_some_and(|u| u.id == unit)
    }

    /// The evaluation of the belief state for the AI.
    fn score(&self, belief: &GameState) -> f32 {
        self.eval
            .evaluate(&extract_features(belief, self.data, self.player))
    }

    /// Applies `cmds` undoably, scores the result and undoes them; `None` if any is refused.
    fn simulate(&self, belief: &mut GameState, cmds: &[Command]) -> Option<f32> {
        let mut undos = Vec::with_capacity(cmds.len());
        let mut ok = true;
        let mut killed_bonus = 0.0;
        let mods_before: Vec<_> = self.own_stat_mods(belief);
        let mut expected = 0.0;
        for c in cmds {
            // A conversion is a dice roll the AI cannot see (§14.3): score it by its expected
            // gain, the target's worth moving from the enemy to the AI, instead of one outcome.
            if let Command::Convert { monk_id, target_id } = c {
                if validate_command(belief, self.data, c).is_err() {
                    ok = false;
                    break;
                }
                let (m, t) = (&belief.units[monk_id], &belief.units[target_id]);
                let p = convert_chance(belief, self.data, m, t).clamp(0, 100) as f32 / 100.0;
                expected += p * 2.0 * unit_value(belief, self.data, t) / 100.0;
                continue;
            }
            let before_hp = attack_target_worth(belief, self.data, c);
            match apply_command_undoable(belief, self.data, c) {
                Ok((_, u)) => {
                    undos.push(u);
                    if let Some((target, worth)) = before_hp
                        && !target_alive(belief, target)
                    {
                        killed_bonus += worth * self.w.kill_bonus;
                    }
                }
                Err(_) => {
                    ok = false;
                    break;
                }
            }
        }
        let s = ok.then(|| {
            self.score(belief) + killed_bonus + expected + self.buff_bonus(belief, &mods_before)
        });
        for u in undos.into_iter().rev() {
            undo(belief, u);
        }
        s
    }

    fn own_stat_mods(&self, belief: &GameState) -> Vec<(UnitId, Option<StatMod>)> {
        belief
            .units
            .values()
            .filter(|u| u.owner == self.player)
            .map(|u| (u.id, u.stat_mod.clone()))
            .collect()
    }

    /// Worth of the ATK and DEF bonuses a hero power just gave (the features do not see them):
    /// half the bonus, as a share of each buffed unit's worth.
    fn buff_bonus(&self, belief: &GameState, before: &[(UnitId, Option<StatMod>)]) -> f32 {
        before
            .iter()
            .filter_map(|(id, old)| {
                let u = belief.units.get(id)?;
                let new = u.stat_mod.as_ref()?;
                if old.as_ref() == Some(new) {
                    return None;
                }
                let pct = (new.atk_pct.max(0) + new.def_pct.max(0)) as f32 / 100.0;
                Some(unit_value(belief, self.data, u) / 100.0 * pct * 0.5)
            })
            .sum()
    }

    fn noise(&self, prng: &mut PrngState, worth: f32) -> f32 {
        if self.search.noise_pct == 0 {
            return 0.0;
        }
        let r = prng.pick_one(2001) as f32 / 1000.0 - 1.0;
        r * f32::from(self.search.noise_pct) / 100.0 * worth.max(1.0)
    }

    /// Where the unit should head: the objective when attacking (or, with no enemy known, one
    /// of the places to search, spread by unit), else home; the scout searches meanwhile.
    fn goal(&self, belief: &GameState, unit: UnitId, pos: TilePos) -> Option<TilePos> {
        if let Some(g) = self.relic_goal(belief, unit, pos) {
            return Some(g);
        }
        let search = || {
            let n = self.plan.explore.len();
            (n > 0).then(|| self.plan.explore[unit.0 as usize % n])
        };
        match self.plan.posture {
            Posture::Attack => self.plan.objective.or_else(search),
            Posture::Defend => {
                let home = self.plan.home?;
                (belief.map.manhattan(pos, home) > HOME_RADIUS).then_some(home)
            }
            Posture::Build => {
                if self.plan.objective.is_none() && self.is_scout(belief, unit) {
                    return search();
                }
                let home = self.plan.home?;
                (belief.map.manhattan(pos, home) > HOME_RADIUS).then_some(home)
            }
        }
    }

    /// A Monk's own errand: a carried relic goes to the nearest own working Church with room
    /// (home if none); otherwise the nearest relic lying on the map. A relic in a Church pays
    /// gold every turn (REQUIREMENTS.md §10.2).
    fn relic_goal(&self, belief: &GameState, unit: UnitId, pos: TilePos) -> Option<TilePos> {
        let u = belief.units.get(&unit)?;
        if self.data.units[&u.kind].heal_amount == 0 {
            return None;
        }
        if u.carried_relic {
            return belief
                .buildings
                .values()
                .filter(|b| {
                    b.owner == self.player
                        && b.kind == BuildingKind::Church
                        && b.is_working()
                        && !b.has_relic
                })
                .map(|b| b.pos)
                .min_by_key(|p| (belief.map.manhattan(*p, pos), *p))
                .or(self.plan.home);
        }
        belief
            .map
            .relics
            .iter()
            .copied()
            .min_by_key(|p| (belief.map.manhattan(*p, pos), *p))
    }

    /// (move, action) candidates, each a list of 1–2 commands, cheap-tested and capped.
    fn candidates(
        &self,
        belief: &GameState,
        unit: UnitId,
        pos: TilePos,
        goal: Option<&DistanceField>,
    ) -> Vec<Vec<Command>> {
        let u = &belief.units[&unit];
        let rec = &self.data.units[&u.kind];
        let def = rec.defense_stat;
        let reach_slack = u32::from(rec.attack_range) + 1;
        let paths = if u.has_moved {
            Default::default()
        } else {
            reachable_paths(belief, self.data, unit)
        };

        // End tiles: here, the best for progress, and those next to things to act on.
        let mut tiles: Vec<TilePos> = vec![pos];
        let mut by_progress: Vec<(f32, TilePos)> = paths
            .keys()
            .map(|t| {
                let p = goal.map_or(0.0, |g| progress(g, pos, *t));
                (p - self.threat.risk(*t, def) * 3.0, *t)
            })
            .collect();
        by_progress.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        tiles.extend(
            by_progress
                .iter()
                .take(usize::from(self.search.simulate_top))
                .map(|(_, t)| *t),
        );
        let points: Vec<TilePos> = self.points_of_interest(belief, unit);
        for t in paths.keys() {
            if points
                .iter()
                .any(|p| belief.map.manhattan(*p, *t) <= reach_slack)
            {
                tiles.push(*t);
            }
        }
        tiles.sort();
        tiles.dedup();

        let mut out: Vec<(f32, Vec<Command>)> = Vec::new();
        // Hero powers, where the hero stands: a power ends the hero's turn (it acts and loses
        // its move points), so it competes with moving and fighting.
        if !u.has_acted && hero_civ(self.data, &u.kind).is_some() {
            for (i, r) in hero_powers(belief, self.data, unit) {
                if r.is_ok() {
                    out.push((
                        1.0,
                        vec![Command::ActivateHeroPower {
                            hero_id: unit,
                            power_index: i,
                        }],
                    ));
                }
            }
        }
        for t in tiles {
            let mv = (t != pos).then(|| Command::MoveUnit {
                unit_id: unit,
                path: paths[&t].clone(),
            });
            let actions = self.actions_at(belief, unit, t, reach_slack);
            // Pre-score: safer tiles and more to do first.
            let pre = -self.threat.risk(t, def) + actions.len() as f32 * 0.1;
            if let Some(m) = &mv {
                out.push((pre, vec![m.clone()]));
            }
            for a in actions {
                let mut cmds: Vec<Command> = mv.iter().cloned().collect();
                cmds.push(a);
                out.push((pre + 1.0, cmds));
            }
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        out.truncate(usize::from(self.search.simulate_top) * 4);
        out.into_iter().map(|(_, c)| c).collect()
    }

    /// Tiles with something on them the unit could act on: enemies, wounded friends for a
    /// healer, relics and own Churches for a relic carrier.
    fn points_of_interest(&self, belief: &GameState, unit: UnitId) -> Vec<TilePos> {
        let u = &belief.units[&unit];
        let rec = &self.data.units[&u.kind];
        let mut pts = Vec::new();
        let enemy = |o: PlayerId| !belief.are_friendly(o, self.player);
        for o in belief.units.values() {
            let Some(p) = o.pos else { continue };
            if enemy(o.owner) || (rec.heal_amount > 0 && o.owner == self.player && o.hp < 100) {
                pts.push(p);
            }
        }
        for b in belief.buildings.values().filter(|b| enemy(b.owner)) {
            pts.push(b.pos);
        }
        if rec.heal_amount > 0 {
            pts.extend(belief.map.relics.iter().copied());
            pts.extend(
                belief
                    .buildings
                    .values()
                    .filter(|b| b.owner == self.player && b.kind == BuildingKind::Church)
                    .map(|b| b.pos),
            );
        }
        pts
    }

    /// Actions the unit might take from `tile`; the simulation tells which are allowed.
    fn actions_at(
        &self,
        belief: &GameState,
        unit: UnitId,
        tile: TilePos,
        slack: u32,
    ) -> Vec<Command> {
        let u = &belief.units[&unit];
        let rec = &self.data.units[&u.kind];
        let enemy = |o: PlayerId| !belief.are_friendly(o, self.player);
        let mut out = Vec::new();
        if u.has_acted {
            return out;
        }
        if rec.attack_stat > 0 || rec.is_hero {
            for o in belief.units.values() {
                if enemy(o.owner)
                    && o.pos
                        .is_some_and(|p| belief.map.manhattan(p, tile) <= slack)
                {
                    out.push(Command::Attack {
                        attacker_id: unit,
                        target: AttackTarget::Unit(o.id),
                    });
                }
            }
            for b in belief.buildings.values() {
                if enemy(b.owner) && belief.map.manhattan(b.pos, tile) <= slack + 1 {
                    out.push(Command::Attack {
                        attacker_id: unit,
                        target: AttackTarget::Building(b.id),
                    });
                }
            }
        }
        if hero_converts(belief, u) {
            for o in belief.units.values() {
                if enemy(o.owner) && o.pos.is_some_and(|p| belief.map.manhattan(p, tile) <= 1) {
                    out.push(Command::Convert {
                        monk_id: unit,
                        target_id: o.id,
                    });
                }
            }
        }
        if rec.heal_amount > 0 {
            for o in belief.units.values() {
                let Some(p) = o.pos else { continue };
                if o.owner == self.player
                    && o.hp < 100
                    && o.id != unit
                    && belief.map.manhattan(p, tile) <= 1
                {
                    out.push(Command::Heal {
                        healer_id: unit,
                        target_id: o.id,
                    });
                }
                if enemy(o.owner) && belief.map.manhattan(p, tile) <= 2 {
                    out.push(Command::Convert {
                        monk_id: unit,
                        target_id: o.id,
                    });
                }
            }
            if belief.map.relics.contains(&tile) {
                out.push(Command::CaptureRelic {
                    monk_id: unit,
                    from: RelicSource::Tile,
                });
            }
            if let Some(b) = belief.building_at(tile)
                && b.owner == self.player
                && b.kind == BuildingKind::Church
            {
                out.push(Command::DonateRelic {
                    monk_id: unit,
                    church_id: b.id,
                });
            }
        }
        out
    }
}

/// Move points of progress toward the goal from `from` to `to`.
fn progress(goal: &DistanceField, from: TilePos, to: TilePos) -> f32 {
    let (a, b) = (goal.at(from), goal.at(to));
    if a == UNREACHABLE || b == UNREACHABLE {
        return 0.0;
    }
    (i64::from(a) - i64::from(b)) as f32
}

/// The target of an attack and its worth in hundreds, for the kill bonus.
fn attack_target_worth(
    belief: &GameState,
    data: &GameData,
    cmd: &Command,
) -> Option<(AttackTarget, f32)> {
    let Command::Attack { target, .. } = cmd else {
        return None;
    };
    let worth = match target {
        AttackTarget::Unit(id) => unit_value(belief, data, belief.units.get(id)?),
        AttackTarget::Building(id) => {
            super::values::building_value(data, belief.buildings.get(id)?)
        }
    };
    Some((*target, worth / 100.0))
}

fn target_alive(belief: &GameState, target: AttackTarget) -> bool {
    match target {
        AttackTarget::Unit(id) => belief.units.contains_key(&id),
        AttackTarget::Building(id) => belief.buildings.get(&id).is_some_and(|b| b.hp > 0),
    }
}

/// The shot for an own Tower, Castle or Town Center (building attacks option): the target losing
/// the most worth, a kill counting its whole remaining worth twice.
pub fn building_fire(belief: &GameState, data: &GameData, building: BuildingId) -> Option<Command> {
    building_attack_targets(belief, data, building)
        .into_iter()
        .map(|t| {
            let s = resolve_building_strike(belief, data, building, t);
            let u = &belief.units[&t];
            let worth = unit_value(belief, data, u);
            let gain = if s.target_killed {
                2.0 * worth
            } else {
                worth * (s.target_hp - s.target_new_hp) as f32 / u.hp.max(1) as f32
            };
            (gain, t)
        })
        .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
        .map(|(_, t)| Command::BuildingAttack {
            building_id: building,
            target_id: t,
        })
}
