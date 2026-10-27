//! Whole matches of random legal commands on shipped maps. Every command `legal_commands` offers
//! must be accepted; after each one the state must be consistent; at the end the log must replay
//! to the same bytes and the state must survive a save round trip.

mod common;

use aok_engine::command::Command;
use aok_engine::data::Age;
use aok_engine::data::CivId;
use aok_engine::data::UnitKind;
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::TilePos;
use aok_engine::mutation::{apply_command_undoable, setup_match, undo};
use aok_engine::prng::PrngState;
use aok_engine::query::legal_commands;
use aok_engine::replay::{GameSession, replay_to};
use aok_engine::serial::{decode, encode};
use aok_engine::state::player_state::TREASURY_CAP;
use aok_engine::state::{GameState, PlayerId, UnitInstance};
use aok_engine::systems::movement::tile_move_cost;
use aok_engine::systems::ruin::{nearest_free_tile, ring};
use aok_engine::systems::vision::recompute_visibility;
use common::*;

/// Commands per turn before the player ends it.
const MAX_COMMANDS_PER_TURN: usize = 12;

fn check_invariants(s: &GameState) {
    for (pos, id) in s.map.units.iter() {
        assert_eq!(
            s.units[id].pos,
            Some(pos),
            "map.units out of sync for {id:?}"
        );
    }
    for u in s.units.values() {
        if let Some(p) = u.pos {
            assert_eq!(
                s.map.units.get(&p),
                Some(&u.id),
                "unit {:?} missing from map.units",
                u.id
            );
        }
        assert!((1..=100).contains(&u.hp), "unit {:?} has {} HP", u.id, u.hp);
    }
    for b in s.buildings.values() {
        let size = data().buildings[&b.kind].footprint;
        for t in s.map.footprint(b.pos, size) {
            assert_eq!(
                s.map.buildings.get(&t),
                Some(&b.id),
                "footprint of {:?}",
                b.id
            );
        }
        assert!(
            (1..=100).contains(&b.hp),
            "building {:?} has {} HP",
            b.id,
            b.hp
        );
    }
    for id in s.map.buildings.values() {
        assert!(s.buildings.contains_key(id), "stale building tile {id:?}");
    }
    for p in &s.players {
        assert!(p.food <= TREASURY_CAP && p.gold <= TREASURY_CAP);
    }
    // Refreshes apply only the sight sources that changed; a full recompute must agree, tile
    // states and sighting counts alike.
    for (team, v) in &s.visibility {
        let full = recompute_visibility(s, data(), *team);
        assert!(full.tiles == v.tiles, "stale visibility for {team:?}");
        assert!(
            full.sources.0.as_deref().map(|i| &i.counts)
                == v.sources.0.as_deref().map(|i| &i.counts),
            "stale sighting counts for {team:?}"
        );
    }
    let tcs = |o| {
        s.buildings
            .values()
            .filter(|b| b.owner == o && b.kind == BuildingKind::TownCenter)
            .count()
    };
    for p in &s.players {
        assert!(tcs(p.id) <= 4);
    }
}

/// Equal states, sight indexes included (state equality ignores them).
fn assert_same(a: &GameState, b: &GameState, what: &str) {
    if a != b {
        let mut parts = Vec::new();
        if a.players != b.players {
            parts.push("players".to_string());
        }
        if a.map != b.map {
            parts.push("map".to_string());
        }
        for (id, u) in &a.units {
            if b.units.get(id) != Some(u) {
                parts.push(format!("unit {id:?}: {u:?} vs {:?}", b.units.get(id)));
            }
        }
        for id in b.units.keys().filter(|id| !a.units.contains_key(id)) {
            parts.push(format!("extra unit {id:?}"));
        }
        for (id, x) in &a.buildings {
            if b.buildings.get(id) != Some(x) {
                parts.push(format!(
                    "building {id:?}: {x:?} vs {:?}",
                    b.buildings.get(id)
                ));
            }
        }
        for id in b
            .buildings
            .keys()
            .filter(|id| !a.buildings.contains_key(id))
        {
            parts.push(format!("extra building {id:?}"));
        }
        if a.visibility != b.visibility {
            parts.push("visibility".to_string());
        }
        if (a.prng, a.round_number, a.active_player) != (b.prng, b.round_number, b.active_player) {
            parts.push("scalars".to_string());
        }
        if a.message_log != b.message_log || a.wonder_timers != b.wonder_timers {
            parts.push("log or wonders".to_string());
        }
        panic!("{what}: states differ: {parts:#?}");
    }
    for (team, v) in &a.visibility {
        let index = |v: &aok_engine::state::VisibilityMap| v.sources.0.as_deref().cloned();
        assert!(
            index(v) == index(&b.visibility[team]),
            "{what}: sight index differs for {team:?}"
        );
    }
}

