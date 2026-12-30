//! A seat played by a trained policy outside the training environment: the game's RL seats
//! (ARCHITECTURE.md §14.14). `PolicySeat` builds each decision's observation exactly as `Env`
//! does (the same `view`), so a checkpoint plays as it was rated; the caller runs the policy
//! and applies its choice.

use crate::action::encode_actions;
use crate::encode::{Extras, Ghost, Planes, encode, encode_v2};
use crate::env::{remember, sanitize_belief_state, splitmix64};
use aok_engine::ai::{EnemyMemory, belief_state};
use aok_engine::command::Command;
use aok_engine::data::GameData;
use aok_engine::mutation::apply_command;
use aok_engine::mutation::world::refresh_visibility;
use aok_engine::prng::PrngState;
use aok_engine::query::legal_commands;
use aok_engine::state::{BuildingId, BuildingInstance, GameState, PlayerId, UnitId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How a checkpoint sees the match: what it was trained with.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SeatSettings {
    pub obs_version: u8,
    /// Version 1's grid size; version 2 uses the map's own size.
    pub obs_size: usize,
    /// The round limit the checkpoint was trained with: it scales the round in the globals.
    pub max_rounds: u32,
    /// Commands in one turn at most; then the turn ends.
    pub max_commands_per_turn: u32,
    pub extras: Extras,
}

/// What `seat` sees and may do: its belief state, its legal commands (less those refused this
/// turn) and its observation planes. Updates its memory of enemy buildings and units.
#[allow(clippy::too_many_arguments)]
pub(crate) fn view(
    state: &GameState,
    data: &GameData,
    seat: PlayerId,
    memory: &mut EnemyMemory,
    last_seen: &mut BTreeMap<UnitId, Ghost>,
    prng: &mut PrngState,
    refused: &[Command],
    settings: &SeatSettings,
) -> (GameState, Vec<Command>, Planes) {
    memory.observe(state, data, seat);
    let mut belief = belief_state(state, data, seat, memory, prng);
    refresh_visibility(&mut belief, data, &mut Vec::new());
    let mut commands = legal_commands(&belief, data);
    commands.retain(|c| !matches!(c, Command::Wait { .. }) && !refused.contains(c));
    let planes = if settings.obs_version >= 2 {
        let ghosts = remember(last_seen, &belief, data, seat);
        encode_v2(
            &belief,
            data,
            seat,
            settings.max_rounds,
            settings.extras,
            &ghosts,
        )
    } else {
        encode(
            &belief,
            data,
            seat,
            settings.obs_size,
            settings.max_rounds,
            settings.extras,
        )
    };
    (belief, commands, planes)
}

/// One decision for the policy: the observation and its actions, as `Observation` carries them.
pub struct Decision {
    pub planes: Planes,
    /// `num_actions × ACTION_INTS` and `num_actions × ACTION_FLOATS`, row-major.
    pub action_ints: Vec<i16>,
    pub action_floats: Vec<f32>,
    pub num_actions: usize,
}

/// Fog-honest search state exported by `PolicySeat` for live play-time turn search (`serve.py`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchState {
    pub state: GameState,
    pub seat: PlayerId,
    pub settings: SeatSettings,
    pub memory_buildings: BTreeMap<BuildingId, BuildingInstance>,
    pub last_seen: BTreeMap<UnitId, Ghost>,
    pub refused: Vec<Command>,
    pub turn_commands: u32,
    pub seed: u64,
}

pub struct PolicySeat {
    seat: PlayerId,
    settings: SeatSettings,
    seed: u64,
    memory: EnemyMemory,
    last_seen: BTreeMap<UnitId, Ghost>,
    prng: PrngState,
    /// The turn under way (round), its commands so far and the commands the engine refused.
    turn: u32,
    turn_commands: u32,
    refused: Vec<Command>,
    /// The commands of the pending decision.
    commands: Vec<Command>,
}

impl PolicySeat {
    pub fn new(seat: PlayerId, settings: SeatSettings, seed: u64) -> Self {
        Self {
            seat,
            settings,
            seed,
            memory: EnemyMemory::default(),
            last_seen: BTreeMap::new(),
            prng: PrngState::from_seed(seed ^ 0xBE11_EF00),
            turn: u32::MAX,
            turn_commands: 0,
            refused: Vec::new(),
            commands: Vec::new(),
        }
    }

