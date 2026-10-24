//! End to end: the MCP relay talks to a `Link` over TCP while the match runs, as Claude Code and
//! the game do; a scripted player stands in for Claude.

use aok_claude::host::{HostOptions, setup};
use aok_claude::link::Link;
use aok_claude::mcp::{Relay, serve};
use aok_engine::ai::{AiData, AiPlayer};
use aok_engine::command::Command;
use aok_engine::data::{Age, GameData};
use aok_engine::mutation::setup_match;
use aok_engine::replay::GameSession;
use aok_engine::state::{PlayerId, VictoryCondition};
use serde_json::{Value, json};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn options(players: &[&str]) -> HostOptions {
    HostOptions {
        map: "arabia".into(),
        players: players.iter().map(|s| s.to_string()).collect(),
        seed: 11,
        port: 0,
        max_rounds: 50,
        age: Age::Dark,
        victory: VictoryCondition::Conquest,
        maps_dir: concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps").into(),
        options: Default::default(),
        save: None,
    }
}

/// Runs the match side: polls the link, plays the AI seats, until `done` or a timeout.
fn host(link: &mut Link, session: &mut GameSession, data: &GameData, done: &mpsc::Receiver<()>) {
    let ai = AiData::shipped();
    let mut ais: Vec<(PlayerId, AiPlayer)> = (0..session.state.players.len())
        .map(|i| PlayerId(i as u8))
        .filter_map(|p| AiPlayer::for_seat(&session.state, p, &ai).map(|a| (p, a)))
        .collect();
    let start = Instant::now();
    while matches!(done.try_recv(), Err(mpsc::TryRecvError::Empty)) {
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "the client never finished"
        );
        link.poll(session, data);
        let active = session.state.active_player;
        if session.state.outcome.is_none()
            && let Some((_, a)) = ais.iter_mut().find(|(p, _)| *p == active)
        {
            for _ in 0..600 {
                let cmd = a.next_command(&session.state, data);
                let end = cmd == Command::EndTurn;
                if session.submit(data, cmd.clone()).is_err() {
                    a.refused(&session.state, data, &cmd);
                    if end {
                        break;
                    }
                }
                if end || session.state.outcome.is_some() {
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn claude_plays_turns_over_tcp() {
    let data = GameData::load_test();
    let (config, map, claude) = setup(&options(&["claude", "ave:easy"]), &data).unwrap();
    let (state, _) = setup_match(config, &map, &data).unwrap();
    let mut session = GameSession::new(state, None);
    let mut link = Link::listen(0, &claude, 11).unwrap();
    let port = link.port();
    let (tx, rx) = mpsc::channel();
    let client = std::thread::spawn(move || {
        let mut relay = Relay::new(port, None, Duration::from_secs(20));
        let mut seen = Vec::new();
        for round in 1..=4 {
            let (brief, err) = relay.call("wait_for_turn", &json!({}));
            assert!(!err, "{brief}");
            assert!(brief.contains("YOUR TURN"), "round {round}: {brief}");
            if round == 1 {
                let (m, err) = relay.call("map", &json!({}));
                assert!(!err && m.contains("Legend"), "{m}");
                let (rules, _) = relay.call("catalog", &json!({"topic": "rules"}));
                assert!(rules.contains("RULES DIGEST"));
                // Found the town where the Villager stands; send the others exploring.
                let (r, _) = relay.call(
                    "act",
                    &json!({"orders": [
                        {"unit": "u1", "build": "TOWN_CENTER", "at": [20, 11]},
                        {"unit": "u2", "toward": [5, 5]},
                    ]}),
                );
                assert!(r.contains("placed b"), "{r}");
                seen.push(r);
            }
            if round == 3 {
                // The Villager stands on the Town Center it built, which blocks training: move it off.
                let (r, _) = relay.call(
                    "act",
                    &json!({"orders": [
                        {"unit": "u1", "toward": [20, 14]},
                        {"building": "b1", "train": "villager"},
                    ]}),
                );
                assert!(r.contains("trained Villager"), "{r}");
                // Out of turn and malformed orders are refused, not fatal.
                let (r, err) = relay.call(
                    "act",
                    &json!({"orders": [{"unit": "u999", "move": [1, 1]}]}),
                );
                assert!(!err && r.contains("NOT DONE"), "{r}");
            }
            let (i, err) = relay.call("inspect", &json!({"id": "u1"}));
            assert!(!err, "{i}");
            let (r, err) = relay.call(
                "end_turn",
                &json!({"notes": format!("plan {round}"), "say": "Good luck!"}),
            );
            assert!(!err && r.contains("Turn ended"), "{r}");
        }
        let (brief, _) = relay.call("wait_for_turn", &json!({}));
        assert!(
            brief.contains("Your notes from last turn: plan 4"),
            "{brief}"
        );
        tx.send(()).unwrap();
        seen
    });
    host(&mut link, &mut session, &data, &rx);
    client.join().unwrap();
    assert!(session.state.round_number >= 5);
    assert!(
        session
            .state
            .buildings
            .values()
            .any(|b| b.owner == PlayerId(0)
                && b.kind == aok_engine::data::building::BuildingKind::TownCenter)
    );
}

#[test]
fn mcp_speaks_json_rpc() {
    let input = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        // Nothing listens on port 1: the call reports it instead of failing.
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "briefing", "arguments": {}}}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "nonsense"}),
    ]
    .iter()
    .map(|v| v.to_string())
    .collect::<Vec<_>>()
    .join("\n");
    let mut out = Vec::new();
    serve(
        input.as_bytes(),
        &mut out,
        Relay::new(1, None, Duration::from_millis(100)),
    )
    .unwrap();
    let replies: Vec<Value> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), 4, "a notification gets no reply");
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "eon");
    let names: Vec<&str> = replies[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "wait_for_turn",
            "briefing",
            "map",
            "inspect",
            "act",
            "end_turn",
            "catalog"
        ]
    );
    assert_eq!(replies[2]["result"]["isError"], true);
    assert!(
        replies[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("No match is serving a Claude seat")
    );
    assert_eq!(replies[3]["error"]["code"], -32601);
}

