//! Hero powers, Monks, relics and merging, through `GameSession` (REQUIREMENTS.md §7.9, §8, §10).

mod common;

use aok_engine::command::{Command, CommandError, RelicSource};
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::TilePos;
use aok_engine::data::{Age, UnitKind};
use aok_engine::data::{CivId, TechId};
use aok_engine::events::{AudioEvent, GameEvent};
use aok_engine::modifier::{CostKind, effective_cost};
use aok_engine::prng::PrngState;
use aok_engine::replay::GameSession;
use aok_engine::state::{AttackTarget, UnitId};
use aok_engine::systems::hero::HeroPowerError;
use aok_engine::systems::monk::{MergeError, MonkError, convert_chance};
use common::*;

const MAP: &[&str] = &[
    "PPPPPPPPPP", // y 0
    "PPPPPPPPPP", // y 1
    "PPPPPPPPPP", // y 2
    "PPPPPPPPPP", // y 3
    "PPPPPPPPPP", // y 4
];

fn t(x: u16, y: u16) -> TilePos {
    TilePos::new(x, y)
}

fn fixture(civs: &[CivId]) -> Fixture {
    let mut f = Fixture::with_config(MAP, config(civs));
    f.set_age(P0, Age::Castle);
    f
}

fn session(mut f: Fixture) -> GameSession {
    if !f.state.units.values().any(|u| u.owner == P1) {
        f.unit(UnitKind::Militia, P1, 9, 4);
    }
    f.reveal_all();
    GameSession::new(f.state, None)
}

fn power(s: &mut GameSession, hero: UnitId, index: u8) -> Result<(), CommandError> {
    s.submit(
        data(),
        Command::ActivateHeroPower {
            hero_id: hero,
            power_index: index,
        },
    )
    .map(|_| ())
}

fn hero_err(e: HeroPowerError) -> Result<(), CommandError> {
    Err(CommandError::HeroPower(e))
}

#[test]
fn inspiration_heals_joan_and_her_cardinal_neighbours_and_uses_her_action() {
    let mut f = fixture(&[CivId::Franks, CivId::Britons]);
    let joan = f.unit(UnitKind::JoanOfArc, P0, 4, 2);
    let side = f.unit(UnitKind::Militia, P0, 5, 2);
    let diag = f.unit(UnitKind::Militia, P0, 5, 3);
    let enemy = f.unit(UnitKind::Militia, P1, 3, 2);
    for (id, hp) in [(joan, 50), (side, 90), (diag, 50), (enemy, 50)] {
        f.u(id).hp = hp;
    }
    let mut s = session(f);
    power(&mut s, joan, 0).unwrap();
    let hp = |s: &GameSession, id| s.state.units[&id].hp;
    assert_eq!(
        (hp(&s, joan), hp(&s, side), hp(&s, diag), hp(&s, enemy)),
        (70, 100, 50, 50)
    );
    // One power per turn, and no attack after it.
    assert_eq!(
        power(&mut s, joan, 1),
        hero_err(HeroPowerError::AlreadyActed)
    );
    let attack = Command::Attack {
        attacker_id: joan,
        target: AttackTarget::Unit(enemy),
    };
    assert!(s.submit(data(), attack).is_err());
    assert!(
        s.submit(
            data(),
            Command::MoveUnit {
                unit_id: joan,
                path: vec![t(4, 1)]
            }
        )
        .is_err()
    );
}

#[test]
fn weakened_resolve_needs_an_enemy_around_and_can_kill() {
    let mut f = fixture(&[CivId::Franks, CivId::Britons]);
    let joan = f.unit(UnitKind::JoanOfArc, P0, 4, 2);
    f.unit(UnitKind::Militia, P1, 7, 2);
    let mut s = session(f);
    assert_eq!(
        power(&mut s, joan, 3),
        hero_err(HeroPowerError::ConditionNotMet)
    );

    let mut f = fixture(&[CivId::Franks, CivId::Britons]);
    let joan = f.unit(UnitKind::JoanOfArc, P0, 4, 2);
    let diag = f.unit(UnitKind::Militia, P1, 5, 3);
    let weak = f.unit(UnitKind::Militia, P1, 4, 1);
    f.u(weak).hp = 20;
    f.unit(UnitKind::Militia, P1, 9, 4);
    let mut s = session(f);
    power(&mut s, joan, 3).unwrap();
    assert_eq!(s.state.units[&diag].hp, 75);
    assert!(!s.state.units.contains_key(&weak));
}

