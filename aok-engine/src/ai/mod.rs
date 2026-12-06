//! The AI (ARCHITECTURE.md §14). An `AiPlayer` plays one seat like a human: it reads the state,
//! returns one command at a time, and never writes the real state.
//!
//! Each call builds the AI's view of the state (`belief`), so whatever the last command revealed
//! is taken into account. The first call of a turn runs the strategy layer; the turn then goes
//! through phases: Age Up, research and trading; each unit's move and action; training.

mod belief;
mod ds;
mod economy;
mod eval;
mod features;
mod influence;
mod paths;
mod scripted;
mod strategy;
mod tactics;
mod values;
mod weights;

pub use belief::{EnemyMemory, belief_state};
pub use eval::{Evaluator, LinearEvaluator};
pub use features::{Feature, Features, extract_features};
pub use influence::Threat;
pub use paths::{DistanceField, UNREACHABLE};
pub use weights::{AiData, AiDataError, AiSearch, AiWeights, StrategyWeights};

use crate::command::Command;
use crate::data::GameData;
use crate::data::building::BuildingKind;
use crate::data::map::TilePos;
use crate::data::unit::Ability;
use crate::mutation::validate_command;
use crate::mutation::world::refresh_visibility;
use crate::prng::PrngState;
use crate::state::{AiPersonality, BuildingId, Difficulty, GameState, PlayerId, UnitId};
use economy::{Claims, Task};
use paths::FieldCache;
use std::collections::{BTreeSet, VecDeque};
use strategy::Plan;

/// Commands of the turn-start phase at most, as a guard against a trade loop.
const MAX_START_COMMANDS: u32 = 8;

pub struct AiPlayer {
    player: PlayerId,
    match_id: u64,
    weights: AiWeights,
    search: AiSearch,
    eval: Box<dyn Evaluator>,
    prng: PrngState,
    memory: EnemyMemory,
    /// Building sites the engine refused although the AI's view allowed them: something
    /// unseen is in the way (a Town Center in fog). Not tried again.
    blocked_sites: BTreeSet<TilePos>,
    turn: Option<Turn>,
    /// A mission's scripted or dormant seat plays by its script instead.
    script: Option<scripted::Scripted>,
    /// A DS personality plays by the ported ROM AI instead.
    ds: Option<ds::DsAi>,
}

/// Why the engine refused a command the AI chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The AI's view allowed it: something it could not see was in the way, as for a human.
    Hidden,
    /// The AI's view did not allow it either: an AI bug.
    Bug,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Start,
    /// Towers, Castles and Town Centers fire before the units move (building attacks option).
    Fire,
    Units,
    Production,
    Done,
}

struct Turn {
    round: u32,
    plan: Plan,
    phase: Phase,
    start_commands: u32,
    tasks: Vec<Task>,
    claims: Claims,
    queue: VecDeque<UnitId>,
    fields: FieldCache,
    /// The rest of a unit's decision (the action after its move).
    follow_up: VecDeque<Command>,
    buildings: VecDeque<BuildingId>,
    military_left: u32,
}

/// After a load, plays the DS AIs in `ais` alongside the match's log, as the frontend plays them
/// (`next_command`, and `refused` for a command the engine refuses), so each rebuilds the memory
/// it had: its villager projects, battle groups and their targets, enemy sightings (the ROM saves
/// these, `TacticalManager::Load`). The DS AI is deterministic, so it chooses again exactly the
/// commands it chose then. A seat whose logged commands its AI does not choose (another controller
/// had it for a while) stops being followed and is returned: give it a fresh AI.
pub fn catch_up(
    ais: &mut std::collections::BTreeMap<PlayerId, AiPlayer>,
    log: &crate::replay::ActionLog,
    data: &GameData,
) -> Vec<PlayerId> {
    /// More refusals than any turn makes: past this the AI is not the one that played.
    const MAX_TRIES: usize = 10_000;
    let mut following: BTreeSet<PlayerId> = ais
        .iter()
        .filter(|(_, a)| a.ds.is_some())
        .map(|(p, _)| *p)
        .collect();
    let mut lost = Vec::new();
    let mut state = log.seed_state.clone();
    for entry in &log.entries {
        let p = entry.player;
        // A dialogue reply is the person's, whoever's turn it is.
        if following.contains(&p)
            && !matches!(entry.command, Command::ScriptReply { .. })
            && let Some(ai) = ais.get_mut(&p)
        {
            let mut matched = false;
            for _ in 0..MAX_TRIES {
                let c = ai.next_command(&state, data);
                if c == entry.command {
                    matched = true;
                    break;
                }
                if validate_command(&state, data, &c).is_ok() {
                    break;
                }
                ai.refused(&state, data, &c);
            }
            if !matched {
                following.remove(&p);
                lost.push(p);
            }
        }
        if crate::mutation::apply_command(&mut state, data, &entry.command).is_err() {
            break;
        }
    }
    lost
}

