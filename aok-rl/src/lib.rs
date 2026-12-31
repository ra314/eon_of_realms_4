//! The game as a reinforcement-learning environment (aok-rl/README.md): fog-honest
//! observations, every legal command as an action, scripted AI opponents and an optional
//! scripted expert for imitation. The Python module (`python` feature) wraps `VecEnv`.

#![allow(clippy::float_arithmetic)] // observations and rewards are floats; the engine is not touched

pub mod action;
pub mod encode;
pub mod env;
pub mod policy_v5;
#[cfg(all(feature = "gpu", not(target_family = "wasm")))]
pub mod policy_v5_gpu;
pub mod search;
pub mod seat;
pub mod territory;
pub mod vec_env;

#[cfg(feature = "python")]
mod python;

pub use encode::Spec;
pub use env::{Env, EnvConfig, Observation, Outcome, Stats};
pub use policy_v5::{EvalObs, EvalResult, PolicyV5Model};
#[cfg(all(feature = "gpu", not(target_family = "wasm")))]
pub use policy_v5_gpu::PolicyV5Engine;
pub use search::{PlanReport, PlanStep, SearchConfig, SearchPoll, SeatPlanner, TurnSearchSession};
pub use seat::{Decision, PolicySeat, SearchState, SeatSettings};
pub use vec_env::{Step, VecEnv};

/// CPU-only fallback wrapper when compiled without the `gpu` feature (e.g. WASM or Python wheel).
#[cfg(not(all(feature = "gpu", not(target_family = "wasm"))))]
pub struct PolicyV5Engine(PolicyV5Model);

#[cfg(not(all(feature = "gpu", not(target_family = "wasm"))))]
impl PolicyV5Engine {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        Ok(Self(PolicyV5Model::from_bytes(bytes)?))
    }

    pub fn backend_label(&self) -> &str {
        "CPU"
    }

    pub fn is_gpu(&self) -> bool {
        false
    }

    pub fn eval_batch(&self, batch: &[EvalObs], cpu_threads: usize) -> Vec<EvalResult> {
        self.0.eval_batch(batch, cpu_threads)
    }
}
