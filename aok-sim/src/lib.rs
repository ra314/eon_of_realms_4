//! Headless AI-vs-AI matches (ARCHITECTURE.md §14.9): no Godot, no network. One function plays
//! one match from a seed; the binary runs many in parallel and writes a line of JSON for each.

#![allow(clippy::float_arithmetic)] // timing statistics only

use aok_engine::ai::{AiData, AiPlayer, Refusal};
use aok_engine::command::Command;
use aok_engine::data::map::MapFile;
use aok_engine::data::map_gen::{MapGenParams, MapStyle, generate};
use aok_engine::data::{Age, CivId, ExperimentFlags, GameData, MapId};
use aok_engine::mutation::setup_match;
use aok_engine::replay::GameSession;
use aok_engine::state::game_state::VictoryCondition;
use aok_engine::state::{
    AiCheats, AiPersonality, Difficulty, MatchConfig, MatchMode, PlayerConfig, PlayerId,
};
use serde::Serialize;
use std::time::Instant;

pub mod tune;

/// Commands in one turn at most; more is a stall (the AI never ends its turn).
pub const MAX_COMMANDS_PER_TURN: u32 = 600;

#[derive(Clone, Debug, PartialEq)]
pub enum MapChoice {
    /// A file in `Maps/`, by name.
    Named(String),
    /// A procedural map of a style, from the match seed.
    Random { style: MapStyle, side: u16 },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Seat {
    pub civ: CivId,
    #[serde(serialize_with = "debug_str")]
    pub personality: AiPersonality,
    #[serde(serialize_with = "debug_str")]
    pub difficulty: Difficulty,
    pub cheats: (i16, i16),
}

fn debug_str<T: std::fmt::Debug, S: serde::Serializer>(v: &T, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&format!("{v:?}"))
}

#[derive(Clone, Debug)]
pub struct MatchSpec {
    pub seed: u64,
    pub map: MapChoice,
    pub seats: Vec<Seat>,
    /// Played until the match ends or this round is over; then it is a draw.
    pub max_rounds: u32,
    pub starting_age: Age,
    pub victory: VictoryCondition,
    /// Print each turn's commands and each player's holdings to stderr.
    pub trace: bool,
    /// Optional rules switched on (`--options`).
    pub options: MatchOptions,
}

/// The opt-in match rules a simulated match may switch on.
#[derive(Clone, Copy, Debug, Default)]
pub struct MatchOptions {
    pub garrison_bonus: bool,
    pub building_attacks: bool,
    pub tc_walls: bool,
    pub wrap_map: bool,
    pub hero_conversion: bool,
}

