//! The original's cut features, restored as match options: buildings that fire (REQUIREMENTS.md
//! §9.6), Town Center walls (§5.12), Joan of Arc's conversion (§10.4) and the east–west wrapping
//! map (§4.5).

mod common;

use aok_engine::command::{Command, CommandError};
use aok_engine::data::building::BuildingKind;
use aok_engine::data::{Age, CivId, UnitKind};
use aok_engine::modifier::effective_def;
use aok_engine::mutation::{apply_command, validate_command};
use aok_engine::state::AttackTarget;
use aok_engine::systems::building::WallError;
use aok_engine::systems::combat::{AttackError, BuildingAttackError};
use common::*;

//        x: 0123456
const MAP: &[&str] = &[
    "PPPPPPP", // y 0
    "PPPPPPP", // y 1
    "PPPPPPP", // y 2
];

fn fixture(building_attacks: bool, tc_walls: bool) -> Fixture {
    let mut cfg = config(&[CivId::Franks, CivId::Britons]);
    cfg.building_attacks = building_attacks;
    cfg.tc_walls = tc_walls;
    let mut f = Fixture::with_config(MAP, cfg);
    f.reveal_all();
    f
}

fn fire(b: aok_engine::state::BuildingId, t: aok_engine::state::UnitId) -> Command {
    Command::BuildingAttack {
        building_id: b,
        target_id: t,
    }
}

#[test]
fn building_attacks_are_opt_in() {
    let mut f = fixture(false, false);
    let tower = f.building(BuildingKind::Tower, P0, 0, 0);
    let m = f.unit(UnitKind::Militia, P1, 2, 0);
    assert_eq!(
        validate_command(&f.state, data(), &fire(tower, m)),
        Err(CommandError::BuildingAttack(BuildingAttackError::Disabled))
    );
}

#[test]
fn a_tower_fires_once_per_turn_within_range_3() {
    let mut f = fixture(true, false);
    let tower = f.building(BuildingKind::Tower, P0, 0, 0);
    let near = f.unit(UnitKind::Militia, P1, 3, 0);
    let far = f.unit(UnitKind::Militia, P1, 4, 0);
    let own = f.unit(UnitKind::Militia, P0, 1, 0);
    assert_eq!(
        validate_command(&f.state, data(), &fire(tower, far)),
        Err(CommandError::BuildingAttack(
            BuildingAttackError::OutOfRange
        ))
    );
    assert_eq!(
        validate_command(&f.state, data(), &fire(tower, own)),
        Err(CommandError::BuildingAttack(BuildingAttackError::Friendly))
    );
    // 100 ATK × 100 HP / (2 × 100 DEF) = 50; no counter.
    apply_command(&mut f.state, data(), &fire(tower, near)).unwrap();
    assert_eq!(f.state.units[&near].hp, 50);
    assert_eq!(f.state.players[0].damage_to_units, 50);
    assert_eq!(
        validate_command(&f.state, data(), &fire(tower, near)),
        Err(CommandError::BuildingAttack(
            BuildingAttackError::AlreadyFired
        ))
    );
    // Back to P0: it may fire again, and the second shot kills.
    apply_command(&mut f.state, data(), &Command::EndTurn).unwrap();
    apply_command(&mut f.state, data(), &Command::EndTurn).unwrap();
    f.reveal_all();
    apply_command(&mut f.state, data(), &fire(tower, near)).unwrap();
    assert!(!f.state.units.contains_key(&near));
}

#[test]
fn building_shots_scale_with_building_hp_and_skip_non_attack_buildings() {
    let mut f = fixture(true, false);
    let castle = f.building(BuildingKind::Castle, P0, 1, 1);
    let barracks = f.building(BuildingKind::Barracks, P0, 3, 1);
    let m = f.unit(UnitKind::MenAtArms, P1, 4, 1);
    f.b(castle).hp = 50;
    // 150 × 50 / (2 × 150) = 25.
    apply_command(&mut f.state, data(), &fire(castle, m)).unwrap();
    assert_eq!(f.state.units[&m].hp, 75);
    assert_eq!(
        validate_command(&f.state, data(), &fire(barracks, m)),
        Err(CommandError::BuildingAttack(BuildingAttackError::NoAttack))
    );
}

