//! State changes shared by several commands: resources, deaths, destruction, visibility,
//! messages, elimination and the end of the match.

use crate::data::GameData;
use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::terrain::TerrainSpecial;
use crate::events::{GameEvent, MessageKind, MessageLogEntry};
use crate::state::player_state::TREASURY_CAP;
use crate::state::{BuildingId, GameState, MatchOutcome, PlayerId, TeamId, UnitId};
use crate::systems::ruin::ring;
use crate::systems::score::{compute_score, villagers_and_markets};
use crate::systems::vision::{sight_sources, visibility_from};
use std::collections::BTreeSet;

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
    let Some(u) = state.units.remove(&id) else {
        return;
    };
    if let Some(pos) = u.pos {
        if state.map.units.get(&pos) == Some(&id) {
            state.map.units.remove(&pos);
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
                state.map.relics.insert(p);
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
    let Some(b) = state.buildings.remove(&id) else {
        return;
    };
    for tile in state
        .map
        .footprint(b.pos, data.buildings[&b.kind].footprint)
    {
        if state.map.buildings.get(&tile) == Some(&id) {
            state.map.buildings.remove(&tile);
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
        let b = state.buildings.get_mut(id).expect("listed above");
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

/// Recomputes the visibility of every team whose sight sources changed, emitting an update for
/// each team whose map changed. Recomputing from the same sources gives the same map
/// (ARCHITECTURE.md §8.2), so the others are skipped.
pub fn refresh_visibility(state: &mut GameState, data: &GameData, events: &mut Vec<GameEvent>) {
    let teams: Vec<TeamId> = state.visibility.keys().copied().collect();
    for team in teams {
        let sources = sight_sources(state, data, team);
        if state.visibility[&team].sources.0.as_deref() == Some(&sources) {
            continue;
        }
        let map = visibility_from(state, data, team, sources);
        let changed = state.visibility[&team] != map;
        state.visibility.insert(team, map.clone());
        if changed {
            events.push(GameEvent::VisibilityUpdate { team, map });
        }
    }
}

/// A player still in the game is eliminated with no units, no Town Centers and no Castles,
/// unfinished ones included (REQUIREMENTS.md §13.6). The match ends when only one team has
/// players left, or when no human is left.
pub fn check_elimination(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if state.outcome.is_some() {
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
    let alive: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| p.defeated_round.is_none())
        .map(|p| p.id)
        .collect();
    let teams: BTreeSet<TeamId> = alive.iter().map(|p| state.team_of(*p)).collect();
    let humans_left = alive.iter().any(|p| !state.player(*p).is_ai);
    if teams.len() <= 1 || !humans_left {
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

/// Samples the running maxima, then recomputes the score and records it (ARCHITECTURE.md §21).
pub fn update_score(state: &mut GameState, data: &GameData, player: PlayerId) {
    let (villagers, markets) = villagers_and_markets(state, data, player);
    let p = &mut state.players[player.index()];
    p.max_villagers = p.max_villagers.max(villagers);
    p.max_markets = p.max_markets.max(markets);
    let score = compute_score(state, data, player);
    let p = &mut state.players[player.index()];
    p.score = score;
    p.score_history.push(score);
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
pub fn check_time_limit(state: &mut GameState, events: &mut Vec<GameEvent>) {
    if let crate::state::VictoryCondition::TimeLimit { rounds } = state.config.victory_condition
        && state.outcome.is_none()
        && state.round_number > rounds
    {
        end_match(state, events);
    }
}
