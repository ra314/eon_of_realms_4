//! The action log, `GameSession` and replay (ARCHITECTURE.md §6.3a, §10.2, §11).

use crate::command::{Command, CommandError};
use crate::data::GameData;
use crate::events::GameEvent;
use crate::mutation::apply_command;
use crate::prng::PrngState;
use crate::state::{GameState, PlayerId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActionEntry {
    /// 0, 1, 2… across the match.
    pub sequence: u32,
    pub round: u32,
    pub player: PlayerId,
    pub command: Command,
    /// The game PRNG before the command ran.
    pub prng_snapshot: PrngState,
}

/// A whole match: the seed state (after setup) and every accepted command since.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActionLog {
    pub seed_state: GameState,
    pub entries: Vec<ActionEntry>,
}

/// Called with each new log entry, to append it to the save file (ARCHITECTURE.md §10.2).
pub type OnEntry = Box<dyn FnMut(&ActionEntry)>;

/// A live match: applies commands, records them, and hands each new entry to `on_entry` (the
/// save file's append-only writer).
pub struct GameSession {
    pub state: GameState,
    pub log: ActionLog,
    on_entry: Option<OnEntry>,
}

impl GameSession {
    pub fn new(seed_state: GameState, on_entry: Option<OnEntry>) -> Self {
        Self {
            log: ActionLog {
                seed_state: seed_state.clone(),
                entries: Vec::new(),
            },
            state: seed_state,
            on_entry,
        }
    }

    /// Loads a match: replays the whole log, recording nothing new.
    pub fn from_log(log: ActionLog, data: &GameData, on_entry: Option<OnEntry>) -> Self {
        let state = replay_to(&log, data, log.entries.len());
        Self {
            state,
            log,
            on_entry,
        }
    }

    /// Applies a command from the active player. On error nothing changes and nothing is logged.
    pub fn submit(
        &mut self,
        data: &GameData,
        command: Command,
    ) -> Result<Vec<GameEvent>, CommandError> {
        let entry = ActionEntry {
            sequence: self.log.entries.len() as u32,
            round: self.state.round_number,
            player: self.state.active_player,
            command,
            prng_snapshot: self.state.prng,
        };
        let (state, events) = apply_command(self.state.clone(), data, &entry.command)?;
        self.state = state;
        if let Some(f) = &mut self.on_entry {
            f(&entry);
        }
        self.log.entries.push(entry);
        Ok(events)
    }
}

/// The state after the first `entry_count` entries, re-executed from the seed (§11.2).
pub fn replay_to(log: &ActionLog, data: &GameData, entry_count: usize) -> GameState {
    let mut state = log.seed_state.clone();
    for entry in &log.entries[..entry_count.min(log.entries.len())] {
        debug_assert_eq!(
            state.prng, entry.prng_snapshot,
            "replay diverged at {}",
            entry.sequence
        );
        state = apply_command(state, data, &entry.command)
            .expect("logged commands were accepted")
            .0;
    }
    state
}
