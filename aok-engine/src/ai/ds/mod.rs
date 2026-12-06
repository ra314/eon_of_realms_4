//! The original DS AI (Attila, Ave and Turtle at Easy/Medium/Hard), ported from the ROM.
//! The decompiled logic and data are written up in `Design Docs/ROM Findings/AI.md`.
//!
//! One turn follows the ROM's `AIManager` state machine (`FUN_02170dec`): the InfoManager's
//! maps, Market trades and the strategy rules, the age-up and the resource-tree picks
//! (`AIResourceManager`), the TacticalManager's projects (`FUN_0214851c`: villagers to BUILD
//! and REPAIR projects, the attack decision, Monks to relics, free villagers to resources),
//! then training. Like the ROM's AI it reads the whole state; it checks exploration only where
//! the ROM does (relics, flags, resource sites).

mod data;
mod economy;
mod info;
mod sites;
mod tactics;

use crate::command::Command;
use crate::data::building::BuildingKind;
use crate::data::map::{ResourceTileKind, TilePos};
use crate::data::unit::{Ability, UnitCategory};
use crate::data::{GameData, ResourceCost};
use crate::modifier::cost::{CostKind, effective_cost, repair_cost};
use crate::mutation::{apply_command, validate_command};
use crate::prng::PrngState;
use crate::script::{ProjectKind, unit_project};
use crate::state::{
    AiPersonality, AttackTarget, BuildingId, Difficulty, GameState, PlayerId, UnitId,
};
use crate::systems::building::site_valid;
use crate::systems::movement::reachable_paths;
use economy::{Ctx, Economy, Job, Leaf, Project, Tree};
use info::{Info, explored, steps};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Trades and research at the start of a turn, at most (a guard against loops).
const MAX_START_COMMANDS: u32 = 12;
/// A villager project whose villager made no progress for this many rounds is dropped (a guard
/// of this port: the ROM keeps retrying).
const MAX_STALE: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Start,
    Units,
    Production,
    Done,
}

pub struct DsAi {
    player: PlayerId,
    match_id: u64,
    pers: data::Personality,
    favourite: Option<data::Tag>,
    prng: PrngState,
    eco: Economy,
    round: Option<u32>,
    phase: Phase,
    start_commands: u32,
    picks: Vec<Leaf>,
    info: Option<Info>,
    reserve: Option<ResourceCost>,
    /// The CAPTURE_RELIC project: a Monk and the relic it goes for (at most one at a time).
    relic: Option<(UnitId, TilePos)>,
    queue: VecDeque<UnitId>,
    follow_up: VecDeque<Command>,
    used: BTreeSet<BuildingId>,
    aged: bool,
    /// A campaign mission (world +0xf0 == 1).
    mission: bool,
    /// The enemies the AI knows of this turn (`FUN_0216d00c`, TacticalManager +0xa4).
    known: Vec<AttackTarget>,
    /// This turn's plan of each of the seat's script projects, by index.
    projects: BTreeMap<usize, tactics::ProjectPlan>,
    /// Up to five places enemies were seen (TacticalManager +0xfc, `FUN_0214b0c4`).
    sightings: Vec<TilePos>,
    /// Sites the AI chose for script build projects whose own site was not usable.
    script_sites: BTreeMap<usize, TilePos>,
    /// The five battle groups (TacticalManager +0xb8..+0xc8) ...
    groups: [Vec<UnitId>; 5],
    /// ... the enemy building each of groups 1–4 is set on (+0x110, `FUN_02145ecc`) ...
    group_targets: [Option<BuildingId>; 5],
    /// ... the group that attacks (+0xfa) ...
    attack_group: Option<usize>,
    /// ... the home group (+0xcc), filled afresh each turn ...
    home_group: Vec<UnitId>,
    /// ... this turn's plan of each: groups 0–4, then home ...
    group_plans: Vec<tactics::ProjectPlan>,
    /// ... and the enemy buildings already offered to the groups.
    seen_buildings: BTreeSet<BuildingId>,
}

impl DsAi {
    /// `None` for personalities that are not DS ports.
    pub fn new(
        player: PlayerId,
        match_id: u64,
        personality: AiPersonality,
        difficulty: Difficulty,
    ) -> Option<Self> {
        let mut pers = data::personality(personality, difficulty)?;
        let mut prng = PrngState::from_seed(seed(match_id, 0, player) ^ 0xD5);
        // The favourite class: one of INF/RGD/CAV/SIEGE at 1/5 each, or none (`FUN_0216f2cc`).
        let r = prng.pick_one(5) as usize;
        let favourite_slot = (r != 4).then_some(r + 5);
        if let Some(s) = favourite_slot {
            pers.likes[s] += 1;
        }
        Some(Self {
            player,
            match_id,
            pers,
            favourite: economy::favourite_tag(favourite_slot),
            prng,
            eco: Economy::default(),
            round: None,
            phase: Phase::Done,
            start_commands: 0,
            picks: Vec::new(),
            info: None,
            reserve: None,
            relic: None,
            queue: VecDeque::new(),
            follow_up: VecDeque::new(),
            used: BTreeSet::new(),
            aged: false,
            mission: false,
            known: Vec::new(),
            projects: BTreeMap::new(),
            sightings: Vec::new(),
            script_sites: BTreeMap::new(),
            groups: Default::default(),
            group_targets: [None; 5],
            attack_group: None,
            home_group: Vec::new(),
            group_plans: Vec::new(),
            seen_buildings: BTreeSet::new(),
        })
    }

