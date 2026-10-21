//! The modifier stack: effective ATK, DEF, range and costs (REQUIREMENTS.md §6.4, §7.4, §9).
//! Expected values are worked out by hand from the rules in the comments.

mod common;

use aok_engine::data::CivId;
use aok_engine::data::building::BuildingKind;
use aok_engine::data::tech::MatchupTarget;
use aok_engine::data::{Age, ResourceCost, TechId, UnitKind};
use aok_engine::modifier::{
    CostKind, apply_pct, effective_atk, effective_cost, effective_def, effective_range, repair_cost,
};
use aok_engine::state::{AttackTarget, CostClass, PlayerId, StatMod, TurnCostMod, UnitId};
use common::*;

//        x: 0123456
const MAP: &[&str] = &[
    "PPPPPPP", // y 0
    "PDFHSWP", // y 1: desert, forest, hills, swamp, desert road
    "PPPPPPP", // y 2
];

fn atk(f: &Fixture, s: UnitId, t: AttackTarget) -> u32 {
    effective_atk(&f.state, data(), s, Some(t), false)
}

fn counter_atk(f: &Fixture, s: UnitId, t: AttackTarget) -> u32 {
    effective_atk(&f.state, data(), s, Some(t), true)
}

fn def(f: &Fixture, d: AttackTarget, s: UnitId) -> u32 {
    effective_def(&f.state, data(), d, Some(s))
}

use AttackTarget::{Building as B, Unit as U};

#[test]
fn apply_pct_reproduces_the_original_float32_rounding() {
    // REQUIREMENTS.md §9.3 and ROM Findings T1 claim 3.
    assert_eq!(apply_pct(25, 6), 26);
    assert_eq!(apply_pct(50, 5), 52);
    assert_eq!(apply_pct(150, 15), 173);
    assert_eq!(apply_pct(200, -100), 0);
    assert_eq!(apply_pct(200, -150), 0);
    // "A brute-force over base 0..1000 (step 5) and pct −100..300 found 312 mismatches" with
    // integer rounding.
    let mismatches = (0..=1000)
        .step_by(5)
        .flat_map(|b| (-100..=300).map(move |p| (b, p)))
        .filter(|&(b, p)| {
            i64::from(apply_pct(b, p)) != (i64::from(b) * (100 + i64::from(p)) + 50) / 100
        })
        .count();
    assert_eq!(mismatches, 312);
}

#[test]
fn plains_charge_hits_a_unit_on_plains_on_the_attack_only() {
    let mut f = Fixture::new(MAP);
    let k = f.unit(UnitKind::Knights, P0, 0, 0);
    let m = f.unit(UnitKind::Militia, P1, 1, 0);
    // CAV vs INF +33, PLAINS_CHARGE +33: 200 × 1.66.
    assert_eq!(atk(&f, k, U(m)), 332);
    // A counter gets no charge.
    assert_eq!(counter_atk(&f, k, U(m)), 266);
    // Militia DEF vs a CAV striker: INF vs CAV 0, plains 0.
    assert_eq!(def(&f, U(m), k), 100);
    // No charge against a unit with the same charge.
    let lc = f.unit(UnitKind::LightCavalry, P1, 0, 2);
    assert_eq!(atk(&f, k, U(lc)), 200);
}

#[test]
fn desert_charge_needs_desert_or_desert_road_under_the_target() {
    let mut f = Fixture::new(MAP);
    let c = f.unit(UnitKind::Camels, P0, 0, 0);
    let on_desert = f.unit(UnitKind::Militia, P1, 1, 1);
    let on_road = f.unit(UnitKind::Militia, P1, 5, 1);
    let on_plains = f.unit(UnitKind::Militia, P1, 1, 0);
    assert_eq!(atk(&f, c, U(on_desert)), 332);
    assert_eq!(atk(&f, c, U(on_road)), 332);
    assert_eq!(atk(&f, c, U(on_plains)), 266);
}

