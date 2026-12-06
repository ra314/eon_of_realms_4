//! Running a mission script (`crate::script`): the bytecode, the queued actions, the dialogue the
//! player answers with `Command::ScriptReply`, and what the script forbids. Everything here is a
//! no-op in a match without a script.

use super::mission::end_mission;
use super::random::spawn_ready_unit;
use super::setup::{place_building, place_unit};
use super::world::{add_food, add_gold, kill_unit, refresh_visibility};
use crate::command::{Command, CommandError};
use crate::data::GameData;
use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::events::GameEvent;
use crate::mission::ObjectiveRole;
use crate::script::{
    Action, Arg, Cond, Dialog, FAR, Kind, Op, Prim, ProjectKind, ScriptFile, ScriptProject,
    SeatSwitches, StatOverride, average_hp, count_kind, distance, group_buildings, group_targets,
    group_tiles, group_units, relics_held, script, seat, unit_project,
};
use crate::state::map_state::VisibilityState;
use crate::state::{GameState, PlayerId, UnitId};
use crate::systems::movement::{effective_speed, reachable_paths};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Script runs per `drive` at most: a script that keeps queueing would otherwise never stop.
const MAX_RUNS: u32 = 16;

fn file(state: &GameState) -> Option<Arc<ScriptFile>> {
    script(state.config.mission.as_ref()?.script.as_deref()?)
}

/// Whether this match runs a script.
pub fn has_script(state: &GameState) -> bool {
    state
        .config
        .mission
        .as_ref()
        .is_some_and(|m| m.script.is_some())
}

/// After the start objects are placed: the map's tags and each seat's switches.
pub fn setup_script(state: &mut GameState, data: &GameData) {
    let Some(file) = file(state) else {
        return;
    };
    let rules = state.config.mission.clone().expect("has a script");
    for placed in &file.units_on_buildings {
        let owner = PlayerId(placed.player);
        if owner.index() < state.players.len() {
            place_unit(state, data, owner, placed.kind, placed.tag.pos);
        }
    }
    let placed = file.units_on_buildings.iter().map(|p| &p.tag);
    for t in file.tags.iter().chain(placed) {
        if t.building {
            if let Some(id) = state.building_at(t.pos).map(|b| b.id) {
                state.mission.script.building_tags.insert(id, t.tags);
            }
        } else if let Some(id) = state.unit_at(t.pos).map(|u| u.id) {
            state.mission.script.unit_tags.insert(id, t.tags);
            if let Some(c) = &t.character {
                make_character(state, data, &file, id, c);
            }
        }
    }
    let s = &mut state.mission.script;
    s.created = vec![false; state.players.len()];
    s.seats = (0..state.players.len())
        .map(|i| {
            rules
                .seats
                .get(i)
                .and_then(|r| r.switches.clone())
                .unwrap_or_default()
        })
        .collect();
}

/// The seat's switches; the defaults outside scripts.
pub fn switches(state: &GameState, player: PlayerId) -> SeatSwitches {
    state
        .mission
        .script
        .seats
        .get(player.index())
        .cloned()
        .unwrap_or_default()
}

/// A dialogue is waiting for the player: the match stops until they answer.
pub fn waiting(state: &GameState) -> bool {
    state.mission.script.dialog.is_some()
}

/// What the script forbids now (`commands::check` asks first).
pub fn gate(state: &GameState, cmd: &Command) -> Result<(), CommandError> {
    if !has_script(state) {
        return match cmd {
            Command::ScriptReply { .. } => Err(CommandError::NoDialog),
            _ => Ok(()),
        };
    }
    if waiting(state) {
        return match cmd {
            Command::ScriptReply { .. } => Ok(()),
            _ => Err(CommandError::DialogOpen),
        };
    }
    let sw = switches(state, state.active_player);
    let forbidden = match cmd {
        Command::ScriptReply { .. } => return Err(CommandError::NoDialog),
        Command::TrainUnit { .. } => !sw.can_train,
        Command::StartResearch { .. } | Command::BeginAgeAdvance => !sw.can_research,
        Command::BuildBuilding { kind, .. } => {
            !sw.can_build
                || (*kind == BuildingKind::TownCenter
                    && sw.town_center_cap.is_some_and(|cap| {
                        count_kind(state, state.active_player, Kind::Building(*kind)) >= cap
                    }))
        }
        Command::ActivateHeroPower { .. } => sw.powers_disabled,
        _ => false,
    };
    if forbidden {
        Err(CommandError::NotNow)
    } else {
        Ok(())
    }
}

