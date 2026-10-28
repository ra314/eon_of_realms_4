//! How the scripted AIs use resting (REQUIREMENTS.md §7.10): mirror matches, and at the end of
//! each AI turn, for every own unit but Villagers at or below 70 HP, whether it stands on a working building
//! and whether a free working building was within 4 tiles. Prints one row per personality.
//!
//! ```text
//! cargo run --release -p aok-sim --example rest_usage -- MAP@AGE ROUNDS SEEDS
//! ```

#![allow(clippy::float_arithmetic)] // percentages for the report only

use aok_engine::ai::{AiData, AiPlayer};
use aok_engine::command::Command;
use aok_engine::data::{Age, CivId, GameData};
use aok_engine::mutation::setup_match;
use aok_engine::replay::GameSession;
use aok_engine::state::{GameState, PlayerId, VictoryCondition};
use aok_sim::{MatchOptions, MatchSpec, load_map, match_config, parse_map, parse_seat};

#[derive(Default)]
struct Tally {
    wounded: u32,
    on_building: u32,
    near_free: u32,
    near_free_used: u32,
    /// The same for units above 70 HP: a baseline for standing on buildings anyway.
    healthy: u32,
    healthy_on: u32,
}

fn working_building(s: &GameState, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= i32::from(s.map.width) || y >= i32::from(s.map.height) {
        return false;
    }
    let p = aok_engine::data::map::TilePos::new(x as u16, y as u16);
    s.building_at(p).is_some_and(|b| b.is_working() && b.hp > 0)
}

fn tally(s: &GameState, player: PlayerId, t: &mut Tally) {
    for u in s.units.values().filter(|u| {
        u.owner == player && u.hp > 70 && u.kind != aok_engine::data::UnitKind::Villager
    }) {
        let Some(pos) = u.pos else { continue };
        t.healthy += 1;
        t.healthy_on += u32::from(working_building(s, i32::from(pos.x), i32::from(pos.y)));
    }
    for u in s.units.values().filter(|u| {
        u.owner == player && u.hp <= 70 && u.kind != aok_engine::data::UnitKind::Villager
    }) {
        let Some(pos) = u.pos else { continue };
        let (x, y) = (i32::from(pos.x), i32::from(pos.y));
        t.wounded += 1;
        let on = working_building(s, x, y);
        t.on_building += u32::from(on);
        let near = on
            || (-4..=4).any(|dx: i32| {
                (-4..=4).any(|dy: i32| {
                    dx.abs() + dy.abs() <= 4
                        && working_building(s, x + dx, y + dy)
                        && s.building_at(aok_engine::data::map::TilePos::new(
                            (x + dx) as u16,
                            (y + dy) as u16,
                        ))
                        .is_some_and(|b| b.owner == player)
                        && s.unit_at(aok_engine::data::map::TilePos::new(
                            (x + dx) as u16,
                            (y + dy) as u16,
                        ))
                        .is_none()
                })
            });
        if near {
            t.near_free += 1;
            t.near_free_used += u32::from(on);
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (map, age) = a[0].split_once('@').unwrap_or((&a[0], "dark"));
    let rounds: u32 = a[1].parse().unwrap();
    let seeds: u64 = a[2].parse().unwrap();
    let data = GameData::load_test();
    let ai = AiData::load().unwrap();
    let age = match age {
        "feudal" => Age::Feudal,
        "castle" => Age::Castle,
        "imperial" => Age::Imperial,
        _ => Age::Dark,
    };
    let maps_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps");
    for personality in ["attila", "ave", "turtle"] {
        let mut t = Tally::default();
        for seed in 0..seeds {
            let seat = |civ| parse_seat(&format!("{personality}:hard"), civ).unwrap();
            let spec = MatchSpec {
                seed,
                map: parse_map(map).unwrap(),
                seats: vec![seat(CivId::Franks), seat(CivId::Britons)],
                max_rounds: rounds,
                starting_age: age,
                victory: VictoryCondition::Conquest,
                trace: false,
                options: MatchOptions::default(),
            };
            let m = load_map(&spec, maps_dir, &data).unwrap();
            let (state, _) = setup_match(match_config(&spec, &m), &m, &data).unwrap();
            let mut session = GameSession::new(state, None);
            let mut players: Vec<AiPlayer> = (0..2)
                .map(|i| AiPlayer::for_seat(&session.state, PlayerId(i), &ai).unwrap())
                .collect();
            while session.state.outcome.is_none() && session.state.round_number <= rounds {
                let seat = session.state.active_player;
                for _ in 0..400 {
                    let cmd = players[seat.index()].next_command(&session.state, &data);
                    let ends = cmd == Command::EndTurn;
                    if ends {
                        tally(&session.state, seat, &mut t);
                    }
                    if session.submit(&data, cmd.clone()).is_err() {
                        players[seat.index()].refused(&session.state, &data, &cmd);
                        if ends {
                            break;
                        }
                    }
                    if ends || session.state.outcome.is_some() {
                        break;
                    }
                }
                if session.state.active_player == seat && session.state.outcome.is_none() {
                    let _ = session.submit(&data, Command::EndTurn);
                }
            }
        }
        let pct = |a: u32, b: u32| {
            if b == 0 {
                0.0
            } else {
                100.0 * f64::from(a) / f64::from(b)
            }
        };
        println!(
            "{map}@{age:?} {personality:7} wounded unit-turns {:6}  on a building {:5.1}%  \
             with a free own building within 4: {:6} of which used {:5.1}%  (healthy units on a building {:5.1}%)",
            t.wounded,
            pct(t.on_building, t.wounded),
            t.near_free,
            pct(t.near_free_used, t.near_free),
            pct(t.healthy_on, t.healthy)
        );
    }
}
