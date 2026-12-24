//! Match setup, the turn cycle, and the first commands (move, attack, trade, end turn), applied
//! through `GameSession`.

mod common;

use aok_engine::command::{Command, CommandError, Resource};
use aok_engine::data::Age;
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{PickupKind, TilePos};
use aok_engine::data::{CivId, TechId, UnitKind};
use aok_engine::mutation::{apply_command, setup_match, validate_command};
use aok_engine::replay::{GameSession, replay_to};
use aok_engine::serial;
use aok_engine::state::{AttackTarget, GameState, PlayerId, StatMod, UnitId, VisibilityState};
use aok_engine::systems::movement::MoveError;
use common::*;

fn units_of(state: &GameState, p: PlayerId) -> Vec<UnitKind> {
    let mut v: Vec<UnitKind> = state
        .units
        .values()
        .filter(|u| u.owner == p)
        .map(|u| u.kind)
        .collect();
    v.sort();
    v
}

fn session(f: Fixture) -> GameSession {
    GameSession::new(f.state, None)
}

#[test]
fn setup_places_each_start_and_starts_the_first_turn() {
    let (state, events) = setup_match(
        config(&[CivId::Franks, CivId::Britons]),
        &load_map("arabia"),
        data(),
    )
    .unwrap();
    assert_eq!(
        units_of(&state, P0),
        [UnitKind::JoanOfArc, UnitKind::Militia, UnitKind::Villager]
    );
    assert_eq!(
        units_of(&state, P1),
        [
            UnitKind::Militia,
            UnitKind::RichardTheLionheart,
            UnitKind::Villager
        ]
    );
    assert_eq!((state.active_player, state.round_number), (P0, 1));
    assert_eq!((state.players[0].food, state.players[0].gold), (1500, 1500));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, aok_engine::events::GameEvent::TurnStarted { .. }))
    );
    // 2 players on 4 positions: diagonally opposite (arabia pairs 0/1 and 2/3).
    let starts: Vec<TilePos> = [P0, P1]
        .iter()
        .map(|p| {
            state
                .units
                .values()
                .find(|u| u.owner == *p && matches!(u.kind, UnitKind::Villager))
                .unwrap()
                .pos
                .unwrap()
        })
        .collect();
    let villagers = [
        TilePos::new(11, 11),
        TilePos::new(22, 20),
        TilePos::new(20, 11),
        TilePos::new(14, 22),
    ];
    let i = |p| villagers.iter().position(|v| *v == p).unwrap();
    let pair = [
        i(starts[0]).min(i(starts[1])),
        i(starts[0]).max(i(starts[1])),
    ];
    assert!(pair == [0, 1] || pair == [2, 3], "{pair:?}");
    // Each team sees around its units.
    let p0_villager = starts[0];
    assert!(aok_engine::systems::visible_to(&state, P0, p0_villager));
    assert!(!aok_engine::systems::visible_to(&state, P0, starts[1]));
}

#[test]
fn setup_is_deterministic_per_seed() {
    let run = |seed| {
        let mut cfg = config(&[CivId::Franks, CivId::Britons, CivId::Mongols]);
        cfg.seed = seed;
        serial::encode(&setup_match(cfg, &load_map("arabia"), data()).unwrap().0)
    };
    assert_eq!(run(5), run(5));
    assert!((1..20).any(|s| run(s) != run(5)));
}

#[test]
fn a_later_starting_age_promotes_units_and_grants_earlier_techs() {
    let mut cfg = config(&[CivId::Franks, CivId::Britons]);
    cfg.starting_age = Age::Castle;
    cfg.heroes_enabled = false;
    let (state, _) = setup_match(cfg, &load_map("arabia"), data()).unwrap();
    // Militia → Men at Arms → Longswordsmen; the hero tile gets a basic unit.
    assert_eq!(
        units_of(&state, P0),
        [
            UnitKind::Longswordsmen,
            UnitKind::Longswordsmen,
            UnitKind::Villager
        ]
    );
    let p = state.player(P0);
    assert_eq!(p.age, Age::Castle);
    assert!(p.researched_techs.contains(&TechId::Loom));
    assert!(p.researched_techs.contains(&TechId::Fletching));
    assert!(
        !p.researched_techs
            .iter()
            .any(|t| matches!(t, TechId::ChainMail))
    );
    let ls = state
        .units
        .values()
        .find(|u| matches!(u.kind, UnitKind::Longswordsmen))
        .unwrap();
    assert!(ls.age_bits.contains(Age::Dark) && ls.age_bits.contains(Age::Castle));
}

