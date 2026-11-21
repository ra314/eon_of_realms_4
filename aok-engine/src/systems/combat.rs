//! Battles (REQUIREMENTS.md §9, ARCHITECTURE.md §8.3; the ROM's `Combat::ResolveBattle`,
//! `ROM Findings/ALL.md` T2). Pure: `resolve_battle` predicts the outcome, and the preview shows
//! exactly what the apply step will write.

use super::movement::tile_move_cost;
use super::{target_hp, target_owner, target_tiles, visible_to};
use crate::data::GameData;
use crate::data::unit::{Ability, MAX_HP, UnitType};
use crate::events::AudioEvent;
use crate::modifier::{
    ModifierSource, atk_modifiers, base_stats, def_modifiers, effective_atk, effective_def,
    effective_range, ribbons,
};
use crate::state::{AttackTarget, BuildingId, GameState, UnitId};
use serde::{Deserialize, Serialize};

const ZEAL_HEAL: u32 = 15;

/// Why a unit cannot attack a target (REQUIREMENTS.md §9.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum AttackError {
    #[error("the unit has already acted this turn")]
    AlreadyActed,
    #[error("a newly trained unit cannot act until its owner's next turn")]
    NewlyTrained,
    #[error("this unit cannot attack after moving")]
    MovedThisTurn,
    #[error("this unit has no attack")]
    NoAttack,
    #[error("the unit is not on the map")]
    NotOnMap,
    #[error("the target is friendly")]
    Friendly,
    #[error("the target is already destroyed")]
    TargetDead,
    #[error("the target is not visible")]
    NotVisible,
    #[error("the target is out of range")]
    OutOfRange,
    #[error("the target is too close")]
    TooClose,
    #[error("this unit can only attack units")]
    UnitsOnly,
    #[error("this unit can only attack buildings")]
    BuildingsOnly,
    #[error("this unit cannot attack onto terrain it cannot enter")]
    Terrain,
    #[error("walls: only siege can attack this Town Center from beyond an adjacent tile")]
    Walled,
    #[error("a unit stands on this building: attack the unit")]
    Shielded,
}

/// Whether `attacker` may start an attack on `target` now (REQUIREMENTS.md §9.1). Ownership and
/// turn order are the command layer's checks.
pub fn can_attack(
    state: &GameState,
    data: &GameData,
    attacker: UnitId,
    target: AttackTarget,
) -> Result<(), AttackError> {
    let a = &state.units[&attacker];
    let rec = &data.units[&a.kind];
    if a.has_acted {
        return Err(AttackError::AlreadyActed);
    }
    if a.is_newly_trained {
        return Err(AttackError::NewlyTrained);
    }
    if a.has_moved && rec.abilities.contains(Ability::NoMoveAndAttack) {
        return Err(AttackError::MovedThisTurn);
    }
    can_target(state, data, attacker, target, false)
}

/// The ROM's `CombatUnit::CanTarget`: everything but the action checks. A counter uses it with
/// `is_counter = true`, which skips the melee terrain rule.
pub fn can_target(
    state: &GameState,
    data: &GameData,
    unit: UnitId,
    target: AttackTarget,
    is_counter: bool,
) -> Result<(), AttackError> {
    let u = &state.units[&unit];
    let rec = &data.units[&u.kind];
    let Some(pos) = u.pos else {
        return Err(AttackError::NotOnMap);
    };
    if state.are_friendly(u.owner, target_owner(state, target)) {
        return Err(AttackError::Friendly);
    }
    if target_hp(state, target) == 0 {
        return Err(AttackError::TargetDead);
    }
    // Base ATK 0 (heroes store 0 here but take theirs from the civ record).
    if rec.attack_stat == 0 && !rec.is_hero {
        return Err(AttackError::NoAttack);
    }
    let tiles = target_tiles(state, data, target);
    if tiles.is_empty() {
        return Err(AttackError::NotOnMap); // embarked: only the transport can be attacked
    }
    if !tiles.iter().any(|t| visible_to(state, u.owner, *t)) {
        return Err(AttackError::NotVisible);
    }
    // A unit standing on a building shields it: the unit is the only target there, so
    // BUILDINGS_ONLY units cannot strike that tile at all.
    if matches!(target, AttackTarget::Building(_))
        && tiles.iter().any(|t| state.map.units.contains_key(t))
    {
        return Err(AttackError::Shielded);
    }
    // A 2×2 building is in range when any of its tiles is.
    let dist = tiles
        .iter()
        .map(|t| state.map.manhattan(pos, *t))
        .min()
        .unwrap_or(u32::MAX);
    if dist > effective_range(state, data, unit) {
        return Err(AttackError::OutOfRange);
    }
    // Town Center walls force all but siege to close in (REQUIREMENTS.md §5.12).
    if dist > 1
        && rec.unit_type != UnitType::Siege
        && let AttackTarget::Building(b) = target
        && state.buildings[&b].wall_level > 0
    {
        return Err(AttackError::Walled);
    }
    if rec.abilities.contains(Ability::MinRange2) && dist < 2 {
        return Err(AttackError::TooClose);
    }
    let is_unit = matches!(target, AttackTarget::Unit(_));
    if rec.abilities.contains(Ability::UnitsOnly) && !is_unit {
        return Err(AttackError::UnitsOnly);
    }
    if rec.abilities.contains(Ability::BuildingsOnly) && is_unit {
        return Err(AttackError::BuildingsOnly);
    }
    let melee_mounted_or_siege =
        rec.attack_range == 1 && matches!(rec.unit_type, UnitType::Cav | UnitType::Siege);
    if !is_counter
        && melee_mounted_or_siege
        && tiles
            .iter()
            .all(|t| tile_move_cost(state, data, rec, *t).is_none())
    {
        return Err(AttackError::Terrain);
    }
    Ok(())
}

