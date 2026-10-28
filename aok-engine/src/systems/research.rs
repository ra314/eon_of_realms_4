//! Research and age advancement rules (REQUIREMENTS.md §3, §11.1, ARCHITECTURE.md §8.6, §8.7).

use crate::data::{Age, GameData, ResourceCost, TechId, UnitKind};
use crate::state::{BuildingInstance, GameState, PlayerId, UnitId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum ResearchError {
    #[error("a research or Age Up is already pending")]
    AlreadyPending,
    #[error("already researched")]
    AlreadyResearched,
    #[error("not researched at this building")]
    WrongBuilding,
    #[error("not available in this age")]
    WrongAge,
    #[error("the building must be completed and active")]
    BuildingNotWorking,
    #[error("no research was chosen this turn")]
    NothingToCancel,
    #[error("Age Up needs an own completed Town Center")]
    NeedsTownCenter,
    #[error("already in the last age")]
    LastAge,
    #[error("needs {required} techs of the current age, has {have}")]
    TooFewTechs { required: u8, have: u8 },
}

/// Whether `building`'s owner may start researching `tech` there now (§11.1).
pub fn can_research(
    state: &GameState,
    data: &GameData,
    building: &BuildingInstance,
    tech: &TechId,
) -> Result<(), ResearchError> {
    let p = state.player(building.owner);
    let rec = data.techs.get(tech).ok_or(ResearchError::WrongBuilding)?;
    if p.pending_research.is_some() {
        return Err(ResearchError::AlreadyPending);
    }
    if p.researched_techs.contains(tech) {
        return Err(ResearchError::AlreadyResearched);
    }
    if rec.building != building.kind {
        return Err(ResearchError::WrongBuilding);
    }
    if !building.is_working() || building.idle {
        return Err(ResearchError::BuildingNotWorking);
    }
    if rec.min_age > p.age {
        return Err(ResearchError::WrongAge);
    }
    Ok(())
}

/// Techs researched from the player's current age (`min_age == age`), toward Age Up (§3.2).
pub fn techs_of_current_age(state: &GameState, data: &GameData, player: PlayerId) -> u8 {
    let p = state.player(player);
    p.researched_techs
        .iter()
        .filter_map(|t| data.techs.get(t))
        .filter(|t| t.min_age == p.age)
        .count() as u8
}

/// Whether the player may begin advancing, and the (never discounted) cost (§3.2, §3.3).
pub fn can_advance(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
) -> Result<ResourceCost, ResearchError> {
    let p = state.player(player);
    let rec = data.age_advance_from(p.age).ok_or(ResearchError::LastAge)?;
    if p.pending_research.is_some() {
        return Err(ResearchError::AlreadyPending);
    }
    let has_tc = state.buildings.values().any(|b| {
        b.owner == player
            && b.kind == crate::data::building::BuildingKind::TownCenter
            && b.is_complete
            && b.hp > 0
    });
    if !has_tc {
        return Err(ResearchError::NeedsTownCenter);
    }
    let have = techs_of_current_age(state, data, player);
    if have < rec.techs_required {
        return Err(ResearchError::TooFewTechs {
            required: rec.techs_required,
            have,
        });
    }
    Ok(ResourceCost {
        food: rec.cost_food,
        gold: rec.cost_gold,
    })
}

/// The promotions on reaching `new_age` (§3.3): each of the player's units with a `promoted_unit`
/// whose own record is available in the age before but not in `new_age`. One step per advance.
pub fn promotions(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
    new_age: Age,
) -> Vec<(UnitId, UnitKind)> {
    let Some(prev) = Age::ALL.get(new_age.index().wrapping_sub(1)).copied() else {
        return Vec::new();
    };
    state
        .units
        .values()
        .filter(|u| u.owner == player)
        .filter_map(|u| {
            let rec = &data.units[&u.kind];
            let next = rec.promoted_unit.as_ref()?;
            (rec.ages.contains(prev)
                && !rec.ages.contains(new_age)
                && data.units.contains_key(next))
            .then_some((u.id, *next))
        })
        .collect()
}