    pub fn next_command(&mut self, state: &GameState, data: &GameData) -> Command {
        if state.active_player != self.player || state.outcome.is_some() {
            return Command::EndTurn;
        }
        if self.round != Some(state.round_number) {
            self.start_turn(state, data);
        }
        loop {
            if let Some(cmd) = self.follow_up.pop_front() {
                if validate_command(state, data, &cmd).is_ok() {
                    return cmd;
                }
                continue;
            }
            match self.phase {
                Phase::Start => {
                    self.start_commands += 1;
                    if self.start_commands <= MAX_START_COMMANDS
                        && let Some(cmd) = self.start_command(state, data)
                    {
                        return cmd;
                    }
                    self.phase = Phase::Units;
                    self.queue = unit_order(state, data, self.player);
                }
                Phase::Units => {
                    let Some(unit) = self.queue.pop_front() else {
                        self.phase = Phase::Production;
                        continue;
                    };
                    let Some(u) = state.units.get(&unit).filter(|u| u.owner == self.player) else {
                        continue;
                    };
                    let rec = &data.units[&u.kind];
                    let cmds = if let Some(cmds) = self.script_commands(state, data, unit) {
                        cmds
                    } else if rec.abilities.contains(Ability::Build) {
                        self.villager_commands(state, data, unit)
                    } else if rec.category == UnitCategory::Monk
                        && let Some(cmds) = self.relic_commands(state, data, unit)
                    {
                        cmds
                    } else {
                        self.group_commands(state, data, unit)
                    };
                    self.follow_up.extend(cmds);
                }
                Phase::Production => {
                    if let Some(cmd) = self.production_command(state, data) {
                        return cmd;
                    }
                    self.phase = Phase::Done;
                }
                Phase::Done => return Command::EndTurn,
            }
        }
    }

    fn start_turn(&mut self, state: &GameState, data: &GameData) {
        self.round = Some(state.round_number);
        self.prng = PrngState::from_seed(seed(self.match_id, state.round_number, self.player));
        self.phase = Phase::Start;
        self.start_commands = 0;
        self.follow_up.clear();
        self.used.clear();
        self.aged = false;
        let me = self.player;
        // InfoManager (`FUN_02161908`).
        let info = Info::new(state, data);
        self.prune_projects(state);
        self.mission = state.config.mission.is_some();
        self.known = known_enemies(state, me, !self.pers.hard_flag);
        self.note_sighting(state);
        // Strategy (`FUN_0214d210`) and the resource tree (`FUN_021564c8`).
        let ctx = Ctx::new(state, data, me);
        let mut tree = Tree::new(&ctx, &self.pers, self.favourite);
        let mut reserve = economy::age_reserve(state, data, me);
        economy::strategy(
            state,
            data,
            &ctx,
            &self.pers,
            &mut tree,
            &mut self.eco,
            &mut reserve,
            &mut self.prng,
        );
        self.picks = economy::pick_leaves(
            state,
            data,
            &ctx,
            &self.pers,
            self.favourite,
            &mut tree,
            &mut self.eco,
            reserve,
            &mut self.prng,
        );
        self.reserve = reserve;
        // A picked building becomes a BUILD project (`FUN_02151970`).
        for leaf in &self.picks {
            if let Leaf::Build(kind) = leaf {
                self.eco.projects.push(Project::new(
                    Job::Build {
                        kind: *kind,
                        site: None,
                    },
                    None,
                ));
            }
        }
        // TacticalManager (`FUN_0214851c`), states 1–5.
        let mut free = self.free_villagers(state, data);
        self.assign_projects(state, data, &info, &mut free);
        self.projects.clear();
        for (i, p) in state.mission.script.projects.iter().enumerate() {
            if p.seat == me
                && !p.done
                && !p.members.is_empty()
                && !matches!(p.kind, ProjectKind::Build { .. })
            {
                let plan = tactics::project_plan(
                    state,
                    data,
                    &info,
                    me,
                    &self.pers,
                    p,
                    &self.known,
                    &mut self.prng,
                );
                self.projects.insert(i, plan);
            }
        }
        self.relic_project(state, data);
        self.assign_groups(state, data, &info);
        self.repair_projects(state, data, &mut free);
        self.free_villager_projects(state, data, &info, &free);
        self.info = Some(info);
    }

    /// Projects whose work is done or whose target is gone end; a dead villager leaves its
    /// project open for another.
    fn prune_projects(&mut self, state: &GameState) {
        let me = self.player;
        self.eco.projects.retain_mut(|p| {
            if p.unit.is_some_and(|v| !state.units.contains_key(&v)) {
                p.unit = None;
            }
            p.stale += 1;
            if p.stale > MAX_STALE {
                return false;
            }
            match p.job {
                Job::Build { kind, site } => {
                    !(matches!(kind, BuildingKind::TownCenter | BuildingKind::Mill)
                        && site.is_some_and(|s| state.building_at(s).is_some()))
                }
                Job::Repair(b) => state
                    .buildings
                    .get(&b)
                    .is_some_and(|b| b.owner == me && (!b.is_complete || b.hp < 100)),
                Job::Move(dest) => {
                    p.unit.is_some_and(|v| state.units[&v].pos != Some(dest))
                        && state.building_at(dest).is_none()
                }
            }
        });
        if self.relic.is_some_and(|(m, r)| {
            !state.units.contains_key(&m)
                || state.units[&m].carried_relic
                || !state.map.relics.contains(&r)
        }) {
            self.relic = None;
        }
    }

