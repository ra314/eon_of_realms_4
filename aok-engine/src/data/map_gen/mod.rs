//! Procedural maps (ARCHITECTURE.md §23.3).
//!
//! The map is planned around what the game is played for: places to found towns, and the ground
//! between them. In order:
//!
//! 1. **Relief.** Elevation from domain-warped fractal noise, shaped by the style (coasts pulled
//!    down at the edges, ridges for highlands). Sea, mountains and hills are cut at percentiles, so
//!    each style keeps its terrain shares on every seed and size.
//! 2. **Water.** Rain drains downhill: a priority flood from the sea and the map edge gives every
//!    land tile its downstream neighbour, deep pits become lakes, and the tiles that collect enough
//!    upstream flow become rivers, so tributaries join and every river reaches the sea or the edge.
//!    Rivers cannot be walked, so they are front lines; fords are placed along them.
//! 3. **Climate.** Moisture (noise, more near water) and temperature (noise, cooler higher up) pick
//!    desert, swamp, forest or plains for the lowland.
//! 4. **Town sites.** Places a Town Center can go with room for town buildings, spaced apart.
//!    Every site gets a gold deposit and a Wheat tile with plains around it for Farms, so every
//!    expansion works.
//! 5. **Starts.** With `mirrored` and 2 or 4 players, the map is symmetric (a half turn, or mirrored
//!    quarters) and every edit is made to all images of a tile, so each player gets the same land.
//!    Otherwise the starts are the sites farthest apart, and fairness is enforced by travel time:
//!    each player gets as many uncontested sites, and their pickups at the same distances.
//! 6. **Pickups and relics.** Goats near each start, Ruins and Coins in each player's land at
//!    matched distances, Relics on the ground equally far from two players.
//! 7. **Roads** (optional), grown from the starts to every site; a road already laid is cheap to
//!    reuse, so routes merge into trunk roads. Roads bridge rivers.
//!
//! Everything is integer arithmetic and the generator has its own `PrngState` seeded with
//! `MatchConfig::map_seed`, so a seed gives the same map on every machine. The result is map-file
//! JSON (the `Maps/` format), loaded and validated by `MapFile::from_json` like any map.

mod grid;
mod noise;

use super::map::{MapError, MapFile};
use super::{GameData, MapId};
use crate::prng::PrngState;
use grid::{Grid, Idx, Rules, SymKind, Symmetry, UNREACHED, cheapest, percentile, trace};
use noise::{Fbm, ONE, field};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Maps drawn before giving up (a draw fails if it has too few town sites for the starts).
pub const ATTEMPTS: u32 = 20;
/// The smallest side: room for the starts and their sites.
pub const MIN_SIDE: u16 = 20;
/// Minimum Manhattan distance between town sites (Town Centers need 6, §5.4a).
const SITE_SPACING: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapStyle {
    /// A landmass with coasts and a few rivers.
    Continental,
    /// Many rivers and fords: fights over crossings.
    RiverValleys,
    /// Mountain ridges with passes between them.
    Highlands,
    /// Inland, dotted with lakes.
    Lakelands,
    /// Dry land with oases and few rivers.
    Desert,
}

impl MapStyle {
    pub const ALL: [MapStyle; 5] = [
        MapStyle::Continental,
        MapStyle::RiverValleys,
        MapStyle::Highlands,
        MapStyle::Lakelands,
        MapStyle::Desert,
    ];

    pub fn name(self) -> &'static str {
        match self {
            MapStyle::Continental => "Continental",
            MapStyle::RiverValleys => "River Valleys",
            MapStyle::Highlands => "Highlands",
            MapStyle::Lakelands => "Lakelands",
            MapStyle::Desert => "Desert",
        }
    }

    fn params(self) -> Style {
        // sea, falloff, ridges, lake depth, river flow, mountains, hills, desert, swamp, forest,
        // ford spacing
        let s = |sea, falloff, ridges, lake, river, mtn, hill, desert, swamp, forest, ford| Style {
            sea,
            falloff,
            ridges,
            lake_depth: lake,
            river_flow: river,
            mountains: mtn,
            hills: hill,
            desert,
            swamp,
            forest,
            ford_spacing: ford,
        };
        match self {
            MapStyle::Continental => s(200, 1600, false, 750, 40, 50, 110, 180, 50, 200, 9),
            MapStyle::RiverValleys => s(90, 700, false, 800, 16, 40, 100, 120, 70, 220, 7),
            MapStyle::Highlands => s(60, 500, true, 400, 34, 150, 200, 100, 30, 220, 8),
            MapStyle::Lakelands => s(0, 0, false, 110, 60, 40, 100, 70, 80, 250, 9),
            MapStyle::Desert => s(60, 600, false, 1000, 70, 50, 140, 640, 20, 60, 9),
        }
    }
}

