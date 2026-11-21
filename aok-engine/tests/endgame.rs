//! Score, Ruins, random events, the Wonder timer and the time limit (REQUIREMENTS.md §12, §13).

mod common;

use aok_engine::command::Command;
use aok_engine::data::CivId;
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::TilePos;
use aok_engine::data::random::RandomEventKind;
use aok_engine::data::{Age, TechId, UnitKind};
use aok_engine::events::{GameEvent, MessageKind, RuinOutcome};
use aok_engine::mutation::random::roll_random_event;
use aok_engine::prng::PrngState;
use aok_engine::replay::GameSession;
use aok_engine::state::{
    GameState, MatchMode, Score, ScoreRecord, VictoryCondition, VisibilityState, WonderTimer,
};
use aok_engine::systems::score::compute_score;
use common::*;
use std::collections::HashSet;

const MAP: &[&str] = &[
    "PPPPPPPPPP", // y 0
    "PPPPPPPPPP", // y 1
    "PPPPPPPPPP", // y 2
    "PPPPPPPPPP", // y 3
];

fn t(x: u16, y: u16) -> TilePos {
    TilePos::new(x, y)
}

#[test]
fn the_requirements_score_example() {
    let mut f = Fixture::new(MAP);
    // 10 units, 4 of them Villagers; 1 Market (no military score).
    for i in 0..10 {
        let kind = if i < 4 {
            UnitKind::Villager
        } else {
            UnitKind::Militia
        };
        f.unit(kind, P0, i, 3);
    }
    for (kind, x) in [
        (BuildingKind::Barracks, 0),
        (BuildingKind::Stable, 1),
        (BuildingKind::Castle, 4),
        (BuildingKind::Market, 8),
    ] {
        f.building(kind, P0, x, 0);
    }
    // 4 researched military techs + the civ tech = 5; 3 economic techs; 8 in all.
    let (eco, mil): (Vec<_>, Vec<_>) = data().techs.values().partition(|t| t.economy);
    for t in eco.iter().take(3).chain(mil.iter().take(4)) {
        f.research(P0, t.id);
    }
    let p = &mut f.state.players[0];
    p.damage_to_units = 300;
    p.turn_income = 400;
    (p.food, p.gold) = (600, 400);
    p.ruins_explored = 2;
    let vis = f.state.visibility.values_mut().next().unwrap();
    let half = vis.tiles.len() / 2;
    for (i, v) in vis.tiles.iter_mut().enumerate() {
        *v = if i < half {
            VisibilityState::FogOfWar
        } else {
            VisibilityState::Blackmap
        };
    }
    let s = compute_score(&f.state, data(), P0);
    assert_eq!(
        s,
        Score {
            military: 1584,
            economy: 1835,
            research: 1356,
            exploration: 4380,
            total: 2288
        }
    );
}

#[test]
fn end_turn_records_the_score() {
    let mut f = Fixture::new(MAP);
    f.unit(UnitKind::Villager, P0, 0, 0);
    f.unit(UnitKind::Villager, P0, 1, 0);
    f.unit(UnitKind::Militia, P1, 9, 3);
    let mut s = GameSession::new(f.state, None);
    s.submit(data(), Command::EndTurn).unwrap();
    let p = &s.state.players[0];
    assert_eq!(
        p.score_history,
        vec![ScoreRecord {
            round: 1,
            score: p.score
        }]
    );
    assert!(p.score.total > 0);
}

/// Economy counts the Villagers and Markets the player has now: losing them lowers it
/// (DIVERGENCE §18 #31; the original kept the highest counts reached).
#[test]
fn economy_counts_live_villagers_and_markets() {
    let mut f = Fixture::new(MAP);
    let v = f.unit(UnitKind::Villager, P0, 0, 3);
    f.unit(UnitKind::Villager, P0, 1, 3);
    let m = f.building(BuildingKind::Market, P0, 4, 0);
    let before = compute_score(&f.state, data(), P0).economy;
    f.state.units.remove(&v);
    f.state.map.units.remove(&t(0, 3));
    let one_villager = compute_score(&f.state, data(), P0).economy;
    assert_eq!(before - one_villager, 183);
    f.state.buildings.remove(&m);
    assert_eq!(
        one_villager - compute_score(&f.state, data(), P0).economy,
        320
    );
}

