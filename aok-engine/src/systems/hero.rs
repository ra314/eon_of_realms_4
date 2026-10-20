//! Hero powers (REQUIREMENTS.md §8.1, §8.3, ARCHITECTURE.md §8.4): the spatial context, the
//! condition and the affected units.

use super::vision::{sight_tiles, unit_sight};
use crate::data::building::BuildingKind;
use crate::data::hero_power::{HeroPowerRecord, PowerCondition, PowerScope};
use crate::data::unit::UnitType;
use crate::data::{CivId, GameData};
use crate::state::{GameState, UnitId};
use serde::{Deserialize, Serialize};

/// The units around a hero at activation. "Adjacent or diagonal" is the 8 surrounding tiles,
/// "adjacent" the 4 cardinal ones; "in sight" is the hero's sight without its tile's sight bonus.
/// None of the lists holds the hero.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeroPrecompute {
    pub vis_en_units: Vec<UnitId>,
    pub vis_own_units: Vec<UnitId>,
    pub vis_own_rgd_units: Vec<UnitId>,
    pub adj_diag_en_units: Vec<UnitId>,
    pub adj_diag_own_units: Vec<UnitId>,
    pub adj_own_units: Vec<UnitId>,
    pub is_on_tc: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum HeroPowerError {
    #[error("hero powers are turned off")]
    HeroesDisabled,
    #[error("this unit has no hero powers")]
    NotAHero,
    #[error("no such power")]
    UnknownPower,
    #[error("the hero has already acted this turn")]
    AlreadyActed,
    #[error("a newly trained hero cannot act until its owner's next turn")]
    NewlyTrained,
    #[error("the hero is not on the map")]
    NotOnMap,
    #[error("the power's condition does not hold here")]
    ConditionNotMet,
    #[error("no unit would be affected")]
    NoTargets,
}

/// The civ whose hero `kind` is.
pub fn hero_civ<'a>(data: &'a GameData, kind: &crate::data::UnitKind) -> Option<&'a CivId> {
    data.civs
        .values()
        .find(|c| c.hero_unit == *kind)
        .map(|c| &c.id)
}

pub fn precompute_hero_context(state: &GameState, data: &GameData, hero: UnitId) -> HeroPrecompute {
    let h = &state.units[&hero];
    let Some(pos) = h.pos else {
        return HeroPrecompute::default();
    };
    let sight = sight_tiles(state, data, pos, unit_sight(state, data, h, false));
    let mut out = HeroPrecompute {
        is_on_tc: state.building_at(pos).is_some_and(|b| {
            b.kind == BuildingKind::TownCenter && b.owner == h.owner && b.hp > 0 && b.is_complete
        }),
        ..HeroPrecompute::default()
    };
    // Units in id order, so the lists are deterministic.
    for u in state.units.values().filter(|u| u.id != hero) {
        let Some(p) = u.pos else { continue };
        let own = u.owner == h.owner;
        let enemy = !state.are_friendly(u.owner, h.owner);
        let (dx, dy) = (p.x.abs_diff(pos.x), p.y.abs_diff(pos.y));
        let adj_diag = dx.max(dy) == 1;
        if sight.contains(&p) {
            if enemy {
                out.vis_en_units.push(u.id);
            }
            if own {
                out.vis_own_units.push(u.id);
                if data.units[&u.kind].unit_type == UnitType::Rgd {
                    out.vis_own_rgd_units.push(u.id);
                }
            }
        }
        if adj_diag {
            if enemy {
                out.adj_diag_en_units.push(u.id);
            }
            if own {
                out.adj_diag_own_units.push(u.id);
                if dx + dy == 1 {
                    out.adj_own_units.push(u.id);
                }
            }
        }
    }
    out
}

pub fn power_condition_met(pre: &HeroPrecompute, condition: PowerCondition) -> bool {
    match condition {
        PowerCondition::Always => true,
        PowerCondition::HasVisibleEnemies => !pre.vis_en_units.is_empty(),
        PowerCondition::HasAdjOrDiagEnemies => !pre.adj_diag_en_units.is_empty(),
        PowerCondition::HasAdjacentOwn => !pre.adj_own_units.is_empty(),
        PowerCondition::HasAdjDiagOwn => !pre.adj_diag_own_units.is_empty(),
        PowerCondition::HasVisibleOwnRanged => !pre.vis_own_rgd_units.is_empty(),
        PowerCondition::IsOnTownCenter => pre.is_on_tc,
        PowerCondition::HasVisibleOwn => !pre.vis_own_units.is_empty(),
    }
}

pub fn power_affected_units(
    state: &GameState,
    pre: &HeroPrecompute,
    scope: PowerScope,
    hero: UnitId,
) -> Vec<UnitId> {
    match scope {
        PowerScope::SelfOnly => vec![hero],
        PowerScope::SelfAndCardinalAdjOwn => std::iter::once(hero)
            .chain(pre.adj_own_units.iter().copied())
            .collect(),
        PowerScope::CardinalAdjOwn => pre.adj_own_units.clone(),
        PowerScope::AllOwn => {
            let owner = state.units[&hero].owner;
            state
                .units
                .values()
                .filter(|u| u.owner == owner)
                .map(|u| u.id)
                .collect()
        }
        PowerScope::VisibleOwn => pre.vis_own_units.clone(),
        PowerScope::VisibleOwnRanged => pre.vis_own_rgd_units.clone(),
        PowerScope::AdjDiagOwn => pre.adj_diag_own_units.clone(),
        PowerScope::AdjOrDiagEnemy => pre.adj_diag_en_units.clone(),
        PowerScope::VisibleEnemy => pre.vis_en_units.clone(),
    }
}

/// Whether the hero can activate power `index` now; returns the power and the units it affects.
pub fn can_activate<'a>(
    state: &GameState,
    data: &'a GameData,
    hero: UnitId,
    index: u8,
) -> Result<(&'a HeroPowerRecord, Vec<UnitId>), HeroPowerError> {
    if !state.config.heroes_enabled {
        return Err(HeroPowerError::HeroesDisabled);
    }
    let h = &state.units[&hero];
    let civ = hero_civ(data, &h.kind).ok_or(HeroPowerError::NotAHero)?;
    let power = data
        .hero_powers
        .get(civ)
        .and_then(|p| p.get(usize::from(index)))
        .ok_or(HeroPowerError::UnknownPower)?;
    if h.pos.is_none() {
        return Err(HeroPowerError::NotOnMap);
    }
    if h.is_newly_trained {
        return Err(HeroPowerError::NewlyTrained);
    }
    if h.has_acted {
        return Err(HeroPowerError::AlreadyActed);
    }
    let pre = precompute_hero_context(state, data, hero);
    if !power_condition_met(&pre, power.condition) {
        return Err(HeroPowerError::ConditionNotMet);
    }
    let affected = power_affected_units(state, &pre, power.scope, hero);
    if power.effects.iter().any(|e| e.targets_units()) && affected.is_empty() {
        return Err(HeroPowerError::NoTargets);
    }
    Ok((power, affected))
}