/// Per-style shape. Shares are in thousandths: `sea` of all tiles, `mountains` and `hills` of
/// the land, `desert` of the land, `swamp` and `forest` of the remaining lowland.
struct Style {
    sea: u32,
    /// How hard the edges are pulled down, thousandths of a standard deviation.
    falloff: i64,
    ridges: bool,
    /// Pits deeper than this (thousandths of a standard deviation) become lakes.
    lake_depth: i64,
    /// A river forms where this many tiles drain through, per 2500 tiles of map.
    river_flow: u32,
    mountains: u32,
    hills: u32,
    desert: u32,
    swamp: u32,
    forest: u32,
    ford_spacing: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapGenParams {
    pub width: u16,
    pub height: u16,
    /// 2–4: one start each.
    pub players: u8,
    pub style: MapStyle,
    /// With 2 or 4 players: a symmetric map, the same land for everyone.
    pub mirrored: bool,
    pub roads: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum MapGenError {
    #[error("map sides must be {MIN_SIDE} to {max}", max = super::map::MAX_MAP_SIDE)]
    Size,
    #[error("a map needs 2 to 4 players")]
    Players,
    #[error("no map with room for {0} starts in {ATTEMPTS} attempts; try a larger size")]
    NoStarts(u8),
    #[error(transparent)]
    Invalid(#[from] MapError),
}

/// The map id for a seed, e.g. `rand_00c0ffee`.
pub fn map_id(seed: u64) -> MapId {
    MapId::new(&format!("rand_{seed:08x}"))
}

/// A procedural map, validated.
pub fn generate(seed: u64, params: MapGenParams, data: &GameData) -> Result<MapFile, MapGenError> {
    let text = generate_json(seed, params, data)?;
    Ok(MapFile::from_json(map_id(seed), &text, data)?)
}

/// A procedural map as map-file JSON (the `Maps/` format).
pub fn generate_json(
    seed: u64,
    params: MapGenParams,
    data: &GameData,
) -> Result<String, MapGenError> {
    let max = super::map::MAX_MAP_SIDE;
    if !(MIN_SIDE..=max).contains(&params.width) || !(MIN_SIDE..=max).contains(&params.height) {
        return Err(MapGenError::Size);
    }
    if !(2..=4).contains(&params.players) {
        return Err(MapGenError::Players);
    }
    let rules = Rules::new(data);
    let mut rng = PrngState::from_seed(seed);
    for _ in 0..ATTEMPTS {
        if let Some(map) = Generator::new(params, &rules, &mut rng).run() {
            let name = NAMES[rng.pick_one(NAMES.len() as u32) as usize];
            return Ok(map.to_json(name, params).to_string());
        }
    }
    Err(MapGenError::NoStarts(params.players))
}

// --- The generator -------------------------------------------------------------------------

const WATER: &str = "OCEAN";
const RIVER: &str = "RIVER";
const FORD: &str = "FORD";
const BRIDGE: &str = "BRIDGE";

fn is_wet(t: &str) -> bool {
    matches!(t, WATER | RIVER | FORD | BRIDGE)
}

fn is_desertish(t: &str) -> bool {
    matches!(
        t,
        "DESERT" | "DESERT_HILLS" | "DESERT_MOUNTAIN" | "DESERT_ROAD"
    )
}

/// The map's resource kinds, as written in map files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Res {
    Gold,
    Wheat,
    Ruins,
    Coins,
    Goat,
    Relic,
}

impl Res {
    fn file_name(self) -> &'static str {
        match self {
            Res::Gold => "GOLD",
            Res::Wheat => "FOOD",
            Res::Ruins => "RUINS",
            Res::Coins => "COINS",
            Res::Goat => "GOAT",
            Res::Relic => "RELIC",
        }
    }
}

struct Generator<'a, 'r> {
    p: MapGenParams,
    style: Style,
    rules: &'a Rules<'a>,
    rng: &'r mut PrngState,
    grid: Grid,
    sym: Symmetry,
    /// Elevation, for the water and terrain steps.
    elev: Vec<i64>,
    /// Kept clear of resources: town sites, their town-building tiles, Farm tiles.
    reserved: Vec<bool>,
    /// Farm tiles around each Wheat: kept clear of roads too (Farms need plains).
    farmland: Vec<bool>,
    resources: Vec<Option<Res>>,
    sites: Vec<Idx>,
    starts: Vec<Idx>,
    salt: u64,
}

/// The finished map.
struct Generated {
    grid: Grid,
    resources: Vec<(Idx, Res)>,
    /// Per start: Villager, hero, Militia tiles.
    starts: Vec<[Idx; 3]>,
}

impl<'a, 'r> Generator<'a, 'r> {
    fn new(p: MapGenParams, rules: &'a Rules<'a>, rng: &'r mut PrngState) -> Self {
        let (w, h) = (usize::from(p.width), usize::from(p.height));
        let kind = match (p.mirrored, p.players) {
            (true, 2) => SymKind::Rot180,
            (true, 4) if w == h => SymKind::Rot90,
            (true, 4) => SymKind::Quad,
            _ => SymKind::None,
        };
        let salt = rng.next_u64();
        Self {
            style: p.style.params(),
            p,
            rules,
            rng,
            grid: Grid::new(w, h, "PLAINS"),
            sym: Symmetry::new(kind, w, h),
            elev: Vec::new(),
            reserved: vec![false; w * h],
            farmland: vec![false; w * h],
            resources: vec![None; w * h],
            sites: Vec::new(),
            starts: Vec::new(),
            salt,
        }
    }

    fn run(mut self) -> Option<Generated> {
        self.relief();
        let (lakes, rivers) = self.water();
        self.climate(&lakes, &rivers);
        self.make_symmetric();
        self.fords();
        self.find_sites();
        self.choose_starts()?;
        self.connect_starts();
        self.keep_reachable_sites();
        self.balance_sites();
        self.equip_sites();
        self.place_pickups();
        if self.p.roads {
            self.roads();
        }
        Some(self.finish())
    }

    /// A random number per tile for breaking ties, fixed for this map.
    fn jitter(&self, i: Idx) -> u64 {
        let mut z = self.salt ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z ^ (z >> 31)
    }

    fn pick(&mut self, n: usize) -> usize {
        self.rng.pick_one(n.max(1) as u32) as usize
    }

    /// Sets a tile and all its images.
    fn set(&mut self, i: Idx, t: &'static str) {
        for j in self.sym.orbit(i) {
            self.grid.t[j] = t;
        }
    }

