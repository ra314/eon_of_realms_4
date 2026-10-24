//! Claude as a player (ARCHITECTURE.md §14.13). A match marks some seats as Claude seats; the
//! program running the match (the Godot game, or `aok-claude host`) serves them on a local TCP
//! port through a `Link`, which it polls like it steps the scripted AI. Claude Code starts
//! `aok-claude mcp`, an MCP server that relays its tool calls to that port.
//!
//! Claude reads text, not the engine's JSON: a turn briefing, a map with coordinate rulers, and
//! per-unit options with the engine's exact battle previews, all built from the seat's belief
//! state (ARCHITECTURE.md §14.3), so it knows what a person in the seat could know. The engine
//! does the arithmetic; Claude chooses. It gives orders by intent (attack this, build that there,
//! head toward that tile), which become the commands the in-game UI would send.

pub mod catalog;
pub mod host;
pub mod link;
pub mod mcp;
pub mod orders;
pub mod reach;
pub mod seat;
pub mod text;
pub mod tools;

/// The game and the relay must speak the same version.
pub const PROTOCOL: u32 = 1;
/// The port the game serves Claude seats on, unless told otherwise.
pub const DEFAULT_PORT: u16 = 47_474;
