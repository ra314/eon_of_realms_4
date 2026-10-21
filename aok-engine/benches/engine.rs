//! The performance contracts of ARCHITECTURE.md §16 / §25.4, on a 200×200 map with 4 players at
//! the unit cap (40 units each) and 20 buildings each. Run with `cargo bench`.

#[path = "../tests/common/mod.rs"]
mod common;

use aok_engine::command::Command;
use aok_engine::data::CivId;
use aok_engine::data::UnitKind;
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::{MapObject, MapObjectKind, StartingPosition, TilePos};
use aok_engine::mutation::{apply_command, apply_command_undoable, undo};
use aok_engine::prng::PrngState;
use aok_engine::query::legal_commands;
use aok_engine::replay::{GameSession, replay_to};
use aok_engine::serial::{decode, encode};
use aok_engine::state::{GameState, PlayerId, TeamId};
use aok_engine::systems::movement::{find_path, reachable_tiles};
use aok_engine::systems::vision::recompute_visibility;
use common::*;
use criterion::{Criterion, black_box, criterion_group, criterion_main};

const SIZE: u16 = 200;

/// Mostly plains, with forest, hills and roads in a fixed pattern.
fn big_state() -> GameState {
    let rows: Vec<String> = (0..SIZE)
        .map(|y| {
            (0..SIZE)
                .map(|x| match (x * 7 + y * 13) % 23 {
                    0 | 1 => 'F',
                    2 => 'H',
                    3 if y % 2 == 0 => 'R',
                    _ => 'P',
                })
                .collect()
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let mut m = map(&rows);
    let corners = [(20, 20), (180, 20), (20, 180), (180, 180)];
    m.starting_positions = corners
        .iter()
        .map(|&(x, y)| StartingPosition {
            objects: vec![MapObject {
                pos: TilePos::new(x, y),
                kind: MapObjectKind::Unit(UnitKind::Villager),
            }],
        })
        .collect();
    // Team 0 is "no team": four solo players.
    let cfg = config(&[
        CivId::Franks,
        CivId::Britons,
        CivId::Mongols,
        CivId::Saracens,
    ]);
    let mut f = Fixture {
        state: GameState::new(cfg, &m, data()).unwrap(),
    };
    let kinds = [
        UnitKind::Militia,
        UnitKind::Spearmen,
        UnitKind::Archers,
        UnitKind::ScoutCavalry,
        UnitKind::Villager,
    ];
    for (p, &(cx, cy)) in corners.iter().enumerate() {
        let owner = PlayerId(p as u8);
        // Units in a 10×8 block around the corner, every other tile; buildings in a row below.
        for i in 0..40u16 {
            let (x, y) = (cx - 10 + (i % 10) * 2, cy - 8 + (i / 10) * 2);
            f.unit(kinds[usize::from(i) % kinds.len()], owner, x, y);
        }
        f.building(BuildingKind::TownCenter, owner, cx, cy + 4);
        for i in 0..19u16 {
            let kind = [
                BuildingKind::Farm,
                BuildingKind::Barracks,
                BuildingKind::Tower,
            ][usize::from(i) % 3];
            f.building(kind, owner, cx - 10 + i, cy + 6);
        }
    }
    let teams: Vec<TeamId> = f.state.visibility.keys().copied().collect();
    for team in teams {
        let v = recompute_visibility(&f.state, data(), team);
        f.state.visibility.insert(team, v);
    }
    f.state
}

fn scout(state: &GameState) -> aok_engine::state::UnitId {
    state
        .units
        .values()
        .find(|u| u.owner == PlayerId(0) && matches!(u.kind, UnitKind::ScoutCavalry))
        .unwrap()
        .id
}

fn benches(c: &mut Criterion) {
    let state = big_state();
    let unit = scout(&state);
    let far = *reachable_tiles(&state, data(), unit)
        .iter()
        .max_by_key(|(_, c)| **c)
        .unwrap()
        .0;

    c.bench_function("pathfinding/reachable_tiles", |b| {
        b.iter(|| reachable_tiles(black_box(&state), data(), unit))
    });
    c.bench_function("pathfinding/find_path", |b| {
        b.iter(|| find_path(black_box(&state), data(), unit, far))
    });
    c.bench_function("vision/recompute_one_team", |b| {
        b.iter(|| recompute_visibility(black_box(&state), data(), TeamId::Solo(PlayerId(0))))
    });
    c.bench_function("state/clone", |b| b.iter(|| black_box(&state).clone()));
    c.bench_function("command/end_turn", |b| {
        b.iter_batched(
            || GameSession::new(state.clone(), None),
            |mut s| s.submit(data(), Command::EndTurn).unwrap(),
            criterion::BatchSize::LargeInput,
        )
    });
    let path = find_path(&state, data(), unit, far).unwrap();
    c.bench_function("command/long_move", |b| {
        b.iter_batched(
            || GameSession::new(state.clone(), None),
            |mut s| {
                s.submit(
                    data(),
                    Command::MoveUnit {
                        unit_id: unit,
                        path: path.clone(),
                    },
                )
                .unwrap()
            },
            criterion::BatchSize::LargeInput,
        )
    });
    c.bench_function("command/long_move_apply_only", |b| {
        b.iter_batched(
            || state.clone(),
            |mut s| {
                apply_command(
                    &mut s,
                    data(),
                    &Command::MoveUnit {
                        unit_id: unit,
                        path: path.clone(),
                    },
                )
                .unwrap()
            },
            criterion::BatchSize::LargeInput,
        )
    });
    // One step of the AI's search (ARCHITECTURE.md §14.4): branch, apply, come back.
    let step = Command::MoveUnit {
        unit_id: unit,
        path: path.clone(),
    };
    c.bench_function("search/copy_and_apply", |b| {
        b.iter(|| {
            let mut s = black_box(&state).clone();
            apply_command(&mut s, data(), &step).unwrap();
            s
        })
    });
    let mut live = state.clone();
    c.bench_function("search/apply_and_undo", |b| {
        b.iter(|| {
            let (_, u) = apply_command_undoable(&mut live, data(), &step).unwrap();
            undo(&mut live, u);
        })
    });
    assert!(live == state, "undo restored the state");
    c.bench_function("serialize/round_trip", |b| {
        b.iter(|| decode::<GameState>(&encode(black_box(&state))).unwrap())
    });

    // A 20-round log of random legal commands, replayed from the seed (one backward step).
    let mut s = GameSession::new(state.clone(), None);
    let mut pick = PrngState::from_seed(7);
    while s.state.round_number <= 20 {
        let cmds = legal_commands(&s.state, data());
        let i = if pick.roll_percent(25) {
            cmds.len() - 1
        } else {
            pick.pick_one(cmds.len() as u32) as usize
        };
        s.submit(data(), cmds[i].clone()).unwrap();
    }
    let n = s.log.entries.len();
    let mut g = c.benchmark_group("replay");
    g.sample_size(10);
    g.bench_function(format!("backward_step_{n}_entries"), |b| {
        b.iter(|| replay_to(&s.log, data(), n - 1))
    });
    g.finish();
}

criterion_group!(engine, benches);
criterion_main!(engine);