    /// Own villagers in no project, in unit order (tactical state 0, list +0x1c0).
    fn free_villagers(&self, state: &GameState, data: &GameData) -> Vec<UnitId> {
        state
            .units
            .values()
            .filter(|u| u.owner == self.player && u.pos.is_some())
            .filter(|u| data.units[&u.kind].abilities.contains(Ability::Build))
            .filter(|u| !self.eco.in_project(u.id))
            .filter(|u| !in_script_project(state, self.player, u.id))
            .map(|u| u.id)
            .collect()
    }

    /// Tactical state 1: a BUILD or REPAIR project without a villager gets the free villager
    /// nearest its site; a BUILD project without a site first chooses one from the first free
    /// villager, and a Mill or Mine project that still has none takes the first free villager.
    fn assign_projects(
        &mut self,
        state: &GameState,
        data: &GameData,
        info: &Info,
        free: &mut Vec<UnitId>,
    ) {
        let me = self.player;
        for i in 0..self.eco.projects.len() {
            if free.is_empty() {
                break;
            }
            if self.eco.projects[i].unit.is_some() {
                continue;
            }
            let target = match self.eco.projects[i].job {
                Job::Build { kind, site } => {
                    let site = site.or_else(|| {
                        sites::choose_site(
                            state,
                            data,
                            info,
                            &self.pers,
                            me,
                            kind,
                            free[0],
                            &self.eco,
                            Some(i),
                        )
                    });
                    self.eco.projects[i].job = Job::Build { kind, site };
                    match site {
                        Some(s) => s,
                        None if matches!(kind, BuildingKind::Mill | BuildingKind::Mine) => {
                            self.eco.projects[i].unit = Some(free.remove(0));
                            continue;
                        }
                        None => continue,
                    }
                }
                Job::Repair(b) => match state.buildings.get(&b) {
                    Some(b) => b.pos,
                    None => continue,
                },
                Job::Move(_) => continue,
            };
            let j = (0..free.len())
                .min_by_key(|j| {
                    let p = state.units[&free[*j]].pos.expect("on the map");
                    (state.map.manhattan(p, target), *j)
                })
                .expect("not empty");
            self.eco.projects[i].unit = Some(free.remove(j));
        }
    }

    /// Tactical state 4 (`FUN_0214a9d4`): a damaged own building the player can pay to
    /// repair, or an unfinished one, gets a REPAIR project and the nearest free villager with a
    /// path to it.
    fn repair_projects(&mut self, state: &GameState, data: &GameData, free: &mut Vec<UnitId>) {
        let me = self.player;
        let p = state.player(me);
        for b in state.buildings.values().filter(|b| b.owner == me) {
            if b.is_complete {
                let cost = repair_cost(state, data, me, b.id);
                if b.hp > 99 || p.food < cost.food || p.gold < cost.gold {
                    continue;
                }
            }
            if self.eco.projects.iter().any(|p| p.job == Job::Repair(b.id)) {
                continue;
            }
            let best = (0..free.len())
                .filter(|j| steps(state, data, free[*j], b.pos, 64).is_some())
                .min_by_key(|j| {
                    let v = state.units[&free[*j]].pos.expect("on the map");
                    (state.map.manhattan(v, b.pos), *j)
                });
            if let Some(j) = best {
                let v = free.remove(j);
                self.eco
                    .projects
                    .push(Project::new(Job::Repair(b.id), Some(v)));
            }
        }
    }

