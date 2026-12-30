//! One match as a turn-based, multi-agent environment (aok-rl/README.md, "The environment").
//!
//! Seats are either `agent` (an outside policy picks each command) or `ai:PERSONALITY:DIFFICULTY`
//! (the scripted AI plays the whole turn inside the environment). The environment runs until an
//! agent seat must choose, and returns that seat's observation and legal actions; `step` applies
//! the chosen action and runs on to the next agent decision, AEC style (like PettingZoo): several
//! agent seats take turns, and each observation says whose it is.
//!
//! Rewards are per seat. An observation carries the reward its seat earned since its previous
//! observation; when the match ends, `Outcome::rewards` carries every seat's last reward.

use crate::action::{encode_actions, find_command};
use crate::encode::{Extras, Ghost, Planes, encode_v2, unit_stats};
use crate::seat::{SearchState, SeatSettings, view};
use aok_engine::ai::{
    AiData, AiPlayer, EnemyMemory, Evaluator, LinearEvaluator, Refusal, belief_state,
};
use aok_engine::command::Command;
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::MapFile;
use aok_engine::data::map::TilePos;
use aok_engine::data::{Age, AgeSet, CivId, GameData, UnitKind};
use aok_engine::mutation::world::refresh_visibility;
use aok_engine::mutation::{apply_command, setup_match};
use aok_engine::prng::PrngState;
use aok_engine::query::legal_commands;
use aok_engine::state::game_state::MIN_UNIT_CAP;
use aok_engine::state::map_state::Taken;
use aok_engine::state::{
    AiPersonality, Difficulty, GameState, PlayerId, Score, UnitId, UnitInstance, VictoryCondition,
    VisibilityMap, VisibilityState,
};
use aok_sim::{MapChoice, MatchOptions, MatchSpec, Seat, load_map, match_config, parse_map};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Commands in one scripted AI turn at most; more is a stall (as in `aok-sim`).
const MAX_AI_COMMANDS: u32 = 600;

/// An episode in progress, as `Env::snapshot` records it and `Env::replay` resumes it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Snapshot {
    pub seed: u64,
    pub entry: usize,
    pub actions: Vec<i64>,
    /// `Env::fingerprint` when it was taken.
    pub check: String,
    /// Resolved per-episode settings so replay stays exact even if marginal weights change.
    #[serde(default)]
    pub age: Option<String>,
    #[serde(default)]
    pub victory: Option<String>,
    #[serde(default)]
    pub fog_of_war: Option<bool>,
    #[serde(default)]
    pub blackmap: Option<bool>,
    #[serde(default)]
    pub heroes: Option<bool>,
    #[serde(default)]
    pub civ_specials: Option<bool>,
    /// Optional serialized `GameState` (`aok_engine::serial::encode`, hex) for human-replay-seeded
    /// RL starts: when set, `Env::replay` loads this exact `GameState` instead of replaying
    /// `actions` from `seed`.
    #[serde(default)]
    pub state_hex: Option<String>,
}

/// The environment's settings, from JSON (Python passes a dict). Every field has a default.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvConfig {
    /// One entry per seat: `"agent"` or `"ai:PERSONALITY[:DIFFICULTY]"`.
    pub seats: Vec<String>,
    /// Maps, one per episode in turn: a file in `maps_dir` by name, or `random:STYLE[:SIDE]`.
    /// `MAP@AGE` always starts that map in that age, instead of one drawn from `age`; a
    /// `/fog` or `/nofog` suffix fixes fog of war and blackmap both for that entry.
    pub maps: Vec<String>,
    /// One weight per entry of `maps`: each episode then draws its entry at random in
    /// proportion to them, instead of in turn. Empty: in turn.
    pub map_weights: Vec<f64>,
    pub maps_dir: String,
    /// Version 1 observations cover a `obs_size × obs_size` grid; larger maps are refused.
    /// Version 2 observations are the map's own size, and `obs_size` is unused.
    pub obs_size: usize,
    /// 1: `encode::encode`; 2: `encode::encode_v2` and the action outcome floats
    /// (aok-rl/NETWORK.md).
    pub obs_version: u8,
    /// The match is a draw after this round (and the Time Limit round count).
    pub max_rounds: u32,
    /// When true, Conquest and Wonder play past `max_rounds` to true completion (or deadlock /
    /// 1000-round safety fuse), while Time Limit still ends at its exact mode round limit.
    pub uncapped_modes: bool,
    /// Territory-coverage deadlock clock for Conquest/Wonder (0 = disabled): draw after this
    /// many consecutive rounds (from round 80+) with fixed building territory and no age/tech/Wonder
    /// progress, or immediately if no alive player can act or produce units.
    pub deadlock_rounds: u32,
    /// `dark`, `feudal`, `castle` or `imperial`; several, comma-separated, for one per episode
    /// at random.
    pub age: String,
    /// Optional weights matching comma-separated `age` entries; empty draws uniformly.
    pub age_weights: Vec<f64>,
    /// `conquest`, `wonder` or `time_limit` (the match ends after `max_rounds`, won by the best
    /// score among the players left: REQUIREMENTS.md §13.6); several, comma-separated, for one
    /// per episode at random.
    pub victory: String,
    /// Optional weights matching comma-separated `victory` entries; empty draws uniformly.
    pub victory_weights: Vec<f64>,
    /// Fog of war: `on`, `off`, or `random` (each episode).
    pub fog_of_war: String,
    /// When `fog_of_war` is `random`, probability in `[0, 1]` that fog is `on` (None = 0.5).
    pub fog_prob: Option<f64>,
    /// Blackmap (unexplored tiles hidden): `on`, `off`, or `random` (each episode).
    pub blackmap: String,
    /// Optional rules, as for `aok-sim --options`: `garrison,fire,walls,wrap`.
    pub options: String,
    /// Heroes: off places a basic unit where each hero would start and disables hero training.
    pub heroes: bool,
    /// When `heroes` is in `random_options`, probability in `[0, 1]` that heroes are on (None = 0.5).
    pub heroes_prob: Option<f64>,
    /// Civilization bonuses (resources, costs, the bonus tech in the score); off makes the
    /// civilizations play alike once heroes are off too.
    pub civ_specials: bool,
    /// When `specials` is in `random_options`, probability in `[0, 1]` that civ specials are on (None = 0.5).
    pub specials_prob: Option<f64>,
    /// Settings drawn on or off for each episode, overriding the fixed ones: a comma-separated
    /// list of `heroes`, `specials` and the `options` names (`garrison,fire,walls,wrap,convert`).
    pub random_options: String,
    /// One civilization per seat by data name (`FRANKS`); empty for random ones each episode.
    pub civs: Vec<String>,
    /// `PERSONALITY:DIFFICULTY` of a scripted AI that shadows each agent seat and says what it
    /// would do (`Observation::expert`), for imitation learning; `step(-1)` plays its choice.
    pub expert: Option<String>,
    /// Agent commands in one turn at most; then the turn is ended for it.
    pub max_commands_per_turn: u32,
    /// Weight of the shaping reward: the change of the hand-written evaluation (§14.7) between
    /// a seat's decisions, which is potential-based and so leaves the best policy unchanged.
    pub shaping: f32,
    /// The personality whose evaluation weights the shaping uses.
    pub shaping_personality: String,
    /// A draw (round limit) rewards `draw_reward + draw_score_weight × (2 × score share − 1)`;
    /// win +1, loss −1.
    pub draw_score_weight: f32,
    /// The fixed part of a draw's reward; below 0 it makes holding out for the round limit cost,
    /// for maps where a draw is otherwise the safe result.
    pub draw_reward: f32,
    /// A loss rewards `−1 + survival_reward × min(rounds survived, T) / T` instead of −1, with T
    /// `reward_rounds`, so holding out longer earns more even in defeat. Below 1, a loss still
    /// earns less than a draw.
    pub survival_reward: f32,
    /// A win rewards `1 + speed_reward × (1 − min(rounds taken, T) / T)` instead of 1, so a
    /// faster win earns more. A win still earns more than any draw or loss.
    pub speed_reward: f32,
    /// The pace T of the survival and speed rewards, in rounds; 0 means `max_rounds`. Set it
    /// near a match's usual length when the round limit is far longer.
    pub reward_rounds: u32,
    /// The pace per entry of `maps`, for maps whose matches differ in length; 0 for an entry
    /// means `reward_rounds`. Empty: `reward_rounds` for all.
    pub map_reward_rounds: Vec<u32>,
    /// The round limit per entry of `maps`, for maps whose matches run longer (a time limit is
    /// decided there too); 0 for an entry means `max_rounds`. Empty: `max_rounds` for all.
    pub map_max_rounds: Vec<u32>,
    /// Weight of the score reward: the change of the seat's score margin (own total minus the
    /// leading enemy's, in thousands) between its decisions. Over a match these add up to the
    /// final margin, so it is zero-sum and pays nothing for a score both sides gain.
    pub score_reward: f32,
    /// Take the score reward back at the match's end, so it only guides: an episode's return is
    /// then its win, draw or loss alone (potential-based shaping, Ng et al. 1999), and a lead
    /// that is never turned into a win earns nothing.
    pub score_potential: bool,
    /// Compute and attach the multi-source weighted Dijkstra territorial & resource-control
    /// potential `Observation::territory_phi` ∈ [-1, +1] for Python-side decaying PBRS.
    pub territory_obs: bool,
    /// Also encode each decision's true state, nothing hidden, as `Observation::critic_planes`
    /// (version 2 only): input for a critic that sees everything while the policy sees its own
    /// view (aok-rl/PLAN-superhuman.md, Phase 1). Training only: the policy never sees it.
    pub critic_full: bool,
    /// Economy reward: at the first decision of each of its turns an agent seat earns
    /// `income_reward × its income this turn (food + gold) / 1000`, so an episode's return
    /// grows with the income summed over the match: an agent trained on it builds its economy
    /// early and fast (aok-rl/PLAN-superhuman.md, the economy agent).
    pub income_reward: f32,
    /// The win, draw or loss reward (with its speed, survival and draw terms) is multiplied by
    /// this; 0 leaves only the shaping, score and income rewards.
    pub result_scale: f32,
    /// Append the score features (`encode::SCORE_GLOBALS`) to the globals.
    pub score_globals: bool,
    /// Append the match-settings features (`encode::MODE_GLOBALS`) to the globals.
    pub mode_globals: bool,
    /// Append the match-options features (`encode::OPTION_GLOBALS`) to the globals.
    pub option_globals: bool,
    /// Rotate the seats by a random amount each episode, so an agent seat does not always
    /// move first (civilizations stay with their seat number).
    pub shuffle_seats: bool,
    /// The starting position (0-based) of the first agent seat; `reset` redraws the match
    /// until it starts there. None: any.
    pub agent_position: Option<u8>,
    /// The seat (0-based, after any rotation) that moves first; None: the engine's choice
    /// (`MatchConfig::first_player`: seat 0, or drawn on a map with fixed positions).
    pub first_seat: Option<u8>,
}

