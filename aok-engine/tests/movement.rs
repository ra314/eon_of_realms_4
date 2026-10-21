//! Movement: tile costs, reachable tiles, paths and the ambush stop (REQUIREMENTS.md §4.2,
//! §5.4b, §7.8).

mod common;

use aok_engine::data::TechId;
use aok_engine::data::UnitKind;
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::TilePos;
use aok_engine::state::{StatMod, VisibilityState};
use aok_engine::systems::movement::{
    MoveError, WalkResult, can_move, check_path, effective_speed, find_path, reachable_paths,
    reachable_tiles, tile_move_cost, walk_path,
};
use common::*;

//        x: 0123456
const MAP: &[&str] = &[
    "PPPPPPP", // y 0: plains, 2 each
    "PFHMSRO", // y 1: forest 3, hills 3, mountain 4, swamp 3, road 1, ocean
    "PPPPPPP", // y 2
];

fn t(x: u16, y: u16) -> TilePos {
    TilePos::new(x, y)
}

fn cost(f: &Fixture, unit: UnitKind, x: u16, y: u16) -> Option<u32> {
    tile_move_cost(&f.state, data(), &data().units[&unit], t(x, y))
}

/// Everything but `(x, y)` visible to every team.
fn hide(f: &mut Fixture, x: u16, y: u16) {
    f.reveal_all();
    let i = f.state.map.index(t(x, y));
    for v in f.state.visibility.values_mut() {
        v.tiles[i] = VisibilityState::FogOfWar;
    }
}

#[test]
fn tile_costs_follow_terrain_type_and_buildings() {
    let mut f = Fixture::new(MAP);
    assert_eq!(cost(&f, UnitKind::Militia, 0, 0), Some(2));
    assert_eq!(cost(&f, UnitKind::Militia, 1, 1), Some(3));
    assert_eq!(cost(&f, UnitKind::Militia, 3, 1), Some(4));
    assert_eq!(cost(&f, UnitKind::Militia, 5, 1), Some(1));
    assert_eq!(cost(&f, UnitKind::Militia, 6, 1), None); // ocean
    // SCOUT pays 2 on rough terrain, but cavalry still cannot enter swamp.
    assert_eq!(cost(&f, UnitKind::ScoutCavalry, 3, 1), Some(2));
    assert_eq!(cost(&f, UnitKind::ScoutCavalry, 4, 1), None);
    assert_eq!(cost(&f, UnitKind::Knights, 3, 1), Some(4));
    // Siege is blocked by mountain and swamp, unless a building is on the tile, which costs 1.
    assert_eq!(cost(&f, UnitKind::Onagers, 3, 1), None);
    f.building(BuildingKind::Mine, P0, 3, 1);
    assert_eq!(cost(&f, UnitKind::Onagers, 3, 1), Some(1));
    assert_eq!(cost(&f, UnitKind::Militia, 3, 1), Some(1));
}

#[test]
fn reachable_tiles_stay_within_move_points() {
    let mut f = Fixture::new(MAP);
    f.reveal_all();
    let m = f.unit(UnitKind::Militia, P0, 0, 0); // 7 move points
    let r = reachable_tiles(&f.state, data(), m);
    assert_eq!(r.get(&t(3, 0)), Some(&6));
    assert_eq!(r.get(&t(4, 0)), None);
    assert_eq!(r.get(&t(1, 1)), Some(&5)); // plains 2 + forest 3
    assert!(!r.contains_key(&t(0, 0)));
    // The cheapest path is the one returned.
    let path = find_path(&f.state, data(), m, t(1, 2)).unwrap();
    assert_eq!(check_path(&f.state, data(), m, &path), Ok(r[&t(1, 2)]));
    assert_eq!(r[&t(1, 2)], 6); // round the forest: (0,1) (0,2) (1,2)
    // One search gives the same tiles and paths.
    let paths = reachable_paths(&f.state, data(), m);
    assert!(paths.keys().eq(r.keys()));
    for (tile, p) in &paths {
        assert_eq!(Some(p), find_path(&f.state, data(), m, *tile).as_ref());
    }
}

#[test]
fn units_pass_through_friends_but_cannot_stop_on_them() {
    let mut f = Fixture::new(MAP);
    f.reveal_all();
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    f.unit(UnitKind::Villager, P0, 1, 0);
    let r = reachable_tiles(&f.state, data(), m);
    assert!(!r.contains_key(&t(1, 0)));
    assert_eq!(r.get(&t(2, 0)), Some(&4));
    let path = [t(1, 0)];
    assert_eq!(
        check_path(&f.state, data(), m, &path),
        Err(MoveError::DestinationOccupied(t(1, 0)))
    );
}

#[test]
fn seen_enemies_block_and_hidden_ones_do_not() {
    let mut f = Fixture::new(MAP);
    f.reveal_all();
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    f.unit(UnitKind::Militia, P1, 1, 0);
    let path = [t(1, 0), t(2, 0)];
    assert_eq!(
        check_path(&f.state, data(), m, &path),
        Err(MoveError::Blocked(t(1, 0)))
    );
    // The way round, (0,1) (1,1) (2,1) (2,0), costs 2 + 3 + 3 + 2 = 10: out of reach.
    assert!(!reachable_tiles(&f.state, data(), m).contains_key(&t(2, 0)));
    hide(&mut f, 1, 0);
    assert_eq!(check_path(&f.state, data(), m, &path), Ok(4));
    assert!(reachable_tiles(&f.state, data(), m).contains_key(&t(2, 0)));
}