    /// Tactical state 5: each free villager builds a Mill or Mine on the resource it stands
    /// on; else a Farm on the first safe tile it reaches; else heads for the nearest resource
    /// or pickup within 10 tiles, building there if it gets there this turn.
    fn free_villager_projects(
        &mut self,
        state: &GameState,
        data: &GameData,
        info: &Info,
        free: &[UnitId],
    ) {
        let me = self.player;
        let can_pay = |kind: BuildingKind| {
            let c = effective_cost(state, data, me, &CostKind::Build(kind));
            let p = state.player(me);
            p.food >= c.food && p.gold >= c.gold
        };
        let saving_ok = economy::affordable(state, me, self.reserve);
        let resource_building = |t: TilePos| {
            if state.map.mill_flag_tiles.contains_key(&t) {
                return Some(BuildingKind::Mill);
            }
            match state.map.resource_tiles.get(&t) {
                Some(ResourceTileKind::Wheat) => Some(BuildingKind::Mill),
                Some(ResourceTileKind::GoldDeposit) => Some(BuildingKind::Mine),
                _ => None,
            }
        };
        for &v in free {
            let pos = state.units[&v].pos.expect("on the map");
            if let Some(kind) = resource_building(pos) {
                if saving_ok && can_pay(kind) {
                    let job = Job::Build {
                        kind,
                        site: Some(pos),
                    };
                    self.eco.projects.push(Project::new(job, Some(v)));
                }
                continue;
            }
            let reach: Vec<TilePos> = {
                let mut tiles: Vec<(usize, TilePos)> = reachable_paths(state, data, v)
                    .into_iter()
                    .map(|(t, p)| (p.len(), t))
                    .collect();
                tiles.push((0, pos));
                tiles.sort();
                tiles.into_iter().map(|(_, t)| t).collect()
            };
            let farm = reach.iter().copied().find(|t| {
                !info.dangerous(state, data, v, *t)
                    && site_valid(state, data, me, BuildingKind::Farm, *t, Some(v)).is_ok()
                    && !self.eco.build_at(*t, None)
            });
            if let Some(t) = farm {
                let job = Job::Build {
                    kind: BuildingKind::Farm,
                    site: Some(t),
                };
                self.eco.projects.push(Project::new(job, Some(v)));
                continue;
            }
            // `FUN_020cd98c`: the nearest gold, wheat, Mill flag, coin, goat or ruin with
            // nothing on it, by path, within 10 tiles; a Mill flag wins outright.
            let placeables = state
                .map
                .resource_tiles
                .iter()
                .filter(|(_, k)| {
                    matches!(k, ResourceTileKind::Wheat | ResourceTileKind::GoldDeposit)
                })
                .map(|(t, _)| *t)
                .chain(state.map.mill_flag_tiles.keys().copied())
                .chain(state.map.pickups.keys().copied())
                .chain(state.map.ruins.iter().copied());
            let mut best: Option<(u32, TilePos)> = None;
            for t in placeables {
                if state.building_at(t).is_some() || state.unit_at(t).is_some() {
                    continue;
                }
                if state.map.manhattan(pos, t) >= 11 {
                    continue;
                }
                let Some(s) = steps(state, data, v, t, 50) else {
                    continue;
                };
                if state.map.mill_flag_tiles.contains_key(&t) {
                    best = Some((0, t));
                    break;
                }
                if best.is_none_or(|(b, _)| s < b) {
                    best = Some((s, t));
                }
            }
            let Some((_, t)) = best else { continue };
            let job = match resource_building(t) {
                Some(kind) if reach.contains(&t) && can_pay(kind) && saving_ok => Job::Build {
                    kind,
                    site: Some(t),
                },
                _ => Job::Move(t),
            };
            self.eco.projects.push(Project::new(job, Some(v)));
        }
    }

    /// Tactical state 3: while no CAPTURE_RELIC project exists, a Monk goes for the nearest
    /// relic within 40 steps (explored ones only, but Hard knows them all).
    fn relic_project(&mut self, state: &GameState, data: &GameData) {
        if self.relic.is_some() {
            return;
        }
        let me = self.player;
        let monks = state
            .units
            .values()
            .filter(|u| u.owner == me && u.pos.is_some() && !u.carried_relic)
            .filter(|u| data.units[&u.kind].category == UnitCategory::Monk);
        let mut best: Option<(u32, UnitId, TilePos)> = None;
        for m in monks {
            for &r in &state.map.relics {
                if !self.pers.hard_flag && !explored(state, me, r) {
                    continue;
                }
                if let Some(s) = steps(state, data, m.id, r, 40)
                    && best.is_none_or(|(b, _, _)| s < b)
                {
                    best = Some((s, m.id, r));
                }
            }
        }
        self.relic = best.map(|(_, m, r)| (m, r));
    }

    /// The CAPTURE_RELIC project's Monk, and (tactical state 0) any Monk carrying a relic,
    /// which takes it to an own Church.
    fn relic_commands(
        &mut self,
        state: &GameState,
        data: &GameData,
        unit: UnitId,
    ) -> Option<Vec<Command>> {
        let u = &state.units[&unit];
        if u.has_acted || u.is_newly_trained {
            return None;
        }
        if u.carried_relic {
            return tactics::carry_relic(state, data, unit);
        }
        let (m, r) = self.relic?;
        (m == unit).then(|| tactics::fetch_relic(state, data, unit, r))
    }

    /// Trades, the age-up and the picked research, one at a time.
    fn start_command(&mut self, state: &GameState, data: &GameData) -> Option<Command> {
        let me = self.player;
        if let Some(cmd) = economy::trade_command(state, data, me) {
            return Some(cmd);
        }
        if !self.aged
            && let Some(reserve) = economy::age_reserve(state, data, me)
        {
            let cmd = Command::BeginAgeAdvance;
            if validate_command(state, data, &cmd).is_ok() {
                self.aged = true;
                return Some(cmd);
            }
            if let Some(trade) = economy::top_up_command(state, data, me, reserve) {
                return Some(trade);
            }
            self.aged = true;
        }
        let i = self
            .picks
            .iter()
            .position(|l| matches!(l, Leaf::Research(_)))?;
        let Leaf::Research(r) = self.picks.remove(i) else {
            unreachable!()
        };
        economy::research_command(state, data, me, r)
            .filter(|c| validate_command(state, data, c).is_ok())
            .or_else(|| self.start_command(state, data))
    }