/// Moves a Militia onto a Ruin with the given seed; returns the session and the outcome.
fn explore(seed: u64, setup: impl Fn(&mut Fixture)) -> (GameSession, RuinOutcome) {
    let mut f = Fixture::new(MAP);
    let m = f.unit(UnitKind::Militia, P0, 4, 1);
    f.unit(UnitKind::Militia, P1, 9, 3);
    f.state.map.ruins.insert(t(4, 2));
    f.reveal_all();
    setup(&mut f);
    let mut s = GameSession::new(f.state, None);
    s.state.prng = PrngState::from_seed(seed);
    let events = s
        .submit(
            data(),
            Command::MoveUnit {
                unit_id: m,
                path: vec![t(4, 2)],
            },
        )
        .unwrap();
    let outcome = events
        .iter()
        .find_map(|e| match e {
            GameEvent::Message(m) => match &m.kind {
                MessageKind::RuinExplored { outcome } => Some(outcome.clone()),
                _ => None,
            },
            _ => None,
        })
        .expect("the ruin was explored");
    (s, outcome)
}

#[test]
fn ruins_give_each_outcome_once_and_are_used_up() {
    let mut seen = HashSet::new();
    for seed in 0..200 {
        let (s, outcome) = explore(seed, |_| {});
        assert!(s.state.map.ruins.is_empty());
        let p = &s.state.players[0];
        assert_eq!(p.ruins_explored, 1);
        let militia_left = s.state.units.values().filter(|u| u.owner == P0).count();
        match &outcome {
            RuinOutcome::StoredFood => assert_eq!(p.food, 1700),
            RuinOutcome::HiddenGold => assert_eq!(p.gold, 1700),
            RuinOutcome::LoyalFollower { spawned } => {
                assert_eq!(spawned.as_ref(), Some(&UnitKind::Militia));
                assert_eq!(militia_left, 2);
                let new = s
                    .state
                    .units
                    .values()
                    .find(|u| u.pos == Some(t(4, 1)))
                    .unwrap();
                assert!(new.hp == 100 && !new.is_newly_trained && new.move_points > 0);
            }
            RuinOutcome::Wisdom { granted } => {
                assert!(p.researched_techs.contains(granted));
                assert!(data().techs[granted].min_age == Age::Dark);
            }
            RuinOutcome::UnitLost => assert_eq!(militia_left, 0),
        }
        seen.insert(std::mem::discriminant(&outcome));
    }
    assert_eq!(seen.len(), 5);
}

#[test]
fn a_pending_research_rules_out_wisdom() {
    for seed in 0..200 {
        let (_, outcome) = explore(seed, |f| {
            f.state.players[0].pending_research = Some(aok_engine::state::PendingResearch {
                kind: aok_engine::state::PendingKind::Tech(TechId::Loom),
                ready_after: 1,
                paid: Default::default(),
            });
        });
        assert!(!matches!(outcome, RuinOutcome::Wisdom { .. }));
    }
}

/// The first seed for which `kind` fires at P0's turn start, and the state before and after.
fn with_event(kind: RandomEventKind, setup: impl Fn(&mut Fixture)) -> (GameState, GameState) {
    for seed in 0..2000 {
        let mut cfg = config(&[CivId::Franks, CivId::Britons]);
        cfg.random_events = true;
        let mut f = Fixture::with_config(MAP, cfg);
        f.state.round_number = 3;
        setup(&mut f);
        f.state.prng = PrngState::from_seed(seed);
        let before = f.state.clone();
        let mut events = Vec::new();
        roll_random_event(&mut f.state, data(), P0, 200, 100, &mut events);
        let fired = events.iter().any(|e| {
            matches!(e, GameEvent::Message(m) if m.kind == MessageKind::RandomEvent { event: kind })
        });
        if fired {
            return (before, f.state);
        }
    }
    panic!("{kind:?} never fired");
}