#[test]
fn historical_maps_place_their_armies() {
    let (state, _) = setup_match(
        config(&[CivId::Britons, CivId::Franks]),
        &load_map("agincourt"),
        data(),
    )
    .unwrap();
    let total = state.units.len();
    assert_eq!(total, 17 + 16);
    assert!(
        state
            .units
            .values()
            .all(|u| u.hp == 100 && !u.is_newly_trained)
    );
}

/// Hannibal's Crossing's camp wins if it holds out (`hold_out`, REQUIREMENTS.md §13.6,
/// DIVERGENCE §18 #33): with nobody fighting, the match ends as day 100 ends, won by the player
/// who started at the camp.
#[test]
fn a_map_can_make_a_position_win_by_holding_out() {
    let (mut state, _) = setup_match(
        config(&[CivId::Britons, CivId::Franks]),
        &load_map("hannibals_crossing"),
        data(),
    )
    .unwrap();
    let camp = state.hold_out.expect("the camp holds out").player;
    assert!(
        state
            .buildings
            .values()
            .any(|b| b.kind == BuildingKind::TownCenter && b.owner == camp)
    );
    while state.outcome.is_none() {
        assert!(state.round_number <= 100, "the match ran past day 100");
        apply_command(&mut state, data(), &Command::EndTurn).unwrap();
    }
    assert_eq!(state.round_number, 101);
    assert_eq!(state.outcome.as_ref().unwrap().winner, camp);
}

/// The set pieces fix their sides (`fixed_positions`, REQUIREMENTS.md §13.2, DIVERGENCE §18 #33):
/// whatever the seed, player 1 gets the first position's army (Hannibal's elephants) and player 2
/// the second's (the camp, which also wins by holding out); who moves first is drawn.
#[test]
fn a_map_can_fix_its_start_positions() {
    for map in ["agincourt", "hastings", "hannibals_crossing"] {
        let file = load_map(map);
        let mut firsts = Vec::new();
        for seed in 0..12 {
            let mut cfg = config(&[CivId::Britons, CivId::Franks]);
            cfg.seed = seed;
            let (state, _) = setup_match(cfg, &file, data()).unwrap();
            for (i, pos) in file.starting_positions.iter().enumerate() {
                for obj in &pos.objects {
                    let owner = state
                        .units
                        .values()
                        .find(|u| u.pos == Some(obj.pos))
                        .map(|u| u.owner)
                        .or_else(|| state.building_at(obj.pos).map(|b| b.owner));
                    assert_eq!(owner, Some(PlayerId(i as u8)), "{map}, seed {seed}");
                }
            }
            assert_eq!(state.active_player, state.first_player);
            firsts.push(state.first_player);
        }
        assert!(
            firsts.contains(&PlayerId(0)) && firsts.contains(&PlayerId(1)),
            "{map}: who moves first should vary"
        );
    }
}

/// Players can choose their start positions (`PlayerConfig::start_position`): chosen ones are
/// kept whatever the seed, the rest are drawn from what is left, and in a 1v1 on four positions
/// the other player starts opposite.
#[test]
fn players_can_choose_their_start_positions() {
    let file = load_map("arabia");
    // The position each player's villager stands on (arabia's villagers, by position).
    let villagers = [(11, 11), (22, 20), (20, 11), (14, 22)].map(|(x, y)| TilePos::new(x, y));
    let starts = |cfg| {
        let (state, _) = setup_match(cfg, &file, data()).unwrap();
        (0..state.players.len())
            .map(|p| {
                let v = state
                    .units
                    .values()
                    .find(|u| u.owner == PlayerId(p as u8) && u.kind == UnitKind::Villager)
                    .unwrap();
                villagers.iter().position(|t| Some(*t) == v.pos).unwrap()
            })
            .collect::<Vec<_>>()
    };
    for seed in 0..12 {
        let mut cfg = config(&[CivId::Britons, CivId::Franks]);
        cfg.seed = seed;
        cfg.player_configs[0].start_position = Some(3);
        cfg.player_configs[1].start_position = Some(0);
        assert_eq!(starts(cfg.clone()), [3, 0]);
        // Only player 2 chooses: player 1 is opposite (arabia pairs 0/1 and 2/3).
        cfg.player_configs[0].start_position = None;
        cfg.player_configs[1].start_position = Some(2);
        assert_eq!(starts(cfg), [3, 2]);
        let mut cfg = config(&[CivId::Britons, CivId::Franks, CivId::Mongols]);
        cfg.seed = seed;
        cfg.player_configs[1].start_position = Some(1);
        let s = starts(cfg);
        assert_eq!(s[1], 1);
        assert!(s[0] != s[2] && s[0] != 1 && s[2] != 1, "{s:?}");
    }
    let mut cfg = config(&[CivId::Britons, CivId::Franks]);
    cfg.player_configs[0].start_position = Some(1);
    cfg.player_configs[1].start_position = Some(1);
    assert!(setup_match(cfg.clone(), &file, data()).is_err());
    cfg.player_configs[1].start_position = Some(4);
    assert!(setup_match(cfg, &file, data()).is_err());
}

