//! Each command's checks and effects. `check` is pure and returns what `apply` needs, so the
//! checks the UI sees are exactly the ones applied.

use super::economy::{cancel_research, complete_building};
use super::mission;
use super::script;
use super::random::explore_ruin;
use super::turn::end_turn;
use super::units::{activate_power, convert, merge};
use super::world::{
    add_food, add_gold, check_elimination, destroy_building, kill_unit, message, refresh_visibility,
};
use crate::command::{Command, CommandError, RelicSource, Resource};
use crate::data::GameData;
use crate::data::ResourceCost;
use crate::data::building::BuildingKind;
use crate::data::hero_power::HeroPowerRecord;
use crate::data::map::PickupKind;
use crate::data::map::TilePos;
use crate::data::unit::{Ability, MAX_HP};
use crate::events::{AudioEvent, GameEvent, MessageKind};
use crate::modifier::{CostKind, effective_cost, repair_cost};
use crate::prng::PrngState;
use crate::state::{AttackTarget, GameState, UnitId, UnitInstance};
use crate::state::{
    BuildingId, BuildingInstance, PendingKind, PendingResearch, VictoryCondition, WonderTimer,
};
use crate::systems::building::{
    TRADE_RECEIVE, anchor_for, can_upgrade_walls, demolition, placement_valid, trade_price,
    train_cost, training_offer,
};
use crate::systems::combat::{
    BattleResult, BuildingStrike, can_attack, can_building_attack, resolve_battle,
    resolve_building_strike,
};
use crate::systems::hero::can_activate;
use crate::systems::monk::{
    MergeResult, can_capture_from_church, can_capture_from_tile, can_convert, can_donate, can_heal,
    can_merge,
};
use crate::systems::movement::{MoveError, check_path, walk_path};
use crate::systems::research::{ResearchError, can_advance, can_research};
use crate::systems::target_owner;

/// What a passed check hands to `apply`.
pub(super) enum Checked {
    Reply,
    Build {
        cost: ResourceCost,
    },
    Finish {
        building: BuildingId,
    },
    Repair {
        building: BuildingId,
        cost: ResourceCost,
    },
    Train {
        building: BuildingId,
        cost: ResourceCost,
    },
    /// The buildings to remove, dependents first, and what they give back together.
    Demolish {
        buildings: Vec<BuildingId>,
        refund: ResourceCost,
    },
    Research {
        cost: ResourceCost,
    },
    Cancel,
    AgeUp {
        cost: ResourceCost,
    },
    Move,
    Attack(Box<BattleResult>),
    BuildingAttack(Box<BuildingStrike>),
    Walls {
        cost: ResourceCost,
    },
    Trade {
        give: u32,
    },
    EndTurn,
    Wait,
    Power(Box<(HeroPowerRecord, Vec<UnitId>)>),
    Heal {
        amount: u32,
    },
    /// The roll is drawn when the order is issued; `prng` is the generator after it.
    Convert {
        success: bool,
        prng: PrngState,
    },
    Capture,
    Donate,
    Merge(MergeResult),
}

/// Gold or food per Goat and Coin pickup (REQUIREMENTS.md §4.4).
const PICKUP_AMOUNT: u32 = 100;

