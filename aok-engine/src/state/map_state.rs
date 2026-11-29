use super::{BuildingId, TeamId, UnitId};
use crate::data::TerrainType;
use crate::data::map::{MapFile, PickupKind, ResourceTileKind, TilePos};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapState {
    pub width: u16,
    pub height: u16,
    /// Row-major: index `y * width + x`. The only terrain representation. Fixed for the match,
    /// so copies of the state share it.
    pub tiles: Arc<[TerrainType]>,
    /// Spatial index: one unit per tile.
    pub units: TileGrid<UnitId>,
    /// Every footprint tile of a building maps to it.
    pub buildings: TileGrid<BuildingId>,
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
    /// The map wraps east–west (`MatchConfig::wrap_map`, REQUIREMENTS.md §4.5): column 0 and
    /// column `width - 1` are neighbours. All distances and neighbours below follow it.
    pub wrap_x: bool,
    /// Goats, Coins and Ruins taken while some teams did not see their tile: those teams still
    /// see them in Fog of War until they see the tile again (`GameState::known_pickups`).
    #[serde(default, deserialize_with = "crate::serial::taken_unseen")]
    pub taken_unseen: BTreeMap<TilePos, TakenUnseen>,
}

/// A map feature that is gone, and the teams that have not seen it go.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakenUnseen {
    pub what: Taken,
    pub teams: BTreeSet<TeamId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Taken {
    Pickup(PickupKind),
    Ruin,
}

impl MapState {
    /// Terrain and map features from the file; no units or buildings (ARCHITECTURE.md §23.2).
    pub fn from_file(map: &MapFile) -> Self {
        Self {
            width: map.width,
            height: map.height,
            tiles: map.tiles.as_slice().into(),
            units: TileGrid::new(map.width, map.height),
            buildings: TileGrid::new(map.width, map.height),
            relics: map.relics.iter().copied().collect(),
            ruins: map.ruins.iter().copied().collect(),
            pickups: map.pickups.iter().copied().collect(),
            resource_tiles: map.resource_tiles.iter().copied().collect(),
            fish: map.fish.iter().copied().collect(),
            white_flag_tiles: BTreeMap::new(),
            mill_flag_tiles: BTreeMap::new(),
            wrap_x: false,
            taken_unseen: BTreeMap::new(),
        }
    }

    /// The shortest step from `from` to `to`: (dx, dy), across the wrap seam when that is shorter.
    pub fn delta(&self, from: TilePos, to: TilePos) -> (i32, i32) {
        let mut dx = i32::from(to.x) - i32::from(from.x);
        let w = i32::from(self.width);
        if self.wrap_x {
            if dx > w / 2 {
                dx -= w;
            } else if dx < -(w - 1) / 2 {
                dx += w;
            }
        }
        (dx, i32::from(to.y) - i32::from(from.y))
    }

    /// `|dx| + |dy|`, the shorter way round on a wrapping map.
    pub fn manhattan(&self, a: TilePos, b: TilePos) -> u32 {
        let (dx, dy) = self.delta(a, b);
        dx.unsigned_abs() + dy.unsigned_abs()
    }

    /// `max(|dx|, |dy|)`, the shorter way round on a wrapping map.
    pub fn chebyshev(&self, a: TilePos, b: TilePos) -> u32 {
        let (dx, dy) = self.delta(a, b);
        dx.unsigned_abs().max(dy.unsigned_abs())
    }