/// With player 2 moving first, a day is player 2's turn then player 1's: the day changes as the
/// turn comes back to player 2.
#[test]
fn the_day_starts_with_the_first_player() {
    let mut cfg = config(&[CivId::Britons, CivId::Franks]);
    cfg.first_player = Some(PlayerId(1));
    let (mut state, _) = setup_match(cfg, &load_map("hastings"), data()).unwrap();
    assert_eq!((state.round_number, state.active_player), (1, PlayerId(1)));
    apply_command(&mut state, data(), &Command::EndTurn).unwrap();
    assert_eq!((state.round_number, state.active_player), (1, PlayerId(0)));
    apply_command(&mut state, data(), &Command::EndTurn).unwrap();
    assert_eq!((state.round_number, state.active_player), (2, PlayerId(1)));
}

/// Hannibal's Crossing's buildings are idle (`idle_buildings`, REQUIREMENTS.md §13.2): they work
/// for the units on them but their owner can neither train nor research at them. Its Town
/// Center is half built (`unfinished`): 50 HP, not working, and no building depends on it.
#[test]
fn a_map_can_place_its_buildings_idle() {
    let (mut state, _) = setup_match(
        config(&[CivId::Britons, CivId::Franks]),
        &load_map("hannibals_crossing"),
        data(),
    )
    .unwrap();
    assert_eq!(state.buildings.len(), 4);
    assert!(
        state
            .buildings
            .values()
            .all(|b| b.idle && b.anchor_id.is_none())
    );
    for b in state.buildings.values() {
        if b.kind == BuildingKind::TownCenter {
            assert!(!b.is_complete && b.hp == 50 && !b.is_working());
        } else {
            assert!(b.is_working() && b.hp == 100);
        }
    }
    let barracks = state
        .buildings
        .values()
        .find(|b| b.kind == BuildingKind::Barracks)
        .unwrap();
    let (id, owner) = (barracks.id, barracks.owner);
    state.active_player = owner;
    let train = Command::TrainUnit {
        building_id: id,
        kind: UnitKind::Militia,
    };
    assert_eq!(
        validate_command(&state, data(), &train),
        Err(CommandError::BuildingNotWorking)
    );
    let research = data()
        .techs
        .values()
        .find(|t| t.building == BuildingKind::Barracks)
        .unwrap()
        .id;
    let research = Command::StartResearch {
        building_id: id,
        tech_id: research,
    };
    assert!(validate_command(&state, data(), &research).is_err());
}

/// Resting (REQUIREMENTS.md §7.10): at its owner's turn start a ready unit on a completed,
/// active building regains 20 HP, an idle building's included; not off a building, not on an
/// inactive one, and not a unit trained last turn (it gets its +50 instead).
#[test]
fn units_rest_on_buildings_at_turn_start() {
    let mut f = Fixture::new(&["PPPPPP", "PPPPPP"]);
    let on = f.unit(UnitKind::Militia, P0, 0, 0);
    f.building(BuildingKind::Barracks, P0, 0, 0);
    let idle = f.unit(UnitKind::Militia, P0, 1, 0);
    let b = f.building(BuildingKind::Stable, P0, 1, 0);
    f.b(b).idle = true;
    let off = f.unit(UnitKind::Militia, P0, 2, 0);
    let inactive = f.unit(UnitKind::Militia, P0, 3, 0);
    let b = f.building(BuildingKind::Blacksmith, P0, 3, 0);
    f.b(b).is_active = false;
    let fresh = f.unit(UnitKind::Militia, P0, 4, 0);
    f.building(BuildingKind::ArcheryRange, P0, 4, 0);
    f.unit(UnitKind::Militia, P1, 5, 1);
    for id in [on, idle, off, inactive, fresh] {
        f.u(id).hp = 30;
    }
    f.u(fresh).is_newly_trained = true;
    apply_command(&mut f.state, data(), &Command::EndTurn).unwrap();
    apply_command(&mut f.state, data(), &Command::EndTurn).unwrap();
    let hp = |id: UnitId| f.state.units[&id].hp;
    assert_eq!(
        [hp(on), hp(idle), hp(off), hp(inactive), hp(fresh)],
        [50, 50, 30, 30, 80]
    );
}

