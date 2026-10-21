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
use crate::encode::{Planes, encode};
use aok_engine::ai::belief_state;
use aok_engine::ai::{AiData, AiPlayer, EnemyMemory, Evaluator, LinearEvaluator, Refusal};
use aok_engine::command::Command;
use aok_engine::data::{Age, CivId, GameData};
use aok_engine::mutation::world::refresh_visibility;
use aok_engine::mutation::{apply_command, setup_match};
use aok_engine::prng::PrngState;
use aok_engine::query::legal_commands;
use aok_engine::state::{AiPersonality, Difficulty, GameState, PlayerId, VictoryCondition};
use aok_sim::{MapChoice, MatchOptions, MatchSpec, Seat, load_map, match_config, parse_map};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Commands in one scripted AI turn at most; more is a stall (as in `aok-sim`).
const MAX_AI_COMMANDS: u32 = 600;

/// The environment's settings, from JSON (Python passes a dict). Every field has a default.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvConfig {
    /// One entry per seat: `"agent"` or `"ai:PERSONALITY[:DIFFICULTY]"`.
    pub seats: Vec<String>,
    /// Maps, one per episode in turn: a file in `maps_dir` by name, or `random:STYLE[:SIDE]`.
    pub maps: Vec<String>,
    pub maps_dir: String,
    /// Observations cover a `obs_size × obs_size` grid; larger maps are refused.
    pub obs_size: usize,
    /// The match is a draw after this round.
    pub max_rounds: u32,
    /// `dark`, `feudal`, `castle` or `imperial`.
    pub age: String,
    /// `conquest` or `wonder`.
    pub victory: String,
    /// Optional rules, as for `aok-sim --options`: `garrison,fire,walls,wrap`.
    pub options: String,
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
    /// A draw (round limit) rewards `draw_score_weight × (2 × score share − 1)`; win +1, loss −1.
    pub draw_score_weight: f32,
    /// Rotate the seats by a random amount each episode, so an agent seat does not always
    /// move first (civilizations stay with their seat number).
    pub shuffle_seats: bool,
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
            maps_dir: "Maps".into(),
            obs_size: 32,
            max_rounds: 80,
            age: "dark".into(),
            victory: "conquest".into(),
            options: String::new(),
            civs: Vec::new(),
            expert: None,
            max_commands_per_turn: 200,
            shaping: 0.0,
            shaping_personality: "ave".into(),
            draw_score_weight: 0.0,
            shuffle_seats: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Agent,
    Ai(AiPersonality, Difficulty),
}

/// The config, checked and parsed.
#[derive(Clone, Debug)]
struct Settings {
    controls: Vec<Control>,
    maps: Vec<MapChoice>,
    maps_dir: String,
    obs_size: usize,
    max_rounds: u32,
    age: Age,
    victory: VictoryCondition,
    options: MatchOptions,
    civs: Vec<CivId>,
    expert: Option<(AiPersonality, Difficulty)>,
    max_commands_per_turn: u32,
    shaping: f32,
    shaping_personality: AiPersonality,
    draw_score_weight: f32,
    shuffle_seats: bool,
}

fn personality(s: &str) -> Result<AiPersonality, String> {
    match s.to_ascii_lowercase().as_str() {
        "attila" => Ok(AiPersonality::Attila),
        "turtle" => Ok(AiPersonality::Turtle),
        "ave" => Ok(AiPersonality::Ave),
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
                None => Err(format!(
                    "seat {s}: expected agent or ai:PERSONALITY:DIFFICULTY"
                )),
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
                .map(|m| parse_map(m))
                .collect::<Result<_, _>>()?,
            maps_dir: self.maps_dir.clone(),
            obs_size: self.obs_size,
            max_rounds: self.max_rounds,
            age: match self.age.as_str() {
                "dark" => Age::Dark,
                "feudal" => Age::Feudal,
                "castle" => Age::Castle,
                "imperial" => Age::Imperial,
                a => return Err(format!("unknown age {a}")),
            },
            victory: match self.victory.as_str() {
                "conquest" => VictoryCondition::Conquest,
                "wonder" => VictoryCondition::Wonder {
                    rounds_required: 15,
                },
                v => return Err(format!("unknown victory {v}")),
            },
            options: MatchOptions::parse(&self.options)?,
            civs,
            expert: self.expert.as_deref().map(ai_spec).transpose()?,
            max_commands_per_turn: self.max_commands_per_turn.max(1),
            shaping: self.shaping,
            shaping_personality: personality(&self.shaping_personality)?,
            draw_score_weight: self.draw_score_weight,
            shuffle_seats: self.shuffle_seats,
        })
    }
}