#[test]
fn anti_cavalry_and_scares_horses_work_both_ways() {
    let mut f = Fixture::new(MAP);
    let k = f.unit(UnitKind::Knights, P0, 0, 0);
    let spear = f.unit(UnitKind::Spearmen, P1, 1, 0);
    let camel = f.unit(UnitKind::Camels, P1, 0, 2);
    // Spearmen: +83 DEF vs CAV and +83 ATK on the counter.
    assert_eq!(def(&f, U(spear), k), 275); // 150 × 1.83 = 274.5 → 275
    assert_eq!(counter_atk(&f, spear, U(k)), 183);
    // Camels vs Knights (PLAINS_CHARGE): +33 ATK and +33 DEF.
    assert_eq!(counter_atk(&f, camel, U(k)), 266);
    assert_eq!(def(&f, U(camel), k), 266);
}

#[test]
fn causes_fear_lowers_the_opponents_atk_and_def() {
    let mut f = Fixture::new(MAP);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    let e = f.unit(UnitKind::PersianWarElephants, P1, 1, 0);
    // Militia striking a Fear unit: −25 ATK (INF vs CAV 0).
    assert_eq!(atk(&f, m, U(e)), 75);
    // Militia defending against it: −25 DEF.
    assert_eq!(def(&f, U(m), e), 75);
    // The elephant's own DEF vs Militia: CAV vs INF +33.
    assert_eq!(def(&f, U(e), m), 333); // 250 × 1.33 = 332.5 → 333
}

#[test]
fn building_targets_use_the_building_column_and_vs_building_techs() {
    let mut f = Fixture::new(MAP);
    let a = f.unit(UnitKind::Archers, P0, 0, 0);
    let ms = f.unit(UnitKind::MenAtArms, P0, 0, 2);
    let tc = f.building(BuildingKind::TownCenter, P1, 3, 0);
    assert_eq!(atk(&f, a, B(tc)), 75); // RGD vs building −50
    assert_eq!(atk(&f, ms, B(tc)), 200); // INF vs building +33: 150 × 1.33 = 199.5 → 200
    f.research(P0, TechId::FlamingArrows);
    f.research(P0, TechId::Sappers);
    assert_eq!(atk(&f, a, B(tc)), 150); // −50 + 50
    assert_eq!(atk(&f, ms, B(tc)), 225); // +33 + 17
    // Vs-building techs do nothing against units.
    let m = f.unit(UnitKind::Militia, P1, 1, 0);
    assert_eq!(atk(&f, a, U(m)), 150);
}

#[test]
fn a_non_combat_striker_faces_no_def_bonus_at_all() {
    let mut f = Fixture::new(MAP);
    let v = f.unit(UnitKind::Villager, P0, 2, 0);
    let k = f.unit(UnitKind::Knights, P0, 4, 0);
    let m = f.unit(UnitKind::Militia, P1, 3, 1); // on hills (+20), owner not active
    f.u(m).battles_entered = 3;
    assert_eq!(def(&f, U(m), v), 100);
    assert_eq!(def(&f, U(m), k), 135); // hills 20 + one ribbon 15
}

#[test]
fn location_def_applies_only_off_turn_and_a_working_building_replaces_terrain() {
    let mut f = Fixture::new(MAP);
    let k = f.unit(UnitKind::Knights, P1, 4, 1);
    let m = f.unit(UnitKind::Militia, P0, 3, 1); // hills
    // P0 is the active player: its countered unit gets no location DEF.
    assert_eq!(def(&f, U(m), k), 100);
    f.state.active_player = P1;
    assert_eq!(def(&f, U(m), k), 120);
    // A Farm (10%) on the tile replaces the hills' 20%, whoever owns it.
    let farm = f.building(BuildingKind::Farm, P1, 3, 1);
    assert_eq!(def(&f, U(m), k), 110);
    // An inactive or unfinished building leaves the terrain in place.
    f.b(farm).is_active = false;
    assert_eq!(def(&f, U(m), k), 120);
    f.b(farm).is_active = true;
    f.b(farm).is_complete = false;
    assert_eq!(def(&f, U(m), k), 120);
}

