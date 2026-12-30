//! Many environments stepped in parallel, each starting a new episode as soon as one ends.

use crate::env::{Env, EnvConfig, Observation, Outcome, Snapshot};
use crate::seat::SearchState;
use aok_engine::ai::AiData;
use aok_engine::data::GameData;
use std::sync::{Arc, OnceLock};

fn cached_game_data() -> Result<(Arc<GameData>, Arc<AiData>), String> {
    static CACHE: OnceLock<Result<(Arc<GameData>, Arc<AiData>), String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let data = Arc::new(GameData::load_test());
            let ai = Arc::new(AiData::load().map_err(|e| e.to_string())?);
            Ok((data, ai))
        })
        .clone()
}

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
    /// Per environment, a snapshot its next episode replays instead of starting fresh (mid-game
    /// starts, aok-rl/PLAN-superhuman.md Phase 1 item 4); used once.
    starts: Vec<Option<Snapshot>>,
    /// Queued starts whose replay failed (the environment then started fresh).
    pub start_failures: u64,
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
            starts: vec![None; envs.len()],
            start_failures: 0,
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

    /// Queues `snap` as environment `i`'s next episode: when its current one ends, it replays
    /// the snapshot (a position from another game) instead of starting a new match.
    pub fn queue_start(&mut self, i: usize, snap: Snapshot) -> Result<(), String> {
        let slot = self
            .starts
            .get_mut(i)
            .ok_or_else(|| format!("no environment {i}"))?;
        *slot = Some(snap);
        Ok(())
    }

    /// Whether environment `i` has a queued start.
    pub fn has_start(&self, i: usize) -> bool {
        self.starts.get(i).is_some_and(Option::is_some)
    }

    /// Each environment's episode in progress (`Env::snapshot`).
    pub fn snapshot(&self) -> Vec<Option<Snapshot>> {
        self.envs.iter().map(Env::snapshot).collect()
    }

    /// Clones each environment in `indices` `k` times into a new search `VecEnv` where every
    /// seat is `Control::Agent`, for fast batched play-time turn search. When `fog_honest` is
    /// true, Fog-of-War environments clone strictly sanitized belief states (`critic_full = false`).
    pub fn fork_for_search(
        &self,
        indices: &[usize],
        k: usize,
        threads: usize,
        fog_honest: bool,
    ) -> Result<Self, String> {
        let k = k.max(1);
        let mut envs = Vec::with_capacity(indices.len() * k);
        for &idx in indices {
            let src = self
                .envs
                .get(idx)
                .ok_or_else(|| format!("no environment {idx}"))?;
            for c in 0..k {
                envs.push(src.clone_for_search_seeded(fog_honest, c as u64)?);
            }
        }
        let n = envs.len();
        Ok(Self {
            envs,
            episodes: vec![0; n],
            starts: vec![None; n],
            start_failures: 0,
            seed: self.seed,
            threads: threads.max(1),
        })
    }

    /// Builds a `k`-branch search `VecEnv` directly from a `PolicySeat::export_search_state`
    /// bincode payload (for live Godot play-time search via `aokrl.serve`).
    pub fn from_search_state_bytes(
        bytes: &[u8],
        k: usize,
        threads: usize,
        fog_honest: bool,
    ) -> Result<Self, String> {
        let ss: SearchState = aok_engine::serial::decode(bytes)
            .map_err(|e| format!("invalid search state payload: {e}"))?;
        let (data, ai) = cached_game_data()?;
        let k = k.max(1);
        let mut envs = Vec::with_capacity(k);
        for c in 0..k {
            envs.push(Env::from_search_state(
                &ss,
                data.clone(),
                ai.clone(),
                fog_honest,
                c as u64,
            )?);
        }
        Ok(Self {
            envs,
            episodes: vec![0; k],
            starts: vec![None; k],
            start_failures: 0,
            seed: ss.seed,
            threads: threads.max(1),
        })
    }

    /// Steps only the active (`Some(a)`) environments in parallel without auto-resetting
    /// terminal episodes (for throwaway play-time search rollouts).
    pub fn step_active(&mut self, actions: &[Option<i64>]) -> Result<Vec<Option<Step>>, String> {
        if actions.len() != self.envs.len() {
            return Err(format!(
                "{} actions for {} environments",
                actions.len(),
                self.envs.len()
            ));
        }
        let total = self.envs.len();
        let mut jobs: Vec<(usize, &mut Env, Option<i64>)> = self
            .envs
            .iter_mut()
            .zip(actions)
            .enumerate()
            .filter_map(|(i, (e, a))| a.map(|act| (i, e, Some(act))))
            .collect();
        let mut out: Vec<Option<Result<Step, String>>> = (0..total).map(|_| None).collect();
        if jobs.is_empty() {
            return Ok(vec![None; total]);
        }
        if self.threads <= 1 || cfg!(target_family = "wasm") {
            for (i, env, a) in jobs {
                let r = env.step(a.unwrap()).map(|obs| {
                    let ended = if obs.done { obs.outcome.clone() } else { None };
                    Step { obs, ended }
                });
                out[i] = Some(r);
            }
        } else {
            #[cfg(not(target_family = "wasm"))]
            {
                let chunk = jobs.len().div_ceil(self.threads);
                std::thread::scope(|scope| {
                    let handles: Vec<_> = jobs
                        .chunks_mut(chunk)
                        .map(|part| {
                            scope.spawn(move || {
                                part.iter_mut()
                                    .map(|(i, env, a)| {
                                        let r = env.step(a.unwrap()).map(|obs| {
                                            let ended =
                                                if obs.done { obs.outcome.clone() } else { None };
                                            Step { obs, ended }
                                        });
                                        (*i, r)
                                    })
                                    .collect::<Vec<_>>()
                            })
                        })
                        .collect();
                    for h in handles {
                        for (i, r) in h.join().expect("search thread") {
                            out[i] = Some(r);
                        }
                    }
                });
            }
        }
        let mut steps = Vec::with_capacity(self.envs.len());
        for r in out {
            match r {
                None => steps.push(None),
                Some(res) => steps.push(Some(res?)),
            }
        }
        Ok(steps)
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
        let mut out: Vec<Option<Restored>> = (0..jobs.len()).map(|_| None).collect();
        if self.threads <= 1 || cfg!(target_family = "wasm") {
            for (i, env, k, snap) in jobs {
                let mut fresh = |env: &mut Env| {
                    let s = seed + i as u64 + *k * n;
                    *k += 1;
                    env.reset(s).map(|obs| Step { obs, ended: None })
                };
                let r = match snap {
                    None => (fresh(env), None),
                    Some(s) => match env.replay(s) {
                        Ok(obs) => (Ok(Step { obs, ended: None }), None),
                        Err(e) => (fresh(env), Some(e)),
                    },
                };
                out[i] = Some(r);
            }
        } else {
            #[cfg(not(target_family = "wasm"))]
            {
                let chunk = jobs.len().div_ceil(self.threads);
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
            }
        }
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
        type Job<'a> = (
            usize,
            &'a mut Env,
            &'a mut u64,
            Option<i64>,
            &'a mut Option<Snapshot>,
        );
        let mut jobs: Vec<Job> = self
            .envs
            .iter_mut()
            .zip(self.episodes.iter_mut())
            .zip(actions)
            .zip(self.starts.iter_mut())
            .enumerate()
            .map(|(i, (((e, k), a), st))| (i, e, k, *a, st))
            .collect();
        let mut out: Vec<Option<(Result<Step, String>, bool)>> =
            (0..jobs.len()).map(|_| None).collect();
        if self.threads <= 1 || cfg!(target_family = "wasm") {
            for (i, env, k, a, start) in jobs {
                let reset = |env: &mut Env, k: &mut u64| {
                    let s = seed + i as u64 + *k * n;
                    *k += 1;
                    env.reset(s)
                };
                let mut failed = false;
                let r = match a {
                    None => reset(env, k).map(|obs| Step { obs, ended: None }),
                    Some(a) => env.step(a).and_then(|obs| {
                        if obs.done {
                            let ended = obs.outcome;
                            let next = match start.take() {
                                Some(s) => env.replay(&s).or_else(|_| {
                                    failed = true;
                                    reset(env, k)
                                }),
                                None => reset(env, k),
                            };
                            next.map(|obs| Step { obs, ended })
                        } else {
                            Ok(Step { obs, ended: None })
                        }
                    }),
                };
                out[i] = Some((r, failed));
            }
        } else {
            #[cfg(not(target_family = "wasm"))]
            {
                let chunk = jobs.len().div_ceil(self.threads);
                std::thread::scope(|scope| {
                    let handles: Vec<_> = jobs
                        .chunks_mut(chunk)
                        .map(|part| {
                            scope.spawn(move || {
                                part.iter_mut()
                                    .map(|(i, env, k, a, start)| {
                                        let reset = |env: &mut Env, k: &mut u64| {
                                            let s = seed + *i as u64 + *k * n;
                                            *k += 1;
                                            env.reset(s)
                                        };
                                        let mut failed = false;
                                        let r = match a {
                                            None => {
                                                reset(env, k).map(|obs| Step { obs, ended: None })
                                            }
                                            Some(a) => env.step(*a).and_then(|obs| {
                                                if obs.done {
                                                    let ended = obs.outcome;
                                                    let next = match start.take() {
                                                        Some(s) => env.replay(&s).or_else(|_| {
                                                            failed = true;
                                                            reset(env, k)
                                                        }),
                                                        None => reset(env, k),
                                                    };
                                                    next.map(|obs| Step { obs, ended })
                                                } else {
                                                    Ok(Step { obs, ended: None })
                                                }
                                            }),
                                        };
                                        (*i, (r, failed))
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
            }
        }
        let mut steps = Vec::with_capacity(out.len());
        for r in out {
            let (step, failed) = r.expect("every environment ran");
            self.start_failures += u64::from(failed);
            steps.push(step?);
        }
        Ok(steps)
    }
}