#[test]
fn resource_events_scale_this_turns_income() {
    let (b, a) = with_event(RandomEventKind::Drought, |_| {});
    assert_eq!(a.players[0].food, b.players[0].food - 100);
    let (b, a) = with_event(RandomEventKind::RebelSerfs, |_| {});
    assert_eq!(
        (a.players[0].food, a.players[0].gold),
        (b.players[0].food - 50, b.players[0].gold - 25)
    );
    let (b, a) = with_event(RandomEventKind::GoldRush, |_| {});
    assert_eq!(a.players[0].gold, b.players[0].gold + 50);
    // The stockpile stops at 0.
    let (_, a) = with_event(RandomEventKind::FoolsGold, |f| f.state.players[0].gold = 10);
    assert_eq!(a.players[0].gold, 0);
}

#[test]
fn birth_boom_plague_and_omens() {
    let (_, a) = with_event(RandomEventKind::BirthBoom, |f| {
        f.building(BuildingKind::TownCenter, P0, 2, 2);
        f.unit(UnitKind::Militia, P0, 2, 2);
    });
    let v: Vec<_> = a
        .units
        .values()
        .filter(|u| u.kind == UnitKind::Villager)
        .collect();
    assert_eq!(v.len(), 1);
    assert!(v[0].hp == 100 && v[0].move_points > 0 && v[0].pos == Some(t(2, 1)));

    let (_, a) = with_event(RandomEventKind::Plague, |f| {
        let weak = f.unit(UnitKind::Militia, P0, 0, 0);
        f.u(weak).hp = 5;
        f.unit(UnitKind::Militia, P0, 1, 0);
        f.unit(UnitKind::Militia, P1, 2, 0);
    });
    let hp: Vec<_> = a.units.values().map(|u| (u.owner, u.hp)).collect();
    assert_eq!(hp, [(P0, 95), (P1, 100)]);

    let (_, a) = with_event(RandomEventKind::IllOmen, |_| {});
    assert_eq!(a.players[0].omen_pct, -5);
}

#[test]
fn no_events_before_round_3_or_in_campaigns() {
    for seed in 0..200 {
        let mut cfg = config(&[CivId::Franks, CivId::Britons]);
        cfg.random_events = true;
        let mut f = Fixture::with_config(MAP, cfg.clone());
        f.state.round_number = 2;
        f.state.prng = PrngState::from_seed(seed);
        let mut events = Vec::new();
        roll_random_event(&mut f.state, data(), P0, 200, 100, &mut events);
        assert!(events.is_empty());
        f.state.round_number = 3;
        f.state.config.mode = MatchMode::Campaign {
            civ: aok_engine::data::CivId::Franks,
            mission_index: 0,
        };
        roll_random_event(&mut f.state, data(), P0, 200, 100, &mut events);
        assert!(events.is_empty());
    }
}

#[test]
fn a_wonder_standing_more_than_15_rounds_wins() {
    let mut cfg = config(&[CivId::Franks, CivId::Britons]);
    cfg.victory_condition = VictoryCondition::Wonder {
        rounds_required: 15,
    };
    let mut f = Fixture::with_config(MAP, cfg);
    let wonder = f.building(BuildingKind::Wonder, P0, 4, 2);
    f.state.wonder_timers.insert(
        P0,
        WonderTimer {
            owner: P0,
            building_id: wonder,
            rounds_required: 15,
            rounds_elapsed: 0,
        },
    );
    f.unit(UnitKind::Militia, P0, 0, 0);
    f.unit(UnitKind::Militia, P1, 9, 3);
    let mut s = GameSession::new(f.state, None);
    for _ in 0..15 {
        s.submit(data(), Command::EndTurn).unwrap();
        s.submit(data(), Command::EndTurn).unwrap();
    }
    assert!(s.state.outcome.is_none());
    s.submit(data(), Command::EndTurn).unwrap();
    s.submit(data(), Command::EndTurn).unwrap();
    let o = s.state.outcome.as_ref().unwrap();
    assert_eq!(o.winner, P0);
    assert_eq!(
        s.state.players[1].defeated_round,
        Some(s.state.round_number)
    );
}

