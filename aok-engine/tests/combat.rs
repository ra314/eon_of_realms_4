//! Battles (REQUIREMENTS.md §9.1, §9.4; ROM Findings T2 claims 1–5). P0 is the active player,
//! so P1 defenders get location DEF and P0 attackers do not. Expected values are worked out in
//! the comments: damage = max(1, atk × hp / (2 × def)).

mod common;

use aok_engine::data::UnitKind;
use aok_engine::data::building::BuildingKind;
use aok_engine::modifier::ModifierSource;
use aok_engine::state::{AttackTarget, UnitId};
use aok_engine::systems::combat::{
    AttackError, BattleResult, Favorability, can_attack, preview_battle, resolve_battle,
};
use common::*;

//        x: 0123456
const MAP: &[&str] = &[
    "PPPPPPP", // y 0
    "PPPPPSP", // y 1: swamp at (5, 1)
    "PPPPPPP", // y 2
];

fn fixture() -> Fixture {
    let mut f = Fixture::new(MAP);
    f.reveal_all();
    f
}

fn fight(f: &Fixture, a: UnitId, d: AttackTarget) -> BattleResult {
    resolve_battle(&f.state, data(), a, d)
}

fn damages(r: &BattleResult) -> Vec<(bool, u32)> {
    r.strikes
        .iter()
        .map(|s| (s.by_defender, s.damage))
        .collect()
}

use AttackTarget::{Building as B, Unit as U};

#[test]
fn the_attacker_strikes_then_the_defender_counters_with_its_reduced_hp() {
    let mut f = fixture();
    let a = f.unit(UnitKind::Militia, P0, 0, 0);
    let d = f.unit(UnitKind::Militia, P1, 1, 0);
    let r = fight(&f, a, U(d));
    // 100 × 100 / 200 = 50; then the counter at 50 HP: 100 × 50 / 200 = 25.
    assert_eq!(damages(&r), [(false, 50), (true, 25)]);
    assert_eq!((r.attacker_new_hp, r.defender_new_hp), (75, 50));
    assert!(r.defender_countered && !r.defender_struck_first);
    assert_eq!((r.damage_to_defender, r.damage_to_attacker), (50, 25));
    assert_eq!(r.breakdown.favorability, Favorability::Favorable);
}

#[test]
fn a_dead_defender_does_not_counter_and_hp_floors_at_zero() {
    let mut f = fixture();
    let k = f.unit(UnitKind::Knights, P0, 0, 0);
    let v = f.unit(UnitKind::Villager, P1, 1, 0);
    let r = fight(&f, k, U(v));
    // Knights vs a Villager on plains: CAV vs INF +33, PLAINS_CHARGE +33 → 332; DEF 50.
    // 332 × 100 / 100 = 332, not clamped to the target's HP.
    assert_eq!(damages(&r), [(false, 332)]);
    assert!(r.defender_killed && !r.defender_countered);
    assert_eq!((r.defender_new_hp, r.damage_to_defender), (0, 100));
}

#[test]
fn a_defender_left_at_exactly_zero_still_counters_for_zero() {
    let mut f = fixture();
    let a = f.unit(UnitKind::Militia, P0, 0, 0);
    let d = f.unit(UnitKind::Militia, P1, 1, 0);
    f.u(d).hp = 50;
    let r = fight(&f, a, U(d));
    assert_eq!(damages(&r), [(false, 50), (true, 0)]);
    assert_eq!((r.attacker_new_hp, r.defender_new_hp), (100, 0));
    assert!(r.defender_killed && r.defender_countered);
}

#[test]
fn buildings_never_counter() {
    let mut f = fixture();
    let a = f.unit(UnitKind::Archers, P0, 0, 0);
    let tc = f.building(BuildingKind::TownCenter, P1, 2, 0);
    let r = fight(&f, a, B(tc));
    // RGD vs building −50: 150 → 75; TC DEF 500: 75 × 100 / 1000 = 7.
    assert_eq!(damages(&r), [(false, 7)]);
    assert_eq!(r.defender_new_hp, 93);
}

#[test]
fn damage_is_at_least_one() {
    let mut f = fixture();
    let v = f.unit(UnitKind::Villager, P0, 0, 0);
    let tc = f.building(BuildingKind::TownCenter, P1, 1, 0);
    f.u(v).hp = 5;
    // 67 × 5 / 1000 = 0 → 1.
    assert_eq!(damages(&fight(&f, v, B(tc))), [(false, 1)]);
}