/// The player answered the dialogue: a question's answer goes to its state.
pub fn reply(state: &mut GameState, yes: bool) {
    if let Some(Dialog { ask: Some(hash), .. }) = state.mission.script.dialog.take() {
        set_state(state, hash, u32::from(yes));
    }
}

/// A seat made a building or unit (the original's per-player event latch).
pub fn note_created(state: &mut GameState, player: PlayerId) {
    if let Some(c) = state.mission.script.created.get_mut(player.index()) {
        *c = true;
    }
}

/// At each turn start the latches clear, as the original's `AdvanceTurn`.
pub fn clear_created(state: &mut GameState) {
    state.mission.script.created.fill(false);
}

/// Runs the script and its actions until a dialogue waits, nothing more happens, or the mission
/// ends. Called after every command and at the start.
pub fn drive(state: &mut GameState, data: &GameData, events: &mut Vec<GameEvent>) {
    let Some(file) = file(state) else {
        return;
    };
    update_projects(state);
    let mut runs = 0;
    while state.outcome.is_none() && !waiting(state) {
        if let Some(action) = state.mission.script.queue.pop_front() {
            apply(state, data, &file, &action, events);
            continue;
        }
        if state.mission.script.lost {
            end_mission(state, events, false);
            return;
        }
        if primary_goals_met(state) {
            end_mission(state, events, true);
            return;
        }
        if runs == MAX_RUNS {
            return;
        }
        runs += 1;
        run(state, data, &file);
        if state.mission.script.queue.is_empty() {
            return;
        }
    }
}

fn primary_goals_met(state: &GameState) -> bool {
    let Some(rules) = &state.config.mission else {
        return false;
    };
    let mut primary = rules
        .objectives
        .iter()
        .filter(|o| o.role == ObjectiveRole::Primary)
        .peekable();
    primary.peek().is_some()
        && primary.all(|o| match &o.kind {
            crate::mission::ObjectiveKind::Script { key } => {
                state.mission.script.goals.get(key).copied().unwrap_or(false)
            }
            _ => true,
        })
}

fn set_state(state: &mut GameState, hash: u32, value: u32) {
    let day = state.round_number;
    state.mission.script.states.insert(hash, (value, day));
}

// --- The bytecode --------------------------------------------------------------------------------

#[derive(Default)]
struct Flags {
    n: bool,
    z: bool,
    c: bool,
    v: bool,
}

impl Flags {
    fn compare(a: u32, b: u32) -> Self {
        let r = a.wrapping_sub(b);
        Self {
            n: (r as i32) < 0,
            z: r == 0,
            c: a >= b,
            v: (((a ^ b) & (a ^ r)) >> 31) != 0,
        }
    }

    fn holds(&self, cond: Cond) -> bool {
        match cond {
            Cond::Always => true,
            Cond::Eq => self.z,
            Cond::Ne => !self.z,
            Cond::Cs => self.c,
            Cond::Cc => !self.c,
            Cond::Mi => self.n,
            Cond::Pl => !self.n,
            Cond::Hi => self.c && !self.z,
            Cond::Ls => !self.c || self.z,
            Cond::Ge => self.n == self.v,
            Cond::Lt => self.n != self.v,
            Cond::Gt => !self.z && self.n == self.v,
            Cond::Le => self.z || self.n != self.v,
        }
    }
}