#[test]
fn guard_assigns_atk_and_def_to_cardinal_neighbours_until_end_of_turn() {
    let mut f = fixture(&[CivId::Japanese, CivId::Britons]);
    let mino = f.unit(UnitKind::MinamotoYoshitsune, P0, 4, 2);
    f.unit(UnitKind::Militia, P0, 5, 3);
    let mut s = session(f);
    // A diagonal neighbour is not adjacent.
    assert_eq!(
        power(&mut s, mino, 2),
        hero_err(HeroPowerError::ConditionNotMet)
    );
    let mut f = fixture(&[CivId::Japanese, CivId::Britons]);
    let mino = f.unit(UnitKind::MinamotoYoshitsune, P0, 4, 2);
    let side2 = f.unit(UnitKind::Militia, P0, 4, 3);
    f.unit(UnitKind::Militia, P0, 5, 3);
    let mut s = session(f);
    power(&mut s, mino, 2).unwrap();
    let m = s.state.units[&side2].stat_mod.clone().unwrap();
    assert_eq!((m.atk_pct, m.def_pct, m.hero), (33, 33, mino));
    assert!(s.state.units[&mino].stat_mod.is_none());
    s.submit(data(), Command::EndTurn).unwrap();
    assert!(s.state.units[&side2].stat_mod.is_none());
}

#[test]
fn nomadic_travel_lets_a_unit_that_moved_move_again() {
    let mut f = fixture(&[CivId::Mongols, CivId::Britons]);
    let khan = f.unit(UnitKind::GenghisKhan, P0, 4, 2);
    let m = f.unit(UnitKind::Militia, P0, 6, 2);
    let mut s = session(f);
    s.submit(
        data(),
        Command::MoveUnit {
            unit_id: m,
            path: vec![t(5, 2)],
        },
    )
    .unwrap();
    assert_eq!(s.state.units[&m].move_points, 0);
    power(&mut s, khan, 1).unwrap();
    let speed = data().units[&UnitKind::Militia].speed;
    assert_eq!(s.state.units[&m].move_points, u32::from(speed) + 5);
    s.submit(
        data(),
        Command::MoveUnit {
            unit_id: m,
            path: vec![t(5, 1)],
        },
    )
    .unwrap();
}

#[test]
fn recruit_for_the_cause_discounts_purchases_while_richard_stays_on_a_completed_tc() {
    let mut f = fixture(&[CivId::Britons, CivId::Franks]);
    f.building(BuildingKind::TownCenter, P0, 4, 2);
    let richard = f.unit(UnitKind::RichardTheLionheart, P0, 3, 2);
    let mut s = session(f);
    assert_eq!(
        power(&mut s, richard, 2),
        hero_err(HeroPowerError::ConditionNotMet)
    );

    let mut f = fixture(&[CivId::Britons, CivId::Franks]);
    f.building(BuildingKind::TownCenter, P0, 4, 2);
    let barracks = f.building(BuildingKind::Barracks, P0, 4, 1);
    let richard = f.unit(UnitKind::RichardTheLionheart, P0, 4, 2);
    let mut s = session(f);
    let kind = UnitKind::Longswordsmen;
    let militia = CostKind::Train {
        building: BuildingKind::Barracks,
        unit: kind,
    };
    let before = effective_cost(&s.state, data(), P0, &militia);
    power(&mut s, richard, 2).unwrap();
    let after = effective_cost(&s.state, data(), P0, &militia);
    assert_eq!(after.food, before.food - 20);
    assert_eq!(after.gold, before.gold.saturating_sub(20));
    s.submit(
        data(),
        Command::TrainUnit {
            building_id: barracks,
            kind,
        },
    )
    .unwrap();
    assert_eq!(s.state.players[0].food, 1500 - after.food);
    s.submit(data(), Command::EndTurn).unwrap();
    assert!(s.state.players[0].turn_cost_mods.is_empty());
}

#[test]
fn benefactor_pays_100_gold_once() {
    let mut f = fixture(&[CivId::Saracens, CivId::Franks]);
    f.building(BuildingKind::TownCenter, P0, 4, 2);
    let saladin = f.unit(UnitKind::Saladin, P0, 4, 2);
    let mut s = session(f);
    power(&mut s, saladin, 0).unwrap();
    assert_eq!(s.state.players[0].gold, 1600);
}