    pub fn seat(&self) -> PlayerId {
        self.seat
    }

    /// Builds a strictly fog-honest belief `GameState` for this seat (stripping hidden enemy
    /// entities/resources/techs/visibility under Fog of War and always reseeding `prng`).
    pub fn belief_state(&mut self, state: &GameState, data: &GameData) -> GameState {
        self.memory.observe(state, data, self.seat);
        let mix = splitmix64(
            self.seed
                ^ (u64::from(state.round_number) << 32)
                ^ (u64::from(self.seat.0) << 16)
                ^ u64::from(self.turn_commands)
                ^ 0x5EA1_C4E5,
        );
        let mut fresh = PrngState::from_seed(mix);
        if state.config.fog_of_war {
            sanitize_belief_state(
                state,
                data,
                self.seat,
                &self.memory,
                &self.last_seen,
                &mut fresh,
            )
        } else {
            let mut b = state.clone();
            b.prng = PrngState::from_seed(fresh.next_u64());
            b.message_log.clear();
            b.journal = Default::default();
            b
        }
    }

    /// Exports this seat's strictly fog-honest search state as versioned bincode bytes
    /// (`aok_engine::serial::encode`), so an external sidecar (`aokrl.serve`) can run play-time
    /// turn lookahead without ever seeing hidden state.
    pub fn export_search_state(&mut self, state: &GameState, data: &GameData) -> Vec<u8> {
        let mut belief = self.belief_state(state, data);
        // The search plays without this rule (`determinize_belief`), and a Python package built
        // before it existed would refuse the state.
        belief.config.experiments = belief
            .config
            .experiments
            .iter()
            .filter(|e| *e != aok_engine::data::Experiment::LastTown)
            .collect();
        let ss = SearchState {
            state: belief,
            seat: self.seat,
            settings: self.settings,
            memory_buildings: self.memory.buildings.clone(),
            last_seen: self.last_seen.clone(),
            refused: self.refused.clone(),
            turn_commands: self.turn_commands,
            seed: self.seed,
        };
        aok_engine::serial::encode(&ss)
    }

    /// The next decision of the seat's turn, or `None` when the turn has used its commands (the
    /// caller then submits `EndTurn`). Call only on the seat's own turn.
    pub fn decide(&mut self, state: &GameState, data: &GameData) -> Option<Decision> {
        if state.round_number != self.turn {
            self.turn = state.round_number;
            self.turn_commands = 0;
            self.refused.clear();
        }
        if self.turn_commands >= self.settings.max_commands_per_turn {
            return None;
        }
        let (belief, commands, planes) = view(
            state,
            data,
            self.seat,
            &mut self.memory,
            &mut self.last_seen,
            &mut self.prng,
            &self.refused,
            &self.settings,
        );
        let mut action_ints = Vec::new();
        let mut action_floats = Vec::new();
        encode_actions(
            &belief,
            data,
            &commands,
            &mut action_ints,
            &mut action_floats,
            self.settings.obs_version,
        );
        let num_actions = commands.len();
        self.commands = commands;
        Some(Decision {
            planes,
            action_ints,
            action_floats,
            num_actions,
        })
    }

    /// Takes the pending decision's command `index`, for the caller to submit. Report a command
    /// the engine refuses with `refused`.
    pub fn take(&mut self, index: usize) -> Result<Command, String> {
        let cmd = self
            .commands
            .get(index)
            .cloned()
            .ok_or_else(|| format!("action {index} of {}", self.commands.len()))?;
        self.commands.clear();
        self.turn_commands += 1;
        Ok(cmd)
    }

    /// The real state refused `cmd` (something unseen was in the way): it is left out of the
    /// seat's choices for the rest of the turn, as in `Env`.
    pub fn refused(&mut self, cmd: Command) {
        self.refused.push(cmd);
    }

    /// Takes command `index` and applies it to `state`.
    pub fn apply(
        &mut self,
        state: &mut GameState,
        data: &GameData,
        index: usize,
    ) -> Result<(), String> {
        let cmd = self.take(index)?;
        if apply_command(state, data, &cmd).is_err() {
            if cmd == Command::EndTurn {
                return Err("the engine refused EndTurn".into());
            }
            self.refused(cmd);
        }
        Ok(())
    }
}
