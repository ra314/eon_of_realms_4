//! Pure Rust game logic for the *Age of Empires: The Age of Kings* (Nintendo DS) clone.
//!
//! No Godot dependencies; everything runs under `cargo test`. Design: `Design Docs/ARCHITECTURE.md`.

pub mod command;
pub mod data;
pub mod events;
pub mod modifier;
pub mod mutation;
pub mod net;
pub mod prng;
pub mod query;
pub mod replay;
pub mod serial;
pub mod state;
pub mod systems;