pub(super) fn check(
    state: &GameState,
    data: &GameData,
    cmd: &Command,
) -> Result<Checked, CommandError> {
    if state.outcome.is_some() {
        return Err(CommandError::MatchOver);
    }
    script::gate(state, cmd)?;
    match cmd {
        Command::ScriptReply { .. } => Ok(Checked::Reply),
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
            let give = trade_price(state, data, p.id);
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
        Command::Wait { unit_id } => {
            if own_unit(state, *unit_id)?.has_acted {
                return Err(MoveError::AlreadyActed.into());
            }
            Ok(Checked::Wait)
        }
        Command::BuildBuilding {
            builder_id,
            kind,
            pos,
        } => {
            own_unit(state, *builder_id)?;
            placement_valid(state, data, *builder_id, *kind, *pos)?;
            let cost = effective_cost(state, data, state.active_player, &CostKind::Build(*kind));
            afford(state, cost)?;
            Ok(Checked::Build { cost })
        }
        Command::FinishBuilding { builder_id } => {
            let u = ready_builder(state, data, *builder_id)?;
            let b = u
                .pos
                .and_then(|p| state.building_at(p))
                .filter(|b| b.owner == u.owner && !b.is_complete && !b.placed_this_turn)
                .ok_or(CommandError::NothingToFinish)?;
            Ok(Checked::Finish { building: b.id })
        }
        Command::RepairBuilding {
            builder_id,
            target_id,
        } => {
            let u = ready_builder(state, data, *builder_id)?;
            let b = state
                .buildings
                .get(target_id)
                .ok_or(CommandError::UnknownBuilding)?;
            let on_it = u.pos.and_then(|p| state.map.buildings.get(&p)) == Some(target_id);
            if !on_it || b.owner != u.owner || !b.is_working() || b.hp >= MAX_HP {
                return Err(CommandError::NothingToRepair);
            }
            let cost = repair_cost(state, data, u.owner, *target_id);
            afford(state, cost)?;
            Ok(Checked::Repair {
                building: *target_id,
                cost,
            })
        }
        Command::DemolishBuilding {
            builder_id,
            target_id,
        } => {
            let u = ready_builder(state, data, *builder_id)?;
            let on_it = u.pos.and_then(|p| state.map.buildings.get(&p)) == Some(target_id);
            let b = state
                .buildings
                .get(target_id)
                .ok_or(CommandError::UnknownBuilding)?;
            if !on_it || b.owner != u.owner {
                return Err(CommandError::NothingToDemolish);
            }
            let (buildings, refund) = demolition(state, data, *target_id);
            Ok(Checked::Demolish { buildings, refund })
        }
        Command::TrainUnit { building_id, kind } => {
            let b = own_building(state, *building_id)?;
            if !b.is_working() || b.idle {
                return Err(CommandError::BuildingNotWorking);
            }
            if state.unit_at(b.pos).is_some() {
                return Err(CommandError::TileOccupied);
            }
            if !training_offer(state, data, b).contains(kind) {
                return Err(CommandError::NotOffered);
            }
            let p = state.player(b.owner);
            if state.units.values().filter(|u| u.owner == p.id).count() as u32 >= p.unit_cap {
                return Err(CommandError::UnitCap);
            }
            let cost = train_cost(state, data, b, kind);
            afford(state, cost)?;
            Ok(Checked::Train {
                building: *building_id,
                cost,
            })
        }
        Command::BuildingAttack {
            building_id,
            target_id,
        } => {
            own_building(state, *building_id)?;
            unit_exists(state, *target_id)?;
            can_building_attack(state, data, *building_id, *target_id)?;
            Ok(Checked::BuildingAttack(Box::new(resolve_building_strike(
                state,
                data,
                *building_id,
                *target_id,
            ))))
        }
        Command::UpgradeWalls { building_id } => {
            let b = own_building(state, *building_id)?;
            let cost = can_upgrade_walls(state, b)?;
            afford(state, cost)?;
            Ok(Checked::Walls { cost })
        }
        Command::StartResearch {
            building_id,
            tech_id,
        } => {
            let b = own_building(state, *building_id)?;
            can_research(state, data, b, tech_id)?;
            let cost = effective_cost(state, data, b.owner, &CostKind::Research(*tech_id));
            afford(state, cost)?;
            Ok(Checked::Research { cost })
        }
        Command::CancelResearch => {
            let round = state.round_number;
            match &state.player(state.active_player).pending_research {
                Some(p) if p.ready_after == round => Ok(Checked::Cancel),
                _ => Err(ResearchError::NothingToCancel.into()),
            }
        }
        Command::BeginAgeAdvance => {
            let cost = can_advance(state, data, state.active_player)?;
            afford(state, cost)?;
            Ok(Checked::AgeUp { cost })
        }
        Command::ActivateHeroPower {
            hero_id,
            power_index,
        } => {
            own_unit(state, *hero_id)?;
            let (power, affected) = can_activate(state, data, *hero_id, *power_index)?;
            Ok(Checked::Power(Box::new((power.clone(), affected))))
        }
        Command::Heal {
            healer_id,
            target_id,
        } => {
            own_unit(state, *healer_id)?;
            unit_exists(state, *target_id)?;
            let amount = can_heal(state, data, *healer_id, *target_id)?;
            Ok(Checked::Heal { amount })
        }
        Command::Convert { monk_id, target_id } => {
            own_unit(state, *monk_id)?;
            unit_exists(state, *target_id)?;
            let chance = can_convert(state, data, *monk_id, *target_id)?;
            let mut prng = state.prng;
            let roll = prng.pick_one(100) as i32;
            Ok(Checked::Convert {
                success: roll < chance,
                prng,
            })
        }
        Command::CaptureRelic { monk_id, from } => {
            own_unit(state, *monk_id)?;
            match from {
                RelicSource::Tile => can_capture_from_tile(state, data, *monk_id)?,
                RelicSource::Church(church) => {
                    can_capture_from_church(state, data, *monk_id, *church)?
                }
            }
            Ok(Checked::Capture)
        }
        Command::DonateRelic { monk_id, church_id } => {
            own_unit(state, *monk_id)?;
            can_donate(state, data, *monk_id, *church_id)?;
            Ok(Checked::Donate)
        }
        Command::MergeUnit {
            initiator_id,
            target_id,
        } => {
            own_unit(state, *initiator_id)?;
            unit_exists(state, *target_id)?;
            Ok(Checked::Merge(can_merge(state, *initiator_id, *target_id)?))
        }
    }
}

