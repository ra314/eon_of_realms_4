//! Many environments stepped in parallel, each starting a new episode as soon as one ends.

use crate::env::{Env, EnvConfig, Observation, Outcome};
use aok_engine::ai::AiData;
use aok_engine::data::GameData;
use std::sync::Arc;

/// One environment's next observation, and the outcome of the episode that ended just before
/// it, if one did (the observation is then the first of a new episode).
#[derive(Clone, Debug)]
pub struct Step {
    pub obs: Observation,
    pub ended: Option<Outcome>,
}

pub struct VecEnv {
    envs: Vec<Env>,
    /// Episodes started per environment: env `i`'s `k`-th episode has seed
    /// `seed + i + k × len`, so all episodes differ and a run replays from its seed.
    episodes: Vec<u64>,
    seed: u64,
    threads: usize,
}

impl VecEnv {
    pub fn new(config: &EnvConfig, n: usize, seed: u64, threads: usize) -> Result<Self, String> {
        let data = Arc::new(GameData::load_test());
        let ai = Arc::new(AiData::load().map_err(|e| e.to_string())?);
        let envs = (0..n.max(1))
            .map(|_| Env::new(config, data.clone(), ai.clone()))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            episodes: vec![0; envs.len()],
            envs,
            seed,
            threads: threads.max(1),
        })
    }

    pub fn len(&self) -> usize {
        self.envs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.envs.is_empty()
    }

    pub fn env(&self, i: usize) -> Option<&Env> {
        self.envs.get(i)
    }

    /// Starts a new episode in every environment.
    pub fn reset(&mut self) -> Result<Vec<Step>, String> {
        let actions = vec![None; self.envs.len()];
        self.run(&actions)
    }

    /// One action per environment (−1: the expert's choice).
    pub fn step(&mut self, actions: &[i64]) -> Result<Vec<Step>, String> {
        if actions.len() != self.envs.len() {
            return Err(format!(
                "{} actions for {} environments",
                actions.len(),
                self.envs.len()
            ));
        }
        let actions: Vec<Option<i64>> = actions.iter().copied().map(Some).collect();
        self.run(&actions)
    }

    fn run(&mut self, actions: &[Option<i64>]) -> Result<Vec<Step>, String> {
        let n = self.envs.len() as u64;
        let seed = self.seed;
        let mut jobs: Vec<(usize, &mut Env, &mut u64, Option<i64>)> = self
            .envs
            .iter_mut()
            .zip(self.episodes.iter_mut())
            .zip(actions)
            .enumerate()
            .map(|(i, ((e, k), a))| (i, e, k, *a))
            .collect();
        let chunk = jobs.len().div_ceil(self.threads);
        let mut out: Vec<Option<Result<Step, String>>> = (0..jobs.len()).map(|_| None).collect();
        std::thread::scope(|scope| {
            let handles: Vec<_> = jobs
                .chunks_mut(chunk)
                .map(|part| {
                    scope.spawn(move || {
                        part.iter_mut()
                            .map(|(i, env, k, a)| {
                                let reset = |env: &mut Env, k: &mut u64| {
                                    let s = seed + *i as u64 + *k * n;
                                    *k += 1;
                                    env.reset(s)
                                };
                                let r = match a {
                                    None => reset(env, k).map(|obs| Step { obs, ended: None }),
                                    Some(a) => env.step(*a).and_then(|obs| {
                                        if obs.done {
                                            let ended = obs.outcome;
                                            reset(env, k).map(|obs| Step { obs, ended })
                                        } else {
                                            Ok(Step { obs, ended: None })
                                        }
                                    }),
                                };
                                (*i, r)
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            for h in handles {
                for (i, r) in h.join().expect("environment thread") {
                    out[i] = Some(r);
                }
            }
        });
        out.into_iter()
            .map(|r| r.expect("every environment ran"))
            .collect()
    }
}