/// How an episode went.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Outcome {
    /// The winning seat; `None` for a draw at the round limit.
    pub winner: Option<u8>,
    /// Every seat's last reward (0 for scripted seats): the end of the match plus any shaping
    /// earned since the seat's last observation.
    pub rewards: Vec<f32>,
    pub rounds: u32,
    pub scores: Vec<u16>,
    pub stats: Stats,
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
}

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
    belief_prng: PrngState,
    potential: Vec<Option<f32>>,
    pending_reward: Vec<f32>,
    /// The agent turn under way: its round and seat, its commands, the commands refused in it.
    turn: (u32, u8),
    turn_commands: u32,
    refused: Vec<Command>,
    decision: Option<Decision>,
    stats: Stats,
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
            belief_prng: PrngState::from_seed(0),
            potential: Vec::new(),
            pending_reward: Vec::new(),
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

    pub fn state(&self) -> Option<&GameState> {
        self.state.as_ref()
    }

    /// The command behind action `index` of the current decision.
    pub fn command(&self, index: usize) -> Option<&Command> {
        self.decision.as_ref()?.commands.get(index)
    }

    /// Starts an episode from `seed` (map, civilizations, the match's dice) and runs to the
    /// first agent decision.
    pub fn reset(&mut self, seed: u64) -> Result<Observation, String> {
        let s = &self.settings;
        let n = s.controls.len();
        let mut pick = PrngState::from_seed(seed ^ 0x5EED_C1F5);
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
                        Control::Ai(p, d) => (*p, *d),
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
        let spec = MatchSpec {
            seed,
            map: s.maps[(seed % s.maps.len() as u64) as usize].clone(),
            seats,
            max_rounds: s.max_rounds,
            starting_age: s.age,
            victory: s.victory,
            trace: false,
            options: s.options,
        };
        let map = load_map(&spec, &s.maps_dir, &self.data)?;
        if usize::from(map.width.max(map.height)) > s.obs_size {
            return Err(format!(
                "map {} is {}×{}, larger than obs_size {}",
                map.id, map.width, map.height, s.obs_size
            ));
        }
        let (state, _) = setup_match(match_config(&spec, &map), &map, &self.data)
            .map_err(|e| format!("setup: {e}"))?;
        self.scripted = (0..n)
            .map(|i| match self.controls[i] {
                Control::Ai(..) => AiPlayer::for_seat(&state, PlayerId(i as u8), &self.ai),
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
        self.belief_prng = PrngState::from_seed(seed ^ 0xBE11_EF00);
        self.potential = vec![None; n];
        self.pending_reward = vec![0.0; n];
        self.turn = (u32::MAX, 0);
        self.turn_commands = 0;
        self.refused.clear();
        self.decision = None;
        self.stats = Stats::default();
        self.state = Some(state);
        self.advance()
    }

    /// Plays action `action` of the current decision (−1: the expert's choice) and runs to the
    /// next agent decision or the end.
    pub fn step(&mut self, action: i64) -> Result<Observation, String> {
        let d = self
            .decision
            .take()
            .ok_or("no decision pending: reset first, or the episode is over")?;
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
            if state.outcome.is_some() || state.round_number > self.settings.max_rounds {
                return Ok(self.finish());
            }
            let seat = state.active_player;
            let i = usize::from(seat.0);
            match self.controls[i] {
                Control::Ai(..) => {
                    let ai = self.scripted[i].as_mut().expect("scripted seat");
                    self.stats.ai_failures += play_ai_turn(ai, state, &self.data);
                }
                Control::Agent => {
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
        let state = self.state.as_ref().expect("checked by advance");
        let data = &*self.data;
        let i = usize::from(seat.0);
        self.memory[i].observe(state, data, seat);
        let mut belief = belief_state(state, data, seat, &self.memory[i], &mut self.belief_prng);
        refresh_visibility(&mut belief, data, &mut Vec::new());
        let mut commands = legal_commands(&belief, data);
        commands.retain(|c| !self.refused.contains(c));
        let planes = encode(
            &belief,
            data,
            seat,
            self.settings.obs_size,
            self.settings.max_rounds,
        );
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
        }
    }

    fn finish(&mut self) -> Observation {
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
                let end = match winner {
                    Some(w) if state.are_friendly(w, me) => 1.0,
                    Some(_) => -1.0,
                    None if total > 0.0 => {
                        self.settings.draw_score_weight * (2.0 * f32::from(scores[i]) / total - 1.0)
                    }
                    None => 0.0,
                };
                end + std::mem::take(&mut self.pending_reward[i])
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
                rounds: state.round_number.min(self.settings.max_rounds),
                scores,
                stats: self.stats,
            }),
        }
    }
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