/// One strike of a battle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strike {
    /// True for the defender's strikes.
    pub by_defender: bool,
    /// The striker's battle HP used for the damage (100 with FRENZY).
    pub striker_hp: u32,
    pub atk: u32,
    pub def: u32,
    pub damage: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BattleResult {
    pub attacker: UnitId,
    pub defender: AttackTarget,
    pub strikes: Vec<Strike>,
    pub defender_countered: bool,
    pub defender_struck_first: bool,
    /// HP each side gained from ZEAL.
    pub attacker_zeal: u32,
    pub defender_zeal: u32,
    pub attacker_new_hp: u32,
    pub defender_new_hp: u32,
    pub attacker_killed: bool,
    pub defender_killed: bool,
    /// Units whose ribbon count goes up (both participants' `battles_entered` += 1).
    pub ribbons_earned: Vec<UnitId>,
    /// HP the attacker took off the defender, for the attacker's owner's score: start − final
    /// HP plus the defender's ZEAL heal (REQUIREMENTS.md §13.4).
    pub damage_to_defender: u32,
    /// Likewise, for the defender's owner (always damage to a unit).
    pub damage_to_attacker: u32,
    pub breakdown: BattleBreakdown,
    pub audio: Vec<AudioEvent>,
}

/// The pre-battle preview (REQUIREMENTS.md §9.2, ARCHITECTURE.md §18.4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BattleBreakdown {
    pub attacker: SideBreakdown,
    pub defender: SideBreakdown,
    pub favorability: Favorability,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SideBreakdown {
    pub current_hp: u32,
    pub predicted_hp: u32,
    /// For the side's first strike; 0 for a building or a side that does not strike.
    pub effective_atk: u32,
    pub effective_def: u32,
    /// ATK and DEF before the modifiers (0 ATK for a building), so the gain can be shown.
    #[serde(default)]
    pub base_atk: u32,
    #[serde(default)]
    pub base_def: u32,
    pub atk_modifiers: Vec<ModifierSource>,
    pub def_modifiers: Vec<ModifierSource>,
    pub strikes_first: bool,
}

/// The combat advisor icon: which side loses less HP. A UI hint only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Favorability {
    Favorable,
    Unfavorable,
    Even,
}

/// Unit A has first strike over unit B (the ROM's `Combat::HasFirstStrikeOver`).
fn first_strike_over(state: &GameState, data: &GameData, a: UnitId, b: UnitId) -> bool {
    let ra = &data.units[&state.units[&a].kind];
    let rb = &data.units[&state.units[&b].kind];
    let b_fs = rb.abilities.contains(Ability::FirstStrike);
    let b_base_range = i32::from(rb.attack_range)
        + state.units[&b]
            .stat_mod
            .as_ref()
            .map_or(0, |m| m.range_delta);
    (ra.abilities.contains(Ability::FirstStrike) && !b_fs)
        || (ra.abilities.contains(Ability::Skirmish) && b_base_range <= 1 && !b_fs)
        || (ra.abilities.contains(Ability::AntiCavalry) && rb.unit_type == UnitType::Cav)
}