impl Default for EnvConfig {
    fn default() -> Self {
        Self {
            seats: vec!["agent".into(), "ai:ave:hard".into()],
            maps: vec![
                "random:continental:30".into(),
                "random:highlands:30".into(),
                "random:rivervalleys:30".into(),
                "random:lakelands:30".into(),
                "random:desert:30".into(),
            ],
            map_weights: Vec::new(),
            maps_dir: "Maps".into(),
            obs_size: 32,
            obs_version: 1,
            max_rounds: 80,
            uncapped_modes: false,
            deadlock_rounds: 0,
            age: "dark".into(),
            age_weights: Vec::new(),
            victory: "conquest".into(),
            victory_weights: Vec::new(),
            fog_of_war: "on".into(),
            fog_prob: None,
            blackmap: "on".into(),
            options: String::new(),
            heroes: true,
            heroes_prob: None,
            civ_specials: true,
            specials_prob: None,
            random_options: String::new(),
            civs: Vec::new(),
            expert: None,
            max_commands_per_turn: 200,
            shaping: 0.0,
            shaping_personality: "ave".into(),
            draw_score_weight: 0.0,
            draw_reward: 0.0,
            survival_reward: 0.0,
            speed_reward: 0.0,
            reward_rounds: 0,
            map_reward_rounds: Vec::new(),
            map_max_rounds: Vec::new(),
            score_reward: 0.0,
            score_potential: false,
            territory_obs: false,
            critic_full: false,
            income_reward: 0.0,
            result_scale: 1.0,
            score_globals: false,
            mode_globals: false,
            option_globals: false,
            shuffle_seats: true,
            agent_position: None,
            first_seat: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Agent,
    Ai(AiPersonality, Difficulty),
    /// The scripted AI plays the seat's turns up to and including round `.2`, then the seat
    /// makes decisions like an agent seat, but earns no reward: an opponent that opens like the
    /// scripted AI (Boomer: a fast economy) and plays the rest with a network (`ppo` plays it with
    /// the live policy). Seat spec `hybrid:PERSONALITY:DIFFICULTY:ROUNDS`.
    Hybrid(AiPersonality, Difficulty, u32),
}

/// The config, checked and parsed.
#[derive(Clone, Debug)]
struct Settings {
    controls: Vec<Control>,
    /// Each map, with the age it always starts in and its fog (of war and blackmap), if
    /// fixed, and the entry as written.
    maps: Vec<(MapChoice, Option<Age>, Option<bool>, String)>,
    /// Weights of `maps` in thousandths, or empty to take them in turn.
    map_weights: Vec<u32>,
    maps_dir: String,
    obs_size: usize,
    obs_version: u8,
    ages: Vec<Age>,
    age_weights: Vec<u32>,
    victories: Vec<VictoryCondition>,
    victory_weights: Vec<u32>,
    fog_of_war: Toggle,
    fog_prob: Option<u32>,
    blackmap: Toggle,
    options: MatchOptions,
    heroes: bool,
    heroes_prob: Option<u32>,
    civ_specials: bool,
    specials_prob: Option<u32>,
    random_options: Vec<String>,
    civs: Vec<CivId>,
    expert: Option<(AiPersonality, Difficulty)>,
    max_commands_per_turn: u32,
    shaping: f32,
    shaping_personality: AiPersonality,
    draw_score_weight: f32,
    draw_reward: f32,
    survival_reward: f32,
    speed_reward: f32,
    /// The reward pace (`reward_rounds`, `map_reward_rounds`) of each entry of `maps`.
    map_paces: Vec<u32>,
    /// The round limit (`max_rounds`, `map_max_rounds`) of each entry of `maps`.
    map_limits: Vec<u32>,
    uncapped_modes: bool,
    deadlock_rounds: u32,
    score_reward: f32,
    score_potential: bool,
    territory_obs: bool,
    critic_full: bool,
    income_reward: f32,
    result_scale: f32,
    extras: Extras,
    shuffle_seats: bool,
    agent_position: Option<u8>,
    first_seat: Option<u8>,
}

/// A match setting that is on, off, or drawn for each episode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Toggle {
    On,
    Off,
    Random,
}

fn toggle(name: &str, s: &str) -> Result<Toggle, String> {
    match s {
        "on" => Ok(Toggle::On),
        "off" => Ok(Toggle::Off),
        "random" => Ok(Toggle::Random),
        other => Err(format!("{name}: expected on, off or random, not {other}")),
    }
}

impl Toggle {
    /// Draws from `pick` only when random, so fixed settings replay as before.
    fn resolve(self, pick: &mut PrngState) -> bool {
        self.resolve_prob(None, pick)
    }

    fn resolve_prob(self, prob_bp: Option<u32>, pick: &mut PrngState) -> bool {
        match self {
            Toggle::On => true,
            Toggle::Off => false,
            Toggle::Random => match prob_bp {
                Some(bp) => pick.pick_one(10_000) < bp,
                None => pick.pick_one(2) == 1,
            },
        }
    }
}

/// One of `items`, drawn from `pick` only when there is a choice.
fn choose_weighted<T: Copy>(items: &[T], weights: &[u32], pick: &mut PrngState) -> T {
    if items.len() == 1 {
        items[0]
    } else if weights.is_empty() {
        items[pick.pick_one(items.len() as u32) as usize]
    } else {
        let mut r = pick.pick_one(weights.iter().sum::<u32>().max(1));
        items[weights
            .iter()
            .position(|w| {
                let hit = r < *w;
                r = r.saturating_sub(*w);
                hit
            })
            .unwrap_or(0)]
    }
}

fn parse_weights(name: &str, weights: &[f64], expected_len: usize) -> Result<Vec<u32>, String> {
    if weights.is_empty() {
        return Ok(Vec::new());
    }
    if weights.len() != expected_len
        || weights.iter().any(|w| !w.is_finite() || *w < 0.0)
        || weights.iter().all(|w| *w <= 0.0)
    {
        return Err(format!(
            "{name}: expected {expected_len} non-negative finite weights, not all zero"
        ));
    }
    Ok(weights
        .iter()
        .map(|w| (w * 1000.0).round().min(1e9) as u32)
        .collect())
}

fn parse_prob_bp(name: &str, prob: Option<f64>) -> Result<Option<u32>, String> {
    match prob {
        None => Ok(None),
        Some(p) if p.is_finite() && (0.0..=1.0).contains(&p) => {
            Ok(Some((p * 10_000.0).round() as u32))
        }
        Some(p) => Err(format!("{name}: expected probability in [0, 1], not {p}")),
    }
}

fn personality(s: &str) -> Result<AiPersonality, String> {
    match s.to_ascii_lowercase().as_str() {
        "attila" | "attila-eon" => Ok(AiPersonality::Attila),
        "turtle" | "turtle-eon" => Ok(AiPersonality::Turtle),
        "ave" | "ave-eon" => Ok(AiPersonality::Ave),
        "boomer" => Ok(AiPersonality::Boomer),
        "attila-ds" => Ok(AiPersonality::DsAttila),
        "turtle-ds" => Ok(AiPersonality::DsTurtle),
        "ave-ds" => Ok(AiPersonality::DsAve),
        other => Err(format!("unknown personality {other}")),
    }
}

fn difficulty(s: Option<&str>) -> Result<Difficulty, String> {
    match s.map(str::to_ascii_lowercase).as_deref() {
        None | Some("hard") => Ok(Difficulty::Hard),
        Some("medium") => Ok(Difficulty::Medium),
        Some("easy") => Ok(Difficulty::Easy),
        Some(other) => Err(format!("unknown difficulty {other}")),
    }
}

fn parse_age(s: &str) -> Result<Age, String> {
    match s.trim() {
        "dark" => Ok(Age::Dark),
        "feudal" => Ok(Age::Feudal),
        "castle" => Ok(Age::Castle),
        "imperial" => Ok(Age::Imperial),
        a => Err(format!("unknown age {a}")),
    }
}

/// `PERSONALITY[:DIFFICULTY]`, Hard by default.
fn ai_spec(s: &str) -> Result<(AiPersonality, Difficulty), String> {
    let mut it = s.split(':');
    Ok((
        personality(it.next().unwrap_or(""))?,
        difficulty(it.next())?,
    ))
}

impl EnvConfig {
    fn settings(&self) -> Result<Settings, String> {
        let controls = self
            .seats
            .iter()
            .map(|s| match s.strip_prefix("ai:") {
                None if s == "agent" => Ok(Control::Agent),
                None => match s.strip_prefix("hybrid:") {
                    Some(rest) => {
                        let (spec, rounds) = rest.rsplit_once(':').ok_or_else(|| {
                            format!("seat {s}: expected hybrid:PERSONALITY:DIFFICULTY:ROUNDS")
                        })?;
                        let rounds = rounds
                            .parse()
                            .map_err(|e| format!("seat {s}: rounds {rounds}: {e}"))?;
                        ai_spec(spec).map(|(p, d)| Control::Hybrid(p, d, rounds))
                    }
                    None => Err(format!(
                        "seat {s}: expected agent, ai:PERSONALITY:DIFFICULTY or \
                         hybrid:PERSONALITY:DIFFICULTY:ROUNDS"
                    )),
                },
                Some(rest) => ai_spec(rest).map(|(p, d)| Control::Ai(p, d)),
            })
            .collect::<Result<Vec<_>, _>>()?;
        if controls.len() < 2 {
            return Err("a match needs at least two seats".into());
        }
        if !controls.contains(&Control::Agent) {
            return Err("no agent seat: nothing to decide".into());
        }
        if self.maps.is_empty() {
            return Err("no maps".into());
        }
        if !self.map_reward_rounds.is_empty() && self.map_reward_rounds.len() != self.maps.len() {
            return Err("map_reward_rounds: one pace per map".into());
        }
        if !self.map_max_rounds.is_empty() && self.map_max_rounds.len() != self.maps.len() {
            return Err("map_max_rounds: one round limit per map".into());
        }
        if !self.map_weights.is_empty()
            && (self.map_weights.len() != self.maps.len()
                || self.map_weights.iter().any(|w| !w.is_finite() || *w < 0.0)
                || self.map_weights.iter().all(|w| *w <= 0.0))
        {
            return Err("map_weights: one non-negative weight per map, not all zero".into());
        }
        if !(1..=2).contains(&self.obs_version) {
            return Err(format!("obs_version {}: expected 1 or 2", self.obs_version));
        }
        let civs = self
            .civs
            .iter()
            .map(|c| CivId::from_name(&c.to_ascii_uppercase()).ok_or(format!("unknown civ {c}")))
            .collect::<Result<Vec<_>, _>>()?;
        if !civs.is_empty() && civs.len() != controls.len() {
            return Err("civs: one per seat, or none".into());
        }
        let ages: Vec<Age> = self
            .age
            .split(',')
            .map(parse_age)
            .collect::<Result<_, _>>()?;
        let age_weights = parse_weights("age_weights", &self.age_weights, ages.len())?;
        let victories: Vec<VictoryCondition> = self
            .victory
            .split(',')
            .map(|v| match v.trim() {
                "conquest" => Ok(VictoryCondition::Conquest),
                "wonder" => Ok(VictoryCondition::Wonder {
                    rounds_required: 15,
                }),
                "time_limit" => Ok(VictoryCondition::TimeLimit {
                    rounds: self.max_rounds,
                }),
                v => Err(format!("unknown victory {v}")),
            })
            .collect::<Result<_, _>>()?;
        let victory_weights =
            parse_weights("victory_weights", &self.victory_weights, victories.len())?;
        let fog_prob = parse_prob_bp("fog_prob", self.fog_prob)?;
        let heroes_prob = parse_prob_bp("heroes_prob", self.heroes_prob)?;
        let specials_prob = parse_prob_bp("specials_prob", self.specials_prob)?;
        Ok(Settings {
            controls,
            maps: self
                .maps
                .iter()
                .map(|m| {
                    let (rest, fog) = match m.rsplit_once('/') {
                        Some((rest, "fog")) => (rest, Some(true)),
                        Some((rest, "nofog")) => (rest, Some(false)),
                        Some((_, other)) => {
                            return Err(format!("{m}: /{other}: expected /fog or /nofog"));
                        }
                        None => (m.as_str(), None),
                    };
                    match rest.split_once('@') {
                        Some((map, age)) => {
                            Ok((parse_map(map)?, Some(parse_age(age)?), fog, m.clone()))
                        }
                        None => Ok((parse_map(rest)?, None, fog, m.clone())),
                    }
                })
                .collect::<Result<_, String>>()?,
            map_weights: self
                .map_weights
                .iter()
                .map(|w| (w * 1000.0).round().min(1e9) as u32)
                .collect(),
            maps_dir: self.maps_dir.clone(),
            obs_size: self.obs_size,
            obs_version: self.obs_version,
            ages,
            age_weights,
            victories,
            victory_weights,
            fog_of_war: toggle("fog_of_war", &self.fog_of_war)?,
            fog_prob,
            blackmap: toggle("blackmap", &self.blackmap)?,
            options: MatchOptions::parse(&self.options)?,
            heroes: self.heroes,
            heroes_prob,
            civ_specials: self.civ_specials,
            specials_prob,
            random_options: self
                .random_options
                .split(',')
                .map(str::trim)
                .filter(|o| !o.is_empty())
                .map(|o| match o {
                    "heroes" | "specials" | "garrison" | "fire" | "walls" | "wrap" | "convert" => {
                        Ok(o.to_string())
                    }
                    o => Err(format!("unknown random option {o:?}")),
                })
                .collect::<Result<_, _>>()?,
            civs,
            expert: self.expert.as_deref().map(ai_spec).transpose()?,
            max_commands_per_turn: self.max_commands_per_turn.max(1),
            shaping: self.shaping,
            shaping_personality: personality(&self.shaping_personality)?,
            draw_score_weight: self.draw_score_weight,
            draw_reward: self.draw_reward,
            survival_reward: self.survival_reward,
            speed_reward: self.speed_reward,
            map_paces: {
                let pace = if self.reward_rounds == 0 {
                    self.max_rounds
                } else {
                    self.reward_rounds
                };
                (0..self.maps.len())
                    .map(|k| match self.map_reward_rounds.get(k) {
                        Some(r) if *r > 0 => *r,
                        _ => pace,
                    })
                    .collect()
            },
            map_limits: (0..self.maps.len())
                .map(|k| match self.map_max_rounds.get(k) {
                    Some(r) if *r > 0 => *r,
                    _ => self.max_rounds,
                })
                .collect(),
            uncapped_modes: self.uncapped_modes,
            deadlock_rounds: self.deadlock_rounds,
            score_reward: self.score_reward,
            score_potential: self.score_potential,
            territory_obs: self.territory_obs,
            critic_full: self.critic_full,
            income_reward: self.income_reward,
            result_scale: self.result_scale,
            extras: Extras {
                score_globals: self.score_globals,
                mode_globals: self.mode_globals,
                option_globals: self.option_globals,
            },
            shuffle_seats: self.shuffle_seats,
            agent_position: self.agent_position,
            first_seat: self.first_seat,
        })
    }
}

/// How an episode went.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Outcome {
    /// The winning seat; `None` for a draw at the round limit (Time Limit matches always have
    /// a winner).
    pub winner: Option<u8>,
    /// Every seat's last reward (0 for scripted seats): the end of the match plus any shaping
    /// earned since the seat's last observation.
    pub rewards: Vec<f32>,
    pub rounds: u32,
    pub scores: Vec<u16>,
    pub stats: Stats,
    /// The map played.
    pub map: String,
    /// The entry of `maps` played, as written (`agincourt@castle/fog`).
    pub scenario: String,
    /// Each seat's starting position on the map (its side on an asymmetric map).
    pub positions: Vec<u8>,
    /// The seat that moved first (`GameState::first_player`).
    pub first: u8,
    /// Each player's economy at the start of every round.
    pub trace: Vec<RoundRow>,
}

