//! The turn cycle (ARCHITECTURE.md §6.4). `EndTurn` ends the active player's turn and starts the
//! next player's, so a turn always begins inside the command that ended the previous one.

use super::economy::{
    complete_building, complete_with_builders, refresh_markets, resolve_research,
};
use super::mission::run_spawns;
use super::script;
use super::random::roll_random_event;
use super::world::{
    add_food, add_gold, check_elimination, check_hold_out, check_time_limit, message,
    refresh_visibility, update_score, wonder_rollover,
};
use crate::data::GameData;
use crate::data::unit::MAX_HP;
use crate::events::{GameEvent, MessageKind};
use crate::state::{GameState, PlayerId};
use crate::systems::income::{calculate_turn_income, unit_cap};
use crate::systems::movement::effective_speed;

/// HP a newly trained unit gains at its owner's next turn start (REQUIREMENTS.md §7.6).
const READY_HP: u32 = 50;
/// HP a unit regains resting on a building (`Unit::AutoRestHeal` 0x020d0958 → `AddHP(unit, 20)`,
/// REQUIREMENTS.md §7.10).
pub const REST_HP: u32 = 20;

/// The start of `player`'s turn (ARCHITECTURE.md §6.4).
pub fn start_of_turn(
    state: &mut GameState,
    data: &GameData,
    player: PlayerId,
    events: &mut Vec<GameEvent>,
) {
    // 1. Actions and moves; buildings may fire again.
    let ids: Vec<_> = state
        .units
        .values()
        .filter(|u| u.owner == player)
        .map(|u| u.id)
        .collect();
    for id in &ids {
        let speed = effective_speed(state, data, &state.units[id]);
        let u = state.unit_mut(*id).expect("listed above");
        u.has_moved = false;
        u.has_acted = false;
        u.move_points = speed;
    }
    let fired: Vec<_> = state
        .buildings
        .values()
        .filter(|b| b.owner == player && b.has_fired)
        .map(|b| b.id)
        .collect();
    for id in fired {
        state.building_mut(id).expect("listed above").has_fired = false;
    }
    // 2. Construction: TCs and Mills that will capture wait until step 5.
    let deferred = complete_with_builders(state, data, player, events);
    // 3. Resting: a ready unit on a finished, active building of anyone's heals (§7.10).
    for id in &ids {
        let u = &state.units[id];
        let rests = !u.is_newly_trained
            && u.hp < MAX_HP
            && u.pos
                .and_then(|p| state.building_at(p))
                .is_some_and(|b| b.is_working() && b.hp > 0);
        if rests {
            let u = state.unit_mut(*id).expect("listed above");
            u.hp = (u.hp + REST_HP).min(MAX_HP);
        }
    }
    // 4. Last turn's trainees are ready.
    for id in &ids {
        let u = state.unit_mut(*id).expect("listed above");
        if u.is_newly_trained {
            u.is_newly_trained = false;
            u.hp = (u.hp + READY_HP).min(MAX_HP);
        }
    }
    // 5. Omen, income and the unit cap (a mission script may switch income off or fix the cap).
    state.players[player.index()].omen_pct = 0;
    let switches = script::switches(state, player);
    let mut income = calculate_turn_income(state, data, player);
    if !switches.income {
        income.food = 0;
        income.gold = 0;
    }
    add_food(state, player, income.food);
    add_gold(state, player, income.gold);
    let cap = switches
        .unit_cap
        .unwrap_or_else(|| unit_cap(state, player, &income));
    let p = &mut state.players[player.index()];
    p.turn_income = income.food + income.gold;
    p.unit_cap = cap;
    resolve_research(state, data, player, events);
    // 6. Deferred completions capture their dependents; they first earn next turn.
    for id in deferred {
        complete_building(state, data, id, events);
    }
    // 7. The player's random event.
    roll_random_event(state, data, player, income.food, income.gold, events);
    // A mission's spawns now due, at the start of the human's turn.
    run_spawns(state, data, player);
    script::clear_created(state);
    // 8. Visibility, and the income line of the message log.
    refresh_visibility(state, data, events);
    message(
        state,
        events,
        player,
        MessageKind::TurnIncome {
            food: income.food,
            gold: income.gold,
        },
    );
    events.push(GameEvent::TurnStarted { player_id: player });
}

/// Ends the active player's turn and starts the next one (ARCHITECTURE.md §6.4).
pub fn end_turn(state: &mut GameState, data: &GameData, events: &mut Vec<GameEvent>) {
    let player = state.active_player;
    for u in state.units_mut() {
        u.stat_mod = None;
    }
    state.players[player.index()].turn_cost_mods.clear();
    refresh_markets(state, data, player);
    update_score(state, data, player, state.round_number);
    script::release_movers(state, player);
    events.push(GameEvent::TurnEnded { player_id: player });

    let n = state.players.len();
    let next = (1..=n)
        .map(|step| (player.index() + step) % n)
        .find(|i| state.players[*i].defeated_round.is_none())
        .map(|i| PlayerId(i as u8))
        .unwrap_or(player);
    // The day ends when the turn comes back round to the player who moves first.
    let order = |p: PlayerId| (p.index() + n - state.first_player.index()) % n;
    if order(next) <= order(player) {
        state.round_number += 1;
        let defeated: Vec<PlayerId> = state
            .players
            .iter()
            .filter(|p| p.defeated_round.is_some())
            .map(|p| p.id)
            .collect();
        for p in defeated {
            update_score(state, data, p, state.round_number - 1);
        }
        check_elimination(state, events);
        wonder_rollover(state, events);
        check_hold_out(state, events);
        check_time_limit(state, events);
    }
    if state.outcome.is_none() {
        state.active_player = next;
        start_of_turn(state, data, next, events);
    }
}