/// `max(1, atk × hp / (2 × def))`; 0 when the striker is at 0 HP (REQUIREMENTS.md §9.3).
fn damage(atk: u32, hp: u32, def: u32) -> u32 {
    if hp == 0 {
        return 0;
    }
    // A DEF of 0 (−100% or worse) would divide by zero; treat it as 1.
    (u64::from(atk) * u64::from(hp) / (2 * u64::from(def.max(1)))).max(1) as u32
}

/// The battle `attacker` would fight against `defender` now (REQUIREMENTS.md §9.4). Does not check
/// that the attack is allowed (`can_attack`).
pub fn resolve_battle(
    state: &GameState,
    data: &GameData,
    attacker: UnitId,
    defender: AttackTarget,
) -> BattleResult {
    let a = &state.units[&attacker];
    let arec = &data.units[&a.kind];
    let a0 = a.hp as i32;
    let d0 = target_hp(state, defender) as i32;
    let (mut a_hp, mut d_hp) = (a0, d0);

    let def_unit = match defender {
        AttackTarget::Unit(id) => Some(id),
        AttackTarget::Building(_) => None,
    };
    let can_counter = def_unit.is_some_and(|d| {
        let rec = &data.units[&state.units[&d].kind];
        !rec.abilities.contains(Ability::NoCounterattack)
            && can_target(state, data, d, AttackTarget::Unit(attacker), true).is_ok()
    });
    let defender_first = can_counter
        && def_unit.is_some_and(|d| {
            first_strike_over(state, data, d, attacker)
                && !first_strike_over(state, data, attacker, d)
        });
    let rapid = arec.abilities.contains(Ability::RapidFire);

    let mut strikes = Vec::new();
    // Each strike recomputes ATK and DEF; HP is the battle-local value except where noted.
    let attacker_strikes = |hp: i32, strikes: &mut Vec<Strike>| -> i32 {
        let frenzy = arec.abilities.contains(Ability::Frenzy);
        let hp = if hp < 1 {
            0
        } else if frenzy {
            MAX_HP
        } else {
            hp as u32
        };
        let atk = effective_atk(state, data, attacker, Some(defender), false);
        let def = effective_def(state, data, defender, Some(attacker));
        let dmg = damage(atk, hp, def);
        strikes.push(Strike {
            by_defender: false,
            striker_hp: hp,
            atk,
            def,
            damage: dmg,
        });
        dmg as i32
    };
    let defender_strikes = |hp: i32, strikes: &mut Vec<Strike>| -> i32 {
        let d = def_unit.expect("only units counter");
        let drec = &data.units[&state.units[&d].kind];
        let hp = if hp < 1 {
            0
        } else if drec.abilities.contains(Ability::Frenzy) {
            MAX_HP
        } else {
            hp as u32
        };
        let atk = effective_atk(state, data, d, Some(AttackTarget::Unit(attacker)), true);
        let def = effective_def(state, data, AttackTarget::Unit(attacker), Some(d));
        let dmg = damage(atk, hp, def);
        strikes.push(Strike {
            by_defender: true,
            striker_hp: hp,
            atk,
            def,
            damage: dmg,
        });
        dmg as i32
    };

    if !can_counter {
        d_hp -= attacker_strikes(a0, &mut strikes);
        if rapid {
            d_hp -= attacker_strikes(a0, &mut strikes);
        }
    } else if defender_first {
        a_hp -= defender_strikes(d0, &mut strikes);
        if a_hp >= 0 {
            d_hp -= attacker_strikes(a_hp, &mut strikes);
        }
    } else {
        d_hp -= attacker_strikes(a0, &mut strikes);
        if d_hp >= 0 {
            a_hp -= defender_strikes(d_hp, &mut strikes);
        }
        if a_hp >= 0 && rapid {
            d_hp -= attacker_strikes(a_hp, &mut strikes);
        }
    }

    // ZEAL: the attacker heals only if the defender could counter; a unit defender always.
    let max = MAX_HP as i32;
    let mut attacker_zeal = 0;
    if a_hp > 0 && can_counter && arec.abilities.contains(Ability::Zeal) {
        attacker_zeal = (a_hp + ZEAL_HEAL as i32).min(max) - a_hp;
        a_hp += attacker_zeal;
    }
    let mut defender_zeal = 0;
    if let Some(d) = def_unit
        && d_hp > 0
        && data.units[&state.units[&d].kind]
            .abilities
            .contains(Ability::Zeal)
    {
        defender_zeal = (d_hp + ZEAL_HEAL as i32).min(max) - d_hp;
        d_hp += defender_zeal;
    }
    let a_new = a_hp.max(0) as u32;
    let d_new = d_hp.max(0) as u32;

    let mut ribbons_earned = Vec::new();
    for id in std::iter::once(attacker).chain(def_unit) {
        let mut u = state.units[&id].clone();
        let rec = &data.units[&u.kind];
        let before = ribbons(&u, rec);
        u.battles_entered = u.battles_entered.saturating_add(1);
        if ribbons(&u, rec) > before {
            ribbons_earned.push(id);
        }
    }

    let mut audio = vec![AudioEvent::UnitAttack {
        attacker_kind: a.kind,
    }];
    if a_new == 0 {
        audio.push(AudioEvent::UnitDeath { unit_kind: a.kind });
    }
    if d_new == 0 {
        audio.push(match defender {
            AttackTarget::Unit(id) => AudioEvent::UnitDeath {
                unit_kind: state.units[&id].kind,
            },
            AttackTarget::Building(id) => AudioEvent::BuildingDestroy {
                building_kind: state.buildings[&id].kind,
            },
        });
    }

    let first = |by_defender: bool| strikes.iter().find(|s| s.by_defender == by_defender);
    let side = |is_attacker: bool| {
        let (cur, new) = if is_attacker {
            (a0 as u32, a_new)
        } else {
            (d0 as u32, d_new)
        };
        let strike = first(!is_attacker);
        let (atk_mods, def_mods) = if is_attacker {
            (
                atk_modifiers(state, data, attacker, Some(defender), false),
                def_modifiers(state, data, AttackTarget::Unit(attacker), def_unit),
            )
        } else {
            (
                def_unit.map_or_else(Vec::new, |d| {
                    atk_modifiers(state, data, d, Some(AttackTarget::Unit(attacker)), true)
                }),
                def_modifiers(state, data, defender, Some(attacker)),
            )
        };
        let def_value = if is_attacker {
            effective_def(state, data, AttackTarget::Unit(attacker), def_unit)
        } else {
            effective_def(state, data, defender, Some(attacker))
        };
        let (base_atk, base_def) = if is_attacker {
            base_stats(state, data, a)
        } else {
            match defender {
                AttackTarget::Unit(id) => base_stats(state, data, &state.units[&id]),
                AttackTarget::Building(id) => {
                    (0, data.buildings[&state.buildings[&id].kind].defense_stat)
                }
            }
        };
        SideBreakdown {
            current_hp: cur,
            base_atk,
            base_def,
            predicted_hp: new,
            effective_atk: strike.map_or(0, |s| s.atk),
            effective_def: def_value,
            atk_modifiers: atk_mods,
            def_modifiers: def_mods,
            strikes_first: if is_attacker {
                !defender_first
            } else {
                defender_first
            },
        }
    };
    let attacker_side = side(true);
    let defender_side = side(false);
    let lost_a = a0 as u32 - a_new.min(a0 as u32);
    let lost_d = d0 as u32 - d_new.min(d0 as u32);
    let favorability = match lost_d.cmp(&lost_a) {
        std::cmp::Ordering::Greater => Favorability::Favorable,
        std::cmp::Ordering::Less => Favorability::Unfavorable,
        std::cmp::Ordering::Equal => Favorability::Even,
    };

    BattleResult {
        attacker,
        defender,
        defender_countered: strikes.iter().any(|s| s.by_defender),
        defender_struck_first: defender_first,
        strikes,
        attacker_zeal: attacker_zeal as u32,
        defender_zeal: defender_zeal as u32,
        attacker_new_hp: a_new,
        defender_new_hp: d_new,
        attacker_killed: a_new == 0,
        defender_killed: d_new == 0,
        ribbons_earned,
        damage_to_defender: (d0 - d_new as i32 + defender_zeal).max(0) as u32,
        damage_to_attacker: (a0 - a_new as i32 + attacker_zeal).max(0) as u32,
        breakdown: BattleBreakdown {
            attacker: attacker_side,
            defender: defender_side,
            favorability,
        },
        audio,
    }
}