/// One run of the script from the top.
fn run(state: &mut GameState, data: &GameData, file: &ScriptFile) {
    let (mut r0, mut r4) = (0u32, 0u32);
    let mut flags = Flags::default();
    let mut pc = 0;
    while let Some(op) = file.code.get(pc) {
        pc += 1;
        match op {
            Op::Call(prim, args) if prim.is_action() => {
                let mut nums = Vec::with_capacity(args.len());
                let (mut kind, mut character) = (None, None);
                for a in args {
                    nums.push(match a {
                        Arg::Num(n) => *n,
                        Arg::Kind(k) => {
                            kind = Some(*k);
                            0
                        }
                        Arg::Character(k, name) => {
                            kind = Some(Kind::Unit(*k));
                            character = Some(name.clone());
                            0
                        }
                        Arg::Tech(_) | Arg::Relic => 0,
                    });
                }
                state.mission.script.queue.push_back(Action {
                    prim: *prim,
                    args: nums,
                    kind,
                    character,
                });
                r0 = 0;
            }
            Op::Call(prim, args) => r0 = read(state, data, file, *prim, args) as u32,
            Op::Cmp { reg, value } => {
                let a = if *reg == 4 { r4 } else { r0 };
                flags = Flags::compare(a, *value);
            }
            Op::Branch { cond, to } => {
                if flags.holds(*cond) {
                    pc = *to;
                }
            }
            Op::Return(cond) => {
                if flags.holds(*cond) {
                    return;
                }
            }
            Op::Load { addr, width } => {
                let v = state.mission.script.memory.get(addr).copied().unwrap_or(0);
                r0 = truncate(v, *width);
            }
            Op::Store { addr, width } => {
                state.mission.script.memory.insert(*addr, truncate(r0, *width));
            }
            Op::CopyR0ToR4 => r4 = r0,
        }
    }
}

fn truncate(v: u32, width: u8) -> u32 {
    match width {
        1 => v & 0xff,
        2 => v & 0xffff,
        _ => v,
    }
}

fn num(args: &[Arg], i: usize) -> u32 {
    match args.get(i) {
        Some(Arg::Num(n)) => *n,
        _ => 0,
    }
}

fn kind_arg(args: &[Arg]) -> Option<Kind> {
    args.iter().find_map(|a| match a {
        Arg::Kind(k) => Some(*k),
        Arg::Character(k, _) => Some(Kind::Unit(*k)),
        _ => None,
    })
}

