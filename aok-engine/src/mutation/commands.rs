//! Each command's checks and effects. `check` is pure and returns what `apply` needs, so the
//! checks the UI sees are exactly the ones applied.

use super::turn::end_turn;
use super::world::{
    add_food, add_gold, check_elimination, destroy_building, kill_unit, message, refresh_visibility,
};
use crate::command::{Command, CommandError, Resource};
use crate::data::GameData;
use crate::data::building::BuildingKind;
use crate::data::map::PickupKind;
use crate::data::tech::TechEffect;
use crate::events::{GameEvent, MessageKind};
use crate::state::{AttackTarget, GameState, UnitId, UnitInstance};
use crate::systems::combat::{BattleResult, can_attack, resolve_battle};
use crate::systems::movement::{check_path, walk_path};
use crate::systems::target_owner;

/// What a passed check hands to `apply`.
pub(super) enum Checked {
    Move,
    Attack(Box<BattleResult>),
    Trade { give: u32 },
    EndTurn,
}

/// Gold or food per Goat and Coin pickup (REQUIREMENTS.md §4.4).
const PICKUP_AMOUNT: u32 = 100;
/// Trade: 100 received for 250 given, 25 less per improvement (REQUIREMENTS.md §6.3).
const TRADE_RECEIVE: u32 = 100;
const TRADE_BASE_GIVE: u32 = 250;
const TRADE_STEP: u32 = 25;

pub(super) fn check(
    state: &GameState,
    data: &GameData,
    cmd: &Command,
) -> Result<Checked, CommandError> {
    if state.outcome.is_some() {
        return Err(CommandError::MatchOver);
    }
    match cmd {
        Command::MoveUnit { unit_id, path } => {
            own_unit(state, *unit_id)?;
            check_path(state, data, *unit_id, path)?;
            Ok(Checked::Move)
        }
        Command::Attack {
            attacker_id,
            target,
        } => {
            own_unit(state, *attacker_id)?;
            target_exists(state, *target)?;
            can_attack(state, data, *attacker_id, *target)?;
            Ok(Checked::Attack(Box::new(resolve_battle(
                state,
                data,
                *attacker_id,
                *target,
            ))))
        }
        Command::TradeResources { receive } => {
            let p = state.player(state.active_player);
            let has_tc = state.buildings.values().any(|b| {
                b.owner == p.id && b.kind == BuildingKind::TownCenter && b.is_complete && b.hp > 0
            });
            let market = state
                .buildings
                .values()
                .any(|b| b.owner == p.id && b.kind == BuildingKind::Market && b.is_working());
            if !has_tc && !market {
                return Err(CommandError::NoTradingPost);
            }
            let techs = p
                .researched_techs
                .iter()
                .filter_map(|t| data.techs.get(t))
                .flat_map(|t| &t.effects)
                .filter(|e| matches!(e, TechEffect::TradeRateImprovement))
                .count() as u32;
            let improvements = techs + u32::from(market);
            let give = TRADE_BASE_GIVE.saturating_sub(TRADE_STEP * improvements);
            let (have, food, gold) = match receive {
                Resource::Food => (p.gold, 0, give),
                Resource::Gold => (p.food, give, 0),
            };
            if have < give {
                return Err(CommandError::CannotAfford { food, gold });
            }
            Ok(Checked::Trade { give })
        }
        Command::EndTurn => Ok(Checked::EndTurn),
        _ => Err(CommandError::NotImplemented),
    }
}

pub(super) fn apply(
    state: &mut GameState,
    data: &GameData,
    cmd: &Command,
    checked: Checked,
    events: &mut Vec<GameEvent>,
) {
    match (cmd, checked) {
        (Command::MoveUnit { unit_id, path }, Checked::Move) => {
            move_unit(state, data, *unit_id, path, events)
        }
        (Command::Attack { .. }, Checked::Attack(result)) => attack(state, data, &result, events),
        (Command::TradeResources { receive }, Checked::Trade { give }) => {
            let player = state.active_player;
            let p = &mut state.players[player.index()];
            match receive {
                Resource::Food => {
                    p.gold -= give;
                    add_food(state, player, TRADE_RECEIVE);
                }
                Resource::Gold => {
                    p.food -= give;
                    add_gold(state, player, TRADE_RECEIVE);
                }
            }
        }
        (Command::EndTurn, Checked::EndTurn) => end_turn(state, data, events),
        _ => unreachable!("check returned a result for another command"),
    }
}

