//! Healing, conversion, relics and merging (REQUIREMENTS.md §7.9, §10).

use super::visible_to;
use crate::data::building::BuildingKind;
use crate::data::tech::{StatKind, TechEffect};
use crate::data::unit::{Ability, UnitRecord, UnitType};
use crate::data::{Age, GameData, UnitKind};
use crate::modifier::stack::unit_matches;
use crate::state::{BuildingId, GameState, UnitId, UnitInstance};
use serde::{Deserialize, Serialize};

/// Conversion range (Manhattan, REQUIREMENTS.md §10.3).
pub const CONVERT_RANGE: u32 = 2;
const CONVERT_ADJACENT_BONUS: i32 = 15;
const CONVERT_IMPERIAL_PENALTY: i32 = 20;
const CONVERT_HARD_TARGET_PENALTY: i32 = 10;
const CONVERT_RELIC_BONUS: i32 = 15;
/// Joan of Arc's conversion chance with the hero-conversion option (REQUIREMENTS.md §10.4;
/// the ROM's `convert_rate` 45 in her files, used by the unreachable `Hero::TryConvert`).
pub const HERO_CONVERT_RATE: i32 = 45;
/// Joan converts only orthogonally adjacent units (`Hero::CanConvert`).
const HERO_CONVERT_RANGE: u32 = 1;
/// Units `Hero::CanConvert` refuses besides Monks, heroes and siege: the civ unique units.
const HERO_UNCONVERTIBLE: &[UnitKind] = &[
    UnitKind::Samurai,
    UnitKind::EliteSamurai,
    UnitKind::ThrowingAxemen,
    UnitKind::EliteThrowingAxemen,
    UnitKind::Longbowmen,
    UnitKind::EliteLongbowmen,
    UnitKind::Mangudai,
    UnitKind::EliteMangudai,
    UnitKind::Mamelukes,
    UnitKind::EliteMamelukes,
];
/// Units 10 points harder to convert (ROM `Monk::TryConvert`).
const HARD_TO_CONVERT: &[UnitKind] = &[
    UnitKind::Champions,
    UnitKind::Paladins,
    UnitKind::Trebuchet,
    UnitKind::WarWolf,
    UnitKind::HandCannoneers,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum MonkError {
    #[error("this unit cannot do that")]
    LacksAbility,
    #[error("the unit has already acted this turn")]
    AlreadyActed,
    #[error("a newly trained unit cannot act until its owner's next turn")]
    NewlyTrained,
    #[error("the unit is not on the map")]
    NotOnMap,
    #[error("the target is out of range")]
    OutOfRange,
    #[error("the target is not a valid target")]
    InvalidTarget,
    #[error("the target is at full HP")]
    FullHp,
    #[error("the target cannot be seen")]
    NotVisible,
    #[error("the unit already carries a relic")]
    AlreadyCarrying,
    #[error("there is no relic to take here")]
    NoRelic,
    #[error("the unit carries no relic")]
    NotCarrying,
    #[error("the Church must be an own, completed, active Church under the Monk without a relic")]
    InvalidChurch,
}

/// An own unit on the map that can use its action now.
fn ready(u: &UnitInstance) -> Result<(), MonkError> {
    if u.pos.is_none() {
        return Err(MonkError::NotOnMap);
    }
    if u.is_newly_trained {
        return Err(MonkError::NewlyTrained);
    }
    if u.has_acted {
        return Err(MonkError::AlreadyActed);
    }
    Ok(())
}

/// The researched percentage for one Monk stat (REDEMPTION / ATONEMENT, FERVOR / PRINTING).
fn tech_pct(state: &GameState, data: &GameData, u: &UnitInstance, stat: StatKind) -> i32 {
    let rec = &data.units[&u.kind];
    let p = state.player(u.owner);
    p.researched_techs
        .iter()
        .filter_map(|t| data.techs.get(t))
        .flat_map(|t| &t.effects)
        .filter_map(|e| match e {
            TechEffect::UnitStatPct {
                target,
                stat: s,
                pct,
            } if *s == stat && unit_matches(target, rec, p.age) => Some(*pct),
            _ => None,
        })
        .sum()
}

/// `base + floor(base × pct / 100)`.
fn scaled(base: u8, pct: i32) -> i32 {
    let base = i32::from(base);
    base + (base * pct).div_euclid(100)
}

/// HP a healer restores (REQUIREMENTS.md §10.1).
pub fn heal_amount(state: &GameState, data: &GameData, healer: &UnitInstance) -> u32 {
    scaled(
        data.units[&healer.kind].heal_amount,
        tech_pct(state, data, healer, StatKind::Heal),
    )
    .max(0) as u32
}

pub fn can_heal(
    state: &GameState,
    data: &GameData,
    healer: UnitId,
    target: UnitId,
) -> Result<u32, MonkError> {
    let h = &state.units[&healer];
    let rec = &data.units[&h.kind];
    if !rec.abilities.contains(Ability::Heal) && !rec.abilities.contains(Ability::ImprovedHeal) {
        return Err(MonkError::LacksAbility);
    }
    ready(h)?;
    let t = &state.units[&target];
    if target == healer || !state.are_friendly(h.owner, t.owner) || t.is_newly_trained {
        return Err(MonkError::InvalidTarget);
    }
    let (Some(a), Some(b)) = (h.pos, t.pos) else {
        return Err(MonkError::InvalidTarget);
    };
    if state.map.manhattan(a, b) > 1 {
        return Err(MonkError::OutOfRange);
    }
    if t.hp >= crate::data::unit::MAX_HP {
        return Err(MonkError::FullHp);
    }
    Ok(heal_amount(state, data, h))
}

/// Whether `u` converts as a hero: Joan of Arc with the hero-conversion option.
pub fn hero_converts(state: &GameState, u: &UnitInstance) -> bool {
    state.config.hero_conversion && u.kind == UnitKind::JoanOfArc
}

/// The conversion chance in percent (REQUIREMENTS.md §10.3); may be ≤ 0 or ≥ 100. Joan's goes
/// through the same Monk formula from her own base, without Monk research (§10.4).
pub fn convert_chance(
    state: &GameState,
    data: &GameData,
    monk: &UnitInstance,
    target: &UnitInstance,
) -> i32 {
    let mut chance = if hero_converts(state, monk) {
        HERO_CONVERT_RATE
    } else {
        scaled(
            data.units[&monk.kind].convert_rate,
            tech_pct(state, data, monk, StatKind::Convert),
        )
    };
    if let (Some(a), Some(b)) = (monk.pos, target.pos)
        && state.map.manhattan(a, b) <= 1
    {
        chance += CONVERT_ADJACENT_BONUS;
    }
    if target.age_bits.contains(Age::Imperial) {
        chance -= CONVERT_IMPERIAL_PENALTY;
    }
    if HARD_TO_CONVERT.contains(&target.kind) {
        chance -= CONVERT_HARD_TARGET_PENALTY;
    }
    if monk.carried_relic {
        chance += CONVERT_RELIC_BONUS;
    }
    chance
}

pub fn can_convert(
    state: &GameState,
    data: &GameData,
    monk: UnitId,
    target: UnitId,
) -> Result<i32, MonkError> {
    let m = &state.units[&monk];
    let rec = &data.units[&m.kind];
    let hero = hero_converts(state, m);
    if !hero
        && !rec.abilities.contains(Ability::Convert)
        && !rec.abilities.contains(Ability::ImprovedConvert)
    {
        return Err(MonkError::LacksAbility);
    }
    ready(m)?;
    let t = &state.units[&target];
    let trec: &UnitRecord = &data.units[&t.kind];
    if state.are_friendly(m.owner, t.owner) || trec.unconvertible || t.is_newly_trained || t.hp == 0
    {
        return Err(MonkError::InvalidTarget);
    }
    if hero
        && (trec.is_hero
            || trec.unit_type == UnitType::Siege
            || matches!(t.kind, UnitKind::Monks | UnitKind::EliteMonks)
            || HERO_UNCONVERTIBLE.contains(&t.kind))
    {
        return Err(MonkError::InvalidTarget);
    }
    let (Some(a), Some(b)) = (m.pos, t.pos) else {
        return Err(MonkError::InvalidTarget);
    };
    if !visible_to(state, m.owner, b) {
        return Err(MonkError::NotVisible);
    }
    let range = if hero {
        HERO_CONVERT_RANGE
    } else {
        CONVERT_RANGE
    };
    if state.map.manhattan(a, b) > range {
        return Err(MonkError::OutOfRange);
    }
    Ok(convert_chance(state, data, m, t))
}

fn relic_carrier(data: &GameData, u: &UnitInstance) -> Result<(), MonkError> {
    if !data.units[&u.kind]
        .abilities
        .contains(Ability::RelicCapture)
    {
        return Err(MonkError::LacksAbility);
    }
    ready(u)
}

/// The Monk takes the relic on its tile (REQUIREMENTS.md §10.2).
pub fn can_capture_from_tile(
    state: &GameState,
    data: &GameData,
    monk: UnitId,
) -> Result<(), MonkError> {
    let m = &state.units[&monk];
    relic_carrier(data, m)?;
    if m.carried_relic {
        return Err(MonkError::AlreadyCarrying);
    }
    if !m.pos.is_some_and(|p| state.map.relics.contains(&p)) {
        return Err(MonkError::NoRelic);
    }
    Ok(())
}

/// The Monk takes the relic out of the own, active Church it stands on (DIVERGENCE §18 #15).
pub fn can_capture_from_church(
    state: &GameState,
    data: &GameData,
    monk: UnitId,
    church: BuildingId,
) -> Result<(), MonkError> {
    let m = &state.units[&monk];
    relic_carrier(data, m)?;
    if m.carried_relic {
        return Err(MonkError::AlreadyCarrying);
    }
    let b = state
        .buildings
        .get(&church)
        .ok_or(MonkError::InvalidChurch)?;
    let on_it = m.pos.and_then(|p| state.map.buildings.get(&p)) == Some(&church);
    if !on_it || b.kind != BuildingKind::Church || b.owner != m.owner || !b.is_working() {
        return Err(MonkError::InvalidChurch);
    }
    if !b.has_relic {
        return Err(MonkError::NoRelic);
    }
    Ok(())
}

/// The Monk puts its relic into the own, active, empty Church it stands on.
pub fn can_donate(
    state: &GameState,
    data: &GameData,
    monk: UnitId,
    church: BuildingId,
) -> Result<(), MonkError> {
    let m = &state.units[&monk];
    relic_carrier(data, m)?;
    if !m.carried_relic {
        return Err(MonkError::NotCarrying);
    }
    let b = state
        .buildings
        .get(&church)
        .ok_or(MonkError::InvalidChurch)?;
    let on_it = m.pos.and_then(|p| state.map.buildings.get(&p)) == Some(&church);
    if !on_it
        || b.kind != BuildingKind::Church
        || b.owner != m.owner
        || !b.is_working()
        || b.has_relic
    {
        return Err(MonkError::InvalidChurch);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum MergeError {
    #[error("only two units of the same kind and owner can merge")]
    Mismatch,
    #[error("both units must be below 100 HP")]
    FullHp,
    #[error("the units must be cardinally adjacent")]
    NotAdjacent,
    #[error("the initiator has already acted this turn")]
    AlreadyActed,
    #[error("a newly trained unit cannot act until its owner's next turn")]
    NewlyTrained,
    #[error("a unit carrying passengers cannot merge")]
    CarryingPassengers,
}

/// The surviving target's HP and `battles_entered` after a merge (REQUIREMENTS.md §7.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MergeResult {
    pub new_hp: u32,
    pub new_battles: u8,
}

pub fn can_merge(
    state: &GameState,
    initiator: UnitId,
    target: UnitId,
) -> Result<MergeResult, MergeError> {
    let i = &state.units[&initiator];
    let t = &state.units[&target];
    if initiator == target || i.kind != t.kind || i.owner != t.owner {
        return Err(MergeError::Mismatch);
    }
    if i.is_newly_trained {
        return Err(MergeError::NewlyTrained);
    }
    if i.has_acted {
        return Err(MergeError::AlreadyActed);
    }
    if !i.transport_passengers.is_empty() {
        return Err(MergeError::CarryingPassengers);
    }
    let max = crate::data::unit::MAX_HP;
    if i.hp >= max || t.hp >= max {
        return Err(MergeError::FullHp);
    }
    match (i.pos, t.pos) {
        (Some(a), Some(b)) if state.map.manhattan(a, b) == 1 => {}
        _ => return Err(MergeError::NotAdjacent),
    }
    let weighted = u32::from(i.battles_entered) * i.hp + u32::from(t.battles_entered) * t.hp;
    Ok(MergeResult {
        new_hp: (i.hp + t.hp).min(max),
        new_battles: (weighted / (i.hp + t.hp)) as u8,
    })
}
