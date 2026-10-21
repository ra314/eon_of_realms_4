//! Team vision (REQUIREMENTS.md §4.3, §15.2). Plains and hills cost 2 sight points, forest 3.

mod common;

use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::TilePos;
use aok_engine::data::{CivId, TechId, UnitKind};
use aok_engine::state::{VisibilityState as V, VisibilityState};
use aok_engine::systems::vision::{recompute_visibility, sight_tiles, tiles_in_sight, unit_sight};
use common::*;

fn t(x: u16, y: u16) -> TilePos {
    TilePos::new(x, y)
}

/// A 15×15 plains map with a forest column at x = 10 and hills at (7, 7).
fn open_map() -> Vec<String> {
    (0..15)
        .map(|y| {
            (0..15)
                .map(|x| {
                    if x == 10 {
                        'F'
                    } else if (x, y) == (7, 7) {
                        'H'
                    } else {
                        'P'
                    }
                })
                .collect()
        })
        .collect()
}

fn fixture() -> Fixture {
    let rows = open_map();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    Fixture::new(&rows)
}

#[test]
fn sight_spends_terrain_sight_cost_per_tile() {
    let f = fixture();
    // 7 points on plains: 3 tiles straight (2 + 2 + 2 = 6), and (1, 2) diagonally (6).
    let seen = sight_tiles(&f.state, data(), t(3, 3), 7);
    assert!(seen.contains(&t(3, 3)) && seen.contains(&t(6, 3)) && seen.contains(&t(4, 5)));
    assert!(!seen.contains(&t(7, 3)) && !seen.contains(&t(5, 5)));
    assert_eq!(seen.len(), 25); // the diamond of radius 3
    // Forest costs 3: from (8, 3), (9, 3) costs 2, (10, 3) forest 3, (11, 3) 2: 7 in total.
    let seen = sight_tiles(&f.state, data(), t(8, 3), 7);
    assert!(seen.contains(&t(11, 3)) && !seen.contains(&t(12, 3)));
}

#[test]
fn units_see_further_from_hills_and_with_sight_techs() {
    let mut f = fixture();
    let m = f.unit(UnitKind::Militia, P0, 7, 7); // on hills: +2
    let u = &f.state.units[&m];
    assert_eq!(unit_sight(&f.state, data(), u, true), 9);
    assert_eq!(unit_sight(&f.state, data(), u, false), 7);
    f.research(P0, TechId::Tracking); // Infantry +2
    assert_eq!(unit_sight(&f.state, data(), &f.state.units[&m], true), 11);
    let s = f.unit(UnitKind::ScoutCavalry, P0, 0, 0);
    assert_eq!(unit_sight(&f.state, data(), &f.state.units[&s], true), 10);
}

#[test]
fn buildings_see_and_town_scouts_extends_town_centers() {
    let mut f = fixture();
    f.building(BuildingKind::TownCenter, P0, 0, 0);
    let team = f.state.team_of(P0);
    assert!(tiles_in_sight(&f.state, data(), team).contains(&t(3, 0)));
    assert!(!tiles_in_sight(&f.state, data(), team).contains(&t(5, 0)));
    f.research(P0, TechId::TownScouts); // +4: 11 points, 5 tiles
    assert!(tiles_in_sight(&f.state, data(), team).contains(&t(5, 0)));
}

#[test]
fn seen_tiles_turn_to_fog_and_unseen_ones_stay_black() {
    let mut f = fixture();
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    let team = f.state.team_of(P0);
    let v = recompute_visibility(&f.state, data(), team);
    let get = |v: &aok_engine::state::VisibilityMap, x, y| v.get(&f.state.map, t(x, y));
    assert_eq!(get(&v, 1, 0), V::Visible);
    assert_eq!(get(&v, 9, 9), V::Blackmap);
    f.state.visibility.insert(team, v);
    f.state.map.units.remove(&t(0, 0));
    f.state.map.units.insert(t(9, 9), m);
    f.u(m).pos = Some(t(9, 9));
    let v = recompute_visibility(&f.state, data(), team);
    assert_eq!(v.get(&f.state.map, t(1, 0)), V::FogOfWar);
    assert_eq!(v.get(&f.state.map, t(9, 9)), V::Visible);
    assert_eq!(v.get(&f.state.map, t(14, 0)), V::Blackmap);
}

#[test]
fn blackmap_and_fog_are_independent_options() {
    let mut cfg = config(&[CivId::Franks, CivId::Britons]);
    cfg.blackmap = false;
    let rows = open_map();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut f = Fixture::with_config(&rows, cfg.clone());
    f.unit(UnitKind::Militia, P0, 0, 0);
    let team = f.state.team_of(P0);
    let v = recompute_visibility(&f.state, data(), team);
    assert_eq!(v.get(&f.state.map, t(14, 14)), V::FogOfWar); // explored from the start
    assert_eq!(v.get(&f.state.map, t(0, 1)), V::Visible);
    // Neither: everything visible.
    cfg.fog_of_war = false;
    let mut g = Fixture::with_config(&rows, cfg);
    g.unit(UnitKind::Militia, P0, 0, 0);
    let v = recompute_visibility(&g.state, data(), team);
    assert!(v.tiles.iter().all(|t| *t == VisibilityState::Visible));
}

#[test]
fn allies_share_vision_and_enemies_do_not() {
    let mut cfg = config(&[CivId::Franks, CivId::Britons, CivId::Mongols]);
    cfg.player_configs[0].team = 1;
    cfg.player_configs[2].team = 1;
    let rows = open_map();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut map = map(&rows);
    map.starting_positions
        .push(map.starting_positions[0].clone());
    let state = aok_engine::state::GameState::new(cfg, &map, data()).unwrap();
    let mut f = Fixture { state };
    f.unit(UnitKind::Militia, aok_engine::state::PlayerId(2), 14, 14);
    f.unit(UnitKind::Militia, P1, 0, 14);
    let seen = tiles_in_sight(&f.state, data(), f.state.team_of(P0));
    assert!(seen.contains(&t(14, 13)) && !seen.contains(&t(0, 13)));
}

#[test]
fn spies_reveal_enemy_town_center_complexes_and_towers() {
    let mut f = fixture();
    f.building(BuildingKind::TownCenter, P1, 12, 12);
    f.building(BuildingKind::Barracks, P1, 12, 11); // town building next to the TC
    f.building(BuildingKind::Mine, P1, 13, 12); // not a town building
    f.building(BuildingKind::Tower, P1, 2, 13);
    let team = f.state.team_of(P0);
    assert!(tiles_in_sight(&f.state, data(), team).is_empty());
    f.research(P0, TechId::Spies);
    let seen = tiles_in_sight(&f.state, data(), team);
    assert_eq!(seen, [t(12, 11), t(12, 12), t(2, 13)].into_iter().collect());
}

#[test]
fn a_two_by_two_building_sees_from_all_its_tiles() {
    let mut f = fixture();
    // A Castle anchored at (6, 6) covers (5..=6, 5..=6); sight 7 is 3 plains tiles.
    f.building(BuildingKind::Castle, P0, 6, 6);
    let seen = tiles_in_sight(&f.state, data(), f.state.team_of(P0));
    assert!(seen.contains(&t(2, 5)) && seen.contains(&t(6, 2)));
    assert!(seen.contains(&t(9, 6)) && seen.contains(&t(6, 9)));
    assert!(!seen.contains(&t(1, 5)) && !seen.contains(&t(10, 6)));
}
