//! Read-only queries for the frontend and the AI (ARCHITECTURE.md §13.2). Every answer goes
//! through `validate_command`, so what is offered is exactly what `apply_command` accepts.

use crate::command::{Command, CommandError, RelicSource, Resource};
use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::unit::Ability;
use crate::data::{GameData, ResourceCost, UnitKind};
use crate::mutation::validate_command;
use crate::state::{AttackTarget, BuildingId, GameState, UnitId};
use crate::systems::building::{train_cost, training_offer};
use crate::systems::hero::{HeroPowerError, can_activate, hero_civ};
use crate::systems::movement::{can_move, reachable_paths};
use crate::systems::target_tiles;

fn ok(state: &GameState, data: &GameData, cmd: &Command) -> bool {
    validate_command(state, data, cmd).is_ok()
}

/// Everything the unit may attack now.
pub fn attack_targets(state: &GameState, data: &GameData, unit: UnitId) -> Vec<AttackTarget> {
    let units = state.units.keys().map(|id| AttackTarget::Unit(*id));
    let buildings = state.buildings.keys().map(|id| AttackTarget::Building(*id));
    units
        .chain(buildings)
        .filter(|t| {
            ok(
                state,
                data,
                &Command::Attack {
                    attacker_id: unit,
                    target: *t,
                },
            )
        })
        .collect()
}

/// Every enemy unit the building may fire at now (building attacks option).
pub fn building_attack_targets(
    state: &GameState,
    data: &GameData,
    building: BuildingId,
) -> Vec<UnitId> {
    if !state.config.building_attacks
        || data.buildings[&state.buildings[&building].kind].attack_stat == 0
    {
        return Vec::new();
    }
    state
        .units
        .keys()
        .copied()
        .filter(|t| {
            ok(
                state,
                data,
                &Command::BuildingAttack {
                    building_id: building,
                    target_id: *t,
                },
            )
        })
        .collect()
}

/// Anchors whose footprint holds the builder's tile: its tile, and for a 2×2 the three others.
/// The anchors a builder could use for `kind`: its own tile, or for a 2×2 each anchor whose
/// footprint covers that tile. Nothing else is checked.
pub fn build_anchors(
    state: &GameState,
    data: &GameData,
    builder: UnitId,
    kind: BuildingKind,
) -> Vec<TilePos> {
    let Some(pos) = state.units[&builder].pos else {
        return Vec::new();
    };
    if data.buildings[&kind].footprint == 1 {
        return vec![pos];
    }
    [(0, 0), (1, 0), (1, 1), (0, 1)]
        .iter()
        .filter_map(|(dx, dy)| {
            let p = TilePos::new(pos.x.checked_add(*dx)?, pos.y.checked_add(*dy)?);
            state.map.in_bounds(p).then_some(p)
        })
        .collect()
}

/// The anchors where the builder may place `kind` now (affordability included).
pub fn build_positions(
    state: &GameState,
    data: &GameData,
    builder: UnitId,
    kind: BuildingKind,
) -> Vec<TilePos> {
    build_anchors(state, data, builder, kind)
        .into_iter()
        .filter(|p| {
            ok(
                state,
                data,
                &Command::BuildBuilding {
                    builder_id: builder,
                    kind,
                    pos: *p,
                },
            )
        })
        .collect()
}

/// Each of the hero's powers, with the units it would affect or why it cannot be used.
pub fn hero_powers(
    state: &GameState,
    data: &GameData,
    hero: UnitId,
) -> Vec<(u8, Result<Vec<UnitId>, HeroPowerError>)> {
    let Some(civ) = hero_civ(data, &state.units[&hero].kind) else {
        return Vec::new();
    };
    let count = data.hero_powers.get(civ).map_or(0, Vec::len) as u8;
    (0..count)
        .map(|i| {
            (
                i,
                can_activate(state, data, hero, i).map(|(_, units)| units),
            )
        })
        .collect()
}

/// What the building offers, with each price and whether it can be bought now.
pub fn train_options(
    state: &GameState,
    data: &GameData,
    building: BuildingId,
) -> Vec<(UnitKind, ResourceCost, Result<(), CommandError>)> {
    let b = &state.buildings[&building];
    training_offer(state, data, b)
        .into_iter()
        .map(|kind| {
            let cost = train_cost(state, data, b, &kind);
            let check = validate_command(
                state,
                data,
                &Command::TrainUnit {
                    building_id: building,
                    kind,
                },
            );
            (kind, cost, check)
        })
        .collect()
}

