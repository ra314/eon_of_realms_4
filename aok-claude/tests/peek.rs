use aok_claude::host::{HostOptions, setup};
use aok_claude::seat::Seat;
use aok_claude::tools;
use aok_engine::data::{Age, GameData};
use aok_engine::mutation::setup_match;
use aok_engine::replay::GameSession;
use aok_engine::state::VictoryCondition;
use serde_json::json;

#[test]
#[ignore]
fn peek() {
    let data = GameData::load_test();
    let opts = HostOptions {
        map: std::env::var("MAP").unwrap_or("arabia".into()),
        players: vec!["claude".into(), "ave:medium".into()],
        seed: 3,
        port: 0,
        max_rounds: 30,
        age: Age::Dark,
        victory: VictoryCondition::Conquest,
        maps_dir: concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps").into(),
        options: Default::default(),
        save: None,
    };
    let (config, map, claude) = setup(&opts, &data).unwrap();
    let (state, _) = setup_match(config, &map, &data).unwrap();
    let mut session = GameSession::new(state, None);
    let mut seat = Seat::new(claude[0], 3);
    for (tool, args) in [("briefing", json!({})), ("map", json!({}))] {
        let o = tools::call(&mut seat, &mut session, &data, tool, &args);
        println!("##### {tool} {}\n{}", o.is_error, o.text);
    }
    let ids: Vec<u32> = session
        .state
        .units
        .values()
        .filter(|u| u.owner == claude[0])
        .map(|u| u.id.0)
        .collect();
    for id in ids.iter().take(2) {
        let o = tools::call(
            &mut seat,
            &mut session,
            &data,
            "inspect",
            &json!({"id": format!("u{id}")}),
        );
        println!("##### inspect u{id} {}\n{}", o.is_error, o.text);
    }
}

/// The views in a rich position: an AI plays the Claude seat for a while first.
#[test]
#[ignore]
fn peek_midgame() {
    use aok_engine::ai::{AiData, AiPlayer};
    use aok_engine::command::Command;
    use aok_engine::state::{AiPersonality, Difficulty, PlayerId};
    let data = GameData::load_test();
    let rounds: u32 = std::env::var("ROUNDS")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(25);
    let opts = HostOptions {
        map: std::env::var("MAP").unwrap_or("arabia".into()),
        players: vec!["claude".into(), "attila:hard".into()],
        seed: 5,
        port: 0,
        max_rounds: 99,
        age: Age::Dark,
        victory: VictoryCondition::Conquest,
        maps_dir: concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps").into(),
        options: Default::default(),
        save: None,
    };
    let (config, map, claude) = setup(&opts, &data).unwrap();
    let (state, _) = setup_match(config, &map, &data).unwrap();
    let mut session = GameSession::new(state, None);
    let ai = AiData::shipped();
    let mut stand_in = AiPlayer::new(PlayerId(0), 5, AiPersonality::Attila, Difficulty::Hard, &ai);
    let mut enemy = AiPlayer::for_seat(&session.state, PlayerId(1), &ai).unwrap();
    let mut seat = Seat::new(claude[0], 5);
    while session.state.round_number <= rounds && session.state.outcome.is_none() {
        let p = session.state.active_player;
        let who = if p == PlayerId(0) {
            &mut stand_in
        } else {
            &mut enemy
        };
        for _ in 0..600 {
            let cmd = who.next_command(&session.state, &data);
            let end = cmd == Command::EndTurn;
            if session.submit(&data, cmd.clone()).is_err() {
                who.refused(&session.state, &data, &cmd);
                if end {
                    break;
                }
            }
            seat.observe(&session.state, &data, session.log.entries.len());
            if end || session.state.outcome.is_some() {
                break;
            }
        }
        if p == PlayerId(0) {
            seat.end_turn(&session.state, Some("stand-in notes".into()));
        }
    }
    for (tool, args) in [("briefing", json!({})), ("map", json!({}))] {
        let o = tools::call(&mut seat, &mut session, &data, tool, &args);
        println!("##### {tool} {}\n{}", o.is_error, o.text);
    }
    let ids: Vec<String> = session
        .state
        .units
        .values()
        .filter(|u| u.owner == claude[0])
        .map(|u| format!("u{}", u.id.0))
        .chain(
            session
                .state
                .buildings
                .values()
                .filter(|b| b.owner == claude[0])
                .map(|b| format!("b{}", b.id.0)),
        )
        .collect();
    for id in ids
        .iter()
        .filter(|i| std::env::var("ALL").is_ok() || i.starts_with('b'))
        .take(3)
    {
        let o = tools::call(
            &mut seat,
            &mut session,
            &data,
            "inspect",
            &json!({"id": id}),
        );
        println!("##### inspect {id} {}\n{}", o.is_error, o.text);
    }
}

#[test]
#[ignore]
fn peek_catalog() {
    let data = GameData::load_test();
    let opts = HostOptions {
        map: "arabia".into(),
        players: vec!["claude".into(), "ave:medium".into()],
        seed: 3,
        port: 0,
        max_rounds: 30,
        age: Age::Dark,
        victory: VictoryCondition::Conquest,
        maps_dir: concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps").into(),
        options: Default::default(),
        save: None,
    };
    let (config, map, claude) = setup(&opts, &data).unwrap();
    let (state, _) = setup_match(config, &map, &data).unwrap();
    let mut session = GameSession::new(state, None);
    let mut seat = Seat::new(claude[0], 3);
    for topic in std::env::var("TOPICS")
        .unwrap_or("units,buildings,techs,terrain,civs,knights".into())
        .split(',')
    {
        let o = tools::call(
            &mut seat,
            &mut session,
            &data,
            "catalog",
            &json!({"topic": topic}),
        );
        println!("##### {topic} {}\n{}", o.is_error, o.text);
    }
}
