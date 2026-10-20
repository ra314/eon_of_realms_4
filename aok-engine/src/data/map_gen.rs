//! Procedural maps (ARCHITECTURE.md §23.3), ported from the earlier GDScript version
//! (`reference/Scripts/Procedural Generation/`).
//!
//! Steps, each as in the original unless noted:
//! 1. Terrain from three noise fields: altitude, temperature and rainfall.
//! 2. Resources by stratified sampling, counted from Asia Major's densities, then Wheat
//!    rebalanced so its plains neighbours follow a target spread (Farms need plains).
//! 3. Starts in the four corners (Villager, hero, Militia), kept only if all are on land,
//!    connected, and within 0.01 of each other in resource access. Up to `ATTEMPTS` maps are
//!    drawn. The original merged the four into two starts for a 2-player map; here all four are
//!    kept, so the map takes 2–4 players (two players get opposite corners, §18 #22).
//! 4. Roads joining the resource clusters along a minimum spanning tree (the original's MST
//!    strategy; its default needed a native slime-mould library, and roads were switched off).
//!
//! Integer-only: the noise and the normal draws are fixed point, so a seed gives the same map on
//! every machine. Seeded by `MatchConfig::map_seed` through its own `PrngState`, independent of
//! the game PRNG. The result is map-file JSON, loaded with `MapFile::from_json` like any map.

