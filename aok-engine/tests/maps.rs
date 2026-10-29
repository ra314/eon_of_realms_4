//! Every map in `Maps/` loads and validates; the loader rejects broken maps.

use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{MapError, MapFile, MapObjectKind, Pairing, TilePos};
use aok_engine::data::{GameData, MapId};
use std::collections::BTreeMap;
use std::sync::LazyLock;

static DATA: LazyLock<GameData> = LazyLock::new(GameData::load_test);

static MAPS: LazyLock<BTreeMap<String, MapFile>> = LazyLock::new(|| {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps");
    let mut maps = BTreeMap::new();
    let mut errors = Vec::new();
    // The freeplay maps, then the tutorial's, as "tutorial/<name>".
    let files = |sub: &str| {
        let prefix = if sub.is_empty() {
            String::new()
        } else {
            format!("{sub}/")
        };
        std::fs::read_dir(format!("{dir}/{sub}"))
            .expect("read Maps/")
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_file())
            .map(move |p| {
                (
                    format!("{prefix}{}", p.file_stem().unwrap().to_str().unwrap()),
                    p,
                )
            })
            .collect::<Vec<_>>()
    };
    for (id, path) in files("").into_iter().chain(files("tutorial")) {
        let text = std::fs::read_to_string(&path).unwrap();
        match MapFile::from_json(MapId::new(&id), &text, &DATA) {
            Ok(map) => {
                maps.insert(id, map);
            }
            Err(e) => errors.push(e.to_string()),
        }
    }
    assert!(
        errors.is_empty(),
        "maps failed to load:\n{}",
        errors.join("\n")
    );
    maps
});

fn map(id: &str) -> &'static MapFile {
    &MAPS[id]
}

#[test]
fn every_map_loads() {
    assert_eq!(MAPS.len(), 62);
    let new: Vec<&str> = MAPS
        .values()
        .filter(|m| !m.legacy && !m.id.as_str().starts_with("tutorial/"))
        .map(|m| m.id.as_str())
        .collect();
    // Besides bastion, proving_grounds and the holdout maps: a battle map per original map
    // (tools/make_battle_map.py), except the set pieces, which are battles already.
    let set_pieces = ["agincourt", "hannibals_crossing", "hastings"];
    let battles: Vec<&str> = new
        .iter()
        .copied()
        .filter(|id| id.ends_with("_battle"))
        .collect();
    let others: Vec<&str> = new
        .iter()
        .copied()
        .filter(|id| !id.ends_with("_battle"))
        .collect();
    assert_eq!(others, ["bastion", "holdout_full", "proving_grounds"]);
    let originals: Vec<String> = MAPS
        .values()
        .filter(|m| m.legacy && !set_pieces.contains(&m.id.as_str()))
        .map(|m| format!("{}_battle", m.id))
        .collect();
    let mut want: Vec<&str> = originals
        .iter()
        .map(String::as_str)
        .chain(["holdout_battle"])
        .collect();
    want.sort();
    assert_eq!(battles, want);
}

#[test]
fn reads_size_terrain_and_resources() {
    let m = map("arabia");
    assert_eq!((m.width, m.height), (34, 32));
    assert_eq!(m.tiles.len(), 34 * 32);
    assert_eq!(m.starting_positions.len(), 4);
    let total =
        m.relics.len() + m.ruins.len() + m.pickups.len() + m.resource_tiles.len() + m.fish.len();
    assert_eq!(total, 59);
    // Keys are "(x, y)": asia_major is 32 wide and 44 tall, with features below row 32.
    let tall = map("asia_major");
    assert_eq!((tall.width, tall.height), (32, 44));
    assert!(tall.resource_tiles.iter().any(|(p, _)| p.y >= tall.width));
}

#[test]
fn standard_starts_have_a_villager_a_militia_and_a_hero() {
    let start = &map("arabia").starting_positions[0];
    let mut kinds: Vec<String> = start
        .objects
        .iter()
        .map(|o| match &o.kind {
            MapObjectKind::Unit(u) => u.to_string(),
            MapObjectKind::Hero => "HERO".into(),
            MapObjectKind::Building(b) => format!("{b:?}"),
        })
        .collect();
    kinds.sort();
    assert_eq!(kinds, ["HERO", "MILITIA", "VILLAGER"]);
}

