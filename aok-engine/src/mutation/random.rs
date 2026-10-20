//! Ruins and random events (REQUIREMENTS.md §12).

use super::world::{add_food, add_gold, kill_unit, message};
use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::random::RandomEventEffect;
use crate::data::unit::MAX_HP;
use crate::data::{GameData, UnitKind};
use crate::events::{GameEvent, MessageKind, RuinOutcome};
use crate::state::{GameState, MatchMode, PlayerId, UnitId, UnitInstance};
use crate::systems::movement::effective_speed;
use crate::systems::ruin::{RuinDraw, draw_ruin, nearest_free_tile};

/// A unit stopped on a Ruin: it is used up and gives one outcome (REQUIREMENTS.md §12.2).
pub fn explore_ruin(
    state: &mut GameState,
    data: &GameData,
    unit: UnitId,
    pos: TilePos,
    events: &mut Vec<GameEvent>,
) {
    if !state.map.ruins.remove(&pos) {
        return;
    }
    let owner = state.units[&unit].owner;
    let mut prng = state.prng;
    let draw = draw_ruin(state, data, owner, &mut prng);
    state.prng = prng;
    state.players[owner.index()].ruins_explored += 1;
    let outcome = match draw {
        RuinDraw::StoredFood => {
            add_food(state, owner, data.ruins.stored_food);
            RuinOutcome::StoredFood
        }
        RuinDraw::HiddenGold => {
            add_gold(state, owner, data.ruins.hidden_gold);
            RuinOutcome::HiddenGold
        }
        RuinDraw::LoyalFollower => {
            let kind = data.ruins.follower(state.player(owner).age).clone();
            let spawned = spawn_ready_unit(state, data, kind.clone(), owner, pos).map(|_| kind);
            RuinOutcome::LoyalFollower { spawned }
        }
        RuinDraw::Wisdom(tech) => {
            state.players[owner.index()]
                .researched_techs
                .insert(tech.clone());
            events.push(GameEvent::ResearchCompleted {
                player_id: owner,
                tech_id: tech.clone(),
            });
            RuinOutcome::Wisdom { granted: tech }
        }
        RuinDraw::UnitLost => {
            kill_unit(state, data, unit, events);
            RuinOutcome::UnitLost
        }
    };
    message(state, events, owner, MessageKind::RuinExplored { outcome });
}

/// A unit at full HP that can act this turn, on the nearest free tile to `near`; it ignores the
/// unit cap (REQUIREMENTS.md §12.1, §12.2). `None` if no tile is free.
pub fn spawn_ready_unit(
    state: &mut GameState,
    data: &GameData,
    kind: UnitKind,
    owner: PlayerId,
    near: TilePos,
) -> Option<UnitId> {
    let pos = nearest_free_tile(state, data, &kind, owner, near)?;
    let id = state.alloc_unit_id();
    let ages = data.units[&kind].ages;
    let mut u = UnitInstance {
        id,
        kind,
        owner,
        hp: MAX_HP,
        pos: Some(pos),
        age_bits: ages,
        battles_entered: 0,
        has_moved: false,
        has_acted: false,
        move_points: 0,
        is_newly_trained: false,
        carried_relic: false,
        transport_passengers: Vec::new(),
        embarked_in: None,
        stat_mod: None,
    };
    u.move_points = effective_speed(state, data, &u);
    state.map.units.insert(pos, id);
    state.units.insert(id, u);
    Some(id)
}

/// Start-of-turn step 6: the player's random event, if one fires (REQUIREMENTS.md §12.1).
/// `food` and `gold` are this turn's income.
pub fn roll_random_event(
    state: &mut GameState,
    data: &GameData,
    player: PlayerId,
    food: u32,
    gold: u32,
    events: &mut Vec<GameEvent>,
) {
    let table = &data.events;
    if !state.config.random_events
        || matches!(state.config.mode, MatchMode::Campaign { .. })
        || state.round_number < table.first_round
        || table.events.is_empty()
    {
        return;
    }
    let mut prng = state.prng;
    let fired = prng.roll_percent(u32::from(table.chance_pct));
    let event =
        fired.then(|| table.events[prng.pick_one(table.events.len() as u32) as usize].clone());
    state.prng = prng;
    let Some(event) = event else { return };
    match &event.effect {
        RandomEventEffect::IncomePct { food_pct, gold_pct } => {
            // Truncated toward zero; the stockpile stops at 0.
            let df = i64::from(food) * i64::from(*food_pct) / 100;
            let dg = i64::from(gold) * i64::from(*gold_pct) / 100;
            let p = &mut state.players[player.index()];
            p.turn_income = (i64::from(p.turn_income) + df + dg).max(0) as u32;
            apply_delta(&mut p.food, df);
            apply_delta(&mut p.gold, dg);
        }
        RandomEventEffect::SpawnOnTownCenters { unit } => {
            let tcs: Vec<TilePos> = state
                .buildings
                .values()
                .filter(|b| {
                    b.owner == player && b.kind == BuildingKind::TownCenter && b.is_complete
                })
                .map(|b| b.pos)
                .collect();
            for pos in tcs {
                spawn_ready_unit(state, data, unit.clone(), player, pos);
            }
        }
        RandomEventEffect::HpDeltaAllOwn { amount } => {
            let ids: Vec<UnitId> = state
                .units
                .values()
                .filter(|u| u.owner == player)
                .map(|u| u.id)
                .collect();
            for id in ids {
                let u = state.units.get_mut(&id).expect("listed");
                u.hp = (i64::from(u.hp) + i64::from(*amount)).clamp(0, i64::from(MAX_HP)) as u32;
                if u.hp == 0 {
                    kill_unit(state, data, id, events);
                }
            }
        }
        RandomEventEffect::Omen { pct } => state.players[player.index()].omen_pct = *pct,
    }
    message(
        state,
        events,
        player,
        MessageKind::RandomEvent { event: event.kind },
    );
}

fn apply_delta(stock: &mut u32, delta: i64) {
    *stock = (i64::from(*stock) + delta)
        .clamp(0, i64::from(crate::state::player_state::TREASURY_CAP)) as u32;
}
