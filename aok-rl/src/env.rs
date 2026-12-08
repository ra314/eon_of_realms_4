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
use crate::seat::{SeatSettings, view};
use aok_engine::ai::{AiData, AiPlayer, EnemyMemory, Evaluator, LinearEvaluator, Refusal};
use aok_engine::command::Command;
use aok_engine::data::building::BuildingKind;
use aok_engine::data::map::MapFile;
use aok_engine::data::map::TilePos;
use aok_engine::data::{Age, CivId, GameData, UnitKind};
use aok_engine::mutation::{apply_command, setup_match};
use aok_engine::prng::PrngState;
use aok_engine::state::{
    AiPersonality, Difficulty, GameState, PlayerId, UnitId, VictoryCondition, VisibilityMap,
    VisibilityState,
};
use aok_sim::{MapChoice, MatchOptions, MatchSpec, Seat, load_map, match_config, parse_map};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
    /// The match is a draw after this round.
    pub max_rounds: u32,
    /// `dark`, `feudal`, `castle` or `imperial`; several, comma-separated, for one per episode
    /// at random.
    pub age: String,
    /// `conquest`, `wonder` or `time_limit` (the match ends after `max_rounds`, won by the best
    /// score among the players left: REQUIREMENTS.md §13.6); several, comma-separated, for one
    /// per episode at random.
    pub victory: String,
    /// Fog of war: `on`, `off`, or `random` (each episode).
    pub fog_of_war: String,
    /// Blackmap (unexplored tiles hidden): `on`, `off`, or `random` (each episode).
    pub blackmap: String,
    /// Optional rules, as for `aok-sim --options`: `garrison,fire,walls,wrap`.
    pub options: String,
    /// Heroes: off places a basic unit where each hero would start and disables hero training.
    pub heroes: bool,
    /// Civilization bonuses (resources, costs, the bonus tech in the score); off makes the
    /// civilizations play alike once heroes are off too.
    pub civ_specials: bool,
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
            age: "dark".into(),
            victory: "conquest".into(),
            fog_of_war: "on".into(),
            blackmap: "on".into(),
            options: String::new(),
            heroes: true,
            civ_specials: true,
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
    victories: Vec<VictoryCondition>,
    fog_of_war: Toggle,
    blackmap: Toggle,
    options: MatchOptions,
    heroes: bool,
    civ_specials: bool,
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
    score_reward: f32,
    score_potential: bool,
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
        match self {
            Toggle::On => true,
            Toggle::Off => false,
            Toggle::Random => pick.pick_one(2) == 1,
        }
    }
}