    fn put(&mut self, i: Idx, r: Res) {
        for j in self.sym.orbit(i) {
            self.resources[j] = Some(r);
        }
    }

    fn reserve(&mut self, i: Idx) {
        for j in self.sym.orbit(i) {
            self.reserved[j] = true;
        }
    }

    /// Land a unit can walk on.
    fn walkable(&self, i: Idx) -> bool {
        self.rules.speed(self.grid.t[i]).is_some()
    }

    /// Free for a resource: walkable, not water-borne, not reserved or taken, and the same for
    /// every image (a fixed point of the symmetry is shared, so it stays neutral).
    fn free(&self, i: Idx) -> bool {
        self.sym.orbit(i).into_iter().all(|j| {
            self.walkable(j)
                && !is_wet(self.grid.t[j])
                && !self.reserved[j]
                && self.resources[j].is_none()
        })
    }

    // --- 1. Relief ------------------------------------------------------------------------

    fn relief(&mut self) {
        let side = self.grid.w.min(self.grid.h) as i64;
        let cell = (side / 4).clamp(8, 24);
        let base = Fbm::new(self.rng, 4, cell);
        let wx = Fbm::new(self.rng, 2, cell * 2);
        let wy = Fbm::new(self.rng, 2, cell * 2);
        let mut e = field(&self.grid, &self.sym, &base, Some((&wx, &wy, 5)));
        if self.style.ridges {
            // Ridges along the zero lines of a second field: mountain chains with passes.
            let ridge_noise = Fbm::new(self.rng, 3, cell);
            let r = field(&self.grid, &self.sym, &ridge_noise, Some((&wx, &wy, 3)));
            let ridged = noise::normalise(r.iter().map(|v| -v.abs()).collect());
            for (a, b) in e.iter_mut().zip(ridged) {
                *a = *a / 2 + b;
            }
        }
        // Pull the edges down: coasts.
        let margin = (side * 22 / 100).max(1);
        for (i, v) in e.iter_mut().enumerate() {
            let (x, y) = self.grid.xy(i);
            let d = x.min(y).min(self.grid.w - 1 - x).min(self.grid.h - 1 - y) as i64;
            if d < margin {
                let f = (margin - d) * ONE / margin;
                *v -= self.style.falloff * f / 1000 * f / ONE;
            }
        }
        self.elev = e;
    }

    // --- 2. Water --------------------------------------------------------------------------

    /// Sea, lakes and rivers. Returns which tiles are lakes and rivers.
    fn water(&mut self) -> (Vec<bool>, Vec<bool>) {
        let n = self.grid.len();
        let sea_level = if self.style.sea == 0 {
            i64::MIN
        } else {
            percentile(self.elev.clone(), self.style.sea)
        };
        let sea: Vec<bool> = self.elev.iter().map(|e| *e < sea_level).collect();

        // Priority flood with an epsilon of 1: every land tile gets a strictly lower downstream
        // neighbour leading to the sea or the edge. Ties go by canonical tile, so a symmetric map
        // drains symmetrically.
        let mut filled = self.elev.clone();
        let mut down: Vec<Idx> = (0..n).collect();
        let mut done = vec![false; n];
        let mut heap = std::collections::BinaryHeap::new();
        for i in 0..n {
            if sea[i] || self.grid.on_edge(i) {
                done[i] = true;
                heap.push(std::cmp::Reverse((filled[i], self.sym.canonical(i), i)));
            }
        }
        let mut order = Vec::with_capacity(n);
        while let Some(std::cmp::Reverse((f, _, i))) = heap.pop() {
            order.push(i);
            for j in self.grid.cardinal(i) {
                if done[j] {
                    continue;
                }
                done[j] = true;
                filled[j] = filled[j].max(f + 1);
                down[j] = i;
                heap.push(std::cmp::Reverse((filled[j], self.sym.canonical(j), j)));
            }
        }
        let lakes: Vec<bool> = (0..n)
            .map(|i| !sea[i] && filled[i] - self.elev[i] > self.style.lake_depth * ONE / 2000)
            .collect();
        // Flow: each tile passes its rain, plus everything above it, downstream.
        let mut flow = vec![1u32; n];
        for &i in order.iter().rev() {
            if down[i] != i && !sea[i] {
                flow[down[i]] += flow[i];
            }
        }
        let area = n as u32;
        let threshold = (self.style.river_flow * area / 2500).max(8);
        let rivers: Vec<bool> = (0..n)
            .map(|i| !sea[i] && !lakes[i] && flow[i] >= threshold)
            .collect();
        for i in 0..n {
            if sea[i] || lakes[i] {
                self.grid.t[i] = WATER;
            } else if rivers[i] {
                self.grid.t[i] = RIVER;
            }
        }
        (lakes, rivers)
    }

    // --- 3. Climate ------------------------------------------------------------------------

