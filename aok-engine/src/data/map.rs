//! Map files (REQUIREMENTS.md §13.2, ARCHITECTURE.md §23): the JSON maps in `Maps/`.
//!
//! The engine does no I/O: the caller reads a file and passes its text to `MapFile::from_json`,
//! which validates it against `GameData`.

use super::building::{BuildingKind, BuildingRecord};
use super::terrain::{TerrainRecord, TerrainSpecial};
use super::{GameData, MapId, TerrainType, UnitKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The largest map side (REQUIREMENTS.md §4.1, DIVERGENCE §18 #8).
pub const MAX_MAP_SIDE: u16 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TilePos {
    pub x: u16,
    pub y: u16,
}

impl TilePos {
    pub fn new(x: u16, y: u16) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PickupKind {
    Goat,
    Coin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceTileKind {
    Wheat,
    GoldDeposit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapFile {
    pub id: MapId,
    pub description: String,
    /// True for the original game's maps (`is_legacy`); false for maps made for this clone.
    pub legacy: bool,
    pub width: u16,
    pub height: u16,
    /// Row-major: index `y * width + x`.
    pub tiles: Vec<TerrainType>,
    /// 2–4 starts, in file order.
    pub starting_positions: Vec<StartingPosition>,
    pub relics: Vec<TilePos>,
    pub ruins: Vec<TilePos>,
    pub pickups: Vec<(TilePos, PickupKind)>,
    pub resource_tiles: Vec<(TilePos, ResourceTileKind)>,
    /// Naval experiment only.
    pub fish: Vec<TilePos>,
    /// The map's pre-placed buildings are idle (REQUIREMENTS.md §13.2): they work for the units
    /// on them (DEF bonus, resting) but train and research nothing (Hannibal's Crossing).
    pub idle_buildings: bool,
    /// Pre-placed buildings on these tiles start unfinished at 50 HP (REQUIREMENTS.md §5.4c,
    /// §13.2): Hannibal's Crossing's half-built Town Center.
    pub unfinished: Vec<TilePos>,
    /// The player starting at this position wins if the match is still on when this many rounds
    /// have ended (REQUIREMENTS.md §13.6): Hannibal's Crossing's camp holds out 100 days.
    pub hold_out: Option<HoldOut>,
    /// Player i always starts at position i (no shuffle, REQUIREMENTS.md §13.2): Hannibal's
    /// Crossing gives seat 1 the elephants and seat 2 the camp.
    pub fixed_positions: bool,
}

/// A starting position that wins by holding out (`MapFile::hold_out`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldOut {
    /// 0-based index into `starting_positions` (1-based `position` in the map file).
    pub position: usize,
    pub rounds: u32,
}

/// `hold_out` as written in a map file: the starting position counts from 1.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHoldOut {
    position: usize,
    rounds: u32,
}

/// Everything placed for the player who starts here (REQUIREMENTS.md §13.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StartingPosition {
    pub objects: Vec<MapObject>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapObject {
    /// Building anchor for 2×2.
    pub pos: TilePos,
    pub kind: MapObjectKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MapObjectKind {
    Unit(UnitKind),
    Building(BuildingKind),
    /// The owner's hero when heroes are on, else a basic unit (`"HERO"` in the file).
    Hero,
}

/// Two disjoint pairs of starting-position indices.
pub type Pairing = [(usize, usize); 2];

#[derive(Debug, thiserror::Error)]
pub enum MapError {
    #[error("{map}: {source}")]
    Parse {
        map: MapId,
        source: serde_json::Error,
    },
    #[error("invalid map {map}:\n{}", .problems.join("\n"))]
    Invalid { map: MapId, problems: Vec<String> },
}

/// The file layout written by the map tooling.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMap {
    description: String,
    is_legacy: bool,
    map_size: String,
    game_map: Vec<Vec<String>>,
    resources: BTreeMap<String, String>,
    spawn_positions: Vec<BTreeMap<String, String>>,
    #[serde(default)]
    idle_buildings: bool,
    #[serde(default)]
    unfinished: Vec<String>,
    #[serde(default)]
    hold_out: Option<RawHoldOut>,
    #[serde(default)]
    fixed_positions: bool,
    /// A mission script's map (`crate::script`): a position may start empty, the script putting
    /// its units there later.
    #[serde(default)]
    scripted: bool,
}

impl MapFile {
    pub fn from_json(id: MapId, text: &str, data: &GameData) -> Result<MapFile, MapError> {
        let raw: RawMap = serde_json::from_str(text).map_err(|source| MapError::Parse {
            map: id.clone(),
            source,
        })?;
        let mut p = Vec::new();
        let map = build(id.clone(), raw, data, &mut p);
        match map {
            Some(map) if p.is_empty() => Ok(map),
            _ => Err(MapError::Invalid {
                map: id,
                problems: p,
            }),
        }
    }

    pub fn terrain_at(&self, pos: TilePos) -> &TerrainType {
        &self.tiles[usize::from(pos.y) * usize::from(self.width) + usize::from(pos.x)]
    }

    /// For a 2-player game on a 4-position map (REQUIREMENTS.md §13.2, DIVERGENCE §18 #22): the
    /// ways of splitting the 4 positions into two pairs that keep the closer pair farthest apart,
    /// ties broken by the larger total distance. Usually one split; ties return all of them.
    /// Distance is Manhattan between position anchors (`anchor2`). Empty unless 4 positions.
    pub fn opposite_pairings(&self) -> Vec<Pairing> {
        if self.starting_positions.len() != 4 {
            return Vec::new();
        }
        let anchors: Vec<(u32, u32)> = self.starting_positions.iter().map(anchor2).collect();
        let dist = |(a, b): (usize, usize)| {
            anchors[a].0.abs_diff(anchors[b].0) + anchors[a].1.abs_diff(anchors[b].1)
        };
        let splits: [Pairing; 3] = [[(0, 1), (2, 3)], [(0, 2), (1, 3)], [(0, 3), (1, 2)]];
        let score = |s: &Pairing| (dist(s[0]).min(dist(s[1])), dist(s[0]) + dist(s[1]));
        let best = splits.iter().map(score).max().unwrap();
        splits.into_iter().filter(|s| score(s) == best).collect()
    }
}

/// A position's anchor, doubled to stay integral: the centre of the bounding box of its tiles.
fn anchor2(start: &StartingPosition) -> (u32, u32) {
    let xs = start.objects.iter().map(|o| u32::from(o.pos.x));
    let ys = start.objects.iter().map(|o| u32::from(o.pos.y));
    (
        xs.clone().min().unwrap_or(0) + xs.max().unwrap_or(0),
        ys.clone().min().unwrap_or(0) + ys.max().unwrap_or(0),
    )
}

/// "(12, 3)" → (12, 3).
fn parse_pos(key: &str) -> Option<(u16, u16)> {
    let (x, y) = key.strip_prefix('(')?.strip_suffix(')')?.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

fn build(id: MapId, raw: RawMap, data: &GameData, p: &mut Vec<String>) -> Option<MapFile> {
    let height = raw.game_map.len();
    let width = raw.game_map.first().map_or(0, Vec::len);
    let max = usize::from(MAX_MAP_SIDE);
    if width == 0 || height == 0 || width > max || height > max {
        p.push(format!("size {width}×{height} is outside 1..={max}"));
        return None;
    }
    if raw.game_map.iter().any(|row| row.len() != width) {
        p.push("rows have different lengths".into());
        return None;
    }
    if parse_pos(&raw.map_size) != Some((width as u16, height as u16)) {
        p.push(format!(
            "map_size {} does not match the {width}×{height} grid",
            raw.map_size
        ));
    }
    let (width, height) = (width as u16, height as u16);
    let tiles: Vec<TerrainType> = raw
        .game_map
        .into_iter()
        .flatten()
        .map(|name| {
            TerrainType::from_name(&name).unwrap_or_else(|| {
                p.push(format!("unknown terrain {name}"));
                TerrainType::Plains
            })
        })
        .collect();
    for t in tiles.iter().collect::<BTreeSet<_>>() {
        if !data.terrain.contains_key(t) {
            p.push(format!("unknown terrain {t}"));
        }
    }
    let terrain = |pos: TilePos| {
        data.terrain
            .get(&tiles[usize::from(pos.y) * usize::from(width) + usize::from(pos.x)])
    };
    let in_bounds = |key: &str, what: &str, p: &mut Vec<String>| match parse_pos(key) {
        Some((x, y)) if x < width && y < height => Some(TilePos::new(x, y)),
        _ => {
            p.push(format!("{what} at {key:?} is not a tile of the map"));
            None
        }
    };

    let mut map = MapFile {
        id,
        description: raw.description,
        legacy: raw.is_legacy,
        width,
        height,
        tiles: Vec::new(),
        starting_positions: Vec::new(),
        relics: Vec::new(),
        ruins: Vec::new(),
        pickups: Vec::new(),
        resource_tiles: Vec::new(),
        fish: Vec::new(),
        idle_buildings: raw.idle_buildings,
        unfinished: Vec::new(),
        hold_out: None,
        fixed_positions: raw.fixed_positions,
    };

    for (key, kind) in &raw.resources {
        let Some(pos) = in_bounds(key, kind, p) else {
            continue;
        };
        let Some(t) = terrain(pos) else { continue };
        let naval = t.special.contains(TerrainSpecial::NavalOnly);
        if (kind == "FISH") != naval {
            p.push(format!("{kind} at {key} on {}", t.kind));
            continue;
        }
        match kind.as_str() {
            "FOOD" => map.resource_tiles.push((pos, ResourceTileKind::Wheat)),
            "GOLD" => map
                .resource_tiles
                .push((pos, ResourceTileKind::GoldDeposit)),
            "RUINS" => map.ruins.push(pos),
            "RELIC" => map.relics.push(pos),
            "GOAT" => map.pickups.push((pos, PickupKind::Goat)),
            "COINS" => map.pickups.push((pos, PickupKind::Coin)),
            "FISH" => map.fish.push(pos),
            other => p.push(format!("unknown resource {other:?} at {key}")),
        }
    }

    if !(2..=4).contains(&raw.spawn_positions.len()) {
        p.push(format!(
            "{} starting positions; need 2 to 4",
            raw.spawn_positions.len()
        ));
    }
    let wheat_or_gold: BTreeMap<TilePos, ResourceTileKind> =
        map.resource_tiles.iter().copied().collect();
    let mut unit_tiles = BTreeSet::new();
    let mut building_tiles = BTreeSet::new();
    for (i, spawn) in raw.spawn_positions.iter().enumerate() {
        if spawn.is_empty() && !raw.scripted {
            p.push(format!("starting position {i} is empty"));
        }
        let mut objects = Vec::new();
        for (key, name) in spawn {
            let ctx = format!("position {i}: {name} at {key}");
            let Some(pos) = in_bounds(key, &ctx, p) else {
                continue;
            };
            let kind = if name == "HERO" {
                MapObjectKind::Hero
            } else if let Ok(b) = ron::from_str::<BuildingKind>(name) {
                MapObjectKind::Building(b)
            } else if let Some(u) = UnitKind::from_name(name) {
                MapObjectKind::Unit(u)
            } else {
                p.push(format!("{ctx}: unknown unit {name}"));
                continue;
            };
            match &kind {
                MapObjectKind::Building(b) => match data.buildings.get(b) {
                    None => p.push(format!("{ctx}: building not in this game's data")),
                    Some(rec) => {
                        for tile in footprint(rec, pos) {
                            let fits = tile.and_then(|t| terrain(t).map(|r| (t, r)));
                            match fits {
                                Some((t, r)) if building_fits(rec, r, wheat_or_gold.get(&t)) => {
                                    if !building_tiles.insert(t) {
                                        p.push(format!("{ctx}: two buildings on one tile"));
                                    }
                                }
                                _ => p.push(format!("{ctx}: cannot be built there")),
                            }
                        }
                    }
                },
                MapObjectKind::Unit(u) if !data.units.contains_key(u) => {
                    p.push(format!("{ctx}: unknown unit {u}"));
                }
                // Only land matters: an original map starts a cavalry hero in swamp (twin_peaks,
                // brittania). SWAMP and the like stop units entering, not standing.
                MapObjectKind::Unit(_) | MapObjectKind::Hero => {
                    if let Some(t) = terrain(pos).filter(|t| !is_land(t)) {
                        p.push(format!("{ctx}: a unit cannot stand on {}", t.kind));
                    }
                    if !unit_tiles.insert(pos) {
                        p.push(format!("{ctx}: two units on one tile"));
                    }
                }
            }
            objects.push(MapObject { pos, kind });
        }
        map.starting_positions.push(StartingPosition { objects });
    }
    for key in &raw.unfinished {
        let Some(pos) = in_bounds(key, "an unfinished building", p) else {
            continue;
        };
        if building_tiles.contains(&pos) {
            map.unfinished.push(pos);
        } else {
            p.push(format!("unfinished at {key}: no building there"));
        }
    }
    if let Some(h) = &raw.hold_out {
        if h.position == 0 || h.position > map.starting_positions.len() || h.rounds == 0 {
            p.push(format!(
                "hold_out: position {} of {}, {} rounds",
                h.position,
                map.starting_positions.len(),
                h.rounds
            ));
        } else {
            map.hold_out = Some(HoldOut {
                position: h.position - 1,
                rounds: h.rounds,
            });
        }
    }
    map.tiles = tiles;
    Some(map)
}

/// The tiles of a building anchored at `pos`: 2×2 buildings also cover the tiles to the left,
/// above, and above-left (`buildings.csv` placement rule). `None` for a tile off the map.
fn footprint(rec: &BuildingRecord, pos: TilePos) -> Vec<Option<TilePos>> {
    let mut tiles = vec![Some(pos)];
    if rec.footprint == 2 {
        for (dx, dy) in [(1, 0), (1, 1), (0, 1)] {
            tiles.push(match (pos.x.checked_sub(dx), pos.y.checked_sub(dy)) {
                (Some(x), Some(y)) => Some(TilePos::new(x, y)),
                _ => None,
            });
        }
    }
    tiles
}

fn building_fits(
    rec: &BuildingRecord,
    t: &TerrainRecord,
    resource: Option<&ResourceTileKind>,
) -> bool {
    let needs = match rec.kind {
        BuildingKind::Mill => Some(ResourceTileKind::Wheat),
        BuildingKind::Mine => Some(ResourceTileKind::GoldDeposit),
        _ => None,
    };
    rec.building_category
        .is_none_or(|c| t.buildings_allowed.contains(c))
        && needs.is_none_or(|n| resource == Some(&n))
}

/// Whether a land unit may stand on the tile.
fn is_land(t: &TerrainRecord) -> bool {
    t.speed_cost.is_some() && !t.special.contains(TerrainSpecial::Impassable)
}