#[test]
fn heroes_off_means_no_powers() {
    let mut cfg = config(&[CivId::Franks, CivId::Britons]);
    cfg.heroes_enabled = false;
    let mut f = Fixture::with_config(MAP, cfg);
    let joan = f.unit(UnitKind::JoanOfArc, P0, 4, 2);
    let mut s = session(f);
    assert_eq!(
        power(&mut s, joan, 1),
        hero_err(HeroPowerError::HeroesDisabled)
    );
}

#[test]
fn monks_heal_a_damaged_friendly_neighbour_with_tech_bonuses() {
    let mut f = fixture(&[CivId::Franks, CivId::Britons]);
    let monk = f.unit(UnitKind::Monks, P0, 4, 2);
    let a = f.unit(UnitKind::Militia, P0, 5, 2);
    let b = f.unit(UnitKind::Militia, P0, 6, 2);
    f.u(a).hp = 50;
    f.u(b).hp = 50;
    f.u(monk).hp = 50;
    f.research(P0, TechId::Redemption);
    let mut s = session(f);
    let heal = |target| Command::Heal {
        healer_id: monk,
        target_id: target,
    };
    assert_eq!(
        s.submit(data(), heal(monk)),
        Err(CommandError::Monk(MonkError::InvalidTarget))
    );
    assert_eq!(
        s.submit(data(), heal(b)),
        Err(CommandError::Monk(MonkError::OutOfRange))
    );
    let events = s.submit(data(), heal(a)).unwrap();
    assert!(events.contains(&GameEvent::Audio(AudioEvent::MonkHeal { target_id: a })));
    assert_eq!(s.state.units[&a].hp, 73);
    assert_eq!(
        s.submit(data(), heal(a)),
        Err(CommandError::Monk(MonkError::AlreadyActed))
    );
}

#[test]
fn conversion_chance_follows_the_rom_formula() {
    let mut f = fixture(&[CivId::Franks, CivId::Britons]);
    let monk = f.unit(UnitKind::Monks, P0, 4, 2);
    let elite = f.unit(UnitKind::EliteMonks, P0, 0, 0);
    let militia = f.unit(UnitKind::Militia, P1, 5, 2);
    let villager = f.unit(UnitKind::Villager, P1, 6, 2);
    let champion = f.unit(UnitKind::Champions, P1, 0, 2);
    let s = &f.state;
    let c = |m: UnitId, t: UnitId| convert_chance(s, data(), &s.units[&m], &s.units[&t]);
    assert_eq!(c(monk, militia), 20 + 15);
    // Villagers exist in every age, so they count as Imperial.
    assert_eq!(c(monk, villager), 20 - 20);
    // Two tiles apart: no adjacency bonus.
    assert_eq!(c(elite, champion), 40 - 20 - 10);
    f.research(P0, TechId::Fervor);
    f.research(P0, TechId::Printing);
    f.u(monk).carried_relic = true;
    let s = &f.state;
    let c = |m: UnitId, t: UnitId| convert_chance(s, data(), &s.units[&m], &s.units[&t]);
    assert_eq!(c(monk, militia), 24 + 15 + 15);
    assert_eq!(c(elite, champion), 48 - 20 - 10);
}

#[test]
fn conversion_rolls_the_game_prng_and_transfers_the_unit() {
    let (mut won, mut lost) = (false, false);
    for seed in 0..40 {
        let mut f = fixture(&[CivId::Franks, CivId::Britons]);
        let monk = f.unit(UnitKind::Monks, P0, 4, 2);
        let target = f.unit(UnitKind::Militia, P1, 4, 4);
        f.u(target).carried_relic = true;
        f.unit(UnitKind::Militia, P1, 9, 4);
        let mut s = session(f);
        s.state.prng = PrngState::from_seed(seed);
        let mut expected = s.state.prng;
        let success = (expected.pick_one(100) as i32) < 20;
        let events = s
            .submit(
                data(),
                Command::Convert {
                    monk_id: monk,
                    target_id: target,
                },
            )
            .unwrap();
        assert!(events.contains(&GameEvent::Audio(AudioEvent::MonkConvert {
            target_id: target,
            success,
        })));
        assert_eq!(s.state.prng, expected);
        assert!(s.state.units[&monk].has_acted);
        let u = &s.state.units[&target];
        if success {
            won = true;
            assert!(u.owner == P0 && u.has_acted && u.carried_relic);
        } else {
            lost = true;
            assert_eq!(u.owner, P1);
        }
    }
    assert!(won && lost);
}

