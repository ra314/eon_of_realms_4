//! The Python module `aokrl._env` (built by maturin; see aok-rl/README.md). Python wraps it in
//! `aokrl.env`.

use crate::action::{ACTION_FLOATS, ACTION_FLOATS_V2, ACTION_INTS};
use crate::encode::{CAT_PLANES, CAT_PLANES_V2, Extras, NUM_PLANES, NUM_PLANES_V2, Spec};
use crate::env::{EnvConfig, Outcome};
use crate::vec_env::{Step, VecEnv as Inner};
use numpy::{IntoPyArray, PyArrayMethods};
use pyo3::exceptions::{PyIndexError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

/// Environments stepped in parallel; see `aokrl.env.VecEnv` for the Python-side documentation.
#[pyclass(module = "aokrl._env")]
struct VecEnv {
    inner: Inner,
    size: usize,
    extras: Extras,
    version: u8,
}

fn err(e: String) -> PyErr {
    PyRuntimeError::new_err(e)
}

fn outcome_dict<'py>(py: Python<'py>, o: &Outcome) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("winner", o.winner)?;
    d.set_item("rewards", o.rewards.clone())?;
    d.set_item("rounds", o.rounds)?;
    d.set_item("scores", o.scores.clone())?;
    let s = PyDict::new(py);
    s.set_item("agent_commands", o.stats.agent_commands)?;
    s.set_item("hidden_refusals", o.stats.hidden_refusals)?;
    s.set_item("forced_end_turns", o.stats.forced_end_turns)?;
    s.set_item("ai_failures", o.stats.ai_failures)?;
    d.set_item("stats", s)?;
    d.set_item("map", &o.map)?;
    d.set_item("scenario", &o.scenario)?;
    d.set_item("positions", o.positions.clone())?;
    d.set_item("first", o.first)?;
    d.set_item(
        "trace",
        serde_json::to_string(&o.trace).expect("trace serialises"),
    )?;
    Ok(d)
}

fn step_dict(py: Python<'_>, step: Step, version: u8) -> PyResult<PyObject> {
    let o = step.obs;
    let d = PyDict::new(py);
    d.set_item("seat", o.seat)?;
    let planes = o.planes.ok_or_else(|| {
        PyRuntimeError::new_err("a vector environment never returns a done observation")
    })?;
    let (cats, nums, floats) = if version >= 2 {
        (CAT_PLANES_V2.len(), NUM_PLANES_V2.len(), ACTION_FLOATS_V2)
    } else {
        (CAT_PLANES.len(), NUM_PLANES.len(), ACTION_FLOATS)
    };
    let (h, w) = (planes.height, planes.width);
    d.set_item("cat", planes.cat.into_pyarray(py).reshape([cats, h, w])?)?;
    d.set_item("num", planes.num.into_pyarray(py).reshape([nums, h, w])?)?;
    d.set_item("globals", planes.globals.into_pyarray(py))?;
    d.set_item(
        "action_ints",
        o.action_ints
            .into_pyarray(py)
            .reshape([o.num_actions, ACTION_INTS])?,
    )?;
    d.set_item(
        "action_floats",
        o.action_floats
            .into_pyarray(py)
            .reshape([o.num_actions, floats])?,
    )?;
    d.set_item("reward", o.reward)?;
    d.set_item("expert", o.expert)?;
    d.set_item("territory_phi", o.territory_phi)?;
    // `critic_full`: the true state for a critic that sees everything (never the policy).
    if let Some(cp) = o.critic_planes {
        let (h, w) = (cp.height, cp.width);
        d.set_item("full_cat", cp.cat.into_pyarray(py).reshape([cats, h, w])?)?;
        d.set_item("full_num", cp.num.into_pyarray(py).reshape([nums, h, w])?)?;
        d.set_item("full_globals", cp.globals.into_pyarray(py))?;
    }
    match &step.ended {
        Some(out) => d.set_item("ended", outcome_dict(py, out)?)?,
        None => d.set_item("ended", py.None())?,
    }
    Ok(d.into_any().unbind())
}

fn step_active_dict(py: Python<'_>, step: Step, version: u8) -> PyResult<PyObject> {
    if step.obs.done {
        let d = PyDict::new(py);
        d.set_item("done", true)?;
        d.set_item("seat", step.obs.seat)?;
        match &step.ended {
            Some(out) => d.set_item("ended", outcome_dict(py, out)?)?,
            None => d.set_item("ended", py.None())?,
        }
        return Ok(d.into_any().unbind());
    }
    step_dict(py, step, version)
}

#[pymethods]
impl VecEnv {
    #[new]
    #[pyo3(signature = (config = "{}", num_envs = 1, seed = 0, threads = None))]
    fn new(config: &str, num_envs: usize, seed: u64, threads: Option<usize>) -> PyResult<Self> {
        let cfg: EnvConfig =
            serde_json::from_str(config).map_err(|e| PyValueError::new_err(e.to_string()))?;
        let threads =
            threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
        let inner = Inner::new(&cfg, num_envs, seed, threads).map_err(err)?;
        Ok(Self {
            inner,
            size: cfg.obs_size,
            extras: Extras {
                score_globals: cfg.score_globals,
                mode_globals: cfg.mode_globals,
                option_globals: cfg.option_globals,
            },
            version: cfg.obs_version,
        })
    }

    #[getter]
    fn num_envs(&self) -> usize {
        self.inner.len()
    }