    /// The tile `(dx, dy)` from `pos`, wrapping east–west on a wrapping map; `None` off the map.
    pub fn offset(&self, pos: TilePos, dx: i32, dy: i32) -> Option<TilePos> {
        let mut x = i32::from(pos.x) + dx;
        if self.wrap_x {
            x = x.rem_euclid(i32::from(self.width));
        }
        let p = TilePos::new(
            u16::try_from(x).ok()?,
            u16::try_from(i32::from(pos.y) + dy).ok()?,
        );
        self.in_bounds(p).then_some(p)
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
    /// left, above and above-left (`buildings.csv` placement rule). A footprint never straddles
    /// the wrap seam: a 2×2 anchored on column 0 is left short, so it cannot be placed there.
    pub fn footprint(&self, pos: TilePos, size: u8) -> Vec<TilePos> {
        if size == 2 {
            [(0, 0), (-1, 0), (-1, -1), (0, -1)]
                .iter()
                .filter_map(|(dx, dy)| {
                    let x = u16::try_from(i32::from(pos.x) + dx).ok()?;
                    let y = u16::try_from(i32::from(pos.y) + dy).ok()?;
                    let p = TilePos::new(x, y);
                    self.in_bounds(p).then_some(p)
                })
                .collect()
        } else {
            vec![pos]
        }
    }

    fn offsets(&self, pos: TilePos, deltas: &[(i32, i32)]) -> Vec<TilePos> {
        // On a narrow wrapping map both ways round can reach the same tile, or `pos` itself.
        let mut seen = BTreeSet::new();
        deltas
            .iter()
            .filter_map(|(dx, dy)| self.offset(pos, *dx, *dy))
            .filter(|p| *p != pos && seen.insert(*p))
            .collect()
    }
}

/// At most one value per tile, stored densely in row-major order like `MapState::tiles`, so a
/// lookup is one index. Serialized sparsely, as the occupied tiles in row-major order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "SparseGrid<T>", into = "SparseGrid<T>")]
pub struct TileGrid<T: Copy> {
    width: u16,
    height: u16,
    cells: Vec<Option<T>>,
}

impl<T: Copy> TileGrid<T> {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            cells: vec![None; usize::from(width) * usize::from(height)],
        }
    }

    fn index(&self, pos: TilePos) -> Option<usize> {
        (pos.x < self.width && pos.y < self.height)
            .then(|| usize::from(pos.y) * usize::from(self.width) + usize::from(pos.x))
    }

    /// `None` off the map, like an empty tile.
    pub fn get(&self, pos: &TilePos) -> Option<&T> {
        self.index(*pos).and_then(|i| self.cells[i].as_ref())
    }

    pub fn contains_key(&self, pos: &TilePos) -> bool {
        self.get(pos).is_some()
    }

    /// Returns the value the tile held. Panics off the map.
    pub fn insert(&mut self, pos: TilePos, value: T) -> Option<T> {
        let i = self.index(pos).expect("tile on the map");
        self.cells[i].replace(value)
    }

    pub fn remove(&mut self, pos: &TilePos) -> Option<T> {
        self.index(*pos).and_then(|i| self.cells[i].take())
    }

    /// The occupied tiles, row-major.
    pub fn iter(&self) -> impl Iterator<Item = (TilePos, &T)> {
        let width = usize::from(self.width);
        self.cells.iter().enumerate().filter_map(move |(i, c)| {
            let pos = TilePos::new((i % width) as u16, (i / width) as u16);
            c.as_ref().map(|v| (pos, v))
        })
    }

    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.cells.iter().flatten()
    }
}

impl<T: Copy> std::ops::Index<&TilePos> for TileGrid<T> {
    type Output = T;

    fn index(&self, pos: &TilePos) -> &T {
        self.get(pos).expect("occupied tile")
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct SparseGrid<T> {
    width: u16,
    height: u16,
    entries: Vec<(TilePos, T)>,
}

impl<T: Copy> From<SparseGrid<T>> for TileGrid<T> {
    fn from(s: SparseGrid<T>) -> Self {
        let mut grid = TileGrid::new(s.width, s.height);
        for (pos, v) in s.entries {
            if let Some(i) = grid.index(pos) {
                grid.cells[i] = Some(v);
            }
        }
        grid
    }
}

impl<T: Copy> From<TileGrid<T>> for SparseGrid<T> {
    fn from(g: TileGrid<T>) -> Self {
        Self {
            width: g.width,
            height: g.height,
            entries: g.iter().map(|(p, v)| (p, *v)).collect(),
        }
    }
}

/// One team's view of the map (ARCHITECTURE.md §18.3). Serialized and hashed like the rest of
/// the state: Fog memory cannot be rebuilt from the current state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisibilityMap {
    /// Row-major, like `MapState::tiles`.
    pub tiles: Vec<VisibilityState>,
    /// The sight sources `tiles` was last computed from (ARCHITECTURE.md §8.2).
    #[serde(skip)]
    pub sources: SightCache,
}

impl VisibilityMap {
    pub fn all(state: VisibilityState, map: &MapState) -> Self {
        Self {
            tiles: vec![state; map.tiles.len()],
            sources: SightCache::default(),
        }
    }

    pub fn get(&self, map: &MapState, pos: TilePos) -> VisibilityState {
        self.tiles[map.index(pos)]
    }
}

/// Everything a team sees from: a flood fill per `(tile, sight points)`, plus the SPIES tiles.
/// Equal sources give equal sight, whatever else changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SightSources {
    pub floods: Vec<(TilePos, u32)>,
    pub spies: Vec<TilePos>,
}

/// The sources a `VisibilityMap` was computed from, and for each tile how many of them see it.
/// A refresh applies only the sources that changed (ARCHITECTURE.md §8.2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SightIndex {
    pub sources: SightSources,
    /// Row-major, like `MapState::tiles`: the floods that reach the tile, plus 1 if SPIES shows it.
    pub counts: Vec<u16>,
}

/// A `VisibilityMap`'s `SightIndex`. Not state: never saved, and equal to any other cache, so
/// states compare and hash as if it were absent. Shared between copies of the state until one
/// changes it. Empty after a load or on a hand-built map, which forces one full recompute.
#[derive(Clone, Debug, Default)]
pub struct SightCache(pub Option<Arc<SightIndex>>);

impl PartialEq for SightCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for SightCache {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisibilityState {
    /// Never seen: terrain and units hidden.
    Blackmap,
    /// Seen before: terrain shown, units and buildings hidden.
    FogOfWar,
    /// In sight of at least one friendly source.
    Visible,
}
