//! RL seats (ARCHITECTURE.md §14.14): a trained checkpoint plays a seat.
//!
//! Three backends share one `RlLink` interface:
//! 1. `EmbeddedDesktop` (native Linux/Windows/macOS, default for `.v5bin`): zero-Python pure-Rust
//!    `PolicyV5Model` + `SeatPlanner` (`K=24` lookahead) running on a background worker thread so
//!    Godot stays 60 FPS with live progress updates.
//! 2. `ExternalWeb` (Web `wasm32-unknown-emscripten` + testable on Desktop): runs the exact same
//!    Rust `SeatPlanner` / `TurnSearchSession` pull-based state machine without spawning threads,
//!    exposing packed `B×(cat, num, globals, actions)` batches over `rl_poll_eval_batch()` so
//!    browser WebGPU (`onnxruntime-web`) evaluates them asynchronously.
//! 3. `PythonSidecar` (Desktop dev-only fallback for `.pt` training checkpoints): preserves the
//!    original local TCP `python -m aokrl.serve` protocol.

use aok_engine::command::Command;
use aok_engine::data::GameData;
use aok_engine::state::{GameState, PlayerId};
use aok_rl::action::{ACTION_FLOATS_V2, ACTION_INTS};
use aok_rl::encode::Extras;
use aok_rl::{
    Decision, EvalObs, EvalResult, PlanReport, PlanStep, PolicySeat, SearchConfig, SearchPoll,
    SeatPlanner, SeatSettings, TurnSearchSession,
};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[cfg(not(target_family = "wasm"))]
use aok_rl::PolicyV5Engine;
#[cfg(all(test, not(target_family = "wasm")))]
use aok_rl::PolicyV5Model;
#[cfg(not(target_family = "wasm"))]
use std::io::{ErrorKind, Read, Write};
#[cfg(not(target_family = "wasm"))]
use std::net::{SocketAddr, TcpListener, TcpStream};
#[cfg(not(target_family = "wasm"))]
use std::process::{Child, Command as Process, Stdio};
#[cfg(not(target_family = "wasm"))]
use std::sync::atomic::{AtomicU32, Ordering};
#[cfg(not(target_family = "wasm"))]
use std::sync::{Arc, mpsc};

#[cfg(not(target_family = "wasm"))]
const START_TIMEOUT: Duration = Duration::from_secs(60);

/// One RL seat as the frontend describes it.
#[derive(Clone, Debug, Deserialize)]
pub struct RlSeatSpec {
    pub player: u8,
    /// Model path or identifier (required for `.pt` sidecar; optional label for embedded/web).
    #[serde(default)]
    pub model: String,
    /// The round limit it was trained with (it scales the round in the observation).
    pub max_rounds: u32,
    #[serde(default = "default_version")]
    pub obs_version: u8,
    #[serde(default = "yes")]
    pub score_globals: bool,
    #[serde(default = "yes")]
    pub mode_globals: bool,
    #[serde(default)]
    pub option_globals: bool,
    /// Play-time turn search branches (`0` or `1` = direct K=1 policy, `>1` = fog-honest K-branch search).
    #[serde(default)]
    pub search_k: u32,
    /// Optional critic checkpoint path (legacy Python sidecar only).
    #[serde(default)]
    pub critic: Option<String>,
    /// Optional root_explore probe branches for `search_k > 1`.
    #[serde(default)]
    pub root_explore: Option<u32>,
    /// Optional lookahead rounds when Fog of War is OFF.
    #[serde(default)]
    pub lookahead_rounds: Option<u32>,
    /// Optional lookahead rounds when Fog of War is ON.
    #[serde(default)]
    pub lookahead_rounds_fog: Option<u32>,
    /// Optional mid-turn Fog-surprise re-plan cap (`< 0` = unlimited).
    #[serde(default)]
    pub max_replans_per_turn: Option<i32>,
}

fn default_version() -> u8 {
    2
}

fn yes() -> bool {
    true
}

fn seat_settings(s: &RlSeatSpec) -> SeatSettings {
    SeatSettings {
        obs_version: s.obs_version,
        obs_size: 32,
        max_rounds: s.max_rounds,
        max_commands_per_turn: 200,
        extras: Extras {
            score_globals: s.score_globals,
            mode_globals: s.mode_globals,
            option_globals: s.option_globals,
        },
    }
}

fn search_config(s: &RlSeatSpec) -> SearchConfig {
    let d = SearchConfig::default();
    SearchConfig {
        search_k: if s.search_k == 0 {
            1
        } else {
            s.search_k as usize
        },
        root_explore: s.root_explore.map_or(d.root_explore, |v| v as usize),
        lookahead_rounds: s.lookahead_rounds.map_or(d.lookahead_rounds, |v| v as usize),
        lookahead_rounds_fog: s
            .lookahead_rounds_fog
            .map_or(d.lookahead_rounds_fog, |v| v as usize),
        max_replans_per_turn: s.max_replans_per_turn.unwrap_or(d.max_replans_per_turn),
        ..d
    }
}

/// One frame of an RL seat's turn.
pub enum RlStep {
    /// The policy chose `Command` (or the turn's command limit ended it): submit it.
    Play(Command),
    /// Still starting or computing its turn plan asynchronously.
    Thinking,
}

