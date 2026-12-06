//! Legal commands as fixed-size records, so a network can score each one (aok-rl/README.md,
//! "Actions"). The action space is every command `legal_commands` offers in the player's
//! belief state; the agent picks one by index.
//!
//! Each action has `ACTION_INTS` integers, `[type, item, actor_x, actor_y, target_x,
//! target_y]` (−1 for no tile), and `ACTION_FLOATS` floats, `[path length / 8, food cost / 100,
//! gold cost / 100, target HP / 100]`. The network reads the board at the actor's and the
//! target's tiles, so the tiles carry most of what an action means.
//!
//! Version 2 appends `ACTION_FLOATS_V2 − ACTION_FLOATS` outcome floats (`outcome_floats`).

use aok_engine::command::{Command, RelicSource, Resource};
use aok_engine::data::map::TilePos;
use aok_engine::data::{GameData, TechId, UnitKind};
use aok_engine::modifier::cost::{CostKind, effective_cost};
use aok_engine::state::{AttackTarget, BuildingId, GameState, UnitId};
use aok_engine::systems::building::train_cost;
use aok_engine::systems::combat::preview_battle;
use aok_engine::systems::monk::convert_chance;

use crate::encode::BUILDING_KINDS;

pub const ACTION_INTS: usize = 6;
pub const ACTION_FLOATS: usize = 4;
pub const ACTION_FLOATS_V2: usize = ACTION_FLOATS + 8;
/// Command variants (see `type_index`).
pub const ACTION_TYPES: usize = 21;

/// Item vocabulary: 0 none; then unit kinds, building kinds, techs, hero powers, resources and
/// relic sources, one range after another.
pub const UNIT_ITEMS: usize = 1;
const BUILDING_ITEMS: usize = UNIT_ITEMS + UnitKind::COUNT;
const TECH_ITEMS: usize = BUILDING_ITEMS + BUILDING_KINDS;
const POWER_ITEMS: usize = TECH_ITEMS + TechId::COUNT;
const MAX_POWERS: usize = 8;
const RESOURCE_ITEMS: usize = POWER_ITEMS + MAX_POWERS;
const RELIC_ITEMS: usize = RESOURCE_ITEMS + 2;
pub const ACTION_ITEMS: usize = RELIC_ITEMS + 2;

pub fn type_index(cmd: &Command) -> usize {
    match cmd {
        Command::MoveUnit { .. } => 0,
        Command::Attack { .. } => 1,
        Command::Heal { .. } => 2,
        Command::Convert { .. } => 3,
        Command::ActivateHeroPower { .. } => 4,
        Command::BuildBuilding { .. } => 5,
        Command::RepairBuilding { .. } => 6,
        Command::DemolishBuilding { .. } => 7,
        Command::FinishBuilding { .. } => 8,
        Command::TrainUnit { .. } => 9,
        Command::BuildingAttack { .. } => 10,
        Command::UpgradeWalls { .. } => 11,
        Command::StartResearch { .. } => 12,
        Command::CancelResearch => 13,
        Command::TradeResources { .. } => 14,
        Command::BeginAgeAdvance => 15,
        Command::MergeUnit { .. } => 16,
        Command::CaptureRelic { .. } => 17,
        Command::DonateRelic { .. } => 18,
        Command::Wait { .. } => 19,
        // Only a mission script's dialogue asks for it, and RL plays no mission scripts; sharing
        // EndTurn's index keeps the action encoding the trained models read.
        Command::EndTurn | Command::ScriptReply { .. } => 20,
    }
}

/// Encodes `cmds` into `ints` and `floats` (appended); `version` 2 adds the outcome floats.
pub fn encode_actions(
    state: &GameState,
    data: &GameData,
    cmds: &[Command],
    ints: &mut Vec<i16>,
    floats: &mut Vec<f32>,
    version: u8,
) {
    for cmd in cmds {
        let (i, f) = encode_action(state, data, cmd);
        ints.extend(i);
        floats.extend(f);
        if version >= 2 {
            floats.extend(outcome_floats(state, data, cmd));
        }
    }
}

