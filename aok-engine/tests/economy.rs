//! Building, training, research, Age Up and capture, through `GameSession` (REQUIREMENTS.md §3,
//! §5, §11). P0 is Franks, P1 Britons; both start with 1500 food and gold.

mod common;

use aok_engine::command::{Command, CommandError};
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{ResourceTileKind, TilePos};
use aok_engine::data::{Age, TechId, UnitKind};
use aok_engine::replay::GameSession;
use aok_engine::state::{BuildingId, PendingKind, UnitId};
use aok_engine::systems::building::{PlacementError, training_offer};
use aok_engine::systems::research::ResearchError;
use common::*;

//                   x: 0123456789
const MAP: &[&str] = &[
    "PPPPPPPPPP", // y 0
    "PPPPPPPPPP", // y 1
    "PPPPPPPPPP", // y 2
    "PPPPPPPPPM", // y 3: mountain at (9, 3)
    "PPPPPPPPPP", // y 4
];

fn t(x: u16, y: u16) -> TilePos {
    TilePos::new(x, y)
}

/// P1 always keeps a unit in the far corner, so the round rollover does not end the match.
fn session(mut f: Fixture) -> GameSession {
    f.unit("MILITIA", P1, 9, 4);
    f.reveal_all();
    GameSession::new(f.state, None)
}

fn build(
    s: &mut GameSession,
    builder: UnitId,
    kind: BuildingKind,
    x: u16,
    y: u16,
) -> Result<(), CommandError> {
    s.submit(
        data(),
        Command::BuildBuilding {
            builder_id: builder,
            kind,
            pos: t(x, y),
        },
    )
    .map(|_| ())
}

fn building_at(s: &GameSession, x: u16, y: u16) -> BuildingId {
    s.state.map.buildings[&t(x, y)]
}

/// Ends P0's and P1's turns: P0's next turn starts.
fn next_round(s: &mut GameSession) {
    s.submit(data(), Command::EndTurn).unwrap();
    s.submit(data(), Command::EndTurn).unwrap();
}

fn placement(e: PlacementError) -> Result<(), CommandError> {
    Err(CommandError::Placement(e))
}

#[test]
fn a_town_center_is_paid_at_placement_and_completes_next_turn_if_the_villager_stays() {
    let mut f = Fixture::new(MAP);
    let v = f.unit("VILLAGER", P0, 2, 2);
    f.unit("VILLAGER", P1, 9, 0);
    let mut s = session(f);
    build(&mut s, v, BuildingKind::TownCenter, 2, 2).unwrap();
    let tc = building_at(&s, 2, 2);
    let b = &s.state.buildings[&tc];
    assert!(!b.is_complete && b.placed_this_turn && b.hp == 50);
    assert_eq!(
        (s.state.players[0].food, s.state.players[0].gold),
        (900, 1100)
    );
    assert_eq!(
        build(&mut s, v, BuildingKind::TownCenter, 2, 2),
        placement(PlacementError::AlreadyActed)
    );
    // It cannot be finished in the turn it was placed.
    assert_eq!(
        s.submit(data(), Command::FinishBuilding { builder_id: v }),
        Err(CommandError::AlreadyActed)
    );
    next_round(&mut s);
    let b = &s.state.buildings[&tc];
    assert!(b.is_complete && b.hp == 100);
    // Completed before income, so it earns at once: 25 food + 5% → 30, 25 gold.
    assert_eq!(
        (s.state.players[0].food, s.state.players[0].gold),
        (930, 1125)
    );
}

#[test]
fn without_a_villager_on_it_a_building_waits_for_finish_building() {
    let mut f = Fixture::new(MAP);
    let v = f.unit("VILLAGER", P0, 2, 2);
    let mut s = session(f);
    build(&mut s, v, BuildingKind::TownCenter, 2, 2).unwrap();
    let tc = building_at(&s, 2, 2);
    // Step off and back: the TC stays unfinished at the next turn start.
    s.state.map.units.remove(&t(2, 2));
    s.state.map.units.insert(t(2, 3), v);
    s.state.units.get_mut(&v).unwrap().pos = Some(t(2, 3));
    next_round(&mut s);
    assert!(!s.state.buildings[&tc].is_complete);
    s.submit(
        data(),
        Command::MoveUnit {
            unit_id: v,
            path: vec![t(2, 2)],
        },
    )
    .unwrap();
    s.submit(data(), Command::FinishBuilding { builder_id: v })
        .unwrap();
    assert!(s.state.buildings[&tc].is_complete);
    assert_eq!(s.state.buildings[&tc].hp, 100);
}