#[test]
fn walls_are_opt_in_and_gated_by_age() {
    let mut f = fixture(false, false);
    let tc = f.building(BuildingKind::TownCenter, P0, 2, 1);
    let up = Command::UpgradeWalls { building_id: tc };
    assert_eq!(
        validate_command(&f.state, data(), &up),
        Err(CommandError::Walls(WallError::Disabled))
    );
    f.state.config.tc_walls = true;
    assert_eq!(
        validate_command(&f.state, data(), &up),
        Err(CommandError::Walls(WallError::WrongAge(Age::Feudal)))
    );
    f.set_age(P0, Age::Feudal);
    apply_command(&mut f.state, data(), &up).unwrap();
    assert_eq!(f.state.buildings[&tc].wall_level, 1);
    assert_eq!(
        (f.state.players[0].food, f.state.players[0].gold),
        (1275, 1350)
    );
    assert_eq!(
        validate_command(&f.state, data(), &up),
        Err(CommandError::Walls(WallError::WrongAge(Age::Castle)))
    );
    f.set_age(P0, Age::Imperial);
    apply_command(&mut f.state, data(), &up).unwrap();
    apply_command(&mut f.state, data(), &up).unwrap();
    assert_eq!(
        validate_command(&f.state, data(), &up),
        Err(CommandError::Walls(WallError::MaxLevel))
    );
}

#[test]
fn walls_raise_def_of_the_tc_and_its_town_buildings() {
    let mut f = fixture(false, true);
    let tc = f.building(BuildingKind::TownCenter, P0, 2, 1);
    let barracks = f.building(BuildingKind::Barracks, P0, 3, 2);
    let mill = f.building(BuildingKind::Mill, P0, 1, 1);
    let far = f.building(BuildingKind::Stable, P0, 5, 1);
    let def = |f: &Fixture, b| effective_def(&f.state, data(), AttackTarget::Building(b), None);
    assert_eq!(def(&f, tc), 500);
    f.b(tc).wall_level = 2;
    assert_eq!(def(&f, tc), 750); // +50%
    assert_eq!(def(&f, barracks), 450); // diagonal neighbour, +50%
    assert_eq!(def(&f, mill), 250); // Mills, Mines and Farms get nothing
    assert_eq!(def(&f, far), 300);
}

#[test]
fn walls_make_all_but_siege_attack_from_adjacent_tiles() {
    let mut f = fixture(false, true);
    let tc = f.building(BuildingKind::TownCenter, P1, 3, 1);
    let archer = f.unit(UnitKind::Archers, P0, 0, 1);
    let onager = f.unit(UnitKind::Onagers, P0, 1, 2); // 3 tiles away
    let close = f.unit(UnitKind::Archers, P0, 4, 1);
    let attack = |a| Command::Attack {
        attacker_id: a,
        target: AttackTarget::Building(tc),
    };
    validate_command(&f.state, data(), &attack(archer)).unwrap();
    f.b(tc).wall_level = 1;
    assert_eq!(
        validate_command(&f.state, data(), &attack(archer)),
        Err(CommandError::Attack(AttackError::Walled))
    );
    validate_command(&f.state, data(), &attack(onager)).unwrap();
    validate_command(&f.state, data(), &attack(close)).unwrap();
}

//        x: 0123456789
const WIDE: &[&str] = &[
    "PPPPPPPPPP", // y 0
    "PPPPPPPPPP", // y 1
    "PPPPPPPPPP", // y 2
];

fn wrapped(wrap: bool) -> Fixture {
    let mut cfg = config(&[CivId::Franks, CivId::Britons]);
    cfg.wrap_map = wrap;
    Fixture::with_config(WIDE, cfg)
}

