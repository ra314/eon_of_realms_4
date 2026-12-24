//! Applying a command so that it can be taken back (ARCHITECTURE.md §6.3b), for the AI's search.
//! The small parts of the state are copied before the command runs; the large ones log each
//! value they replace in the state's journal.

use super::commands;
use crate::command::{Command, CommandError};
use crate::data::GameData;
use crate::data::map::TilePos;
use crate::events::GameEvent;
use crate::prng::PrngState;
use crate::state::game_state::WonderTimer;
use crate::state::journal::Change;
use crate::state::{BuildingId, GameState, MatchOutcome, MissionProgress, PlayerId, PlayerState};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// What `undo` needs to take one command back.
#[derive(Clone, Debug)]
pub struct Undo {
    base: Base,
    changes: Vec<Change>,
}

/// The parts of the state copied whole: small, or written all over the mutation code.
#[derive(Clone, Debug)]
struct Base {
    prng: PrngState,
    round_number: u32,
    active_player: PlayerId,
    /// Without their score histories, which only grow.
    players: Vec<PlayerState>,
    score_history_lens: Vec<usize>,
    next_unit_id: u32,
    next_building_id: u32,
    wonder_timers: BTreeMap<PlayerId, WonderTimer>,
    message_log_len: usize,
    outcome: Option<MatchOutcome>,
    mission: MissionProgress,
    white_flag_tiles: BTreeMap<TilePos, BTreeSet<BuildingId>>,
    mill_flag_tiles: BTreeMap<TilePos, BTreeSet<BuildingId>>,
}

impl Base {
    fn take(state: &mut GameState) -> Self {
        let histories: Vec<_> = state
            .players
            .iter_mut()
            .map(|p| std::mem::take(&mut p.score_history))
            .collect();
        let players = state.players.clone();
        let score_history_lens = histories.iter().map(Vec::len).collect();
        for (p, h) in state.players.iter_mut().zip(histories) {
            p.score_history = h;
        }
        Self {
            prng: state.prng,
            round_number: state.round_number,
            active_player: state.active_player,
            players,
            score_history_lens,
            next_unit_id: state.next_unit_id,
            next_building_id: state.next_building_id,
            wonder_timers: state.wonder_timers.clone(),
            message_log_len: state.message_log.len(),
            outcome: state.outcome.clone(),
            mission: state.mission.clone(),
            white_flag_tiles: state.map.white_flag_tiles.clone(),
            mill_flag_tiles: state.map.mill_flag_tiles.clone(),
        }
    }

    fn restore(self, state: &mut GameState) {
        for ((p, mut old), len) in state
            .players
            .iter_mut()
            .zip(self.players)
            .zip(self.score_history_lens)
        {
            old.score_history = std::mem::take(&mut p.score_history);
            old.score_history.truncate(len);
            *p = old;
        }
        state.prng = self.prng;
        state.round_number = self.round_number;
        state.active_player = self.active_player;
        state.next_unit_id = self.next_unit_id;
        state.next_building_id = self.next_building_id;
        state.wonder_timers = self.wonder_timers;
        state.message_log.truncate(self.message_log_len);
        state.outcome = self.outcome;
        state.mission = self.mission;
        state.map.white_flag_tiles = self.white_flag_tiles;
        state.map.mill_flag_tiles = self.mill_flag_tiles;
    }
}

/// `apply_command`, also returning what `undo` needs to restore the state exactly as it was.
/// Undo the commands of a branch in the reverse order they were applied.
pub fn apply_command_undoable(
    state: &mut GameState,
    data: &GameData,
    cmd: &Command,
) -> Result<(Vec<GameEvent>, Undo), CommandError> {
    let checked = commands::check(state, data, cmd)?;
    Ok(recorded(state, |state, events| {
        commands::apply(state, data, cmd, checked, events)
    }))
}

/// `apply_command_undoable` for a `MoveUnit`, leaving out what the unit sees from its new tile:
/// the map stays as it was, and a Ruin, Goat or Coin there is left alone (a player's move before
/// they confirm it, REQUIREMENTS.md §7.8). To keep the move, `undo` it and `apply_command`.
pub fn apply_move_unseen(
    state: &mut GameState,
    data: &GameData,
    cmd: &Command,
) -> Result<(Vec<GameEvent>, Undo), CommandError> {
    let Command::MoveUnit { unit_id, path } = cmd else {
        return apply_command_undoable(state, data, cmd);
    };
    commands::check(state, data, cmd)?;
    Ok(recorded(state, |state, events| {
        commands::move_unit_unseen(state, data, *unit_id, path, events);
    }))
}

/// Runs `f` with the journal recording; returns its events and the `Undo` for it.
fn recorded(
    state: &mut GameState,
    f: impl FnOnce(&mut GameState, &mut Vec<GameEvent>),
) -> (Vec<GameEvent>, Undo) {
    let base = Base::take(state);
    state.journal.changes.clear();
    state.journal.recording = true;
    let mut events = Vec::new();
    f(state, &mut events);
    state.journal.recording = false;
    let changes = std::mem::take(&mut state.journal.changes);
    (events, Undo { base, changes })
}

/// Takes back the command `undo` came from. The state must be as that command left it.
pub fn undo(state: &mut GameState, undo: Undo) {
    for change in undo.changes.into_iter().rev() {
        match change {
            Change::Unit(id, old) => match old {
                Some(u) => {
                    state.units.insert(id, u);
                }
                None => {
                    state.units.remove(&id);
                }
            },
            Change::Building(id, old) => match old {
                Some(b) => {
                    state.buildings.insert(id, b);
                }
                None => {
                    state.buildings.remove(&id);
                }
            },
            Change::UnitTile(pos, old) => match old {
                Some(id) => {
                    state.map.units.insert(pos, id);
                }
                None => {
                    state.map.units.remove(&pos);
                }
            },
            Change::BuildingTile(pos, old) => match old {
                Some(id) => {
                    state.map.buildings.insert(pos, id);
                }
                None => {
                    state.map.buildings.remove(&pos);
                }
            },
            Change::Relic(pos, was) => {
                if was {
                    state.map.relics.insert(pos);
                } else {
                    state.map.relics.remove(&pos);
                }
            }
            Change::Ruin(pos, was) => {
                if was {
                    state.map.ruins.insert(pos);
                } else {
                    state.map.ruins.remove(&pos);
                }
            }
            Change::Pickup(pos, old) => match old {
                Some(k) => {
                    state.map.pickups.insert(pos, k);
                }
                None => {
                    state.map.pickups.remove(&pos);
                }
            },
            Change::TakenUnseen(pos, old) => match old {
                Some(t) => {
                    state.map.taken_unseen.insert(pos, t);
                }
                None => {
                    state.map.taken_unseen.remove(&pos);
                }
            },
            Change::VisibilityTile(team, i, old) => {
                let vis = state.visibility.get_mut(&team).expect("team");
                vis.tiles[i as usize] = old;
            }
            Change::SightCount(team, i, old) => {
                let vis = state.visibility.get_mut(&team).expect("team");
                let index = vis.sources.0.as_mut().expect("sight index");
                Arc::make_mut(index).counts[i as usize] = old;
            }
            Change::SightSources(team, old) => {
                let vis = state.visibility.get_mut(&team).expect("team");
                let index = vis.sources.0.as_mut().expect("sight index");
                Arc::make_mut(index).sources = old;
            }
            Change::VisibilityMap(team, old) => {
                state.visibility.insert(team, old);
            }
        }
    }
    undo.base.restore(state);
}
