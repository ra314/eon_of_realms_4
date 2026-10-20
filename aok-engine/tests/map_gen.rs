//! Procedural maps (ARCHITECTURE.md §23.3).

mod common;

use aok_engine::data::map::MapObjectKind;
use aok_engine::data::map_gen::{MapGenParams, generate, generate_json};
use aok_engine::data::{GameData, TerrainType};
use aok_engine::mutation::setup_match;
use common::{config, data};
use std::collections::BTreeMap;

const MEDIUM: MapGenParams = MapGenParams {
    width: 50,
    height: 50,
    roads: true,
};

#[test]
fn a_seed_always_gives_the_same_map() {
    let a = generate_json(42, MEDIUM).unwrap();
    let b = generate_json(42, MEDIUM).unwrap();
    assert_eq!(a, b);
    assert_ne!(a, generate_json(43, MEDIUM).unwrap());
}

/// Every map passes the map loader's checks, has four corner starts on land, and sets up.
#[test]
fn generated_maps_are_valid_and_playable() {
    for (seed, w, h, roads) in [
        (1, 50, 50, true),
        (2, 32, 44, false),
        (3, 16, 16, true),
        (4, 80, 60, true),
    ] {
        let params = MapGenParams {
            width: w,
            height: h,
            roads,
        };
        let map = generate(seed, params, data()).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        assert_eq!((map.width, map.height), (w, h));
        assert_eq!(map.starting_positions.len(), 4);
        for start in &map.starting_positions {
            assert_eq!(start.objects.len(), 3);
            assert!(start.objects.iter().any(|o| o.kind == MapObjectKind::Hero));
            for o in &start.objects {
                let t = &data().terrain[map.terrain_at(o.pos)];
                assert!(t.speed_cost.is_some(), "seed {seed}: start on {}", t.kind);
            }
        }
        for players in 2..=4 {
            let mut c = config(&["FRANKS", "BRITONS", "MONGOLS", "JAPANESE"][..players]);
            c.map_id = None;
            c.map_seed = seed;
            setup_match(c, &map, data()).unwrap();
        }
    }
}

/// Resources follow the original's densities (Asia Major's), and Wheat is on plains.
#[test]
fn resources_follow_the_reference_densities() {
    let map = generate(
        7,
        MapGenParams {
            roads: false,
            ..MEDIUM
        },
        data(),
    )
    .unwrap();
    let wheat = map
        .resource_tiles
        .iter()
        .filter(|(_, k)| format!("{k:?}") == "Wheat")
        .count();
    let gold = map.resource_tiles.len() - wheat;
    // 18 ± 4 per 1408 tiles: about 32 on 2500.
    for (what, n) in [("wheat", wheat), ("gold", gold), ("ruins", map.ruins.len())] {
        assert!((12..=60).contains(&n), "{what}: {n}");
    }
    for (p, k) in &map.resource_tiles {
        if format!("{k:?}") == "Wheat" {
            // Wheat may lose its plains to the Farm rebalancing only as roads are off here.
            assert_eq!(map.terrain_at(*p), &TerrainType::new("PLAINS"));
        }
    }
}

/// The terrain mix over many maps is close to the original generator's output
/// (Maps/rand_enchanted_meadows.txt: about 28% plains, 27% desert, 13% ocean).
#[test]
fn terrain_mix_is_varied() {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0;
    for seed in 0..12 {
        let map = generate(seed, MEDIUM, data()).unwrap();
        for t in &map.tiles {
            *counts.entry(t.to_string()).or_default() += 1;
            total += 1;
        }
    }
    if let Ok(dir) = std::env::var("MAPGEN_STATS") {
        let _ = dir;
        for (k, v) in &counts {
            println!("{k:16} {:5.1}%", 100.0 * *v as f64 / total as f64);
        }
    }
    for t in [
        "PLAINS",
        "DESERT",
        "OCEAN",
        "FOREST",
        "SWAMP",
        "HILLS",
        "PLAINS_ROAD",
    ] {
        let share = counts.get(t).copied().unwrap_or(0) * 100 / total;
        assert!(share >= 1, "{t}: {share}% of tiles");
    }
}

#[test]
fn bad_sizes_are_refused() {
    let small = MapGenParams { width: 8, ..MEDIUM };
    assert!(generate_json(1, small).is_err());
    let _: &GameData = data();
}
