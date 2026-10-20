//! Construction, capture, research and Market offers (REQUIREMENTS.md §3.3, §5.4c, §5.6, §5.9,
//! §11.1, ARCHITECTURE.md §19).

use super::world::{add_food, add_gold, kill_unit, leave_flag_sets, message};
use crate::data::building::BuildingKind;
use crate::data::unit::{Ability, MAX_HP};
use crate::data::{AgeSet, GameData};
use crate::events::{AudioEvent, GameEvent, MessageKind};
use crate::state::{BuildingId, GameState, PendingKind, PlayerId};
use crate::systems::building::refresh_market_offer;
use crate::systems::movement::effective_speed;
use crate::systems::research::promotions;
use std::collections::BTreeSet;

/// HP a building gains when completed (REQUIREMENTS.md §5.4c).
const COMPLETION_HP: u32 = 50;

/// Start-of-turn construction, step 2 (ARCHITECTURE.md §6.4): last turn's placements may now
/// complete, and every unfinished building of the player with an own builder on it completes,
/// except TCs and Mills with inactive dependents around them, which are returned for step 5.
pub fn complete_with_builders(
    state: &mut GameState,
    data: &GameData,
    player: PlayerId,
    events: &mut Vec<GameEvent>,
) -> Vec<BuildingId> {
    let mut deferred = Vec::new();
    let ids: Vec<BuildingId> = state
        .buildings
        .values()
        .filter(|b| b.owner == player)
        .map(|b| b.id)
        .collect();
    for id in ids {
        let b = state.buildings.get_mut(&id).expect("listed above");
        b.placed_this_turn = false;
        if b.is_complete {
            continue;
        }
        let (kind, pos) = (b.kind, b.pos);
        let builder_on_it = state
            .map
            .footprint(pos, data.buildings[&kind].footprint)
            .iter()
            .any(|t| {
                state.unit_at(*t).is_some_and(|u| {
                    u.owner == player && data.units[&u.kind].abilities.contains(Ability::Build)
                })
            });
        if !builder_on_it {
            continue;
        }
        if !inactive_dependents(state, data, id).is_empty() {
            deferred.push(id);
        } else {
            complete_building(state, data, id, events);
        }
    }
    deferred
}

/// Completes a building: +50 HP, flags, and a TC or Mill takes over the inactive buildings around
/// it (ARCHITECTURE.md §19.2). A new Market gets its first offer.
pub fn complete_building(
    state: &mut GameState,
    data: &GameData,
    id: BuildingId,
    events: &mut Vec<GameEvent>,
) {
    let b = state.buildings.get_mut(&id).expect("caller checked");
    b.is_complete = true;
    b.hp = (b.hp + COMPLETION_HP).min(MAX_HP);
    let (kind, pos) = (b.kind, b.pos);
    if matches!(kind, BuildingKind::TownCenter | BuildingKind::Mill) {
        capture_dependents(state, data, id, events);
    }
    // A TC on its white flag or a Mill on its Mill flag has captured what it can; any other
    // building completed on a flag tile ends that flag, its buildings staying inactive.
    for tile in state.map.footprint(pos, data.buildings[&kind].footprint) {
        state.map.white_flag_tiles.remove(&tile);
        state.map.mill_flag_tiles.remove(&tile);
    }
    if kind == BuildingKind::Market {
        refresh_market(state, data, id);
    }
}

/// The inactive buildings a TC (town buildings on its 8 neighbours) or Mill (Farms orthogonally
/// next to it) would take over, whoever owns them.
fn inactive_dependents(state: &GameState, data: &GameData, id: BuildingId) -> Vec<BuildingId> {
    let b = &state.buildings[&id];
    let tiles = match b.kind {
        BuildingKind::TownCenter => state.map.neighbours8(b.pos),
        BuildingKind::Mill => state.map.cardinal_neighbours(b.pos),
        _ => return Vec::new(),
    };
    let set: BTreeSet<BuildingId> = tiles
        .into_iter()
        .filter_map(|t| state.building_at(t))
        .filter(|o| {
            !o.is_active
                && if b.kind == BuildingKind::TownCenter {
                    data.buildings[&o.kind].is_town_building
                } else {
                    o.kind == BuildingKind::Farm
                }
        })
        .map(|o| o.id)
        .collect();
    set.into_iter().collect()
}