/// What a unit or building is worth: its base cost (a hero counts 400).
fn worth(state: &GameState, data: &GameData, target: AttackTarget) -> f32 {
    match target {
        AttackTarget::Unit(id) => state.units.get(&id).map_or(0.0, |u| {
            let r = &data.units[&u.kind];
            if r.is_hero {
                400.0
            } else {
                (r.cost_food + r.cost_gold) as f32
            }
        }),
        AttackTarget::Building(id) => state.buildings.get(&id).map_or(0.0, |b| {
            let r = &data.buildings[&b.kind];
            (r.cost_food + r.cost_gold) as f32
        }),
    }
}

/// The outcome of an action, as the game shows it before it is played (REQUIREMENTS.md §9.2,
/// §10): for `Attack`, attacker and defender HP after / 100, defender destroyed, attacker
/// destroyed, worth destroyed and worth lost (cost × HP lost / 100, / 300); for `Convert`, the
/// chance; for `Heal`, the HP restored / 100. Zero elsewhere.
fn outcome_floats(state: &GameState, data: &GameData, cmd: &Command) -> [f32; 8] {
    let mut f = [0.0; 8];
    let flag = |b: bool| if b { 1.0 } else { 0.0 };
    match cmd {
        Command::Attack {
            attacker_id,
            target,
        } => {
            let exists = match target {
                AttackTarget::Unit(u) => state.units.contains_key(u),
                AttackTarget::Building(b) => state.buildings.contains_key(b),
            };
            if !state.units.contains_key(attacker_id) || !exists {
                return f;
            }
            let r = preview_battle(state, data, *attacker_id, *target);
            f[0] = r.attacker_new_hp as f32 / 100.0;
            f[1] = r.defender_new_hp as f32 / 100.0;
            f[2] = flag(r.defender_killed);
            f[3] = flag(r.attacker_killed);
            let lost = |hp: u32| hp.min(100) as f32 / 100.0;
            f[4] = worth(state, data, *target) * lost(r.damage_to_defender) / 300.0;
            f[5] = worth(state, data, AttackTarget::Unit(*attacker_id))
                * lost(r.damage_to_attacker)
                / 300.0;
        }
        Command::Convert { monk_id, target_id } => {
            if let (Some(m), Some(t)) = (state.units.get(monk_id), state.units.get(target_id)) {
                f[6] = convert_chance(state, data, m, t).clamp(0, 100) as f32 / 100.0;
            }
        }
        Command::Heal {
            healer_id,
            target_id,
        } => {
            if let (Some(h), Some(t)) = (state.units.get(healer_id), state.units.get(target_id)) {
                let amount = u32::from(data.units[&h.kind].heal_amount);
                f[7] = amount.min(100u32.saturating_sub(t.hp)) as f32 / 100.0;
            }
        }
        _ => {}
    }
    f
}