    fn climate(&mut self, _lakes: &[bool], _rivers: &[bool]) {
        let n = self.grid.len();
        let cell = (self.grid.w.min(self.grid.h) as i64 / 3).clamp(10, 30);
        let moist_noise = Fbm::new(self.rng, 3, cell);
        let temp_noise = Fbm::new(self.rng, 2, cell * 2);
        let forest_noise = Fbm::new(self.rng, 3, 6);
        let moist = field(&self.grid, &self.sym, &moist_noise, None);
        let temp = field(&self.grid, &self.sym, &temp_noise, None);
        let patches = field(&self.grid, &self.sym, &forest_noise, None);

        // Tiles from water, up to 10.
        let wet: Vec<(Idx, u32)> = (0..n)
            .filter(|i| is_wet(self.grid.t[*i]))
            .map(|i| (i, 0))
            .collect();
        let (near, _) = cheapest(&self.grid, &wet, &|_| Some(1));
        let water_dist = |i: Idx| near[i].min(10) as i64;

        let land: Vec<Idx> = (0..n).filter(|i| !is_wet(self.grid.t[*i])).collect();
        let elev_land: Vec<i64> = land.iter().map(|i| self.elev[*i]).collect();
        let mountain_line = percentile(elev_land.clone(), 1000 - self.style.mountains);
        let hill_line = percentile(elev_land, 1000 - self.style.mountains - self.style.hills);
        let wetness = |i: Idx| moist[i] + (10 - water_dist(i)) * ONE / 24;
        let aridity = |i: Idx| temp[i] - wetness(i) - self.elev[i] / 4;
        let desert_line = percentile(
            land.iter().map(|i| aridity(*i)).collect(),
            1000 - self.style.desert,
        );

        let mut lowland = Vec::new();
        for &i in &land {
            let desert = aridity(i) >= desert_line && self.style.desert > 0;
            let e = self.elev[i];
            self.grid.t[i] = if e >= mountain_line {
                if desert {
                    "DESERT_MOUNTAIN"
                } else {
                    "MOUNTAIN"
                }
            } else if e >= hill_line {
                if desert { "DESERT_HILLS" } else { "HILLS" }
            } else if desert {
                "DESERT"
            } else {
                lowland.push(i);
                "PLAINS"
            };
        }
        // Swamps: the wettest low ground by water.
        let swampy = |i: Idx| wetness(i) - self.elev[i];
        let by_water: Vec<Idx> = lowland
            .iter()
            .copied()
            .filter(|i| water_dist(*i) <= 2)
            .collect();
        let swamp_count = lowland.len() * self.style.swamp as usize / 1000;
        if swamp_count > 0 && !by_water.is_empty() {
            let line = percentile(
                by_water.iter().map(|i| swampy(*i)).collect(),
                1000 - (swamp_count * 1000 / by_water.len()).min(1000) as u32,
            );
            for &i in &by_water {
                if swampy(i) >= line {
                    self.grid.t[i] = "SWAMP";
                }
            }
        }
        // Forest in patches where it is wet enough.
        let rest: Vec<Idx> = lowland
            .into_iter()
            .filter(|i| self.grid.t[*i] == "PLAINS")
            .collect();
        let woody = |i: Idx| patches[i] + wetness(i) / 2;
        let forest_line = percentile(
            rest.iter().map(|i| woody(*i)).collect(),
            1000 - self.style.forest,
        );
        for &i in &rest {
            if woody(i) >= forest_line {
                self.grid.t[i] = "FOREST";
            }
        }
    }

    /// Copies each tile's canonical image over its orbit, so a mirrored map is exactly mirrored
    /// (the fields are already symmetric; this settles rounding at the seams).
    fn make_symmetric(&mut self) {
        let before = self.grid.t.clone();
        for i in 0..self.grid.len() {
            self.grid.t[i] = before[self.sym.canonical(i)];
        }
    }

    /// Fords on straight stretches of river, spaced out.
    fn fords(&mut self) {
        let crossing = |g: &Grid, i: Idx| -> bool {
            if g.t[i] != RIVER {
                return false;
            }
            let (x, y) = g.xy(i);
            if x == 0 || y == 0 || x + 1 == g.w || y + 1 == g.h {
                return false;
            }
            let wet = |j: Idx| is_wet(g.t[j]);
            let (n, s, e, w) = (i - g.w, i + g.w, i + 1, i - 1);
            (wet(n) && wet(s) && !wet(e) && !wet(w)) || (wet(e) && wet(w) && !wet(n) && !wet(s))
        };
        let mut candidates: Vec<Idx> = (0..self.grid.len())
            .filter(|i| self.sym.canonical(*i) == *i)
            .filter(|i| {
                self.sym
                    .orbit(*i)
                    .into_iter()
                    .all(|j| crossing(&self.grid, j))
            })
            .collect();
        let mut placed: Vec<Idx> = Vec::new();
        while !candidates.is_empty() {
            let c = candidates.swap_remove(self.pick(candidates.len()));
            let images = self.sym.orbit(c);
            let clear = images.iter().all(|a| {
                placed
                    .iter()
                    .all(|b| self.grid.manhattan(*a, *b) >= self.style.ford_spacing)
            });
            if clear {
                self.set(c, FORD);
                placed.extend(images);
            }
        }
    }

    // --- 4. Town sites ---------------------------------------------------------------------

    fn site_ok(&self, i: Idx) -> bool {
        let g = &self.grid;
        let (x, y) = g.xy(i);
        if x < 1 || y < 1 || x + 2 > g.w || y + 2 > g.h || !self.rules.town_ok(g.t[i]) {
            return false;
        }
        g.cardinal(i)
            .filter(|j| self.rules.town_ok(g.t[*j]))
            .count()
            >= 3
    }

    /// How much buildable land is around: the 7 × 7 box.
    fn openness(&self, i: Idx) -> i64 {
        let (x, y) = self.grid.xy(i);
        let mut n = 0;
        for yy in y.saturating_sub(3)..(y + 4).min(self.grid.h) {
            for xx in x.saturating_sub(3)..(x + 4).min(self.grid.w) {
                let t = self.grid.t[self.grid.idx(xx, yy)];
                n += i64::from(self.rules.town_ok(t)) * 2
                    + i64::from(self.walkable(self.grid.idx(xx, yy)));
            }
        }
        n
    }