    /// Training for the picked Train, Hire and Hero leaves, each at a building not used yet.
    fn production_command(&mut self, state: &GameState, data: &GameData) -> Option<Command> {
        let me = self.player;
        while let Some(i) = self
            .picks
            .iter()
            .position(|l| matches!(l, Leaf::Train(_) | Leaf::Hire | Leaf::Hero))
        {
            let leaf = self.picks.remove(i);
            // `FUN_02150360`: no heroes in a campaign mission.
            if leaf == Leaf::Hero && self.mission {
                continue;
            }
            let found = match leaf {
                Leaf::Train(line) => {
                    economy::train_site(state, data, me, &economy::line_kinds(line), &self.used)
                }
                Leaf::Hire | Leaf::Hero => {
                    let want = if leaf == Leaf::Hire {
                        BuildingKind::Market
                    } else {
                        BuildingKind::Church
                    };
                    state
                        .buildings
                        .values()
                        .filter(|b| {
                            b.owner == me
                                && b.kind == want
                                && b.is_complete
                                && !self.used.contains(&b.id)
                        })
                        .find_map(|b| {
                            crate::systems::building::training_offer(state, data, b)
                                .into_iter()
                                .find(|k| leaf == Leaf::Hire || data.units[k].is_hero)
                                .map(|k| (b.id, k))
                        })
                }
                _ => None,
            };
            if let Some((building_id, kind)) = found {
                let cmd = Command::TrainUnit { building_id, kind };
                if validate_command(state, data, &cmd).is_ok() {
                    self.used.insert(building_id);
                    return Some(cmd);
                }
            }
        }
        None
    }

    /// A unit in one of the seat's script projects acts for it (ROM Findings/AI.md §9): the
    /// builder of a build project builds; a member of a move or battle project fights its way
    /// to the project's goal (`BattleProject::UnitUpdate`), of a guard project guards
    /// (`InterceptUpdate`); with no enemy known, it explores. `None` for any other unit.
    fn script_commands(
        &mut self,
        state: &GameState,
        data: &GameData,
        unit: UnitId,
    ) -> Option<Vec<Command>> {
        let me = self.player;
        let projects = &state.mission.script.projects;
        if let Some((i, (kind, site))) =
            projects
                .iter()
                .enumerate()
                .find_map(|(i, p)| match &p.kind {
                    ProjectKind::Build {
                        builder,
                        kind,
                        site,
                    } if p.seat == me && !p.done && *builder == unit => Some((i, (*kind, *site))),
                    _ => None,
                })
        {
            return Some(self.script_build_commands(state, data, i, unit, kind, site));
        }
        let i = unit_project(state, unit).filter(|i| projects[*i].seat == me)?;
        let plan = self.projects.get(&i)?;
        let guard = matches!(projects[i].kind, ProjectKind::Protect { .. });
        let mut prng = self.prng;
        let cmds = self.member_commands(
            state,
            data,
            unit,
            plan,
            &projects[i].members,
            None,
            guard,
            &mut prng,
        );
        self.prng = prng;
        Some(cmds)
    }

    /// A member of a project (a script's or one of the groups) acts: it explores when the side
    /// knows no enemy; a guard project's member guards (`InterceptUpdate`); any other heads for
    /// the project's goal and fights (`BattleProject::UnitUpdate`, `AttackMode`).
    #[allow(clippy::too_many_arguments)]
    fn member_commands(
        &self,
        state: &GameState,
        data: &GameData,
        unit: UnitId,
        plan: &tactics::ProjectPlan,
        members: &[UnitId],
        target: Option<BuildingId>,
        guard: bool,
        prng: &mut PrngState,
    ) -> Vec<Command> {
        let info = self.info.as_ref().expect("made at turn start");
        let squad = tactics::Squad {
            known: &self.known,
            priority: &plan.priority,
            members: members.len(),
            mission: self.mission,
        };
        if plan.explore {
            return tactics::explore_commands(
                state,
                data,
                unit,
                plan.plan.mode,
                &self.sightings,
                self.pers.site_flag,
                &squad,
            );
        }
        if guard {
            return tactics::guard_commands(state, data, info, unit, plan, &squad, prng);
        }
        let destination = plan.move_to.or_else(|| {
            tactics::project_destination(
                state,
                data,
                self.player,
                &self.pers,
                members,
                &plan.priority,
                &self.known,
                target,
                plan.plan.mode,
                self.mission,
            )
        });
        let step = tactics::Plan {
            mode: plan.plan.mode,
            destination,
            gather: None,
            home: plan.plan.home,
        };
        tactics::unit_commands(state, data, info, unit, &step, &squad, prng)
    }

    /// A military unit or Monk acts for its group; one in no group waits.
    fn group_commands(&mut self, state: &GameState, data: &GameData, unit: UnitId) -> Vec<Command> {
        let Some(g) = (0..5)
            .find(|g| self.groups[*g].contains(&unit))
            .or_else(|| self.home_group.contains(&unit).then_some(5))
        else {
            return Vec::new();
        };
        let Some(plan) = self.group_plans.get(g) else {
            return Vec::new();
        };
        let (members, target) = if g == 5 {
            (&self.home_group, None)
        } else {
            (&self.groups[g], self.group_targets[g])
        };
        let mut prng = self.prng;
        let cmds = self.member_commands(state, data, unit, plan, members, target, false, &mut prng);
        self.prng = prng;
        cmds
    }