fn record_round(state: &GameState, homes: &[Option<TilePos>], out: &mut Vec<RoundRow>) {
    for p in &state.players {
        let mut row = RoundRow {
            round: state.round_number,
            player: p.id.0,
            income: p.turn_income,
            food: p.food,
            gold: p.gold,
            villagers: 0,
            military: 0,
            farms: 0,
            mills: 0,
            mines: 0,
            town_centers: 0,
            other_buildings: 0,
            far_buildings: 0,
            max_building_distance: 0,
            techs: p.researched_techs.len() as u32,
            age: p.age as u8,
            score: [
                p.score.military,
                p.score.economy,
                p.score.research,
                p.score.exploration,
                p.score.total,
            ],
        };
        for u in state
            .units
            .values()
            .filter(|u| u.owner == p.id && u.pos.is_some())
        {
            if u.kind == UnitKind::Villager {
                row.villagers += 1;
            } else {
                row.military += 1;
            }
        }
        let home = homes.get(usize::from(p.id.0)).copied().flatten();
        for b in state.buildings.values().filter(|b| b.owner == p.id) {
            match b.kind {
                BuildingKind::Farm => row.farms += 1,
                BuildingKind::Mill => row.mills += 1,
                BuildingKind::Mine => row.mines += 1,
                BuildingKind::TownCenter => row.town_centers += 1,
                _ => row.other_buildings += 1,
            }
            if let Some(h) = home {
                let d = u32::from(b.pos.x.abs_diff(h.x).max(b.pos.y.abs_diff(h.y)));
                row.max_building_distance = row.max_building_distance.max(d);
                if d >= 6 {
                    row.far_buildings += 1;
                }
            }
        }
        out.push(row);
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Stats {
    /// Commands agents chose.
    pub agent_commands: u32,
    /// Agent commands the engine refused because of something the agent could not see.
    pub hidden_refusals: u32,
    /// Agent turns ended for them at `max_commands_per_turn`.
    pub forced_end_turns: u32,
    /// Scripted AI commands its own view allowed but the engine refused, and stalled turns.
    pub ai_failures: u32,
}

/// One agent decision, or the end of the episode.
#[derive(Clone, Debug)]
pub struct Observation {
    pub seat: u8,
    pub planes: Option<Planes>,
    /// `num_actions × ACTION_INTS` and `num_actions × ACTION_FLOATS`, row-major.
    pub action_ints: Vec<i16>,
    pub action_floats: Vec<f32>,
    pub num_actions: usize,
    /// What the seat earned since its previous observation (shaping only; the match's end comes
    /// in `Outcome::rewards`).
    pub reward: f32,
    /// The index of the expert's choice in the actions; −1 when there is no expert or its
    /// choice is not among them.
    pub expert: i32,
    /// The episode is over: no actions; `outcome` says how it went.
    pub done: bool,
    pub outcome: Option<Outcome>,
    /// With `critic_full`: the true state, nothing hidden, encoded for this seat.
    pub critic_planes: Option<Planes>,
    /// With `territory_obs`: multi-source weighted Dijkstra territorial & resource-control
    /// potential Φ(s) ∈ [-1, +1] (0.0 when disabled or done).
    pub territory_phi: f32,
}

#[derive(Clone)]
struct Decision {
    seat: PlayerId,
    commands: Vec<Command>,
    expert: Option<Command>,
}

pub struct Env {
    settings: Settings,
    /// This episode's seats: the configured ones, rotated when `shuffle_seats` is on.
    controls: Vec<Control>,
    data: Arc<GameData>,
    ai: Arc<AiData>,
    shaping_eval: LinearEvaluator,
    state: Option<GameState>,
    scripted: Vec<Option<AiPlayer>>,
    experts: Vec<Option<AiPlayer>>,
    memory: Vec<EnemyMemory>,
    /// Per seat, version 2: the enemy units it has seen, as last seen (`Ghost`).
    last_seen: Vec<BTreeMap<UnitId, Ghost>>,
    belief_prng: PrngState,
    potential: Vec<Option<f32>>,
    /// Each seat's score margin when the score reward last paid it (0 at the start).
    margin: Vec<f32>,
    pending_reward: Vec<f32>,
    /// Per seat, the round whose income the income reward last paid it.
    income_paid: Vec<u32>,
    /// This episode's map and each seat's starting position on it.
    map_id: String,
    /// This episode's entry of `maps`, as written, and its reward pace.
    scenario: String,
    pace: u32,
    /// This episode's seed (as passed to `reset`), its entry of `maps`, and every action given to
    /// `step` since: enough to replay it (`replay`), as the game's own saves replay their log.
    episode_seed: u64,
    entry: usize,
    actions: Vec<i64>,
    /// Resolved settings for the current episode, saved into `Snapshot` for exact replay across
    /// adaptive marginal weight updates.
    resolved_age: String,
    resolved_victory: String,
    resolved_fog: bool,
    resolved_blackmap: bool,
    resolved_heroes: bool,
    resolved_specials: bool,
    /// `replay`: the entry and optional resolved settings to take whatever the weights now say.
    forced_snap: Option<Snapshot>,
    /// This episode's round limit (`map_max_rounds`).
    limit: u32,
    deadlock: DeadlockTracker,
    positions: Vec<u8>,
    /// The agent turn under way: its round and seat, its commands, the commands refused in it.
    turn: (u32, u8),
    turn_commands: u32,
    refused: Vec<Command>,
    decision: Option<Decision>,
    stats: Stats,
    /// Each player's economy at the start of every round (`Outcome::trace`), and where each
    /// player started (its first unit), for the distance of its buildings from home.
    trace: Vec<RoundRow>,
    homes: Vec<Option<TilePos>>,
    /// When `Some(seat)`, this `Env` is a fog-honest search belief clone rooted at `seat`:
    /// `EndTurn` protects alive enemies from false elimination while hidden tiles remain.
    fog_belief_seat: Option<PlayerId>,
    /// True when the current episode was initialized directly from `Snapshot::state_hex`.
    started_from_state: bool,
}

/// One player's economy at the start of a round, for measuring how fast each side builds
/// (aok-rl/PLAN-superhuman.md: the economy gap the human game showed).
#[derive(Clone, Debug, Serialize)]
pub struct RoundRow {
    pub round: u32,
    pub player: u8,
    pub income: u32,
    pub food: u32,
    pub gold: u32,
    pub villagers: u32,
    pub military: u32,
    pub farms: u32,
    pub mills: u32,
    pub mines: u32,
    pub town_centers: u32,
    pub other_buildings: u32,
    /// Buildings 6 or more tiles (Chebyshev) from where the player started.
    pub far_buildings: u32,
    pub max_building_distance: u32,
    pub techs: u32,
    pub age: u8,
    pub score: [u16; 5],
}

impl Env {
    pub fn new(config: &EnvConfig, data: Arc<GameData>, ai: Arc<AiData>) -> Result<Self, String> {
        let settings = config.settings()?;
        let shaping_eval =
            LinearEvaluator::new(&ai.personalities[&settings.shaping_personality].eval);
        Ok(Self {
            controls: settings.controls.clone(),
            settings,
            data,
            ai,
            shaping_eval,
            state: None,
            scripted: Vec::new(),
            experts: Vec::new(),
            memory: Vec::new(),
            last_seen: Vec::new(),
            belief_prng: PrngState::from_seed(0),
            potential: Vec::new(),
            margin: Vec::new(),
            pending_reward: Vec::new(),
            income_paid: Vec::new(),
            map_id: String::new(),
            scenario: String::new(),
            pace: 0,
            episode_seed: 0,
            entry: 0,
            actions: Vec::new(),
            resolved_age: String::new(),
            resolved_victory: String::new(),
            resolved_fog: false,
            resolved_blackmap: false,
            resolved_heroes: true,
            resolved_specials: true,
            forced_snap: None,
            limit: 0,
            deadlock: DeadlockTracker::default(),
            positions: Vec::new(),
            trace: Vec::new(),
            homes: Vec::new(),
            turn: (0, 0),
            turn_commands: 0,
            refused: Vec::new(),
            decision: None,
            stats: Stats::default(),
            fog_belief_seat: None,
            started_from_state: false,
        })
    }

    pub fn seats(&self) -> usize {
        self.controls.len()
    }

    /// This episode's seats.
    pub fn controls(&self) -> &[Control] {
        &self.controls
    }

    pub fn obs_size(&self) -> usize {
        self.settings.obs_size
    }

    pub fn obs_version(&self) -> u8 {
        self.settings.obs_version
    }

    pub fn data(&self) -> &GameData {
        &self.data
    }

    pub fn extras(&self) -> Extras {
        self.settings.extras
    }

    pub fn state(&self) -> Option<&GameState> {
        self.state.as_ref()
    }

    pub fn state_mut(&mut self) -> Option<&mut GameState> {
        self.state.as_mut()
    }

    pub fn critic_full(&self) -> bool {
        self.settings.critic_full
    }

    /// Fast in-memory clone for play-time turn search: switches all seats to `Control::Agent`
    /// (so our own policy models the opponent's reply fairly) and reseeds `state.prng`.
    /// When `fog_honest && self.resolved_fog`, clones the acting seat's strictly sanitized
    /// belief state (stripping hidden enemy entities/resources/techs/visibility/timers and
    /// disabling `critic_full`).
    pub fn clone_for_search(&self, fog_honest: bool) -> Result<Self, String> {
        self.clone_for_search_seeded(fog_honest, 0)
    }

    pub(crate) fn clone_for_search_seeded(
        &self,
        fog_honest: bool,
        salt: u64,
    ) -> Result<Self, String> {
        let Some(real_state) = self.state.as_ref() else {
            return Err("cannot fork environment between episodes".into());
        };
        let Some(dec) = self.decision.as_ref() else {
            return Err("cannot fork environment between episodes".into());
        };
        let n = self.controls.len();
        let acting_seat = dec.seat;
        let seat_idx = acting_seat.index();
        let fog_mode = fog_honest && self.resolved_fog;

        // Fresh deterministic PRNG derived strictly from public / acting-seat-known inputs
        // (never from `real_state.prng`), so Clear-Fog lookahead cannot peek at real combat RNG
        // and Fog-On clones are 100% invariant to hidden enemy state & RNG draws.
        let mut seed_mix = splitmix64(
            self.episode_seed
                ^ (u64::from(real_state.round_number) << 32)
                ^ (u64::from(acting_seat.0) << 16)
                ^ u64::from(self.turn_commands),
        );
        seed_mix = splitmix64(
            seed_mix
                ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ 0x5EA1_C4E5_BEEF_0001,
        );
        let mut fresh_prng = PrngState::from_seed(seed_mix);

        let cloned_state = if fog_mode {
            sanitize_belief_state(
                real_state,
                &self.data,
                acting_seat,
                &self.memory[seat_idx],
                &self.last_seen[seat_idx],
                &mut fresh_prng,
            )
        } else {
            let mut b = real_state.clone();
            b.prng = PrngState::from_seed(fresh_prng.next_u64());
            b.journal = Default::default();
            b
        };

        let mut settings = self.settings.clone();
        settings.controls = vec![Control::Agent; n];
        settings.critic_full = !fog_mode;
        settings.expert = None;

        let (memory, last_seen, homes, positions) = if fog_mode {
            let mem = (0..n)
                .map(|j| {
                    if cloned_state.are_friendly(PlayerId(j as u8), acting_seat) {
                        self.memory[j].clone()
                    } else {
                        EnemyMemory::default()
                    }
                })
                .collect();
            let ls = (0..n)
                .map(|j| {
                    if cloned_state.are_friendly(PlayerId(j as u8), acting_seat) {
                        self.last_seen[j].clone()
                    } else {
                        BTreeMap::new()
                    }
                })
                .collect();
            let h = (0..n)
                .map(|j| {
                    if cloned_state.are_friendly(PlayerId(j as u8), acting_seat) {
                        self.homes[j]
                    } else {
                        None
                    }
                })
                .collect();
            let pos = (0..n)
                .map(|j| {
                    if cloned_state.are_friendly(PlayerId(j as u8), acting_seat) {
                        self.positions[j]
                    } else {
                        u8::MAX
                    }
                })
                .collect();
            (mem, ls, h, pos)
        } else {
            (
                self.memory.clone(),
                self.last_seen.clone(),
                self.homes.clone(),
                self.positions.clone(),
            )
        };

        let belief_prng = PrngState::from_seed(fresh_prng.next_u64());
        let decision = Decision {
            seat: acting_seat,
            commands: dec.commands.clone(),
            expert: None,
        };

        Ok(Self {
            settings,
            controls: vec![Control::Agent; n],
            data: self.data.clone(),
            ai: self.ai.clone(),
            shaping_eval: self.shaping_eval.clone(),
            state: Some(cloned_state),
            scripted: (0..n).map(|_| None).collect(),
            experts: (0..n).map(|_| None).collect(),
            memory,
            last_seen,
            belief_prng,
            potential: vec![None; n],
            margin: vec![0.0; n],
            pending_reward: vec![0.0; n],
            income_paid: vec![0; n],
            map_id: self.map_id.clone(),
            scenario: self.scenario.clone(),
            pace: self.pace,
            episode_seed: self.episode_seed,
            entry: self.entry,
            actions: Vec::new(),
            resolved_age: self.resolved_age.clone(),
            resolved_victory: self.resolved_victory.clone(),
            resolved_fog: self.resolved_fog,
            resolved_blackmap: self.resolved_blackmap,
            resolved_heroes: self.resolved_heroes,
            resolved_specials: self.resolved_specials,
            forced_snap: None,
            limit: self.limit,
            deadlock: DeadlockTracker::default(),
            positions,
            turn: self.turn,
            turn_commands: self.turn_commands,
            refused: self.refused.clone(),
            decision: Some(decision),
            stats: Stats::default(),
            trace: Vec::new(),
            homes,
            fog_belief_seat: fog_mode.then_some(acting_seat),
            started_from_state: false,
        })
    }

    /// Builds a search-ready `Env` directly from a `PolicySeat`-exported `SearchState`
    /// (for live Godot play-time search through `aokrl.serve`).
    pub(crate) fn from_search_state(
        ss: &SearchState,
        data: Arc<GameData>,
        ai: Arc<AiData>,
        fog_honest: bool,
        salt: u64,
    ) -> Result<Self, String> {
        let n = ss.state.players.len();
        if n < 2 || ss.seat.index() >= n {
            return Err("invalid SearchState seat or player count".into());
        }
        let fog_mode = fog_honest && ss.state.config.fog_of_war;
        let mut seed_mix = splitmix64(
            ss.seed
                ^ (u64::from(ss.state.round_number) << 32)
                ^ (u64::from(ss.seat.0) << 16)
                ^ u64::from(ss.turn_commands),
        );
        seed_mix = splitmix64(
            seed_mix
                ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ 0x5EA1_C4E5_BEEF_0002,
        );
        let mut fresh_prng = PrngState::from_seed(seed_mix);

        let seat_memory = EnemyMemory {
            buildings: ss.memory_buildings.clone(),
        };
        let mut state = if fog_mode {
            sanitize_belief_state(
                &ss.state,
                &data,
                ss.seat,
                &seat_memory,
                &ss.last_seen,
                &mut fresh_prng,
            )
        } else {
            let mut b = ss.state.clone();
            b.prng = PrngState::from_seed(fresh_prng.next_u64());
            b.journal = Default::default();
            refresh_visibility(&mut b, &data, &mut Vec::new());
            b
        };
        if state.active_player != ss.seat {
            return Err(format!(
                "SearchState active_player {} != seat {}",
                state.active_player.0, ss.seat.0
            ));
        }

        let mut commands = legal_commands(&state, &data);
        commands.retain(|c| !matches!(c, Command::Wait { .. }) && !ss.refused.contains(c));

        let mut cfg = EnvConfig {
            seats: vec!["agent".into(); n],
            obs_size: ss.settings.obs_size,
            obs_version: ss.settings.obs_version,
            max_rounds: ss.settings.max_rounds,
            max_commands_per_turn: ss.settings.max_commands_per_turn,
            score_globals: ss.settings.extras.score_globals,
            mode_globals: ss.settings.extras.mode_globals,
            option_globals: ss.settings.extras.option_globals,
            critic_full: !fog_mode,
            expert: None,
            ..EnvConfig::default()
        };
        cfg.fog_of_war = if state.config.fog_of_war {
            "on".into()
        } else {
            "off".into()
        };
        cfg.blackmap = if state.config.blackmap {
            "on".into()
        } else {
            "off".into()
        };
        let settings = cfg.settings()?;
        let shaping_eval =
            LinearEvaluator::new(&ai.personalities[&settings.shaping_personality].eval);

        let mut memory = vec![EnemyMemory::default(); n];
        memory[ss.seat.index()] = seat_memory;
        let mut last_seen = vec![BTreeMap::new(); n];
        last_seen[ss.seat.index()] = ss.last_seen.clone();

        let round = state.round_number;
        let resolved_fog = state.config.fog_of_war;
        let resolved_blackmap = state.config.blackmap;
        let resolved_heroes = state.config.heroes_enabled;
        let resolved_specials = state.config.civ_specials;
        let belief_prng = PrngState::from_seed(fresh_prng.next_u64());
        // Ensure sight caches are populated on the deserialized state.
        refresh_visibility(&mut state, &data, &mut Vec::new());

        Ok(Self {
            settings,
            controls: vec![Control::Agent; n],
            data,
            ai,
            shaping_eval,
            state: Some(state),
            scripted: (0..n).map(|_| None).collect(),
            experts: (0..n).map(|_| None).collect(),
            memory,
            last_seen,
            belief_prng,
            potential: vec![None; n],
            margin: vec![0.0; n],
            pending_reward: vec![0.0; n],
            income_paid: vec![0; n],
            map_id: String::new(),
            scenario: String::new(),
            pace: ss.settings.max_rounds,
            episode_seed: ss.seed,
            entry: 0,
            actions: Vec::new(),
            resolved_age: String::new(),
            resolved_victory: String::new(),
            resolved_fog,
            resolved_blackmap,
            resolved_heroes,
            resolved_specials,
            forced_snap: None,
            limit: ss.settings.max_rounds,
            deadlock: DeadlockTracker::default(),
            positions: vec![u8::MAX; n],
            turn: (round, ss.seat.0),
            turn_commands: ss.turn_commands,
            refused: ss.refused.clone(),
            decision: Some(Decision {
                seat: ss.seat,
                commands,
                expert: None,
            }),
            stats: Stats::default(),
            trace: Vec::new(),
            homes: vec![None; n],
            fog_belief_seat: fog_mode.then_some(ss.seat),
            started_from_state: false,
        })
    }

    /// The episode under way, to carry it over a restart: its seed, its entry of `maps` and the
    /// actions so far (`replay` resumes it). None between episodes.
    pub fn snapshot(&self) -> Option<Snapshot> {
        if self.started_from_state {
            return None;
        }
        self.decision.as_ref()?;
        Some(Snapshot {
            seed: self.episode_seed,
            entry: self.entry,
            actions: self.actions.clone(),
            check: self.fingerprint(),
            age: Some(self.resolved_age.clone()),
            victory: Some(self.resolved_victory.clone()),
            fog_of_war: Some(self.resolved_fog),
            blackmap: Some(self.resolved_blackmap),
            heroes: Some(self.resolved_heroes),
            civ_specials: Some(self.resolved_specials),
            state_hex: None,
        })
    }

    /// Replays a `snapshot`'s episode: the same match from its seed and entry (whatever the
    /// sampling weights are now), then its actions. The engine and the scripted AIs are
    /// deterministic, so this lands where the snapshot was taken; `check` confirms it.
    pub fn replay(&mut self, snap: &Snapshot) -> Result<Observation, String> {
        if let Some(hex) = snap.state_hex.as_deref() {
            return self.replay_state_hex(snap, hex);
        }
        self.forced_snap = Some(snap.clone());
        let first = self.reset(snap.seed);
        self.forced_snap = None;
        let mut obs = first?;
        for &a in &snap.actions {
            if obs.done {
                return Err("replay: the episode ended early".into());
            }
            obs = self.step(a)?;
        }
        if obs.done {
            return Err("replay: the episode ended".into());
        }
        let check = self.fingerprint();
        if check != snap.check {
            return Err(format!("replay diverged: {check} (saved {})", snap.check));
        }
        Ok(obs)
    }

    fn replay_state_hex(&mut self, snap: &Snapshot, hex: &str) -> Result<Observation, String> {
        if hex.len() % 2 != 0 {
            return Err("replay state_hex: odd hex length".into());
        }
        let mut bytes = Vec::with_capacity(hex.len() / 2);
        for chunk in hex.as_bytes().chunks_exact(2) {
            let hi = (chunk[0] as char)
                .to_digit(16)
                .ok_or_else(|| "replay state_hex: invalid hex".to_string())?;
            let lo = (chunk[1] as char)
                .to_digit(16)
                .ok_or_else(|| "replay state_hex: invalid hex".to_string())?;
            bytes.push(((hi << 4) | lo) as u8);
        }
        let mut state: GameState = aok_engine::serial::decode(&bytes)
            .map_err(|e| format!("replay state_hex decode: {e}"))?;
        let n = self.settings.controls.len();
        if state.players.len() != n {
            return Err(format!(
                "replay state_hex: {} players != {} seats",
                state.players.len(),
                n
            ));
        }
        state.config.experiments = state
            .config
            .experiments
            .iter()
            .filter(|e| *e != aok_engine::data::Experiment::LastTown)
            .collect();
        self.controls = self.settings.controls.clone();
        for (i, c) in self.controls.iter().enumerate() {
            let is_ai = matches!(c, Control::Ai(..) | Control::Hybrid(..));
            state.players[i].is_ai = is_ai;
            if let Some(pc) = state.config.player_configs.get_mut(i) {
                pc.is_ai = is_ai;
            }
        }
        let seed = splitmix64(
            self.episode_seed
                .wrapping_add(1)
                ^ snap.seed
                ^ 0x51A7_E001,
        );
        self.episode_seed = seed;
        state.prng = PrngState::from_seed(splitmix64(seed ^ 0xA10C_5EED));
        state.message_log.clear();
        state.journal = Default::default();
        refresh_visibility(&mut state, &self.data, &mut Vec::new());

        let map_name = state
            .config
            .map_id
            .as_ref()
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| "replay".into());
        let entry = self
            .settings
            .maps
            .iter()
            .position(|(_, _, _, scen)| {
                scen == &map_name || scen.starts_with(&format!("{map_name}@"))
            })
            .unwrap_or(0);
        let limit = self
            .settings
            .map_limits
            .get(entry)
            .copied()
            .or_else(|| self.settings.map_limits.first().copied())
            .unwrap_or(150);
        let pace = self
            .settings
            .map_paces
            .get(entry)
            .copied()
            .unwrap_or(limit);

        self.map_id = map_name.clone();
        self.scenario = format!("replay:{map_name}");
        self.entry = entry;
        self.limit = limit;
        self.pace = pace;
        self.resolved_age = match state.config.starting_age {
            Age::Dark => "dark",
            Age::Feudal => "feudal",
            Age::Castle => "castle",
            Age::Imperial => "imperial",
        }
        .into();
        self.resolved_victory = match state.config.victory_condition {
            VictoryCondition::Conquest => "conquest",
            VictoryCondition::Wonder { .. } => "wonder",
            VictoryCondition::TimeLimit { .. } => "time_limit",
        }
        .into();
        self.resolved_fog = state.config.fog_of_war;
        self.resolved_blackmap = state.config.blackmap;
        self.resolved_heroes = state.config.heroes_enabled;
        self.resolved_specials = state.config.civ_specials;
        self.deadlock = DeadlockTracker::default();
        self.positions = (0..n).map(|i| i as u8).collect();
        self.scripted = (0..n)
            .map(|i| match self.controls[i] {
                Control::Ai(..) | Control::Hybrid(..) => {
                    AiPlayer::for_seat(&state, PlayerId(i as u8), &self.ai)
                }
                Control::Agent => None,
            })
            .collect();
        self.experts = (0..n)
            .map(|i| match (self.controls[i], self.settings.expert) {
                (Control::Agent, Some((p, d))) => {
                    Some(AiPlayer::new(PlayerId(i as u8), seed, p, d, &self.ai))
                }
                _ => None,
            })
            .collect();
        self.memory = vec![EnemyMemory::default(); n];
        self.last_seen = vec![BTreeMap::new(); n];
        self.belief_prng = PrngState::from_seed(seed ^ 0xBE11_EF00);
        self.potential = vec![None; n];
        self.margin = vec![0.0; n];
        self.pending_reward = vec![0.0; n];
        self.income_paid = vec![0; n];
        self.turn = (u32::MAX, 0);
        self.turn_commands = 0;
        self.refused.clear();
        self.decision = None;
        self.stats = Stats::default();
        self.trace.clear();
        self.actions.clear();
        self.homes = state
            .players
            .iter()
            .map(|p| {
                state
                    .buildings
                    .values()
                    .find(|b| b.owner == p.id && b.kind == BuildingKind::TownCenter)
                    .map(|b| b.pos)
                    .or_else(|| {
                        state
                            .units
                            .values()
                            .filter(|u| u.owner == p.id)
                            .find_map(|u| u.pos)
                    })
            })
            .collect();
        self.fog_belief_seat = None;
        self.started_from_state = true;
        self.state = Some(state);
        self.advance()
    }

    /// A summary of the match state that a faithful replay reproduces.
    fn fingerprint(&self) -> String {
        match &self.state {
            None => String::new(),
            Some(s) => {
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                for b in serde_json::to_vec(s).unwrap_or_default() {
                    h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
                }
                format!("r{} p{} {:016x}", s.round_number, s.active_player.0, h)
            }
        }
    }

    /// The command behind action `index` of the current decision.
    pub fn command(&self, index: usize) -> Option<&Command> {
        self.decision.as_ref()?.commands.get(index)
    }

    /// Starts an episode from `seed` (map, civilizations, the match's dice) and runs to the
    /// first agent decision.
    pub fn reset(&mut self, seed: u64) -> Result<Observation, String> {
        self.episode_seed = seed;
        self.actions.clear();
        // With `agent_position`, redraw the match from derived seeds until an agent seat (the
        // only one, or in self-play either) starts there; the start positions are drawn inside
        // the engine's setup.
        let mut s = seed;
        for _ in 0..64 {
            self.set_up(s)?;
            let placed = self.settings.agent_position.is_none_or(|want| {
                (0..self.controls.len())
                    .any(|i| self.controls[i] == Control::Agent && self.positions[i] == want)
            });
            if placed {
                return self.advance();
            }
            s = splitmix64(s ^ 0xA6E7);
        }
        Err(format!(
            "no match in 64 draws starts the agent in position {:?}",
            self.settings.agent_position
        ))
    }

    /// Sets up the match of `seed`: seats, map, settings, the engine state and the AIs.
    fn set_up(&mut self, seed: u64) -> Result<(), String> {
        let s = &self.settings;
        let n = s.controls.len();
        // Hashed, not XORed: xorshift is linear, so a generator seeded with `seed ^ c` draws the
        // game's own first bits XOR a constant, and the seat rotation then cancelled the start
        // position draw (the agent nearly always started in position 0).
        let mut pick = PrngState::from_seed(splitmix64(seed ^ 0x5EED_C1F5));
        self.controls = s.controls.clone();
        if s.shuffle_seats {
            self.controls.rotate_left(pick.pick_one(n as u32) as usize);
        }
        let seats: Vec<Seat> =
            self.controls
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let (personality, difficulty) = match c {
                        Control::Ai(p, d) | Control::Hybrid(p, d, _) => (*p, *d),
                        Control::Agent => (AiPersonality::Ave, Difficulty::Hard),
                    };
                    Seat {
                        civ: s.civs.get(i).copied().unwrap_or_else(|| {
                            CivId::ALL[pick.pick_one(CivId::COUNT as u32) as usize]
                        }),
                        personality,
                        difficulty,
                        cheats: (0, 0),
                    }
                })
                .collect();
        let entry = if s.map_weights.is_empty() {
            (seed % s.maps.len() as u64) as usize
        } else {
            let mut r = pick.pick_one(s.map_weights.iter().sum::<u32>().max(1));
            s.map_weights
                .iter()
                .position(|w| {
                    let hit = r < *w;
                    r = r.saturating_sub(*w);
                    hit
                })
                .unwrap_or(0)
        };
        let entry = self.forced_snap.as_ref().map_or(entry, |fs| fs.entry);
        if entry >= s.maps.len() {
            return Err(format!("replay: map entry {entry} of {}", s.maps.len()));
        }
        let (map, map_age, map_fog, scenario) = s.maps[entry].clone();
        let mut starting_age = match map_age {
            Some(age) => age,
            None => choose_weighted(&s.ages, &s.age_weights, &mut pick),
        };
        let limit = s.map_limits[entry];
        let mut victory = match choose_weighted(&s.victories, &s.victory_weights, &mut pick) {
            VictoryCondition::TimeLimit { .. } => VictoryCondition::TimeLimit { rounds: limit },
            v => v,
        };
        let mut fog_of_war =
            map_fog.unwrap_or_else(|| s.fog_of_war.resolve_prob(s.fog_prob, &mut pick));
        let mut blackmap = map_fog.unwrap_or_else(|| s.blackmap.resolve(&mut pick));
        // Drawn only when listed, so fixed settings replay as before.
        let (mut options, mut heroes, mut civ_specials) = (s.options, s.heroes, s.civ_specials);
        for name in &s.random_options {
            let prob_bp = match name.as_str() {
                "heroes" => s.heroes_prob,
                "specials" => s.specials_prob,
                _ => None,
            };
            let on = match prob_bp {
                Some(bp) => pick.pick_one(10_000) < bp,
                None => pick.pick_one(2) == 1,
            };
            match name.as_str() {
                "heroes" => heroes = on,
                "specials" => civ_specials = on,
                "garrison" => options.garrison_bonus = on,
                "fire" => options.building_attacks = on,
                "walls" => options.tc_walls = on,
                "wrap" => options.wrap_map = on,
                _ => options.hero_conversion = on,
            }
        }
        if let Some(fs) = self.forced_snap.as_ref() {
            if let Some(a) = fs.age.as_deref() {
                starting_age = parse_age(a)?;
            }
            if let Some(v) = fs.victory.as_deref() {
                victory = match v {
                    "conquest" => VictoryCondition::Conquest,
                    "wonder" => VictoryCondition::Wonder {
                        rounds_required: 15,
                    },
                    "time_limit" => VictoryCondition::TimeLimit { rounds: limit },
                    other => return Err(format!("replay: unknown victory {other}")),
                };
            }
            if let Some(f) = fs.fog_of_war {
                fog_of_war = f;
            }
            if let Some(bm) = fs.blackmap {
                blackmap = bm;
            }
            if let Some(h) = fs.heroes {
                heroes = h;
            }
            if let Some(cs) = fs.civ_specials {
                civ_specials = cs;
            }
        }
        self.resolved_age = match starting_age {
            Age::Dark => "dark",
            Age::Feudal => "feudal",
            Age::Castle => "castle",
            Age::Imperial => "imperial",
        }
        .into();
        self.resolved_victory = match victory {
            VictoryCondition::Conquest => "conquest",
            VictoryCondition::Wonder { .. } => "wonder",
            VictoryCondition::TimeLimit { .. } => "time_limit",
        }
        .into();
        self.resolved_fog = fog_of_war;
        self.resolved_blackmap = blackmap;
        self.resolved_heroes = heroes;
        self.resolved_specials = civ_specials;
        self.deadlock = DeadlockTracker::default();
        let spec = MatchSpec {
            seed,
            map,
            seats,
            max_rounds: limit,
            starting_age,
            victory,
            trace: false,
            options,
        };
        let map = load_map(&spec, &s.maps_dir, &self.data)?;
        if s.obs_version < 2 && usize::from(map.width.max(map.height)) > s.obs_size {
            return Err(format!(
                "map {} is {}×{}, larger than obs_size {}",
                map.id, map.width, map.height, s.obs_size
            ));
        }
        let mut config = match_config(&spec, &map);
        config.fog_of_war = fog_of_war;
        config.blackmap = blackmap;
        config.heroes_enabled = heroes;
        config.civ_specials = civ_specials;
        config.first_player = s.first_seat.map(PlayerId);
        let (state, _) =
            setup_match(config, &map, &self.data).map_err(|e| format!("setup: {e}"))?;
        self.map_id = map.id.as_str().to_string();
        self.scenario = scenario;
        self.pace = s.map_paces[entry];
        self.entry = entry;
        self.limit = limit;
        self.positions = (0..n)
            .map(|i| start_position(&state, &map, PlayerId(i as u8)))
            .collect();
        self.scripted = (0..n)
            .map(|i| match self.controls[i] {
                Control::Ai(..) | Control::Hybrid(..) => {
                    AiPlayer::for_seat(&state, PlayerId(i as u8), &self.ai)
                }
                Control::Agent => None,
            })
            .collect();
        self.experts = (0..n)
            .map(|i| match (self.controls[i], s.expert) {
                (Control::Agent, Some((p, d))) => {
                    Some(AiPlayer::new(PlayerId(i as u8), seed, p, d, &self.ai))
                }
                _ => None,
            })
            .collect();
        self.memory = vec![EnemyMemory::default(); n];
        self.last_seen = vec![BTreeMap::new(); n];
        self.belief_prng = PrngState::from_seed(seed ^ 0xBE11_EF00);
        self.potential = vec![None; n];
        self.margin = vec![0.0; n];
        self.pending_reward = vec![0.0; n];
        self.income_paid = vec![0; n];
        self.turn = (u32::MAX, 0);
        self.turn_commands = 0;
        self.refused.clear();
        self.decision = None;
        self.stats = Stats::default();
        self.homes = state
            .players
            .iter()
            .map(|p| {
                state
                    .units
                    .values()
                    .filter(|u| u.owner == p.id)
                    .find_map(|u| u.pos)
            })
            .collect();
        self.trace.clear();
        self.started_from_state = false;
        self.state = Some(state);
        Ok(())
    }

    /// Plays action `action` of the current decision (−1: the expert's choice) and runs to the
    /// next agent decision or the end.
    pub fn step(&mut self, action: i64) -> Result<Observation, String> {
        let d = self
            .decision
            .take()
            .ok_or("no decision pending: reset first, or the episode is over")?;
        self.actions.push(action);
        let cmd = if action < 0 {
            d.expert
                .clone()
                .ok_or("action -1 needs an expert (config `expert`)")?
        } else {
            d.commands
                .get(action as usize)
                .cloned()
                .ok_or_else(|| format!("action {action} of {}", d.commands.len()))?
        };
        self.turn_commands += 1;
        self.stats.agent_commands += 1;
        let apply_err = {
            let state = self.state.as_mut().expect("a decision implies a state");
            apply_env_command(state, &self.data, &cmd, self.fog_belief_seat).is_err()
        };
        if apply_err {
            // Allowed by the seat's view but not by the real state: something unseen was in
            // the way, as for a human. The seat chooses again without it.
            if cmd == Command::EndTurn {
                return Err("the engine refused EndTurn".into());
            }
            self.stats.hidden_refusals += 1;
            let state = self.state.as_ref().expect("a decision implies a state");
            if d.expert.as_ref() == Some(&cmd)
                && let Some(ai) = self.experts[usize::from(d.seat.0)].as_mut()
            {
                ai.refused(state, &self.data, &cmd);
            }
            self.refused.push(cmd);
        }
        self.advance()
    }

    fn advance(&mut self) -> Result<Observation, String> {
        loop {
            let state = self.state.as_mut().ok_or("reset first")?;
            if self
                .trace
                .last()
                .is_none_or(|r| r.round != state.round_number)
            {
                record_round(state, &self.homes, &mut self.trace);
            }
            let is_time_limit = matches!(
                state.config.victory_condition,
                VictoryCondition::TimeLimit { .. }
            );
            let round_cap = if self.settings.uncapped_modes && !is_time_limit {
                400
            } else {
                self.limit
            };
            let deadlocked = self
                .deadlock
                .check(state, &self.data, self.settings.deadlock_rounds);
            if state.outcome.is_some() || state.round_number > round_cap || deadlocked {
                return Ok(self.finish());
            }
            let seat = state.active_player;
            let i = usize::from(seat.0);
            let scripted = match self.controls[i] {
                Control::Ai(..) => true,
                Control::Hybrid(_, _, rounds) => state.round_number <= rounds,
                Control::Agent => false,
            };
            match scripted {
                true => {
                    let ai = self.scripted[i].as_mut().expect("scripted seat");
                    self.stats.ai_failures += play_ai_turn(ai, state, &self.data);
                }
                false => {
                    let key = (state.round_number, seat.0);
                    if key != self.turn {
                        self.turn = key;
                        self.turn_commands = 0;
                        self.refused.clear();
                    }
                    if self.turn_commands >= self.settings.max_commands_per_turn {
                        self.stats.forced_end_turns += 1;
                        apply_env_command(
                            state,
                            &self.data,
                            &Command::EndTurn,
                            self.fog_belief_seat,
                        )
                        .map_err(|e| format!("EndTurn: {e}"))?;
                        continue;
                    }
                    return Ok(self.decide(seat));
                }
            }
        }
    }

    fn decide(&mut self, seat: PlayerId) -> Observation {
        let critic_planes = self.critic_planes(seat);
        self.pay_margin(seat);
        let state = self.state.as_ref().expect("checked by advance");
        let data = &*self.data;
        let i = usize::from(seat.0);
        let version = self.settings.obs_version;
        let (belief, commands, planes) = view(
            state,
            data,
            seat,
            &mut self.memory[i],
            &mut self.last_seen[i],
            &mut self.belief_prng,
            &self.refused,
            &SeatSettings {
                obs_version: version,
                obs_size: self.settings.obs_size,
                max_rounds: self.limit,
                max_commands_per_turn: self.settings.max_commands_per_turn,
                extras: self.settings.extras,
            },
        );
        if self.settings.income_reward != 0.0 && self.income_paid[i] != state.round_number {
            self.income_paid[i] = state.round_number;
            let income = state.players[i].turn_income as f32;
            self.pending_reward[i] += self.settings.income_reward * income / 1000.0;
        }
        if self.settings.shaping != 0.0 {
            let phi = self.shaping_eval.evaluate(&planes.features);
            if let Some(prev) = self.potential[i] {
                self.pending_reward[i] += self.settings.shaping * (phi - prev);
            }
            self.potential[i] = Some(phi);
        }
        let expert = self.experts[i]
            .as_mut()
            .map(|ai| ai.next_command(state, data));
        let expert_index = expert
            .as_ref()
            .and_then(|c| find_command(&commands, c))
            .map_or(-1, |k| k as i32);
        let mut action_ints = Vec::new();
        let mut action_floats = Vec::new();
        encode_actions(
            &belief,
            data,
            &commands,
            &mut action_ints,
            &mut action_floats,
            version,
        );
        let territory_phi = if self.settings.territory_obs {
            crate::territory::territory_phi(state, data, seat)
        } else {
            0.0
        };
        let reward = std::mem::take(&mut self.pending_reward[i]);
        let num_actions = commands.len();
        self.decision = Some(Decision {
            seat,
            commands,
            expert,
        });
        Observation {
            seat: seat.0,
            planes: Some(planes),
            action_ints,
            action_floats,
            num_actions,
            reward,
            expert: expert_index,
            done: false,
            outcome: None,
            critic_planes,
            territory_phi,
        }
    }

    /// The true state encoded for `seat` with every tile visible and every unit in it
    /// (`critic_full`), or None. The seat's visibility is swapped for a full one while encoding.
    fn critic_planes(&mut self, seat: PlayerId) -> Option<Planes> {
        if !self.settings.critic_full || self.settings.obs_version < 2 {
            return None;
        }
        let state = self.state.as_mut()?;
        let team = state.team_of(seat);
        let full = VisibilityMap::all(VisibilityState::Visible, &state.map);
        let saved = state.visibility.insert(team, full);
        let planes = encode_v2(
            state,
            &self.data,
            seat,
            self.limit,
            self.settings.extras,
            &[],
        );
        match saved {
            Some(v) => {
                state.visibility.insert(team, v);
            }
            None => {
                state.visibility.remove(&team);
            }
        }
        Some(planes)
    }

    /// Adds the score reward the seat earned since it was last paid.
    fn pay_margin(&mut self, seat: PlayerId) {
        if self.settings.score_reward == 0.0 {
            return;
        }
        let state = self.state.as_ref().expect("a match is on");
        let i = usize::from(seat.0);
        let m = score_margin(state, seat);
        self.pending_reward[i] += self.settings.score_reward * (m - self.margin[i]);
        self.margin[i] = m;
    }

    fn finish(&mut self) -> Observation {
        for i in 0..self.seats() {
            if self.controls[i] == Control::Agent {
                self.pay_margin(PlayerId(i as u8));
                if self.settings.score_potential {
                    self.pending_reward[i] -= self.settings.score_reward * self.margin[i];
                }
            }
        }
        let state = self.state.as_ref().expect("checked by advance");
        let winner = state.outcome.as_ref().map(|o| o.winner);
        let scores: Vec<u16> = state.players.iter().map(|p| p.score.total).collect();
        let total: f32 = scores.iter().map(|s| f32::from(*s)).sum();
        let rewards = (0..self.seats())
            .map(|i| {
                if self.controls[i] != Control::Agent {
                    return 0.0;
                }
                let me = PlayerId(i as u8);
                // The share of the reward pace the match took, at most all of it.
                let pace = self.pace.max(1);
                let took = state.round_number.min(pace) as f32 / pace as f32;
                let end = match winner {
                    Some(w) if state.are_friendly(w, me) => {
                        1.0 + self.settings.speed_reward * (1.0 - took)
                    }
                    Some(_) => -1.0 + self.settings.survival_reward * took,
                    None if total > 0.0 => {
                        self.settings.draw_reward
                            + self.settings.draw_score_weight
                                * (2.0 * f32::from(scores[i]) / total - 1.0)
                    }
                    None => self.settings.draw_reward,
                };
                self.settings.result_scale * end + std::mem::take(&mut self.pending_reward[i])
            })
            .collect();
        let is_time_limit = matches!(
            state.config.victory_condition,
            VictoryCondition::TimeLimit { .. }
        );
        let rounds = if self.settings.uncapped_modes && !is_time_limit {
            state.round_number
        } else {
            state.round_number.min(self.limit)
        };
        self.decision = None;
        Observation {
            seat: 0,
            planes: None,
            action_ints: Vec::new(),
            action_floats: Vec::new(),
            num_actions: 0,
            reward: 0.0,
            expert: -1,
            done: true,
            outcome: Some(Outcome {
                winner: winner.map(|w| w.0),
                rewards,
                rounds,
                scores,
                stats: self.stats,
                map: self.map_id.clone(),
                scenario: self.scenario.clone(),
                positions: self.positions.clone(),
                first: state.first_player.0,
                trace: std::mem::take(&mut self.trace),
            }),
            critic_planes: None,
            territory_phi: 0.0,
        }
    }
}