/// A primitive answered at once. Values as the original returns them (-1 for "none").
fn read(state: &mut GameState, data: &GameData, file: &ScriptFile, prim: Prim, args: &[Arg]) -> i32 {
    let a = |i| num(args, i);
    let player = |i| seat(state, num(args, i));
    let s = &state.mission.script;
    match prim {
        Prim::Flag => s.flags.get(a(0) as usize).copied().unwrap_or(0) as i32,
        Prim::SetFlag => {
            // As the original: growing the array fills every new slot with the value.
            let (i, v) = (a(0) as usize, a(1));
            let flags = &mut state.mission.script.flags;
            if flags.len() <= i {
                flags.resize(i + 1, v);
            }
            flags[i] = v;
            0
        }
        Prim::Rand => {
            let i = a(0) as usize;
            while state.mission.script.rand.len() <= i {
                let roll = state.prng.pick_one(100);
                state.mission.script.rand.push(roll);
            }
            state.mission.script.rand[i] as i32
        }
        Prim::StateOn => i32::from(s.states.get(&a(0)).is_some_and(|(v, _)| *v != 0)),
        Prim::StateIs => i32::from(s.states.get(&a(0)).is_some_and(|(v, _)| *v & 0xffff == a(1))),
        Prim::StateDays => match s.states.get(&a(0)) {
            Some((v, day)) if *v != 0 => state.round_number as i32 - *day as i32,
            _ => -1,
        },
        Prim::Day => {
            if a(0) == u32::MAX || player(0) == Some(state.active_player) {
                state.round_number as i32
            } else {
                -1
            }
        }
        Prim::IsTurn => i32::from(player(0) == Some(state.active_player)),
        Prim::Alive | Prim::Dead => {
            let alive =
                !group_units(state, a(0)).is_empty() || !group_buildings(state, a(0)).is_empty();
            i32::from(alive == (prim == Prim::Alive))
        }
        Prim::Count => (group_units(state, a(0)).len() + group_buildings(state, a(0)).len()) as i32,
        Prim::AvgHp => average_hp(state, a(0)) as i32,
        Prim::DistToArea => {
            let from: Vec<TilePos> = group_units(state, a(0))
                .iter()
                .filter_map(|id| state.units[id].pos)
                .collect();
            distance(state, &from, file.area(a(1))) as i32
        }
        Prim::PlayerDistToArea => {
            let Some(p) = player(0) else { return FAR as i32 };
            let from: Vec<TilePos> = state
                .units
                .values()
                .filter(|u| u.owner == p)
                .filter_map(|u| u.pos)
                .collect();
            distance(state, &from, file.area(a(1))) as i32
        }
        Prim::DistGroups => dist_groups(state, data, a(0), a(1)) as i32,
        Prim::CountKind | Prim::HasKind | Prim::NoKind => {
            let (Some(p), Some(k)) = (player(0), kind_arg(args)) else {
                return 0;
            };
            let n = count_kind(state, p, k);
            match prim {
                Prim::CountKind => n as i32,
                Prim::HasKind => i32::from(n > 0),
                _ => i32::from(n == 0),
            }
        }
        Prim::RelicsHeld => player(0).map_or(0, |p| relics_held(state, p) as i32),
        Prim::Age => player(0).map_or(0, |p| state.player(p).age.index() as i32 + 1),
        Prim::ChurchHoldsRelic => i32::from(group_buildings(state, a(0)).first().is_some_and(
            |id| {
                let b = &state.buildings[id];
                b.kind == BuildingKind::Church && b.has_relic
            },
        )),
        Prim::CarriesRelic => i32::from(
            group_units(state, a(0))
                .iter()
                .any(|id| state.units[id].carried_relic),
        ),
        Prim::GoalMet => i32::from(s.goals.get(&a(0)).copied().unwrap_or(false)),
        Prim::Created => {
            let i = num(args, 0).wrapping_sub(1) as usize;
            if s.created.get(i).copied().unwrap_or(false) {
                state.mission.script.created.fill(false);
                1
            } else {
                0
            }
        }
        Prim::Researched => {
            let tech = args.iter().find_map(|a| match a {
                Arg::Tech(t) => Some(*t),
                _ => None,
            });
            match (player(0), tech) {
                (Some(p), Some(t)) => i32::from(state.player(p).researched_techs.contains(&t)),
                _ => 0,
            }
        }
        Prim::Food => player(0).map_or(-1, |p| state.player(p).food as i32),
        Prim::Gold => player(0).map_or(-1, |p| state.player(p).gold as i32),
        _ => 0,
    }
}

/// 0 when a member of one group can attack a member of the other from where it stands, else the
/// least distance between them.
fn dist_groups(state: &GameState, data: &GameData, g1: u32, g2: u32) -> u32 {
    let reach = |from: u32, to: u32| {
        let targets = group_tiles(state, data, to);
        group_units(state, from).iter().any(|id| {
            let u = &state.units[id];
            let range = u32::from(data.units[&u.kind].attack_range.max(1));
            u.pos
                .is_some_and(|p| targets.iter().any(|t| state.map.manhattan(p, *t) <= range))
        })
    };
    if reach(g1, g2) || reach(g2, g1) {
        return 0;
    }
    distance(
        state,
        &group_tiles(state, data, g1),
        &group_tiles(state, data, g2),
    )
}

// --- Actions -------------------------------------------------------------------------------------