    /// TacticalManager state 2 (`FUN_0214851c`): newly seen enemy buildings
    /// go to groups 1–4 as targets; a group with fewer than 4 members of HP > 30, and fewer than
    /// the known enemy units of HP > 30 that are not Villagers, breaks up; the attack decision;
    /// a new attack group (at random, group 0 unless the pick has a target) when there is none or
    /// it has more than 10; then each unit in no project joins the attack group, or the home
    /// group when not attacking or below HP 90.
    fn assign_groups(&mut self, state: &GameState, data: &GameData, info: &Info) {
        let me = self.player;
        // Targets (`FUN_020ee574` on a revealed tile, `FUN_0214621c` on a building seen at Hard).
        for b in state.buildings.values() {
            if state.are_friendly(b.owner, me) || self.seen_buildings.contains(&b.id) {
                continue;
            }
            if self.pers.hard_flag || crate::systems::visible_to(state, me, b.pos) {
                self.seen_buildings.insert(b.id);
                self.offer_target(state, b.id);
            }
        }
        for t in &mut self.group_targets {
            if t.is_some_and(|b| {
                state
                    .buildings
                    .get(&b)
                    .is_none_or(|b| state.are_friendly(b.owner, me))
            }) {
                *t = None;
            }
        }
        // A unit taken by a script order, dead or converted leaves its group.
        let taken = |u: &UnitId| {
            state.units.get(u).is_none_or(|x| x.owner != me || x.pos.is_none())
                || in_script_project(state, me, *u)
        };
        for g in &mut self.groups {
            g.retain(|u| !taken(u));
        }
        self.home_group.clear();
        let enemies = self
            .known
            .iter()
            .filter(|t| match t {
                AttackTarget::Unit(id) => state.units.get(id).is_some_and(|u| {
                    u.hp > 30 && !data.units[&u.kind].abilities.contains(Ability::Build)
                }),
                AttackTarget::Building(_) => false,
            })
            .count();
        let mut broke_up = false;
        for g in 0..5 {
            let fit = self.groups[g]
                .iter()
                .filter(|u| state.units[u].hp > 30)
                .count();
            if fit < 4 && fit < enemies {
                self.groups[g].clear();
                if self.attack_group == Some(g) {
                    self.attack_group = None;
                    broke_up = true;
                }
            }
        }
        let grouped: BTreeSet<UnitId> = self.groups.iter().flatten().copied().collect();
        let in_project =
            |u: UnitId| grouped.contains(&u) || in_script_project(state, me, u);
        let attack = tactics::attack_decision(
            state,
            data,
            me,
            &self.pers,
            self.mission,
            broke_up,
            &in_project,
            &mut self.prng,
        );
        if attack && self.attack_group.is_none_or(|g| self.groups[g].len() > 10) {
            let g = self.prng.pick_one(5) as usize;
            self.attack_group = Some(if self.group_targets[g].is_some() { g } else { 0 });
        }
        let relic_monk = self.relic.map(|(m, _)| m);
        let mut held_monk = false;
        let free: Vec<UnitId> = state
            .units
            .values()
            .filter(|u| u.owner == me && u.pos.is_some() && !u.carried_relic)
            .filter(|u| Some(u.id) != relic_monk && !in_project(u.id))
            .filter(|u| {
                let r = &data.units[&u.kind];
                if r.category == UnitCategory::Monk {
                    // The first free Monk is kept back for relics while fewer than 2
                    // CAPTURE_RELIC projects run.
                    let keep = !held_monk;
                    held_monk = true;
                    !keep
                } else {
                    r.combat_unit && !r.abilities.contains(Ability::Build)
                }
            })
            .map(|u| u.id)
            .collect();
        for u in free {
            match self.attack_group {
                Some(g) if attack && state.units[&u].hp >= 90 => self.groups[g].push(u),
                _ => self.home_group.push(u),
            }
        }
        self.group_plans.clear();
        for g in 0..6 {
            let members = if g == 5 {
                &self.home_group
            } else {
                &self.groups[g]
            };
            let plan = tactics::group_plan(
                state,
                data,
                info,
                me,
                &self.pers,
                members,
                &self.known,
                g == 5,
                &mut self.prng,
            );
            self.group_plans.push(plan);
        }
    }

    /// `FUN_02145ecc`: an enemy building becomes the target of a group among 1–4 that has none
    /// (the last such), unless a group's target is within 6 tiles of it.
    fn offer_target(&mut self, state: &GameState, building: BuildingId) {
        let at = state.buildings[&building].pos;
        let mut free = None;
        for g in 1..5 {
            if let Some(t) = self.group_targets[g] {
                if state
                    .buildings
                    .get(&t)
                    .is_some_and(|b| state.map.manhattan(b.pos, at) < 7)
                {
                    return;
                }
            } else {
                free = Some(g);
            }
        }
        if let Some(g) = free {
            self.group_targets[g] = Some(building);
        }
    }