#[test]
fn a_unit_moves_once_and_collects_pickups_where_it_stops() {
    let mut f = Fixture::new(&["PPPPP", "PPPPP"]);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    f.unit(UnitKind::Militia, P1, 4, 1);
    f.state
        .map
        .pickups
        .insert(TilePos::new(2, 0), PickupKind::Goat);
    f.state
        .map
        .pickups
        .insert(TilePos::new(1, 0), PickupKind::Coin);
    f.reveal_all();
    let mut s = session(f);
    // Passing over the Coin does nothing; stopping on the Goat gives 100 food.
    s.submit(
        data(),
        Command::MoveUnit {
            unit_id: m,
            path: vec![TilePos::new(1, 0), TilePos::new(2, 0)],
        },
    )
    .unwrap();
    assert_eq!(s.state.units[&m].pos, Some(TilePos::new(2, 0)));
    assert_eq!(
        (s.state.players[0].food, s.state.players[0].gold),
        (1600, 1500)
    );
    assert!(s.state.map.pickups.contains_key(&TilePos::new(1, 0)));
    let again = Command::MoveUnit {
        unit_id: m,
        path: vec![TilePos::new(3, 0)],
    };
    assert_eq!(
        s.submit(data(), again),
        Err(CommandError::Move(MoveError::AlreadyMoved))
    );
}

/// A Militia at (0, 0) and an enemy Militia at (3, 0) on open plains, all in sight.
fn pending_move_fixture() -> (GameSession, UnitId, UnitId) {
    let mut f = Fixture::new(&["PPPPP", "PPPPP"]);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    let enemy = f.unit(UnitKind::Militia, P1, 3, 0);
    f.reveal_all();
    (session(f), m, enemy)
}

fn step_to(m: UnitId, x: u16) -> Command {
    Command::MoveUnit {
        unit_id: m,
        path: (1..=x).map(|x| TilePos::new(x, 0)).collect(),
    }
}

#[test]
fn a_players_move_can_be_undone_until_their_next_command() {
    let (mut s, m, enemy) = pending_move_fixture();
    let before = s.state.clone();
    s.submit_move(data(), step_to(m, 2)).unwrap();
    assert_eq!(s.state.units[&m].pos, Some(TilePos::new(2, 0)));
    assert_eq!(s.undoable_move(), Some(m));
    assert!(s.log.entries.is_empty());
    assert!(s.undo_move());
    assert_eq!(s.state, before);
    assert!(!s.undo_move());
    // Moved again, the move is kept by the next command, here the attack it led to.
    s.submit_move(data(), step_to(m, 2)).unwrap();
    s.submit(
        data(),
        Command::Attack {
            attacker_id: m,
            target: AttackTarget::Unit(enemy),
        },
    )
    .unwrap();
    assert_eq!(s.undoable_move(), None);
    assert_eq!(s.log.entries.len(), 2);
    assert_eq!(
        s.log.entries.iter().map(|e| e.sequence).collect::<Vec<_>>(),
        [0, 1]
    );
    assert_eq!(replay_to(&s.log, data(), 2), s.state);
}

#[test]
fn wait_ends_a_moved_units_turn() {
    let (mut s, m, enemy) = pending_move_fixture();
    s.submit_move(data(), step_to(m, 1)).unwrap();
    s.submit(data(), Command::Wait { unit_id: m }).unwrap();
    assert!(s.state.units[&m].has_acted);
    assert!(!s.undo_move());
    assert_eq!(s.log.entries.len(), 2);
    assert_eq!(replay_to(&s.log, data(), 2), s.state);
    let attack = Command::Attack {
        attacker_id: m,
        target: AttackTarget::Unit(enemy),
    };
    assert!(validate_command(&s.state, data(), &attack).is_err());
    assert_eq!(
        s.submit(data(), Command::Wait { unit_id: m }),
        Err(CommandError::Move(MoveError::AlreadyActed))
    );
    assert_eq!(
        s.submit(data(), Command::Wait { unit_id: enemy }),
        Err(CommandError::NotYours)
    );
}