impl AiPlayer {
    pub fn new(
        player: PlayerId,
        match_id: u64,
        personality: AiPersonality,
        difficulty: Difficulty,
        ai: &AiData,
    ) -> Self {
        // The DS ports have no weights of their own; the default ones fill the unused fields.
        let weights_key = if personality.is_ds() {
            AiPersonality::Ave
        } else {
            personality
        };
        let weights = ai.personalities[&weights_key].clone();
        let eval = Box::new(LinearEvaluator::new(&weights.eval));
        Self {
            player,
            match_id,
            weights,
            search: ai.difficulties[&difficulty].clone(),
            eval,
            prng: PrngState::from_seed(seed(match_id, 0, player)),
            memory: EnemyMemory::default(),
            blocked_sites: BTreeSet::new(),
            turn: None,
            script: None,
            ds: ds::DsAi::new(player, match_id, personality, difficulty),
        }
    }

    /// The AI for an AI seat of the match, with its personality and difficulty (Ave and
    /// Medium when unset), or the script of a mission's scripted seat; `None` for a human seat.
    pub fn for_seat(state: &GameState, player: PlayerId, ai: &AiData) -> Option<Self> {
        let pc = state.config.player_configs.get(player.index())?;
        pc.is_ai.then(|| {
            let mut p = Self::new(
                player,
                state.config.match_id,
                pc.personality.unwrap_or(AiPersonality::Ave),
                pc.difficulty.unwrap_or(Difficulty::Medium),
                ai,
            );
            p.script = state
                .config
                .mission
                .as_ref()
                .and_then(|m| m.seats.get(player.index()))
                .and_then(|seat| scripted::Scripted::new(&seat.controller));
            p
        })
    }

    pub fn player(&self) -> PlayerId {
        self.player
    }

    /// Replaces the evaluator, e.g. with a tuned or learned one (§14.10).
    pub fn set_evaluator(&mut self, eval: Box<dyn Evaluator>) {
        self.eval = eval;
    }

    /// The next command for this player's turn; `EndTurn` once the turn is done. Call again
    /// after submitting each command. A command the engine refuses is skipped, not retried.
    pub fn next_command(&mut self, state: &GameState, data: &GameData) -> Command {
        if state.active_player != self.player || state.outcome.is_some() {
            return Command::EndTurn;
        }
        if let Some(script) = self.script.as_mut() {
            return script.next_command(state, data, self.player);
        }
        if let Some(ds) = self.ds.as_mut() {
            // Like the ROM's AI, the DS port reads the whole state for its economy; its army
            // knows only the enemies it sees, except at Hard.
            return ds.next_command(state, data);
        }
        self.memory.observe(state, data, self.player);
        if self
            .turn
            .as_ref()
            .is_none_or(|t| t.round != state.round_number)
        {
            self.prng = PrngState::from_seed(seed(self.match_id, state.round_number, self.player));
            self.turn = None;
        }
        let mut belief = self.belief(state, data);
        let threat = Threat::compute(&belief, data, self.player);
        if self.turn.is_none() {
            self.turn = Some(self.start_turn(&belief, data));
        }
        loop {
            let turn = self.turn.as_mut().expect("started above");
            if let Some(cmd) = turn.follow_up.pop_front() {
                if valid(&belief, data, &cmd) {
                    return cmd;
                }
                continue;
            }
            match turn.phase {
                Phase::Start => {
                    turn.start_commands += 1;
                    let diligent = self.diligent();
                    let turn = self.turn.as_mut().expect("started above");
                    let cmd = (turn.start_commands <= MAX_START_COMMANDS && diligent)
                        .then(|| {
                            economy::turn_start_command(
                                &belief,
                                data,
                                self.player,
                                &turn.plan,
                                &turn.tasks,
                                &self.weights.strategy,
                            )
                        })
                        .flatten();
                    match cmd {
                        Some(c) if valid(&belief, data, &c) => return c,
                        _ => {
                            turn.phase = Phase::Fire;
                            turn.buildings = belief
                                .buildings
                                .values()
                                .filter(|b| b.owner == self.player)
                                .map(|b| b.id)
                                .collect();
                        }
                    }
                }
                Phase::Fire => {
                    let Some(b) = turn.buildings.pop_front() else {
                        turn.phase = Phase::Units;
                        turn.queue = unit_order(&belief, data, self.player);
                        continue;
                    };
                    if belief.buildings.contains_key(&b)
                        && let Some(cmd) = tactics::building_fire(&belief, data, b)
                    {
                        return cmd;
                    }
                }
                Phase::Units => {
                    let Some(unit) = turn.queue.pop_front() else {
                        turn.phase = Phase::Production;
                        let p = belief.player(self.player);
                        let money = (p.food.saturating_sub(turn.plan.reserve.food)
                            + p.gold.saturating_sub(turn.plan.reserve.gold))
                            as u64;
                        turn.military_left =
                            (money * u64::from(self.weights.strategy.army_share_pct) / 100) as u32;
                        turn.buildings = belief
                            .buildings
                            .values()
                            .filter(|b| b.owner == self.player)
                            .map(|b| b.id)
                            .collect();
                        continue;
                    };
                    let Some(u) = belief.units.get(&unit) else {
                        continue;
                    };
                    if u.owner != self.player {
                        continue;
                    }
                    let rec = &data.units[&u.kind];
                    let villager = rec.abilities.contains(Ability::Build);
                    if villager && !self.diligent() {
                        continue;
                    }
                    let turn = self.turn.as_mut().expect("started above");
                    let cmds = if villager {
                        economy::villager_commands(
                            &belief,
                            data,
                            self.player,
                            unit,
                            &turn.plan,
                            &turn.tasks,
                            &mut turn.claims,
                            &threat,
                            &mut turn.fields,
                        )
                    } else {
                        let t = tactics::Tactics {
                            data,
                            player: self.player,
                            plan: &turn.plan,
                            threat: &threat,
                            eval: self.eval.as_ref(),
                            search: &self.search,
                            w: &self.weights.strategy,
                        };
                        t.decide(&mut belief, unit, &mut self.prng, &mut turn.fields)
                    };
                    turn.follow_up.extend(cmds);
                }
                Phase::Production => {
                    let Some(b) = turn.buildings.pop_front() else {
                        turn.phase = Phase::Done;
                        continue;
                    };
                    if !belief.buildings.contains_key(&b) || !self.diligent() {
                        continue;
                    }
                    let turn = self.turn.as_mut().expect("started above");
                    if let Some(cmd) = economy::training_command(
                        &belief,
                        data,
                        self.player,
                        b,
                        &turn.plan,
                        &self.weights.strategy,
                        &mut turn.military_left,
                    ) && valid(&belief, data, &cmd)
                    {
                        // A building trains once per turn; the next call moves on.
                        return cmd;
                    }
                }
                Phase::Done => return Command::EndTurn,
            }
        }
    }