    /// A script build project (`FUN_020c5f48`, `BuildProject::Update`): its site, or one the AI
    /// chooses when that is no longer usable; the builder walks there and builds when it can
    /// pay. In a campaign mission a builder that cannot get there waits.
    fn script_build_commands(
        &mut self,
        state: &GameState,
        data: &GameData,
        project: usize,
        unit: UnitId,
        kind: BuildingKind,
        site: Option<TilePos>,
    ) -> Vec<Command> {
        let me = self.player;
        let u = &state.units[&unit];
        if u.has_acted || u.is_newly_trained {
            return Vec::new();
        }
        let Some(pos) = u.pos else {
            return Vec::new();
        };
        let info = self.info.as_ref().expect("made at turn start");
        let usable = |t: TilePos| {
            site_valid(state, data, me, kind, t, Some(unit)).is_ok()
                && state.building_at(t).is_none()
                && !info.dangerous(state, data, unit, t)
        };
        let site = self
            .script_sites
            .get(&project)
            .copied()
            .or(site)
            .filter(|t| usable(*t))
            .or_else(|| {
                sites::choose_site(
                    state, data, info, &self.pers, me, kind, unit, &self.eco, None,
                )
            });
        let Some(site) = site else {
            return Vec::new();
        };
        self.script_sites.insert(project, site);
        let build = Command::BuildBuilding {
            builder_id: unit,
            kind,
            pos: site,
        };
        let footprint = state.map.footprint(site, data.buildings[&kind].footprint);
        if footprint.contains(&pos) {
            return if validate_command(state, data, &build).is_ok() {
                vec![build]
            } else {
                Vec::new()
            };
        }
        let paths = reachable_paths(state, data, unit);
        if let Some(path) = footprint.iter().find_map(|t| paths.get(t)) {
            let mv = Command::MoveUnit {
                unit_id: unit,
                path: path.clone(),
            };
            let mut s = state.clone();
            if apply_command(&mut s, data, &mv).is_ok() {
                if validate_command(&s, data, &build).is_ok() {
                    return vec![mv, build];
                }
                return vec![mv];
            }
        }
        tactics::move_toward(state, data, unit, site)
            .into_iter()
            .collect()
    }

    /// `FUN_0214b0c4`: where the first known enemy stands is remembered, unless within 5 tiles
    /// of a place already remembered; up to five, then over a random one.
    fn note_sighting(&mut self, state: &GameState) {
        let Some(p) = self.known.iter().find_map(|t| match t {
            AttackTarget::Unit(id) => state.units.get(id).and_then(|u| u.pos),
            AttackTarget::Building(id) => state.buildings.get(id).map(|b| b.pos),
        }) else {
            return;
        };
        if self
            .sightings
            .iter()
            .any(|s| state.map.manhattan(*s, p) < 6)
        {
            return;
        }
        if self.sightings.len() < 5 {
            self.sightings.push(p);
        } else {
            let i = self.prng.pick_one(5) as usize;
            self.sightings[i] = p;
        }
    }

    /// A villager works its project; one in no project waits.
    fn villager_commands(
        &mut self,
        state: &GameState,
        data: &GameData,
        unit: UnitId,
    ) -> Vec<Command> {
        let u = &state.units[&unit];
        if u.has_acted || u.is_newly_trained || u.pos.is_none() {
            return Vec::new();
        }
        let Some(idx) = self.eco.projects.iter().position(|p| p.unit == Some(unit)) else {
            return Vec::new();
        };
        match self.eco.projects[idx].job {
            Job::Build { kind, site } => self.build_commands(state, data, idx, unit, kind, site),
            Job::Repair(b) => self.repair_commands(state, data, idx, unit, b),
            Job::Move(dest) => {
                let cmd = tactics::move_toward(state, data, unit, dest);
                if cmd.is_some() {
                    self.eco.projects[idx].stale = 0;
                }
                cmd.into_iter().collect()
            }
        }
    }

    /// BuildProject update (`FUN_02159d84`): a site that is unset, no longer placeable, built
    /// on or dangerous is chosen again (none: the project ends); the villager walks there and
    /// builds when it can pay; one that cannot get there gives up.
    fn build_commands(
        &mut self,
        state: &GameState,
        data: &GameData,
        idx: usize,
        unit: UnitId,
        kind: BuildingKind,
        site: Option<TilePos>,
    ) -> Vec<Command> {
        let me = self.player;
        let info = self.info.as_ref().expect("made at turn start");
        let pos = state.units[&unit].pos.expect("checked");
        let usable = |t: TilePos| {
            site_valid(state, data, me, kind, t, Some(unit)).is_ok()
                && state.building_at(t).is_none()
                && !info.dangerous(state, data, unit, t)
        };
        let site = match site.filter(|t| usable(*t)) {
            Some(t) => Some(t),
            None => sites::choose_site(
                state,
                data,
                info,
                &self.pers,
                me,
                kind,
                unit,
                &self.eco,
                Some(idx),
            ),
        };
        let Some(site) = site else {
            self.eco.projects.remove(idx);
            return Vec::new();
        };
        self.eco.projects[idx].job = Job::Build {
            kind,
            site: Some(site),
        };
        let build = Command::BuildBuilding {
            builder_id: unit,
            kind,
            pos: site,
        };
        let footprint = state.map.footprint(site, data.buildings[&kind].footprint);
        if footprint.contains(&pos) {
            if validate_command(state, data, &build).is_ok() {
                self.eco.projects.remove(idx);
                return vec![build];
            }
            // Waiting for the resources.
            return Vec::new();
        }
        let paths = reachable_paths(state, data, unit);
        if let Some(path) = footprint.iter().find_map(|t| paths.get(t)) {
            let mut s = state.clone();
            let mv = Command::MoveUnit {
                unit_id: unit,
                path: path.clone(),
            };
            if apply_command(&mut s, data, &mv).is_ok() {
                self.eco.projects[idx].stale = 0;
                if validate_command(&s, data, &build).is_ok() {
                    self.eco.projects.remove(idx);
                    return vec![mv, build];
                }
                return vec![mv];
            }
        }
        match tactics::move_toward(state, data, unit, site) {
            Some(mv) => {
                self.eco.projects[idx].stale = 0;
                vec![mv]
            }
            // `BuildProject::Update`: in a campaign mission the project waits instead.
            None if self.mission => Vec::new(),
            None => {
                self.eco.projects.remove(idx);
                Vec::new()
            }
        }
    }