struct EmbeddedSeat {
    policy: PolicySeat,
    planner: SeatPlanner,
    pending_decision: Option<Decision>,
}

fn build_embedded_seats(specs: &[RlSeatSpec], seed: u64) -> BTreeMap<PlayerId, EmbeddedSeat> {
    specs
        .iter()
        .map(|s| {
            let p = PlayerId(s.player);
            let s_seed = seed ^ u64::from(s.player);
            (
                p,
                EmbeddedSeat {
                    policy: PolicySeat::new(p, seat_settings(s), s_seed),
                    planner: SeatPlanner::new(search_config(s), s_seed ^ 0xA0C0_5EA7),
                    pending_decision: None,
                },
            )
        })
        .collect()
}

fn plan_report_json(report: &PlanReport, secs: f64, backend: &str) -> serde_json::Value {
    serde_json::json!({
        "reason": report.reason,
        "k": report.k,
        "lookahead_rounds": report.lookahead_rounds,
        "steps_planned": report.steps_planned,
        "val_gain": report.val_gain,
        "seconds": secs,
        "backend": backend,
    })
}

/// Unified RL host link: pure-Rust Desktop, WebGPU external evaluator, or dev Python sidecar.
pub enum RlLink {
    #[cfg(not(target_family = "wasm"))]
    EmbeddedDesktop(EmbeddedDesktopLink),
    ExternalWeb(ExternalWebLink),
    #[cfg(not(target_family = "wasm"))]
    PythonSidecar(PythonSidecarLink),
}

impl RlLink {
    /// Pure-Rust zero-Python Desktop host using `.v5bin` bytes loaded from Godot's `.pck`.
    #[cfg(not(target_family = "wasm"))]
    pub fn start_embedded(
        model_bytes: &[u8],
        specs: &[RlSeatSpec],
        seed: u64,
    ) -> Result<Self, String> {
        if specs.is_empty() {
            return Err("no RL seats".into());
        }
        let model = Arc::new(PolicyV5Engine::from_bytes(model_bytes)?);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
        Ok(Self::EmbeddedDesktop(EmbeddedDesktopLink {
            model,
            threads,
            seats: build_embedded_seats(specs, seed),
            active: None,
            computed: Duration::ZERO,
            plan: None,
        }))
    }

    /// Pull-based external-eval host (WebGPU via `onnxruntime-web` on Web, also runnable on Desktop).
    pub fn start_external(specs: &[RlSeatSpec], seed: u64) -> Result<Self, String> {
        if specs.is_empty() {
            return Err("no RL seats".into());
        }
        Ok(Self::ExternalWeb(ExternalWebLink {
            seats: build_embedded_seats(specs, seed),
            active: None,
            ready_action: None,
            next_batch_id: 1,
            computed: Duration::ZERO,
            plan: None,
        }))
    }

    /// Legacy Python sidecar host (`python -m aokrl.serve`), kept for local `.pt` dev testing.
    #[cfg(not(target_family = "wasm"))]
    pub fn start(
        python: &str,
        package_dir: &str,
        specs: &[RlSeatSpec],
        seed: u64,
    ) -> Result<Self, String> {
        PythonSidecarLink::start(python, package_dir, specs, seed).map(Self::PythonSidecar)
    }

    pub fn has_seat(&self, player: PlayerId) -> bool {
        match self {
            #[cfg(not(target_family = "wasm"))]
            Self::EmbeddedDesktop(d) => d.seats.contains_key(&player),
            Self::ExternalWeb(w) => w.seats.contains_key(&player),
            #[cfg(not(target_family = "wasm"))]
            Self::PythonSidecar(p) => p.seats.contains_key(&player),
        }
    }

    pub fn connected(&self) -> bool {
        match self {
            #[cfg(not(target_family = "wasm"))]
            Self::EmbeddedDesktop(_) => true,
            Self::ExternalWeb(_) => true,
            #[cfg(not(target_family = "wasm"))]
            Self::PythonSidecar(p) => p.stream.is_some(),
        }
    }

    /// Returns `(is_gpu, human_label)` describing the active RL inference backend.
    pub fn backend_info(&self) -> (bool, String) {
        match self {
            #[cfg(not(target_family = "wasm"))]
            Self::EmbeddedDesktop(d) => (d.model.is_gpu(), d.model.backend_label().to_string()),
            Self::ExternalWeb(_) => (false, "Web".into()),
            #[cfg(not(target_family = "wasm"))]
            Self::PythonSidecar(_) => (false, "Python sidecar".into()),
        }
    }

    pub fn progress(&self) -> Option<f32> {
        match self {
            #[cfg(not(target_family = "wasm"))]
            Self::EmbeddedDesktop(d) => d
                .active
                .as_ref()
                .map(|a| f32::from_bits(a.progress_bits.load(Ordering::Relaxed))),
            Self::ExternalWeb(w) => w.active.as_ref().map(|a| a.session.progress()),
            #[cfg(not(target_family = "wasm"))]
            Self::PythonSidecar(p) => p.progress,
        }
    }