/// Gives each player two Monks and two relics near its first unit, and damages every other
/// unit, so Monk actions and merges come up in random play. The result is the log's seed state.
fn seed_extras(s: &mut GameState) {
    let monk = UnitKind::Monks;
    for p in 0..s.players.len() {
        let owner = PlayerId(p as u8);
        let Some(home) = s
            .units
            .values()
            .find(|u| u.owner == owner)
            .and_then(|u| u.pos)
        else {
            continue;
        };
        for _ in 0..2 {
            let pos = nearest_free_tile(s, data(), &monk, owner, home).unwrap();
            let id = s.alloc_unit_id();
            let rec = &data().units[&monk];
            s.map.units.insert(pos, id);
            s.units.insert(
                id,
                UnitInstance {
                    id,
                    kind: monk,
                    owner,
                    hp: 100,
                    pos: Some(pos),
                    age_bits: rec.ages,
                    battles_entered: 0,
                    has_moved: false,
                    has_acted: false,
                    move_points: u32::from(rec.speed),
                    is_newly_trained: false,
                    carried_relic: false,
                    transport_passengers: Vec::new(),
                    embarked_in: None,
                    stat_mod: None,
                },
            );
            let land = |t: &TilePos| tile_move_cost(s, data(), rec, *t).is_some();
            let relic = ring(s, pos, 2)
                .into_iter()
                .find(|t| !s.map.relics.contains(t) && land(t));
            if let Some(t) = relic {
                s.map.relics.insert(t);
            }
        }
    }
    for (i, u) in s.units.values_mut().enumerate() {
        if i % 2 == 0 {
            u.hp = 60;
        }
    }
    // The Monks see too; commands keep vision current, but these edits bypass them.
    let teams: Vec<_> = s.visibility.keys().copied().collect();
    for team in teams {
        let v = recompute_visibility(s, data(), team);
        s.visibility.insert(team, v);
    }
}