fn apply(
    state: &mut GameState,
    data: &GameData,
    file: &ScriptFile,
    action: &Action,
    events: &mut Vec<GameEvent>,
) {
    let a = |i: usize| action.args.get(i).copied().unwrap_or(0);
    match action.prim {
        Prim::Spawn | Prim::SpawnOne => {
            let (count, area, tag, player) = if action.prim == Prim::Spawn {
                (a(0), a(2), a(3), a(4))
            } else {
                (1, a(1), a(2), a(3))
            };
            if let (Some(kind), Some(owner)) = (action.kind, seat(state, player)) {
                let character = action.character.as_deref();
                for &tile in file.area(area) {
                    for _ in 0..count {
                        spawn(state, data, file, kind, owner, tile, tag, character);
                    }
                }
            }
        }
        Prim::SetStat => set_stat(state, data, a(0), a(1), a(2), events),
        Prim::Mark => {
            toggle(&mut state.mission.script.marked_areas, a(0), a(2) != 0);
            if a(1) > 4 {
                toggle(&mut state.mission.script.marked_groups, a(1), a(2) != 0);
            }
        }
        Prim::MarkUnits => toggle(&mut state.mission.script.marked_groups, a(1), a(2) != 0),
        Prim::Goal => {
            state.mission.script.goals.insert(a(0), a(1) != 0);
            super::mission::check_objectives(state, data, events);
        }
        Prim::Say | Prim::SayImage | Prim::Ask => {
            let speaker = file.text(a(0)).trim_end_matches(':').to_string();
            state.mission.script.dialog = Some(Dialog {
                speaker,
                text: file.text(a(1)).to_string(),
                ask: (action.prim == Prim::Ask).then_some(a(2)),
            });
        }
        Prim::CameraGroup => {
            let tiles = group_tiles(state, data, a(0));
            camera(state, tiles);
        }
        Prim::CameraArea => camera(state, file.area(a(0)).to_vec()),
        Prim::Lose => state.mission.script.lost = true,
        Prim::AiMove => {
            if let Some(&to) = file.area(a(1)).first() {
                let release = a(2) == 0;
                let units = group_units(state, a(0));
                join(
                    state,
                    units,
                    a(0),
                    ProjectKind::GroupMove { to, release },
                    false,
                );
            }
        }
        Prim::AiAttack => {
            let targets = group_targets(state, a(1));
            let units = group_units(state, a(0));
            join(state, units, a(0), ProjectKind::Battle { targets }, true);
        }
        Prim::AiGuard => {
            let object = group_targets(state, a(1)).first().copied();
            let units = group_units(state, a(0));
            let kind = ProjectKind::Protect {
                object,
                point: None,
            };
            join(state, units, a(0), kind, true);
        }
        Prim::AiGuardPoint => {
            let point = file.area(a(1)).first().copied();
            let units = group_units(state, a(0));
            let kind = ProjectKind::Protect {
                object: None,
                point,
            };
            join(state, units, a(0), kind, true);
        }
        Prim::AiBuild => {
            // `FUN_020c5f48`: the group's first unit, the building and the point.
            if let Some(Kind::Building(kind)) = action.kind
                && let Some(&builder) = group_units(state, a(0)).first()
            {
                let seat = state.units[&builder].owner;
                let site = file.area(a(2)).first().copied();
                state.mission.script.projects.push(ScriptProject {
                    seat,
                    tag: a(0),
                    kind: ProjectKind::Build {
                        builder,
                        kind,
                        site,
                    },
                    members: Vec::new(),
                    done: false,
                });
            }
        }
        Prim::SetCanTrain => switch(state, a(0), |s| s.can_train = a(1) != 0),
        Prim::SetCanResearch => switch(state, a(0), |s| s.can_research = a(1) != 0),
        Prim::SetTownCenterCap => switch(state, a(0), |s| s.town_center_cap = Some(a(1))),
        Prim::SetPowersDisabled => switch(state, a(0), |s| s.powers_disabled = a(1) != 0),
        Prim::SetFocus => switch(state, a(0), |s| s.focus = a(1)),
        Prim::SetBlackmap => {
            if a(1) == 0
                && let Some(p) = seat(state, a(0))
            {
                reveal_map(state, data, p, events);
            }
        }
        Prim::SetState => set_state(state, a(0), a(1)),
        Prim::TagKind => {
            if let (Some(p), Some(k)) = (seat(state, a(0)), action.kind) {
                tag_where(state, a(2), a(3), |owner, what| owner == p && what == k);
            }
        }
        Prim::TagUnitsNear | Prim::TagBuildingsNear => {
            if let Some(p) = seat(state, a(0)) {
                let area = file.area(a(1)).to_vec();
                let dist = a(2);
                let units = action.prim == Prim::TagUnitsNear;
                tag_near(state, data, p, &area, dist, units, a(3), a(4));
            }
        }
        Prim::MoveGroup => move_group(state, data, a(0), file.area(a(1)), events),
        Prim::AddResources => {
            if let Some(p) = seat(state, a(2)) {
                add_food(state, p, a(0));
                add_gold(state, p, a(1));
            }
        }
        Prim::PlaceItem => {
            for &tile in file.area(a(1)) {
                state.set_relic(tile, true);
            }
        }
        Prim::Face => {}
        _ => {}
    }
}