    fn find_sites(&mut self) {
        let mut candidates: Vec<(i64, Idx)> = (0..self.grid.len())
            .filter(|i| self.sym.canonical(*i) == *i)
            .filter(|i| self.sym.orbit(*i).into_iter().all(|j| self.site_ok(j)))
            .map(|i| (self.openness(i) * 16 + (self.jitter(i) % 48) as i64, i))
            .collect();
        candidates.sort_by_key(|(s, i)| (std::cmp::Reverse(*s), *i));
        let mut sites: Vec<Idx> = Vec::new();
        for (_, c) in candidates {
            let images = self.sym.orbit(c);
            let apart = images.iter().enumerate().all(|(k, a)| {
                sites
                    .iter()
                    .chain(&images[..k])
                    .all(|b| self.grid.manhattan(*a, *b) >= SITE_SPACING)
            });
            if apart {
                sites.extend(images);
            }
        }
        self.sites = sites;
    }

    // --- 5. Starts -------------------------------------------------------------------------

    fn walk_cost(&self) -> impl Fn(Idx) -> Option<u32> + '_ {
        move |i| self.rules.speed(self.grid.t[i])
    }

    fn choose_starts(&mut self) -> Option<()> {
        let players = usize::from(self.p.players);
        if self.sym.order() == players {
            // Mirrored: the site whose images are farthest apart (in steps of 4), then the most
            // open.
            let best = self
                .sites
                .iter()
                .copied()
                .filter(|s| self.sym.orbit(*s).len() == players)
                .max_by_key(|s| {
                    let o = self.sym.orbit(*s);
                    let spread = (0..o.len())
                        .flat_map(|a| (a + 1..o.len()).map(move |b| (a, b)))
                        .map(|(a, b)| self.grid.manhattan(o[a], o[b]))
                        .min()
                        .unwrap_or(0);
                    (spread / 4, self.openness(*s), std::cmp::Reverse(*s))
                })?;
            self.starts = (0..players).map(|g| self.sym.apply(g, best)).collect();
            return Some(());
        }
        // Otherwise: of the most open sites, the set whose closest pair is farthest apart by
        // travel, then whose distances are most even.
        let mut top: Vec<Idx> = self.sites.clone();
        top.sort_by_key(|s| (std::cmp::Reverse(self.openness(*s)), *s));
        top.truncate(20);
        if top.len() < players {
            return None;
        }
        let travel: Vec<Vec<u32>> = top
            .iter()
            .map(|s| cheapest(&self.grid, &[(*s, 0)], &self.walk_cost()).0)
            .collect();
        let mut best: Option<((u32, i64), Vec<usize>)> = None;
        let mut combo: Vec<usize> = (0..players).collect();
        loop {
            let mut dists = Vec::new();
            for a in 0..players {
                for b in a + 1..players {
                    dists.push(travel[combo[a]][top[combo[b]]]);
                }
            }
            if dists.iter().all(|d| *d != UNREACHED) {
                let lo = *dists.iter().min().unwrap_or(&0);
                let hi = *dists.iter().max().unwrap_or(&0);
                let key = (lo, -i64::from(hi - lo));
                if best.as_ref().is_none_or(|b| key > b.0) {
                    best = Some((key, combo.clone()));
                }
            }
            if !next_combination(&mut combo, top.len()) {
                break;
            }
        }
        // Unconnected starts are joined later; fall back to the first sites if none were.
        let chosen = best.map_or_else(|| (0..players).collect(), |b| b.1);
        self.starts = chosen.into_iter().map(|k| top[k]).collect();
        Some(())
    }

    /// Joins every start to the first by land: rivers on the cheapest crossing become fords,
    /// sea becomes a land bridge.
    fn connect_starts(&mut self) {
        for _ in 0..self.starts.len() {
            let (dist, _) = cheapest(&self.grid, &[(self.starts[0], 0)], &self.walk_cost());
            let Some(&cut_off) = self.starts.iter().find(|s| dist[**s] == UNREACHED) else {
                return;
            };
            let bridging = |i: Idx| -> Option<u32> {
                match self.grid.t[i] {
                    RIVER => Some(20),
                    WATER => Some(40),
                    t => self.rules.speed(t),
                }
            };
            let (_, from) = cheapest(&self.grid, &[(self.starts[0], 0)], &bridging);
            let path = trace(&from, cut_off);
            let mut last_land = "PLAINS";
            for i in path {
                match self.grid.t[i] {
                    RIVER => self.set(i, FORD),
                    WATER => self.set(
                        i,
                        if is_desertish(last_land) {
                            "DESERT"
                        } else {
                            "PLAINS"
                        },
                    ),
                    t => last_land = t,
                }
            }
        }
    }

    fn keep_reachable_sites(&mut self) {
        let sources: Vec<(Idx, u32)> = self.starts.iter().map(|s| (*s, 0)).collect();
        let (dist, _) = cheapest(&self.grid, &sources, &self.walk_cost());
        let starts = self.starts.clone();
        self.sites
            .retain(|s| dist[*s] != UNREACHED || starts.contains(s));
        for s in self.sites.clone() {
            self.reserve(s);
            for j in self.grid.cardinal(s) {
                self.reserve(j);
            }
        }
    }

    /// Travel cost from each start to every tile.
    fn travel(&self) -> Vec<Vec<u32>> {
        self.starts
            .iter()
            .map(|s| cheapest(&self.grid, &[(*s, 0)], &self.walk_cost()).0)
            .collect()
    }

    /// Nearest start and margin to the next nearest, per tile.
    fn territory(travel: &[Vec<u32>], i: Idx) -> (usize, u32) {
        let mut d: Vec<(u32, usize)> = travel.iter().enumerate().map(|(p, t)| (t[i], p)).collect();
        d.sort();
        let margin = d.get(1).map_or(u32::MAX, |n| n.0.saturating_sub(d[0].0));
        (d[0].1, margin)
    }