    pub fn take_compute(&mut self) -> Duration {
        match self {
            #[cfg(not(target_family = "wasm"))]
            Self::EmbeddedDesktop(d) => std::mem::take(&mut d.computed),
            Self::ExternalWeb(w) => std::mem::take(&mut w.computed),
            #[cfg(not(target_family = "wasm"))]
            Self::PythonSidecar(p) => std::mem::take(&mut p.computed),
        }
    }

    pub fn take_plan(&mut self) -> Option<serde_json::Value> {
        match self {
            #[cfg(not(target_family = "wasm"))]
            Self::EmbeddedDesktop(d) => d.plan.take(),
            Self::ExternalWeb(w) => w.plan.take(),
            #[cfg(not(target_family = "wasm"))]
            Self::PythonSidecar(p) => p.plan.take(),
        }
    }

    pub fn step(&mut self, state: &GameState, data: &GameData) -> Result<RlStep, String> {
        match self {
            #[cfg(not(target_family = "wasm"))]
            Self::EmbeddedDesktop(d) => d.step(state, data),
            Self::ExternalWeb(w) => w.step(state, data),
            #[cfg(not(target_family = "wasm"))]
            Self::PythonSidecar(p) => p.step(state, data),
        }
    }

    pub fn refused(&mut self, player: PlayerId, cmd: Command) {
        match self {
            #[cfg(not(target_family = "wasm"))]
            Self::EmbeddedDesktop(d) => {
                if let Some(s) = d.seats.get_mut(&player) {
                    s.policy.refused(cmd);
                }
            }
            Self::ExternalWeb(w) => {
                if let Some(s) = w.seats.get_mut(&player) {
                    s.policy.refused(cmd);
                }
            }
            #[cfg(not(target_family = "wasm"))]
            Self::PythonSidecar(p) => {
                if let Some(s) = p.seats.get_mut(&player) {
                    s.policy.refused(cmd);
                }
            }
        }
    }

    /// Packs the next pending external-eval batch into a flat binary buffer for JS WebGPU, or
    /// returns `None` if no new batch is awaiting dispatch.
    pub fn poll_external_batch_bytes(&mut self) -> Option<Vec<u8>> {
        match self {
            Self::ExternalWeb(w) => w.poll_batch_bytes(),
            _ => None,
        }
    }

    /// Submits external-eval `(logits [B*A], values [B])` back into the active `TurnSearchSession`.
    pub fn submit_external_eval(
        &mut self,
        batch_id: u64,
        logits: &[f32],
        values: &[f32],
    ) -> Result<(), String> {
        match self {
            Self::ExternalWeb(w) => w.submit_eval(batch_id, logits, values),
            _ => Err("RL host is not in external-eval mode".into()),
        }
    }
}

// -----------------------------------------------------------------------------------------------
// 1. Pure-Rust Multi-Threaded Desktop Backend (Zero Python / Zero External DLLs)
// -----------------------------------------------------------------------------------------------

#[cfg(not(target_family = "wasm"))]
struct WorkerDone {
    player: PlayerId,
    plan: Result<(Vec<(aok_rl::search::ActionSig, usize)>, PlanReport), String>,
    elapsed: Duration,
}

#[cfg(not(target_family = "wasm"))]
struct ActiveDesktopJob {
    rx: mpsc::Receiver<WorkerDone>,
    progress_bits: Arc<AtomicU32>,
}

#[cfg(not(target_family = "wasm"))]
pub struct EmbeddedDesktopLink {
    model: Arc<PolicyV5Engine>,
    threads: usize,
    seats: BTreeMap<PlayerId, EmbeddedSeat>,
    active: Option<ActiveDesktopJob>,
    computed: Duration,
    plan: Option<serde_json::Value>,
}

#[cfg(not(target_family = "wasm"))]
impl EmbeddedDesktopLink {
    fn step(&mut self, state: &GameState, data: &GameData) -> Result<RlStep, String> {
        let player = state.active_player;
        if let Some(job) = &self.active {
            match job.rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return Ok(RlStep::Thinking),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.active = None;
                    return Err("embedded RL worker thread terminated unexpectedly".into());
                }
                Ok(done) => {
                    self.active = None;
                    self.computed = done.elapsed;
                    let (plan_steps, report) = done.plan?;
                    self.plan = Some(plan_report_json(
                        &report,
                        done.elapsed.as_secs_f64(),
                        self.model.backend_label(),
                    ));
                    let seat = self.seats.get_mut(&done.player).ok_or("not an RL seat")?;
                    let dec = seat
                        .pending_decision
                        .take()
                        .ok_or("missing pending RL decision")?;
                    let idx = seat.planner.commit_plan(&dec, plan_steps);
                    return seat.policy.take(idx).map(RlStep::Play);
                }
            }
        }

        let seat = self.seats.get_mut(&player).ok_or("not an RL seat")?;
        let Some(dec) = seat.policy.decide(state, data) else {
            return Ok(RlStep::Play(Command::EndTurn));
        };
        let t0 = Instant::now();
        match seat.planner.prepare(state, data, &mut seat.policy, &dec)? {
            PlanStep::Immediate(idx) => {
                self.computed = t0.elapsed();
                seat.policy.take(idx).map(RlStep::Play)
            }
            PlanStep::StartSearch(mut sess) => {
                seat.pending_decision = Some(dec);
                let model = self.model.clone();
                let threads = self.threads;
                let progress_bits = Arc::new(AtomicU32::new(0.0f32.to_bits()));
                let prog_w = progress_bits.clone();
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    let started = Instant::now();
                    let res = (|| {
                        loop {
                            let batch = sess.pending_batch();
                            prog_w.store(sess.progress().to_bits(), Ordering::Relaxed);
                            let evals = model.eval_batch(&batch, threads);
                            match sess.apply_eval(&evals)? {
                                SearchPoll::NeedEval => continue,
                                SearchPoll::Ready { plan, report } => return Ok((plan, report)),
                            }
                        }
                    })();
                    let _ = tx.send(WorkerDone {
                        player,
                        plan: res,
                        elapsed: started.elapsed(),
                    });
                });
                self.active = Some(ActiveDesktopJob { rx, progress_bits });
                Ok(RlStep::Thinking)
            }
        }
    }
}

