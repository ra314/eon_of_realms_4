use super::{BuildingId, UnitId};
use crate::data::TerrainType;
use crate::data::map::{MapFile, PickupKind, ResourceTileKind, TilePos};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapState {
    pub width: u16,
    pub height: u16,
    /// Row-major: index `y * width + x`. The only terrain representation.
    pub tiles: Vec<TerrainType>,
    /// Spatial index: one unit per tile.
    pub units: BTreeMap<TilePos, UnitId>,
    /// Every footprint tile of a building maps to it.
    pub buildings: BTreeMap<TilePos, BuildingId>,
    /// Relics lying on the map, at most one per tile.
    pub relics: BTreeSet<TilePos>,
    pub ruins: BTreeSet<TilePos>,
    /// One-time; consumed when a unit stops on the tile.
    pub pickups: BTreeMap<TilePos, PickupKind>,
    /// Permanent.
    pub resource_tiles: BTreeMap<TilePos, ResourceTileKind>,
    /// Naval experiment only.
    pub fish: BTreeSet<TilePos>,
    /// Former TC tile → its complex members still inactive (ARCHITECTURE.md §19.2).
    pub white_flag_tiles: BTreeMap<TilePos, BTreeSet<BuildingId>>,
    /// Former Mill tile → its Farms still inactive.
    pub mill_flag_tiles: BTreeMap<TilePos, BTreeSet<BuildingId>>,
}

impl MapState {
    /// Terrain and map features from the file; no units or buildings (ARCHITECTURE.md §23.2).
    pub fn from_file(map: &MapFile) -> Self {
        Self {
            width: map.width,
            height: map.height,
            tiles: map.tiles.clone(),
            units: BTreeMap::new(),
            buildings: BTreeMap::new(),
            relics: map.relics.iter().copied().collect(),
            ruins: map.ruins.iter().copied().collect(),
            pickups: map.pickups.iter().copied().collect(),
            resource_tiles: map.resource_tiles.iter().copied().collect(),
            fish: map.fish.iter().copied().collect(),
            white_flag_tiles: BTreeMap::new(),
            mill_flag_tiles: BTreeMap::new(),
        }
    }

    pub fn in_bounds(&self, pos: TilePos) -> bool {
        pos.x < self.width && pos.y < self.height
    }

    pub fn index(&self, pos: TilePos) -> usize {
        usize::from(pos.y) * usize::from(self.width) + usize::from(pos.x)
    }

    pub fn terrain(&self, pos: TilePos) -> &TerrainType {
        &self.tiles[self.index(pos)]
    }

    /// The up-to-4 orthogonal neighbours on the map.
    pub fn cardinal_neighbours(&self, pos: TilePos) -> Vec<TilePos> {
        self.offsets(pos, &[(0, -1), (1, 0), (0, 1), (-1, 0)])
    }

    /// The up-to-8 tiles at Chebyshev distance 1.
    pub fn neighbours8(&self, pos: TilePos) -> Vec<TilePos> {
        self.offsets(
            pos,
            &[
                (-1, -1),
                (0, -1),
                (1, -1),
                (1, 0),
                (1, 1),
                (0, 1),
                (-1, 1),
                (-1, 0),
            ],
        )
    }

    /// The tiles of a building anchored at `pos`: 2×2 buildings also cover the tiles to the
    /// left, above and above-left (`buildings.csv` placement rule).
    pub fn footprint(&self, pos: TilePos, size: u8) -> Vec<TilePos> {
        if size == 2 {
            self.offsets(pos, &[(0, 0), (-1, 0), (-1, -1), (0, -1)])
        } else {
            vec![pos]
        }
    }

    fn offsets(&self, pos: TilePos, deltas: &[(i32, i32)]) -> Vec<TilePos> {
        deltas
            .iter()
            .filter_map(|(dx, dy)| {
                let x = u16::try_from(i32::from(pos.x) + dx).ok()?;
                let y = u16::try_from(i32::from(pos.y) + dy).ok()?;
                let p = TilePos::new(x, y);
                self.in_bounds(p).then_some(p)
            })
            .collect()
    }
}

/// One team's view of the map (ARCHITECTURE.md §18.3). Serialized and hashed like the rest of
/// the state: Fog memory cannot be rebuilt from the current state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisibilityMap {
    /// Row-major, like `MapState::tiles`.
    pub tiles: Vec<VisibilityState>,
}

impl VisibilityMap {
    pub fn all(state: VisibilityState, map: &MapState) -> Self {
        Self {
            tiles: vec![state; map.tiles.len()],
        }
    }

    pub fn get(&self, map: &MapState, pos: TilePos) -> VisibilityState {
        self.tiles[map.index(pos)]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisibilityState {
    /// Never seen: terrain and units hidden.
    Blackmap,
    /// Seen before: terrain shown, units and buildings hidden.
    FogOfWar,
    /// In sight of at least one friendly source.
    Visible,
}