#[test]
fn placement_follows_the_section_5_4_rules() {
    let mut f = Fixture::new(MAP);
    let v = f.unit("VILLAGER", P0, 1, 2);
    let mut s = session(f);
    // Only a TC before any completed TC.
    assert_eq!(
        build(&mut s, v, BuildingKind::Barracks, 1, 2),
        placement(PlacementError::NeedsTownCenter)
    );
    // On the builder's tile.
    assert_eq!(
        build(&mut s, v, BuildingKind::TownCenter, 2, 2),
        placement(PlacementError::NotOnBuilderTile)
    );

    let mut f = Fixture::new(MAP);
    f.building(BuildingKind::TownCenter, P0, 4, 2);
    let near = f.unit("VILLAGER", P0, 4, 1);
    let far = f.unit("VILLAGER", P0, 1, 0);
    let diag = f.unit("VILLAGER", P0, 5, 1);
    let mountain = f.unit("VILLAGER", P0, 9, 3);
    let mut s = session(f);
    assert_eq!(
        build(&mut s, far, BuildingKind::Barracks, 1, 0),
        placement(PlacementError::NotBesideTownCenter)
    );
    assert_eq!(
        build(&mut s, near, BuildingKind::Tower, 4, 1),
        placement(PlacementError::WrongAge)
    );
    s.state.players[0].age = Age::Feudal;
    assert_eq!(
        build(&mut s, near, BuildingKind::Tower, 4, 1),
        placement(PlacementError::NotBesideTownCenter)
    );
    build(&mut s, diag, BuildingKind::Tower, 5, 1).unwrap();
    // Town Centers: 6 apart, and not on terrain without O (mountain).
    assert_eq!(
        build(&mut s, far, BuildingKind::TownCenter, 1, 0),
        placement(PlacementError::TooCloseToTownCenter)
    );
    assert_eq!(
        build(&mut s, mountain, BuildingKind::TownCenter, 9, 3),
        placement(PlacementError::Terrain)
    );
    // Mills need wheat; Farms a Mill; Mills ignore terrain otherwise.
    assert_eq!(
        build(&mut s, far, BuildingKind::Mill, 1, 0),
        placement(PlacementError::NeedsResource)
    );
    assert_eq!(
        build(&mut s, far, BuildingKind::Farm, 1, 0),
        placement(PlacementError::NotBesideMill)
    );
    s.state
        .map
        .resource_tiles
        .insert(t(1, 0), ResourceTileKind::Wheat);
    build(&mut s, far, BuildingKind::Mill, 1, 0).unwrap();
}

#[test]
fn caps_count_unfinished_buildings() {
    let mut f = Fixture::new(MAP);
    f.building(BuildingKind::TownCenter, P0, 0, 0);
    let a = f.unit("VILLAGER", P0, 6, 4);
    let b = f.unit("VILLAGER", P0, 8, 1);
    f.set_age(P0, Age::Castle);
    let mut s = session(f);
    // One completed TC: one Castle; a 2×2 needs its four tiles free.
    build(&mut s, a, BuildingKind::Castle, 6, 4).unwrap();
    assert_eq!(
        build(&mut s, b, BuildingKind::Castle, 8, 1),
        placement(PlacementError::CapReached)
    );
}

#[test]
fn a_town_center_trains_villagers_that_wait_a_turn() {
    let mut f = Fixture::new(MAP);
    let tc = f.building(BuildingKind::TownCenter, P0, 2, 2);
    let mut s = session(f);
    let train = Command::TrainUnit {
        building_id: tc,
        kind: UnitKind::new("VILLAGER"),
    };
    s.submit(data(), train.clone()).unwrap();
    let v = s.state.map.units[&t(2, 2)];
    let u = &s.state.units[&v];
    assert!(u.is_newly_trained && u.hp == 50);
    assert_eq!(
        (s.state.players[0].food, s.state.players[0].gold),
        (1400, 1400)
    );
    // Its tile is taken until the new unit moves.
    assert_eq!(
        s.submit(data(), train.clone()),
        Err(CommandError::TileOccupied)
    );
    let move_now = Command::MoveUnit {
        unit_id: v,
        path: vec![t(2, 3)],
    };
    assert!(s.submit(data(), move_now.clone()).is_err());
    next_round(&mut s);
    assert_eq!(s.state.units[&v].hp, 100);
    s.submit(data(), move_now).unwrap();
    let knights = Command::TrainUnit {
        building_id: tc,
        kind: UnitKind::new("KNIGHTS"),
    };
    assert_eq!(s.submit(data(), knights), Err(CommandError::NotOffered));
}

#[test]
fn the_unit_cap_blocks_training() {
    let mut f = Fixture::new(MAP);
    let tc = f.building(BuildingKind::TownCenter, P0, 2, 2);
    for x in 3..10 {
        f.unit("MILITIA", P0, x, 0);
    }
    let mut s = session(f);
    assert_eq!(s.state.players[0].unit_cap, 7);
    let train = Command::TrainUnit {
        building_id: tc,
        kind: UnitKind::new("VILLAGER"),
    };
    assert_eq!(s.submit(data(), train), Err(CommandError::UnitCap));
}