#[test]
fn towers_add_25_each_to_buildings_of_their_town_complex() {
    let mut f = Fixture::new(MAP);
    let k = f.unit(UnitKind::Knights, P1, 6, 2);
    // TC at (2, 1); Barracks north of it; Towers on the TC's diagonals beside the Barracks.
    f.building(BuildingKind::TownCenter, P0, 2, 1);
    let barracks = f.building(BuildingKind::Barracks, P0, 2, 0);
    let t1 = f.building(BuildingKind::Tower, P0, 1, 0);
    f.building(BuildingKind::Tower, P1, 3, 0); // any owner
    f.building(BuildingKind::Tower, P0, 1, 2); // not next to the Barracks
    assert_eq!(def(&f, B(barracks), k), 450);
    f.b(t1).is_active = false;
    assert_eq!(def(&f, B(barracks), k), 375);
    // Buildings get no type, location or veteran DEF.
    f.research(P0, TechId::Masonry);
    assert_eq!(def(&f, B(barracks), k), 390);
}

#[test]
fn towers_do_nothing_for_buildings_outside_the_complex() {
    // DIVERGENCE §18 #25: the original gives the bonus to any adjacent building.
    let mut f = Fixture::new(MAP);
    let k = f.unit(UnitKind::Knights, P1, 0, 0);
    f.building(BuildingKind::TownCenter, P0, 2, 1);
    f.building(BuildingKind::Tower, P0, 3, 2);
    let mine = f.building(BuildingKind::Mine, P0, 4, 2); // next to the Tower, outside the 3×3
    assert_eq!(def(&f, B(mine), k), 300);
    // Without a live Town Center there is no complex.
    let mut g = Fixture::new(MAP);
    let k = g.unit(UnitKind::Knights, P1, 0, 0);
    let barracks = g.building(BuildingKind::Barracks, P0, 2, 0);
    g.building(BuildingKind::Tower, P0, 1, 0);
    assert_eq!(def(&g, B(barracks), k), 300);
}

#[test]
fn ribbons_add_15_per_ribbon_up_to_3() {
    let mut f = Fixture::new(MAP);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    let s = f.unit(UnitKind::Samurai, P0, 0, 2);
    let target = f.unit(UnitKind::Villager, P1, 6, 0);
    for (battles, want) in [(2, 100), (3, 115), (6, 130), (9, 145), (30, 145)] {
        f.u(m).battles_entered = battles;
        assert_eq!(atk(&f, m, U(target)), want, "{battles} battles");
    }
    // SEASONED_VETERAN: a ribbon per 2 battles.
    f.u(s).battles_entered = 4;
    assert_eq!(atk(&f, s, U(target)), 325); // 250 × 1.30
}

#[test]
fn hero_power_modifiers_count_only_when_positive_and_vs_matches() {
    let mut f = Fixture::new(MAP);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    let target = f.unit(UnitKind::Villager, P1, 1, 0);
    let tc = f.building(BuildingKind::TownCenter, P1, 4, 0);
    let mod_ = |atk_pct, def_pct, vs| StatMod {
        atk_pct,
        def_pct,
        move_delta: 0,
        range_delta: 0,
        vs,
        hero: m,
        power_index: 0,
    };
    f.u(m).stat_mod = Some(mod_(25, -25, None));
    assert_eq!(atk(&f, m, U(target)), 125);
    let k = f.unit(UnitKind::Knights, P1, 0, 2);
    assert_eq!(def(&f, U(m), k), 100); // −25 DEF ignored
    f.u(m).stat_mod = Some(mod_(33, 0, Some(MatchupTarget::AnyBuilding)));
    assert_eq!(atk(&f, m, U(target)), 100);
    assert_eq!(atk(&f, m, B(tc)), 166); // +33 type +33 power
}