// -----------------------------------------------------------------------------------------------
// 2. Pull-Based External Evaluator Backend (WebGPU `onnxruntime-web` on Web)
// -----------------------------------------------------------------------------------------------

struct ActiveExternalJob {
    player: PlayerId,
    batch_id: u64,
    session: TurnSearchSession,
    pending_batch: Vec<EvalObs>,
    max_actions: usize,
    dispatched: bool,
    started: Instant,
}

pub struct ExternalWebLink {
    seats: BTreeMap<PlayerId, EmbeddedSeat>,
    active: Option<ActiveExternalJob>,
    ready_action: Option<(PlayerId, usize)>,
    next_batch_id: u64,
    computed: Duration,
    plan: Option<serde_json::Value>,
}

impl ExternalWebLink {
    fn step(&mut self, state: &GameState, data: &GameData) -> Result<RlStep, String> {
        let player = state.active_player;
        if let Some((ready_p, idx)) = self.ready_action.take() {
            if ready_p == player {
                let seat = self.seats.get_mut(&player).ok_or("not an RL seat")?;
                return seat.policy.take(idx).map(RlStep::Play);
            }
        }
        if self.active.is_some() {
            return Ok(RlStep::Thinking);
        }

        let seat = self.seats.get_mut(&player).ok_or("not an RL seat")?;
        let Some(dec) = seat.policy.decide(state, data) else {
            return Ok(RlStep::Play(Command::EndTurn));
        };
        let t0 = Instant::now();
        match seat.planner.prepare(state, data, &mut seat.policy, &dec)? {
            PlanStep::Immediate(idx) => {
                self.computed = t0.elapsed();
                seat.policy.take(idx).map(RlStep::Play)
            }
            PlanStep::StartSearch(sess) => {
                seat.pending_decision = Some(dec);
                let batch = sess.pending_batch();
                let max_a = batch.iter().map(|o| o.num_actions).max().unwrap_or(1).max(1);
                let bid = self.next_batch_id;
                self.next_batch_id += 1;
                self.active = Some(ActiveExternalJob {
                    player,
                    batch_id: bid,
                    session: sess,
                    pending_batch: batch,
                    max_actions: max_a,
                    dispatched: false,
                    started: Instant::now(),
                });
                Ok(RlStep::Thinking)
            }
        }
    }

    /// Serializes the pending batch once as a compact little-endian binary packet for JS WebGPU:
    /// Header (40 bytes):
    ///   `[batch_id: u64, B: u32, H: u32, W: u32, A: u32, num_planes: u32, globals_dim: u32,
    ///     action_ints_dim: u32, action_floats_dim: u32]`
    /// Followed by:
    ///   - `cat`:           `B * 4 * H * W` u8
    ///   - `num`:           `B * num_planes * H * W` u8
    ///   - zero-pad to 4-byte boundary
    ///   - `globals`:       `B * globals_dim` f32
    ///   - `action_ints`:   `B * A * 6` i32
    ///   - `action_floats`: `B * A * 12` f32
    ///   - `action_mask`:   `B * A` f32 (1.0 valid, 0.0 padded)
    fn poll_batch_bytes(&mut self) -> Option<Vec<u8>> {
        let job = self.active.as_mut()?;
        if job.dispatched || job.pending_batch.is_empty() {
            return None;
        }
        job.dispatched = true;
        Some(pack_eval_batch_bytes(job.batch_id, &job.pending_batch, job.max_actions))
    }