fn toggle(list: &mut Vec<u32>, value: u32, on: bool) {
    list.retain(|v| *v != value);
    if on {
        list.push(value);
    }
}

fn camera(state: &mut GameState, tiles: Vec<TilePos>) {
    if tiles.is_empty() {
        return;
    }
    let s = &mut state.mission.script;
    s.camera_seq += 1;
    s.camera = tiles;
}

fn switch(state: &mut GameState, player: u32, f: impl FnOnce(&mut SeatSwitches)) {
    if let Some(p) = seat(state, player)
        && let Some(s) = state.mission.script.seats.get_mut(p.index())
    {
        f(s);
    }
}

/// The original's project bookkeeping, done here after every command: a member that died or
/// changed sides leaves its project (`FUN_02169d18`); a battle project ends when its last
/// priority target falls (`FUN_0216de34`), a guard project when the object it guards falls
/// (`FUN_02165184`), a build project when its building is placed or it cannot be. An ended project frees its
/// members (`FUN_0216dfc0`).
fn update_projects(state: &mut GameState) {
    let mut projects = std::mem::take(&mut state.mission.script.projects);
    for p in projects.iter_mut().filter(|p| !p.done) {
        p.members.retain(|m| {
            state
                .units
                .get(m)
                .is_some_and(|u| u.owner == p.seat && u.hp > 0 && u.pos.is_some())
        });
        let ended = match &p.kind {
            ProjectKind::Battle { targets } => {
                !targets.is_empty() && !targets.iter().any(|t| t.alive(state))
            }
            ProjectKind::Protect {
                object: Some(o), ..
            } => !o.alive(state),
            // Ended when the builder is gone, has placed the building (it stands on it), or
            // the seat may not build (`BuildProject::Update`, player +0x43b5).
            ProjectKind::Build { builder, kind, .. } => {
                let placed = |pos| {
                    state
                        .building_at(pos)
                        .is_some_and(|b| b.kind == *kind && b.owner == p.seat)
                };
                !state.units.get(builder).is_some_and(|u| {
                    u.owner == p.seat && u.hp > 0 && u.pos.is_some_and(|pos| !placed(pos))
                }) || !switches(state, p.seat).can_build
            }
            _ => false,
        };
        if ended {
            p.done = true;
            p.members.clear();
        }
    }
    state.mission.script.projects = projects;
}

/// The end of `player`'s turn: each unit of a move project made to let its units go
/// (`AiMove` with 0) has had its move and leaves the project (`BattleProject::Update`, type 1
/// with +8 set).
pub fn release_movers(state: &mut GameState, player: PlayerId) {
    for p in &mut state.mission.script.projects {
        if p.seat == player && matches!(p.kind, ProjectKind::GroupMove { release: true, .. }) {
            p.members.clear();
        }
    }
}