/// A completed TC or Mill takes over the inactive dependents around it: units of any other player
/// on them die, and they pass to its owner, active again, HP unchanged (REQUIREMENTS.md §5.6).
pub fn capture_dependents(
    state: &mut GameState,
    data: &GameData,
    anchor: BuildingId,
    events: &mut Vec<GameEvent>,
) {
    let owner = state.buildings[&anchor].owner;
    for id in inactive_dependents(state, data, anchor) {
        let pos = state.buildings[&id].pos;
        if let Some(u) = state
            .unit_at(pos)
            .filter(|u| u.owner != owner)
            .map(|u| u.id)
        {
            kill_unit(state, data, u, events);
        }
        let b = state.buildings.get_mut(&id).expect("listed above");
        b.owner = owner;
        b.anchor_id = Some(anchor);
        b.is_active = true;
        let kind = b.kind;
        leave_flag_sets(state, id);
        message(
            state,
            events,
            owner,
            MessageKind::BuildingCaptured {
                building_id: id,
                new_owner: owner,
            },
        );
        if kind == BuildingKind::Market {
            refresh_market(state, data, id);
        }
    }
}

/// A new hire offer for one Market, drawn with the game PRNG.
pub fn refresh_market(state: &mut GameState, data: &GameData, id: BuildingId) {
    let owner = state.buildings[&id].owner;
    let mut prng = state.prng;
    let offer = refresh_market_offer(state, data, owner, &mut prng);
    state.prng = prng;
    state
        .buildings
        .get_mut(&id)
        .expect("caller checked")
        .market_offer = offer;
}

/// New hire offers for every working Market of the player (REQUIREMENTS.md §5.9).
pub fn refresh_markets(state: &mut GameState, data: &GameData, player: PlayerId) {
    let ids: Vec<BuildingId> = state
        .buildings
        .values()
        .filter(|b| b.owner == player && b.kind == BuildingKind::Market && b.is_working())
        .map(|b| b.id)
        .collect();
    for id in ids {
        refresh_market(state, data, id);
    }
}

/// Resolves the player's pending research or Age Up chosen in an earlier round (§11.1, §3.3).
pub fn resolve_research(
    state: &mut GameState,
    data: &GameData,
    player: PlayerId,
    events: &mut Vec<GameEvent>,
) {
    let round = state.round_number;
    let p = &mut state.players[player.index()];
    let Some(pending) = p.pending_research.take_if(|r| round > r.ready_after) else {
        return;
    };
    match pending.kind {
        PendingKind::Tech(tech) => {
            p.researched_techs.insert(tech.clone());
            events.push(GameEvent::ResearchCompleted {
                player_id: player,
                tech_id: tech.clone(),
            });
            events.push(GameEvent::Audio(AudioEvent::ResearchComplete));
            message(
                state,
                events,
                player,
                MessageKind::ResearchDone { tech_id: tech },
            );
        }
        PendingKind::AgeAdvance => {
            let new_age = p.age.next().expect("checked at BeginAgeAdvance");
            p.age = new_age;
            for (id, kind) in promotions(state, data, player, new_age) {
                let ages = data.units[&kind].ages;
                let u = state.units.get_mut(&id).expect("listed");
                u.kind = kind;
                u.age_bits = u.age_bits.iter().chain(ages.iter()).collect::<AgeSet>();
                let speed = effective_speed(state, data, &state.units[&id]);
                let u = state.units.get_mut(&id).expect("listed");
                if !u.has_moved {
                    u.move_points = speed;
                }
            }
            refresh_markets(state, data, player);
            events.push(GameEvent::AgeAdvanced {
                player_id: player,
                new_age,
            });
            events.push(GameEvent::Audio(AudioEvent::AgeAdvance));
        }
    }
}

/// Refunds a research or Age Up chosen this turn (§11.1): exactly what was paid, capped.
pub fn cancel_research(state: &mut GameState, player: PlayerId) {
    if let Some(p) = state.players[player.index()].pending_research.take() {
        add_food(state, player, p.paid.food);
        add_gold(state, player, p.paid.gold);
    }
}