    fn submit_eval(&mut self, batch_id: u64, logits: &[f32], values: &[f32]) -> Result<(), String> {
        let Some(mut job) = self.active.take() else {
            return Err("no active external RL eval job".into());
        };
        if job.batch_id != batch_id {
            self.active = Some(job);
            return Err(format!("stale batch_id {batch_id}"));
        }
        let b_len = job.pending_batch.len();
        let max_a = job.max_actions;
        if values.len() < b_len || logits.len() < b_len * max_a {
            self.active = Some(job);
            return Err(format!(
                "eval buffer too small: logits={} (need {}), values={} (need {})",
                logits.len(),
                b_len * max_a,
                values.len(),
                b_len
            ));
        }
        let mut evals = Vec::with_capacity(b_len);
        for (i, obs) in job.pending_batch.iter().enumerate() {
            let row = &logits[i * max_a..i * max_a + obs.num_actions];
            evals.push(EvalResult {
                logits: row.to_vec(),
                value: values[i],
            });
        }
        match job.session.apply_eval(&evals)? {
            SearchPoll::NeedEval => {
                let next_batch = job.session.pending_batch();
                let next_max_a = next_batch
                    .iter()
                    .map(|o| o.num_actions)
                    .max()
                    .unwrap_or(1)
                    .max(1);
                let bid = self.next_batch_id;
                self.next_batch_id += 1;
                job.batch_id = bid;
                job.pending_batch = next_batch;
                job.max_actions = next_max_a;
                job.dispatched = false;
                self.active = Some(job);
                Ok(())
            }
            SearchPoll::Ready { plan, report } => {
                let elapsed = job.started.elapsed();
                self.computed = elapsed;
                self.plan = Some(plan_report_json(&report, elapsed.as_secs_f64(), "WebGPU"));
                let seat = self.seats.get_mut(&job.player).ok_or("not an RL seat")?;
                let dec = seat
                    .pending_decision
                    .take()
                    .ok_or("missing pending RL decision")?;
                let idx = seat.planner.commit_plan(&dec, plan);
                self.ready_action = Some((job.player, idx));
                Ok(())
            }
        }
    }
}

fn pack_eval_batch_bytes(batch_id: u64, batch: &[EvalObs], max_a: usize) -> Vec<u8> {
    let b = batch.len();
    let h = batch[0].height;
    let w = batch[0].width;
    let hw = (h * w).max(1);
    let num_planes = batch[0].num.len() / hw;
    let globals_dim = batch[0].globals.len();

    let cat_bytes = b * 4 * hw;
    let num_bytes = b * num_planes * hw;
    let unaligned = 40 + cat_bytes + num_bytes;
    let pad = (4 - (unaligned % 4)) % 4;
    let total = unaligned
        + pad
        + (b * globals_dim + b * max_a * ACTION_INTS + b * max_a * ACTION_FLOATS_V2 + b * max_a)
            * 4;

    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&batch_id.to_le_bytes());
    out.extend_from_slice(&(b as u32).to_le_bytes());
    out.extend_from_slice(&(h as u32).to_le_bytes());
    out.extend_from_slice(&(w as u32).to_le_bytes());
    out.extend_from_slice(&(max_a as u32).to_le_bytes());
    out.extend_from_slice(&(num_planes as u32).to_le_bytes());
    out.extend_from_slice(&(globals_dim as u32).to_le_bytes());
    out.extend_from_slice(&(ACTION_INTS as u32).to_le_bytes());
    out.extend_from_slice(&(ACTION_FLOATS_V2 as u32).to_le_bytes());

    for obs in batch {
        out.extend_from_slice(&obs.cat);
    }
    for obs in batch {
        out.extend_from_slice(&obs.num);
    }
    out.resize(out.len() + pad, 0);
    for obs in batch {
        for &g in &obs.globals {
            out.extend_from_slice(&g.to_le_bytes());
        }
    }
    for obs in batch {
        for a in 0..max_a {
            if a < obs.num_actions {
                let row = &obs.action_ints[a * ACTION_INTS..(a + 1) * ACTION_INTS];
                for &v in row {
                    out.extend_from_slice(&i32::from(v).to_le_bytes());
                }
            } else {
                for _ in 0..ACTION_INTS {
                    out.extend_from_slice(&0i32.to_le_bytes());
                }
            }
        }
    }
    for obs in batch {
        for a in 0..max_a {
            if a < obs.num_actions {
                let row = &obs.action_floats[a * ACTION_FLOATS_V2..(a + 1) * ACTION_FLOATS_V2];
                for &v in row {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            } else {
                for _ in 0..ACTION_FLOATS_V2 {
                    out.extend_from_slice(&0.0f32.to_le_bytes());
                }
            }
        }
    }
    for obs in batch {
        for a in 0..max_a {
            let m = if a < obs.num_actions { 1.0f32 } else { 0.0f32 };
            out.extend_from_slice(&m.to_le_bytes());
        }
    }
    out
}

// -----------------------------------------------------------------------------------------------
// 3. Legacy Python Sidecar Backend (Desktop dev-only `.pt` checkpoints)
// -----------------------------------------------------------------------------------------------

#[cfg(not(target_family = "wasm"))]
struct SidecarSeat {
    policy: PolicySeat,
    model: String,
    search_k: u32,
    critic: Option<String>,
    root_explore: Option<u32>,
    lookahead_rounds: Option<u32>,
    lookahead_rounds_fog: Option<u32>,
    max_replans_per_turn: Option<i32>,
}

#[cfg(not(target_family = "wasm"))]
pub struct PythonSidecarLink {
    child: Child,
    addr: SocketAddr,
    started: Instant,
    stream: Option<TcpStream>,
    buf: Vec<u8>,
    seats: BTreeMap<PlayerId, SidecarSeat>,
    waiting: bool,
    progress: Option<f32>,
    computed: Duration,
    plan: Option<serde_json::Value>,
}

