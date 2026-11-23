//! Replays a save file (`.aok`, the game's whole action log) and writes it as JSON lines, for
//! reviewing human games against the RL model (aok-rl/PLAN-superhuman.md, Phase 0):
//!
//! - `{"t":"cmd", seq, round, player, command, events}` for every accepted command;
//! - `{"t":"turn", round, player, players: [...]}` after each `EndTurn`, with every player's
//!   age, food, gold, income, techs, score and units and buildings by kind;
//! - `{"t":"end", round, outcome}` last.
//!
//! cargo run --release -p aok-rl --example replay_dump -- GAME.aok > GAME.jsonl

use aok_engine::command::Command;
use aok_engine::data::{ExperimentFlags, GameData};
use aok_engine::mutation::apply_command;
use aok_engine::replay::ActionLog;
use aok_engine::serial;
use aok_engine::state::GameState;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn players(state: &GameState) -> Value {
    let mut out = Vec::new();
    for p in &state.players {
        let mut units: BTreeMap<String, u32> = BTreeMap::new();
        let mut unit_hp = 0u64;
        for u in state
            .units
            .values()
            .filter(|u| u.owner == p.id && u.pos.is_some())
        {
            *units.entry(format!("{:?}", u.kind)).or_default() += 1;
            unit_hp += u64::from(u.hp);
        }
        let mut buildings: BTreeMap<String, u32> = BTreeMap::new();
        for b in state.buildings.values().filter(|b| b.owner == p.id) {
            *buildings.entry(format!("{:?}", b.kind)).or_default() += 1;
        }
        out.push(json!({
            "id": p.id,
            "civ": format!("{:?}", p.civ),
            "age": format!("{:?}", p.age),
            "food": p.food,
            "gold": p.gold,
            "income": p.turn_income,
            "techs": p.researched_techs.iter().map(|t| format!("{t:?}")).collect::<Vec<_>>(),
            "pending_research": p.pending_research.as_ref().map(|r| format!("{r:?}")),
            "score": p.score,
            "defeated_round": p.defeated_round,
            "is_ai": p.is_ai,
            "units": units,
            "unit_hp": unit_hp,
            "buildings": buildings,
        }));
    }
    Value::Array(out)
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: replay_dump GAME.aok");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let log: ActionLog = serial::decode(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
    let data = GameData::load(ExperimentFlags::EMPTY).unwrap_or_else(|e| panic!("{e}"));
    let mut state = log.seed_state.clone();
    println!(
        "{}",
        json!({"t": "start", "config": serde_json::to_value(&state.config).unwrap_or(Value::Null),
               "first_player": state.first_player, "players": players(&state)})
    );
    for e in &log.entries {
        let events = match apply_command(&mut state, &data, &e.command) {
            Ok(ev) => ev,
            Err(err) => {
                println!(
                    "{}",
                    json!({"t": "error", "seq": e.sequence, "error": format!("{err:?}")})
                );
                break;
            }
        };
        println!(
            "{}",
            json!({"t": "cmd", "seq": e.sequence, "round": e.round, "player": e.player,
                   "command": e.command, "events": events})
        );
        if matches!(e.command, Command::EndTurn) {
            println!(
                "{}",
                json!({"t": "turn", "round": e.round, "player": e.player, "players": players(&state)})
            );
        }
    }
    println!(
        "{}",
        json!({"t": "end", "round": state.round_number, "outcome": state.outcome})
    );
}