    /// RepairProject: onto an unfinished building (it completes at the next turn start), or
    /// next to a damaged one to repair it.
    fn repair_commands(
        &mut self,
        state: &GameState,
        data: &GameData,
        idx: usize,
        unit: UnitId,
        target: BuildingId,
    ) -> Vec<Command> {
        let Some(b) = state.buildings.get(&target) else {
            self.eco.projects.remove(idx);
            return Vec::new();
        };
        let pos = state.units[&unit].pos.expect("checked");
        let footprint = state
            .map
            .footprint(b.pos, data.buildings[&b.kind].footprint);
        let paths = reachable_paths(state, data, unit);
        if !b.is_complete {
            self.eco.projects[idx].stale = 0;
            if footprint.contains(&pos) {
                return Vec::new();
            }
            if let Some(path) = footprint.iter().find_map(|t| paths.get(t)) {
                return vec![Command::MoveUnit {
                    unit_id: unit,
                    path: path.clone(),
                }];
            }
            return tactics::move_toward(state, data, unit, b.pos)
                .into_iter()
                .collect();
        }
        let repair = Command::RepairBuilding {
            builder_id: unit,
            target_id: target,
        };
        if validate_command(state, data, &repair).is_ok() {
            self.eco.projects.remove(idx);
            return vec![repair];
        }
        let mut tiles: Vec<(usize, TilePos)> = paths
            .iter()
            .filter(|(t, _)| footprint.iter().any(|f| state.map.manhattan(**t, *f) == 1))
            .map(|(t, p)| (p.len(), *t))
            .collect();
        tiles.sort();
        for (_, t) in tiles {
            let mv = Command::MoveUnit {
                unit_id: unit,
                path: paths[&t].clone(),
            };
            let mut s = state.clone();
            if apply_command(&mut s, data, &mv).is_ok() {
                self.eco.projects[idx].stale = 0;
                if validate_command(&s, data, &repair).is_ok() {
                    self.eco.projects.remove(idx);
                    return vec![mv, repair];
                }
                return vec![mv];
            }
        }
        let mv = tactics::move_toward(state, data, unit, b.pos);
        if mv.is_some() {
            self.eco.projects[idx].stale = 0;
        }
        mv.into_iter().collect()
    }
}

/// The enemies the AI knows of (`FUN_0216d00c`): every living enemy unit and building; with
/// `fog`, only those in the side's sight (Easy and Medium in a campaign mission; the ROM's
/// Hard sees through fog).
fn known_enemies(state: &GameState, me: PlayerId, fog: bool) -> Vec<AttackTarget> {
    tactics::targets(state, me)
        .into_iter()
        .filter(|t| {
            !fog || match t {
                AttackTarget::Unit(id) => state.units[id]
                    .pos
                    .is_some_and(|p| crate::systems::visible_to(state, me, p)),
                AttackTarget::Building(id) => {
                    crate::systems::visible_to(state, me, state.buildings[id].pos)
                }
            }
        })
        .collect()
}

/// Whether the unit is in one of the seat's script projects, as a member or a builder.
fn in_script_project(state: &GameState, me: PlayerId, unit: UnitId) -> bool {
    state.mission.script.projects.iter().any(|p| {
        p.seat == me
            && !p.done
            && (p.members.contains(&unit)
                || matches!(p.kind, ProjectKind::Build { builder, .. } if builder == unit))
    })
}


/// Heroes, ranged, melee, Monks, then Villagers; units on own buildings first, to free the
/// spawn tiles for training.
fn unit_order(state: &GameState, data: &GameData, player: PlayerId) -> VecDeque<UnitId> {
    let mut units: Vec<(u8, bool, UnitId)> = state
        .units
        .values()
        .filter(|u| u.owner == player && u.pos.is_some())
        .map(|u| {
            let rec = &data.units[&u.kind];
            let class = if rec.is_hero {
                0
            } else if rec.abilities.contains(Ability::Build) {
                4
            } else if rec.heal_amount > 0 {
                3
            } else if rec.attack_range > 1 {
                1
            } else {
                2
            };
            let off_building = u.pos.and_then(|p| state.building_at(p)).is_none();
            (class, off_building, u.id)
        })
        .collect();
    units.sort();
    units.into_iter().map(|(_, _, id)| id).collect()
}

fn seed(match_id: u64, round: u32, player: PlayerId) -> u64 {
    let mut x = match_id ^ (u64::from(round) << 32) ^ (u64::from(player.0) << 8) ^ 0xD5A1;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