#[test]
fn rapid_fire_strikes_twice_without_a_counter_and_again_after_one() {
    let mut f = fixture();
    let c = f.unit(UnitKind::ChineseChuKoNu, P0, 0, 0);
    let ram = f.unit(UnitKind::BatteringRams, P1, 2, 0);
    // No counter (NO_COUNTERATTACK): two hits at pre-battle HP. RGD vs SIEGE 0:
    // 150 × 100 / 650 = 23, twice.
    let r = fight(&f, c, U(ram));
    assert_eq!(damages(&r), [(false, 23), (false, 23)]);
    assert_eq!(r.defender_new_hp, 54);
    // Against Militia next to it: hit, counter, then the second hit at the reduced HP.
    let m = f.unit(UnitKind::Militia, P1, 0, 1);
    let r = fight(&f, c, U(m));
    // 150 × 100 / 200 = 75 → Militia 25; counter 100 × 25 / 300 = 8 → 92; 150 × 92 / 200 = 69.
    assert_eq!(damages(&r), [(false, 75), (true, 8), (false, 69)]);
    assert_eq!((r.attacker_new_hp, r.defender_new_hp), (92, 0));
}

#[test]
fn anti_cavalry_strikes_first_and_cancels_nothing_else() {
    let mut f = fixture();
    let k = f.unit(UnitKind::Knights, P0, 0, 0);
    let s = f.unit(UnitKind::Spearmen, P1, 1, 0);
    let r = fight(&f, k, U(s));
    assert!(r.defender_struck_first);
    // Spearmen first: ATK 100 × 1.83 = 183; Knights DEF vs INF: CAV vs INF +33 → 266.
    // 183 × 100 / 532 = 34 → Knights 66. Knights back at 66 HP: ATK +33 +33 → 332;
    // Spearmen DEF 150 × 1.83 = 275: 332 × 66 / 550 = 39 → Spearmen 61.
    assert_eq!(damages(&r), [(true, 34), (false, 39)]);
    assert_eq!((r.attacker_new_hp, r.defender_new_hp), (66, 61));
    assert!(r.breakdown.defender.strikes_first && !r.breakdown.attacker.strikes_first);
}

#[test]
fn first_strike_on_both_sides_means_the_attacker_goes_first() {
    let mut f = fixture();
    let a = f.unit(UnitKind::Mangudai, P0, 0, 0);
    let d = f.unit(UnitKind::Mangudai, P1, 2, 0);
    let r = fight(&f, a, U(d));
    assert!(!r.defender_struck_first);
    assert!(!r.strikes[0].by_defender);
}

#[test]
fn skirmish_strikes_first_only_against_range_one_attackers() {
    let mut f = fixture();
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    let sk = f.unit(UnitKind::Skirmishers, P1, 1, 0);
    assert!(fight(&f, m, U(sk)).defender_struck_first);
    // Archers (range 3) at distance 2: normal order, and the Skirmishers (range 2) counter.
    let a = f.unit(UnitKind::Archers, P0, 1, 2);
    let r = fight(&f, a, U(sk));
    assert!(!r.defender_struck_first && r.defender_countered);
}

#[test]
fn a_defender_out_of_range_cannot_counter() {
    let mut f = fixture();
    let a = f.unit(UnitKind::Archers, P0, 0, 0);
    let m = f.unit(UnitKind::Militia, P1, 3, 0);
    let r = fight(&f, a, U(m));
    assert!(!r.defender_countered);
    assert_eq!(r.strikes.len(), 1);
}