fn own_unit(state: &GameState, id: UnitId) -> Result<&UnitInstance, CommandError> {
    let u = state.units.get(&id).ok_or(CommandError::UnknownUnit)?;
    if u.owner != state.active_player {
        return Err(CommandError::NotYours);
    }
    Ok(u)
}

fn target_exists(state: &GameState, target: AttackTarget) -> Result<(), CommandError> {
    match target {
        AttackTarget::Unit(id) if !state.units.contains_key(&id) => Err(CommandError::UnknownUnit),
        AttackTarget::Building(id) if !state.buildings.contains_key(&id) => {
            Err(CommandError::UnknownBuilding)
        }
        _ => Ok(()),
    }
}

/// Moves a unit along a checked path; it may stop early before an unseen enemy (§7.8).
fn move_unit(
    state: &mut GameState,
    data: &GameData,
    id: UnitId,
    path: &[crate::data::map::TilePos],
    events: &mut Vec<GameEvent>,
) {
    let walk = walk_path(state, data, id, path);
    let from = state.units[&id].pos.expect("checked");
    state.map.units.remove(&from);
    state.map.units.insert(walk.end, id);
    let u = state.units.get_mut(&id).expect("checked");
    u.pos = Some(walk.end);
    u.has_moved = true;
    u.move_points = 0;
    let owner = u.owner;
    if let Some(blocker) = walk.ambushed_by {
        u.has_acted = true;
        events.push(GameEvent::AmbushStop {
            unit_id: id,
            stopped_at: walk.end,
            blocker,
        });
    }
    if walk.end != from {
        stop_on_tile(state, owner, walk.end);
    }
    refresh_visibility(state, data, events);
}

/// Goat and Coin pickups trigger when a unit stops on their tile (REQUIREMENTS.md §4.4).
fn stop_on_tile(
    state: &mut GameState,
    owner: crate::state::PlayerId,
    pos: crate::data::map::TilePos,
) {
    if let Some(pickup) = state.map.pickups.remove(&pos) {
        match pickup {
            PickupKind::Goat => add_food(state, owner, PICKUP_AMOUNT),
            PickupKind::Coin => add_gold(state, owner, PICKUP_AMOUNT),
        }
        state.players[owner.index()].turn_income += PICKUP_AMOUNT;
    }
}

/// Writes a resolved battle back (REQUIREMENTS.md §9.4 steps 6–8, §13.4).
fn attack(state: &mut GameState, data: &GameData, r: &BattleResult, events: &mut Vec<GameEvent>) {
    let attacker_owner = state.units[&r.attacker].owner;
    let defender_owner = target_owner(state, r.defender);
    let a = state.units.get_mut(&r.attacker).expect("checked");
    a.hp = r.attacker_new_hp;
    a.battles_entered = a.battles_entered.saturating_add(1);
    a.has_acted = true;
    a.move_points = 0;
    match r.defender {
        AttackTarget::Unit(id) => {
            let d = state.units.get_mut(&id).expect("checked");
            d.hp = r.defender_new_hp;
            d.battles_entered = d.battles_entered.saturating_add(1);
            state.players[attacker_owner.index()].damage_to_units += r.damage_to_defender;
        }
        AttackTarget::Building(id) => {
            state.buildings.get_mut(&id).expect("checked").hp = r.defender_new_hp;
            state.players[attacker_owner.index()].damage_to_buildings += r.damage_to_defender;
        }
    }
    state.players[defender_owner.index()].damage_to_units += r.damage_to_attacker;
    events.extend(r.audio.iter().cloned().map(GameEvent::Audio));
    // Whether the attack was on screen is the frontend's call.
    message(
        state,
        events,
        defender_owner,
        MessageKind::AttackOnOwn {
            attacker_owner,
            target: r.defender,
            off_screen: false,
        },
    );
    if r.attacker_killed {
        kill_unit(state, data, r.attacker, events);
    }
    if r.defender_killed {
        match r.defender {
            AttackTarget::Unit(id) => kill_unit(state, data, id, events),
            AttackTarget::Building(id) => destroy_building(state, data, id, events),
        }
    }
    check_elimination(state, events);
    refresh_visibility(state, data, events);
}
