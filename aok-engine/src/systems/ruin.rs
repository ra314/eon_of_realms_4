//! Ruin outcomes and free-tile search for spawned units (REQUIREMENTS.md §12, ARCHITECTURE.md
//! §8.11).

use super::movement::tile_move_cost;
use crate::data::map::TilePos;
use crate::data::random::RuinOutcomeKind;
use crate::data::{GameData, TechId, UnitKind};
use crate::prng::PrngState;
use crate::state::{GameState, PlayerId};

/// What a Ruin gives, before it is applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuinDraw {
    StoredFood,
    HiddenGold,
    LoyalFollower,
    Wisdom(TechId),
    UnitLost,
}

/// Techs a Ruin may grant: not researched and of the player's age or earlier; cost and building
/// are ignored (REQUIREMENTS.md §12.2). In id order.
pub fn wisdom_candidates(state: &GameState, data: &GameData, player: PlayerId) -> Vec<TechId> {
    let p = state.player(player);
    data.techs
        .values()
        .filter(|t| t.min_age <= p.age && !p.researched_techs.contains(&t.id))
        .map(|t| t.id.clone())
        .collect()
}

/// Draws a Ruin outcome with the game PRNG. When Wisdom has no candidate or a research is
/// pending, it is left out of the draw, which is the same as rerolling until another comes up.
pub fn draw_ruin(
    state: &GameState,
    data: &GameData,
    player: PlayerId,
    prng: &mut PrngState,
) -> RuinDraw {
    let candidates = wisdom_candidates(state, data, player);
    let wisdom_ok = !candidates.is_empty() && state.player(player).pending_research.is_none();
    let table = &data.ruins.outcomes;
    let weights: Vec<u32> = table
        .iter()
        .map(|o| {
            if o.outcome == RuinOutcomeKind::Wisdom && !wisdom_ok {
                0
            } else {
                o.weight
            }
        })
        .collect();
    match table[prng.pick_weighted(&weights)].outcome {
        RuinOutcomeKind::StoredFood => RuinDraw::StoredFood,
        RuinOutcomeKind::HiddenGold => RuinDraw::HiddenGold,
        RuinOutcomeKind::LoyalFollower => RuinDraw::LoyalFollower,
        RuinOutcomeKind::UnitLost => RuinDraw::UnitLost,
        RuinOutcomeKind::Wisdom => {
            RuinDraw::Wisdom(candidates[prng.pick_one(candidates.len() as u32) as usize].clone())
        }
    }
}

/// The nearest tile to `from`, in Manhattan rings and a fixed order, where a new `kind` unit of
/// `owner` can stand: no unit, no other player's building, and terrain the unit can enter.
pub fn nearest_free_tile(
    state: &GameState,
    data: &GameData,
    kind: &UnitKind,
    owner: PlayerId,
    from: TilePos,
) -> Option<TilePos> {
    let rec = &data.units[kind];
    let max_r = u32::from(state.map.width) + u32::from(state.map.height);
    (0..=max_r).flat_map(|r| ring(state, from, r)).find(|p| {
        state.unit_at(*p).is_none()
            && state.building_at(*p).is_none_or(|b| b.owner == owner)
            && tile_move_cost(state, data, rec, *p).is_some()
    })
}

/// The tiles at Manhattan distance `r` from `pos` on the map, in a fixed order.
pub fn ring(state: &GameState, pos: TilePos, r: u32) -> Vec<TilePos> {
    let r = r as i32;
    let mut out = Vec::new();
    for dy in -r..=r {
        let rest = r - dy.abs();
        let dxs = if rest == 0 {
            vec![0]
        } else {
            vec![-rest, rest]
        };
        for dx in dxs {
            let (x, y) = (i32::from(pos.x) + dx, i32::from(pos.y) + dy);
            if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) {
                let p = TilePos::new(x, y);
                if state.map.in_bounds(p) {
                    out.push(p);
                }
            }
        }
    }
    out
}