use super::map::{MapError, MapFile};
use super::{GameData, MapId};
use crate::prng::PrngState;
use serde_json::{Map, Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// Maps drawn before giving up on balanced starts.
pub const ATTEMPTS: u32 = 100;
/// The smallest side: the corner starts and the 8-tile resource squares need room.
pub const MIN_SIDE: u16 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapGenParams {
    pub width: u16,
    pub height: u16,
    pub roads: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum MapGenError {
    #[error("map sides must be {MIN_SIDE} to {max}", max = super::map::MAX_MAP_SIDE)]
    Size,
    #[error("no map with reachable starts on land in {ATTEMPTS} attempts")]
    NoStarts,
    #[error(transparent)]
    Invalid(#[from] MapError),
}

/// The map id for a seed, e.g. `rand_00c0ffee`.
pub fn map_id(seed: u64) -> MapId {
    MapId::new(&format!("rand_{seed:08x}"))
}

/// A procedural map, validated.
pub fn generate(seed: u64, params: MapGenParams, data: &GameData) -> Result<MapFile, MapGenError> {
    let text = generate_json(seed, params)?;
    Ok(MapFile::from_json(map_id(seed), &text, data)?)
}

/// A procedural map as map-file JSON (the `Maps/` format).
pub fn generate_json(seed: u64, params: MapGenParams) -> Result<String, MapGenError> {
    let (w, h) = (params.width, params.height);
    if w < MIN_SIDE || h < MIN_SIDE || w > super::map::MAX_MAP_SIDE || h > super::map::MAX_MAP_SIDE
    {
        return Err(MapGenError::Size);
    }
    let mut rng = PrngState::from_seed(seed);
    // The first balanced map, else the most balanced one.
    let mut best: Option<(u64, Grid, Resources)> = None;
    for _ in 0..ATTEMPTS {
        let mut grid = terrain(&mut rng, w, h);
        let resources = place_resources(&mut rng, &mut grid);
        let Some(spread) = start_spread(&grid, &resources) else {
            continue;
        };
        let balanced = spread_ok(spread, resources.len());
        if best.as_ref().is_none_or(|b| spread < b.0) {
            best = Some((spread, grid, resources));
        }
        if balanced {
            break;
        }
    }
    let (_, mut grid, mut resources) = best.ok_or(MapGenError::NoStarts)?;
    if params.roads {
        add_roads(&mut rng, &mut grid, &resources);
    }
    let starts = corner_starts(w, h);
    // Nothing to pick up under a starting unit.
    let occupied: BTreeSet<Pos> = starts.iter().flatten().map(|(p, _)| *p).collect();
    resources.retain(|(p, r)| !occupied.contains(p) || matches!(r, Res::Gold | Res::Food));
    let name = NAMES[rng.pick_one(NAMES.len() as u32) as usize];
    Ok(to_json(&grid, &resources, &starts, name).to_string())
}

// --- Grid ------------------------------------------------------------------------------------

type Pos = (u16, u16);
/// Placed resources, in placement order.
type Resources = Vec<(Pos, Res)>;

#[derive(Clone)]
struct Grid {
    w: u16,
    h: u16,
    tiles: Vec<&'static str>,
}

impl Grid {
    fn get(&self, (x, y): Pos) -> &'static str {
        self.tiles[usize::from(y) * usize::from(self.w) + usize::from(x)]
    }

    fn set(&mut self, (x, y): Pos, t: &'static str) {
        self.tiles[usize::from(y) * usize::from(self.w) + usize::from(x)] = t;
    }

    /// Up, right, down, left, on the map.
    fn adjacent(&self, (x, y): Pos) -> Vec<Pos> {
        self.offsets((x, y), &[(0, -1), (1, 0), (0, 1), (-1, 0)])
    }

    fn around8(&self, p: Pos) -> Vec<Pos> {
        self.offsets(
            p,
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

    fn offsets(&self, (x, y): Pos, d: &[(i32, i32)]) -> Vec<Pos> {
        d.iter()
            .filter_map(|(dx, dy)| {
                let nx = i32::from(x) + dx;
                let ny = i32::from(y) + dy;
                (nx >= 0 && ny >= 0 && nx < i32::from(self.w) && ny < i32::from(self.h))
                    .then_some((nx as u16, ny as u16))
            })
            .collect()
    }

    fn on_border(&self, (x, y): Pos) -> bool {
        x == 0 || y == 0 || x == self.w - 1 || y == self.h - 1
    }
}

fn manhattan(a: Pos, b: Pos) -> u32 {
    u32::from(a.0.abs_diff(b.0)) + u32::from(a.1.abs_diff(b.1))
}

// --- 1. Terrain --------------------------------------------------------------------------------

/// Fixed point: 1.0 = `ONE`.
const ONE: i64 = 1 << 16;
/// Noise frequency 0.1: a lattice cell every 10 tiles.
const CELL_TILES: i64 = 10;
/// × 1.98, measured over 40 seeds: the 13th and 82nd percentiles of unscaled Perlin noise are
/// −0.25 and 0.20 (`Noise`).
const SPREAD_SCALE: i64 = 1980 * ONE / 1000;

/// 2D gradient (Perlin) noise in fixed point, in −1..1. Scaled (and clamped) so the original's
/// thresholds give its terrain shares: 13% of tiles below −0.5 (ocean) and 18% above 0.4 (high
/// ground), as in `Maps/rand_enchanted_meadows.txt`, which its Godot simplex noise made.
struct Noise {
    seed: u64,
}

impl Noise {
    fn new(rng: &mut PrngState) -> Self {
        Self {
            seed: rng.next_u64(),
        }
    }

    fn hash(&self, ix: i64, iy: i64) -> u64 {
        let mut z = self.seed
            ^ (ix as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (iy as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// The dot product of a lattice point's gradient with the offset `(dx, dy)` from it.
    fn grad(&self, ix: i64, iy: i64, dx: i64, dy: i64) -> i64 {
        // Eight directions; the diagonals have length 1 (46341 / 65536 = 1/√2).
        const D: i64 = 46341;
        let (gx, gy) = [
            (ONE, 0),
            (-ONE, 0),
            (0, ONE),
            (0, -ONE),
            (D, D),
            (-D, D),
            (D, -D),
            (-D, -D),
        ][(self.hash(ix, iy) & 7) as usize];
        (gx * dx + gy * dy) / ONE
    }

    /// At tile `(x, y)`, in about −ONE..ONE.
    fn at(&self, x: u16, y: u16) -> i64 {
        let fx = i64::from(x) * ONE / CELL_TILES;
        let fy = i64::from(y) * ONE / CELL_TILES;
        let (ix, iy) = (fx.div_euclid(ONE), fy.div_euclid(ONE));
        let (dx, dy) = (fx - ix * ONE, fy - iy * ONE);
        let n00 = self.grad(ix, iy, dx, dy);
        let n10 = self.grad(ix + 1, iy, dx - ONE, dy);
        let n01 = self.grad(ix, iy + 1, dx, dy - ONE);
        let n11 = self.grad(ix + 1, iy + 1, dx - ONE, dy - ONE);
        let (u, v) = (fade(dx), fade(dy));
        let a = lerp(n00, n10, u);
        let b = lerp(n01, n11, u);
        (lerp(a, b, v) * SPREAD_SCALE / ONE).clamp(-ONE, ONE)
    }
}

/// 6t⁵ − 15t⁴ + 10t³.
fn fade(t: i64) -> i64 {
    let t2 = t * t / ONE;
    let t3 = t2 * t / ONE;
    t3 * ((t * (t * 6 - 15 * ONE)) / ONE + 10 * ONE) / ONE
}

fn lerp(a: i64, b: i64, t: i64) -> i64 {
    a + (b - a) * t / ONE
}

/// A fixed-point constant written in thousandths.
const fn milli(m: i64) -> i64 {
    m * ONE / 1000
}

const OCEAN_BELOW: i64 = milli(-500);
const HIGH_ABOVE: i64 = milli(400);
const VERY_HIGH_ABOVE: i64 = milli(700);
const RAINY_ABOVE: i64 = milli(400);

fn terrain(rng: &mut PrngState, w: u16, h: u16) -> Grid {
    let alt = Noise::new(rng);
    let temp = Noise::new(rng);
    let rain = Noise::new(rng);
    let mut tiles = Vec::with_capacity(usize::from(w) * usize::from(h));
    for y in 0..h {
        for x in 0..w {
            tiles.push(biome(alt.at(x, y), temp.at(x, y), rain.at(x, y)));
        }
    }
    Grid { w, h, tiles }
}

fn biome(altitude: i64, temp: i64, rainfall: i64) -> &'static str {
    if altitude < OCEAN_BELOW {
        return "OCEAN";
    }
    let cold = temp < 0;
    let rainy = rainfall > RAINY_ABOVE;
    let very_high = altitude > VERY_HIGH_ABOVE;
    let high = altitude > HIGH_ABOVE;
    match (cold, rainy) {
        // Forest biome.
        (true, true) if very_high => "MOUNTAIN",
        (true, true) => "FOREST",
        // Plains biome.
        (true, false) if very_high => "MOUNTAIN",
        (true, false) if high => "HILLS",
        (true, false) => "PLAINS",
        // Swamp biome.
        (false, true) if very_high => "HILLS",
        (false, true) => "SWAMP",
        // Desert biome.
        (false, false) if very_high => "DESERT_MOUNTAIN",
        (false, false) if high => "DESERT_HILLS",
        (false, false) => "DESERT",
    }
}

// --- 2. Resources ------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Res {
    Gold,
    Food,
    Ruins,
    Coins,
    Goat,
    Relic,
}

impl Res {
    fn file_name(self) -> &'static str {
        match self {
            Res::Gold => "GOLD",
            Res::Food => "FOOD",
            Res::Ruins => "RUINS",
            Res::Coins => "COINS",
            Res::Goat => "GOAT",
            Res::Relic => "RELIC",
        }
    }

    fn allowed_on(self, t: &str) -> bool {
        match self {
            Res::Gold => matches!(t, "HILLS" | "MOUNTAIN" | "DESERT_HILLS" | "DESERT_MOUNTAIN"),
            Res::Food => t == "PLAINS",
            _ => !matches!(t, "RIVER" | "OCEAN" | "BRIDGE" | "FORD"),
        }
    }
}

/// Mean and standard deviation of each resource on Asia Major (32 × 44 = 1408 tiles), the
/// original's reference map; the deviations were chosen by hand there.
const ASIA_MAJOR_TILES: i64 = 32 * 44;
const COUNTS: [(Res, i64, i64); 6] = [
    (Res::Gold, 18, 4),
    (Res::Food, 18, 4),
    (Res::Ruins, 18, 4),
    (Res::Coins, 9, 2),
    (Res::Goat, 9, 2),
    (Res::Relic, 9, 2),
];
/// Sampling squares, so resources do not bunch up.
const SUB_SQUARE: u16 = 8;
const LOOP_GUARD: u32 = 100_000;

/// A standard normal draw in fixed point (Irwin–Hall: twelve uniforms, minus six).
fn normal(rng: &mut PrngState) -> i64 {
    (0..12)
        .map(|_| (rng.next_u64() % ONE as u64) as i64)
        .sum::<i64>()
        - 6 * ONE
}

fn place_resources(rng: &mut PrngState, grid: &mut Grid) -> Vec<(Pos, Res)> {
    let tiles = i64::from(grid.w) * i64::from(grid.h);
    let mut squares = Vec::new();
    for x in 0..=grid.w / SUB_SQUARE {
        for y in 0..=grid.h / SUB_SQUARE {
            squares.push((x, y));
        }
    }
    let mut placed: Vec<(Pos, Res)> = Vec::new();
    let mut taken: BTreeSet<Pos> = BTreeSet::new();
    for (res, mean, std) in COUNTS {
        // ceil(max(N(mean, std), 0) × tiles / 1408)
        let draw = (mean * ONE + std * normal(rng)).max(0) * tiles;
        let mut remaining = (draw + ASIA_MAJOR_TILES * ONE - 1) / (ASIA_MAJOR_TILES * ONE);
        let mut own: Vec<Pos> = Vec::new();
        let mut left = squares.clone();
        let mut guard = 0;
        while remaining > 0 {
            guard += 1;
            if guard > LOOP_GUARD {
                break;
            }
            if left.is_empty() {
                left = squares.clone();
            }
            let (sx, sy) = left.swap_remove(rng.pick_one(left.len() as u32) as usize);
            let (x0, y0) = (sx * SUB_SQUARE, sy * SUB_SQUARE);
            let (x1, y1) = ((x0 + SUB_SQUARE).min(grid.w), (y0 + SUB_SQUARE).min(grid.h));
            let mut allowed = Vec::new();
            for x in x0..x1 {
                for y in y0..y1 {
                    let p = (x, y);
                    if taken.contains(&p) || !res.allowed_on(grid.get(p)) {
                        continue;
                    }
                    // Wheat keeps clear of other Wheat and of the map's edge.
                    if res == Res::Food
                        && (grid.on_border(p) || own.iter().any(|o| manhattan(*o, p) <= 2))
                    {
                        continue;
                    }
                    allowed.push(p);
                }
            }
            if allowed.is_empty() {
                continue;
            }
            let p = allowed[rng.pick_one(allowed.len() as u32) as usize];
            own.push(p);
            taken.insert(p);
            placed.push((p, res));
            remaining -= 1;
        }
    }
    rebalance_wheat(rng, grid, &placed);
    placed
}

/// Target share of Wheat tiles with 0, 1, 2, 3 and 4 plains neighbours, in tenths.
const PLAINS_SPREAD: [i64; 5] = [0, 1, 2, 3, 4];

fn plains_neighbours(grid: &Grid, p: Pos) -> usize {
    grid.adjacent(p)
        .into_iter()
        .filter(|a| grid.get(*a) == "PLAINS")
        .count()
}

/// How far each count is from its target, scaled by ten times the Wheat count.
fn spread_error(grid: &Grid, wheat: &[Pos]) -> [i64; 5] {
    let mut counts = [0i64; 5];
    for p in wheat {
        counts[plains_neighbours(grid, *p)] += 1;
    }
    let total = wheat.len() as i64;
    std::array::from_fn(|i| counts[i] * 10 - PLAINS_SPREAD[i] * total)
}

/// Moves the Wheat's plains neighbours toward `PLAINS_SPREAD`, one Wheat tile at a time, while
/// that brings the spread closer.
fn rebalance_wheat(rng: &mut PrngState, grid: &mut Grid, placed: &[(Pos, Res)]) {
    let wheat: Vec<Pos> = placed
        .iter()
        .filter(|(_, r)| *r == Res::Food)
        .map(|(p, _)| *p)
        .collect();
    let occupied: BTreeSet<Pos> = placed.iter().map(|(p, _)| *p).collect();
    if wheat.is_empty() {
        return;
    }
    let score = |e: &[i64; 5]| e.iter().map(|d| d * d).sum::<i64>();
    let mut prev = i64::MAX;
    let mut err = spread_error(grid, &wheat);
    while score(&err) < prev && score(&err) > 0 {
        let from = (0..5).max_by_key(|i| (err[*i], Reverse(*i))).unwrap_or(0);
        let to = (0..5).min_by_key(|i| (err[*i], *i)).unwrap_or(0);
        if !convert(rng, grid, &wheat, &occupied, from, to) {
            break;
        }
        prev = score(&err);
        err = spread_error(grid, &wheat);
    }
}

/// Turns a Wheat tile with `from` plains neighbours into one with `to`. Tiles holding a resource
/// keep their terrain (the original could put a resource under water here).
fn convert(
    rng: &mut PrngState,
    grid: &mut Grid,
    wheat: &[Pos],
    occupied: &BTreeSet<Pos>,
    from: usize,
    to: usize,
) -> bool {
    let candidates: Vec<Pos> = wheat
        .iter()
        .copied()
        .filter(|p| grid.adjacent(*p).len() >= to && plains_neighbours(grid, *p) == from)
        .collect();
    if candidates.is_empty() {
        return false;
    }
    let c = candidates[rng.pick_one(candidates.len() as u32) as usize];
    for _ in 0..from.abs_diff(to) {
        let adj: Vec<Pos> = grid
            .adjacent(c)
            .into_iter()
            .filter(|a| !occupied.contains(a))
            .collect();
        if from < to {
            let others: Vec<Pos> = adj
                .into_iter()
                .filter(|a| grid.get(*a) != "PLAINS")
                .collect();
            if others.is_empty() {
                return false;
            }
            let t = others[rng.pick_one(others.len() as u32) as usize];
            grid.set(t, "PLAINS");
        } else {
            let plains: Vec<Pos> = adj
                .into_iter()
                .filter(|a| grid.get(*a) == "PLAINS")
                .collect();
            if plains.is_empty() {
                return false;
            }
            let t = plains[rng.pick_one(plains.len() as u32) as usize];
            // Takes a neighbouring terrain, so the change blends in; Hills if all are plains.
            let around: Vec<Pos> = grid
                .around8(t)
                .into_iter()
                .filter(|a| grid.get(*a) != "PLAINS")
                .collect();
            let new = if around.is_empty() {
                "HILLS"
            } else {
                grid.get(around[rng.pick_one(around.len() as u32) as usize])
            };
            grid.set(t, new);
        }
    }
    true
}

// --- 3. Starts -----------------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum StartUnit {
    Villager,
    Hero,
    Militia,
}

/// The four corners: a Villager in the corner, the hero beside it along the top or bottom edge,
/// a Militia beside it along the side edge.
fn corner_starts(w: u16, h: u16) -> Vec<Vec<(Pos, StartUnit)>> {
    let (r, b) = (w - 1, h - 1);
    vec![
        vec![
            ((0, 0), StartUnit::Villager),
            ((1, 0), StartUnit::Hero),
            ((0, 1), StartUnit::Militia),
        ],
        vec![
            ((r, 0), StartUnit::Villager),
            ((r - 1, 0), StartUnit::Hero),
            ((r, 1), StartUnit::Militia),
        ],
        vec![
            ((0, b), StartUnit::Villager),
            ((1, b), StartUnit::Hero),
            ((0, b - 1), StartUnit::Militia),
        ],
        vec![
            ((r, b), StartUnit::Villager),
            ((r - 1, b), StartUnit::Hero),
            ((r, b - 1), StartUnit::Militia),
        ],
    ]
}

/// Movement cost per terrain; water stands in for impassable at `WATER_COST`.
fn move_cost(t: &str) -> u32 {
    match t {
        "OCEAN" | "RIVER" => WATER_COST,
        "MOUNTAIN" | "DESERT_MOUNTAIN" => 4,
        "HILLS" | "FOREST" | "SWAMP" | "DESERT_HILLS" | "FORD" => 3,
        "PLAINS_ROAD" | "DESERT_ROAD" | "HILLS_ROAD" | "MOUNTAIN_ROAD" => 1,
        _ => 2,
    }
}
const WATER_COST: u32 = 10_000;

/// Cheapest-path cost and tile count (both ends included) from `from` to every tile, entering
/// a tile costing `cost(tile)`.
fn paths_from(grid: &Grid, from: Pos, cost: &dyn Fn(Pos) -> u32) -> BTreeMap<Pos, (u32, u32)> {
    let mut best: BTreeMap<Pos, (u32, u32)> = BTreeMap::new();
    let mut heap = BinaryHeap::new();
    best.insert(from, (0, 1));
    heap.push(Reverse((0u32, 1u32, from)));
    while let Some(Reverse((c, len, p))) = heap.pop() {
        if best.get(&p).is_some_and(|b| (b.0, b.1) < (c, len)) {
            continue;
        }
        for n in grid.adjacent(p) {
            let nc = c + cost(n);
            if best.get(&n).is_none_or(|b| (nc, len + 1) < *b) {
                best.insert(n, (nc, len + 1));
                heap.push(Reverse((nc, len + 1, n)));
            }
        }
    }
    best
}

/// Per-mille value of a nearby resource of each kind: gold over Wheat (a Mine takes a day, a
/// full Farm five), Ruins usually worth a pickup, Relics only late.
fn access_weight(r: Res) -> u64 {
    match r {
        Res::Gold => 1000,
        Res::Food => 750,
        Res::Ruins => 100,
        Res::Goat | Res::Coins => 50,
        Res::Relic => 10,
    }
}
const VILLAGER_SPEED: u32 = 7;
/// Scale of the access scores.
const ACCESS_SCALE: u64 = 1_000_000;

/// How far apart the four corners' resource access is (sum of weight / days² to each resource,
/// days at Villager speed), or `None` if a corner is on water or the corners are not connected.
fn start_spread(grid: &Grid, resources: &[(Pos, Res)]) -> Option<u64> {
    let starts = corner_starts(grid.w, grid.h);
    if starts
        .iter()
        .flatten()
        .any(|(p, _)| move_cost(grid.get(*p)) >= WATER_COST)
    {
        return None;
    }
    let corners: Vec<Pos> = starts.iter().map(|s| s[0].0).collect();
    let mut scores = Vec::new();
    for (i, c) in corners.iter().enumerate() {
        let paths = paths_from(grid, *c, &|p| move_cost(grid.get(p)));
        if corners[i + 1..]
            .iter()
            .any(|o| paths.get(o).is_none_or(|(cost, _)| *cost >= WATER_COST))
        {
            return None;
        }
        let score: u64 = resources
            .iter()
            .filter_map(|(p, r)| {
                let (_, len) = paths.get(p)?;
                let days = u64::from(len.div_ceil(VILLAGER_SPEED));
                Some(access_weight(*r) * ACCESS_SCALE / (days * days))
            })
            .sum();
        scores.push(score);
    }
    Some(scores.iter().max()? - scores.iter().min()?)
}

/// The original's test: the corners' access scores (per resource, weights in units of 1) are
/// within 0.01 of each other.
fn spread_ok(spread: u64, resource_count: usize) -> bool {
    spread * 100 < resource_count as u64 * 1000 * ACCESS_SCALE
}

// --- 4. Roads --------------------------------------------------------------------------------

const KMEANS_REPEATS: u32 = 10;
const KMEANS_MAX_K: usize = 20;
const KMEANS_ITERATIONS: u32 = 100;

/// Joins the resource clusters' centres with roads along a minimum spanning tree.
fn add_roads(rng: &mut PrngState, grid: &mut Grid, resources: &[(Pos, Res)]) {
    let points: Vec<Pos> = resources.iter().map(|(p, _)| *p).collect();
    let Some(centroids) = kmeans_auto(rng, &points) else {
        return;
    };
    let on_resource: BTreeSet<Pos> = points.iter().copied().collect();
    // Roads avoid swamps and resource tiles, and may bridge narrow water.
    let cost = |p: Pos| match grid.get(p) {
        _ if on_resource.contains(&p) => WATER_COST,
        "SWAMP" => WATER_COST,
        "OCEAN" | "RIVER" => 10,
        t => move_cost(t),
    };
    let trees: Vec<BTreeMap<Pos, (u32, u32)>> = centroids
        .iter()
        .map(|c| paths_from(grid, *c, &cost))
        .collect();
    let mut edges = Vec::new();
    for (i, tree) in trees.iter().enumerate() {
        for (j, c) in centroids.iter().enumerate().skip(i + 1) {
            if let Some((cost, _)) = tree.get(c) {
                edges.push((*cost, i, j));
            }
        }
    }
    edges.sort();
    // Kruskal.
    let mut parent: Vec<usize> = (0..centroids.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut road = BTreeSet::new();
    for (_, i, j) in edges {
        let (ri, rj) = (root(&mut parent, i), root(&mut parent, j));
        if ri == rj {
            continue;
        }
        parent[ri] = rj;
        road.extend(trace(grid, &trees[i], centroids[i], centroids[j], &cost));
    }
    for p in road {
        let t = grid.get(p);
        grid.set(p, road_tile(t));
    }
}

/// Walks back from `to` to `from` along the cheapest path in `tree`.
fn trace(
    grid: &Grid,
    tree: &BTreeMap<Pos, (u32, u32)>,
    from: Pos,
    to: Pos,
    cost: &dyn Fn(Pos) -> u32,
) -> Vec<Pos> {
    let mut path = vec![to];
    let mut p = to;
    while p != from {
        let (c, len) = tree[&p];
        let Some(prev) = grid.adjacent(p).into_iter().find(|n| {
            tree.get(n)
                .is_some_and(|(nc, nl)| nc + cost(p) == c && nl + 1 == len)
        }) else {
            break;
        };
        path.push(prev);
        p = prev;
    }
    path
}

/// The road version of a terrain: water becomes a bridge.
fn road_tile(t: &'static str) -> &'static str {
    match t {
        "OCEAN" | "RIVER" => "BRIDGE",
        "DESERT" | "DESERT_HILLS" | "DESERT_MOUNTAIN" | "DESERT_ROAD" => "DESERT_ROAD",
        "HILLS" | "HILLS_ROAD" => "HILLS_ROAD",
        "MOUNTAIN" | "MOUNTAIN_ROAD" => "MOUNTAIN_ROAD",
        "BRIDGE" | "FORD" => t,
        _ => "PLAINS_ROAD",
    }
}

/// k-means for k = 3..20, with k picked by the elbow of the error curve: the first k where the
/// error's second difference turns negative (the original's intent).
fn kmeans_auto(rng: &mut PrngState, data: &[Pos]) -> Option<Vec<Pos>> {
    if data.len() < KMEANS_MAX_K {
        return None;
    }
    let runs: Vec<(u64, Vec<Pos>)> = (3..KMEANS_MAX_K)
        .filter_map(|k| kmeans_best(rng, data, k))
        .collect();
    if runs.len() < 3 {
        return runs.into_iter().last().map(|r| r.1);
    }
    let sse: Vec<i64> = runs.iter().map(|r| r.0 as i64).collect();
    let second: Vec<i64> = sse.windows(3).map(|w| w[2] - 2 * w[1] + w[0]).collect();
    let pick = second
        .iter()
        .position(|d| *d < 0)
        .map_or(runs.len() - 1, |i| i + 2);
    runs.into_iter().nth(pick).map(|r| r.1)
}

/// The tightest of `KMEANS_REPEATS` runs: (summed distance to centres, centres).
fn kmeans_best(rng: &mut PrngState, data: &[Pos], k: usize) -> Option<(u64, Vec<Pos>)> {
    (0..KMEANS_REPEATS)
        .filter_map(|_| kmeans(rng, data, k))
        .min_by_key(|r| r.0)
}

fn kmeans(rng: &mut PrngState, data: &[Pos], k: usize) -> Option<(u64, Vec<Pos>)> {
    // Random distinct starting centres.
    let mut pool = data.to_vec();
    let mut centres: Vec<Pos> = (0..k)
        .map(|_| pool.swap_remove(rng.pick_one(pool.len() as u32) as usize))
        .collect();
    for _ in 0..KMEANS_ITERATIONS {
        let mut sums = vec![(0u64, 0u64, 0u64); k];
        for p in data {
            let c = nearest(&centres, *p);
            sums[c].0 += u64::from(p.0);
            sums[c].1 += u64::from(p.1);
            sums[c].2 += 1;
        }
        if sums.iter().any(|s| s.2 == 0) {
            return None;
        }
        let next: Vec<Pos> = sums
            .iter()
            .map(|(x, y, n)| ((x / n) as u16, (y / n) as u16))
            .collect();
        if next.iter().collect::<BTreeSet<_>>().len() < k {
            return None;
        }
        if next == centres {
            let sse = data
                .iter()
                .map(|p| u64::from(manhattan(*p, centres[nearest(&centres, *p)])))
                .sum();
            return Some((sse, centres));
        }
        centres = next;
    }
    None
}

fn nearest(centres: &[Pos], p: Pos) -> usize {
    (0..centres.len())
        .min_by_key(|i| manhattan(centres[*i], p))
        .unwrap_or(0)
}

// --- Output ----------------------------------------------------------------------------------

fn to_json(
    grid: &Grid,
    resources: &[(Pos, Res)],
    starts: &[Vec<(Pos, StartUnit)>],
    name: &str,
) -> Value {
    let key = |(x, y): Pos| format!("({x}, {y})");
    let rows: Vec<Vec<&str>> = (0..grid.h)
        .map(|y| (0..grid.w).map(|x| grid.get((x, y))).collect())
        .collect();
    let res: Map<String, Value> = resources
        .iter()
        .map(|(p, r)| (key(*p), Value::from(r.file_name())))
        .collect();
    let spawns: Vec<Value> = starts
        .iter()
        .map(|s| {
            let m: Map<String, Value> = s
                .iter()
                .map(|(p, u)| {
                    let unit = match u {
                        StartUnit::Villager => "VILLAGER",
                        StartUnit::Hero => "HERO",
                        StartUnit::Militia => "MILITIA",
                    };
                    (key(*p), Value::from(unit))
                })
                .collect();
            Value::Object(m)
        })
        .collect();
    json!({
        "description": name,
        "is_legacy": false,
        "map_size": key((grid.w, grid.h)),
        "game_map": rows,
        "resources": res,
        "spawn_positions": spawns,
    })
}

/// Names for generated maps, from the original.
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
    fn noise_stays_in_range_and_varies() {
        let mut rng = PrngState::from_seed(3);
        let n = Noise::new(&mut rng);
        let values: Vec<i64> = (0..60)
            .flat_map(|y| (0..60).map(move |x| (x, y)))
            .map(|(x, y)| n.at(x, y))
            .collect();
        assert!(values.iter().all(|v| v.abs() <= ONE + ONE / 10));
        assert!(values.iter().any(|v| *v > ONE / 3));
        assert!(values.iter().any(|v| *v < -ONE / 3));
    }

    #[test]
    fn fade_is_smooth_at_the_ends() {
        assert_eq!(fade(0), 0);
        assert_eq!(fade(ONE), ONE);
        assert_eq!(fade(ONE / 2), ONE / 2);
    }
}