#[cfg(not(target_family = "wasm"))]
impl PythonSidecarLink {
    fn start(
        python: &str,
        package_dir: &str,
        specs: &[RlSeatSpec],
        seed: u64,
    ) -> Result<Self, String> {
        if specs.is_empty() {
            return Err("no RL seats".into());
        }
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map_err(|e| format!("no free port: {e}"))?
            .port();
        let child = Process::new(python)
            .args(["-u", "-m", "aokrl.serve", "--port", &port.to_string()])
            .current_dir(package_dir)
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot start {python}: {e}"))?;
        let seats = specs
            .iter()
            .map(|s| {
                let p = PlayerId(s.player);
                let policy = PolicySeat::new(p, seat_settings(s), seed ^ u64::from(s.player));
                (
                    p,
                    SidecarSeat {
                        policy,
                        model: s.model.clone(),
                        search_k: s.search_k,
                        critic: s.critic.clone(),
                        root_explore: s.root_explore,
                        lookahead_rounds: s.lookahead_rounds,
                        lookahead_rounds_fog: s.lookahead_rounds_fog,
                        max_replans_per_turn: s.max_replans_per_turn,
                    },
                )
            })
            .collect();
        Ok(Self {
            child,
            addr: SocketAddr::from(([127, 0, 0, 1], port)),
            started: Instant::now(),
            stream: None,
            buf: Vec::new(),
            seats,
            waiting: false,
            progress: None,
            computed: Duration::ZERO,
            plan: None,
        })
    }

    fn step(&mut self, state: &GameState, data: &GameData) -> Result<RlStep, String> {
        let player = state.active_player;
        if !self.connect()? {
            return Ok(RlStep::Thinking);
        }
        if self.waiting {
            let Some(answer) = self.read_answer()? else {
                return Ok(RlStep::Thinking);
            };
            self.waiting = false;
            self.progress = None;
            let seat = self.seats.get_mut(&player).ok_or("not an RL seat")?;
            return seat.policy.take(answer).map(RlStep::Play);
        }
        let seat = self.seats.get_mut(&player).ok_or("not an RL seat")?;
        let Some(d) = seat.policy.decide(state, data) else {
            return Ok(RlStep::Play(Command::EndTurn));
        };
        let msg = if seat.search_k > 1 {
            let search_state = seat.policy.export_search_state(state, data);
            message_with_search(seat, player.0, state.config.fog_of_war, &d, &search_state)
        } else {
            message(&seat.model, &d)
        };
        let stream = self.stream.as_mut().expect("connected");
        stream
            .set_nonblocking(false)
            .and_then(|()| stream.write_all(&msg))
            .and_then(|()| stream.set_nonblocking(true))
            .map_err(|e| format!("RL sidecar: {e}"))?;
        self.waiting = true;
        Ok(RlStep::Thinking)
    }

    fn connect(&mut self) -> Result<bool, String> {
        if self.stream.is_some() {
            return Ok(true);
        }
        if let Ok(Some(status)) = self.child.try_wait() {
            return Err(format!(
                "the RL sidecar exited ({status}); see the game's console"
            ));
        }
        match TcpStream::connect_timeout(&self.addr, Duration::from_millis(5)) {
            Ok(s) => {
                s.set_nodelay(true).ok();
                self.stream = Some(s);
                Ok(true)
            }
            Err(_) if self.started.elapsed() < START_TIMEOUT => Ok(false),
            Err(e) => Err(format!("the RL sidecar did not start: {e}")),
        }
    }

    fn read_answer(&mut self) -> Result<Option<usize>, String> {
        let stream = self.stream.as_mut().expect("connected");
        let mut chunk = [0u8; 256];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => return Err("the RL sidecar closed the connection".into()),
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(format!("RL sidecar: {e}")),
            }
        }
        let v = loop {
            let Some(end) = self.buf.iter().position(|b| *b == b'\n') else {
                return Ok(None);
            };
            let line: Vec<u8> = self.buf.drain(..=end).collect();
            let v: serde_json::Value =
                serde_json::from_slice(&line).map_err(|e| format!("RL sidecar answer: {e}"))?;
            match v.get("progress").and_then(serde_json::Value::as_f64) {
                Some(p) => self.progress = Some(p as f32),
                None => break v,
            }
        };
        if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
            return Err(format!("RL sidecar: {e}"));
        }
        self.computed = v
            .get("seconds")
            .and_then(serde_json::Value::as_f64)
            .and_then(|s| Duration::try_from_secs_f64(s).ok())
            .unwrap_or_default();
        self.plan = v.get("plan").filter(|p| !p.is_null()).cloned();
        v.get("action")
            .and_then(serde_json::Value::as_u64)
            .map(|a| Some(a as usize))
            .ok_or_else(|| format!("RL sidecar answer without an action: {v}"))
    }
}