    /// Tells the AI the engine refused `cmd`, which it returned for `state`. A building site
    /// refused for hidden reasons is not tried again.
    pub fn refused(&mut self, state: &GameState, data: &GameData, cmd: &Command) -> Refusal {
        let mut scratch = self.prng;
        let mut b = belief_state(state, data, self.player, &self.memory, &mut scratch);
        refresh_visibility(&mut b, data, &mut Vec::new());
        if !valid(&b, data, cmd) {
            return Refusal::Bug;
        }
        if let Command::BuildBuilding { pos, .. } = cmd {
            self.blocked_sites.insert(*pos);
        }
        Refusal::Hidden
    }

    /// Whether to take up the next economic opportunity (`AiSearch::effort_pct`).
    fn diligent(&mut self) -> bool {
        self.search.effort_pct >= 100 || self.prng.roll_percent(u32::from(self.search.effort_pct))
    }

    /// The AI's view (§14.3), with enemy sight brought up to date with what the view removed.
    fn belief(&mut self, state: &GameState, data: &GameData) -> GameState {
        let mut b = belief_state(state, data, self.player, &self.memory, &mut self.prng);
        refresh_visibility(&mut b, data, &mut Vec::new());
        b
    }

    fn start_turn(&self, belief: &GameState, data: &GameData) -> Turn {
        let plan = strategy::make_plan(belief, data, self.player, &self.weights.strategy);
        let mut tasks =
            economy::build_tasks(belief, data, self.player, &plan, &self.weights.strategy);
        tasks.retain(|t| !self.blocked_sites.contains(&t.tile));
        Turn {
            round: belief.round_number,
            plan,
            phase: Phase::Start,
            start_commands: 0,
            tasks,
            claims: Claims::default(),
            queue: VecDeque::new(),
            fields: FieldCache::default(),
            follow_up: VecDeque::new(),
            buildings: VecDeque::new(),
            military_left: 0,
        }
    }
}

fn valid(belief: &GameState, data: &GameData, cmd: &Command) -> bool {
    validate_command(belief, data, cmd).is_ok()
}

/// Heroes first (their powers help the rest), then ranged units, then melee, then Monks,
/// then Villagers. Units standing on own buildings go early, to free the spawn tiles.
fn unit_order(belief: &GameState, data: &GameData, player: PlayerId) -> VecDeque<UnitId> {
    let mut units: Vec<(u8, u8, UnitId)> = belief
        .units
        .values()
        .filter(|u| u.owner == player && u.pos.is_some())
        .map(|u| {
            let rec = &data.units[&u.kind];
            let class = if rec.is_hero {
                0
            } else if rec.abilities.contains(Ability::Build) {
                4
            } else if rec.heal_amount > 0 {
                3
            } else if rec.attack_range > 1 {
                1
            } else {
                2
            };
            let on_building = u.pos.and_then(|p| belief.building_at(p)).is_some_and(|b| {
                b.owner == player && b.is_complete && b.kind != BuildingKind::Farm
            });
            (class, u8::from(!on_building), u.id)
        })
        .collect();
    units.sort();
    units.into_iter().map(|(_, _, id)| id).collect()
}

/// The AI's PRNG seed for a turn: from the match, round and seat (§14.2).
fn seed(match_id: u64, round: u32, player: PlayerId) -> u64 {
    let mut x = match_id ^ (u64::from(round) << 32) ^ (u64::from(player.0) << 8) ^ 0xA1;
    // splitmix64 finaliser
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
