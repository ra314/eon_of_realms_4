//! State changes shared by several commands: resources, deaths, destruction, visibility,
//! messages, elimination and the end of the match.

use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::terrain::TerrainSpecial;
use crate::data::{Experiment, GameData, UnitKind};
use crate::events::{GameEvent, MessageKind, MessageLogEntry};
use crate::state::journal::Change;
use crate::state::player_state::TREASURY_CAP;
use crate::state::{
    BuildingId, GameState, MatchOutcome, PlayerId, ScoreRecord, SightIndex, SightSources, TeamId,
    UnitId, VictoryCondition, VisibilityMap, VisibilityState,
};
use crate::systems::ruin::ring;
use crate::systems::score::compute_score;
use crate::systems::vision::{for_each_seen_by, sight_sources, sources_minus, visibility_from};
use std::collections::BTreeSet;
use std::sync::Arc;

pub fn add_food(state: &mut GameState, player: PlayerId, amount: u32) {
    let p = &mut state.players[player.index()];
    p.food = p.food.saturating_add(amount).min(TREASURY_CAP);
}

pub fn add_gold(state: &mut GameState, player: PlayerId, amount: u32) {
    let p = &mut state.players[player.index()];
    p.gold = p.gold.saturating_add(amount).min(TREASURY_CAP);
}

pub fn message(
    state: &mut GameState,
    events: &mut Vec<GameEvent>,
    player: PlayerId,
    kind: MessageKind,
) {
    let entry = MessageLogEntry {
        round: state.round_number,
        player,
        kind,
    };
    state.message_log.push(entry.clone());
    events.push(GameEvent::Message(entry));
}

/// Removes a unit: it leaves the map, drops any relic it carries, and its passengers die.
pub fn kill_unit(state: &mut GameState, data: &GameData, id: UnitId, events: &mut Vec<GameEvent>) {
    let Some(u) = state.remove_unit(id) else {
        return;
    };
    if let Some(pos) = u.pos {
        if state.map.units.get(&pos) == Some(&id) {
            state.set_unit_tile(pos, None);
        }
        if u.carried_relic {
            drop_relic(state, data, pos);
        }
    }
    for passenger in u.transport_passengers {
        kill_unit(state, data, passenger, events);
    }
    events.push(GameEvent::UnitDied { unit_id: id });
}

/// Puts a relic on `pos`, or on the nearest land tile without one (DIVERGENCE §18 #20).
pub fn drop_relic(state: &mut GameState, data: &GameData, pos: TilePos) {
    let land = |p: TilePos| {
        let t = &data.terrain[state.map.terrain(p)];
        t.speed_cost.is_some() && !t.special.contains(TerrainSpecial::Impassable)
    };
    let max_r = u32::from(state.map.width) + u32::from(state.map.height);
    for r in 0..=max_r {
        for p in ring(state, pos, r) {
            if !state.map.relics.contains(&p) && land(p) {
                state.set_relic(p, true);
                return;
            }
        }
    }
}

/// Removes a building. A destroyed TC or Mill deactivates its dependents (REQUIREMENTS.md §5.6);
/// a Church drops its relic; a Wonder's timer stops.
pub fn destroy_building(
    state: &mut GameState,
    data: &GameData,
    id: BuildingId,
    events: &mut Vec<GameEvent>,
) {
    let Some(b) = state.remove_building(id) else {
        return;
    };
    for tile in state
        .map
        .footprint(b.pos, data.buildings[&b.kind].footprint)
    {
        if state.map.buildings.get(&tile) == Some(&id) {
            state.set_building_tile(tile, None);
        }
    }
    if b.has_relic {
        drop_relic(state, data, b.pos);
    }
    leave_flag_sets(state, id);
    state.wonder_timers.retain(|_, w| w.building_id != id);
    if matches!(b.kind, BuildingKind::TownCenter | BuildingKind::Mill) && b.is_complete {
        deactivate_dependents(state, data, &b, events);
    }
    events.push(GameEvent::BuildingDestroyed { building_id: id });
}

/// A destroyed anchor's dependents become inactive, and a flag marks its tile if any did
/// (ARCHITECTURE.md §19.2). TC: the owner's active town buildings on the 8 tiles around it. Mill:
/// the owner's active Farms on the 8 tiles around it.
fn deactivate_dependents(
    state: &mut GameState,
    data: &GameData,
    anchor: &crate::state::BuildingInstance,
    events: &mut Vec<GameEvent>,
) {
    let is_tc = anchor.kind == BuildingKind::TownCenter;
    let mut complex = BTreeSet::new();
    for tile in state.map.neighbours8(anchor.pos) {
        let Some(&id) = state.map.buildings.get(&tile) else {
            continue;
        };
        let b = &state.buildings[&id];
        let dependent = if is_tc {
            data.buildings[&b.kind].is_town_building
        } else {
            b.kind == BuildingKind::Farm
        };
        if dependent && b.owner == anchor.owner && b.is_active {
            complex.insert(id);
        }
    }
    for id in &complex {
        let b = state.building_mut(*id).expect("listed above");
        b.is_active = false;
        b.anchor_id = None;
        let owner = b.owner;
        message(
            state,
            events,
            owner,
            MessageKind::BuildingDeactivated { building_id: *id },
        );
    }
    if !complex.is_empty() {
        let flags = if is_tc {
            &mut state.map.white_flag_tiles
        } else {
            &mut state.map.mill_flag_tiles
        };
        flags.insert(anchor.pos, complex);
    }
}

