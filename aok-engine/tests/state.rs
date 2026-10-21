//! `GameState` setup and the save round trip.

mod common;

use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{MapFile, TilePos};
use aok_engine::data::{CivId, MapId};
use aok_engine::data::{TechId, UnitKind};
use aok_engine::serial::{self, SaveError};
use aok_engine::state::game_state::SetupError;
use aok_engine::state::{GameState, StatMod, TeamId, TileGrid, UnitId, VisibilityState};
use common::*;

fn arabia() -> MapFile {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps/arabia.txt");
    let text = std::fs::read_to_string(path).unwrap();
    MapFile::from_json(MapId::new("arabia"), &text, data()).unwrap()
}

#[test]
fn a_new_state_has_players_map_and_blank_visibility() {
    let state = GameState::new(
        config(&[CivId::Franks, CivId::Mongols, CivId::Japanese]),
        &arabia(),
        data(),
    )
    .unwrap();
    assert_eq!(state.players.len(), 3);
    assert_eq!((state.players[1].food, state.players[1].gold), (1500, 1500));
    assert_eq!((state.round_number, state.next_unit_id), (1, 1));
    assert!(state.units.is_empty() && state.buildings.is_empty());
    assert_eq!(state.map.tiles.len(), 34 * 32);
    assert_eq!(state.visibility.len(), 3);
    let v = &state.visibility[&state.team_of(P0)];
    assert!(v.tiles.iter().all(|t| *t == VisibilityState::Blackmap));
}

#[test]
fn teams_share_visibility() {
    let mut cfg = config(&[CivId::Franks, CivId::Mongols, CivId::Japanese]);
    cfg.player_configs[0].team = 1;
    cfg.player_configs[2].team = 1;
    let state = GameState::new(cfg, &arabia(), data()).unwrap();
    assert_eq!(state.visibility.len(), 2);
    assert_eq!(state.team_of(P0), TeamId::Team(1));
    assert!(state.are_friendly(P0, aok_engine::state::PlayerId(2)));
    assert!(!state.are_friendly(P0, P1));
}

#[test]
fn setup_rejects_bad_configs() {
    let err = |civs: &[CivId]| GameState::new(config(civs), &arabia(), data()).unwrap_err();
    assert_eq!(err(&[]), SetupError::PlayerCount(0));
    // A civilization the game does not have is rejected where its name is read.
    assert!(serde_json::from_str::<CivId>("\"ATLANTEANS\"").is_err());
    let two_starts = map(&["PPPP"]);
    let err = GameState::new(
        config(&[CivId::Franks, CivId::Britons, CivId::Mongols]),
        &two_starts,
        data(),
    )
    .unwrap_err();
    assert_eq!(
        err,
        SetupError::TooFewPositions {
            positions: 2,
            players: 3
        }
    );
}

#[test]
fn tile_grids_save_only_occupied_tiles() {
    let mut grid = TileGrid::new(200, 200);
    grid.insert(TilePos::new(199, 3), UnitId(7));
    grid.insert(TilePos::new(0, 150), UnitId(9));
    let bytes = serial::encode(&grid);
    assert!(bytes.len() < 64, "{} bytes", bytes.len());
    let back: TileGrid<UnitId> = serial::decode(&bytes).unwrap();
    assert_eq!(back, grid);
    assert_eq!(back.get(&TilePos::new(199, 3)), Some(&UnitId(7)));
    assert_eq!(back.get(&TilePos::new(200, 3)), None);
}

#[test]
fn saves_round_trip_byte_for_byte() {
    let mut f = Fixture::new(&["PPPP", "PFHP", "PPPP"]);
    let knight = f.unit(UnitKind::Knights, P0, 1, 1);
    f.unit(UnitKind::Archers, P1, 2, 1);
    f.building(BuildingKind::TownCenter, P0, 0, 2);
    f.research(P0, TechId::Loom);
    f.u(knight).stat_mod = Some(StatMod {
        atk_pct: 25,
        def_pct: 0,
        move_delta: 0,
        range_delta: 0,
        vs: None,
        hero: knight,
        power_index: 1,
    });
    f.state.prng.next_u64();

    let bytes = serial::encode(&f.state);
    let back: GameState = serial::decode(&bytes).unwrap();
    assert_eq!(back, f.state);
    assert_eq!(serial::encode(&back), bytes);
}

#[test]
fn rejects_other_format_versions() {
    let f = Fixture::new(&["PP"]);
    let mut bytes = serial::encode(&f.state);
    bytes[0] = bytes[0].wrapping_add(1);
    assert!(matches!(
        serial::decode::<GameState>(&bytes),
        Err(SaveError::Version { .. })
    ));
    assert!(matches!(
        serial::decode::<GameState>(&bytes[..3]),
        Err(SaveError::Decode(_))
    ));
}
