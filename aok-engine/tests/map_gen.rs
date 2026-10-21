//! Procedural maps (ARCHITECTURE.md §23.3).

mod common;

use aok_engine::data::map::{MapFile, MapObjectKind, TilePos};
use aok_engine::data::map_gen::{MapGenParams, MapStyle, generate, generate_json};
use aok_engine::data::{CivId, TerrainType, UnitKind};
use aok_engine::mutation::setup_match;
use common::{config, data};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn params(style: MapStyle, players: u8, side: u16) -> MapGenParams {
    MapGenParams {
        width: side,
        height: side,
        players,
        style,
        roads: true,
    }
}

/// Tiles reachable on foot from `from`.
fn walkable_from(map: &MapFile, from: TilePos) -> BTreeSet<TilePos> {
    let walk = |p: TilePos| data().terrain[map.terrain_at(p)].speed_cost.is_some();
    let mut seen = BTreeSet::from([from]);
    let mut queue = VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        for (nx, ny) in [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)] {
            if nx < 0 || ny < 0 || nx >= i32::from(map.width) || ny >= i32::from(map.height) {
                continue;
            }
            let n = TilePos::new(nx as u16, ny as u16);
            if walk(n) && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    seen
}

fn villager(map: &MapFile, start: usize) -> TilePos {
    map.starting_positions[start]
        .objects
        .iter()
        .find(|o| matches!(&o.kind, MapObjectKind::Unit(UnitKind::Villager)))
        .unwrap()
        .pos
}

#[test]
fn a_seed_always_gives_the_same_map() {
    let p = params(MapStyle::Continental, 2, 40);
    let a = generate_json(42, p, data()).unwrap();
    assert_eq!(a, generate_json(42, p, data()).unwrap());
    assert_ne!(a, generate_json(43, p, data()).unwrap());
}

/// Every style, size and player count gives a valid map whose starts can reach each other on
/// foot, and that a match can be set up on.
#[test]
fn every_kind_of_map_is_valid_and_playable() {
    let mut seed = 0;
    for style in MapStyle::ALL {
        for (players, side) in [(2, 32), (2, 50), (3, 50), (4, 50), (4, 60), (4, 75)] {
            seed += 1;
            let p = params(style, players, side);
            let map = generate(seed, p, data())
                .unwrap_or_else(|e| panic!("{style:?} {players}p {side}: {e}"));
            assert_eq!(map.starting_positions.len(), usize::from(players));
            let roads = map
                .tiles
                .iter()
                .filter(|t| t.as_str().ends_with("_ROAD") || matches!(t, TerrainType::Bridge))
                .count();
            assert!(
                roads >= 10,
                "{style:?} {players}p {side}: {roads} road tiles"
            );
            let reach = walkable_from(&map, villager(&map, 0));
            for s in 0..usize::from(players) {
                assert!(
                    reach.contains(&villager(&map, s)),
                    "{style:?} {players}p: start {s} cut off"
                );
                assert!(
                    map.starting_positions[s]
                        .objects
                        .iter()
                        .any(|o| o.kind == MapObjectKind::Hero)
                );
            }
            let civs = [
                CivId::Franks,
                CivId::Britons,
                CivId::Mongols,
                CivId::Japanese,
            ];
            let mut c = config(&civs[..usize::from(players)]);
            c.map_id = None;
            c.map_seed = seed;
            setup_match(c, &map, data()).unwrap();
        }
    }
}

/// Travel cost (move points) from `from` to every tile.
fn travel(map: &MapFile, from: TilePos) -> BTreeMap<TilePos, u32> {
    let speed = |p: TilePos| data().terrain[map.terrain_at(p)].speed_cost.map(u32::from);
    let mut best = BTreeMap::from([(from, 0)]);
    let mut heap = std::collections::BinaryHeap::from([std::cmp::Reverse((0u32, from))]);
    while let Some(std::cmp::Reverse((d, p))) = heap.pop() {
        if best[&p] < d {
            continue;
        }
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        for (nx, ny) in [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)] {
            if nx < 0 || ny < 0 || nx >= i32::from(map.width) || ny >= i32::from(map.height) {
                continue;
            }
            let n = TilePos::new(nx as u16, ny as u16);
            let Some(c) = speed(n) else { continue };
            if best.get(&n).is_none_or(|b| d + c < *b) {
                best.insert(n, d + c);
                heap.push(std::cmp::Reverse((d + c, n)));
            }
        }
    }
    best
}

/// Every player gets the same pickups in their own land (the tiles they reach
/// first). Roads change travel after placement, so this compares on the map without roads.
#[test]
fn every_player_gets_the_same_pickups() {
    for players in [2u8, 3, 4] {
        let p = MapGenParams {
            roads: false,
            ..params(MapStyle::Continental, players, 56)
        };
        let map = generate(11, p, data()).unwrap();
        let from: Vec<BTreeMap<TilePos, u32>> = (0..usize::from(players))
            .map(|s| travel(&map, villager(&map, s)))
            .collect();
        let owner = |t: TilePos| {
            (0..from.len())
                .min_by_key(|s| from[*s].get(&t).copied().unwrap_or(u32::MAX))
                .unwrap()
        };
        let mut counts = vec![[0; 3]; from.len()];
        for (t, k) in &map.pickups {
            counts[owner(*t)][usize::from(format!("{k:?}") == "Coin")] += 1;
        }
        for t in &map.ruins {
            counts[owner(*t)][2] += 1;
        }
        assert!(
            counts.iter().all(|c| *c == counts[0]),
            "{players}p goats / coins / ruins per player: {counts:?}"
        );
        assert!(counts[0][2] > 0, "{players}p: no ruins");
    }
}

