//! Movement (REQUIREMENTS.md §4.2, §5.4b, §7.8, ARCHITECTURE.md §8.1).

use crate::data::GameData;
use crate::data::map::TilePos;
use crate::data::terrain::TerrainSpecial;
use crate::data::unit::{Ability, UnitRecord, UnitType};
use crate::state::GameState;

/// Move points a unit of this record spends to enter `pos`, or `None` if it cannot enter.
/// A tile with a building costs 1 whatever the terrain, which also lets siege units onto
/// SIEGE_BLOCKED tiles that hold a building. SCOUT units pay 2 on ROUGH tiles.
pub fn tile_move_cost(
    state: &GameState,
    data: &GameData,
    unit: &UnitRecord,
    pos: TilePos,
) -> Option<u32> {
    let t = &data.terrain[state.map.terrain(pos)];
    let has_building = state.map.buildings.contains_key(&pos);
    let s = &t.special;
    if s.contains(TerrainSpecial::Impassable) {
        return None;
    }
    // Land units only for now: naval units arrive with the NAVAL experiment (REQUIREMENTS.md §17).
    if s.contains(TerrainSpecial::NavalOnly) {
        return None;
    }
    let blocked = match unit.unit_type {
        UnitType::Siege => s.contains(TerrainSpecial::SiegeBlocked) && !has_building,
        UnitType::Cav => s.contains(TerrainSpecial::CavalryBlocked),
        UnitType::Inf | UnitType::Rgd => false,
    };
    if blocked {
        return None;
    }
    if has_building {
        return Some(1);
    }
    if unit.abilities.contains(Ability::Scout) && s.contains(TerrainSpecial::Rough) {
        return Some(2);
    }
    t.speed_cost.map(u32::from)
}
