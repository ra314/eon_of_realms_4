//! `apply_command`: the single state mutation entry point (ARCHITECTURE.md §6.3). Nothing outside
//! this module writes `GameState`.

mod commands;
pub mod economy;
pub mod random;
pub mod setup;
pub mod turn;
pub mod units;
pub mod world;

pub use setup::setup_match;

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

/// Applies a command issued by the active player. The checks run before anything changes; on an
/// error the state passed in is dropped, so callers that need it keep a copy
/// (`GameSession::submit` does).
pub fn apply_command(
    state: GameState,
    data: &GameData,
    cmd: &Command,
) -> Result<(GameState, Vec<GameEvent>), CommandError> {
    let checked = commands::check(&state, data, cmd)?;
    let mut state = state;
    let mut events = Vec::new();
    commands::apply(&mut state, data, cmd, checked, &mut events);
    Ok((state, events))
}