#[test]
fn rivers_reach_the_sea_or_the_edge() {
    let map = generate(5, params(MapStyle::RiverValleys, 2, 60), data()).unwrap();
    let wet = |p: TilePos| {
        matches!(
            map.terrain_at(p),
            TerrainType::River | TerrainType::Ford | TerrainType::Bridge | TerrainType::Ocean
        )
    };
    let rivers: Vec<TilePos> = (0..map.height)
        .flat_map(|y| (0..map.width).map(move |x| TilePos::new(x, y)))
        .filter(|p| matches!(map.terrain_at(*p), TerrainType::River))
        .collect();
    assert!(
        rivers.len() > 20,
        "River Valleys has rivers: {}",
        rivers.len()
    );
    // Each river tile is part of a water body that touches the sea or the map edge.
    let mut outlet = BTreeSet::new();
    let mut queue: VecDeque<TilePos> = (0..map.height)
        .flat_map(|y| (0..map.width).map(move |x| TilePos::new(x, y)))
        .filter(|p| {
            wet(*p)
                && (matches!(map.terrain_at(*p), TerrainType::Ocean)
                    || p.x == 0
                    || p.y == 0
                    || p.x + 1 == map.width
                    || p.y + 1 == map.height)
        })
        .collect();
    outlet.extend(queue.iter().copied());
    while let Some(p) = queue.pop_front() {
        let (x, y) = (i32::from(p.x), i32::from(p.y));
        for (nx, ny) in [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)] {
            if nx < 0 || ny < 0 || nx >= i32::from(map.width) || ny >= i32::from(map.height) {
                continue;
            }
            let n = TilePos::new(nx as u16, ny as u16);
            if wet(n) && outlet.insert(n) {
                queue.push_back(n);
            }
        }
    }
    let stranded = rivers.iter().filter(|p| !outlet.contains(p)).count();
    assert_eq!(stranded, 0);
}

#[test]
fn bad_parameters_are_refused() {
    let p = params(MapStyle::Continental, 2, 10);
    assert!(generate_json(1, p, data()).is_err());
    let p = params(MapStyle::Continental, 5, 40);
    assert!(generate_json(1, p, data()).is_err());
}

/// `MAPGEN_DUMP=dir cargo test --test map_gen dump -- --ignored` writes sample maps for a look.
#[test]
#[ignore]
fn dump() {
    let dir = std::env::var("MAPGEN_DUMP").unwrap_or_else(|_| "/tmp".into());
    for (k, style) in MapStyle::ALL.into_iter().enumerate() {
        for players in [2, 3, 4] {
            let text = generate_json(100 + k as u64, params(style, players, 50), data()).unwrap();
            std::fs::write(format!("{dir}/{style:?}_{players}p.txt"), text).unwrap();
        }
    }
}

/// Each style carves its landmark on (nearly) every map, and it leaves its mark.
#[test]
fn every_style_has_its_landmark() {
    let marks = [
        (MapStyle::Highlands, "Mountain Pass"),
        (MapStyle::RiverValleys, "River Delta"),
        (MapStyle::Continental, "Ford Chain"),
        (MapStyle::Lakelands, "Lake Causeway"),
        (MapStyle::Desert, "Central Valley"),
    ];
    for (style, name) in marks {
        let mut found = 0;
        for seed in 1..=8 {
            let map = generate(seed, params(style, 2 + (seed % 3) as u8, 50), data()).unwrap();
            if !map.description.contains(name) {
                continue;
            }
            found += 1;
            let count = |t: TerrainType| map.tiles.iter().filter(|x| **x == t).count();
            let near = |p: TilePos, t: TerrainType| {
                let (x, y) = (i32::from(p.x), i32::from(p.y));
                [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)]
                    .into_iter()
                    .filter(|(a, b)| *a >= 0 && *b >= 0 && *a < 50 && *b < 50)
                    .any(|(a, b)| *map.terrain_at(TilePos::new(a as u16, b as u16)) == t)
            };
            let tiles = (0..50u16).flat_map(|y| (0..50u16).map(move |x| TilePos::new(x, y)));
            match style {
                MapStyle::Highlands => {
                    assert!(
                        count(TerrainType::MountainRoad) >= 3,
                        "seed {seed}: no pass road"
                    )
                }
                MapStyle::Continental | MapStyle::Lakelands => {
                    let wet_fords = tiles
                        .filter(|p| {
                            matches!(map.terrain_at(*p), TerrainType::Ford)
                                && near(*p, TerrainType::Ocean)
                        })
                        .count();
                    assert!(
                        wet_fords >= 2,
                        "{style:?} seed {seed}: {wet_fords} fords over open water"
                    );
                }
                MapStyle::Desert => {
                    let oasis = tiles
                        .filter(|p| {
                            p.x.abs_diff(25) <= 4
                                && p.y.abs_diff(25) <= 4
                                && matches!(map.terrain_at(*p), TerrainType::Ocean)
                        })
                        .count();
                    assert!(oasis >= 1, "seed {seed}: no oasis");
                }
                MapStyle::RiverValleys => {
                    let mouths = tiles
                        .filter(|p| {
                            matches!(map.terrain_at(*p), TerrainType::River)
                                && near(*p, TerrainType::Ocean)
                        })
                        .count();
                    assert!(mouths >= 2, "seed {seed}: {mouths} river mouths");
                }
            }
        }
        println!("{style:?}: {found} of 8 maps have a {name}");
        assert!(
            found >= 6,
            "{style:?}: only {found} of 8 maps have a {name}"
        );
    }
}
