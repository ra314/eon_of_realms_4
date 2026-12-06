//! Missions during play (`crate::mission`): the setup a mission adds, its spawns, its objectives
//! and how it ends. Everything here is a no-op outside missions.

use super::random::spawn_ready_unit;
use crate::data::building::BuildingKind;
use crate::data::{GameData, UnitKind};
use crate::events::GameEvent;
use crate::mission::{Controller, ObjectiveKind, ObjectiveRole, SpawnWhen, UnitFilter};
use crate::state::{GameState, MatchOutcome, PlayerId};
use crate::systems::income::calculate_turn_income;
use crate::systems::visible_to;

/// The human of a mission.
pub const PLAYER: PlayerId = PlayerId(0);

/// After the start objects are placed, before the first turn: starting resources, the scripted
/// groups of the units already on the map, and empty progress.
pub fn setup_mission(state: &mut GameState, data: &GameData) {
    let Some(rules) = state.config.mission.clone() else {
        return;
    };
    for (i, seat) in rules.seats.iter().enumerate().take(state.players.len()) {
        if let Some(r) = seat.resources {
            state.players[i].food = r.food;
            state.players[i].gold = r.gold;
        }
        if let Some(age) = seat.age {
            let p = &mut state.players[i];
            p.age = age;
            p.researched_techs
                .extend(data.techs.values().filter(|t| t.min_age < age).map(|t| t.id));
        }
        state.players[i]
            .researched_techs
            .extend(seat.techs.iter().copied());
        if let Controller::Scripted { groups } = &seat.controller {
            for (g, group) in groups.iter().enumerate() {
                for pos in &group.units {
                    if let Some(u) = state.unit_at(*pos)
                        && u.owner.index() == i
                    {
                        let id = u.id;
                        state.mission.groups.insert(id, g);
                    }
                }
            }
        }
    }
    for (pos, hp) in &rules.start_hp {
        if let Some(id) = state.map.units.get(pos).copied() {
            state.unit_mut(id).expect("on the map").hp = (*hp).clamp(1, 100);
        }
    }
    state.mission.met = vec![false; rules.objectives.len()];
    state.mission.spawned = vec![false; rules.spawns.len()];
    super::script::setup_script(state, data);
}

/// At the start of player 0's turn: every spawn now due appears.
pub fn run_spawns(state: &mut GameState, data: &GameData, player: PlayerId) {
    if player != PLAYER {
        return;
    }
    let Some(rules) = state.config.mission.clone() else {
        return;
    };
    for (i, spawn) in rules.spawns.iter().enumerate() {
        if state.mission.spawned.get(i).copied().unwrap_or(true) || !due(state, &spawn.when) {
            continue;
        }
        state.mission.spawned[i] = true;
        for (kind, pos) in &spawn.units {
            if let Some(id) = spawn_ready_unit(state, data, *kind, spawn.player, *pos)
                && let Some(g) = spawn.group
            {
                state.mission.groups.insert(id, g);
            }
        }
    }
}

fn due(state: &GameState, when: &SpawnWhen) -> bool {
    match when {
        SpawnWhen::Round(r) => state.round_number >= *r,
        SpawnWhen::ObjectiveMet(i) => state.mission.met.get(*i).copied().unwrap_or(false),
        SpawnWhen::All(all) => all.iter().all(|w| due(state, w)),
        SpawnWhen::Any(any) => any.iter().any(|w| due(state, w)),
    }
}

/// Counts a unit player 0 trained, for `TrainUnit` objectives.
pub fn note_trained(state: &mut GameState, kind: UnitKind) {
    if state.config.mission.is_some() && state.active_player == PLAYER {
        *state.mission.trained.entry(kind).or_default() += 1;
    }
}

/// Counts an enemy unit player 0 converted, for `ConvertUnit` objectives.
pub fn note_converted(state: &mut GameState) {
    if state.config.mission.is_some() && state.active_player == PLAYER {
        state.mission.conversions += 1;
    }
}

/// Counts a building player 0 repaired, for `RepairBuilding` objectives.
pub fn note_repaired(state: &mut GameState) {
    if state.config.mission.is_some() && state.active_player == PLAYER {
        state.mission.repairs += 1;
    }
}