#[test]
fn a_pending_move_reveals_nothing_until_it_is_kept() {
    let mut f = Fixture::new(&["PPPPPPPPPPPP", "PPPPPPPPPPPP"]);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    f.unit(UnitKind::Militia, P1, 11, 1);
    let mut s = session(f);
    s.submit(data(), Command::EndTurn).unwrap();
    s.submit(data(), Command::EndTurn).unwrap();
    let seen = s.state.visibility.clone();
    s.submit_move(data(), step_to(m, 3)).unwrap();
    assert_eq!(s.state.visibility, seen);
    // Taken back, nothing was seen; kept, the map catches up, as a replay of the log has it.
    s.undo_move();
    assert_eq!(s.state.visibility, seen);
    s.submit_move(data(), step_to(m, 3)).unwrap();
    let events = s.submit(data(), Command::Wait { unit_id: m }).unwrap();
    assert_ne!(s.state.visibility, seen);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, aok_engine::events::GameEvent::VisibilityUpdate { .. }))
    );
    assert_eq!(replay_to(&s.log, data(), s.log.entries.len()), s.state);
}

/// A Militia at (0, 0) with a Ruin at (1, 0), an own Villager out of the way, and an enemy.
fn ruin_fixture(seed: u64) -> (GameSession, UnitId) {
    let mut f = Fixture::new(&["PPPPP", "PPPPP"]);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    f.unit(UnitKind::Villager, P0, 0, 1);
    f.unit(UnitKind::Militia, P1, 2, 0);
    f.state.map.ruins.insert(TilePos::new(1, 0));
    f.state.prng = aok_engine::prng::PrngState::from_seed(seed);
    f.reveal_all();
    (session(f), m)
}

#[test]
fn a_ruin_waits_until_the_move_is_kept() {
    let ruin = TilePos::new(1, 0);
    let (mut s, m) = ruin_fixture(1);
    let before = s.state.clone();
    s.submit_move(data(), step_to(m, 1)).unwrap();
    assert!(s.state.map.ruins.contains(&ruin));
    assert_eq!(s.state.players[0].ruins_explored, 0);
    assert_eq!(s.undoable_move(), Some(m));
    assert!(s.undo_move());
    assert_eq!(s.state, before);
    // Moved there again and confirmed, it is explored, as the replay has it.
    s.submit_move(data(), step_to(m, 1)).unwrap();
    s.submit(data(), Command::Wait { unit_id: m }).unwrap();
    assert!(!s.state.map.ruins.contains(&ruin));
    assert_eq!(s.state.players[0].ruins_explored, 1);
    assert_eq!(replay_to(&s.log, data(), s.log.entries.len()), s.state);
}

#[test]
fn an_order_for_a_unit_its_ruin_takes() {
    let seed = (0..500)
        .find(|&seed| {
            let (mut s, m) = ruin_fixture(seed);
            s.submit(data(), step_to(m, 1)).unwrap();
            !s.state.units.contains_key(&m)
        })
        .expect("some seed loses the unit");
    // Confirming is enough; there is nothing left to end.
    let (mut s, m) = ruin_fixture(seed);
    s.submit_move(data(), step_to(m, 1)).unwrap();
    s.submit(data(), Command::Wait { unit_id: m }).unwrap();
    assert!(!s.state.units.contains_key(&m));
    assert_eq!(s.log.entries.len(), 1);
    assert_eq!(replay_to(&s.log, data(), 1), s.state);
    // An attack cannot happen, and says why; the move stands.
    let (mut s, m) = ruin_fixture(seed);
    let enemy = s.state.unit_at(TilePos::new(2, 0)).unwrap().id;
    s.submit_move(data(), step_to(m, 1)).unwrap();
    let attack = Command::Attack {
        attacker_id: m,
        target: AttackTarget::Unit(enemy),
    };
    assert_eq!(s.submit(data(), attack), Err(CommandError::LostInRuin));
    assert_eq!(s.log.entries.len(), 1);
    // The turn can still end.
    s.submit(data(), Command::EndTurn).unwrap();
}

#[test]
fn a_pickup_waits_until_the_move_is_kept() {
    let mut f = Fixture::new(&["PPPPP", "PPPPP"]);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    f.unit(UnitKind::Militia, P1, 4, 1);
    f.state
        .map
        .pickups
        .insert(TilePos::new(1, 0), PickupKind::Goat);
    let mut s = session(f);
    let food = s.state.players[0].food;
    s.submit_move(data(), step_to(m, 1)).unwrap();
    assert_eq!(s.undoable_move(), Some(m));
    assert_eq!(s.state.players[0].food, food);
    s.submit(data(), Command::Wait { unit_id: m }).unwrap();
    assert!(s.state.players[0].food > food);
    assert!(s.state.map.pickups.is_empty());
    assert_eq!(replay_to(&s.log, data(), s.log.entries.len()), s.state);
}

