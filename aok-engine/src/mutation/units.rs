//! Hero powers, Monk actions and merging (REQUIREMENTS.md §7.9, §8, §10).

use super::world::{add_food, add_gold, check_elimination, kill_unit, refresh_visibility};
use crate::data::GameData;
use crate::data::hero_power::{HeroPowerRecord, PowerEffect};
use crate::data::unit::MAX_HP;
use crate::events::{AudioEvent, GameEvent};
use crate::state::player_state::{CostClass, TurnCostMod};
use crate::state::{GameState, StatMod, UnitId};
use crate::systems::hero::hero_civ;
use crate::systems::monk::MergeResult;
use crate::systems::movement::effective_speed;

/// Applies a checked hero power to its snapshot of affected units (ARCHITECTURE.md §8.4).
pub fn activate_power(
    state: &mut GameState,
    data: &GameData,
    hero: UnitId,
    index: u8,
    power: &HeroPowerRecord,
    affected: &[UnitId],
    events: &mut Vec<GameEvent>,
) {
    let owner = state.units[&hero].owner;
    let h = state.units.get_mut(&hero).expect("checked");
    h.has_acted = true;
    h.move_points = 0;
    let civ = hero_civ(data, &state.units[&hero].kind)
        .expect("checked")
        .clone();
    events.push(GameEvent::Audio(AudioEvent::HeroPowerActivate {
        civ,
        power_index: index,
    }));

    // ATK, DEF, move and range effects make one assigned modifier per power.
    let mut stat = StatMod {
        atk_pct: 0,
        def_pct: 0,
        move_delta: 0,
        range_delta: 0,
        vs: None,
        hero,
        power_index: index,
    };
    let mut has_stat = false;
    let mut hp_delta = 0;
    for effect in &power.effects {
        match effect {
            PowerEffect::HpDelta { amount } => hp_delta += amount,
            PowerEffect::ResourceDelta { food, gold } => {
                add_signed(state, owner, *food, *gold);
            }
            PowerEffect::PurchaseCostDelta { food, gold } => {
                let m = TurnCostMod {
                    applies_to: CostClass::Purchase,
                    food: *food,
                    gold: *gold,
                    hero,
                };
                state.players[owner.index()].turn_cost_mods.push(m);
            }
            PowerEffect::ResearchCostDelta { food, gold } => {
                let m = TurnCostMod {
                    applies_to: CostClass::Research,
                    food: *food,
                    gold: *gold,
                    hero,
                };
                state.players[owner.index()].turn_cost_mods.push(m);
            }
            PowerEffect::AtkPct { pct } => (stat.atk_pct, has_stat) = (*pct, true),
            PowerEffect::DefPct { pct } => (stat.def_pct, has_stat) = (*pct, true),
            PowerEffect::MoveDelta { delta } => (stat.move_delta, has_stat) = (*delta, true),
            PowerEffect::RangeDelta { delta } => (stat.range_delta, has_stat) = (*delta, true),
            PowerEffect::AtkVsPct { target, pct } => {
                (stat.atk_pct, stat.vs, has_stat) = (*pct, Some(target.clone()), true);
            }
        }
    }
    let mut died = false;
    for id in affected {
        if has_stat {
            state.units.get_mut(id).expect("snapshot").stat_mod = Some(stat.clone());
            if stat.move_delta != 0 {
                let speed = effective_speed(state, data, &state.units[id]);
                state.units.get_mut(id).expect("snapshot").move_points = speed;
            }
        }
        if hp_delta != 0 {
            let u = state.units.get_mut(id).expect("snapshot");
            u.hp = (u.hp as i32 + hp_delta).clamp(0, MAX_HP as i32) as u32;
            if u.hp == 0 {
                kill_unit(state, data, *id, events);
                died = true;
            }
        }
    }
    // A hero-power kill is a kill like a battle's (REQUIREMENTS.md §13.6).
    if died {
        check_elimination(state, events);
        refresh_visibility(state, data, events);
    }
}

fn add_signed(state: &mut GameState, player: crate::state::PlayerId, food: i32, gold: i32) {
    if food >= 0 {
        add_food(state, player, food as u32);
    } else {
        let p = &mut state.players[player.index()];
        p.food = p.food.saturating_sub(food.unsigned_abs());
    }
    if gold >= 0 {
        add_gold(state, player, gold as u32);
    } else {
        let p = &mut state.players[player.index()];
        p.gold = p.gold.saturating_sub(gold.unsigned_abs());
    }
}

/// The target changes sides, keeping HP, battles and any relic; it is done for this turn
/// (REQUIREMENTS.md §10.3). The unit cap is ignored.
pub fn convert(
    state: &mut GameState,
    data: &GameData,
    monk: UnitId,
    target: UnitId,
    events: &mut Vec<GameEvent>,
) {
    let new_owner = state.units[&monk].owner;
    let t = state.units.get_mut(&target).expect("checked");
    t.owner = new_owner;
    t.has_moved = true;
    t.has_acted = true;
    t.move_points = 0;
    t.stat_mod = None;
    events.push(GameEvent::UnitConverted {
        unit_id: target,
        new_owner,
    });
    check_elimination(state, events);
    refresh_visibility(state, data, events);
}

/// The initiator joins the target, which survives and is done for the turn (REQUIREMENTS.md §7.9).
/// A relic the initiator carries passes to the target, or drops if the target carries one.
pub fn merge(
    state: &mut GameState,
    data: &GameData,
    initiator: UnitId,
    target: UnitId,
    r: MergeResult,
    events: &mut Vec<GameEvent>,
) {
    let i = state.units.remove(&initiator).expect("checked");
    let pos = i.pos.expect("checked");
    state.map.units.remove(&pos);
    let t = state.units.get_mut(&target).expect("checked");
    t.hp = r.new_hp;
    t.battles_entered = r.new_battles;
    t.has_acted = true;
    t.move_points = 0;
    if i.carried_relic {
        if t.carried_relic {
            super::world::drop_relic(state, data, pos);
        } else {
            t.carried_relic = true;
        }
    }
    refresh_visibility(state, data, events);
}
