//! Many environments stepped in parallel, each starting a new episode as soon as one ends.

use crate::env::{Env, EnvConfig, Observation, Outcome, Snapshot};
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

/// A restored environment's first step, and why its replay failed if it did.
type Restored = (Result<Step, String>, Option<String>);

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

    /// Each environment's episode in progress (`Env::snapshot`).
    pub fn snapshot(&self) -> Vec<Option<Snapshot>> {
        self.envs.iter().map(Env::snapshot).collect()
    }

    /// Starts every environment like `reset`, except that one given a snapshot replays that
    /// episode and continues it (`Env::replay`). A replay that fails starts a new episode
    /// instead; its error is returned beside the steps (None where nothing failed).
    pub fn restore(
        &mut self,
        snaps: &[Option<Snapshot>],
    ) -> Result<(Vec<Step>, Vec<Option<String>>), String> {
        if snaps.len() != self.envs.len() {
            return Err(format!(
                "{} snapshots for {} environments",
                snaps.len(),
                self.envs.len()
            ));
        }
        let n = self.envs.len() as u64;
        let seed = self.seed;
        let mut jobs: Vec<(usize, &mut Env, &mut u64, &Option<Snapshot>)> = self
            .envs
            .iter_mut()
            .zip(self.episodes.iter_mut())
            .zip(snaps)
            .enumerate()
            .map(|(i, ((e, k), s))| (i, e, k, s))
            .collect();
        let chunk = jobs.len().div_ceil(self.threads);
        let mut out: Vec<Option<Restored>> = (0..jobs.len()).map(|_| None).collect();
        std::thread::scope(|scope| {
            let handles: Vec<_> = jobs
                .chunks_mut(chunk)
                .map(|part| {
                    scope.spawn(move || {
                        part.iter_mut()
                            .map(|(i, env, k, snap)| {
                                let mut fresh = |env: &mut Env| {
                                    let s = seed + *i as u64 + **k * n;
                                    **k += 1;
                                    env.reset(s).map(|obs| Step { obs, ended: None })
                                };
                                let r = match snap {
                                    None => (fresh(env), None),
                                    Some(s) => match env.replay(s) {
                                        Ok(obs) => (Ok(Step { obs, ended: None }), None),
                                        Err(e) => (fresh(env), Some(e)),
                                    },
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
        let mut steps = Vec::with_capacity(out.len());
        let mut errors = Vec::with_capacity(out.len());
        for r in out {
            let (step, e) = r.expect("every environment ran");
            steps.push(step?);
            errors.push(e);
        }
        Ok((steps, errors))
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