#[cfg(not(target_family = "wasm"))]
impl Drop for PythonSidecarLink {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

#[cfg(not(target_family = "wasm"))]
fn message(model: &str, d: &Decision) -> Vec<u8> {
    let p = &d.planes;
    let hw = (p.width * p.height).max(1);
    let a = d.num_actions.max(1);
    let header = serde_json::json!({
        "model": model,
        "cat": [p.cat.len() / hw, p.height, p.width],
        "num": [p.num.len() / hw, p.height, p.width],
        "globals": p.globals.len(),
        "actions": d.num_actions,
        "ints": d.action_ints.len() / a,
        "floats": d.action_floats.len() / a,
    });
    let mut out = serde_json::to_vec(&header).expect("a JSON value");
    out.push(b'\n');
    out.extend_from_slice(&p.cat);
    out.extend_from_slice(&p.num);
    out.extend(p.globals.iter().flat_map(|x| x.to_le_bytes()));
    out.extend(d.action_ints.iter().flat_map(|x| x.to_le_bytes()));
    out.extend(d.action_floats.iter().flat_map(|x| x.to_le_bytes()));
    out
}

#[cfg(not(target_family = "wasm"))]
fn message_with_search(
    seat_cfg: &SidecarSeat,
    seat: u8,
    fog_of_war: bool,
    d: &Decision,
    search_state: &[u8],
) -> Vec<u8> {
    let p = &d.planes;
    let hw = (p.width * p.height).max(1);
    let a = d.num_actions.max(1);
    let header = serde_json::json!({
        "model": &seat_cfg.model,
        "seat": seat,
        "fog_of_war": fog_of_war,
        "search_k": seat_cfg.search_k,
        "critic": seat_cfg.critic.as_deref(),
        "root_explore": seat_cfg.root_explore,
        "lookahead_rounds": seat_cfg.lookahead_rounds,
        "lookahead_rounds_fog": seat_cfg.lookahead_rounds_fog,
        "max_replans_per_turn": seat_cfg.max_replans_per_turn,
        "search_state_bytes": search_state.len(),
        "cat": [p.cat.len() / hw, p.height, p.width],
        "num": [p.num.len() / hw, p.height, p.width],
        "globals": p.globals.len(),
        "actions": d.num_actions,
        "ints": d.action_ints.len() / a,
        "floats": d.action_floats.len() / a,
    });
    let mut out = serde_json::to_vec(&header).expect("a JSON value");
    out.push(b'\n');
    out.extend_from_slice(&p.cat);
    out.extend_from_slice(&p.num);
    out.extend(p.globals.iter().flat_map(|x| x.to_le_bytes()));
    out.extend(d.action_ints.iter().flat_map(|x| x.to_le_bytes()));
    out.extend(d.action_floats.iter().flat_map(|x| x.to_le_bytes()));
    out.extend_from_slice(search_state);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use aok_engine::data::map::MapFile;
    use aok_engine::data::{Age, CivId, ExperimentFlags, GameData, MapId};
    use aok_engine::mutation::{apply_command, setup_match};
    use aok_engine::state::{MatchConfig, MatchMode, PlayerConfig, VictoryCondition};
    use std::path::Path;

    fn test_archipelago_state() -> (GameData, GameState) {
        let data = GameData::load(ExperimentFlags::default()).unwrap();
        let text = std::fs::read_to_string("../Maps/archipelago_small.txt").unwrap();
        let map = MapFile::from_json(MapId::new("archipelago_small"), &text, &data).unwrap();
        let cfg = MatchConfig {
            match_id: 1,
            seed: 42,
            mode: MatchMode::Hotseat,
            map_id: Some(MapId::new("archipelago_small")),
            map_seed: 42,
            player_configs: [CivId::Franks, CivId::Franks]
                .iter()
                .map(|&civ| PlayerConfig {
                    civ,
                    is_ai: false,
                    personality: None,
                    difficulty: None,
                    ai_cheats: Default::default(),
                    team: 0,
                    start_position: None,
                })
                .collect(),
            starting_age: Age::Dark,
            victory_condition: VictoryCondition::Conquest,
            blackmap: false,
            fog_of_war: false,
            heroes_enabled: false,
            civ_specials: false,
            random_events: false,
            bonus_units: false,
            garrison_bonus: false,
            building_attacks: false,
            tc_walls: false,
            wrap_map: false,
            hero_conversion: false,
            experiments: ExperimentFlags::EMPTY,
            mission: None,
            first_player: None,
        };
        let (state, _) = setup_match(cfg, &map, &data).unwrap();
        (data, state)
    }

    #[test]
    fn embedded_desktop_and_web_binary_protocol_roundtrip() {
        let model_path = Path::new("../Assets/rl_models/archipelago_v5.v5bin");
        if !model_path.exists() {
            return;
        }
        let bytes = std::fs::read(model_path).unwrap();
        let net = PolicyV5Model::from_bytes(&bytes).unwrap();
        let (data, mut state) = test_archipelago_state();

        let spec = RlSeatSpec {
            player: 0,
            model: "archipelago_v5.v5bin".into(),
            max_rounds: 100,
            obs_version: 2,
            score_globals: true,
            mode_globals: true,
            option_globals: true,
            search_k: 4,
            critic: None,
            root_explore: Some(1),
            lookahead_rounds: Some(1),
            lookahead_rounds_fog: Some(1),
            max_replans_per_turn: Some(-1),
        };

        // 1. Test EmbeddedDesktop worker thread plays a full turn cleanly
        let mut link = RlLink::start_embedded(&bytes, std::slice::from_ref(&spec), 42).unwrap();
        let mut cmds = 0usize;
        while state.active_player == PlayerId(0) && cmds < 40 {
            match link.step(&state, &data).unwrap() {
                RlStep::Thinking => std::thread::sleep(Duration::from_millis(5)),
                RlStep::Play(cmd) => {
                    apply_command(&mut state, &data, &cmd).unwrap();
                    cmds += 1;
                }
            }
        }
        assert!(cmds >= 1 && state.active_player == PlayerId(1), "embedded desktop should finish turn 1 (cmds={cmds})");

        // 2. Test ExternalWeb binary pack/unpack + submit_external_eval roundtrip
        let (_data2, state2) = test_archipelago_state();
        let mut wlink = RlLink::start_external(std::slice::from_ref(&spec), 42).unwrap();
        assert!(matches!(wlink.step(&state2, &data).unwrap(), RlStep::Thinking));
        let mut batches = 0usize;
        let played_cmd = loop {
            if let Some(pkt) = wlink.poll_external_batch_bytes() {
                batches += 1;
                // Decode 40-byte header exactly as `frontend/web/rl_webgpu.js` does
                let batch_id = u64::from_le_bytes(pkt[0..8].try_into().unwrap());
                let b = u32::from_le_bytes(pkt[8..12].try_into().unwrap()) as usize;
                let h = u32::from_le_bytes(pkt[12..16].try_into().unwrap()) as usize;
                let w = u32::from_le_bytes(pkt[16..20].try_into().unwrap()) as usize;
                let max_a = u32::from_le_bytes(pkt[20..24].try_into().unwrap()) as usize;
                let num_planes = u32::from_le_bytes(pkt[24..28].try_into().unwrap()) as usize;
                let globals_dim = u32::from_le_bytes(pkt[28..32].try_into().unwrap()) as usize;
                let hw = h * w;
                let mut off = 40usize;
                let cat_all = &pkt[off..off + b * 4 * hw];
                off += b * 4 * hw;
                let num_all = &pkt[off..off + b * num_planes * hw];
                off += b * num_planes * hw;
                off += (4 - (off % 4)) % 4;
                let read_f32s = |slice: &[u8]| -> Vec<f32> {
                    slice
                        .chunks_exact(4)
                        .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
                        .collect()
                };
                let read_i32s = |slice: &[u8]| -> Vec<i32> {
                    slice
                        .chunks_exact(4)
                        .map(|c| i32::from_le_bytes(c.try_into().unwrap()))
                        .collect()
                };
                let g_all = read_f32s(&pkt[off..off + b * globals_dim * 4]);
                off += b * globals_dim * 4;
                let ai_all = read_i32s(&pkt[off..off + b * max_a * ACTION_INTS * 4]);
                off += b * max_a * ACTION_INTS * 4;
                let af_all = read_f32s(&pkt[off..off + b * max_a * ACTION_FLOATS_V2 * 4]);
                off += b * max_a * ACTION_FLOATS_V2 * 4;
                let am_all = read_f32s(&pkt[off..off + b * max_a * 4]);

                let mut obs_vec = Vec::with_capacity(b);
                for i in 0..b {
                    let n_a = am_all[i * max_a..(i + 1) * max_a]
                        .iter()
                        .filter(|&&m| m > 0.5)
                        .count();
                    let ai_i16: Vec<i16> = ai_all
                        [i * max_a * ACTION_INTS..i * max_a * ACTION_INTS + n_a * ACTION_INTS]
                        .iter()
                        .map(|&v| v as i16)
                        .collect();
                    let af_slice = af_all[i * max_a * ACTION_FLOATS_V2
                        ..i * max_a * ACTION_FLOATS_V2 + n_a * ACTION_FLOATS_V2]
                        .to_vec();
                    obs_vec.push(EvalObs {
                        height: h,
                        width: w,
                        cat: cat_all[i * 4 * hw..(i + 1) * 4 * hw].to_vec(),
                        num: num_all[i * num_planes * hw..(i + 1) * num_planes * hw].to_vec(),
                        globals: g_all[i * globals_dim..(i + 1) * globals_dim].to_vec(),
                        action_ints: ai_i16,
                        action_floats: af_slice,
                        num_actions: n_a,
                    });
                }
                let evals = net.eval_batch(&obs_vec, 2);
                let mut flat_logits = vec![-1e9f32; b * max_a];
                let mut flat_vals = vec![0.0f32; b];
                for (i, r) in evals.iter().enumerate() {
                    flat_vals[i] = r.value;
                    for (j, &l) in r.logits.iter().enumerate() {
                        flat_logits[i * max_a + j] = l;
                    }
                }
                wlink
                    .submit_external_eval(batch_id, &flat_logits, &flat_vals)
                    .unwrap();
            }
            if let RlStep::Play(cmd) = wlink.step(&state2, &data).unwrap() {
                break cmd;
            }
        };
        assert!(batches >= 2);
        let mut s_check = state2;
        apply_command(&mut s_check, &data, &played_cmd).unwrap();
    }
}