/// Territory-coverage deadlock tracker for uncapped Conquest & Wonder matches.
///
/// Tracks each player's building-footprint territory tiles (unaffected by units cycling in and
/// out of chokepoints) plus Age/Tech/Wonder/TC/Castle progress. Declares a deadlock draw if no
/// alive player can act/produce, or once `round >= 80` and `deadlock_rounds` consecutive rounds
/// pass without:
/// - any player claiming a genuinely new building tile not in `seen_tiles` (monotonic union
///   between major shifts, so rebuilding a destroyed frontline Tower/Farm never resets it),
/// - any player losing >= 6 building tiles below their baseline or losing/gaining a TC/Castle, or
/// - any player advancing Age, completing a Tech, or holding an active Wonder.
#[derive(Clone, Debug, Default)]
struct DeadlockTracker {
    last_round: u32,
    stale_rounds: u32,
    initialized: bool,
    seen_tiles: Vec<BTreeSet<TilePos>>,
    min_tiles: Vec<usize>,
    key_buildings: Vec<usize>,
    max_age: Vec<u8>,
    max_techs: Vec<u32>,
}

impl DeadlockTracker {
    fn check(&mut self, state: &GameState, data: &GameData, deadlock_rounds: u32) -> bool {
        if deadlock_rounds == 0
            || matches!(
                state.config.victory_condition,
                VictoryCondition::TimeLimit { .. }
            )
        {
            return false;
        }
        if state.round_number == self.last_round {
            return false;
        }
        self.last_round = state.round_number;

        // 1. Immediate impossibility: no alive player has any unit on the map or a working
        // production building with resources/income to ever train a unit.
        let any_can_act = state.players.iter().any(|p| {
            if p.defeated_round.is_some() {
                return false;
            }
            let has_unit = state
                .units
                .values()
                .any(|u| u.owner == p.id && u.pos.is_some());
            if has_unit {
                return true;
            }
            let can_produce = (p.food + p.gold >= 100 || p.turn_income > 0)
                && state.buildings.values().any(|b| {
                    b.owner == p.id
                        && b.is_working()
                        && matches!(
                            b.kind,
                            BuildingKind::TownCenter
                                | BuildingKind::Barracks
                                | BuildingKind::Stable
                                | BuildingKind::ArcheryRange
                                | BuildingKind::Castle
                                | BuildingKind::SiegeWorkshop
                                | BuildingKind::Church
                                | BuildingKind::Port
                        )
                });
            can_produce
        });
        if !any_can_act {
            return true;
        }

        // 2. Territory-coverage stability check (only once the match is past early/mid-game).
        if state.round_number < 80 {
            return false;
        }
        let n = state.players.len();
        let wonder_active = state
            .buildings
            .values()
            .any(|b| b.kind == BuildingKind::Wonder);
        let mut cur_tiles = vec![BTreeSet::new(); n];
        let mut key_blds = vec![0usize; n];
        for b in state.buildings.values() {
            let idx = b.owner.index();
            if idx < n {
                if matches!(b.kind, BuildingKind::TownCenter | BuildingKind::Castle) {
                    key_blds[idx] += 1;
                }
                let fp = data.buildings[&b.kind].footprint;
                for p in state.map.footprint(b.pos, fp) {
                    cur_tiles[idx].insert(p);
                }
            }
        }
        let ages: Vec<u8> = state.players.iter().map(|p| p.age as u8).collect();
        let techs: Vec<u32> = state
            .players
            .iter()
            .map(|p| p.researched_techs.len() as u32)
            .collect();

        if !self.initialized || wonder_active || self.seen_tiles.len() != n {
            self.stale_rounds = 0;
            self.initialized = true;
            self.min_tiles = cur_tiles.iter().map(BTreeSet::len).collect();
            self.seen_tiles = cur_tiles;
            self.key_buildings = key_blds;
            self.max_age = ages;
            self.max_techs = techs;
            return false;
        }

        let mut major_shift = false;
        let mut expanded = false;
        for i in 0..n {
            if ages[i] > self.max_age[i]
                || techs[i] > self.max_techs[i]
                || key_blds[i] != self.key_buildings[i]
                || cur_tiles[i].len() + 6 <= self.min_tiles[i]
            {
                major_shift = true;
            }
            if cur_tiles[i].iter().any(|t| !self.seen_tiles[i].contains(t)) {
                expanded = true;
                self.seen_tiles[i].extend(cur_tiles[i].iter().copied());
            }
        }
        if major_shift {
            self.stale_rounds = 0;
            self.min_tiles = cur_tiles.iter().map(BTreeSet::len).collect();
            self.seen_tiles = cur_tiles;
            self.key_buildings = key_blds;
            self.max_age = ages;
            self.max_techs = techs;
            false
        } else if expanded {
            self.stale_rounds = 0;
            false
        } else {
            self.stale_rounds += 1;
            self.stale_rounds >= deadlock_rounds
        }
    }
}