/// Every command the active player may issue now, `EndTurn` last. Moves are one per reachable
/// tile, on the cheapest path.
pub fn legal_commands(state: &GameState, data: &GameData) -> Vec<Command> {
    let player = state.active_player;
    let mut out = Vec::new();
    if state.outcome.is_some() {
        return out;
    }
    let mut push = |cmd: Command| {
        if ok(state, data, &cmd) {
            out.push(cmd);
        }
    };
    let own_units: Vec<UnitId> = state
        .units
        .values()
        .filter(|u| u.owner == player)
        .map(|u| u.id)
        .collect();
    for &id in &own_units {
        let u = &state.units[&id];
        let Some(pos) = u.pos else { continue };
        if can_move(state, id).is_ok() {
            for path in reachable_paths(state, data, id).into_values() {
                push(Command::MoveUnit { unit_id: id, path });
            }
        }
        for t in state
            .units
            .keys()
            .map(|t| AttackTarget::Unit(*t))
            .chain(state.buildings.keys().map(|b| AttackTarget::Building(*b)))
        {
            if target_tiles(state, data, t)
                .iter()
                .any(|p| state.map.manhattan(*p, pos) <= 8)
            {
                push(Command::Attack {
                    attacker_id: id,
                    target: t,
                });
            }
        }
        for (other, o) in &state.units {
            let Some(opos) = o.pos else { continue };
            let d = state.map.manhattan(pos, opos);
            if d <= 1 {
                push(Command::Heal {
                    healer_id: id,
                    target_id: *other,
                });
                push(Command::MergeUnit {
                    initiator_id: id,
                    target_id: *other,
                });
            }
            if d <= 2 {
                push(Command::Convert {
                    monk_id: id,
                    target_id: *other,
                });
            }
        }
        if hero_civ(data, &u.kind).is_some() {
            for (i, r) in hero_powers(state, data, id) {
                if r.is_ok() {
                    push(Command::ActivateHeroPower {
                        hero_id: id,
                        power_index: i,
                    });
                }
            }
        }
        let builder = data.units[&u.kind].abilities.contains(Ability::Build);
        for &kind in data.buildings.keys().filter(|_| builder && !u.has_acted) {
            for p in build_anchors(state, data, id, kind) {
                push(Command::BuildBuilding {
                    builder_id: id,
                    kind,
                    pos: p,
                });
            }
        }
        push(Command::FinishBuilding { builder_id: id });
        push(Command::Wait { unit_id: id });
        push(Command::CaptureRelic {
            monk_id: id,
            from: RelicSource::Tile,
        });
        if let Some(&b) = state.map.buildings.get(&pos) {
            push(Command::RepairBuilding {
                builder_id: id,
                target_id: b,
            });
            push(Command::DemolishBuilding {
                builder_id: id,
                target_id: b,
            });
            push(Command::CaptureRelic {
                monk_id: id,
                from: RelicSource::Church(b),
            });
            push(Command::DonateRelic {
                monk_id: id,
                church_id: b,
            });
        }
    }
    let own_buildings: Vec<BuildingId> = state
        .buildings
        .values()
        .filter(|b| b.owner == player)
        .map(|b| b.id)
        .collect();
    for &id in &own_buildings {
        for kind in training_offer(state, data, &state.buildings[&id]) {
            push(Command::TrainUnit {
                building_id: id,
                kind,
            });
        }
        for target in building_attack_targets(state, data, id) {
            push(Command::BuildingAttack {
                building_id: id,
                target_id: target,
            });
        }
        push(Command::UpgradeWalls { building_id: id });
        let kind = state.buildings[&id].kind;
        for tech in data.techs.values().filter(|t| t.building == kind) {
            push(Command::StartResearch {
                building_id: id,
                tech_id: tech.id,
            });
        }
    }
    push(Command::BeginAgeAdvance);
    push(Command::CancelResearch);
    push(Command::TradeResources {
        receive: Resource::Food,
    });
    push(Command::TradeResources {
        receive: Resource::Gold,
    });
    push(Command::EndTurn);
    out
}