#[test]
fn the_wrapping_map_joins_the_left_and_right_edges() {
    use aok_engine::data::map::TilePos;
    let f = wrapped(true);
    let m = &f.state.map;
    let (a, b) = (TilePos::new(0, 1), TilePos::new(9, 1));
    assert_eq!(m.manhattan(a, b), 1);
    assert_eq!(m.manhattan(TilePos::new(1, 0), TilePos::new(8, 2)), 5);
    assert!(m.cardinal_neighbours(a).contains(&b));
    assert_eq!(m.neighbours8(a).len(), 8);
    // A 2×2 footprint never straddles the seam.
    assert_eq!(m.footprint(TilePos::new(0, 1), 2).len(), 2);
    let flat = wrapped(false);
    assert_eq!(flat.state.map.manhattan(a, b), 9);
    assert_eq!(flat.state.map.cardinal_neighbours(a).len(), 3);
}

#[test]
fn units_move_attack_and_see_across_the_seam() {
    use aok_engine::data::map::TilePos;
    use aok_engine::systems::vision::recompute_visibility;
    let mut f = wrapped(true);
    let scout = f.unit(UnitKind::ScoutCavalry, P0, 1, 1);
    let archer = f.unit(UnitKind::Archers, P0, 1, 0);
    let enemy = f.unit(UnitKind::Militia, P1, 8, 0);
    let team = f.state.team_of(P0);
    let vis = recompute_visibility(&f.state, data(), team);
    f.state.visibility.insert(team, vis);
    assert!(aok_engine::systems::visible_to(
        &f.state,
        P0,
        TilePos::new(8, 0)
    ));
    let path = vec![TilePos::new(0, 1), TilePos::new(9, 1), TilePos::new(8, 1)];
    apply_command(
        &mut f.state,
        data(),
        &Command::MoveUnit {
            unit_id: scout,
            path,
        },
    )
    .unwrap();
    assert_eq!(f.state.units[&scout].pos, Some(TilePos::new(8, 1)));
    // 1 → 0 → 9 → 8: three tiles, inside an Archer's range.
    validate_command(
        &f.state,
        data(),
        &Command::Attack {
            attacker_id: archer,
            target: AttackTarget::Unit(enemy),
        },
    )
    .unwrap();
}

#[test]
fn joan_converts_adjacent_units_only_with_the_option() {
    use aok_engine::systems::monk::{MonkError, can_convert};
    let mut f = fixture(false, false);
    let joan = f.unit(UnitKind::JoanOfArc, P0, 2, 1);
    let militia = f.unit(UnitKind::Militia, P1, 3, 1);
    let far = f.unit(UnitKind::Militia, P1, 4, 1);
    let monk = f.unit(UnitKind::Monks, P1, 1, 1);
    let samurai = f.unit(UnitKind::Samurai, P1, 2, 0);
    let ram = f.unit(UnitKind::BatteringRams, P1, 2, 2);
    assert_eq!(
        can_convert(&f.state, data(), joan, militia),
        Err(MonkError::LacksAbility)
    );
    f.state.config.hero_conversion = true;
    // 45 + 15 for an adjacent target.
    assert_eq!(can_convert(&f.state, data(), joan, militia), Ok(60));
    assert_eq!(
        can_convert(&f.state, data(), joan, far),
        Err(MonkError::OutOfRange)
    );
    for t in [monk, samurai, ram] {
        assert_eq!(
            can_convert(&f.state, data(), joan, t),
            Err(MonkError::InvalidTarget)
        );
    }
    // The roll uses her action only: the turn goes on.
    apply_command(
        &mut f.state,
        data(),
        &Command::Convert {
            monk_id: joan,
            target_id: militia,
        },
    )
    .unwrap();
    assert!(f.state.units[&joan].has_acted);
    assert_eq!(f.state.active_player, P0);
}
