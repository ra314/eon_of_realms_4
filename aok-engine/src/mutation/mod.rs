//! `apply_command`: the single state mutation entry point (ARCHITECTURE.md §6.3). Nothing outside
//! this module writes `GameState`.

mod commands;
pub mod economy;
pub mod mission;
pub mod random;
pub mod script;
pub mod setup;
pub mod turn;
mod undo;
pub mod units;
pub mod world;

pub use setup::{setup_match, use_last_town};
pub use undo::{Undo, apply_command_undoable, apply_move_unseen, undo};

use crate::command::{Command, CommandError};
use crate::data::GameData;
use crate::events::GameEvent;
use crate::state::GameState;

/// Whether the active player may issue `cmd` now. Pure; the UI calls it to grey out actions, and
/// `apply_command` calls it again before changing anything.
pub fn validate_command(
    state: &GameState,
    data: &GameData,
    cmd: &Command,
) -> Result<(), CommandError> {
    commands::check(state, data, cmd).map(|_| ())
}

/// Applies a command issued by the active player. Every check runs before the first write, so on
/// an error `state` is unchanged.
pub fn apply_command(
    state: &mut GameState,
    data: &GameData,
    cmd: &Command,
) -> Result<Vec<GameEvent>, CommandError> {
    let checked = commands::check(state, data, cmd)?;
    let mut events = Vec::new();
    commands::apply(state, data, cmd, checked, &mut events);
    Ok(events)
}

/// Brings every team's map up to date with what its units and buildings see: the second half of
/// a move made with `apply_move_unseen`.
pub fn reveal(state: &mut GameState, data: &GameData) -> Vec<GameEvent> {
    let mut events = Vec::new();
    world::refresh_visibility(state, data, &mut events);
    // As `apply_command` would have after the move.
    mission::check_objectives(state, data, &mut events);
    script::drive(state, data, &mut events);
    events
}