    /// The array layout, as JSON.
    fn spec(&self) -> String {
        let data = self.inner.env(0).expect("at least one environment").data();
        serde_json::to_string(&Spec::new(self.size, self.extras, self.version, data))
            .expect("spec serialises")
    }

    /// Starts a new episode everywhere; one observation dict per environment.
    fn reset(&mut self, py: Python<'_>) -> PyResult<Vec<PyObject>> {
        let steps = py.allow_threads(|| self.inner.reset()).map_err(err)?;
        steps
            .into_iter()
            .map(|s| step_dict(py, s, self.version))
            .collect()
    }

    /// One action index per environment (−1: the expert's choice).
    fn step(&mut self, py: Python<'_>, actions: Vec<i64>) -> PyResult<Vec<PyObject>> {
        let steps = py
            .allow_threads(|| self.inner.step(&actions))
            .map_err(err)?;
        steps
            .into_iter()
            .map(|s| step_dict(py, s, self.version))
            .collect()
    }

    /// Each environment's episode in progress, as JSON (a list with null between episodes):
    /// `restore` on a new VecEnv with the same config replays and continues them.
    fn snapshot(&self) -> String {
        serde_json::to_string(&self.inner.snapshot()).expect("snapshots serialise")
    }

    /// Like `reset`, but environments given a snapshot (`snapshot`'s JSON) continue that episode.
    /// Returns the observations and, per environment, None or why its replay failed (it then
    /// started a new episode).
    fn restore(
        &mut self,
        py: Python<'_>,
        snapshots: &str,
    ) -> PyResult<(Vec<PyObject>, Vec<Option<String>>)> {
        let snaps: Vec<Option<crate::env::Snapshot>> =
            serde_json::from_str(snapshots).map_err(|e| PyValueError::new_err(e.to_string()))?;
        let (steps, errors) = py
            .allow_threads(|| self.inner.restore(&snaps))
            .map_err(err)?;
        let obs = steps
            .into_iter()
            .map(|s| step_dict(py, s, self.version))
            .collect::<PyResult<Vec<_>>>()?;
        Ok((obs, errors))
    }

    /// Queues mid-game starts: `starts` is JSON `[[env, snapshot], ...]`; each environment's next
    /// episode replays its snapshot instead of starting a new match (once).
    fn queue_starts(&mut self, starts: &str) -> PyResult<()> {
        let list: Vec<(usize, crate::env::Snapshot)> =
            serde_json::from_str(starts).map_err(|e| PyValueError::new_err(e.to_string()))?;
        for (i, s) in list {
            self.inner.queue_start(i, s).map_err(err)?;
        }
        Ok(())
    }

    /// Whether environment `env` has a queued start.
    fn has_start(&self, env: usize) -> bool {
        self.inner.has_start(env)
    }

    /// Queued starts whose replay failed (those environments started a new match instead).
    #[getter]
    fn start_failures(&self) -> u64 {
        self.inner.start_failures
    }

    /// Fast in-memory fork of `indices`, each cloned `k` times, with every seat set to Agent
    /// for batched play-time turn search. Defaults to `fog_honest = true` so callers cannot
    /// accidentally peek under Fog of War.
    #[pyo3(signature = (indices, k, threads = None, fog_honest = true))]
    fn fork_for_search(
        &self,
        py: Python<'_>,
        indices: Vec<usize>,
        k: usize,
        threads: Option<usize>,
        fog_honest: bool,
    ) -> PyResult<Self> {
        let threads =
            threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
        let inner = py
            .allow_threads(|| self.inner.fork_for_search(&indices, k, threads, fog_honest))
            .map_err(err)?;
        Ok(Self {
            inner,
            size: self.size,
            extras: self.extras,
            version: self.version,
        })
    }

    /// Builds a `k`-branch search `VecEnv` from a `PolicySeat::export_search_state` bytes payload.
    #[staticmethod]
    #[pyo3(signature = (state_bytes, k, threads = None, fog_honest = true))]
    fn from_search_state(
        py: Python<'_>,
        state_bytes: &[u8],
        k: usize,
        threads: Option<usize>,
        fog_honest: bool,
    ) -> PyResult<Self> {
        let threads =
            threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
        let inner = py
            .allow_threads(|| Inner::from_search_state_bytes(state_bytes, k, threads, fog_honest))
            .map_err(err)?;
        let e0 = inner.env(0).expect("at least one environment");
        Ok(Self {
            size: e0.obs_size(),
            extras: e0.extras(),
            version: e0.obs_version(),
            inner,
        })
    }

    /// Steps only active (`Some(a)`) search branches without auto-resetting terminal ones.
    fn step_active(
        &mut self,
        py: Python<'_>,
        actions: Vec<Option<i64>>,
    ) -> PyResult<Vec<Option<PyObject>>> {
        let steps = py
            .allow_threads(|| self.inner.step_active(&actions))
            .map_err(err)?;
        steps
            .into_iter()
            .map(|opt| match opt {
                None => Ok(None),
                Some(s) => Ok(Some(step_active_dict(py, s, self.version)?)),
            })
            .collect()
    }

    /// The command behind an action of an environment's current decision, for debugging.
    fn describe(&self, env: usize, action: usize) -> PyResult<String> {
        self.inner
            .env(env)
            .and_then(|e| e.command(action))
            .map(|c| format!("{c:?}"))
            .ok_or_else(|| PyIndexError::new_err("no such environment or action"))
    }
}

#[pymodule]
fn _env(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<VecEnv>()?;
    Ok(())
}
