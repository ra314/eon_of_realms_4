//! Pure Rust game logic for the *Age of Empires: The Age of Kings* (Nintendo DS) clone.
//!
//! No Godot dependencies; everything runs under `cargo test`. Design: `Design Docs/ARCHITECTURE.md`.

// The AI may use floating point: it is not game logic, and only the host runs it, so its own
// choices need not match across machines (ARCHITECTURE.md §14.1, §14.7).
#[allow(clippy::float_arithmetic)]
pub mod ai;
pub mod command;
pub mod data;
pub mod events;
pub mod mission;
pub mod modifier;
pub mod mutation;
pub mod net;
pub mod prng;
pub mod query;
pub mod script;
pub mod replay;
pub mod serial;
pub mod state;
pub mod systems;