#[test]
fn zeal_heals_15_after_a_battle_against_a_unit_that_could_counter() {
    let mut f = fixture();
    let kt = f.unit(UnitKind::KnightsTemplar, P0, 0, 0);
    let m = f.unit(UnitKind::Militia, P1, 1, 0);
    let r = fight(&f, kt, U(m));
    // KT: CAV vs INF +33, PLAINS_CHARGE +33 → 332 vs DEF 100: 166 → Militia dies, no counter.
    // The attacker heals only if the defender could counter: it could (in range), so +15,
    // but it is already at 100.
    assert_eq!((r.attacker_new_hp, r.attacker_zeal), (100, 0));
    f.u(kt).hp = 50;
    let r = fight(&f, kt, U(m));
    // 332 × 50 / 200 = 83 → Militia 17; counter 100 × 17 / 532 = 3 → KT 47; Zeal → 62.
    assert_eq!(damages(&r), [(false, 83), (true, 3)]);
    assert_eq!((r.attacker_new_hp, r.attacker_zeal), (62, 15));
    // Score for the defender's owner: start − final HP + the KT's Zeal heal = 50 − 62 + 15.
    assert_eq!(r.damage_to_attacker, 3);
    // Against a ram (no counter) there is no heal.
    let ram = f.unit(UnitKind::BatteringRams, P1, 0, 1);
    assert_eq!(fight(&f, kt, U(ram)).attacker_zeal, 0);
    // A Zeal defender heals after every battle it survives.
    let a = f.unit(UnitKind::Archers, P0, 3, 2);
    let kt2 = f.unit(UnitKind::KnightsTemplar, P1, 6, 2);
    let r = fight(&f, a, U(kt2));
    // Archers vs KT: RGD vs CAV 0, 150; KT DEF: CAV vs RGD +33 → 266: 150 × 100 / 532 = 28.
    assert_eq!((r.defender_new_hp, r.defender_zeal), (87, 15));
    assert_eq!(r.damage_to_defender, 28);
}

#[test]
fn frenzy_strikes_as_if_at_full_hp() {
    let mut f = fixture();
    let b = f.unit(UnitKind::VikingBerserkers, P0, 0, 0);
    let m = f.unit(UnitKind::Militia, P1, 1, 0);
    f.u(b).hp = 40;
    let r = fight(&f, b, U(m));
    // 200 × 100 / 200 = 100: as at full HP.
    assert_eq!(
        r.strikes[0],
        aok_engine::systems::combat::Strike {
            by_defender: false,
            striker_hp: 100,
            atk: 200,
            def: 100,
            damage: 100,
        }
    );
}

#[test]
fn every_participant_counts_the_battle_toward_ribbons() {
    let mut f = fixture();
    let a = f.unit(UnitKind::Militia, P0, 0, 0);
    let d = f.unit(UnitKind::Militia, P1, 1, 0);
    f.u(a).battles_entered = 2;
    f.u(d).battles_entered = 1;
    assert_eq!(fight(&f, a, U(d)).ribbons_earned, [a]);
}

#[test]
fn the_breakdown_lists_what_applies() {
    let mut f = fixture();
    let k = f.unit(UnitKind::Knights, P0, 0, 0);
    let m = f.unit(UnitKind::Militia, P1, 1, 0);
    let r = preview_battle(&f.state, data(), k, U(m));
    assert_eq!(r, fight(&f, k, U(m)));
    let mods = &r.breakdown.attacker.atk_modifiers;
    assert!(mods.contains(&ModifierSource::TypeAdvantage { pct: 33 }));
    assert!(
        mods.iter()
            .any(|m| matches!(m, ModifierSource::Ability { pct: 33, .. }))
    );
    assert_eq!(r.breakdown.attacker.effective_atk, 332);
    // The base before the modifiers, so the preview can show the gain.
    let knights = &data().units[&UnitKind::Knights];
    assert_eq!(r.breakdown.attacker.base_atk, knights.attack_stat);
    assert_eq!(r.breakdown.attacker.base_def, knights.defense_stat);
    assert!(r.breakdown.attacker.base_atk < r.breakdown.attacker.effective_atk);
    assert_eq!(r.breakdown.defender.current_hp, 100);
}

