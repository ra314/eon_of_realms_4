//! Replays a `.aok` save file and writes one binary observation frame per decision to stdout
//! (JSON header line + raw `cat`, `num`, `globals`, `action_ints`, `action_floats` bytes, matching
//! `aokrl.serve`'s wire format), for fast GPU policy/value diagnostics on human replays.
//!
//! Usage: replay_states GAME.aok [MAX_ROUND] [MAX_ROUNDS_LIMIT]

use aok_engine::command::Command;
use aok_engine::data::{ExperimentFlags, GameData};
use aok_engine::mutation::apply_command;
use aok_engine::query::legal_commands;
use aok_engine::replay::ActionLog;
use aok_engine::serial;
use aok_engine::state::PlayerId;
use aok_rl::encode::Extras;
use aok_rl::seat::{PolicySeat, SeatSettings};
use serde_json::json;
use std::io::{BufWriter, Write};

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0xf) as usize] as char);
    }
    out
}

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let starts_mode = args.peek().map(|s| s == "--starts").unwrap_or(false);
    if starts_mode {
        args.next();
    }
    let path = args
        .next()
        .expect("usage: replay_states [--starts] GAME.aok [MAX_ROUND] [MAX_ROUNDS_LIMIT]");
    let max_round: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(u32::MAX);
    let max_rounds_limit: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(150);

    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let log: ActionLog = serial::decode(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
    let data = GameData::load(ExperimentFlags::EMPTY).unwrap_or_else(|e| panic!("{e}"));
    let mut state = log.seed_state.clone();

    if starts_mode {
        let mut out = BufWriter::new(std::io::stdout().lock());
        let mut prev_turn = (u32::MAX, u8::MAX);
        for (idx, e) in log.entries.iter().enumerate() {
            if e.round > max_round {
                break;
            }
            let cur_turn = (state.round_number, state.active_player.0);
            if cur_turn != prev_turn {
                prev_turn = cur_turn;
                let gs_bytes = serial::encode(&state);
                let snap = json!({
                    "seed": (idx as u64).wrapping_add(1),
                    "entry": 0,
                    "actions": [],
                    "check": "",
                    "state_hex": hex_encode(&gs_bytes),
                });
                writeln!(out, "{snap}").unwrap();
            }
            if let Err(err) = apply_command(&mut state, &data, &e.command) {
                eprintln!("error at seq {}: {:?}", e.sequence, err);
                break;
            }
        }
        out.flush().unwrap();
        return;
    }

    let settings = SeatSettings {
        obs_version: 2,
        obs_size: 32,
        max_rounds: max_rounds_limit,
        max_commands_per_turn: 200,
        extras: Extras {
            score_globals: true,
            mode_globals: true,
            option_globals: true,
        },
    };
    let mut seats: Vec<PolicySeat> = (0..state.players.len())
        .map(|i| PolicySeat::new(PlayerId(i as u8), settings, 12345 ^ (i as u64)))
        .collect();

    let mut out = BufWriter::new(std::io::stdout().lock());
    let mut turn_step = 0u32;
    let mut prev_turn = (u32::MAX, u8::MAX);

    for e in &log.entries {
        if e.round > max_round {
            break;
        }
        let pid = state.active_player.0 as usize;
        if (state.round_number, state.active_player.0) != prev_turn {
            prev_turn = (state.round_number, state.active_player.0);
            turn_step = 0;
        }
        let is_wait = matches!(e.command, Command::Wait { .. });
        if !is_wait {
            // `legal_commands` on full state matches `belief_state` when Fog is OFF; for Fog ON,
            // `belief_state` also matches `decide`'s command ordering.
            let belief = seats[pid].belief_state(&state, &data);
            let mut cmds = legal_commands(&belief, &data);
            cmds.retain(|c| !matches!(c, Command::Wait { .. }));
            if let Some(d) = seats[pid].decide(&state, &data) {
                let p = &d.planes;
                let hw = (p.width * p.height).max(1);
                let a = d.num_actions.max(1);
                let descs: Vec<String> = cmds.iter().map(|c| format!("{c:?}")).collect();
                let taken_debug = format!("{:?}", e.command);
                let taken_idx = descs.iter().position(|x| x == &taken_debug);
                let pl = &state.players[pid];
                let header = json!({
                    "seq": e.sequence,
                    "round": state.round_number,
                    "player": pid,
                    "turn_step": turn_step,
                    "age": format!("{:?}", pl.age),
                    "food": pl.food,
                    "gold": pl.gold,
                    "income": pl.turn_income,
                    "cmd_debug": taken_debug,
                    "taken_idx": taken_idx,
                    "descs": descs,
                    "cat": [p.cat.len() / hw, p.height, p.width],
                    "num": [p.num.len() / hw, p.height, p.width],
                    "globals": p.globals.len(),
                    "actions": d.num_actions,
                    "ints": d.action_ints.len() / a,
                    "floats": d.action_floats.len() / a,
                });
                let hdr_bytes = serde_json::to_vec(&header).unwrap();
                out.write_all(&hdr_bytes).unwrap();
                out.write_all(b"\n").unwrap();
                out.write_all(&p.cat).unwrap();
                out.write_all(&p.num).unwrap();
                for x in &p.globals {
                    out.write_all(&x.to_le_bytes()).unwrap();
                }
                for x in &d.action_ints {
                    out.write_all(&x.to_le_bytes()).unwrap();
                }
                for x in &d.action_floats {
                    out.write_all(&x.to_le_bytes()).unwrap();
                }
                // Consume the pending decision in PolicySeat so turn_commands increments.
                let _ = seats[pid].take(taken_idx.unwrap_or(0));
            }
            turn_step += 1;
        }
        if let Err(err) = apply_command(&mut state, &data, &e.command) {
            eprintln!("error at seq {}: {:?}", e.sequence, err);
            break;
        }
    }
    out.flush().unwrap();
}