/// `proving_grounds` tests combat alone: each tile and each side's army is the other's rotated
/// 180°, with no villagers, heroes or buildings.
#[test]
fn proving_grounds_is_point_symmetric() {
    let m = map("proving_grounds");
    let (w, h) = (m.width, m.height);
    let rot = |x: u16, y: u16| (w - 1 - x, h - 1 - y);
    for y in 0..h {
        for x in 0..w {
            let (rx, ry) = rot(x, y);
            assert_eq!(
                m.tiles[usize::from(y * w + x)],
                m.tiles[usize::from(ry * w + rx)],
                "tile ({x}, {y})"
            );
        }
    }
    let army = |i: usize| -> BTreeMap<(u16, u16), String> {
        m.starting_positions[i]
            .objects
            .iter()
            .map(|o| match o.kind {
                MapObjectKind::Unit(u) => ((o.pos.x, o.pos.y), u.to_string()),
                _ => panic!("only units start on proving_grounds"),
            })
            .collect()
    };
    let rotated: BTreeMap<_, _> = army(0)
        .into_iter()
        .map(|((x, y), u)| (rot(x, y), u))
        .collect();
    assert_eq!(rotated, army(1));
    assert!(army(0).values().all(|u| u != "VILLAGER"));
}

#[test]
fn historical_maps_preplace_armies_and_buildings() {
    let units = |id: &str, i: usize| map(id).starting_positions[i].objects.len();
    assert_eq!((units("agincourt", 0), units("agincourt", 1)), (17, 16));
    let buildings: Vec<BuildingKind> = map("hannibals_crossing").starting_positions[1]
        .objects
        .iter()
        .filter_map(|o| match o.kind {
            MapObjectKind::Building(b) => Some(b),
            _ => None,
        })
        .collect();
    assert_eq!(buildings.len(), 4);
    assert!(buildings.contains(&BuildingKind::TownCenter));
    let hannibal = map("hannibals_crossing");
    assert!(hannibal.idle_buildings);
    assert_eq!(hannibal.unfinished, [TilePos::new(14, 14)]);
    // The camp (the second position, 0-based 1) wins if it holds out 100 days.
    let h = hannibal.hold_out.expect("a hold-out rule");
    assert_eq!((h.position, h.rounds), (1, 100));
}

#[test]
fn two_player_diagonals_are_chosen_by_geometry() {
    let one: [Pairing; 1] = [[(0, 1), (2, 3)]];
    for id in [
        "arabia",
        "archipelago",
        "asia_major",
        "corner_kingdoms",
        "twin_peaks",
    ] {
        assert_eq!(map(id).opposite_pairings(), one, "{id}");
    }
    assert_eq!(
        map("mongol_steppes").opposite_pairings(),
        [[(0, 2), (1, 3)]]
    );
    // Exact ties keep every best split for the random draw.
    assert_eq!(
        map("castles").opposite_pairings(),
        [[(0, 1), (2, 3)], [(0, 2), (1, 3)]]
    );
    assert_eq!(
        map("riverlands").opposite_pairings(),
        [[(0, 1), (2, 3)], [(0, 2), (1, 3)]]
    );
    assert!(map("agincourt").opposite_pairings().is_empty());
}

/// A 4×3 map: plains, with an ocean column on the right.
fn tiny(resources: &str, spawns: &str) -> Result<MapFile, MapError> {
    let row = r#"["PLAINS", "PLAINS", "SWAMP", "OCEAN"]"#;
    let text = format!(
        r#"{{"description": "", "is_legacy": false, "map_size": "(4, 3)",
            "game_map": [{row}, {row}, {row}],
            "resources": {{{resources}}}, "spawn_positions": [{spawns}]}}"#
    );
    MapFile::from_json(MapId::new("tiny"), &text, &DATA)
}