/// SplitMix64's finaliser: a non-linear mix of `x`.
pub(crate) fn splitmix64(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Builds a strictly fog-honest `GameState` for `seat` from `state`:
/// strips all hidden enemy units & un-scouted enemy buildings (preserving visible ones + `memory`
/// remembered buildings), reseeds `prng`, restores `taken_unseen` on non-visible tiles, filters
/// non-visible relics / flags / wonder timers, sanitizes hidden enemy `PlayerState` fields
/// (resources, techs, `pending_research`, age, history), resets non-friendly visibility maps,
/// recomputes entity ID counters from visible/remembered IDs, and clears `message_log`/`journal`.
pub(crate) fn sanitize_belief_state(
    state: &GameState,
    data: &GameData,
    seat: PlayerId,
    memory: &EnemyMemory,
    last_seen: &BTreeMap<UnitId, Ghost>,
    prng: &mut PrngState,
) -> GameState {
    let mut b = belief_state(state, data, seat, memory, prng);
    let my_team = b.team_of(seat);
    let my_vis = b.visibility[&my_team].clone();

    // Strip hidden passengers on visible enemy units.
    for u in b.units.values_mut() {
        if !state.are_friendly(u.owner, seat) {
            u.transport_passengers.clear();
            u.embarked_in = None;
        }
    }

    // Restore unseen pickups/ruins that `my_team` has not seen gone yet, then clear `taken_unseen`.
    for (pos, taken) in std::mem::take(&mut b.map.taken_unseen) {
        if taken.teams.contains(&my_team)
            && my_vis.get(&state.map, pos) != VisibilityState::Visible
        {
            match taken.what {
                Taken::Pickup(kind) => {
                    b.map.pickups.entry(pos).or_insert(kind);
                }
                Taken::Ruin => {
                    b.map.ruins.insert(pos);
                }
            }
        }
    }

    // Relics can be picked up or dropped unseen: keep only currently visible ones.
    b.map
        .relics
        .retain(|p| my_vis.get(&state.map, *p) == VisibilityState::Visible);

    // Filter white/mill flags to explored tiles and buildings present in the belief state.
    for flags in [&mut b.map.white_flag_tiles, &mut b.map.mill_flag_tiles] {
        flags.retain(|pos, ids| {
            if my_vis.get(&state.map, *pos) == VisibilityState::Blackmap {
                return false;
            }
            ids.retain(|id| b.buildings.contains_key(id));
            !ids.is_empty()
        });
    }

    // Keep wonder timers only for buildings present in the belief state (strips hidden Wonders).
    b.wonder_timers
        .retain(|_, w| b.buildings.contains_key(&w.building_id));

    // Sanitize hidden enemy `PlayerState` fields; preserve public scoreboard `score`, `civ`,
    // `is_ai`, and `defeated_round`.
    let starting_age = b.config.starting_age;
    let starting_techs: BTreeSet<_> = data
        .techs
        .values()
        .filter(|t| t.min_age < starting_age)
        .map(|t| t.id)
        .collect();
    let enemy_ids: Vec<PlayerId> = b
        .players
        .iter()
        .filter(|q| !b.are_friendly(q.id, seat))
        .map(|q| q.id)
        .collect();
    for eid in enemy_ids {
        let mut min_age = starting_age;
        for bld in b.buildings.values().filter(|x| x.owner == eid) {
            let a = data.buildings[&bld.kind].min_age;
            if a > min_age {
                min_age = a;
            }
        }
        for u in b.units.values().filter(|x| x.owner == eid) {
            if let Some(a) = data.units[&u.kind].ages.iter().min()
                && a > min_age
            {
                min_age = a;
            }
        }
        let q = &mut b.players[eid.index()];
        q.age = min_age;
        q.food = 0;
        q.gold = 0;
        q.turn_income = 0;
        q.unit_cap = MIN_UNIT_CAP;
        q.researched_techs = starting_techs.clone();
        q.pending_research = None;
        q.turn_cost_mods.clear();
        q.omen_pct = 0;
        q.damage_to_units = 0;
        q.damage_to_buildings = 0;
        q.ruins_explored = 0;
        q.score_history.clear();
    }

    // Reset non-friendly teams' visibility maps so enemy exploration history cannot leak;
    // then recompute all teams' sight purely from the entities in `b`.
    let base_vis = if b.config.blackmap {
        VisibilityState::Blackmap
    } else if b.config.fog_of_war {
        VisibilityState::FogOfWar
    } else {
        VisibilityState::Visible
    };
    for (&team, vis) in b.visibility.iter_mut() {
        if team != my_team {
            *vis = VisibilityMap::all(base_vis, &b.map);
        }
    }
    refresh_visibility(&mut b, data, &mut Vec::new());

    // Recompute entity ID allocators strictly from visible/remembered IDs so hidden spawns
    // cannot leak through `next_unit_id` / `next_building_id`.
    let max_u = b
        .units
        .keys()
        .chain(last_seen.keys())
        .map(|id| id.0)
        .max()
        .unwrap_or(0);
    let max_b = b
        .buildings
        .keys()
        .chain(memory.buildings.keys())
        .map(|id| id.0)
        .max()
        .unwrap_or(0);
    b.next_unit_id = max_u.saturating_add(1);
    b.next_building_id = max_b.saturating_add(1);
    b.message_log.clear();
    b.journal = Default::default();
    // The seat rarely sees every enemy Villager and Town Center, so by the real rule a search
    // here would take any kill for the win.
    b.config.experiments = b
        .config
        .experiments
        .iter()
        .filter(|e| *e != aok_engine::data::Experiment::LastTown)
        .collect();
    b
}

/// Applies `cmd` to `state`, protecting alive enemies from false Conquest elimination during
/// `EndTurn` inside a fog-honest search clone whenever hidden tiles remain on the map.
fn apply_env_command(
    state: &mut GameState,
    data: &GameData,
    cmd: &Command,
    fog_belief_seat: Option<PlayerId>,
) -> Result<Vec<aok_engine::events::GameEvent>, aok_engine::command::CommandError> {
    let Some(root_seat) = fog_belief_seat.filter(|_| matches!(cmd, Command::EndTurn)) else {
        return apply_command(state, data, cmd);
    };
    let my_team = state.team_of(root_seat);
    let has_fog = state
        .visibility
        .get(&my_team)
        .is_some_and(|v| v.tiles.iter().any(|&t| t != VisibilityState::Visible));
    if !has_fog {
        return apply_command(state, data, cmd);
    }

    let ending_player = state.active_player;
    let saved_enemy_score: Option<(usize, Score, usize)> =
        if !state.are_friendly(ending_player, root_seat) {
            let p = &state.players[ending_player.index()];
            Some((ending_player.index(), p.score, p.score_history.len()))
        } else {
            None
        };

    // Insert temporary 0-HP off-map sentinels for alive enemies with no visible units/anchors so
    // `check_elimination` does not falsely declare victory while fog tiles remain unexplored.
    let mut sentinels = Vec::new();
    for i in 0..state.players.len() {
        let id = PlayerId(i as u8);
        if state.are_friendly(id, root_seat) || state.players[i].defeated_round.is_some() {
            continue;
        }
        let has_unit = state.units.values().any(|u| u.owner == id);
        let has_anchor = state.buildings.values().any(|b| {
            b.owner == id && matches!(b.kind, BuildingKind::TownCenter | BuildingKind::Castle)
        });
        if !has_unit && !has_anchor {
            let sid = UnitId(u32::MAX - u32::from(id.0));
            if !state.units.contains_key(&sid) {
                state.units.insert(
                    sid,
                    UnitInstance {
                        id: sid,
                        kind: UnitKind::Militia,
                        owner: id,
                        hp: 0,
                        pos: None,
                        age_bits: AgeSet::EMPTY,
                        battles_entered: 0,
                        has_moved: true,
                        has_acted: true,
                        move_points: 0,
                        is_newly_trained: false,
                        carried_relic: false,
                        transport_passengers: Vec::new(),
                        embarked_in: None,
                        stat_mod: None,
                    },
                );
                sentinels.push(sid);
            }
        }
    }

    let res = apply_command(state, data, cmd);
    for sid in sentinels {
        state.units.remove(&sid);
    }
    if let Some((idx, score, hist_len)) = saved_enemy_score {
        let p = &mut state.players[idx];
        p.score = score;
        p.score_history.truncate(hist_len);
    }
    res
}

/// The starting position whose objects `player` holds at the start of a match: a position's
/// first object tile has one of its units or buildings on it. 255 if none matches.
fn start_position(state: &GameState, map: &MapFile, player: PlayerId) -> u8 {
    let holds = |pos| {
        state
            .units
            .values()
            .any(|u| u.owner == player && u.pos == Some(pos))
            || state
                .buildings
                .values()
                .any(|b| b.owner == player && b.pos == pos)
    };
    map.starting_positions
        .iter()
        .position(|p| p.objects.first().is_some_and(|o| holds(o.pos)))
        .map_or(u8::MAX, |k| k as u8)
}

/// Updates `seen` with the enemy units in sight in `belief` (`seat`'s view) and returns the
/// ghosts: units seen before, out of sight now, whose last tile is out of sight too. A ghost is
/// forgotten once its tile is in sight again. A unit that reappears elsewhere replaces its ghost,
/// as a human would recognise it.
pub(crate) fn remember(
    seen: &mut BTreeMap<UnitId, Ghost>,
    belief: &GameState,
    data: &GameData,
    seat: PlayerId,
) -> Vec<Ghost> {
    let vis = &belief.visibility[&belief.team_of(seat)];
    let in_sight = |p| vis.get(&belief.map, p) == VisibilityState::Visible;
    seen.retain(|_, g| !in_sight(g.pos));
    for u in belief.units.values() {
        if belief.are_friendly(u.owner, seat) {
            continue;
        }
        let Some(pos) = u.pos.filter(|p| in_sight(*p)) else {
            continue;
        };
        seen.insert(
            u.id,
            Ghost {
                pos,
                kind: u.kind,
                owner: u.owner,
                hp: u.hp,
                stats: unit_stats(belief, data, u),
                round: belief.round_number,
            },
        );
    }
    seen.iter()
        .filter(|(id, _)| !belief.units.contains_key(id))
        .map(|(_, g)| g.clone())
        .collect()
}

/// `player`'s latest score total minus the best enemy's, in thousands (REQUIREMENTS.md §13.4).
pub fn score_margin(state: &GameState, player: PlayerId) -> f32 {
    let best_enemy = state
        .players
        .iter()
        .filter(|q| !state.are_friendly(q.id, player))
        .map(|q| q.score.total)
        .max()
        .unwrap_or(0);
    (f32::from(state.player(player).score.total) - f32::from(best_enemy)) / 1000.0
}

/// Plays a scripted AI's whole turn; returns its failures (refusals its own view allowed not,
/// stalls), as `aok-sim` counts them.
fn play_ai_turn(ai: &mut AiPlayer, state: &mut GameState, data: &GameData) -> u32 {
    let mut failures = 0;
    for n in 1.. {
        let cmd = ai.next_command(state, data);
        let ends = cmd == Command::EndTurn;
        if apply_command(state, data, &cmd).is_err() {
            if ai.refused(state, data, &cmd) == Refusal::Bug {
                failures += 1;
            }
            if ends {
                break;
            }
        }
        if ends || state.outcome.is_some() {
            break;
        }
        if n >= MAX_AI_COMMANDS {
            failures += 1;
            let _ = apply_command(state, data, &Command::EndTurn);
            break;
        }
    }
    failures
}