    /// Without symmetry: every player keeps as many uncontested sites as the poorest; the
    /// surplus sites farthest from their owner lose their resources.
    fn balance_sites(&mut self) {
        if self.sym.kind != SymKind::None {
            return;
        }
        let travel = self.travel();
        let mut owned: Vec<Vec<(u32, Idx)>> = vec![Vec::new(); self.starts.len()];
        for &s in &self.sites {
            let (p, margin) = Self::territory(&travel, s);
            if margin > 4 {
                owned[p].push((travel[p][s], s));
            }
        }
        let keep = owned.iter().map(Vec::len).min().unwrap_or(0);
        let mut dropped = Vec::new();
        for list in &mut owned {
            list.sort();
            dropped.extend(list.drain(keep..).map(|(_, s)| s));
        }
        self.sites.retain(|s| !dropped.contains(s));
    }

    // --- 4b. Site resources ----------------------------------------------------------------

    /// Gold and Wheat for every site, made workable by small terrain changes if needed.
    fn equip_sites(&mut self) {
        let canon: Vec<Idx> = self
            .sites
            .iter()
            .copied()
            .filter(|s| self.sym.canonical(*s) == *s)
            .collect();
        for s in canon {
            self.equip(s);
        }
    }

    fn ring(&self, s: Idx, lo: u32, hi: u32) -> Vec<Idx> {
        (0..self.grid.len())
            .filter(|i| (lo..=hi).contains(&self.grid.manhattan(s, *i)))
            .collect()
    }

    fn equip(&mut self, s: Idx) {
        // Gold, best on hills or mountains.
        let hilly =
            |t: &str| matches!(t, "HILLS" | "MOUNTAIN" | "DESERT_HILLS" | "DESERT_MOUNTAIN");
        let gold = self
            .ring(s, 2, 4)
            .into_iter()
            .filter(|i| self.free(*i) && self.rules.mine_ok(self.grid.t[*i]))
            .max_by_key(|i| {
                (
                    hilly(self.grid.t[*i]),
                    self.jitter(*i),
                    std::cmp::Reverse(*i),
                )
            });
        if let Some(g) = gold {
            if !hilly(self.grid.t[g]) {
                let t = if is_desertish(self.grid.t[g]) {
                    "DESERT_HILLS"
                } else {
                    "HILLS"
                };
                self.set(g, t);
            }
            self.put(g, Res::Gold);
        }
        // Wheat with as many plains around it as can be had, then made plains.
        let wheat = self
            .ring(s, 2, 5)
            .into_iter()
            .filter(|i| self.free(*i) && !matches!(self.grid.t[*i], "MOUNTAIN" | "DESERT_MOUNTAIN"))
            .max_by_key(|i| {
                let around = self
                    .grid
                    .cardinal(*i)
                    .filter(|j| {
                        self.rules.farm_ok(self.grid.t[*j])
                            && !self.reserved[*j]
                            && self.resources[*j].is_none()
                    })
                    .count();
                (
                    around,
                    self.rules.farm_ok(self.grid.t[*i]),
                    self.jitter(*i),
                    std::cmp::Reverse(*i),
                )
            });
        if let Some(w) = wheat {
            self.set(w, "PLAINS");
            self.put(w, Res::Wheat);
            for j in self.grid.cardinal(w).collect::<Vec<_>>() {
                let t = self.grid.t[j];
                if !is_wet(t) && !self.reserved[j] && self.resources[j].is_none() {
                    self.set(j, "PLAINS");
                    self.reserve(j);
                    for k in self.sym.orbit(j) {
                        self.farmland[k] = true;
                    }
                }
            }
        }
    }

    // --- 6. Pickups and relics -------------------------------------------------------------

    fn place_pickups(&mut self) {
        let travel = self.travel();
        let area = self.grid.len() as u32;
        let players = self.starts.len() as u32;
        // The original's densities (Asia Major: per 1408 tiles, 18 Ruins, 9 Coins, 9 Goats),
        // shared between the players.
        let per_player = |per_1408: u32| (per_1408 * area / 1408 / players).max(1);
        let mut items: Vec<Res> = Vec::new();
        items.extend(std::iter::repeat_n(Res::Goat, per_player(9) as usize));
        items.extend(std::iter::repeat_n(Res::Coins, per_player(9) as usize));
        items.extend(std::iter::repeat_n(Res::Ruins, per_player(18) as usize));
        // Goats first and near home, then the rest farther out, interleaved.
        let goats = items.iter().filter(|r| **r == Res::Goat).count();
        let mut order: Vec<Res> = items[..goats.min(2)].to_vec();
        let mut rest: Vec<Res> = items[goats.min(2)..].to_vec();
        while !rest.is_empty() {
            let k = self.pick(rest.len());
            order.push(rest.remove(k));
        }
        // How far each player's land reaches.
        let reach = (0..self.starts.len())
            .map(|p| {
                percentile(
                    (0..self.grid.len())
                        .filter(|i| {
                            Self::territory(&travel, *i).0 == p && travel[p][*i] != UNREACHED
                        })
                        .map(|i| i64::from(travel[p][i]))
                        .collect(),
                    850,
                ) as u32
            })
            .min()
            .unwrap_or(20)
            .max(12);
        let n = order.len() as u32;
        let players_placing = if self.sym.kind == SymKind::None {
            self.starts.len()
        } else {
            1
        };
        for (k, r) in order.into_iter().enumerate() {
            let target = if k < 2 {
                5 + 3 * k as u32
            } else {
                8 + (reach - 8) * k as u32 / n.max(1)
            };
            // For every player or for none, so each gets the same.
            let spots: Option<Vec<Idx>> = (0..players_placing)
                .map(|p| self.spot_near(&travel, p, target))
                .collect();
            if let Some(spots) = spots {
                let distinct = spots
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    == spots.len();
                if distinct {
                    for i in spots {
                        self.put(i, r);
                    }
                }
            }
        }
        self.place_relics(&travel);
    }