#[test]
fn an_unseen_enemy_stops_the_move_on_the_tile_before_it() {
    let mut f = Fixture::new(MAP);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    f.unit(UnitKind::Militia, P1, 2, 0);
    hide(&mut f, 2, 0);
    let path = [t(1, 0), t(2, 0), t(3, 0)];
    assert_eq!(check_path(&f.state, data(), m, &path), Ok(6));
    assert_eq!(
        walk_path(&f.state, data(), m, &path),
        WalkResult {
            end: t(1, 0),
            cost: 2,
            ambushed_by: Some(t(2, 0))
        }
    );
}

#[test]
fn an_ambush_backs_up_past_friendly_units() {
    let mut f = Fixture::new(MAP);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    f.unit(UnitKind::Villager, P0, 1, 0);
    f.unit(UnitKind::Militia, P1, 2, 0);
    hide(&mut f, 2, 0);
    let path = [t(1, 0), t(2, 0), t(3, 0)];
    assert_eq!(
        walk_path(&f.state, data(), m, &path),
        WalkResult {
            end: t(0, 0),
            cost: 0,
            ambushed_by: Some(t(2, 0))
        }
    );
    // Without an enemy the walk ends where the path does.
    let mut g = Fixture::new(MAP);
    g.reveal_all();
    let m = g.unit(UnitKind::Militia, P0, 0, 0);
    assert_eq!(
        walk_path(&g.state, data(), m, &[t(1, 0), t(2, 0)]),
        WalkResult {
            end: t(2, 0),
            cost: 4,
            ambushed_by: None
        }
    );
}

#[test]
fn enemy_buildings_block_and_friendly_ones_cost_one() {
    let mut f = Fixture::new(MAP);
    f.reveal_all();
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    f.building(BuildingKind::Barracks, P1, 1, 0);
    assert_eq!(
        check_path(&f.state, data(), m, &[t(1, 0)]),
        Err(MoveError::Blocked(t(1, 0)))
    );
    let mut g = Fixture::new(MAP);
    g.reveal_all();
    let m = g.unit(UnitKind::Militia, P0, 0, 0);
    g.building(BuildingKind::Barracks, P0, 1, 0);
    assert_eq!(check_path(&g.state, data(), m, &[t(1, 0), t(2, 0)]), Ok(3));
}

#[test]
fn paths_must_be_connected_passable_and_affordable() {
    let mut f = Fixture::new(MAP);
    f.reveal_all();
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    assert_eq!(
        check_path(&f.state, data(), m, &[]),
        Err(MoveError::EmptyPath)
    );
    assert_eq!(
        check_path(&f.state, data(), m, &[t(2, 0)]),
        Err(MoveError::NotAdjacent(t(2, 0)))
    );
    let o = f.unit(UnitKind::Onagers, P0, 3, 0);
    assert_eq!(
        check_path(&f.state, data(), o, &[t(3, 1)]),
        Err(MoveError::Impassable(t(3, 1)))
    );
    // Passing through the friendly Onager is fine; 8 points is not.
    let path = [t(1, 0), t(2, 0), t(3, 0), t(4, 0)];
    assert_eq!(
        check_path(&f.state, data(), m, &path),
        Err(MoveError::TooFar { cost: 8, left: 7 })
    );
    f.u(m).move_points = 3;
    assert_eq!(
        check_path(&f.state, data(), m, &[t(1, 0), t(1, 1)]),
        Err(MoveError::TooFar { cost: 5, left: 3 })
    );
}

#[test]
fn speed_adds_move_techs_and_hero_powers() {
    let mut f = Fixture::new(MAP);
    let v = f.unit(UnitKind::Villager, P0, 0, 0);
    assert_eq!(effective_speed(&f.state, data(), &f.state.units[&v]), 7);
    f.research(P0, TechId::LeatherSoles);
    assert_eq!(effective_speed(&f.state, data(), &f.state.units[&v]), 8);
    f.u(v).stat_mod = Some(StatMod {
        atk_pct: 0,
        def_pct: 0,
        move_delta: 5,
        range_delta: 0,
        vs: None,
        hero: v,
        power_index: 1,
    });
    assert_eq!(effective_speed(&f.state, data(), &f.state.units[&v]), 13);
}

#[test]
fn a_unit_moves_once_and_acting_ends_its_move() {
    let mut f = Fixture::new(MAP);
    f.reveal_all();
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    assert_eq!(can_move(&f.state, m), Ok(()));
    // Acting on its own tile forgoes the move.
    f.u(m).has_acted = true;
    assert_eq!(can_move(&f.state, m), Err(MoveError::AlreadyActed));
    assert_eq!(
        check_path(&f.state, data(), m, &[t(1, 0)]),
        Err(MoveError::AlreadyActed)
    );
    // After a move (move points spent), no second move, however short the first was.
    f.u(m).has_acted = false;
    f.u(m).has_moved = true;
    f.u(m).move_points = 0;
    assert_eq!(can_move(&f.state, m), Err(MoveError::AlreadyMoved));
    assert!(reachable_tiles(&f.state, data(), m).is_empty());
    // A move power's refill allows another move.
    f.u(m).move_points = 5;
    assert_eq!(check_path(&f.state, data(), m, &[t(1, 0), t(2, 0)]), Ok(4));
    // Newly trained units wait for their owner's next turn.
    let v = f.unit(UnitKind::Villager, P0, 0, 2);
    f.u(v).is_newly_trained = true;
    assert_eq!(can_move(&f.state, v), Err(MoveError::NewlyTrained));
}