/// Each unit joins its owner's project for the order (`FUN_020c6d34`, `FUN_020c692c`,
/// `FUN_020c63f8`, `FUN_020c6124`), leaving the move, battle or guard project it was in
/// (`FUN_0216e1a4`). A move order makes one new project for the whole group; the others join
/// the owner's open project of the same type and tag, made with the first unit's order.
fn join(state: &mut GameState, units: Vec<UnitId>, tag: u32, kind: ProjectKind, by_tag: bool) {
    let same = |p: &ScriptProject, seat: PlayerId| {
        p.seat == seat
            && p.tag == tag
            && !p.done
            && std::mem::discriminant(&p.kind) == std::mem::discriminant(&kind)
    };
    let mut made: BTreeMap<PlayerId, usize> = BTreeMap::new();
    for unit in units {
        let seat = state.units[&unit].owner;
        if let Some(i) = unit_project(state, unit) {
            state.mission.script.projects[i]
                .members
                .retain(|m| *m != unit);
        }
        let projects = &mut state.mission.script.projects;
        let i = match made.get(&seat) {
            Some(&i) => i,
            None => {
                let found = by_tag
                    .then(|| projects.iter().position(|p| same(p, seat)))
                    .flatten();
                let i = found.unwrap_or_else(|| {
                    projects.push(ScriptProject {
                        seat,
                        tag,
                        kind: kind.clone(),
                        members: Vec::new(),
                        done: false,
                    });
                    projects.len() - 1
                });
                made.insert(seat, i);
                i
            }
        };
        projects[i].members.push(unit);
    }
}

/// One unit or building of `kind` at or near `tile`, tagged `tag` in slot 0.
#[allow(clippy::too_many_arguments)]
fn spawn(
    state: &mut GameState,
    data: &GameData,
    file: &ScriptFile,
    kind: Kind,
    owner: PlayerId,
    tile: TilePos,
    tag: u32,
    character: Option<&str>,
) {
    match kind {
        Kind::Unit(k) => {
            if let Some(id) = spawn_ready_unit(state, data, k, owner, tile) {
                state.mission.script.unit_tags.insert(id, [tag, 0]);
                if let Some(c) = character {
                    make_character(state, data, file, id, c);
                }
            }
        }
        Kind::Building(k) => {
            let size = data.buildings[&k].footprint;
            let free = state
                .map
                .footprint(tile, size)
                .iter()
                .all(|p| state.building_at(*p).is_none());
            if free {
                place_building(state, data, owner, k, tile);
                if let Some(id) = state.building_at(tile).map(|b| b.id) {
                    state.mission.script.building_tags.insert(id, [tag, 0]);
                }
            }
        }
    }
}

/// Gives unit `id` the campaign character's name and stats.
fn make_character(state: &mut GameState, data: &GameData, file: &ScriptFile, id: UnitId, name: &str) {
    let Some(c) = file.characters.get(name) else {
        return;
    };
    let s = &mut state.mission.script;
    s.names.insert(id, c.name.clone());
    s.stats.insert(
        id,
        StatOverride {
            atk: Some(c.atk),
            def: Some(c.def),
            sight: Some(c.sight),
            speed: Some(c.speed),
        },
    );
    let speed = effective_speed(state, data, &state.units[&id]);
    state.unit_mut(id).expect("just made").move_points = speed;
}

/// The original's `SetProp`: 0 move points, 1 HP (0 kills), 2 DEF, 3 ATK, 4 sight.
fn set_stat(
    state: &mut GameState,
    data: &GameData,
    tag: u32,
    prop: u32,
    value: u32,
    events: &mut Vec<GameEvent>,
) {
    for id in group_units(state, tag) {
        match prop {
            0 => {
                state.mission.script.stats.entry(id).or_default().speed = Some(value);
                state.unit_mut(id).expect("in the group").move_points = value;
            }
            1 if value == 0 => kill_unit(state, data, id, events),
            1 => state.unit_mut(id).expect("in the group").hp = value.min(100),
            2 => state.mission.script.stats.entry(id).or_default().def = Some(value),
            3 => state.mission.script.stats.entry(id).or_default().atk = Some(value),
            4 => state.mission.script.stats.entry(id).or_default().sight = Some(value),
            _ => {}
        }
    }
    if prop == 1 {
        for id in group_buildings(state, tag) {
            state.building_mut(id).expect("in the group").hp = value.clamp(1, 100);
        }
    }
}