#[test]
fn fog_remembers_a_goat_taken_out_of_sight_until_the_tile_is_seen() {
    let mut f = Fixture::new(&["PPPPPPPPPPPPPPPPPPPP", "PPPPPPPPPPPPPPPPPPPP"]);
    f.unit(UnitKind::Militia, P0, 0, 0);
    let e = f.unit(UnitKind::Militia, P1, 19, 0);
    let goat = TilePos::new(17, 0);
    f.state.map.pickups.insert(goat, PickupKind::Goat);
    let mut s = session(f);
    let (t0, t1) = (s.state.team_of(P0), s.state.team_of(P1));
    let i = s.state.map.index(goat);
    // Player 1 once saw the goat's tile; it is in Fog now.
    s.state.visibility.get_mut(&t0).unwrap().tiles[i] = VisibilityState::FogOfWar;
    assert_eq!(s.state.known_pickups(t0), [(goat, PickupKind::Goat)]);
    s.submit(data(), Command::EndTurn).unwrap();
    let take = Command::MoveUnit {
        unit_id: e,
        path: vec![TilePos::new(18, 0), goat],
    };
    // The AI's search takes it and puts it back without a trace.
    let before = s.state.clone();
    let (_, u) = aok_engine::mutation::apply_command_undoable(&mut s.state, data(), &take).unwrap();
    aok_engine::mutation::undo(&mut s.state, u);
    assert_eq!(s.state, before);
    s.submit_move(data(), take).unwrap();
    s.keep_move(data());
    assert!(s.state.map.pickups.is_empty());
    // Player 1 did not see it go: it is still there in their Fog, not for the taker.
    assert_eq!(s.state.known_pickups(t0), [(goat, PickupKind::Goat)]);
    assert_eq!(s.state.known_pickup_at(t0, goat), Some(PickupKind::Goat));
    assert!(s.state.known_pickups(t1).is_empty());
    // Once Player 1 sees the tile, it is gone for good, also back in Fog.
    s.state.visibility.get_mut(&t0).unwrap().tiles[i] = VisibilityState::Visible;
    aok_engine::mutation::reveal(&mut s.state, data());
    assert!(s.state.map.taken_unseen.is_empty());
    s.state.visibility.get_mut(&t0).unwrap().tiles[i] = VisibilityState::FogOfWar;
    assert!(s.state.known_pickups(t0).is_empty());
}

#[test]
fn keep_move_reveals_and_leaves_the_unit_free_to_act() {
    let mut f = Fixture::new(&["PPPPPPPPPPPP", "PPPPPPPPPPPP"]);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    f.unit(UnitKind::Militia, P1, 11, 1);
    let mut s = session(f);
    s.submit(data(), Command::EndTurn).unwrap();
    s.submit(data(), Command::EndTurn).unwrap();
    let seen = s.state.visibility.clone();
    s.submit_move(data(), step_to(m, 3)).unwrap();
    assert!(!s.keep_move(data()).is_empty());
    assert_ne!(s.state.visibility, seen);
    assert_eq!(s.undoable_move(), None);
    assert!(!s.state.units[&m].has_acted);
    assert!(s.keep_move(data()).is_empty());
    s.submit(data(), Command::Wait { unit_id: m }).unwrap();
    assert_eq!(replay_to(&s.log, data(), s.log.entries.len()), s.state);
}

#[test]
fn a_done_unit_still_shows_its_full_move_range() {
    let (mut s, m, _) = pending_move_fixture();
    let fresh = aok_engine::systems::movement::move_range(&s.state, data(), m);
    s.submit_move(data(), step_to(m, 1)).unwrap();
    s.submit(data(), Command::Wait { unit_id: m }).unwrap();
    let done = aok_engine::systems::movement::move_range(&s.state, data(), m);
    assert!(!done.is_empty());
    assert!(done.contains(&TilePos::new(0, 0)));
    assert!(!done.contains(&TilePos::new(1, 0)));
    assert_ne!(fresh, done);
}