    /// A free tile in player `p`'s land at travel cost close to `target`.
    fn spot_near(&mut self, travel: &[Vec<u32>], p: usize, target: u32) -> Option<Idx> {
        for slack in [2u32, 4, 7, 11] {
            let spots: Vec<Idx> = (0..self.grid.len())
                .filter(|i| {
                    let (owner, margin) = Self::territory(travel, *i);
                    owner == p
                        && margin >= 2
                        && travel[p][*i].abs_diff(target) <= slack
                        && self.free(*i)
                })
                .collect();
            if !spots.is_empty() {
                return Some(spots[self.pick(spots.len())]);
            }
        }
        None
    }

    /// Relics on contested ground: about as far from two players, spaced apart.
    fn place_relics(&mut self, travel: &[Vec<u32>]) {
        let want = (self.starts.len() as u32 * (self.grid.len() as u32 / 1500).max(1)) as usize;
        let mut spots: Vec<Idx> = (0..self.grid.len())
            .filter(|i| self.sym.canonical(*i) == *i)
            .filter(|i| {
                let (owner, margin) = Self::territory(travel, *i);
                margin <= 2
                    && travel[owner][*i] >= 10
                    && travel[owner][*i] != UNREACHED
                    && self.free(*i)
            })
            .collect();
        let mut placed: Vec<Idx> = Vec::new();
        while placed.len() < want && !spots.is_empty() {
            let c = spots.swap_remove(self.pick(spots.len()));
            let images = self.sym.orbit(c);
            if images
                .iter()
                .all(|a| placed.iter().all(|b| self.grid.manhattan(*a, *b) >= 6))
                && self.free(c)
            {
                self.put(c, Res::Relic);
                placed.extend(images);
            }
        }
    }

    // --- 7. Roads --------------------------------------------------------------------------

    /// Roads join the starts and a few hub sites (the most open: two per player, and one more per
    /// 1000 tiles), not every site, so they read as trunk routes rather than a maze.
    fn roads(&mut self) {
        let mut road = vec![false; self.grid.len()];
        let mut joined: Vec<Idx> = self.sym.orbit(self.starts[0]);
        let mut hubs: Vec<Idx> = self.starts.clone();
        let mut others: Vec<Idx> = self
            .sites
            .iter()
            .copied()
            .filter(|s| self.sym.canonical(*s) == *s && !self.starts.contains(s))
            .collect();
        others.sort_by_key(|s| (std::cmp::Reverse(self.openness(*s)), *s));
        let want = self.starts.len() * 3 + self.grid.len() / 1000;
        for s in others {
            if hubs.len() >= want {
                break;
            }
            hubs.extend(self.sym.orbit(s));
        }
        let mut waiting: Vec<Idx> = hubs.into_iter().filter(|s| !joined.contains(s)).collect();
        for _ in 0..self.sites.len() {
            if waiting.is_empty() {
                break;
            }
            let sources: Vec<(Idx, u32)> = (0..self.grid.len())
                .filter(|i| road[*i] || joined.contains(i))
                .map(|i| (i, 0))
                .collect();
            let cost = |i: Idx| -> Option<u32> {
                let t = self.grid.t[i];
                // Roads may run over pickups, not over what is built on (or a Relic).
                if self.farmland[i]
                    || matches!(self.resources[i], Some(Res::Gold | Res::Wheat | Res::Relic))
                {
                    return None;
                }
                if road[i] {
                    return Some(1);
                }
                match t {
                    WATER => None,
                    RIVER | FORD => Some(14),
                    _ => self.rules.speed(t).map(|s| s * 3),
                }
            };
            let (dist, from) = cheapest(&self.grid, &sources, &cost);
            let Some(&next) = waiting
                .iter()
                .filter(|s| dist[**s] != UNREACHED)
                .min_by_key(|s| (dist[**s], **s))
            else {
                break;
            };
            for i in trace(&from, next) {
                for j in self.sym.orbit(i) {
                    road[j] = true;
                }
            }
            for j in self.sym.orbit(next) {
                joined.push(j);
                waiting.retain(|w| *w != j);
            }
        }
        for (t, on_road) in self.grid.t.iter_mut().zip(road) {
            if on_road {
                *t = road_tile(t);
            }
        }
    }

    // --- Output ----------------------------------------------------------------------------

    fn finish(self) -> Generated {
        let s0 = self.starts[0];
        // The hero and Militia beside the Villager, on the site's town-building tiles.
        let beside: Vec<Idx> = self
            .grid
            .cardinal(s0)
            .filter(|j| self.walkable(*j) && self.resources[*j].is_none())
            .collect();
        let starts = self
            .starts
            .iter()
            .enumerate()
            .map(|(p, &s)| {
                let pair = if self.sym.kind == SymKind::None {
                    self.grid
                        .cardinal(s)
                        .filter(|j| self.walkable(*j) && self.resources[*j].is_none())
                        .collect()
                } else {
                    beside
                        .iter()
                        .map(|j| self.sym.apply(p, *j))
                        .collect::<Vec<_>>()
                };
                [
                    s,
                    pair.first().copied().unwrap_or(s),
                    pair.get(1).copied().unwrap_or(s),
                ]
            })
            .collect();
        let resources = self
            .resources
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.map(|r| (i, r)))
            .collect();
        Generated {
            grid: self.grid,
            resources,
            starts,
        }
    }
}