/// Tags every living object `pick` accepts by (owner, kind).
fn tag_where(
    state: &mut GameState,
    tag: u32,
    slot: u32,
    pick: impl Fn(PlayerId, Kind) -> bool,
) {
    let slot = (slot as usize).min(1);
    let units: Vec<_> = state
        .units
        .values()
        .filter(|u| pick(u.owner, Kind::Unit(u.kind)))
        .map(|u| u.id)
        .collect();
    let buildings: Vec<_> = state
        .buildings
        .values()
        .filter(|b| b.hp > 0 && pick(b.owner, Kind::Building(b.kind)))
        .map(|b| b.id)
        .collect();
    let s = &mut state.mission.script;
    for id in units {
        s.unit_tags.entry(id).or_default()[slot] = tag;
    }
    for id in buildings {
        s.building_tags.entry(id).or_default()[slot] = tag;
    }
}

#[allow(clippy::too_many_arguments)]
fn tag_near(
    state: &mut GameState,
    data: &GameData,
    player: PlayerId,
    area: &[TilePos],
    dist: u32,
    units: bool,
    tag: u32,
    slot: u32,
) {
    let slot = (slot as usize).min(1);
    let near = |tiles: &[TilePos]| distance(state, tiles, area) <= dist;
    if units {
        let ids: Vec<_> = state
            .units
            .values()
            .filter(|u| u.owner == player && u.pos.is_some_and(|p| near(&[p])))
            .map(|u| u.id)
            .collect();
        for id in ids {
            state.mission.script.unit_tags.entry(id).or_default()[slot] = tag;
        }
    } else {
        let ids: Vec<_> = state
            .buildings
            .values()
            .filter(|b| {
                b.owner == player
                    && b.hp > 0
                    && near(&state.map.footprint(b.pos, data.buildings[&b.kind].footprint))
            })
            .map(|b| b.id)
            .collect();
        for id in ids {
            state.mission.script.building_tags.entry(id).or_default()[slot] = tag;
        }
    }
}

/// The original's `MoveGroup`: each unit, its move points refilled, walks as far toward the
/// area as it can.
fn move_group(
    state: &mut GameState,
    data: &GameData,
    tag: u32,
    area: &[TilePos],
    events: &mut Vec<GameEvent>,
) {
    if area.is_empty() {
        return;
    }
    for id in group_units(state, tag) {
        let Some(from) = state.units[&id].pos else {
            continue;
        };
        let speed = effective_speed(state, data, &state.units[&id]);
        {
            let u = state.unit_mut(id).expect("in the group");
            u.move_points = speed;
            u.has_moved = false;
        }
        let paths = reachable_paths(state, data, id);
        let here = distance(state, &[from], area);
        let best = paths
            .iter()
            .filter(|(p, _)| state.unit_at(**p).is_none() || **p == from)
            .min_by_key(|(p, path)| (distance(state, &[**p], area), path.len(), **p));
        if let Some((end, path)) = best
            && distance(state, &[*end], area) < here
        {
            let path = path.clone();
            super::commands::move_unit_unseen(state, data, id, &path, events);
        }
    }
    refresh_visibility(state, data, events);
}

/// The original's blackmap switched off for `player`: its team has seen the whole map.
fn reveal_map(state: &mut GameState, data: &GameData, player: PlayerId, events: &mut Vec<GameEvent>) {
    let team = state.team_of(player);
    if let Some(mut vis) = state.visibility.remove(&team) {
        state
            .journal
            .record(|| crate::state::journal::Change::VisibilityMap(team, vis.clone()));
        for t in &mut vis.tiles {
            if *t == VisibilityState::Blackmap {
                *t = VisibilityState::FogOfWar;
            }
        }
        vis.sources.0 = None;
        state.visibility.insert(team, vis);
    }
    refresh_visibility(state, data, events);
}