#[test]
fn a_rejected_command_leaves_the_state_unchanged() {
    let mut f = Fixture::new(&["PPPPP", "PPPPP"]);
    let enemy = f.unit(UnitKind::Militia, P1, 4, 1);
    f.unit(UnitKind::Militia, P0, 0, 0);
    f.reveal_all();
    let before = f.state.clone();
    let cmd = Command::MoveUnit {
        unit_id: enemy,
        path: vec![TilePos::new(3, 1)],
    };
    assert_eq!(
        apply_command(&mut f.state, data(), &cmd),
        Err(CommandError::NotYours)
    );
    assert_eq!(f.state, before);
}

#[test]
fn commands_only_move_the_active_players_units() {
    let mut f = Fixture::new(&["PPPPP", "PPPPP"]);
    let enemy = f.unit(UnitKind::Militia, P1, 4, 1);
    f.reveal_all();
    let cmd = Command::MoveUnit {
        unit_id: enemy,
        path: vec![TilePos::new(3, 1)],
    };
    assert_eq!(
        validate_command(&f.state, data(), &cmd),
        Err(CommandError::NotYours)
    );
    let ghost = Command::MoveUnit {
        unit_id: UnitId(99),
        path: vec![],
    };
    assert_eq!(
        validate_command(&f.state, data(), &ghost),
        Err(CommandError::UnknownUnit)
    );
}

#[test]
fn an_attack_writes_the_battle_back_and_can_end_the_match() {
    let mut f = Fixture::new(&["PPPPP", "PPPPP"]);
    let k = f.unit(UnitKind::Knights, P0, 0, 0);
    let a = f.unit(UnitKind::Militia, P0, 0, 1);
    let m = f.unit(UnitKind::Militia, P1, 1, 0);
    let v = f.unit(UnitKind::Villager, P1, 1, 1);
    f.u(m).hp = 40;
    f.reveal_all();
    let mut s = session(f);
    // Knights vs Militia at 40: 332 × 100 / 200 = 166, kill.
    s.submit(
        data(),
        Command::Attack {
            attacker_id: k,
            target: AttackTarget::Unit(m),
        },
    )
    .unwrap();
    assert!(!s.state.units.contains_key(&m));
    assert!(!s.state.map.units.contains_key(&TilePos::new(1, 0)));
    assert_eq!(s.state.units[&k].battles_entered, 1);
    assert!(s.state.units[&k].has_acted);
    assert_eq!(s.state.players[0].damage_to_units, 40);
    // Acting ends the unit's move.
    let mv = Command::MoveUnit {
        unit_id: k,
        path: vec![TilePos::new(1, 0)],
    };
    assert!(s.submit(data(), mv).is_err());
    assert!(s.state.outcome.is_none());
    // Militia vs Villager: 100 × 100 / 100 = 100: P1 has nothing left and is eliminated.
    s.submit(
        data(),
        Command::Attack {
            attacker_id: a,
            target: AttackTarget::Unit(v),
        },
    )
    .unwrap();
    let outcome = s.state.outcome.clone().unwrap();
    assert_eq!(outcome.winner, P0);
    assert_eq!(s.state.players[1].defeated_round, Some(1));
    assert_eq!(
        s.submit(data(), Command::EndTurn),
        Err(CommandError::MatchOver)
    );
}

#[test]
fn destroying_a_town_center_deactivates_its_complex_under_a_white_flag() {
    let mut f = Fixture::new(&["PPPPP", "PPPPP", "PPPPP"]);
    let ram = f.unit(UnitKind::BatteringRams, P0, 4, 1);
    f.unit(UnitKind::Militia, P1, 0, 0);
    let tc = f.building(BuildingKind::TownCenter, P1, 3, 1);
    let barracks = f.building(BuildingKind::Barracks, P1, 3, 0);
    f.b(tc).hp = 1;
    f.reveal_all();
    let mut s = session(f);
    s.submit(
        data(),
        Command::Attack {
            attacker_id: ram,
            target: AttackTarget::Building(tc),
        },
    )
    .unwrap();
    assert!(!s.state.buildings.contains_key(&tc));
    assert!(!s.state.buildings[&barracks].is_active);
    let flag = &s.state.map.white_flag_tiles[&TilePos::new(3, 1)];
    assert!(flag.contains(&barracks));
}