/// The road version of a terrain: water becomes a bridge.
fn road_tile(t: &'static str) -> &'static str {
    match t {
        RIVER | FORD | WATER | BRIDGE => BRIDGE,
        "DESERT" | "DESERT_HILLS" | "DESERT_MOUNTAIN" | "DESERT_ROAD" => "DESERT_ROAD",
        "HILLS" | "HILLS_ROAD" => "HILLS_ROAD",
        "MOUNTAIN" | "MOUNTAIN_ROAD" => "MOUNTAIN_ROAD",
        _ => "PLAINS_ROAD",
    }
}

/// The next k-combination of `0..n` in lexicographic order; false after the last.
fn next_combination(c: &mut [usize], n: usize) -> bool {
    let k = c.len();
    for i in (0..k).rev() {
        if c[i] < n - k + i {
            c[i] += 1;
            for j in i + 1..k {
                c[j] = c[j - 1] + 1;
            }
            return true;
        }
    }
    false
}

impl Generated {
    fn to_json(&self, name: &str, p: MapGenParams) -> Value {
        let g = &self.grid;
        let key = |i: Idx| {
            let (x, y) = g.xy(i);
            format!("({x}, {y})")
        };
        let rows: Vec<Vec<&str>> = (0..g.h)
            .map(|y| (0..g.w).map(|x| g.t[g.idx(x, y)]).collect())
            .collect();
        let resources: Map<String, Value> = self
            .resources
            .iter()
            .map(|(i, r)| (key(*i), Value::from(r.file_name())))
            .collect();
        let spawns: Vec<Value> = self
            .starts
            .iter()
            .map(|[v, h, m]| {
                let mut o = Map::new();
                o.insert(key(*v), Value::from("VILLAGER"));
                if h != v {
                    o.insert(key(*h), Value::from("HERO"));
                }
                if m != v && m != h {
                    o.insert(key(*m), Value::from("MILITIA"));
                }
                Value::Object(o)
            })
            .collect();
        let mirrored = if p.mirrored && matches!(p.players, 2 | 4) {
            ", mirrored"
        } else {
            ""
        };
        json!({
            "description": format!("{name} ({}{mirrored})", p.style.name()),
            "is_legacy": false,
            "map_size": format!("({}, {})", g.w, g.h),
            "game_map": rows,
            "resources": resources,
            "spawn_positions": spawns,
        })
    }
}

/// Names for generated maps, from the earlier version's generator.
const NAMES: [&str; 100] = [
    "Abyssal Depths",
    "Ancient Ruins",
    "Arctic Wastes",
    "Ashen Fields",
    "Azure Isles",
    "Barbarian Stronghold",
    "Bastion Keep",
    "Battle Plains",
    "Black Marshes",
    "Blazing Sands",
    "Blood River",
    "Broken Citadel",
    "Canyon Pass",
    "Castle Grounds",
    "Celestial Peaks",
    "Chasm of Doom",
    "Cliffside Village",
    "Coastal Fortress",
    "Coral Atoll",
    "Crimson Grove",
    "Crystal Cavern",
    "Dark Forest",
    "Dawns Horizon",
    "Desert Oasis",
    "Dragons Spine",
    "Dread Swamp",
    "Echoing Cliffs",
    "Eldritch Glade",
    "Ember Island",
    "Enchanted Meadows",
    "Eternal Night",
    "Fallen City",
    "Fiery Pit",
    "Forest of Shadows",
    "Frozen Tundra",
    "Gloomy Woods",
    "Golden Coast",
    "Grand Arena",
    "Haunted Marsh",
    "Highland Plains",
    "Hollow Depths",
    "Infernal Abyss",
    "Ivory Spire",
    "Jagged Peaks",
    "Lava Falls",
    "Lost Temple",
    "Misty Highlands",
    "Moonlit Bay",
    "Mountain Pass",
    "Mystic Forest",
    "Northern Wastes",
    "Obsidian Hills",
    "Oceans Wrath",
    "Phantom Isle",
    "Plague Swamp",
    "Radiant Shore",
    "Ravens Nest",
    "Red Canyon",
    "River Crossing",
    "Rockfall Gorge",
    "Sacred Grounds",
    "Sandy Cove",
    "Savage Lands",
    "Scorched Earth",
    "Sea of Dunes",
    "Serpents Lair",
    "Shadowfen Marsh",
    "Shattered Plains",
    "Silver Meadows",
    "Sky Ridge",
    "Snowy Peaks",
    "Southern Isles",
    "Starlit Lake",
    "Stone Circle",
    "Stormy Sea",
    "Sunken Ruins",
    "Swamp of Sorrows",
    "Tainted Glade",
    "Thunder Plains",
    "Timber Forest",
    "Titans Rest",
    "Tranquil Grove",
    "Treacherous Cove",
    "Twilight Glade",
    "Underworld Depths",
    "Verdant Valley",
    "Vortex Island",
    "Wailing Woods",
    "War-Torn Fields",
    "Western Frontier",
    "Whispering Isle",
    "White Cliffs",
    "Wild Prairie",
    "Windswept Dunes",
    "Wraiths Keep",
    "Zephyr Plains",
    "Zenith Spire",
    "Zombie Swamp",
    "Zoroths Demise",
    "Zurions Reach",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations_are_all_visited() {
        let mut c = vec![0, 1];
        let mut n = 1;
        while next_combination(&mut c, 5) {
            n += 1;
        }
        assert_eq!(n, 10);
    }
}