#[test]
fn a_second_client_gets_the_other_claude_seat() {
    let data = GameData::load_test();
    let (config, map, claude) = setup(&options(&["claude", "claude"]), &data).unwrap();
    let (state, _) = setup_match(config, &map, &data).unwrap();
    let mut session = GameSession::new(state, None);
    let mut link = Link::listen(0, &claude, 11).unwrap();
    let port = link.port();
    let (tx, rx) = mpsc::channel();
    let client = std::thread::spawn(move || {
        let mut one = Relay::new(port, None, Duration::from_secs(20));
        let mut two = Relay::new(port, None, Duration::from_secs(20));
        let (b, _) = one.call("wait_for_turn", &json!({}));
        assert!(b.contains("You are Player 1"), "{b}");
        let (b, _) = two.call("briefing", &json!({}));
        assert!(
            b.contains("You are Player 2") && b.contains("Player 1 (Franks)'s turn"),
            "{b}"
        );
        one.call("end_turn", &json!({}));
        let (r, err) = one.call("act", &json!({"orders": [{"age_up": true}]}));
        assert!(err && r.contains("not your turn"), "{r}");
        let (b, _) = two.call("wait_for_turn", &json!({}));
        assert!(
            b.contains("You are Player 2") && b.contains("YOUR TURN"),
            "{b}"
        );
        tx.send(()).unwrap();
    });
    host(&mut link, &mut session, &data, &rx);
    client.join().unwrap();
}

/// Claude reads what the seat may know: no enemy hidden by the Blackmap shows anywhere.
#[test]
fn hidden_enemies_stay_hidden() {
    use aok_claude::seat::Seat;
    use aok_claude::tools;
    let data = GameData::load_test();
    let (config, map, claude) = setup(&options(&["claude", "ave:easy"]), &data).unwrap();
    let (state, _) = setup_match(config, &map, &data).unwrap();
    let mut session = GameSession::new(state, None);
    let hidden: Vec<String> = session
        .state
        .units
        .values()
        .filter(|u| u.owner != claude[0])
        .map(|u| format!("u{} ", u.id.0))
        .collect();
    assert!(!hidden.is_empty());
    let mut seat = Seat::new(claude[0], 11);
    let brief = tools::call(&mut seat, &mut session, &data, "briefing", &json!({})).text;
    assert!(brief.contains("Enemy units in sight: none"), "{brief}");
    for h in &hidden {
        assert!(!brief.contains(h.as_str()), "{h} leaked:\n{brief}");
    }
    let whole = json!({"x0": 0, "y0": 0, "x1": 200, "y1": 200});
    let m = tools::call(&mut seat, &mut session, &data, "map", &whole).text;
    let grid: String = m
        .lines()
        .filter(|l| l.trim_start().starts_with(char::is_numeric))
        .collect();
    assert!(
        !grid.chars().any(|c| "viacsmhtkwlfgob".contains(c)),
        "enemy glyphs on the map:\n{m}"
    );
    let peek = tools::call(
        &mut seat,
        &mut session,
        &data,
        "inspect",
        &json!({"id": hidden[0].trim()}),
    );
    assert!(peek.is_error, "{}", peek.text);
}
