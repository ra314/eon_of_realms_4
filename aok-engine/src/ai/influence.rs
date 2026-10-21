//! Influence grids (ARCHITECTURE.md §14.6): for each tile, how much harm the enemies the AI knows
//! of could do there next turn.

use crate::data::GameData;
use crate::data::map::TilePos;
use crate::modifier::stack::effective_atk;
use crate::state::{GameState, PlayerId};

/// Dense, row-major like `MapState::tiles`.
#[derive(Clone, Debug)]
pub struct Threat {
    width: u16,
    height: u16,
    /// Sum over enemy units in reach of their effective ATK × HP / 100.
    tiles: Vec<f32>,
}

impl Threat {
    /// The threat to `player` from every enemy unit in `belief` (the AI's view, §14.3).
    pub fn compute(belief: &GameState, data: &GameData, player: PlayerId) -> Self {
        Self::from_units(belief, data, |o| !belief.are_friendly(o, player))
    }

    /// The threat `player`'s team poses to its enemies.
    pub fn posed_by(belief: &GameState, data: &GameData, player: PlayerId) -> Self {
        Self::from_units(belief, data, |o| belief.are_friendly(o, player))
    }

    /// The reach of every unit whose owner `side` selects. A unit reaches about half its move
    /// points in tiles (plains cost 2), plus its attack range.
    fn from_units(belief: &GameState, data: &GameData, side: impl Fn(PlayerId) -> bool) -> Self {
        let (width, height) = (belief.map.width, belief.map.height);
        let mut tiles = vec![0.0; usize::from(width) * usize::from(height)];
        for u in belief.units.values() {
            if !side(u.owner) || u.hp == 0 {
                continue;
            }
            let Some(pos) = u.pos else { continue };
            let rec = &data.units[&u.kind];
            let atk = effective_atk(belief, data, u.id, None, false) as f32;
            if atk <= 0.0 {
                continue;
            }
            let strength = atk * u.hp as f32 / 100.0;
            let reach = i32::from(rec.speed / 2) + i32::from(rec.attack_range);
            for dy in -reach..=reach {
                let span = reach - dy.abs();
                for dx in -span..=span {
                    let (x, y) = (i32::from(pos.x) + dx, i32::from(pos.y) + dy);
                    if x < 0 || y < 0 || x >= i32::from(width) || y >= i32::from(height) {
                        continue;
                    }
                    tiles[y as usize * usize::from(width) + x as usize] += strength;
                }
            }
        }
        Self {
            width,
            height,
            tiles,
        }
    }

    pub fn at(&self, pos: TilePos) -> f32 {
        if pos.x >= self.width || pos.y >= self.height {
            return 0.0;
        }
        self.tiles[usize::from(pos.y) * usize::from(self.width) + usize::from(pos.x)]
    }

    /// The share of a unit's worth at risk on `pos`, for a unit whose own DEF is `def`: 0 with no
    /// threat, approaching 1 as the threat outweighs its defence.
    pub fn risk(&self, pos: TilePos, def: u32) -> f32 {
        let t = self.at(pos);
        if t <= 0.0 {
            return 0.0;
        }
        t / (t + 2.0 * def.max(1) as f32)
    }
}