impl MatchOptions {
    /// From a comma-separated list: `garrison`, `fire`, `walls`, `wrap`, `convert`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut o = Self::default();
        for name in text.split(',').filter(|s| !s.is_empty()) {
            match name {
                "garrison" => o.garrison_bonus = true,
                "fire" => o.building_attacks = true,
                "walls" => o.tc_walls = true,
                "wrap" => o.wrap_map = true,
                "convert" => o.hero_conversion = true,
                _ => return Err(format!("unknown option {name:?}")),
            }
        }
        Ok(o)
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SeatReport {
    pub score: u16,
    pub defeated_round: Option<u32>,
    pub units: u32,
    pub buildings: u32,
    pub age: String,
    pub ruins: u8,
    pub commands: u32,
    /// How often the AI did things worth tracking: Castles and Wonders placed, Market hires,
    /// Monks trained, relics donated, conversions tried.
    pub uses: Uses,
    /// The AI's thinking time per turn, in milliseconds.
    pub mean_turn_ms: f64,
    pub max_turn_ms: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Uses {
    pub castles: u32,
    pub wonders: u32,
    pub market_hires: u32,
    pub monks: u32,
    pub relics_donated: u32,
    pub conversions: u32,
}

impl Uses {
    fn count(&mut self, s: &aok_engine::state::GameState, data: &GameData, cmd: &Command) {
        use aok_engine::data::building::BuildingKind;
        match cmd {
            Command::BuildBuilding {
                kind: BuildingKind::Castle,
                ..
            } => self.castles += 1,
            Command::BuildBuilding {
                kind: BuildingKind::Wonder,
                ..
            } => self.wonders += 1,
            Command::TrainUnit { building_id, kind } => {
                if s.buildings
                    .get(building_id)
                    .is_some_and(|b| b.kind == BuildingKind::Market)
                {
                    self.market_hires += 1;
                }
                if data.units[kind].heal_amount > 0 {
                    self.monks += 1;
                }
            }
            Command::DonateRelic { .. } => self.relics_donated += 1,
            Command::Convert { .. } => self.conversions += 1,
            _ => {}
        }
    }

    pub fn add(&mut self, o: &Uses) {
        self.castles += o.castles;
        self.wonders += o.wonders;
        self.market_hires += o.market_hires;
        self.monks += o.monks;
        self.relics_donated += o.relics_donated;
        self.conversions += o.conversions;
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct MatchReport {
    pub seed: u64,
    pub map: String,
    pub seats: Vec<Seat>,
    /// `None` for a draw (the round limit).
    pub winner: Option<u8>,
    pub ranking: Vec<u8>,
    pub rounds: u32,
    pub per_seat: Vec<SeatReport>,
    /// What went wrong: commands the engine refused although the AI's own view allowed them
    /// not, stalls, setup errors. Empty when healthy.
    pub failures: Vec<String>,
    /// Commands refused because of something the AI could not see (fair play, not a bug).
    pub hidden_refusals: u32,
}

/// The map for a spec: a named file under `maps_dir`, or a generated one.
pub fn load_map(spec: &MatchSpec, maps_dir: &str, data: &GameData) -> Result<MapFile, String> {
    match &spec.map {
        MapChoice::Named(name) => {
            let path = format!("{maps_dir}/{name}.txt");
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
            MapFile::from_json(MapId::new(name), &text, data).map_err(|e| format!("{name}: {e}"))
        }
        MapChoice::Random { style, side } => generate(
            spec.seed,
            MapGenParams {
                width: *side,
                height: *side,
                players: spec.seats.len() as u8,
                style: *style,
                roads: true,
            },
            data,
        )
        .map_err(|e| format!("map generation: {e}")),
    }
}

/// The match configuration of a spec: every seat an AI, fog and blackmap on, the spec's
/// optional rules.
pub fn match_config(spec: &MatchSpec, map: &MapFile) -> MatchConfig {
    MatchConfig {
        match_id: spec.seed,
        seed: spec.seed,
        mode: MatchMode::SinglePlayerScenario,
        map_id: Some(map.id.clone()),
        map_seed: spec.seed,
        player_configs: spec
            .seats
            .iter()
            .map(|s| PlayerConfig {
                civ: s.civ,
                is_ai: true,
                personality: Some(s.personality),
                difficulty: Some(s.difficulty),
                ai_cheats: AiCheats {
                    income_bonus: s.cheats.0,
                    unit_cap_bonus: s.cheats.1,
                },
                team: 0,
                start_position: None,
            })
            .collect(),
        starting_age: spec.starting_age,
        victory_condition: spec.victory,
        blackmap: true,
        fog_of_war: true,
        heroes_enabled: true,
        civ_specials: true,
        random_events: true,
        bonus_units: false,
        garrison_bonus: spec.options.garrison_bonus,
        building_attacks: spec.options.building_attacks,
        tc_walls: spec.options.tc_walls,
        wrap_map: spec.options.wrap_map,
        hero_conversion: spec.options.hero_conversion,
        experiments: ExperimentFlags::EMPTY,
        mission: None,
        first_player: None,
    }
}

/// Plays one match between AIs and reports how it went.
pub fn play_match(spec: &MatchSpec, map: &MapFile, data: &GameData, ai: &AiData) -> MatchReport {
    play_match_with(spec, map, data, &vec![ai; spec.seats.len()])
}

/// `play_match` with each seat's weights from its own `AiData`: a candidate against the
/// shipped weights when tuning (§14.10).
pub fn play_match_with(
    spec: &MatchSpec,
    map: &MapFile,
    data: &GameData,
    ais: &[&AiData],
) -> MatchReport {
    let mut report = MatchReport {
        seed: spec.seed,
        map: map.id.to_string(),
        seats: spec.seats.clone(),
        winner: None,
        ranking: Vec::new(),
        rounds: 0,
        per_seat: vec![SeatReport::default(); spec.seats.len()],
        failures: Vec::new(),
        hidden_refusals: 0,
    };
    let config = match_config(spec, map);
    let state = match setup_match(config, map, data) {
        Ok((s, _)) => s,
        Err(e) => {
            report.failures.push(format!("setup: {e}"));
            return report;
        }
    };
    let mut session = GameSession::new(state, None);
    let mut players: Vec<AiPlayer> = (0..spec.seats.len())
        .map(|i| AiPlayer::for_seat(&session.state, PlayerId(i as u8), ais[i]).expect("AI seat"))
        .collect();
    let mut turn_ms: Vec<Vec<f64>> = vec![Vec::new(); spec.seats.len()];
    while session.state.outcome.is_none() && session.state.round_number <= spec.max_rounds {
        let seat = session.state.active_player.index();
        let round = session.state.round_number;
        let mut thinking = 0.0;
        let mut commands = 0;
        loop {
            let t = Instant::now();
            let cmd = players[seat].next_command(&session.state, data);
            thinking += t.elapsed().as_secs_f64() * 1000.0;
            commands += 1;
            let ends = cmd == Command::EndTurn;
            if spec.trace && !ends {
                eprintln!("  r{round} p{seat}: {}", describe(&session.state, &cmd));
            }
            let mut uses = Uses::default();
            uses.count(&session.state, data, &cmd);
            match session.submit(data, cmd.clone()) {
                Ok(_) => report.per_seat[seat].uses.add(&uses),
                Err(e) => {
                    // A refused command changes nothing: this is the state the AI chose it for.
                    match players[seat].refused(&session.state, data, &cmd) {
                        Refusal::Hidden => report.hidden_refusals += 1,
                        Refusal::Bug => report
                            .failures
                            .push(format!("round {round} seat {seat}: refused {cmd:?}: {e}")),
                    }
                    if ends {
                        break;
                    }
                }
            }
            if ends || session.state.outcome.is_some() {
                break;
            }
            if commands >= MAX_COMMANDS_PER_TURN {
                report.failures.push(format!(
                    "round {round} seat {seat}: stalled after {commands} commands"
                ));
                if session.submit(data, Command::EndTurn).is_err() {
                    report.failures.push("could not end a stalled turn".into());
                    return report;
                }
                break;
            }
        }
        turn_ms[seat].push(thinking);
        if spec.trace {
            eprintln!("{}", holdings(&session.state, PlayerId(seat as u8)));
        }
        report.per_seat[seat].commands += commands;
    }
    let s = &session.state;
    report.rounds = s.round_number.min(spec.max_rounds);
    if let Some(o) = &s.outcome {
        report.winner = Some(o.winner.0);
        report.ranking = o.ranking.iter().map(|p| p.0).collect();
    }
    for (i, r) in report.per_seat.iter_mut().enumerate() {
        let p = &s.players[i];
        r.score = p.score.total;
        r.defeated_round = p.defeated_round;
        r.units = s.units.values().filter(|u| u.owner == p.id).count() as u32;
        r.buildings = s.buildings.values().filter(|b| b.owner == p.id).count() as u32;
        r.age = format!("{:?}", p.age);
        r.ruins = p.ruins_explored;
        let t = &turn_ms[i];
        r.mean_turn_ms = if t.is_empty() {
            0.0
        } else {
            t.iter().sum::<f64>() / t.len() as f64
        };
        r.max_turn_ms = t.iter().copied().fold(0.0, f64::max);
    }
    report
}

/// A command in a few words, for traces.
fn describe(s: &aok_engine::state::GameState, cmd: &Command) -> String {
    let unit = |id: &aok_engine::state::UnitId| {
        s.units
            .get(id)
            .map_or("?".to_string(), |u| u.kind.to_string())
    };
    match cmd {
        Command::MoveUnit { unit_id, path } => {
            format!(
                "move {} to {:?}",
                unit(unit_id),
                path.last().map(|p| (p.x, p.y))
            )
        }
        Command::Attack {
            attacker_id,
            target,
        } => format!("{} attacks {target:?}", unit(attacker_id)),
        Command::BuildBuilding { kind, pos, .. } => {
            format!("build {kind:?} at ({}, {})", pos.x, pos.y)
        }
        Command::TrainUnit { kind, .. } => format!("train {kind}"),
        Command::StartResearch { tech_id, .. } => format!("research {tech_id}"),
        other => format!("{other:?}"),
    }
}

/// A player's resources, units and buildings, for traces.
fn holdings(s: &aok_engine::state::GameState, p: PlayerId) -> String {
    let mut units = std::collections::BTreeMap::new();
    for u in s.units.values().filter(|u| u.owner == p) {
        *units.entry(u.kind.to_string()).or_insert(0) += 1;
    }
    let mut buildings = std::collections::BTreeMap::new();
    for b in s.buildings.values().filter(|b| b.owner == p) {
        *buildings.entry(format!("{:?}", b.kind)).or_insert(0) += 1;
    }
    let q = s.player(p);
    format!(
        "p{} {:?} food {} gold {} cap {} | {:?} | {:?}",
        p.0, q.age, q.food, q.gold, q.unit_cap, units, buildings
    )
}

/// Parses `random:<style>[:<side>]` or a map name.
pub fn parse_map(s: &str) -> Result<MapChoice, String> {
    let Some(rest) = s.strip_prefix("random:") else {
        return Ok(MapChoice::Named(s.to_owned()));
    };
    let (style, side) = rest.split_once(':').unwrap_or((rest, "40"));
    let style = MapStyle::ALL
        .into_iter()
        .find(|m| m.name().replace(' ', "").eq_ignore_ascii_case(style))
        .ok_or_else(|| format!("unknown map style {style}"))?;
    let side = side.parse().map_err(|_| format!("bad map side {side}"))?;
    Ok(MapChoice::Random { style, side })
}

/// Parses `attila:hard`, `turtle`, `ave:easy:franks`. This game's own AIs are `attila`,
/// `turtle`, `ave` (or `attila-eon`, ...) and `boomer`; the DS ports are `attila-ds`,
/// `turtle-ds` and `ave-ds`.
pub fn parse_seat(s: &str, default_civ: CivId) -> Result<Seat, String> {
    let mut parts = s.split(':');
    let personality = match parts.next().unwrap_or("").to_ascii_lowercase().as_str() {
        "attila" | "attila-eon" => AiPersonality::Attila,
        "turtle" | "turtle-eon" => AiPersonality::Turtle,
        "ave" | "ave-eon" => AiPersonality::Ave,
        "boomer" => AiPersonality::Boomer,
        "attila-ds" => AiPersonality::DsAttila,
        "turtle-ds" => AiPersonality::DsTurtle,
        "ave-ds" => AiPersonality::DsAve,
        other => return Err(format!("unknown personality {other}")),
    };
    let difficulty = match parts.next().map(|d| d.to_ascii_lowercase()) {
        None => Difficulty::Medium,
        Some(d) => match d.as_str() {
            "easy" => Difficulty::Easy,
            "medium" => Difficulty::Medium,
            "hard" => Difficulty::Hard,
            other => return Err(format!("unknown difficulty {other}")),
        },
    };
    let civ = match parts.next() {
        None => default_civ,
        Some(c) => CivId::from_name(&c.to_ascii_uppercase()).ok_or(format!("unknown civ {c}"))?,
    };
    Ok(Seat {
        civ,
        personality,
        difficulty,
        cheats: (0, 0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> GameData {
        GameData::load_test()
    }

    fn seats(a: &str, b: &str) -> Vec<Seat> {
        vec![
            parse_seat(a, CivId::Franks).unwrap(),
            parse_seat(b, CivId::Britons).unwrap(),
        ]
    }

    /// The CI smoke test (§14.9): short matches with every personality, on a shipped map and a
    /// generated one; the engine must accept every command and no turn may stall.
    #[test]
    fn short_ai_matches_run_clean() {
        let data = data();
        let ai = AiData::shipped();
        let maps = concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps");
        let specs = [
            ("arabia", "attila:medium", "turtle:medium"),
            ("random:continental:30", "ave:hard", "attila:easy"),
            ("random:highlands:30", "turtle:easy", "ave:medium"),
        ];
        for (seed, (map, a, b)) in (1..).zip(specs) {
            let spec = MatchSpec {
                seed,
                map: parse_map(map).unwrap(),
                seats: seats(a, b),
                max_rounds: 12,
                starting_age: Age::Dark,
                victory: VictoryCondition::Conquest,
                trace: false,
                options: MatchOptions::default(),
            };
            let m = load_map(&spec, maps, &data).unwrap();
            let r = play_match(&spec, &m, &data, &ai);
            assert!(r.failures.is_empty(), "{map} {a} vs {b}: {:#?}", r.failures);
            for (i, s) in r.per_seat.iter().enumerate() {
                assert!(s.buildings > 0, "{map}: seat {i} built nothing");
            }
        }
    }

    /// The DS ports (`ai::ds`): full-length matches against each other and this game's AIs; the
    /// engine must accept every command, no turn may stall, and a match must replay the same.
    #[test]
    fn ds_ai_matches_run_clean_and_replay() {
        let data = data();
        let ai = AiData::shipped();
        let maps = concat!(env!("CARGO_MANIFEST_DIR"), "/../Maps");
        let specs = [
            ("arabia", "attila-ds:hard", "ave:medium"),
            ("random:continental:30", "ave-ds:medium", "turtle-ds:easy"),
            ("random:highlands:30", "turtle-ds:hard", "attila-ds:easy"),
        ];
        for (seed, (map, a, b)) in (1..).zip(specs) {
            let spec = MatchSpec {
                seed,
                map: parse_map(map).unwrap(),
                seats: seats(a, b),
                max_rounds: 60,
                starting_age: Age::Dark,
                victory: VictoryCondition::Conquest,
                trace: false,
                options: MatchOptions::default(),
            };
            let m = load_map(&spec, maps, &data).unwrap();
            let r = play_match(&spec, &m, &data, &ai);
            assert!(r.failures.is_empty(), "{map} {a} vs {b}: {:#?}", r.failures);
            for (i, s) in r.per_seat.iter().enumerate() {
                assert!(
                    s.buildings > 0 || s.defeated_round.is_some(),
                    "{map}: seat {i} built nothing"
                );
            }
            let again = play_match(&spec, &m, &data, &ai);
            let key = |r: &MatchReport| {
                r.per_seat
                    .iter()
                    .map(|s| (s.score, s.units, s.commands))
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                key(&r),
                key(&again),
                "{map} {a} vs {b} did not replay the same"
            );
        }
    }

    #[test]
    fn a_match_replays_the_same_from_its_seed() {
        let data = data();
        let ai = AiData::shipped();
        let spec = MatchSpec {
            seed: 7,
            map: parse_map("random:desert:30").unwrap(),
            seats: seats("attila:hard", "ave:hard"),
            max_rounds: 8,
            starting_age: Age::Feudal,
            victory: VictoryCondition::Conquest,
            trace: false,
            options: MatchOptions::default(),
        };
        let m = load_map(&spec, "", &data).unwrap();
        let a = play_match(&spec, &m, &data, &ai);
        let b = play_match(&spec, &m, &data, &ai);
        assert_eq!(
            serde_json::to_string(
                &a.per_seat
                    .iter()
                    .map(|s| (s.score, s.units, s.commands))
                    .collect::<Vec<_>>()
            )
            .unwrap(),
            serde_json::to_string(
                &b.per_seat
                    .iter()
                    .map(|s| (s.score, s.units, s.commands))
                    .collect::<Vec<_>>()
            )
            .unwrap()
        );
    }
}