#[test]
fn attacks_follow_the_eligibility_rules() {
    let mut f = Fixture::new(MAP);
    let a = f.unit(UnitKind::Archers, P0, 0, 0);
    let far = f.unit(UnitKind::Militia, P1, 4, 0);
    let near = f.unit(UnitKind::Militia, P1, 0, 1);
    // Hidden targets cannot be attacked.
    assert_eq!(
        can_attack(&f.state, data(), a, U(near)),
        Err(AttackError::NotVisible)
    );
    f.reveal_all();
    assert_eq!(can_attack(&f.state, data(), a, U(near)), Ok(()));
    assert_eq!(
        can_attack(&f.state, data(), a, U(far)),
        Err(AttackError::OutOfRange)
    );
    let friend = f.unit(UnitKind::Militia, P0, 1, 0);
    assert_eq!(
        can_attack(&f.state, data(), a, U(friend)),
        Err(AttackError::Friendly)
    );

    f.u(a).has_acted = true;
    assert_eq!(
        can_attack(&f.state, data(), a, U(near)),
        Err(AttackError::AlreadyActed)
    );
    f.u(a).has_acted = false;
    f.u(a).is_newly_trained = true;
    assert_eq!(
        can_attack(&f.state, data(), a, U(near)),
        Err(AttackError::NewlyTrained)
    );

    let xbow = f.unit(UnitKind::Crossbowmen, P0, 2, 2);
    f.u(xbow).has_moved = true;
    assert_eq!(
        can_attack(&f.state, data(), xbow, U(near)),
        Err(AttackError::MovedThisTurn)
    );
    f.u(a).is_newly_trained = false;
    f.u(a).has_moved = true;
    assert_eq!(can_attack(&f.state, data(), a, U(near)), Ok(()));

    let treb = f.unit(UnitKind::Trebuchet, P0, 0, 2);
    assert_eq!(
        can_attack(&f.state, data(), treb, U(near)),
        Err(AttackError::TooClose)
    );
    let scorpion = f.unit(UnitKind::Scorpions, P0, 3, 2);
    let tc = f.building(BuildingKind::TownCenter, P1, 3, 0);
    assert_eq!(
        can_attack(&f.state, data(), scorpion, B(tc)),
        Err(AttackError::UnitsOnly)
    );
    let ram = f.unit(UnitKind::BatteringRams, P0, 3, 1);
    assert_eq!(
        can_attack(&f.state, data(), ram, U(near)),
        Err(AttackError::OutOfRange)
    );
    let m2 = f.unit(UnitKind::Militia, P1, 4, 1);
    assert_eq!(
        can_attack(&f.state, data(), ram, U(m2)),
        Err(AttackError::BuildingsOnly)
    );
    assert_eq!(can_attack(&f.state, data(), ram, B(tc)), Ok(()));
}

#[test]
fn melee_cavalry_cannot_attack_into_terrain_it_cannot_enter_but_still_counters() {
    let mut f = fixture();
    let k = f.unit(UnitKind::Knights, P0, 5, 0);
    let in_swamp = f.unit(UnitKind::Militia, P1, 5, 1);
    assert_eq!(
        can_attack(&f.state, data(), k, U(in_swamp)),
        Err(AttackError::Terrain)
    );
    // Archers can; and the Militia in the swamp can attack the Knights, who counter.
    let a = f.unit(UnitKind::Archers, P0, 5, 2);
    assert_eq!(can_attack(&f.state, data(), a, U(in_swamp)), Ok(()));
    f.state.active_player = P1;
    assert!(fight(&f, in_swamp, U(k)).defender_countered);
}

/// A unit standing on a building shields it: attacks go to the unit, and a BUILDINGS_ONLY ram
/// has nothing it may strike on that tile (§9.1).
#[test]
fn a_unit_on_a_building_is_the_only_target_there() {
    let mut f = fixture();
    let ram = f.unit(UnitKind::BatteringRams, P0, 0, 0);
    let militia = f.unit(UnitKind::Militia, P0, 1, 1);
    let mill = f.building(BuildingKind::Mill, P1, 1, 0);
    let v = f.unit(UnitKind::Villager, P1, 1, 0);
    assert_eq!(
        can_attack(&f.state, data(), ram, B(mill)),
        Err(AttackError::Shielded)
    );
    assert_eq!(
        can_attack(&f.state, data(), ram, U(v)),
        Err(AttackError::BuildingsOnly)
    );
    assert!(aok_engine::query::attack_targets(&f.state, data(), ram).is_empty());
    assert_eq!(
        can_attack(&f.state, data(), militia, B(mill)),
        Err(AttackError::Shielded)
    );
    assert_eq!(
        aok_engine::query::attack_targets(&f.state, data(), militia),
        [U(v)]
    );
    // Once the tile is clear the building is open to both.
    f.state
        .set_unit_tile(aok_engine::data::map::TilePos::new(1, 0), None);
    f.state.units.remove(&v);
    assert_eq!(can_attack(&f.state, data(), ram, B(mill)), Ok(()));
    assert_eq!(can_attack(&f.state, data(), militia, B(mill)), Ok(()));
}
