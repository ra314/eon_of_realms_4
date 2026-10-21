//! Income and the unit cap (REQUIREMENTS.md §2.2, §5.7, §5.8, §10.2). P0 is Franks (food +5%),
//! P1 Britons (gold +5%).

mod common;

use aok_engine::data::building::BuildingKind;
use aok_engine::data::{CivId, TechId};
use aok_engine::systems::income::{TurnIncome, calculate_turn_income, unit_cap};
use common::*;

const MAP: &[&str] = &["PPPPPP", "PPPPPP", "PPPPPP"];

fn income(f: &Fixture, p: aok_engine::state::PlayerId) -> (u32, u32) {
    let i = calculate_turn_income(&f.state, data(), p);
    (i.food, i.gold)
}

#[test]
fn civ_bonuses_match_the_section_2_2_examples() {
    let mut f = Fixture::new(MAP);
    // Franks: Farm and Mill 50 → 55, TC 25 → 30 food (gold unchanged), Wonder 100 → 105.
    f.building(BuildingKind::Farm, P0, 0, 0);
    assert_eq!(income(&f, P0), (55, 0));
    f.building(BuildingKind::TownCenter, P0, 1, 0);
    assert_eq!(income(&f, P0), (85, 25));
    // Britons: Mine 150 → 160, TC 25 → 30 gold.
    f.building(BuildingKind::Mine, P1, 0, 2);
    f.building(BuildingKind::TownCenter, P1, 1, 2);
    assert_eq!(income(&f, P1), (25, 190));
    let mut g = Fixture::new(MAP);
    g.building(BuildingKind::Wonder, P0, 1, 1);
    assert_eq!(income(&g, P0), (105, 100));
}

#[test]
fn the_mine_example_from_section_5_8() {
    // "A full-HP Mine with ADV_MINING and +5% gold: 150 → 172 → 180."
    let mut f = Fixture::new(MAP);
    f.building(BuildingKind::Mine, P1, 0, 0);
    f.research(P1, TechId::AdvMining);
    assert_eq!(income(&f, P1), (0, 180));
}

#[test]
fn income_scales_with_hp_and_rounds_up_to_5() {
    let mut f = Fixture::new(MAP);
    f.state.config.civ_specials = false;
    let mine = f.building(BuildingKind::Mine, P0, 0, 0);
    f.b(mine).hp = 50;
    assert_eq!(income(&f, P0), (0, 75));
    f.b(mine).hp = 33; // 150 × 33 / 100 = 49 → 50
    assert_eq!(income(&f, P0), (0, 50));
    f.b(mine).hp = 1; // 1 → 5
    assert_eq!(income(&f, P0), (0, 5));
}

#[test]
fn unfinished_and_inactive_buildings_earn_nothing() {
    let mut f = Fixture::new(MAP);
    let farm = f.building(BuildingKind::Farm, P0, 0, 0);
    f.b(farm).is_complete = false;
    assert_eq!(income(&f, P0), (0, 0));
    f.b(farm).is_complete = true;
    f.b(farm).is_active = false;
    assert_eq!(income(&f, P0), (0, 0));
}

#[test]
fn food_techs_stack_as_points_with_the_civ_bonus() {
    let mut f = Fixture::new(MAP);
    f.building(BuildingKind::Farm, P0, 0, 0);
    f.research(P0, TechId::HorseCollar);
    f.research(P0, TechId::HeavyPlow);
    // 50 + 50 × (10 + 10 + 5) / 100 = 62 → 65.
    assert_eq!(income(&f, P0), (65, 0));
}

#[test]
fn relics_pay_200_each_in_a_working_church_rounded_once() {
    let mut f = Fixture::new(MAP);
    let c1 = f.building(BuildingKind::Church, P1, 0, 0);
    let c2 = f.building(BuildingKind::Church, P1, 1, 0);
    f.b(c1).has_relic = true;
    f.b(c2).has_relic = true;
    f.b(c2).hp = 10; // not scaled by HP, and Briton gold +5% does not apply
    assert_eq!(income(&f, P1), (0, 400));
    f.research(P1, TechId::Illumination);
    assert_eq!(income(&f, P1), (0, 600));
    f.b(c2).is_active = false; // an inactive Church's relic earns nothing (DIVERGENCE §18 #20)
    assert_eq!(income(&f, P1), (0, 300));
}

#[test]
fn the_unit_cap_grows_by_one_per_125_income_above_600() {
    let f = Fixture::new(MAP);
    let cap = |food, gold| {
        unit_cap(
            &f.state,
            &TurnIncome {
                food,
                gold,
                sources: Vec::new(),
            },
        )
    };
    assert_eq!(cap(0, 0), 7);
    assert_eq!(cap(400, 324), 7); // 724
    assert_eq!(cap(400, 325), 8); // 725
    assert_eq!(cap(5000, 5000), 40);
    // 30 in a 4-player game.
    let mut m = map(MAP);
    m.starting_positions.extend(m.starting_positions.clone());
    let cfg = config(&[
        CivId::Franks,
        CivId::Britons,
        CivId::Mongols,
        CivId::Saracens,
    ]);
    let state = aok_engine::state::GameState::new(cfg, &m, data()).unwrap();
    let max = TurnIncome {
        food: 5000,
        gold: 5000,
        sources: Vec::new(),
    };
    assert_eq!(unit_cap(&state, &max), 30);
}