/// The preview is the battle itself: nothing is written until the apply step.
pub fn preview_battle(
    state: &GameState,
    data: &GameData,
    attacker: UnitId,
    defender: AttackTarget,
) -> BattleResult {
    resolve_battle(state, data, attacker, defender)
}

impl BattleResult {
    /// The defender's predicted HP change, for UIs.
    pub fn defender_hp_delta(&self) -> i32 {
        self.defender_new_hp as i32 - self.breakdown.defender.current_hp as i32
    }

    /// The attacker's predicted HP change.
    pub fn attacker_hp_delta(&self) -> i32 {
        self.attacker_new_hp as i32 - self.breakdown.attacker.current_hp as i32
    }
}

/// Why a building cannot fire at a unit (REQUIREMENTS.md §9.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum BuildingAttackError {
    #[error("building attacks are off in this match")]
    Disabled,
    #[error("this building has no attack")]
    NoAttack,
    #[error("the building must be completed and active")]
    NotWorking,
    #[error("the building has already fired this turn")]
    AlreadyFired,
    #[error("the target is friendly")]
    Friendly,
    #[error("the target is not on the map")]
    NotOnMap,
    #[error("the target is not visible")]
    NotVisible,
    #[error("the target is out of range")]
    OutOfRange,
}

/// The ROM's unused `DefensiveBuilding::CanTarget`: whether `building` may fire at `target` now.
/// Ownership and turn order are the command layer's checks.
pub fn can_building_attack(
    state: &GameState,
    data: &GameData,
    building: BuildingId,
    target: UnitId,
) -> Result<(), BuildingAttackError> {
    if !state.config.building_attacks {
        return Err(BuildingAttackError::Disabled);
    }
    let b = &state.buildings[&building];
    let rec = &data.buildings[&b.kind];
    if rec.attack_stat == 0 || rec.attack_range == 0 {
        return Err(BuildingAttackError::NoAttack);
    }
    if !b.is_working() || b.hp == 0 {
        return Err(BuildingAttackError::NotWorking);
    }
    if b.has_fired {
        return Err(BuildingAttackError::AlreadyFired);
    }
    let t = &state.units[&target];
    if state.are_friendly(b.owner, t.owner) {
        return Err(BuildingAttackError::Friendly);
    }
    let Some(pos) = t.pos else {
        return Err(BuildingAttackError::NotOnMap);
    };
    if t.hp == 0 {
        return Err(BuildingAttackError::NotOnMap);
    }
    if !visible_to(state, b.owner, pos) {
        return Err(BuildingAttackError::NotVisible);
    }
    let dist = target_tiles(state, data, AttackTarget::Building(building))
        .into_iter()
        .map(|p| state.map.manhattan(p, pos))
        .min()
        .unwrap_or(u32::MAX);
    if dist > u32::from(rec.attack_range) {
        return Err(BuildingAttackError::OutOfRange);
    }
    Ok(())
}