fn encode_action(
    state: &GameState,
    data: &GameData,
    cmd: &Command,
) -> ([i16; ACTION_INTS], [f32; ACTION_FLOATS]) {
    let unit_pos = |id: &UnitId| state.units.get(id).and_then(|u| u.pos);
    let unit_hp = |id: &UnitId| state.units.get(id).map(|u| u.hp);
    let building_pos = |id: &BuildingId| state.buildings.get(id).map(|b| b.pos);
    let target_of = |t: &AttackTarget| match t {
        AttackTarget::Unit(u) => (unit_pos(u), unit_hp(u)),
        AttackTarget::Building(b) => (building_pos(b), state.buildings.get(b).map(|b| b.hp)),
    };
    let player = state.active_player;
    let mut item = 0usize;
    let mut actor: Option<TilePos> = None;
    let mut target: Option<TilePos> = None;
    let mut path_len = 0usize;
    let mut cost = (0u32, 0u32);
    let mut target_hp: Option<u32> = None;
    match cmd {
        Command::MoveUnit { unit_id, path } => {
            actor = unit_pos(unit_id);
            target = path.last().copied();
            path_len = path.len();
        }
        Command::Attack {
            attacker_id,
            target: t,
        } => {
            actor = unit_pos(attacker_id);
            (target, target_hp) = target_of(t);
        }
        Command::Heal {
            healer_id: a,
            target_id: t,
        }
        | Command::Convert {
            monk_id: a,
            target_id: t,
        }
        | Command::MergeUnit {
            initiator_id: a,
            target_id: t,
        } => {
            actor = unit_pos(a);
            target = unit_pos(t);
            target_hp = unit_hp(t);
        }
        Command::ActivateHeroPower {
            hero_id,
            power_index,
        } => {
            actor = unit_pos(hero_id);
            item = POWER_ITEMS + usize::from(*power_index).min(MAX_POWERS - 1);
        }
        Command::BuildBuilding {
            builder_id,
            kind,
            pos,
        } => {
            actor = unit_pos(builder_id);
            target = Some(*pos);
            item = BUILDING_ITEMS + *kind as usize;
            let c = effective_cost(state, data, player, &CostKind::Build(*kind));
            cost = (c.food, c.gold);
        }
        Command::RepairBuilding {
            builder_id,
            target_id,
        }
        | Command::DemolishBuilding {
            builder_id,
            target_id,
        } => {
            actor = unit_pos(builder_id);
            target = building_pos(target_id);
            target_hp = state.buildings.get(target_id).map(|b| b.hp);
        }
        Command::FinishBuilding { builder_id } => actor = unit_pos(builder_id),
        Command::TrainUnit { building_id, kind } => {
            actor = building_pos(building_id);
            item = UNIT_ITEMS + kind.index();
            if let Some(b) = state.buildings.get(building_id) {
                let c = train_cost(state, data, b, kind);
                cost = (c.food, c.gold);
            }
        }
        Command::BuildingAttack {
            building_id,
            target_id,
        } => {
            actor = building_pos(building_id);
            target = unit_pos(target_id);
            target_hp = unit_hp(target_id);
        }
        Command::UpgradeWalls { building_id } => actor = building_pos(building_id),
        Command::StartResearch {
            building_id,
            tech_id,
        } => {
            actor = building_pos(building_id);
            item = TECH_ITEMS + tech_id.index();
            let c = effective_cost(state, data, player, &CostKind::Research(*tech_id));
            cost = (c.food, c.gold);
        }
        Command::TradeResources { receive } => {
            item = RESOURCE_ITEMS
                + match receive {
                    Resource::Food => 0,
                    Resource::Gold => 1,
                };
        }
        Command::BeginAgeAdvance => {
            if let Some(r) = data.age_advance_from(state.player(player).age) {
                cost = (r.cost_food, r.cost_gold);
            }
        }
        Command::CaptureRelic { monk_id, from } => {
            actor = unit_pos(monk_id);
            match from {
                RelicSource::Tile => item = RELIC_ITEMS,
                RelicSource::Church(b) => {
                    item = RELIC_ITEMS + 1;
                    target = building_pos(b);
                }
            }
        }
        Command::DonateRelic { monk_id, church_id } => {
            actor = unit_pos(monk_id);
            target = building_pos(church_id);
        }
        Command::Wait { unit_id } => actor = unit_pos(unit_id),
        Command::CancelResearch | Command::EndTurn | Command::ScriptReply { .. } => {}
    }
    let xy = |p: Option<TilePos>| p.map_or((-1, -1), |p| (p.x as i16, p.y as i16));
    let (ax, ay) = xy(actor);
    let (tx, ty) = xy(target);
    (
        [type_index(cmd) as i16, item as i16, ax, ay, tx, ty],
        [
            path_len as f32 / 8.0,
            cost.0 as f32 / 100.0,
            cost.1 as f32 / 100.0,
            target_hp.map_or(0.0, |h| h as f32 / 100.0),
        ],
    )
}

/// The index of `wanted` in `cmds`: the same command, or for a move the move of the same unit
/// to the same tile (paths may differ).
pub fn find_command(cmds: &[Command], wanted: &Command) -> Option<usize> {
    cmds.iter().position(|c| c == wanted).or_else(|| {
        let Command::MoveUnit { unit_id, path } = wanted else {
            return None;
        };
        cmds.iter().position(|c| {
            matches!(c, Command::MoveUnit { unit_id: u, path: p }
                if u == unit_id && p.last() == path.last())
        })
    })
}