const TWO_STARTS: &str = r#"{"(0, 0)": "VILLAGER"}, {"(0, 2)": "VILLAGER"}"#;

fn problems(result: Result<MapFile, MapError>) -> Vec<String> {
    match result {
        Ok(_) => Vec::new(),
        Err(MapError::Invalid { problems, .. }) => problems,
        Err(e) => panic!("unexpected error: {e}"),
    }
}

fn assert_problem(result: Result<MapFile, MapError>, needle: &str) {
    let problems = problems(result);
    assert!(
        problems.iter().any(|p| p.contains(needle)),
        "expected {needle:?}, got {problems:#?}"
    );
}

#[test]
fn a_minimal_map_loads() {
    let m = tiny(r#""(1, 1)": "GOLD", "(3, 1)": "FISH""#, TWO_STARTS).unwrap();
    assert_eq!((m.resource_tiles.len(), m.fish.len()), (1, 1));
    // A start may put a hero (possibly cavalry) in swamp, as original maps do.
    assert!(tiny("", r#"{"(2, 1)": "HERO"}, {"(0, 2)": "VILLAGER"}"#).is_ok());
}

#[test]
fn rejects_broken_maps() {
    // `unfinished` names tiles of pre-placed buildings (the closing bracket comes from `tiny`).
    let spawns = format!(r#"{TWO_STARTS}], "unfinished": ["(1, 1)""#);
    assert_problem(tiny("", &spawns), "unfinished at (1, 1): no building there");
    assert_problem(
        tiny(r#""(3, 0)": "FOOD""#, TWO_STARTS),
        "FOOD at (3, 0) on OCEAN",
    );
    assert_problem(
        tiny(r#""(1, 0)": "UNSET""#, TWO_STARTS),
        "unknown resource \"UNSET\"",
    );
    assert_problem(
        tiny(r#""(9, 0)": "GOLD""#, TWO_STARTS),
        "is not a tile of the map",
    );
    assert_problem(
        tiny("", r#"{"(0, 0)": "VILLAGER"}, {}"#),
        "starting position 1 is empty",
    );
    assert_problem(
        tiny("", r#"{"(0, 0)": "VILLAGER"}"#),
        "1 starting positions",
    );
    assert_problem(
        tiny("", r#"{"(3, 1)": "VILLAGER"}, {"(0, 2)": "VILLAGER"}"#),
        "a unit cannot stand on OCEAN",
    );
    assert_problem(
        tiny("", r#"{"(3, 1)": "HERO"}, {"(0, 2)": "VILLAGER"}"#),
        "a unit cannot stand on OCEAN",
    );
    assert_problem(
        tiny("", r#"{"(0, 0)": "VILLAGER"}, {"(0, 0)": "MILITIA"}"#),
        "two units on one tile",
    );
    assert_problem(
        tiny("", r#"{"(0, 0)": "GIANT"}, {"(0, 2)": "VILLAGER"}"#),
        "unknown unit GIANT",
    );
    assert_problem(
        tiny("", r#"{"(0, 0)": "MINE"}, {"(0, 2)": "VILLAGER"}"#),
        "MINE at (0, 0): cannot be built there",
    );
    assert_problem(
        tiny("", r#"{"(0, 0)": "CASTLE"}, {"(0, 2)": "VILLAGER"}"#),
        "CASTLE at (0, 0): cannot be built there",
    );
}

#[test]
fn rejects_a_mismatched_size_and_unknown_fields() {
    let row = r#"["PLAINS", "PLAINS"]"#;
    let text = format!(
        r#"{{"description": "", "is_legacy": false, "map_size": "(3, 2)", "game_map": [{row}, {row}],
            "resources": {{}}, "spawn_positions": [{TWO_STARTS}]}}"#
    );
    let result = MapFile::from_json(MapId::new("bad"), &text, &DATA);
    assert_problem(result, "map_size (3, 2) does not match the 2×2 grid");
    let result = MapFile::from_json(
        MapId::new("bad"),
        r#"{"description": "", "extra": 1}"#,
        &DATA,
    );
    assert!(matches!(result, Err(MapError::Parse { .. })));
}