fn unit_exists(state: &GameState, id: UnitId) -> Result<(), CommandError> {
    if state.units.contains_key(&id) {
        Ok(())
    } else {
        Err(CommandError::UnknownUnit)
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
        (Command::ScriptReply { yes }, Checked::Reply) => script::reply(state, *yes),
        (Command::MoveUnit { unit_id, path }, Checked::Move) => {
            if move_unit_unseen(state, data, *unit_id, path, events) {
                collect_on_stop(state, data, *unit_id, events);
            }
            refresh_visibility(state, data, events);
        }
        (Command::Attack { .. }, Checked::Attack(result)) => attack(state, data, &result, events),
        (Command::BuildingAttack { .. }, Checked::BuildingAttack(strike)) => {
            building_attack(state, data, &strike, events)
        }
        (Command::UpgradeWalls { building_id }, Checked::Walls { cost }) => {
            pay(state, cost);
            state
                .building_mut(*building_id)
                .expect("checked")
                .wall_level += 1;
        }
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
        (Command::Wait { unit_id }, Checked::Wait) => act(state, *unit_id),
        (
            Command::BuildBuilding {
                builder_id,
                kind,
                pos,
            },
            Checked::Build { cost },
        ) => {
            build(state, data, *builder_id, *kind, *pos, cost, events);
            script::note_created(state, state.active_player);
        }
        (Command::FinishBuilding { builder_id }, Checked::Finish { building }) => {
            act(state, *builder_id);
            complete_building(state, data, building, events);
            refresh_visibility(state, data, events);
        }
        (Command::RepairBuilding { builder_id, .. }, Checked::Repair { building, cost }) => {
            pay(state, cost);
            act(state, *builder_id);
            state.building_mut(building).expect("checked").hp = MAX_HP;
            mission::note_repaired(state);
        }
        (Command::DemolishBuilding { builder_id, .. }, Checked::Demolish { buildings, refund }) => {
            act(state, *builder_id);
            let owner = state.active_player;
            add_food(state, owner, refund.food);
            add_gold(state, owner, refund.gold);
            for id in buildings {
                destroy_building(state, data, id, events);
            }
            refresh_visibility(state, data, events);
            check_elimination(state, events);
        }
        (Command::TrainUnit { kind, .. }, Checked::Train { building, cost }) => {
            pay(state, cost);
            train(state, data, building, *kind);
            mission::note_trained(state, *kind);
            script::note_created(state, state.active_player);
            refresh_visibility(state, data, events);
        }
        (Command::StartResearch { tech_id, .. }, Checked::Research { cost }) => {
            pay(state, cost);
            let round = state.round_number;
            state.players[state.active_player.index()].pending_research = Some(PendingResearch {
                kind: PendingKind::Tech(*tech_id),
                ready_after: round,
                paid: cost,
            });
        }
        (Command::CancelResearch, Checked::Cancel) => cancel_research(state, state.active_player),
        (Command::BeginAgeAdvance, Checked::AgeUp { cost }) => {
            pay(state, cost);
            let round = state.round_number;
            state.players[state.active_player.index()].pending_research = Some(PendingResearch {
                kind: PendingKind::AgeAdvance,
                ready_after: round,
                paid: cost,
            });
        }
        (
            Command::ActivateHeroPower {
                hero_id,
                power_index,
            },
            Checked::Power(p),
        ) => {
            let (power, affected) = *p;
            activate_power(
                state,
                data,
                *hero_id,
                *power_index,
                &power,
                &affected,
                events,
            );
        }
        (
            Command::Heal {
                healer_id,
                target_id,
            },
            Checked::Heal { amount },
        ) => {
            act(state, *healer_id);
            let t = state.unit_mut(*target_id).expect("checked");
            t.hp = (t.hp + amount).min(MAX_HP);
            events.push(GameEvent::Audio(AudioEvent::MonkHeal {
                target_id: *target_id,
            }));
        }
        (Command::Convert { monk_id, target_id }, Checked::Convert { success, prng }) => {
            state.prng = prng;
            act(state, *monk_id);
            events.push(GameEvent::Audio(AudioEvent::MonkConvert {
                target_id: *target_id,
                success,
            }));
            if success {
                convert(state, data, *monk_id, *target_id, events);
                mission::note_converted(state);
            }
        }
        (Command::CaptureRelic { monk_id, from }, Checked::Capture) => {
            act(state, *monk_id);
            let m = state.unit_mut(*monk_id).expect("checked");
            m.carried_relic = true;
            let pos = m.pos.expect("checked");
            match from {
                RelicSource::Tile => {
                    state.set_relic(pos, false);
                }
                RelicSource::Church(church) => {
                    state.building_mut(*church).expect("checked").has_relic = false;
                }
            }
        }
        (Command::DonateRelic { monk_id, church_id }, Checked::Donate) => {
            act(state, *monk_id);
            state.unit_mut(*monk_id).expect("checked").carried_relic = false;
            state.building_mut(*church_id).expect("checked").has_relic = true;
        }
        (
            Command::MergeUnit {
                initiator_id,
                target_id,
            },
            Checked::Merge(r),
        ) => merge(state, data, *initiator_id, *target_id, r, events),
        _ => unreachable!("check returned a result for another command"),
    }
    mission::check_objectives(state, data, events);
    script::drive(state, data, events);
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

/// Moves a unit along a checked path; it may stop early before an unseen enemy (§7.8). What it
/// sees from its new tile is left to the caller's `refresh_visibility`, and what lies there to
/// `collect_on_stop`. Returns whether it stands on another tile than before.
pub(super) fn move_unit_unseen(
    state: &mut GameState,
    data: &GameData,
    id: UnitId,
    path: &[crate::data::map::TilePos],
    events: &mut Vec<GameEvent>,
) -> bool {
    let walk = walk_path(state, data, id, path);
    let from = state.units[&id].pos.expect("checked");
    state.set_unit_tile(from, None);
    state.set_unit_tile(walk.end, Some(id));
    let u = state.unit_mut(id).expect("checked");
    u.pos = Some(walk.end);
    u.has_moved = true;
    u.move_points = 0;
    if let Some(blocker) = walk.ambushed_by {
        u.has_acted = true;
        events.push(GameEvent::AmbushStop {
            unit_id: id,
            stopped_at: walk.end,
            blocker,
        });
    }
    walk.end != from
}

/// The unit's move stands: it takes the Goat or Coin on its tile, or explores the Ruin (§4.4,
/// §12.2).
fn collect_on_stop(
    state: &mut GameState,
    data: &GameData,
    id: UnitId,
    events: &mut Vec<GameEvent>,
) {
    let u = &state.units[&id];
    let (owner, pos) = (u.owner, u.pos.expect("just moved"));
    stop_on_tile(state, owner, pos);
    explore_ruin(state, data, id, pos, events);
}

/// Goat and Coin pickups trigger when a unit stops on their tile (REQUIREMENTS.md §4.4).
fn stop_on_tile(
    state: &mut GameState,
    owner: crate::state::PlayerId,
    pos: crate::data::map::TilePos,
) {
    if let Some(pickup) = state.take_pickup(pos) {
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
    let a = state.unit_mut(r.attacker).expect("checked");
    a.hp = r.attacker_new_hp;
    a.battles_entered = a.battles_entered.saturating_add(1);
    a.has_acted = true;
    a.move_points = 0;
    match r.defender {
        AttackTarget::Unit(id) => {
            let d = state.unit_mut(id).expect("checked");
            d.hp = r.defender_new_hp;
            d.battles_entered = d.battles_entered.saturating_add(1);
            state.players[attacker_owner.index()].damage_to_units += r.damage_to_defender;
        }
        AttackTarget::Building(id) => {
            state.building_mut(id).expect("checked").hp = r.defender_new_hp;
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

/// Writes a building's shot back (REQUIREMENTS.md §9.6).
fn building_attack(
    state: &mut GameState,
    data: &GameData,
    s: &BuildingStrike,
    events: &mut Vec<GameEvent>,
) {
    let b = state.building_mut(s.building).expect("checked");
    b.has_fired = true;
    let (owner, kind) = (b.owner, b.kind);
    let defender_owner = state.units[&s.target].owner;
    state.unit_mut(s.target).expect("checked").hp = s.target_new_hp;
    state.players[owner.index()].damage_to_units += s.target_hp - s.target_new_hp;
    events.push(GameEvent::Audio(AudioEvent::BuildingAttack {
        building_kind: kind,
    }));
    message(
        state,
        events,
        defender_owner,
        MessageKind::AttackOnOwn {
            attacker_owner: owner,
            target: AttackTarget::Unit(s.target),
            off_screen: false,
        },
    );
    if s.target_killed {
        events.push(GameEvent::Audio(AudioEvent::UnitDeath {
            unit_kind: state.units[&s.target].kind,
        }));
        kill_unit(state, data, s.target, events);
    }
    check_elimination(state, events);
    refresh_visibility(state, data, events);
}

fn own_building(state: &GameState, id: BuildingId) -> Result<&BuildingInstance, CommandError> {
    let b = state
        .buildings
        .get(&id)
        .ok_or(CommandError::UnknownBuilding)?;
    if b.owner != state.active_player {
        return Err(CommandError::NotYours);
    }
    Ok(b)
}

/// An own unit with BUILD that can act now.
fn ready_builder<'a>(
    state: &'a GameState,
    data: &GameData,
    id: UnitId,
) -> Result<&'a UnitInstance, CommandError> {
    let u = own_unit(state, id)?;
    if !data.units[&u.kind].abilities.contains(Ability::Build) {
        return Err(CommandError::NotABuilder);
    }
    if u.is_newly_trained {
        return Err(CommandError::NewlyTrained);
    }
    if u.has_acted {
        return Err(CommandError::AlreadyActed);
    }
    Ok(u)
}

fn afford(state: &GameState, cost: ResourceCost) -> Result<(), CommandError> {
    let p = state.player(state.active_player);
    if p.food < cost.food || p.gold < cost.gold {
        return Err(CommandError::CannotAfford {
            food: cost.food,
            gold: cost.gold,
        });
    }
    Ok(())
}

fn pay(state: &mut GameState, cost: ResourceCost) {
    let p = &mut state.players[state.active_player.index()];
    p.food -= cost.food;
    p.gold -= cost.gold;
}

/// The unit uses its action, which also ends its move.
fn act(state: &mut GameState, id: UnitId) {
    let u = state.unit_mut(id).expect("checked");
    u.has_acted = true;
    u.move_points = 0;
}

/// Places an unfinished building at 50 HP on a checked spot (REQUIREMENTS.md §5.4c).
fn build(
    state: &mut GameState,
    data: &GameData,
    builder: UnitId,
    kind: BuildingKind,
    pos: TilePos,
    cost: ResourceCost,
    events: &mut Vec<GameEvent>,
) {
    pay(state, cost);
    act(state, builder);
    let owner = state.active_player;
    let id = state.alloc_building_id();
    let anchor_id = anchor_for(state, data, owner, kind, pos);
    for tile in state.map.footprint(pos, data.buildings[&kind].footprint) {
        state.set_building_tile(tile, Some(id));
    }
    state.insert_building(BuildingInstance {
        id,
        kind,
        owner,
        hp: MAX_HP / 2,
        pos,
        has_relic: false,
        market_offer: None,
        anchor_id,
        is_complete: false,
        placed_this_turn: true,
        is_active: true,
        has_fired: false,
        wall_level: 0,
        idle: false,
    });
    if let VictoryCondition::Wonder { rounds_required } = state.config.victory_condition
        && kind == BuildingKind::Wonder
    {
        state.wonder_timers.insert(
            owner,
            WonderTimer {
                owner,
                building_id: id,
                rounds_required,
                rounds_elapsed: 0,
            },
        );
    }
    refresh_visibility(state, data, events);
}

/// A new unit on the building's tile at 50 HP, waiting for its owner's next turn (§7.6).
fn train(
    state: &mut GameState,
    data: &GameData,
    building: BuildingId,
    kind: crate::data::UnitKind,
) {
    let b = &state.buildings[&building];
    let (owner, pos) = (b.owner, b.pos);
    let id = state.alloc_unit_id();
    let ages = data.units[&kind].ages;
    state.set_unit_tile(pos, Some(id));
    state.insert_unit(UnitInstance {
        id,
        kind,
        owner,
        hp: MAX_HP / 2,
        pos: Some(pos),
        age_bits: ages,
        battles_entered: 0,
        has_moved: false,
        has_acted: false,
        move_points: 0,
        is_newly_trained: true,
        carried_relic: false,
        transport_passengers: Vec::new(),
        embarked_in: None,
        stat_mod: None,
    });
}