fn play(map_name: &str, civs: &[CivId], seed: u64, rounds: u32) {
    let map = load_map(map_name);
    let civs = &civs[..civs.len().min(map.starting_positions.len())];
    let mut cfg = config(civs);
    cfg.seed = seed;
    cfg.random_events = true;
    cfg.bonus_units = seed.is_multiple_of(2);
    cfg.garrison_bonus = seed.is_multiple_of(3);
    cfg.building_attacks = seed.is_multiple_of(2);
    cfg.tc_walls = !seed.is_multiple_of(3);
    cfg.wrap_map = seed % 5 == 1;
    cfg.hero_conversion = seed.is_multiple_of(2);
    cfg.blackmap = !seed.is_multiple_of(4);
    cfg.starting_age = [Age::Dark, Age::Feudal, Age::Castle, Age::Imperial][(seed % 4) as usize];
    let (mut state, _) = setup_match(cfg, &map, data()).unwrap();
    seed_extras(&mut state);
    let mut s = GameSession::new(state, None);
    let mut turn_start = s.state.clone();
    let mut chain = s.state.clone();
    let mut chain_undos = Vec::new();
    let mut pick = PrngState::from_seed(seed.wrapping_mul(7919) + 1);
    let mut this_turn = 0;
    while s.state.outcome.is_none() && s.state.round_number <= rounds {
        let cmds = legal_commands(&s.state, data());
        assert!(!cmds.is_empty(), "no legal command, not even EndTurn");
        // A command kind first, then one of that kind, so rare actions get their turn.
        let mut kinds: Vec<std::mem::Discriminant<Command>> = Vec::new();
        let drains = !pick.roll_percent(5);
        for c in &cmds[..cmds.len() - 1] {
            let drain = matches!(c, Command::TradeResources { .. } | Command::CancelResearch);
            if !(drain && drains) && !kinds.contains(&std::mem::discriminant(c)) {
                kinds.push(std::mem::discriminant(c));
            }
        }
        let cmd = if kinds.is_empty() || this_turn >= MAX_COMMANDS_PER_TURN || pick.roll_percent(8)
        {
            Command::EndTurn
        } else {
            // Trades and cancels drain the treasury; moves are plentiful anyway.
            let weight = |k: &std::mem::Discriminant<Command>| {
                let sample = cmds
                    .iter()
                    .find(|c| std::mem::discriminant(*c) == *k)
                    .unwrap();
                match sample {
                    Command::MoveUnit { .. } => 6,
                    _ => 10,
                }
            };
            let weights: Vec<u32> = kinds.iter().map(weight).collect();
            let kind = kinds[pick.pick_weighted(&weights)];
            let of_kind: Vec<&Command> = cmds
                .iter()
                .filter(|c| std::mem::discriminant(*c) == kind)
                .collect();
            of_kind[pick.pick_one(of_kind.len() as u32) as usize].clone()
        };
        let ends = cmd == Command::EndTurn;
        let before = s.state.clone();
        s.submit(data(), cmd.clone())
            .unwrap_or_else(|e| panic!("{map_name} seed {seed}: offered {cmd:?} was refused: {e}"));
        this_turn = if ends { 0 } else { this_turn + 1 };
        check_invariants(&s.state);

        // Undoable application agrees with the normal one, and undo restores the state exactly,
        // for one command and for a whole turn's chain taken back in reverse.
        let mut probe = before.clone();
        let (_, u) = apply_command_undoable(&mut probe, data(), &cmd).unwrap();
        assert_same(
            &probe,
            &s.state,
            &format!("{map_name} seed {seed}: undoable {cmd:?}"),
        );
        undo(&mut probe, u);
        assert_same(
            &probe,
            &before,
            &format!("{map_name} seed {seed}: undo {cmd:?}"),
        );
        let (_, u) = apply_command_undoable(&mut chain, data(), &cmd).unwrap();
        chain_undos.push(u);
        if ends {
            while let Some(u) = chain_undos.pop() {
                undo(&mut chain, u);
            }
            assert_same(
                &chain,
                &turn_start,
                &format!("{map_name} seed {seed}: undo a turn"),
            );
            turn_start = s.state.clone();
            chain = s.state.clone();
        }
    }
    let replayed = replay_to(&s.log, data(), s.log.entries.len());
    assert_eq!(
        encode(&replayed),
        encode(&s.state),
        "{map_name} seed {seed}: replay diverged"
    );
    let loaded: GameState = decode(&encode(&s.state)).unwrap();
    assert_eq!(loaded, s.state);
}

const MATCHES: [(&str, [CivId; 2]); 4] = [
    ("arabia", [CivId::Franks, CivId::Britons]),
    ("bastion", [CivId::Mongols, CivId::Saracens]),
    ("oasis", [CivId::Japanese, CivId::Franks]),
    ("black_forest", [CivId::Britons, CivId::Mongols]),
];

/// One match per starting age, short enough for every `cargo test`.
#[test]
fn random_matches_stay_consistent_and_replay_exactly() {
    for (seed, (map, civs)) in (0..).zip(MATCHES) {
        play(map, &civs, seed, 15);
    }
}

/// The long version: every shipped map with as many players as it has starts (up to 4), each
/// starting age, 40 rounds. Run with `cargo test --release -- --ignored`.
#[test]
#[ignore]
fn long_random_matches() {
    let dir = format!("{}/../Maps", env!("CARGO_MANIFEST_DIR"));
    let mut maps: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter(|e| e.as_ref().is_ok_and(|e| e.path().is_file()))
        .map(|e| {
            e.unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    maps.sort();
    let civs = [
        CivId::Franks,
        CivId::Britons,
        CivId::Mongols,
        CivId::Saracens,
    ];
    for map in &maps {
        for seed in 1..=4 {
            play(map, &civs, seed, 40);
        }
    }
}
