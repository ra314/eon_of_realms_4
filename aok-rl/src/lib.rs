//! The game as a reinforcement-learning environment (aok-rl/README.md): fog-honest
//! observations, every legal command as an action, scripted AI opponents and an optional
//! scripted expert for imitation. The Python module (`python` feature) wraps `VecEnv`.

#![allow(clippy::float_arithmetic)] // observations and rewards are floats; the engine is not touched

pub mod action;
pub mod encode;
pub mod env;
pub mod seat;
pub mod vec_env;

#[cfg(feature = "python")]
mod python;

pub use encode::Spec;
pub use env::{Env, EnvConfig, Observation, Outcome, Stats};
pub use seat::{Decision, PolicySeat, SeatSettings};
pub use vec_env::{Step, VecEnv};