/// A building leaves every flag complex it is in; a flag whose complex empties is removed.
pub fn leave_flag_sets(state: &mut GameState, id: BuildingId) {
    for flags in [
        &mut state.map.white_flag_tiles,
        &mut state.map.mill_flag_tiles,
    ] {
        for set in flags.values_mut() {
            set.remove(&id);
        }
        flags.retain(|_, set| !set.is_empty());
    }
}

/// Brings every team's visibility up to date with its sight sources, emitting an update for each
/// team whose map changed (ARCHITECTURE.md §8.2). Only the sources that changed are applied: the
/// tiles of each new source gain a sighting, those of each lost source lose one, and a tile is
/// `Visible` while any source sees it. A team without a sight index is recomputed in full.
pub fn refresh_visibility(state: &mut GameState, data: &GameData, events: &mut Vec<GameEvent>) {
    let teams: Vec<TeamId> = state.visibility.keys().copied().collect();
    for team in teams {
        let sources = sight_sources(state, data, team);
        let Some(mut vis) = state.visibility.remove(&team) else {
            continue;
        };
        let changed = match vis.sources.0.take() {
            Some(index) if index.sources == sources => {
                vis.sources.0 = Some(index);
                false
            }
            Some(mut index) => {
                let mut undo = state.journal.recording.then(Vec::new);
                let changed = apply_sight_changes(
                    state, data, team, &mut vis, &mut index, sources, &mut undo,
                );
                vis.sources.0 = Some(index);
                state.journal.changes.extend(undo.into_iter().flatten());
                changed
            }
            None => {
                // The full recompute reads the previous map for its Fog memory.
                state
                    .journal
                    .record(|| Change::VisibilityMap(team, vis.clone()));
                state.visibility.insert(team, vis);
                vis = visibility_from(state, data, team, sources);
                vis.tiles != state.visibility[&team].tiles
            }
        };
        if changed {
            events.push(GameEvent::VisibilityUpdate {
                team,
                map: vis.clone(),
            });
        }
        state.visibility.insert(team, vis);
    }
    state.forget_seen_taken();
}

/// Moves `index` from its sources to `sources`, updating `vis`; true if a tile changed state.
/// With `undo`, logs each value it replaces there.
fn apply_sight_changes(
    state: &GameState,
    data: &GameData,
    team: TeamId,
    vis: &mut VisibilityMap,
    index: &mut Arc<SightIndex>,
    sources: SightSources,
    undo: &mut Option<Vec<Change>>,
) -> bool {
    let remembered = if state.config.fog_of_war {
        VisibilityState::FogOfWar
    } else {
        VisibilityState::Visible
    };
    let added = sources_minus(&sources, &index.sources);
    let lost = sources_minus(&index.sources, &sources);
    let index = Arc::make_mut(index);
    let mut changed = false;
    // Gains first, so a tile both lost and gained never passes through 0.
    let mut log = |c: Change| {
        if let Some(u) = undo.as_mut() {
            u.push(c);
        }
    };
    for_each_seen_by(state, data, &added, |pos| {
        let i = state.map.index(pos);
        log(Change::SightCount(team, i as u32, index.counts[i]));
        index.counts[i] += 1;
        if vis.tiles[i] != VisibilityState::Visible {
            log(Change::VisibilityTile(team, i as u32, vis.tiles[i]));
            vis.tiles[i] = VisibilityState::Visible;
            changed = true;
        }
    });
    for_each_seen_by(state, data, &lost, |pos| {
        let i = state.map.index(pos);
        log(Change::SightCount(team, i as u32, index.counts[i]));
        index.counts[i] -= 1;
        if index.counts[i] == 0 && vis.tiles[i] != remembered {
            log(Change::VisibilityTile(team, i as u32, vis.tiles[i]));
            vis.tiles[i] = remembered;
            changed = true;
        }
    });
    let old = std::mem::replace(&mut index.sources, sources);
    log(Change::SightSources(team, old));
    changed
}

/// The teams with a working Town Center or a Villager among the players still in the game.
pub fn teams_with_a_town(state: &GameState) -> BTreeSet<TeamId> {
    let towns = state
        .buildings
        .values()
        .filter(|b| b.kind == BuildingKind::TownCenter && b.is_working())
        .map(|b| b.owner);
    let villagers = state
        .units
        .values()
        .filter(|u| u.kind == UnitKind::Villager)
        .map(|u| u.owner);
    towns
        .chain(villagers)
        .filter(|p| state.player(*p).defeated_round.is_none())
        .map(|p| state.team_of(p))
        .collect()
}