/// Brings the objectives up to date, reporting each change, and ends a mission with goals when
/// every primary objective holds (won) or a `UnitSurvives` fails (lost).
pub fn check_objectives(state: &mut GameState, data: &GameData, events: &mut Vec<GameEvent>) {
    let Some(rules) = state.config.mission.clone() else {
        return;
    };
    let mut lost = false;
    for (i, o) in rules.objectives.iter().enumerate() {
        let survives = matches!(o.kind, ObjectiveKind::UnitSurvives { .. });
        let was = state.mission.met.get(i).copied().unwrap_or(false);
        // A script's goals may be unmet again ("We've lost the relic!").
        let script = matches!(o.kind, ObjectiveKind::Script { .. });
        if was && !survives && !script {
            continue;
        }
        let open = o.by_round.is_none_or(|r| state.round_number <= r)
            && o.after_spawn
                .is_none_or(|i| state.mission.spawned.get(i).copied().unwrap_or(false));
        let now = (open || survives) && holds(state, data, &o.kind);
        if now != was && i < state.mission.met.len() {
            state.mission.met[i] = now;
            events.push(GameEvent::ObjectiveStateChanged {
                objective_id: i as u32,
                satisfied: now,
            });
        }
        lost |= survives && !now && o.role == ObjectiveRole::Primary;
    }
    // A script ends its mission itself, once its dialogue is done (`mutation::script`).
    if state.outcome.is_some() || !rules.has_goals() || rules.script.is_some() {
        return;
    }
    let won = rules
        .objectives
        .iter()
        .zip(&state.mission.met)
        .all(|(o, met)| o.role != ObjectiveRole::Primary || *met);
    if lost {
        end_mission(state, events, false);
    } else if won {
        end_mission(state, events, true);
    }
}

/// Ends a mission: player 0 first if won, else after every other player.
pub(super) fn end_mission(state: &mut GameState, events: &mut Vec<GameEvent>, won: bool) {
    if state.outcome.is_some() {
        return;
    }
    let mut ranking: Vec<PlayerId> = state.players.iter().map(|p| p.id).collect();
    if !won {
        // An enemy wins; the human's allies rank with the human.
        ranking.sort_by_key(|p| state.are_friendly(*p, PLAYER));
        state.players[PLAYER.index()]
            .defeated_round
            .get_or_insert(state.round_number);
    }
    let winner = ranking[0];
    state.outcome = Some(MatchOutcome { ranking, winner });
    events.push(GameEvent::MatchOver {
        winner: Some(winner),
    });
}

fn holds(state: &GameState, data: &GameData, kind: &ObjectiveKind) -> bool {
    let own_unit = |filter: &UnitFilter, u: &crate::state::UnitInstance| {
        u.owner == PLAYER
            && match filter {
                UnitFilter::Hero => data.units[&u.kind].is_hero,
                UnitFilter::Kind(k) => u.kind == *k,
                UnitFilter::Any => true,
            }
    };
    match kind {
        ObjectiveKind::ReachArea { area, unit } => area
            .iter()
            .filter_map(|p| state.unit_at(*p))
            .any(|u| own_unit(unit, u)),
        ObjectiveKind::UnitSurvives { unit } => state.units.values().any(|u| own_unit(unit, u)),
        ObjectiveKind::DestroyAllUnits { player } => {
            !state.units.values().any(|u| u.owner == *player)
        }
        ObjectiveKind::DestroyBuilding { player, kind } => !state
            .buildings
            .values()
            .any(|b| b.owner == *player && b.kind == *kind),
        ObjectiveKind::BuildBuilding { kind, count } => {
            state
                .buildings
                .values()
                .filter(|b| b.owner == PLAYER && b.kind == *kind && b.is_complete)
                .count() as u32
                >= *count
        }
        ObjectiveKind::TrainUnit { kind, count } => {
            state.mission.trained.get(kind).copied().unwrap_or(0) >= *count
        }
        ObjectiveKind::ReachAge { age } => state.player(PLAYER).age >= *age,
        ObjectiveKind::IncomeAtLeast { food, gold } => {
            let income = calculate_turn_income(state, data, PLAYER);
            income.food >= *food && income.gold >= *gold
        }
        ObjectiveKind::DeliverRelic => state
            .buildings
            .values()
            .any(|b| b.owner == PLAYER && b.kind == BuildingKind::Church && b.has_relic),
        ObjectiveKind::ControlTownCenter { tile } => state.building_at(*tile).is_some_and(|b| {
            b.owner == PLAYER && b.kind == BuildingKind::TownCenter && b.is_complete
        }),
        ObjectiveKind::ConvertUnit { count } => state.mission.conversions >= *count,
        ObjectiveKind::RepairBuilding { count } => state.mission.repairs >= *count,
        ObjectiveKind::CollectPickups { tiles } => tiles
            .iter()
            .all(|p| !state.map.pickups.contains_key(p) && !state.map.ruins.contains(p)),
        ObjectiveKind::TechsResearched { age, count } => {
            state
                .player(PLAYER)
                .researched_techs
                .iter()
                .filter(|t| data.techs.get(*t).is_some_and(|t| t.min_age == *age))
                .count() as u32
                >= *count
        }
        ObjectiveKind::SeeBuilding { player, kind } => state
            .buildings
            .values()
            .any(|b| b.owner == *player && b.kind == *kind && visible_to(state, PLAYER, b.pos)),
        ObjectiveKind::PlayerDefeated { player } => state.player(*player).defeated_round.is_some(),
        ObjectiveKind::Script { key } => {
            state.mission.script.goals.get(key).copied().unwrap_or(false)
        }
        ObjectiveKind::AnyOf(kinds) => kinds.iter().any(|k| holds(state, data, k)),
        ObjectiveKind::AllOf(kinds) => kinds.iter().all(|k| holds(state, data, k)),
    }
}
