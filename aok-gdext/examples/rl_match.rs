//! A whole match between an RL seat and the scripted AI, through the game's own code
//! (`Frontend`, `RlLink`) and the real sidecar (`python -m aokrl.serve`, the GPU): checks that a
//! checkpoint plays in the game as it does in training.
//!
//!     cargo run --release -p aok-gdext --example rl_match -- [MODEL_FILE] [MAP] [AI] [SEED] [AGE] [SAVE]
//!
//! MODEL_FILE is in Assets/rl_models (default agincourt-2026.pt); its round limit and observation
//! switches come from its models.json entry, as in the game. AI is PERSONALITY:DIFFICULTY
//! (default attila:hard); AGE dark|feudal|castle|imperial (default castle). The RL seat is
//! player 0, the AI player 1. SAVE, if given, is a path `DIR/NAME.aok`: the match's action log is
//! written there as the game's own saves are, with `NAME.rl.json` beside it.

#![allow(clippy::float_arithmetic)] // timings for the report; the engine is not touched

use aok_engine::data::{Age, CivId, ExperimentFlags, GameData, MapId};
use aok_engine::state::{
    AiPersonality, Difficulty, MatchConfig, MatchMode, PlayerConfig, PlayerId, VictoryCondition,
};
use aok_gdext::frontend::Frontend;
use aok_gdext::rl::RlSeatSpec;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize, default: &str| args.get(i).cloned().unwrap_or_else(|| default.into());
    let (file, map, ai, seed) = (
        arg(0, "agincourt-2026.pt"),
        arg(1, "agincourt"),
        arg(2, "attila:hard"),
        arg(3, "1").parse::<u64>().map_err(|e| e.to_string())?,
    );
    let age = match arg(4, "castle").as_str() {
        "dark" => Age::Dark,
        "feudal" => Age::Feudal,
        "imperial" => Age::Imperial,
        _ => Age::Castle,
    };
    let root = std::fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .map_err(|e| e.to_string())?;
    let (personality, difficulty) = ai.split_once(':').ok_or("AI is PERSONALITY:DIFFICULTY")?;
    let personality = match personality {
        "attila" => AiPersonality::Attila,
        "turtle" => AiPersonality::Turtle,
        _ => AiPersonality::Ave,
    };
    let difficulty = match difficulty {
        "easy" => Difficulty::Easy,
        "medium" => Difficulty::Medium,
        _ => Difficulty::Hard,
    };
    let player = |civ, ai: bool| PlayerConfig {
        civ,
        is_ai: ai,
        personality: ai.then_some(personality),
        difficulty: ai.then_some(difficulty),
        ai_cheats: Default::default(),
        team: 0,
        start_position: None,
    };
    let config = MatchConfig {
        match_id: seed,
        seed,
        mode: MatchMode::Hotseat,
        map_id: Some(MapId::new(&map)),
        map_seed: 0,
        player_configs: vec![player(CivId::Franks, false), player(CivId::Franks, true)],
        starting_age: age,
        victory_condition: VictoryCondition::Conquest,
        blackmap: true,
        fog_of_war: true,
        heroes_enabled: true,
        civ_specials: true,
        random_events: false,
        bonus_units: false,
        garrison_bonus: false,
        building_attacks: false,
        tc_walls: false,
        wrap_map: false,
        hero_conversion: false,
        experiments: ExperimentFlags::EMPTY,
        mission: None,
        first_player: None,
    };
    let text =
        std::fs::read_to_string(root.join(format!("Maps/{map}.txt"))).map_err(|e| e.to_string())?;
    let data = Arc::new(GameData::load_test());
    let mut f = Frontend::new_match(data, config, &map, &text)?.0;
    // The model's entry in models.json, as the game reads it (frontend/session.gd).
    let models: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("Assets/rl_models/models.json"))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let entry = models["models"]
        .as_array()
        .and_then(|ms| ms.iter().find(|m| m["file"] == file.as_str()))
        .ok_or_else(|| format!("{file} is not in models.json"))?;
    let max_rounds = entry["map_max_rounds"][&map]
        .as_u64()
        .or_else(|| entry["max_rounds"].as_u64())
        .unwrap_or(100) as u32;
    let spec = RlSeatSpec {
        player: 0,
        model: root
            .join("Assets/rl_models")
            .join(&file)
            .display()
            .to_string(),
        max_rounds,
        obs_version: 2,
        score_globals: true,
        mode_globals: true,
        option_globals: entry["option_globals"].as_bool().unwrap_or(false),
        search_k: entry["search_k"].as_u64().unwrap_or(0) as u32,
        critic: entry["critic"]
            .as_str()
            .map(|c| root.join("Assets/rl_models").join(c).display().to_string()),
        root_explore: entry["root_explore"].as_u64().map(|n| n as u32),
        lookahead_rounds: entry["lookahead_rounds"].as_u64().map(|n| n as u32),
        lookahead_rounds_fog: entry["lookahead_rounds_fog"].as_u64().map(|n| n as u32),
        max_replans_per_turn: entry["max_replans_per_turn"].as_i64().map(|n| n as i32),
    };
    let python = root.join(".venv/bin/python").display().to_string();
    let package = root.join("aok-rl/python").display().to_string();
    f.host_rl(&python, &package, &[spec])?;
    let start = Instant::now();
    let (mut decisions, mut refused, mut thinking) = (0u32, 0u32, Duration::ZERO);
    let mut asked = None;
    while f.session.state.outcome.is_none() && f.session.state.round_number <= max_rounds {
        if !f.is_ai_turn() {
            return Err("a human seat is to act: the RL seat was dropped".into());
        }
        let rl = f.is_rl_seat(f.session.state.active_player);
        let step = f.ai_step().ok_or("no seat to play")?;
        if let Some(e) = step.failure {
            return Err(e);
        }
        match (rl, &step.command) {
            (true, None) => {
                asked.get_or_insert_with(Instant::now);
                std::thread::sleep(Duration::from_millis(1));
            }
            (true, Some(_)) => {
                decisions += 1;
                refused += u32::from(step.refused.is_some());
                if let Some(t) = asked.take() {
                    thinking += t.elapsed();
                }
            }
            _ => {}
        }
    }
    if let Some(out) = args.get(5) {
        std::fs::write(out, f.save()).map_err(|e| format!("{out}: {e}"))?;
        let rl = serde_json::json!([{
            "player": 0, "file": file, "elo": entry["elo"], "max_rounds": max_rounds,
        }]);
        let rl_path = out.strip_suffix(".aok").unwrap_or(out).to_owned() + ".rl.json";
        std::fs::write(&rl_path, rl.to_string()).map_err(|e| format!("{rl_path}: {e}"))?;
        println!("saved {out}");
    }
    let s = &f.session.state;
    let result = match &s.outcome {
        Some(o) if o.winner == PlayerId(0) => "the RL seat won",
        Some(_) => "the AI won",
        None => "a draw (round limit)",
    };
    println!(
        "{file} vs {ai} on {map}, seed {seed}: {result} in round {}; {decisions} RL decisions \
         ({refused} refused), {:.1} ms per decision on average, {:.1} s in all",
        s.round_number,
        thinking.as_secs_f64() * 1000.0 / f64::from(decisions.max(1)),
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