/// One of `items`, drawn from `pick` only when there is a choice.
fn choose<T: Copy>(items: &[T], pick: &mut PrngState) -> T {
    if items.len() == 1 {
        items[0]
    } else {
        items[pick.pick_one(items.len() as u32) as usize]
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
            ages: self
                .age
                .split(',')
                .map(parse_age)
                .collect::<Result<_, _>>()?,
            victories: self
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
                .collect::<Result<_, _>>()?,
            fog_of_war: toggle("fog_of_war", &self.fog_of_war)?,
            blackmap: toggle("blackmap", &self.blackmap)?,
            options: MatchOptions::parse(&self.options)?,
            heroes: self.heroes,
            civ_specials: self.civ_specials,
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
            score_reward: self.score_reward,
            score_potential: self.score_potential,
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
    /// `replay`: the entry to take whatever the map weights now say.
    forced_entry: Option<usize>,
    /// This episode's round limit (`map_max_rounds`).
    limit: u32,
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
            forced_entry: None,
            limit: 0,
            positions: Vec::new(),
            trace: Vec::new(),
            homes: Vec::new(),
            turn: (0, 0),
            turn_commands: 0,
            refused: Vec::new(),
            decision: None,
            stats: Stats::default(),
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

    /// Fast in-memory clone for play-time turn search: switches all seats to `Control::Agent`
    /// (so our own policy models the opponent's reply fairly) and enables `critic_full`.
    pub fn clone_for_search(&self) -> Result<Self, String> {
        if self.state.is_none() || self.decision.is_none() {
            return Err("cannot fork environment between episodes".into());
        }
        let n = self.controls.len();
        let mut settings = self.settings.clone();
        settings.controls = vec![Control::Agent; n];
        settings.critic_full = true;
        settings.expert = None;
        Ok(Self {
            settings,
            controls: vec![Control::Agent; n],
            data: self.data.clone(),
            ai: self.ai.clone(),
            shaping_eval: self.shaping_eval.clone(),
            state: self.state.clone(),
            scripted: (0..n).map(|_| None).collect(),
            experts: (0..n).map(|_| None).collect(),
            memory: self.memory.clone(),
            last_seen: self.last_seen.clone(),
            belief_prng: self.belief_prng.clone(),
            potential: self.potential.clone(),
            margin: self.margin.clone(),
            pending_reward: self.pending_reward.clone(),
            income_paid: self.income_paid.clone(),
            map_id: self.map_id.clone(),
            scenario: self.scenario.clone(),
            pace: self.pace,
            episode_seed: self.episode_seed,
            entry: self.entry,
            actions: Vec::new(),
            forced_entry: self.forced_entry,
            limit: self.limit,
            positions: self.positions.clone(),
            turn: self.turn,
            turn_commands: self.turn_commands,
            refused: self.refused.clone(),
            decision: self.decision.clone(),
            stats: self.stats,
            trace: Vec::new(),
            homes: self.homes.clone(),
        })
    }

    /// The episode under way, to carry it over a restart: its seed, its entry of `maps` and the
    /// actions so far (`replay` resumes it). None between episodes.
    pub fn snapshot(&self) -> Option<Snapshot> {
        self.decision.as_ref()?;
        Some(Snapshot {
            seed: self.episode_seed,
            entry: self.entry,
            actions: self.actions.clone(),
            check: self.fingerprint(),
        })
    }

    /// Replays a `snapshot`'s episode: the same match from its seed and entry (whatever the map
    /// weights are now), then its actions. The engine and the scripted AIs are deterministic, so
    /// this lands where the snapshot was taken; `check` confirms it.
    pub fn replay(&mut self, snap: &Snapshot) -> Result<Observation, String> {
        self.forced_entry = Some(snap.entry);
        let first = self.reset(snap.seed);
        self.forced_entry = None;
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
        let entry = self.forced_entry.unwrap_or(entry);
        if entry >= s.maps.len() {
            return Err(format!("replay: map entry {entry} of {}", s.maps.len()));
        }
        let (map, map_age, map_fog, scenario) = s.maps[entry].clone();
        let starting_age = match map_age {
            Some(age) => age,
            None => choose(&s.ages, &mut pick),
        };
        let limit = s.map_limits[entry];
        let victory = match choose(&s.victories, &mut pick) {
            VictoryCondition::TimeLimit { .. } => VictoryCondition::TimeLimit { rounds: limit },
            v => v,
        };
        let fog_of_war = map_fog.unwrap_or_else(|| s.fog_of_war.resolve(&mut pick));
        let blackmap = map_fog.unwrap_or_else(|| s.blackmap.resolve(&mut pick));
        // Drawn only when listed, so fixed settings replay as before.
        let (mut options, mut heroes, mut civ_specials) = (s.options, s.heroes, s.civ_specials);
        for name in &s.random_options {
            let on = pick.pick_one(2) == 1;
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
        let state = self.state.as_mut().expect("a decision implies a state");
        self.turn_commands += 1;
        self.stats.agent_commands += 1;
        if apply_command(state, &self.data, &cmd).is_err() {
            // Allowed by the seat's view but not by the real state: something unseen was in
            // the way, as for a human. The seat chooses again without it.
            if cmd == Command::EndTurn {
                return Err("the engine refused EndTurn".into());
            }
            self.stats.hidden_refusals += 1;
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
            if state.outcome.is_some() || state.round_number > self.limit {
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
                        apply_command(state, &self.data, &Command::EndTurn)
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
                rounds: state.round_number.min(self.limit),
                scores,
                stats: self.stats,
                map: self.map_id.clone(),
                scenario: self.scenario.clone(),
                positions: self.positions.clone(),
                first: state.first_player.0,
                trace: std::mem::take(&mut self.trace),
            }),
            critic_planes: None,
        }
    }
}

/// SplitMix64's finaliser: a non-linear mix of `x`.
fn splitmix64(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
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