/// A building's shot: one strike, never countered (the ROM's `DefensiveBuilding::ComputeStrike`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildingStrike {
    pub building: BuildingId,
    pub target: UnitId,
    /// The building's ATK; like a unit's, the damage scales with the building's HP.
    pub atk: u32,
    pub def: u32,
    pub def_modifiers: Vec<ModifierSource>,
    pub damage: u32,
    pub target_hp: u32,
    pub target_new_hp: u32,
    pub target_killed: bool,
}

/// What `building` firing at `target` would do now. Does not check that it may
/// (`can_building_attack`).
pub fn resolve_building_strike(
    state: &GameState,
    data: &GameData,
    building: BuildingId,
    target: UnitId,
) -> BuildingStrike {
    let b = &state.buildings[&building];
    let atk = data.buildings[&b.kind].attack_stat;
    let def_mods = def_modifiers(state, data, AttackTarget::Unit(target), None);
    let def = effective_def(state, data, AttackTarget::Unit(target), None);
    let hp = state.units[&target].hp;
    let dmg = damage(atk, b.hp, def);
    let new_hp = hp.saturating_sub(dmg);
    BuildingStrike {
        building,
        target,
        atk,
        def,
        def_modifiers: def_mods,
        damage: dmg,
        target_hp: hp,
        target_new_hp: new_hp,
        target_killed: new_hp == 0,
    }
}
