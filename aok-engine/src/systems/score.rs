//! The score (REQUIREMENTS.md §13.4, ARCHITECTURE.md §21).

use crate::data::GameData;
use crate::data::building::BuildingKind;
use crate::data::unit::UnitCategory;
use crate::state::{GameState, PlayerId, Score, VisibilityState};

/// Own Villagers and Markets now, for the running maxima.
pub fn villagers_and_markets(state: &GameState, data: &GameData, player: PlayerId) -> (u16, u16) {
    let villagers = state
        .units
        .values()
        .filter(|u| u.owner == player && data.units[&u.kind].category == UnitCategory::Villager)
        .count();
    let markets = state
        .buildings
        .values()
        .filter(|b| b.owner == player && b.kind == BuildingKind::Market)
        .count();
    (villagers as u16, markets as u16)
}

/// The player's score from the current state. `max_villagers` and `max_markets` are read as
/// stored, so the caller samples them first.
pub fn compute_score(state: &GameState, data: &GameData, player: PlayerId) -> Score {
    let w = &data.score;
    let p = state.player(player);
    let cap = u64::from(w.category_cap);
    let q8 = |sum: u64| (sum / 256).min(cap) as u16;

    let units = state.units.values().filter(|u| u.owner == player).count() as u64;
    let mil_points: u64 = state
        .buildings
        .values()
        .filter(|b| b.owner == player)
        .map(|b| u64::from(data.buildings[&b.kind].military_score))
        .sum();
    let techs: Vec<_> = p
        .researched_techs
        .iter()
        .filter_map(|t| data.techs.get(t))
        .collect();
    let eco_techs = techs.iter().filter(|t| t.economy).count() as u64;
    let mil_techs = (techs.len() as u64 - eco_techs) + u64::from(state.config.civ_specials);
    let all_techs = eco_techs + mil_techs;

    let military = q8(units * u64::from(w.per_unit)
        + mil_points * u64::from(w.per_military_point)
        + mil_techs * u64::from(w.per_military_tech)
        + u64::from(p.damage_to_units) * u64::from(w.per_damage_to_unit)
        + u64::from(p.damage_to_buildings) * u64::from(w.per_damage_to_building));
    let economy = q8(u64::from(p.max_villagers) * u64::from(w.per_max_villager)
        + u64::from(p.max_markets) * u64::from(w.per_max_market)
        + eco_techs * u64::from(w.per_economy_tech)
        + u64::from(p.turn_income) * u64::from(w.per_income)
        + u64::from(p.food + p.gold) * u64::from(w.per_treasury));
    let research = q8(all_techs * u64::from(w.per_tech));
    let explored = if state.config.blackmap {
        let vis = &state.visibility[&state.team_of(player)];
        let seen = vis
            .tiles
            .iter()
            .filter(|v| **v != VisibilityState::Blackmap)
            .count() as u64;
        let frac = 256 * seen / vis.tiles.len().max(1) as u64;
        frac * u64::from(w.full_exploration) / 256
    } else {
        0
    };
    let exploration = q8(explored + u64::from(p.ruins_explored) * u64::from(w.per_ruin));
    let total =
        ((u32::from(military) + u32::from(economy) + u32::from(research) + u32::from(exploration))
            / 4) as u16;
    Score {
        military,
        economy,
        research,
        exploration,
        total,
    }
}