#[test]
fn trading_needs_a_town_center_or_market_and_improves_with_both() {
    let mut f = Fixture::new(&["PPPPP"]);
    let tc = f.building(BuildingKind::TownCenter, P0, 0, 0);
    f.b(tc).is_complete = false;
    let mut s = session(f);
    let buy_food = Command::TradeResources {
        receive: Resource::Food,
    };
    assert_eq!(
        s.submit(data(), buy_food.clone()),
        Err(CommandError::NoTradingPost)
    );
    s.state.buildings.get_mut(&tc).unwrap().is_complete = true;
    s.submit(data(), buy_food.clone()).unwrap();
    assert_eq!(
        (s.state.players[0].food, s.state.players[0].gold),
        (1600, 1250)
    );
    // A working Market and TRADING: 250 − 25 − 25.
    let mut f = Fixture::new(&["PPPPP"]);
    f.building(BuildingKind::Market, P0, 1, 0);
    f.research(P0, TechId::Trading);
    let mut s = session(f);
    s.submit(
        data(),
        Command::TradeResources {
            receive: Resource::Gold,
        },
    )
    .unwrap();
    assert_eq!(
        (s.state.players[0].food, s.state.players[0].gold),
        (1300, 1600)
    );
    s.state.players[0].food = 199;
    assert_eq!(
        s.submit(
            data(),
            Command::TradeResources {
                receive: Resource::Gold
            }
        ),
        Err(CommandError::CannotAfford { food: 200, gold: 0 })
    );
}

#[test]
fn end_turn_passes_play_on_and_starts_the_next_turn() {
    let mut f = Fixture::new(&["PPPPP", "PPPPP"]);
    let m = f.unit(UnitKind::Militia, P0, 0, 0);
    let trainee = f.unit(UnitKind::Archers, P1, 4, 1);
    f.u(trainee).is_newly_trained = true;
    f.u(trainee).hp = 50;
    f.building(BuildingKind::TownCenter, P1, 4, 0);
    f.u(m).stat_mod = Some(StatMod {
        atk_pct: 25,
        def_pct: 0,
        move_delta: 0,
        range_delta: 0,
        vs: None,
        hero: m,
        power_index: 0,
    });
    f.u(m).has_acted = true;
    f.reveal_all();
    let mut s = session(f);
    s.submit(data(), Command::EndTurn).unwrap();
    assert_eq!((s.state.active_player, s.state.round_number), (P1, 1));
    assert_eq!(s.state.units[&m].stat_mod, None); // hero-power effects end with the turn
    let t = &s.state.units[&trainee];
    assert!(!t.is_newly_trained && t.hp == 100 && t.move_points == 7);
    // Britons TC: 25 food, 25 + 5% → 30 gold.
    assert_eq!(
        (s.state.players[1].food, s.state.players[1].gold),
        (1525, 1530)
    );
    assert_eq!(s.state.players[1].turn_income, 55);
    s.submit(data(), Command::EndTurn).unwrap();
    assert_eq!((s.state.active_player, s.state.round_number), (P0, 2));
    assert!(!s.state.units[&m].has_acted);
}

#[test]
fn replays_rebuild_the_same_state_byte_for_byte() {
    let (seed, _) = setup_match(
        config(&[CivId::Franks, CivId::Mongols]),
        &load_map("arabia"),
        data(),
    )
    .unwrap();
    let mut s = GameSession::new(seed, None);
    let mut written = Vec::new();
    // A few turns of moves where possible, then end turn.
    for _ in 0..6 {
        let p = s.state.active_player;
        let units: Vec<UnitId> = s
            .state
            .units
            .values()
            .filter(|u| u.owner == p)
            .map(|u| u.id)
            .collect();
        for u in units {
            let reach = aok_engine::systems::movement::reachable_tiles(&s.state, data(), u);
            if let Some((&to, _)) = reach.iter().max_by_key(|(t, c)| (**c, t.x, t.y)) {
                let path =
                    aok_engine::systems::movement::find_path(&s.state, data(), u, to).unwrap();
                s.submit(data(), Command::MoveUnit { unit_id: u, path })
                    .unwrap();
            }
        }
        s.submit(data(), Command::EndTurn).unwrap();
    }
    written.extend(s.log.entries.iter().map(|e| e.sequence));
    assert_eq!(written, (0..s.log.entries.len() as u32).collect::<Vec<_>>());
    let replayed = replay_to(&s.log, data(), s.log.entries.len());
    assert_eq!(serial::encode(&replayed), serial::encode(&s.state));
    let loaded = GameSession::from_log(
        serial::decode(&serial::encode(&s.log)).unwrap(),
        data(),
        None,
    );
    assert_eq!(loaded.state, s.state);
    // Stepping back re-executes from the seed.
    let mid = replay_to(&s.log, data(), 3);
    assert_eq!(mid.round_number, 1);
    assert!(
        s.log.entries.len() > 12,
        "the script should move units, not only end turns"
    );
}