#[test]
fn age_scoped_techs_apply_only_in_their_age() {
    let mut f = Fixture::new(MAP);
    let m = f.unit(UnitKind::MenAtArms, P1, 1, 0);
    let k = f.unit(UnitKind::Knights, P0, 0, 0);
    f.research(P1, TechId::ScaleMail); // Age 2 Infantry +25% DEF
    f.set_age(P1, Age::Feudal);
    assert_eq!(def(&f, U(m), k), 188); // 150 × 1.25 = 187.5 → 188
    f.set_age(P1, Age::Castle);
    assert_eq!(def(&f, U(m), k), 150);
    // Category techs hit Villagers too (REQUIREMENTS.md §19 #16): Villagers fight as INF.
    let v = f.unit(UnitKind::Villager, P1, 0, 2);
    f.research(P1, TechId::ChainMail);
    assert_eq!(def(&f, U(v), k), 63); // 50 × 1.25 = 62.5 → 63
    f.research(P1, TechId::Loom);
    assert_eq!(def(&f, U(v), k), 88); // +25 +50: 50 × 1.75 = 87.5 → 88
}

#[test]
fn heroes_use_their_owners_age_stats() {
    let mut f = Fixture::new(MAP);
    let joan = f.unit(UnitKind::JoanOfArc, P0, 0, 0);
    assert_eq!(effective_atk(&f.state, data(), joan, None, false), 200);
    f.set_age(P0, Age::Castle);
    assert_eq!(effective_atk(&f.state, data(), joan, None, false), 300);
    assert_eq!(effective_def(&f.state, data(), U(joan), None), 450);
}

#[test]
fn volley_needs_50_hp_before_the_battle() {
    let mut f = Fixture::new(MAP);
    let lb = f.unit(UnitKind::Longbowmen, P0, 0, 0);
    let v = f.unit(UnitKind::Villager, P1, 3, 0);
    f.u(lb).hp = 50;
    assert_eq!(atk(&f, lb, U(v)), 299); // 225 × 1.33 = 299.25
    f.u(lb).hp = 49;
    assert_eq!(atk(&f, lb, U(v)), 225);
}

#[test]
fn woodsman_tests_the_defending_units_tile() {
    let mut f = Fixture::new(MAP);
    let axe = f.unit(UnitKind::ThrowingAxemen, P0, 1, 0); // on plains, active player
    let m = f.unit(UnitKind::Militia, P1, 2, 1); // in forest
    // Attacking a unit in forest: +33 ATK wherever the Axeman stands.
    assert_eq!(atk(&f, axe, U(m)), 299); // 225 × 1.33 = 299.25
    // The active player's Axeman is countered: its DEF tests the opponent's tile.
    assert_eq!(def(&f, U(axe), m), 333); // 250 × 1.33 = 332.5 → 333
    // An Axeman defending in forest: +33 ATK on its counter and +33 DEF, plus forest 20.
    let mut g = Fixture::new(MAP);
    let axe = g.unit(UnitKind::ThrowingAxemen, P1, 2, 1);
    let m = g.unit(UnitKind::Militia, P0, 1, 1);
    assert_eq!(counter_atk(&g, axe, U(m)), 299);
    assert_eq!(def(&g, U(axe), m), 383); // 250 × 1.53 = 382.5 → 383
}

#[test]
fn garrison_bonus_is_opt_in() {
    let mut cfg = config(&[CivId::Franks, CivId::Britons]);
    let mut f = Fixture::new(MAP);
    let a = f.unit(UnitKind::Archers, P0, 2, 0);
    let v = f.unit(UnitKind::Villager, P1, 4, 0);
    f.building(BuildingKind::Tower, P0, 2, 0);
    assert_eq!(atk(&f, a, U(v)), 150);
    assert_eq!(effective_range(&f.state, data(), a), 3);
    cfg.garrison_bonus = true;
    f.state.config = cfg;
    assert_eq!(atk(&f, a, U(v)), 188); // +25: 187.5 → 188
    assert_eq!(effective_range(&f.state, data(), a), 4);
}

