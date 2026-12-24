//! The action log, `GameSession` and replay (ARCHITECTURE.md §6.3a, §10.2, §11).

use crate::command::{Command, CommandError};
use crate::data::GameData;
use crate::events::GameEvent;
use crate::mutation::{Undo, apply_command, apply_move_unseen, undo, validate_command};
use crate::prng::PrngState;
use crate::state::{GameState, PlayerId, UnitId};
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
    /// A move the player can still take back: applied to `state`, not yet in `log`.
    pending: Option<(ActionEntry, Undo)>,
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
            pending: None,
        }
    }

    /// Loads a match: replays the whole log, recording nothing new.
    pub fn from_log(log: ActionLog, data: &GameData, on_entry: Option<OnEntry>) -> Self {
        let state = replay_to(&log, data, log.entries.len());
        Self {
            state,
            log,
            on_entry,
            pending: None,
        }
    }

    /// Applies a command from the active player. A pending move is kept first, and the map shows
    /// what it uncovered; on error nothing else changes and the command is not logged.
    pub fn submit(
        &mut self,
        data: &GameData,
        command: Command,
    ) -> Result<Vec<GameEvent>, CommandError> {
        let mover = self.undoable_move();
        let mut events = self.commit_pending(data);
        if !goes_on(&self.state, data, mover, &command)? {
            return Ok(events);
        }
        let entry = self.entry(command);
        events.extend(apply_command(&mut self.state, data, &entry.command)?);
        self.record(entry);
        Ok(events)
    }

    /// Applies a player's `MoveUnit` so that they can take it back with `undo_move` until their
    /// next command (or `keep_move`), which keeps it. Until then the map does not show what the
    /// unit sees from its new tile, and a Ruin, Goat or Coin there waits (REQUIREMENTS.md §7.8).
    /// A move that met an ambush is kept and revealed at once: taking it back would let the
    /// player try again knowing where the enemy is.
    pub fn submit_move(
        &mut self,
        data: &GameData,
        command: Command,
    ) -> Result<Vec<GameEvent>, CommandError> {
        if !matches!(command, Command::MoveUnit { .. }) {
            return self.submit(data, command);
        }
        let mut events = self.commit_pending(data);
        let entry = self.entry(command);
        let (moved, undo) = apply_move_unseen(&mut self.state, data, &entry.command)?;
        let ambushed = moved
            .iter()
            .any(|e| matches!(e, GameEvent::AmbushStop { .. }));
        self.pending = Some((entry, undo));
        if ambushed {
            events.extend(self.commit_pending(data));
        } else {
            events.extend(moved);
        }
        Ok(events)
    }

    /// The unit whose move `undo_move` would take back.
    pub fn undoable_move(&self) -> Option<UnitId> {
        match self.pending.as_ref()?.0.command {
            Command::MoveUnit { unit_id, .. } => Some(unit_id),
            _ => None,
        }
    }

    /// Takes back the pending move. Returns whether there was one.
    pub fn undo_move(&mut self) -> bool {
        match self.pending.take() {
            Some((_, u)) => {
                undo(&mut self.state, u);
                true
            }
            None => false,
        }
    }

    /// Keeps the pending move without ending the unit's turn, as its player's next command
    /// would: logs it and reveals what it uncovered. Empty when no move is pending.
    pub fn keep_move(&mut self, data: &GameData) -> Vec<GameEvent> {
        self.commit_pending(data)
    }

    fn entry(&self, command: Command) -> ActionEntry {
        ActionEntry {
            sequence: self.log.entries.len() as u32,
            round: self.state.round_number,
            player: self.state.active_player,
            command,
            prng_snapshot: self.state.prng,
        }
    }

    /// Keeps the pending move: makes it over in full, as a replay of the log will (it reveals
    /// what it uncovered and collects what lies on its tile), and logs it.
    fn commit_pending(&mut self, data: &GameData) -> Vec<GameEvent> {
        let Some((entry, u)) = self.pending.take() else {
            return Vec::new();
        };
        undo(&mut self.state, u);
        let events = apply_command(&mut self.state, data, &entry.command)
            .expect("the move was accepted from this state");
        self.record(entry);
        events
    }

    fn record(&mut self, entry: ActionEntry) {
        if let Some(f) = &mut self.on_entry {
            f(&entry);
        }
        self.log.entries.push(entry);
    }
}

/// Whether `command` is still to run once `mover`'s pending move has been kept. The Ruin there
/// may have ended the match, or taken the unit: a `Wait` for it then has nothing left to do, and
/// its other orders fail.
pub fn goes_on(
    state: &GameState,
    data: &GameData,
    mover: Option<UnitId>,
    command: &Command,
) -> Result<bool, CommandError> {
    let Some(mover) = mover else {
        return Ok(true);
    };
    if state.outcome.is_some() {
        return Ok(false);
    }
    if state.units.contains_key(&mover) {
        return Ok(true);
    }
    match command {
        Command::Wait { unit_id } if *unit_id == mover => Ok(false),
        _ if validate_command(state, data, command) == Err(CommandError::UnknownUnit) => {
            Err(CommandError::LostInRuin)
        }
        _ => Ok(true),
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
        apply_command(&mut state, data, &entry.command).expect("logged commands were accepted");
    }
    state
}