#[test]
fn the_time_limit_ends_the_match_and_ranks_by_score() {
    let mut cfg = config(&[CivId::Franks, CivId::Britons]);
    cfg.victory_condition = VictoryCondition::TimeLimit { rounds: 25 };
    let mut f = Fixture::with_config(MAP, cfg);
    f.unit(UnitKind::Militia, P0, 0, 0);
    for x in 5..9 {
        f.unit(UnitKind::Militia, P1, x, 3);
    }
    f.state.round_number = 25;
    let mut s = GameSession::new(f.state, None);
    s.submit(data(), Command::EndTurn).unwrap();
    assert!(s.state.outcome.is_none());
    s.submit(data(), Command::EndTurn).unwrap();
    let o = s.state.outcome.as_ref().unwrap();
    assert_eq!((o.winner, o.ranking.clone()), (P1, vec![P1, P0]));
}

/// Three players; P0 has no unit and falls at the first rollover. With P0 human, no human is
/// left and the match ends; with every seat an AI, it goes on while two teams remain.
#[test]
fn only_a_match_with_humans_ends_when_they_are_gone() {
    for p0_is_ai in [false, true] {
        let mut m = map(MAP);
        m.starting_positions.push(m.starting_positions[0].clone());
        let mut cfg = config(&[CivId::Franks, CivId::Britons, CivId::Mongols]);
        cfg.player_configs[0].is_ai = p0_is_ai;
        cfg.player_configs[1].is_ai = true;
        cfg.player_configs[2].is_ai = true;
        let state = GameState::new(cfg, &m, data()).unwrap();
        let mut f = Fixture { state };
        f.unit(UnitKind::Militia, P1, 9, 0);
        f.unit(UnitKind::Militia, aok_engine::state::PlayerId(2), 9, 3);
        let mut s = GameSession::new(f.state, None);
        for _ in 0..3 {
            s.submit(data(), Command::EndTurn).unwrap();
        }
        assert!(s.state.players[0].defeated_round.is_some());
        assert_eq!(s.state.outcome.is_some(), !p0_is_ai, "P0 AI: {p0_is_ai}");
    }
}

/// A defeated player's rollover update is dated by the day that closed, not the day that opens.
#[test]
fn a_defeated_players_score_is_dated_by_the_day_that_closed() {
    let mut m = map(MAP);
    m.starting_positions.push(m.starting_positions[0].clone());
    let mut cfg = config(&[CivId::Franks, CivId::Britons, CivId::Mongols]);
    for p in &mut cfg.player_configs {
        p.is_ai = true;
    }
    let state = GameState::new(cfg, &m, data()).unwrap();
    let mut f = Fixture { state };
    f.unit(UnitKind::Militia, P1, 9, 0);
    f.unit(UnitKind::Militia, aok_engine::state::PlayerId(2), 9, 3);
    let mut s = GameSession::new(f.state, None);
    // P0 falls at the first rollover; it is skipped from day 3 on.
    while s.state.round_number < 4 {
        s.submit(data(), Command::EndTurn).unwrap();
    }
    assert_eq!(s.state.players[0].defeated_round, Some(2));
    let last_round = |i: usize| s.state.players[i].score_history.last().unwrap().round;
    assert_eq!([last_round(0), last_round(1), last_round(2)], [3, 3, 3]);
}