#[test]
fn range_uses_terrain_only_for_ranged_units() {
    let mut f = Fixture::new(MAP);
    let a = f.unit(UnitKind::Archers, P0, 3, 1); // hills +1
    let k = f.unit(UnitKind::Knights, P0, 2, 1); // forest −1, melee
    let s = f.unit(UnitKind::Skirmishers, P0, 4, 1); // swamp −1
    assert_eq!(effective_range(&f.state, data(), a), 4);
    assert_eq!(effective_range(&f.state, data(), k), 1);
    assert_eq!(effective_range(&f.state, data(), s), 1);
}

#[test]
fn omens_change_atk_and_def() {
    let mut f = Fixture::new(MAP);
    let m = f.unit(UnitKind::Militia, P1, 1, 0);
    let k = f.unit(UnitKind::Knights, P0, 0, 0);
    f.state.players[1].omen_pct = 5;
    assert_eq!(counter_atk(&f, m, U(k)), 105);
    assert_eq!(def(&f, U(m), k), 105);
    f.state.players[1].omen_pct = -5;
    assert_eq!(def(&f, U(m), k), 95);
}

fn train(f: &Fixture, p: PlayerId, building: BuildingKind, unit: UnitKind) -> ResourceCost {
    effective_cost(&f.state, data(), p, &CostKind::Train { building, unit })
}

fn rc(food: u32, gold: u32) -> ResourceCost {
    ResourceCost { food, gold }
}

#[test]
fn unit_costs_add_civ_deltas_tech_reductions_and_the_market_surcharge() {
    let mut f = Fixture::new(MAP); // P0 Franks
    assert_eq!(
        train(&f, P0, BuildingKind::Stable, UnitKind::Knights),
        rc(180, 35)
    );
    f.research(P0, TechId::Husbandry);
    assert_eq!(
        train(&f, P0, BuildingKind::Stable, UnitKind::Knights),
        rc(165, 20)
    );
    assert_eq!(
        train(&f, P0, BuildingKind::Market, UnitKind::Knights),
        rc(165, 70)
    );
    f.research(P0, TechId::Merchants);
    assert_eq!(
        train(&f, P0, BuildingKind::Market, UnitKind::Knights),
        rc(165, 45)
    );
    // Upcharge.
    assert_eq!(
        train(&f, P0, BuildingKind::Stable, UnitKind::Camels),
        rc(205, 55)
    );
    // Civ specials off: no civ deltas.
    f.state.config.civ_specials = false;
    assert_eq!(
        train(&f, P0, BuildingKind::Stable, UnitKind::Knights),
        rc(175, 30)
    );
}

#[test]
fn hero_power_discounts_need_the_hero_on_a_town_center_and_clamp_at_zero() {
    let mut f = Fixture::new(MAP); // P1 Britons
    f.research(P1, TechId::Husbandry);
    let richard = f.unit(UnitKind::RichardTheLionheart, P1, 3, 0);
    f.state.players[1].turn_cost_mods.push(TurnCostMod {
        applies_to: CostClass::Purchase,
        food: -20,
        gold: -20,
        hero: richard,
    });
    // Off a Town Center the discount does not apply.
    assert_eq!(
        train(&f, P1, BuildingKind::Stable, UnitKind::ScoutCavalry),
        rc(105, 15)
    );
    // On an own TC: 120 − 15 − 20 = 85 food, 30 − 15 − 20 = −5 gold → 0 (DIVERGENCE §18 #24).
    let tc = f.building(BuildingKind::TownCenter, P1, 3, 0);
    assert_eq!(
        train(&f, P1, BuildingKind::Stable, UnitKind::ScoutCavalry),
        rc(85, 0)
    );
    // Buildings too (Britons: Archery Range −50); research is untouched.
    let range = effective_cost(
        &f.state,
        data(),
        P1,
        &CostKind::Build(BuildingKind::ArcheryRange),
    );
    assert_eq!(range, rc(290, 170));
    assert_eq!(
        effective_cost(&f.state, data(), P1, &CostKind::Research(TechId::Loom)),
        rc(50, 150)
    );
    // An unfinished TC does not count, nor does someone else's.
    f.b(tc).is_complete = false;
    assert_eq!(
        train(&f, P1, BuildingKind::Stable, UnitKind::ScoutCavalry),
        rc(105, 15)
    );
    f.b(tc).is_complete = true;
    f.b(tc).owner = P0;
    assert_eq!(
        train(&f, P1, BuildingKind::Stable, UnitKind::ScoutCavalry),
        rc(105, 15)
    );
}