#[test]
fn rosters_filter_by_age_option_unlocks_and_civ() {
    let mut f = Fixture::new(MAP);
    let barracks = f.building(BuildingKind::Barracks, P0, 0, 0);
    let castle = f.building(BuildingKind::Castle, P0, 4, 4);
    f.set_age(P0, Age::Imperial);
    let offer = |f: &Fixture, b: BuildingId| -> Vec<String> {
        training_offer(&f.state, data(), &f.state.buildings[&b])
            .iter()
            .map(|k| k.to_string())
            .collect()
    };
    assert_eq!(
        offer(&f, barracks),
        ["DOUBLE_HANDED_SWORDSMEN", "ELITE_PIKEMEN"]
    );
    f.research(P0, "ARENA");
    assert_eq!(
        offer(&f, barracks),
        ["DOUBLE_HANDED_SWORDSMEN", "CHAMPIONS", "ELITE_PIKEMEN"]
    );
    f.state.config.bonus_units = true;
    assert!(offer(&f, barracks).contains(&"DOPPLEHANDERS".to_string()));
    f.state.config.bonus_units = false;
    // The Castle: sword unit, own civ's special; Trebuchet after SIEGE_ENG (§5.3a).
    assert_eq!(
        offer(&f, castle),
        ["ELITE_THROWING_AXEMEN", "DOUBLE_HANDED_SWORDSMEN"]
    );
    f.research(P0, "SIEGE_ENG");
    assert!(offer(&f, castle).contains(&"TREBUCHET".to_string()));
    // Civ specials off: all five civs' specials.
    f.state.config.civ_specials = false;
    assert_eq!(
        offer(&f, castle)
            .iter()
            .filter(|k| k.starts_with("ELITE_"))
            .count(),
        5
    );
}

#[test]
fn a_church_offers_the_dead_hero_outside_campaigns() {
    let mut f = Fixture::new(MAP);
    let church = f.building(BuildingKind::Church, P0, 0, 0);
    f.set_age(P0, Age::Castle);
    let joan = f.unit("JOAN_OF_ARC", P0, 5, 0);
    let offers = |f: &Fixture| training_offer(&f.state, data(), &f.state.buildings[&church]);
    assert_eq!(offers(&f), [UnitKind::new("MONKS")]);
    f.state.units.remove(&joan);
    f.state.map.units.remove(&t(5, 0));
    assert_eq!(
        offers(&f),
        [UnitKind::new("MONKS"), UnitKind::new("JOAN_OF_ARC")]
    );
    f.state.config.heroes_enabled = false;
    assert_eq!(offers(&f), [UnitKind::new("MONKS")]);
}

#[test]
fn research_is_paid_now_and_done_at_the_next_turn_and_can_be_cancelled_once() {
    let mut f = Fixture::with_config(MAP, config(&["MONGOLS", "FRANKS"]));
    let tc = f.building(BuildingKind::TownCenter, P0, 2, 2);
    let mut s = session(f);
    let loom = Command::StartResearch {
        building_id: tc,
        tech_id: TechId::new("LOOM"),
    };
    s.submit(data(), loom.clone()).unwrap();
    // Mongols: 50 − 15 / 150 − 15.
    assert_eq!(
        (s.state.players[0].food, s.state.players[0].gold),
        (1465, 1365)
    );
    let scouts = Command::StartResearch {
        building_id: tc,
        tech_id: TechId::new("TOWN_SCOUTS"),
    };
    assert_eq!(
        s.submit(data(), scouts.clone()),
        Err(CommandError::Research(ResearchError::AlreadyPending))
    );
    s.submit(data(), Command::CancelResearch).unwrap();
    assert_eq!(
        (s.state.players[0].food, s.state.players[0].gold),
        (1500, 1500)
    );
    assert!(s.submit(data(), Command::CancelResearch).is_err());
    s.submit(data(), scouts).unwrap();
    next_round(&mut s);
    assert!(
        s.state.players[0]
            .researched_techs
            .contains(&TechId::new("TOWN_SCOUTS"))
    );
    assert!(s.state.players[0].pending_research.is_none());
    // Too late to cancel now; and no double research.
    let again = Command::StartResearch {
        building_id: tc,
        tech_id: TechId::new("TOWN_SCOUTS"),
    };
    assert_eq!(
        s.submit(data(), again),
        Err(CommandError::Research(ResearchError::AlreadyResearched))
    );
}