/// A player still in the game is eliminated with no units, no Town Centers and no Castles,
/// unfinished ones included (REQUIREMENTS.md §13.6). The match ends when only one team has
/// players left, or when no human is left; a mission with goals only in the second case.
/// Under `Experiment::LastTown` it also ends, every other team defeated, once only one team has a working
/// Town Center or a Villager; until then a team with neither plays on.
pub fn check_elimination(state: &mut GameState, events: &mut Vec<GameEvent>) {
    // A mission script decides who has lost, and may give a seat with nothing units later.
    if state.outcome.is_some() || super::script::has_script(state) {
        return;
    }
    let round = state.round_number;
    for i in 0..state.players.len() {
        let id = PlayerId(i as u8);
        if state.players[i].defeated_round.is_some() {
            continue;
        }
        let has_unit = state.units.values().any(|u| u.owner == id);
        let has_anchor = state.buildings.values().any(|b| {
            b.owner == id && matches!(b.kind, BuildingKind::TownCenter | BuildingKind::Castle)
        });
        if !has_unit && !has_anchor {
            state.players[i].defeated_round = Some(round);
        }
    }
    if state.config.experiments.contains(Experiment::LastTown) {
        let standing = teams_with_a_town(state);
        if standing.len() == 1 {
            for i in 0..state.players.len() {
                if !standing.contains(&state.team_of(PlayerId(i as u8))) {
                    state.players[i].defeated_round.get_or_insert(round);
                }
            }
        }
    }
    let alive: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| p.defeated_round.is_none())
        .map(|p| p.id)
        .collect();
    let teams: BTreeSet<TeamId> = alive.iter().map(|p| state.team_of(*p)).collect();
    // "No human left" ends only a match that had humans: an AI-only match (the headless
    // runner, a spectated game) plays on until one team is left.
    let had_humans = state.players.iter().any(|p| !p.is_ai);
    let humans_left = alive.iter().any(|p| !state.player(*p).is_ai);
    // A mission with goals ends on them instead (`mutation::mission`).
    let by_goals = state.config.mission.as_ref().is_some_and(|m| m.has_goals());
    if (teams.len() <= 1 && !by_goals) || (had_humans && !humans_left) {
        end_match(state, events);
    }
}

/// Ranks the players and ends the match (REQUIREMENTS.md §13.6): never defeated first, then
/// later defeats first, then by latest score.
pub fn end_match(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let mut ranking: Vec<PlayerId> = state.players.iter().map(|p| p.id).collect();
    ranking.sort_by_key(|id| {
        let p = state.player(*id);
        (
            std::cmp::Reverse(p.defeated_round.unwrap_or(u32::MAX)),
            std::cmp::Reverse(p.score.total),
            *id,
        )
    });
    let winner = ranking[0];
    state.outcome = Some(MatchOutcome { ranking, winner });
    events.push(GameEvent::MatchOver {
        winner: Some(winner),
    });
}

/// Recomputes the score and records it for `round` (ARCHITECTURE.md §21).
pub fn update_score(state: &mut GameState, data: &GameData, player: PlayerId, round: u32) {
    let score = compute_score(state, data, player);
    let p = &mut state.players[player.index()];
    p.score = score;
    p.score_history.push(ScoreRecord { round, score });
}

/// Round rollover: completed Wonders age a round; one that has stood for more than the required
/// rounds ends the match, and every player without such a Wonder is defeated (§20).
pub fn wonder_rollover(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if state.outcome.is_some() {
        return;
    }
    let mut winners = BTreeSet::new();
    for timer in state.wonder_timers.values_mut() {
        if state
            .buildings
            .get(&timer.building_id)
            .is_some_and(|b| b.is_complete)
        {
            timer.rounds_elapsed += 1;
            if timer.rounds_elapsed > timer.rounds_required {
                winners.insert(timer.owner);
            }
        }
    }
    if winners.is_empty() {
        return;
    }
    let round = state.round_number;
    for p in state
        .players
        .iter_mut()
        .filter(|p| !winners.contains(&p.id))
    {
        p.defeated_round.get_or_insert(round);
    }
    end_match(state, events);
}

/// Time Limit: the match ends at the rollover where the round passes the limit (§13.6).
/// The map's holding-out player wins once its rounds have ended with the match still on
/// (REQUIREMENTS.md §13.6, DIVERGENCE §18 #33): every other player loses.
pub fn check_hold_out(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let Some(h) = state.hold_out else { return };
    if state.outcome.is_some()
        || state.round_number <= h.rounds
        || state.player(h.player).defeated_round.is_some()
    {
        return;
    }
    let round = state.round_number - 1;
    for p in &mut state.players {
        if p.id != h.player && p.defeated_round.is_none() {
            p.defeated_round = Some(round);
        }
    }
    end_match(state, events);
}

pub fn check_time_limit(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if let VictoryCondition::TimeLimit { rounds } = state.config.victory_condition
        && state.outcome.is_none()
        && state.round_number > rounds
    {
        end_match(state, events);
    }
}