#[test]
fn heroes_and_out_of_range_units_cannot_be_converted() {
    let mut f = fixture(&[CivId::Franks, CivId::Britons]);
    let monk = f.unit(UnitKind::Monks, P0, 4, 2);
    let richard = f.unit(UnitKind::RichardTheLionheart, P1, 5, 2);
    let far = f.unit(UnitKind::Militia, P1, 7, 2);
    let mut s = session(f);
    let convert = |t| Command::Convert {
        monk_id: monk,
        target_id: t,
    };
    assert_eq!(
        s.submit(data(), convert(richard)),
        Err(CommandError::Monk(MonkError::InvalidTarget))
    );
    assert_eq!(
        s.submit(data(), convert(far)),
        Err(CommandError::Monk(MonkError::OutOfRange))
    );
}

#[test]
fn monks_carry_relics_between_tiles_and_churches() {
    let mut f = fixture(&[CivId::Franks, CivId::Britons]);
    let church = f.building(BuildingKind::Church, P0, 5, 2);
    let monk = f.unit(UnitKind::Monks, P0, 4, 2);
    f.state.map.relics.insert(t(4, 2));
    let mut s = session(f);
    let capture = Command::CaptureRelic {
        monk_id: monk,
        from: RelicSource::Tile,
    };
    s.submit(data(), capture.clone()).unwrap();
    assert!(s.state.units[&monk].carried_relic && s.state.map.relics.is_empty());
    next_turn(&mut s);
    let donate = Command::DonateRelic {
        monk_id: monk,
        church_id: church,
    };
    assert_eq!(
        s.submit(data(), donate.clone()),
        Err(CommandError::Monk(MonkError::InvalidChurch))
    );
    s.submit(
        data(),
        Command::MoveUnit {
            unit_id: monk,
            path: vec![t(5, 2)],
        },
    )
    .unwrap();
    s.submit(data(), donate).unwrap();
    assert!(s.state.buildings[&church].has_relic && !s.state.units[&monk].carried_relic);
    next_turn(&mut s);
    s.submit(
        data(),
        Command::CaptureRelic {
            monk_id: monk,
            from: RelicSource::Church(church),
        },
    )
    .unwrap();
    assert!(!s.state.buildings[&church].has_relic && s.state.units[&monk].carried_relic);
}

fn next_turn(s: &mut GameSession) {
    s.submit(data(), Command::EndTurn).unwrap();
    s.submit(data(), Command::EndTurn).unwrap();
}

#[test]
fn merging_sums_hp_and_weights_battles() {
    let mut f = fixture(&[CivId::Franks, CivId::Britons]);
    let a = f.unit(UnitKind::Militia, P0, 4, 2);
    let b = f.unit(UnitKind::Militia, P0, 5, 2);
    let full = f.unit(UnitKind::Militia, P0, 4, 3);
    let other = f.unit(UnitKind::Spearmen, P0, 3, 2);
    f.u(a).hp = 60;
    f.u(a).battles_entered = 4;
    f.u(b).hp = 30;
    f.u(b).battles_entered = 1;
    f.u(other).hp = 30;
    let mut s = session(f);
    let merge = |i, t| Command::MergeUnit {
        initiator_id: i,
        target_id: t,
    };
    assert_eq!(
        s.submit(data(), merge(a, full)),
        Err(CommandError::Merge(MergeError::FullHp))
    );
    assert_eq!(
        s.submit(data(), merge(a, other)),
        Err(CommandError::Merge(MergeError::Mismatch))
    );
    s.submit(data(), merge(a, b)).unwrap();
    assert!(!s.state.units.contains_key(&a) && !s.state.map.units.contains_key(&t(4, 2)));
    let u = &s.state.units[&b];
    // floor((4 × 60 + 1 × 30) / 90) = 3.
    assert_eq!((u.hp, u.battles_entered, u.has_acted), (90, 3, true));
}

#[test]
fn a_hero_power_kill_can_eliminate_and_end_the_match() {
    let mut f = fixture(&[CivId::Franks, CivId::Britons]);
    let joan = f.unit(UnitKind::JoanOfArc, P0, 4, 2);
    let last = f.unit(UnitKind::Militia, P1, 4, 1);
    f.u(last).hp = 25;
    f.reveal_all();
    let mut s = GameSession::new(f.state, None);
    power(&mut s, joan, 3).unwrap();
    assert!(!s.state.units.contains_key(&last));
    assert_eq!(s.state.players[1].defeated_round, Some(1));
    assert_eq!(s.state.outcome.as_ref().unwrap().winner, P0);
}