#[test]
fn research_costs_take_the_mongol_discount_and_patron_and_clamp() {
    let mut f = Fixture::with_config(MAP, config(&[CivId::Mongols, CivId::Franks]));
    let loom = CostKind::Research(TechId::Loom);
    assert_eq!(effective_cost(&f.state, data(), P0, &loom), rc(35, 135));
    let genghis = f.unit(UnitKind::GenghisKhan, P0, 0, 0);
    f.building(BuildingKind::TownCenter, P0, 0, 0);
    f.state.players[0].turn_cost_mods.push(TurnCostMod {
        applies_to: CostClass::Research,
        food: -50,
        gold: -50,
        hero: genghis,
    });
    assert_eq!(effective_cost(&f.state, data(), P0, &loom), rc(0, 85));
    // Unit purchases ignore a research discount.
    assert_eq!(
        train(&f, P0, BuildingKind::TownCenter, UnitKind::Villager),
        rc(100, 100)
    );
}

#[test]
fn building_costs_take_civ_deltas_and_the_cost_techs() {
    let mut f = Fixture::new(MAP);
    let build = |f: &Fixture, b| effective_cost(&f.state, data(), P0, &CostKind::Build(b));
    assert_eq!(build(&f, BuildingKind::Stable), rc(310, 190)); // DIVERGENCE §18 #23
    assert_eq!(build(&f, BuildingKind::Castle), rc(800, 500));
    f.research(P0, TechId::Wheelbarrow);
    f.research(P0, TechId::HandCart);
    assert_eq!(build(&f, BuildingKind::TownCenter), rc(480, 320));
    assert_eq!(build(&f, BuildingKind::Farm), rc(70, 50));
}

#[test]
fn hero_respawn_costs_follow_the_age_and_category_techs() {
    let mut f = Fixture::new(MAP);
    f.set_age(P0, Age::Castle);
    assert_eq!(
        train(&f, P0, BuildingKind::Church, UnitKind::JoanOfArc),
        rc(750, 750)
    );
    f.research(P0, TechId::Conscription);
    assert_eq!(
        train(&f, P0, BuildingKind::Church, UnitKind::JoanOfArc),
        rc(735, 735)
    );
    f.set_age(P0, Age::Imperial);
    assert_eq!(
        train(&f, P0, BuildingKind::Church, UnitKind::JoanOfArc),
        rc(985, 985)
    );
}

#[test]
fn repairs_cost_the_missing_share_of_the_build_price_rounded_down() {
    let mut f = Fixture::with_config(MAP, config(&[CivId::Mongols, CivId::Franks]));
    let tc = f.building(BuildingKind::TownCenter, P0, 0, 0);
    f.b(tc).hp = 50;
    assert_eq!(repair_cost(&f.state, data(), P0, tc), rc(300, 200));
    f.b(tc).hp = 33;
    assert_eq!(repair_cost(&f.state, data(), P0, tc), rc(402, 268));
    f.b(tc).hp = 100;
    assert_eq!(repair_cost(&f.state, data(), P0, tc), rc(0, 0));
}