#[test]
fn age_up_needs_three_dark_age_techs_and_promotes_units_at_the_next_turn() {
    let mut f = Fixture::new(MAP);
    f.building(BuildingKind::TownCenter, P0, 2, 2);
    let m = f.unit("MILITIA", P0, 0, 0);
    f.u(m).hp = 60;
    f.research(P0, "LOOM");
    f.research(P0, "TOWN_SCOUTS");
    let mut s = session(f);
    assert_eq!(
        s.submit(data(), Command::BeginAgeAdvance),
        Err(CommandError::Research(ResearchError::TooFewTechs {
            required: 3,
            have: 2
        }))
    );
    s.state.players[0]
        .researched_techs
        .insert(TechId::new("LEATHER_SOLES"));
    s.submit(data(), Command::BeginAgeAdvance).unwrap();
    assert_eq!(
        s.state.players[0].pending_research.as_ref().unwrap().kind,
        PendingKind::AgeAdvance
    );
    assert_eq!(s.state.players[0].age, Age::Dark);
    next_round(&mut s);
    assert_eq!(s.state.players[0].age, Age::Feudal);
    let u = &s.state.units[&m];
    assert_eq!((u.kind.as_str(), u.hp), ("MEN_AT_ARMS", 60));
    assert!(u.age_bits.contains(Age::Dark) && u.age_bits.contains(Age::Feudal));
}

#[test]
fn repairs_cost_the_missing_share() {
    let mut f = Fixture::new(MAP);
    let tc = f.building(BuildingKind::TownCenter, P0, 2, 2);
    f.b(tc).hp = 40;
    let v = f.unit("VILLAGER", P0, 2, 2);
    let mut s = session(f);
    s.submit(
        data(),
        Command::RepairBuilding {
            builder_id: v,
            target_id: tc,
        },
    )
    .unwrap();
    assert_eq!(s.state.buildings[&tc].hp, 100);
    // 600 × 60 / 100, 400 × 60 / 100.
    assert_eq!(
        (s.state.players[0].food, s.state.players[0].gold),
        (1140, 1260)
    );
}

#[test]
fn a_town_center_rebuilt_on_a_white_flag_captures_the_complex_after_income() {
    let mut f = Fixture::new(MAP);
    // P1's old complex: a Barracks, inactive under a white flag at (4, 2).
    let barracks = f.building(BuildingKind::Barracks, P1, 4, 1);
    f.b(barracks).is_active = false;
    f.state
        .map
        .white_flag_tiles
        .insert(t(4, 2), [barracks].into_iter().collect());
    let v = f.unit("VILLAGER", P0, 4, 2);
    let squatter = f.unit("MILITIA", P1, 4, 1);
    let mut s = session(f);
    build(&mut s, v, BuildingKind::TownCenter, 4, 2).unwrap();
    let food_before = s.state.players[0].food;
    next_round(&mut s);
    let b = &s.state.buildings[&barracks];
    assert!(b.owner == P0 && b.is_active);
    assert!(!s.state.units.contains_key(&squatter));
    assert!(s.state.map.white_flag_tiles.is_empty());
    // Completed after income: no TC income this turn.
    assert_eq!(s.state.players[0].food, food_before);
    assert!(s.state.buildings[&building_at(&s, 4, 2)].is_complete);
}

#[test]
fn markets_offer_three_hires_and_refresh_each_turn() {
    let mut f = Fixture::new(MAP);
    f.building(BuildingKind::TownCenter, P0, 2, 2);
    let v = f.unit("VILLAGER", P0, 2, 1);
    f.set_age(P0, Age::Feudal);
    let mut s = session(f);
    build(&mut s, v, BuildingKind::Market, 2, 1).unwrap();
    next_round(&mut s);
    let market = building_at(&s, 2, 1);
    let offer = s.state.buildings[&market].market_offer.clone().unwrap();
    let pool = &data().market_pool(Age::Feudal).regular;
    assert!(offer.units.iter().all(|u| pool.contains(u)));
    assert!(
        offer.units[0] != offer.units[1]
            && offer.units[1] != offer.units[2]
            && offer.units[0] != offer.units[2]
    );
    // Hire one: Franks pay base + 50 gold; move the Villager off the tile first.
    s.state.map.units.remove(&t(2, 1));
    s.state.units.remove(&v);
    let kind = offer.units[0].clone();
    let rec = &data().units[&kind];
    let (food, gold) = (s.state.players[0].food, s.state.players[0].gold);
    s.submit(
        data(),
        Command::TrainUnit {
            building_id: market,
            kind: kind.clone(),
        },
    )
    .unwrap();
    assert_eq!(s.state.players[0].food, food - rec.cost_food);
    assert_eq!(s.state.players[0].gold, gold - rec.cost_gold - 50);
    // Different offers over a few turns.
    let mut offers = vec![offer];
    for _ in 0..4 {
        next_round(&mut s);
        offers.push(s.state.buildings[&market].market_offer.clone().unwrap());
    }
    assert!(offers.windows(2).any(|w| w[0] != w[1]));
}
