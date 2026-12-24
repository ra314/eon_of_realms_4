//! A match without Godot (`aok-claude host`): scripted AIs play inline, Claude seats through the
//! `Link`, and every turn is printed. For trying Claude against the AI headless, and for tests.

use crate::link::Link;
use aok_engine::ai::{AiData, AiPlayer};
use aok_engine::command::Command;
use aok_engine::data::map::MapFile;
use aok_engine::data::{Age, CivId, GameData};
use aok_engine::mutation::{setup_match, use_last_town};
use aok_engine::replay::GameSession;
use aok_engine::state::{AiCheats, MatchConfig, PlayerId, VictoryCondition};
use aok_sim::{
    MatchOptions, MatchSpec, Seat as SimSeat, load_map, match_config, parse_map, parse_seat,
};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

pub struct HostOptions {
    pub map: String,
    /// `claude[:civ]` or an aok-sim seat such as `attila:hard[:civ]`.
    pub players: Vec<String>,
    pub seed: u64,
    pub port: u16,
    pub max_rounds: u32,
    pub age: Age,
    pub victory: VictoryCondition,
    pub maps_dir: String,
    pub options: MatchOptions,
    /// Where to write the action log when the match ends (a save the game can load).
    pub save: Option<String>,
}

const CIVS: [CivId; 4] = [
    CivId::Franks,
    CivId::Britons,
    CivId::Saracens,
    CivId::Japanese,
];

/// The config and the Claude seats for `opts`.
pub fn setup(
    opts: &HostOptions,
    data: &GameData,
) -> Result<(MatchConfig, MapFile, Vec<PlayerId>), String> {
    let mut seats = Vec::new();
    let mut claude = Vec::new();
    for (i, s) in opts.players.iter().enumerate() {
        let civ = CIVS[i % CIVS.len()];
        let lower = s.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("claude") {
            claude.push(PlayerId(i as u8));
            // A placeholder AI seat, turned into a Claude seat below.
            let civ = match rest.strip_prefix(':') {
                Some(c) => {
                    CivId::from_name(&c.to_ascii_uppercase()).ok_or(format!("unknown civ {c}"))?
                }
                None => civ,
            };
            seats.push(SimSeat {
                civ,
                personality: aok_engine::state::AiPersonality::Ave,
                difficulty: aok_engine::state::Difficulty::Medium,
                cheats: (0, 0),
            });
        } else {
            seats.push(parse_seat(s, civ)?);
        }
    }
    if claude.is_empty() {
        return Err("no Claude seat: name one player \"claude\"".into());
    }
    let spec = MatchSpec {
        seed: opts.seed,
        map: parse_map(&opts.map)?,
        seats,
        max_rounds: opts.max_rounds,
        starting_age: opts.age,
        victory: opts.victory,
        trace: false,
        options: opts.options,
    };
    let map = load_map(&spec, &opts.maps_dir, data)?;
    let mut config = match_config(&spec, &map);
    for p in &claude {
        let pc = &mut config.player_configs[p.index()];
        pc.is_ai = false;
        pc.personality = None;
        pc.difficulty = None;
        pc.ai_cheats = AiCheats::default();
    }
    Ok((config, map, claude))
}

/// Plays the match to its end, serving the Claude seats on `opts.port`.
pub fn run(opts: &HostOptions, data: &GameData) -> Result<(), String> {
    let (config, map, claude) = setup(opts, data)?;
    let (mut state, _) = setup_match(config, &map, data).map_err(|e| e.to_string())?;
    use_last_town(&mut state);
    let mut session = GameSession::new(state, None);
    let ai_data = AiData::shipped();
    let mut ais: BTreeMap<PlayerId, AiPlayer> = (0..session.state.players.len())
        .map(|i| PlayerId(i as u8))
        .filter_map(|p| AiPlayer::for_seat(&session.state, p, &ai_data).map(|a| (p, a)))
        .collect();
    let mut link = Link::listen(opts.port, &claude, session.state.config.match_id)
        .map_err(|e| format!("cannot listen on 127.0.0.1:{}: {e}", opts.port))?;
    let names: Vec<String> = claude
        .iter()
        .map(|p| format!("Player {}", p.0 + 1))
        .collect();
    eprintln!(
        "Serving {} on 127.0.0.1:{} ({} on {}, seed {}). In Claude Code in this repository, run /play.",
        names.join(", "),
        link.port(),
        opts.players.join(" vs "),
        map.id,
        opts.seed
    );
    let mut over_since: Option<Instant> = None;
    loop {
        let polled = link.poll(&mut session, data);
        for l in polled.log {
            eprintln!("{l}");
        }
        for (p, s) in polled.said {
            eprintln!("Player {} says: {s}", p.0 + 1);
        }
        let s = &session.state;
        if s.outcome.is_some() || s.round_number > opts.max_rounds {
            // Let waiting clients hear the result, then stop.
            let since = *over_since.get_or_insert_with(|| {
                match &s.outcome {
                    Some(o) => eprintln!(
                        "Match over in round {}: Player {} wins.",
                        s.round_number,
                        o.winner.0 + 1
                    ),
                    None => eprintln!("Round limit reached: a draw."),
                }
                Instant::now()
            });
            if since.elapsed() > Duration::from_secs(5) {
                break;
            }
        } else if let Some(ai) = ais.get_mut(&s.active_player) {
            let p = s.active_player;
            let round = s.round_number;
            let mut n = 0;
            loop {
                let cmd = ai.next_command(&session.state, data);
                let ends = cmd == Command::EndTurn;
                if session.submit(data, cmd.clone()).is_err() {
                    ai.refused(&session.state, data, &cmd);
                    if ends {
                        break;
                    }
                }
                n += 1;
                if ends || session.state.outcome.is_some() {
                    break;
                }
                if n >= aok_sim::MAX_COMMANDS_PER_TURN {
                    let _ = session.submit(data, Command::EndTurn);
                    break;
                }
            }
            let q = session.state.player(p);
            eprintln!(
                "Round {round}: Player {} (AI) played {n} commands; {} food, {} gold, score {}.",
                p.0 + 1,
                q.food,
                q.gold,
                q.score.total
            );
            continue;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    if let Some(path) = &opts.save {
        std::fs::write(path, aok_engine::serial::encode(&session.log))
            .map_err(|e| format!("{path}: {e}"))?;
        eprintln!("Saved the match to {path}.");
    }
    Ok(())
}

/// A two-player config on `map` for unit tests: Claude seat 1 against a Medium Ave.
#[cfg(test)]
pub fn spec_for_test(map: &MapFile) -> MatchConfig {
    let data = GameData::load_test();
    let opts = HostOptions {
        map: map.id.to_string(),
        players: vec!["claude".into(), "ave:medium".into()],
        seed: 3,
        port: 0,
        max_rounds: 30,
        age: Age::Dark,
        victory: VictoryCondition::Conquest,
        maps_dir: concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps").into(),
        options: MatchOptions::default(),
        save: None,
    };
    setup(&opts, &data).expect("test setup").0
}
