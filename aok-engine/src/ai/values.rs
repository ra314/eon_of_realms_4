//! What units and buildings are worth to the AI, in resources (food + gold).

use crate::data::building::BuildingKind;
use crate::data::{Age, GameData};
use crate::state::{BuildingInstance, GameState, UnitInstance};

/// A hero is worth its Castle Age respawn cost, at least this much.
const MIN_HERO_VALUE: u32 = 600;

/// Food + gold to replace the unit at full HP.
pub fn unit_cost(state: &GameState, data: &GameData, u: &UnitInstance) -> u32 {
    let rec = &data.units[&u.kind];
    if rec.is_hero {
        let civ = &data.civs[&state.player(u.owner).civ];
        let s = civ.hero_stats(Age::Castle);
        return (s.cost_food + s.cost_gold).max(MIN_HERO_VALUE);
    }
    rec.cost_food + rec.cost_gold
}

/// The unit's worth now: its cost scaled by its HP.
pub fn unit_value(state: &GameState, data: &GameData, u: &UnitInstance) -> f32 {
    unit_cost(state, data, u) as f32 * u.hp as f32 / 100.0
}

/// The building's worth now: its cost scaled by its HP, Town Centers and Castles doubled, since
/// they keep a player in the game (REQUIREMENTS.md §13.6).
pub fn building_value(data: &GameData, b: &BuildingInstance) -> f32 {
    let rec = &data.buildings[&b.kind];
    let anchor = matches!(b.kind, BuildingKind::TownCenter | BuildingKind::Castle);
    let base = (rec.cost_food + rec.cost_gold) as f32 * if anchor { 2.0 } else { 1.0 };
    base * b.hp as f32 / 100.0
}
