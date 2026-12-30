//! Non-blocking, pull-based play-time turn search (`K`-branch fog-honest lookahead).
//!
//! Mirrors `aokrl.search` (`search_from_state` + `LiveTurnPlanner`):
//! - Forks `K` fog-honest `Env` branches (`VecEnv::from_search_state_bytes(..., fog_honest=true)`).
//! - Rolls out 1 greedy candidate + `root_explore` prior-free macro probes + remaining sampled /
//!   macro-diverse full turns, followed by opponent greedy reply and `lookahead_rounds - 1` extra
//!   greedy full rounds, scoring every leaf with the policy value head.
//! - Pull-based state machine (`pending_batch()` -> caller runs neural eval on Desktop CPU thread
//!   or Web WebGPU async Promise -> `apply_eval()`), so the exact same code drives both platforms.
//! - Caches the winning turn's canonical `ActionSig` sequence and immediately re-plans mid-turn on
//!   fog surprises (newly revealed live enemy units or buildings) or invalidated signatures.

use crate::action::ACTION_INTS;
use crate::env::Outcome;
use crate::policy_v5::{EvalObs, EvalResult};
use crate::seat::{Decision, PolicySeat};
use crate::vec_env::VecEnv;
use aok_engine::data::GameData;
use aok_engine::prng::PrngState;
use aok_engine::state::GameState;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

// Action type IDs (aok-rl/src/action.rs): Build=5, Train=9, Research=12, AgeAdvance=15
const MACRO_TYPES: [i16; 4] = [5, 9, 12, 15];
const EXPLORE_INFRA_TYPES: [i16; 3] = [5, 12, 15];

// V2 observation `num` plane indices (aok-rl/src/encode.rs) for mid-turn fog surprise detection.
const V2_NUM_VISIBLE: usize = 1;
const V2_NUM_UNIT_ENEMY: usize = 9;
const V2_NUM_UNIT_REMEMBERED: usize = 24;
const V2_NUM_BUILDING_ENEMY: usize = 28;

/// Canonical 6-int action signature `(type, item, ax, ay, tx, ty)`.
pub type ActionSig = [i16; 6];

/// Configuration for play-time turn search.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SearchConfig {
    pub search_k: usize,
    pub root_explore: usize,
    pub lookahead_rounds: usize,
    pub lookahead_rounds_fog: usize,
    pub max_replans_per_turn: i32,
    pub temp: f32,
    pub diverse_macro: bool,
    pub max_turn_steps: usize,
    pub env_threads: usize,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            search_k: 24,
            root_explore: 4,
            lookahead_rounds: 10,
            lookahead_rounds_fog: 2,
            max_replans_per_turn: -1,
            temp: 1.0,
            diverse_macro: true,
            max_turn_steps: 64,
            env_threads: 4,
        }
    }
}

/// Summary metadata reported when a turn plan completes.
#[derive(Clone, Debug, Serialize)]
pub struct PlanReport {
    pub reason: String,
    pub k: usize,
    pub lookahead_rounds: usize,
    pub steps_planned: usize,
    pub val_gain: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CandKind {
    Greedy,
    Sample,
    Diverse,
    ExploreInfra,
    ExploreMacro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BranchStatus {
    Ours,
    Reply,
    OursExtra,
    Eval,
    Term,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    DirectK1,
    Ours { step: usize },
    Reply { step: usize },
    ExtraOurs { rd: usize, step: usize },
    ExtraReply { rd: usize, step: usize },
    EvalLeaf,
    Done,
}

/// Result of advancing a `TurnSearchSession` with one batch of neural evaluations.
pub enum SearchPoll {
    /// Needs another neural batch evaluation (call `pending_batch()`).
    NeedEval,
    /// Search finished and picked a full-turn action sequence.
    Ready {
        plan: Vec<(ActionSig, usize)>,
        report: PlanReport,
    },
}

/// One active `K`-branch turn search session (pull-based state machine).
pub struct TurnSearchSession {
    seat: u8,
    reason: String,
    k: usize,
    lookahead_rounds: usize,
    max_turn_steps: usize,
    rollout_turns: usize,
    phase: Phase,
    progress: f32,
    rng: PrngState,

    // Single-step K=1 path
    direct_obs: Option<EvalObs>,

    // Multi-branch K>1 path
    senv: Option<VecEnv>,
    modes: Vec<(CandKind, f32)>,
    status: Vec<BranchStatus>,
    cur_obs: Vec<Option<EvalObs>>,
    seqs: Vec<Vec<(ActionSig, usize)>>,
    scores: Vec<f32>,
    eval_sign: Vec<f32>,
    active_indices: Vec<usize>,
}

impl TurnSearchSession {
    /// Starts a new search session for `obs`. If `cfg.search_k <= 1`, uses direct greedy `K=1`
    /// without forking `VecEnv`.
    pub fn start(
        seat: u8,
        fog_of_war: bool,
        reason: String,
        obs: EvalObs,
        search_state_bytes: Option<&[u8]>,
        cfg: SearchConfig,
        seed: u64,
    ) -> Result<Self, String> {
        let k = cfg.search_k.max(1);
        let rounds = if fog_of_war {
            cfg.lookahead_rounds_fog.max(1)
        } else {
            cfg.lookahead_rounds.max(1)
        };
        if k <= 1 || search_state_bytes.is_none() {
            return Ok(Self {
                seat,
                reason,
                k: 1,
                lookahead_rounds: 1,
                max_turn_steps: cfg.max_turn_steps,
                rollout_turns: 1,
                phase: Phase::DirectK1,
                progress: 0.0,
                rng: PrngState::from_seed(seed ^ 0x5EED_CAFE),
                direct_obs: Some(obs),
                senv: None,
                modes: Vec::new(),
                status: Vec::new(),
                cur_obs: Vec::new(),
                seqs: Vec::new(),
                scores: Vec::new(),
                eval_sign: Vec::new(),
                active_indices: vec![0],
            });
        }

        let threads = if cfg!(target_family = "wasm") {
            1
        } else {
            cfg.env_threads.max(1)
        };
        let senv = VecEnv::from_search_state_bytes(
            search_state_bytes.unwrap(),
            k,
            threads,
            true, // always strictly fog-honest
        )?;
        let modes = make_cand_modes(k, cfg.temp, cfg.diverse_macro, cfg.root_explore);
        let rollout_turns = 2 * rounds;
        let cur_obs = (0..k).map(|_| Some(obs.clone())).collect();
        let active_indices = (0..k).collect();
        Ok(Self {
            seat,
            reason,
            k,
            lookahead_rounds: rounds,
            max_turn_steps: cfg.max_turn_steps,
            rollout_turns,
            phase: Phase::Ours { step: 0 },
            progress: 0.0,
            rng: PrngState::from_seed(seed ^ 0x5EED_CAFE),
            direct_obs: None,
            senv: Some(senv),
            modes,
            status: vec![BranchStatus::Ours; k],
            cur_obs,
            seqs: vec![Vec::new(); k],
            scores: vec![0.0; k],
            eval_sign: vec![1.0; k],
            active_indices,
        })
    }

    pub fn progress(&self) -> f32 {
        self.progress
    }

    /// Returns the batch of observations needing neural evaluation for the current search step.
    pub fn pending_batch(&self) -> Vec<EvalObs> {
        match self.phase {
            Phase::DirectK1 => self.direct_obs.iter().cloned().collect(),
            Phase::Done => Vec::new(),
            _ => self
                .active_indices
                .iter()
                .filter_map(|&b| self.cur_obs[b].clone())
                .collect(),
        }
    }

    /// Feeds neural evaluation results for `pending_batch()` back into the state machine and
    /// advances until the next neural batch is required (or the turn plan is ready).
    pub fn apply_eval(&mut self, evals: &[EvalResult]) -> Result<SearchPoll, String> {
        match self.phase {
            Phase::DirectK1 => {
                let obs = self.direct_obs.take().ok_or("no direct obs")?;
                let res = evals.first().ok_or("missing K=1 eval result")?;
                let a = argmax(&res.logits);
                let sig = action_signature(&obs.action_ints, a);
                self.phase = Phase::Done;
                self.progress = 1.0;
                return Ok(SearchPoll::Ready {
                    plan: vec![(sig, a)],
                    report: PlanReport {
                        reason: self.reason.clone(),
                        k: 1,
                        lookahead_rounds: 1,
                        steps_planned: 1,
                        val_gain: 0.0,
                    },
                });
            }
            Phase::EvalLeaf => {
                for (&b, res) in self.active_indices.iter().zip(evals.iter()) {
                    self.scores[b] = res.value * self.eval_sign[b];
                }
                return Ok(self.finish());
            }
            Phase::Done => return Err("search session already finished".into()),
            _ => {}
        }

        if evals.len() != self.active_indices.len() {
            return Err(format!(
                "eval batch size mismatch: got {}, expected {}",
                evals.len(),
                self.active_indices.len()
            ));
        }

        // 1. Pick actions for all active branches according to current phase
        let mut step_actions: Vec<Option<i64>> = vec![None; self.k];
        let is_ours_phase = matches!(self.phase, Phase::Ours { .. });
        for (&b, res) in self.active_indices.iter().zip(evals.iter()) {
            let obs = self.cur_obs[b].as_ref().expect("active branch has obs");
            let (kind, temp) = if is_ours_phase {
                self.modes[b]
            } else {
                (CandKind::Greedy, 1.0)
            };
            let (act, probed) = pick_action(obs, &res.logits, kind, temp, &mut self.rng);
            step_actions[b] = Some(act as i64);
            if is_ours_phase {
                let sig = action_signature(&obs.action_ints, act);
                self.seqs[b].push((sig, act));
                if probed {
                    self.modes[b] = (CandKind::Greedy, 1.0);
                }
            }
        }

        // 2. Step the forked VecEnv across active branches
        let steps = self
            .senv
            .as_mut()
            .expect("search VecEnv")
            .step_active(&step_actions)?;

        let decay = match self.phase {
            Phase::ExtraOurs { rd, .. } | Phase::ExtraReply { rd, .. } => {
                0.995f32.powi(rd as i32)
            }
            _ => 1.0,
        };
        let expecting_our_turn = matches!(self.phase, Phase::Ours { .. } | Phase::ExtraOurs { .. });

        for (b, res_opt) in steps.into_iter().enumerate() {
            if step_actions[b].is_none() {
                continue;
            }
            match res_opt {
                None => {
                    self.status[b] = BranchStatus::Term;
                    self.cur_obs[b] = None;
                }
                Some(st) if st.obs.done || st.ended.is_some() => {
                    self.status[b] = BranchStatus::Term;
                    self.scores[b] = terminal_score(st.ended.as_ref(), self.seat) * decay;
                    self.cur_obs[b] = None;
                }
                Some(st) => {
                    let next_seat = st.obs.seat;
                    let planes = st.obs.planes.as_ref().expect("non-done obs has planes");
                    let next_obs = EvalObs::from_planes(
                        planes,
                        &st.obs.action_ints,
                        &st.obs.action_floats,
                        st.obs.num_actions,
                    );
                    self.cur_obs[b] = Some(next_obs);
                    if expecting_our_turn {
                        if next_seat != self.seat {
                            self.status[b] = BranchStatus::Reply;
                        }
                    } else if next_seat == self.seat {
                        self.status[b] = BranchStatus::Eval;
                        self.eval_sign[b] = 1.0;
                    }
                }
            }
        }

        // 3. Advance phase state machine until the next non-empty batch (or completion)
        self.advance_phase()
    }

    fn advance_phase(&mut self) -> Result<SearchPoll, String> {
        loop {
            match self.phase {
                Phase::Ours { step } => {
                    let next_step = step + 1;
                    if next_step < self.max_turn_steps {
                        let act = self.collect_status(BranchStatus::Ours);
                        if !act.is_empty() {
                            self.phase = Phase::Ours { step: next_step };
                            self.active_indices = act;
                            self.update_progress(0, next_step);
                            return Ok(SearchPoll::NeedEval);
                        }
                    }
                    // Any branch still in Ours after max_turn_steps evaluates as-is
                    for b in 0..self.k {
                        if self.status[b] == BranchStatus::Ours {
                            self.status[b] = BranchStatus::Eval;
                            self.eval_sign[b] = 1.0;
                        }
                    }
                    // Transition to Reply step 0
                    let act = self.collect_status(BranchStatus::Reply);
                    if !act.is_empty() {
                        self.phase = Phase::Reply { step: 0 };
                        self.active_indices = act;
                        self.update_progress(1, 0);
                        return Ok(SearchPoll::NeedEval);
                    }
                    self.phase = Phase::Reply {
                        step: self.max_turn_steps,
                    };
                }
                Phase::Reply { step } => {
                    let next_step = step + 1;
                    if next_step < self.max_turn_steps {
                        let act = self.collect_status(BranchStatus::Reply);
                        if !act.is_empty() {
                            self.phase = Phase::Reply { step: next_step };
                            self.active_indices = act;
                            self.update_progress(1, next_step);
                            return Ok(SearchPoll::NeedEval);
                        }
                    }
                    for b in 0..self.k {
                        if self.status[b] == BranchStatus::Reply {
                            self.status[b] = BranchStatus::Eval;
                            self.eval_sign[b] = -1.0;
                        }
                    }
                    if self.lookahead_rounds > 1 {
                        if self.begin_extra_round(1) {
                            return Ok(SearchPoll::NeedEval);
                        }
                    }
                    return Ok(self.enter_eval_leaf());
                }
                Phase::ExtraOurs { rd, step } => {
                    let next_step = step + 1;
                    let turn_idx = 2 * rd;
                    if next_step < self.max_turn_steps {
                        let act = self.collect_status(BranchStatus::OursExtra);
                        if !act.is_empty() {
                            self.phase = Phase::ExtraOurs { rd, step: next_step };
                            self.active_indices = act;
                            self.update_progress(turn_idx, next_step);
                            return Ok(SearchPoll::NeedEval);
                        }
                    }
                    for b in 0..self.k {
                        if self.status[b] == BranchStatus::OursExtra {
                            self.status[b] = BranchStatus::Eval;
                            self.eval_sign[b] = 1.0;
                        }
                    }
                    let act = self.collect_status(BranchStatus::Reply);
                    if !act.is_empty() {
                        self.phase = Phase::ExtraReply { rd, step: 0 };
                        self.active_indices = act;
                        self.update_progress(turn_idx + 1, 0);
                        return Ok(SearchPoll::NeedEval);
                    }
                    self.phase = Phase::ExtraReply {
                        rd,
                        step: self.max_turn_steps,
                    };
                }
                Phase::ExtraReply { rd, step } => {
                    let next_step = step + 1;
                    let turn_idx = 2 * rd + 1;
                    if next_step < self.max_turn_steps {
                        let act = self.collect_status(BranchStatus::Reply);
                        if !act.is_empty() {
                            self.phase = Phase::ExtraReply { rd, step: next_step };
                            self.active_indices = act;
                            self.update_progress(turn_idx, next_step);
                            return Ok(SearchPoll::NeedEval);
                        }
                    }
                    for b in 0..self.k {
                        if self.status[b] == BranchStatus::Reply {
                            self.status[b] = BranchStatus::Eval;
                            self.eval_sign[b] = -1.0;
                        }
                    }
                    let next_rd = rd + 1;
                    if next_rd < self.lookahead_rounds && self.begin_extra_round(next_rd) {
                        return Ok(SearchPoll::NeedEval);
                    }
                    return Ok(self.enter_eval_leaf());
                }
                Phase::DirectK1 | Phase::EvalLeaf | Phase::Done => {
                    return Ok(self.finish());
                }
            }
        }
    }

    fn begin_extra_round(&mut self, rd: usize) -> bool {
        for b in 0..self.k {
            if self.status[b] == BranchStatus::Eval && self.cur_obs[b].is_some() && self.eval_sign[b] > 0.0
            {
                self.status[b] = BranchStatus::OursExtra;
            }
        }
        let act = self.collect_status(BranchStatus::OursExtra);
        if act.is_empty() {
            return false;
        }
        self.phase = Phase::ExtraOurs { rd, step: 0 };
        self.active_indices = act;
        self.update_progress(2 * rd, 0);
        true
    }

    fn enter_eval_leaf(&mut self) -> SearchPoll {
        let act: Vec<usize> = (0..self.k)
            .filter(|&b| self.status[b] == BranchStatus::Eval && self.cur_obs[b].is_some())
            .collect();
        if act.is_empty() {
            return self.finish();
        }
        self.phase = Phase::EvalLeaf;
        self.active_indices = act;
        self.progress = self.progress.max(0.95);
        SearchPoll::NeedEval
    }

    fn finish(&mut self) -> SearchPoll {
        self.phase = Phase::Done;
        self.progress = 1.0;
        let best_c = self
            .scores
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(i, _)| i);
        let gain = self.scores[best_c] - self.scores[0];
        let plan = std::mem::take(&mut self.seqs[best_c]);
        let steps_planned = plan.len();
        SearchPoll::Ready {
            plan,
            report: PlanReport {
                reason: self.reason.clone(),
                k: self.k,
                lookahead_rounds: self.lookahead_rounds,
                steps_planned,
                val_gain: gain,
            },
        }
    }

    fn collect_status(&self, want: BranchStatus) -> Vec<usize> {
        (0..self.k)
            .filter(|&b| self.status[b] == want && self.cur_obs[b].is_some())
            .collect()
    }

    fn update_progress(&mut self, turn: usize, step: usize) {
        let playing = self.active_indices.len() as f32;
        let total = self.k.max(1) as f32;
        let s = step as f32;
        let through = total - playing + playing * s / (s + 12.0);
        let p = (turn as f32 + through / total) / (self.rollout_turns.max(1) as f32);
        self.progress = self.progress.max(p.clamp(0.0, 0.99));
    }
}

/// Persistent per-seat turn planner: caches winning turn plans across decisions and detects
/// mid-turn Fog-of-War surprises to trigger immediate re-planning.
pub struct SeatPlanner {
    cfg: SearchConfig,
    seed: u64,
    turn_key: Option<(u8, u32)>,
    planned: VecDeque<(ActionSig, usize)>,
    seen_units: Vec<bool>,
    seen_blds: Vec<bool>,
    replans_this_turn: i32,
    replan_seq: u64,
}

/// Outcome of asking `SeatPlanner` for the next action on a decision.
pub enum PlanStep {
    /// Cached planned action is still valid — execute immediately without neural eval.
    Immediate(usize),
    /// A new search session must be run (Desktop thread or Web async WebGPU).
    StartSearch(TurnSearchSession),
}

impl SeatPlanner {
    pub fn new(cfg: SearchConfig, seed: u64) -> Self {
        Self {
            cfg,
            seed,
            turn_key: None,
            planned: VecDeque::new(),
            seen_units: Vec::new(),
            seen_blds: Vec::new(),
            replans_this_turn: 0,
            replan_seq: 0,
        }
    }

    pub fn config(&self) -> SearchConfig {
        self.cfg
    }

    /// Either pops the next valid cached action or builds a fresh `TurnSearchSession`.
    pub fn prepare(
        &mut self,
        state: &GameState,
        data: &GameData,
        seat: &mut PolicySeat,
        decision: &Decision,
    ) -> Result<PlanStep, String> {
        let seat_id = seat.seat().0;
        let key = (seat_id, state.round_number);
        let new_turn = self.turn_key != Some(key);
        let obs = EvalObs::from_planes(
            &decision.planes,
            &decision.action_ints,
            &decision.action_floats,
            decision.num_actions,
        );
        let (cur_live_units, cur_vis_blds, cur_known_blds) = extract_enemy_visibility(&obs);

        if new_turn {
            self.turn_key = Some(key);
            self.planned.clear();
            self.seen_units = cur_live_units;
            self.seen_blds = cur_known_blds;
            self.replans_this_turn = 0;
        } else {
            let surprise = has_fog_surprise(
                &self.seen_units,
                &self.seen_blds,
                &cur_live_units,
                &cur_vis_blds,
            );
            // Union newly observed enemy entities into this turn's baseline
            for (dst, &v) in self.seen_units.iter_mut().zip(&cur_live_units) {
                *dst |= v;
            }
            for (dst, &v) in self.seen_blds.iter_mut().zip(&cur_known_blds) {
                *dst |= v;
            }
            if surprise && self.can_replan() {
                self.planned.clear();
                self.replans_this_turn += 1;
                return self.start_session(state, data, seat, obs, "fog_surprise");
            }
            if let Some((sig, hint)) = self.planned.pop_front() {
                if let Some(idx) = match_action_signature(&obs.action_ints, sig, Some(hint)) {
                    return Ok(PlanStep::Immediate(idx));
                }
                self.planned.clear();
                if self.can_replan() {
                    self.replans_this_turn += 1;
                    return self.start_session(state, data, seat, obs, "plan_invalidated");
                }
            }
        }

        let reason = if new_turn {
            "turn_start"
        } else {
            "plan_exhausted"
        };
        self.start_session(state, data, seat, obs, reason)
    }

    /// Stores a completed search plan and returns the first action index to play now.
    pub fn commit_plan(&mut self, decision: &Decision, plan: Vec<(ActionSig, usize)>) -> usize {
        self.planned.clear();
        let mut it = plan.into_iter();
        let first = it.next();
        for step in it {
            self.planned.push_back(step);
        }
        if let Some((sig, hint)) = first {
            if let Some(idx) = match_action_signature(&decision.action_ints, sig, Some(hint)) {
                return idx;
            }
            return hint.min(decision.num_actions.saturating_sub(1));
        }
        0
    }

    fn can_replan(&self) -> bool {
        self.cfg.max_replans_per_turn < 0 || self.replans_this_turn < self.cfg.max_replans_per_turn
    }

    fn start_session(
        &mut self,
        state: &GameState,
        data: &GameData,
        seat: &mut PolicySeat,
        obs: EvalObs,
        reason: &str,
    ) -> Result<PlanStep, String> {
        self.replan_seq += 1;
        let ss = if self.cfg.search_k > 1 {
            Some(seat.export_search_state(state, data))
        } else {
            None
        };
        let session_seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(u64::from(state.round_number) << 16)
            .wrapping_add(self.replan_seq);
        let sess = TurnSearchSession::start(
            seat.seat().0,
            state.config.fog_of_war,
            reason.to_string(),
            obs,
            ss.as_deref(),
            self.cfg,
            session_seed,
        )?;
        Ok(PlanStep::StartSearch(sess))
    }
}

pub fn action_signature(action_ints: &[i16], idx: usize) -> ActionSig {
    let base = idx * ACTION_INTS;
    [
        action_ints[base],
        action_ints[base + 1],
        action_ints[base + 2],
        action_ints[base + 3],
        action_ints[base + 4],
        action_ints[base + 5],
    ]
}

pub fn match_action_signature(
    action_ints: &[i16],
    sig: ActionSig,
    idx_hint: Option<usize>,
) -> Option<usize> {
    let n = action_ints.len() / ACTION_INTS;
    if n == 0 {
        return None;
    }
    if let Some(h) = idx_hint
        && h < n
        && action_signature(action_ints, h) == sig
    {
        return Some(h);
    }
    (0..n).find(|&i| action_signature(action_ints, i) == sig)
}

fn extract_enemy_visibility(obs: &EvalObs) -> (Vec<bool>, Vec<bool>, Vec<bool>) {
    let hw = obs.height * obs.width;
    let n_planes = obs.num.len() / hw.max(1);
    if n_planes < 38 || hw == 0 {
        return (vec![false; hw], vec![false; hw], vec![false; hw]);
    }
    let vis = &obs.num[V2_NUM_VISIBLE * hw..(V2_NUM_VISIBLE + 1) * hw];
    let eu = &obs.num[V2_NUM_UNIT_ENEMY * hw..(V2_NUM_UNIT_ENEMY + 1) * hw];
    let rem = &obs.num[V2_NUM_UNIT_REMEMBERED * hw..(V2_NUM_UNIT_REMEMBERED + 1) * hw];
    let eb = &obs.num[V2_NUM_BUILDING_ENEMY * hw..(V2_NUM_BUILDING_ENEMY + 1) * hw];
    let mut live_u = vec![false; hw];
    let mut vis_b = vec![false; hw];
    let mut known_b = vec![false; hw];
    for t in 0..hw {
        let v = vis[t] > 0;
        live_u[t] = v && eu[t] > 0 && rem[t] == 0;
        known_b[t] = eb[t] > 0;
        vis_b[t] = v && known_b[t];
    }
    (live_u, vis_b, known_b)
}

fn has_fog_surprise(
    prev_u: &[bool],
    prev_b: &[bool],
    cur_live_u: &[bool],
    cur_vis_b: &[bool],
) -> bool {
    if prev_u.len() != cur_live_u.len() || prev_b.len() != cur_vis_b.len() {
        return false;
    }
    for i in 0..cur_live_u.len() {
        if (cur_live_u[i] && !prev_u[i]) || (cur_vis_b[i] && !prev_b[i]) {
            return true;
        }
    }
    false
}

fn make_cand_modes(
    k: usize,
    temp: f32,
    diverse_macro: bool,
    root_explore: usize,
) -> Vec<(CandKind, f32)> {
    let n_exp = if k >= 3 {
        root_explore.min(k.saturating_sub(2))
    } else {
        0
    };
    let mid_end = k - n_exp;
    let half = ((mid_end.saturating_sub(1)) / 2).max(1);
    let mut modes = Vec::with_capacity(k);
    for c in 0..k {
        if c == 0 {
            modes.push((CandKind::Greedy, 1.0));
        } else if c >= mid_end {
            let exp_idx = c - mid_end;
            let kind = if exp_idx.is_multiple_of(2) {
                CandKind::ExploreInfra
            } else {
                CandKind::ExploreMacro
            };
            modes.push((kind, temp));
        } else if diverse_macro && c > half {
            modes.push((CandKind::Diverse, temp * 1.15));
        } else {
            modes.push((CandKind::Sample, temp));
        }
    }
    modes
}

fn terminal_score(ended: Option<&Outcome>, me: u8) -> f32 {
    match ended {
        None => 0.0,
        Some(o) => match o.winner {
            None => -0.90,
            Some(w) if w == me => 2.0,
            Some(_) => -2.0,
        },
    }
}

fn argmax(logits: &[f32]) -> usize {
    logits
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(i, _)| i)
}

fn sample_softmax(logits: &[f32], temp: f32, rng: &mut PrngState) -> usize {
    if logits.len() <= 1 {
        return 0;
    }
    let inv_t = 1.0 / temp.max(1e-3);
    let max_v = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    if !max_v.is_finite() {
        return argmax(logits);
    }
    let mut probs = Vec::with_capacity(logits.len());
    let mut sum = 0.0f64;
    for &l in logits {
        let p = f64::from(((l - max_v) * inv_t).clamp(-60.0, 0.0).exp());
        probs.push(p);
        sum += p;
    }
    if !sum.is_finite() || sum <= 0.0 {
        return argmax(logits);
    }
    let u = (rng.next_u64() as f64 / (u64::MAX as f64 + 1.0)) * sum;
    let mut acc = 0.0f64;
    for (i, &p) in probs.iter().enumerate() {
        acc += p;
        if u <= acc {
            return i;
        }
    }
    logits.len() - 1
}

fn pick_action(
    obs: &EvalObs,
    logits: &[f32],
    kind: CandKind,
    temp: f32,
    rng: &mut PrngState,
) -> (usize, bool) {
    let n = obs.num_actions.min(logits.len());
    if n <= 1 || kind == CandKind::Greedy {
        return (argmax(&logits[..n]), false);
    }
    let row = &logits[..n];
    match kind {
        CandKind::Greedy => (argmax(row), false),
        CandKind::Sample => (sample_softmax(row, temp, rng), false),
        CandKind::Diverse => {
            let mut r = row.to_vec();
            let mut m_sum = 0.0f32;
            let mut m_cnt = 0usize;
            for a in 0..n {
                let t = obs.action_ints[a * ACTION_INTS];
                if MACRO_TYPES.contains(&t) {
                    m_sum += r[a];
                    m_cnt += 1;
                }
            }
            if m_cnt > 0 {
                let mean = m_sum / (m_cnt as f32);
                for a in 0..n {
                    let t = obs.action_ints[a * ACTION_INTS];
                    if MACRO_TYPES.contains(&t) {
                        r[a] = mean + (r[a] - mean) / 1.6 + 0.6;
                    }
                }
            }
            (sample_softmax(&r, temp, rng), false)
        }
        CandKind::ExploreInfra | CandKind::ExploreMacro => {
            let allowed: &[i16] = if kind == CandKind::ExploreInfra {
                &EXPLORE_INFRA_TYPES
            } else {
                &MACRO_TYPES
            };
            let mut by_type: BTreeMap<i16, BTreeMap<i16, Vec<usize>>> = BTreeMap::new();
            for a in 0..n {
                let t = obs.action_ints[a * ACTION_INTS];
                if allowed.contains(&t) {
                    let it = obs.action_ints[a * ACTION_INTS + 1];
                    by_type.entry(t).or_default().entry(it).or_default().push(a);
                }
            }
            if !by_type.is_empty() {
                let types: Vec<i16> = by_type.keys().copied().collect();
                let chosen_t = types[rng.pick_one(types.len() as u32) as usize];
                let items_map = &by_type[&chosen_t];
                let items: Vec<i16> = items_map.keys().copied().collect();
                // Prefer low-prior legal items (p_item < 0.05) to revive under-explored choices
                let max_l = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                let exps: Vec<f32> = row.iter().map(|&v| (v - max_l).clamp(-60.0, 0.0).exp()).collect();
                let z_sum: f32 = exps.iter().sum::<f32>().max(1e-30);
                let low_items: Vec<i16> = if items.len() > 1 {
                    items
                        .iter()
                        .copied()
                        .filter(|it| {
                            let p: f32 = items_map[it].iter().map(|&a| exps[a]).sum::<f32>() / z_sum;
                            p < 0.05
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let pool = if low_items.is_empty() {
                    &items
                } else {
                    &low_items
                };
                let chosen_it = pool[rng.pick_one(pool.len() as u32) as usize];
                let cands = &items_map[&chosen_it];
                let best_a = *cands
                    .iter()
                    .max_by(|&&a, &&b| row[a].total_cmp(&row[b]))
                    .unwrap();
                return (best_a, true);
            }
            (sample_softmax(row, temp, rng), false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::Extras;
    use crate::policy_v5::PolicyV5Model;
    use crate::seat::SeatSettings;
    use aok_engine::data::{Age, CivId, ExperimentFlags, GameData};
    use aok_engine::mutation::setup_match;
    use aok_engine::state::{AiPersonality, Difficulty, PlayerId, VictoryCondition};
    use aok_sim::{MapChoice, MatchOptions, MatchSpec, Seat, load_map, match_config};
    use std::path::Path;
    use std::time::Instant;

    fn run_turn_planner_smoke(k: usize, rounds: usize, fog: bool) -> (usize, f32, f32) {
        let model_path = Path::new("../Assets/rl_models/archipelago_v5.v5bin");
        let bytes = std::fs::read(model_path).expect("v5bin exists");
        let net = PolicyV5Model::from_bytes(&bytes).expect("load v5bin");
        let data = GameData::load(ExperimentFlags::default()).unwrap();
        let spec = MatchSpec {
            seed: 42,
            map: MapChoice::Named("archipelago_small".into()),
            seats: vec![
                Seat {
                    civ: CivId::Franks,
                    personality: AiPersonality::Ave,
                    difficulty: Difficulty::Hard,
                    cheats: (0, 0),
                },
                Seat {
                    civ: CivId::Franks,
                    personality: AiPersonality::Ave,
                    difficulty: Difficulty::Hard,
                    cheats: (0, 0),
                },
            ],
            max_rounds: 100,
            starting_age: Age::Dark,
            victory: VictoryCondition::Conquest,
            trace: false,
            options: MatchOptions::default(),
        };
        let map = load_map(&spec, "../Maps", &data).expect("load archipelago_small");
        let mut cfg = match_config(&spec, &map);
        cfg.fog_of_war = fog;
        cfg.blackmap = fog;
        cfg.heroes_enabled = false;
        cfg.civ_specials = false;
        let (state, _) = setup_match(cfg, &map, &data).unwrap();

        let mut seat = PolicySeat::new(
            PlayerId(0),
            SeatSettings {
                obs_version: 2,
                obs_size: 32,
                max_rounds: 100,
                max_commands_per_turn: 200,
                extras: Extras {
                    score_globals: true,
                    mode_globals: true,
                    option_globals: true,
                },
            },
            42,
        );
        let dec = seat.decide(&state, &data).expect("first decision");
        let scfg = SearchConfig {
            search_k: k,
            root_explore: 4.min(k.saturating_sub(2)),
            lookahead_rounds: rounds,
            lookahead_rounds_fog: rounds,
            env_threads: 4,
            ..SearchConfig::default()
        };
        let mut planner = SeatPlanner::new(scfg, 42);
        let t0 = Instant::now();
        let PlanStep::StartSearch(mut sess) =
            planner.prepare(&state, &data, &mut seat, &dec).unwrap()
        else {
            panic!("expected search start on turn 1");
        };
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
        let mut batches = 0usize;
        let mut last_prog = 0.0f32;
        let (plan, report) = loop {
            let batch = sess.pending_batch();
            assert!(!batch.is_empty());
            let p = sess.progress();
            assert!(p >= last_prog - 1e-6, "progress regressed {last_prog} -> {p}");
            last_prog = p;
            batches += 1;
            let evals = net.eval_batch(&batch, threads);
            match sess.apply_eval(&evals).unwrap() {
                SearchPoll::NeedEval => continue,
                SearchPoll::Ready { plan, report } => break (plan, report),
            }
        };
        assert!(!plan.is_empty(), "plan must contain at least one step");
        let dt = t0.elapsed().as_secs_f32();
        (batches, dt, report.val_gain)
    }

    #[test]
    fn search_state_machine_smoke_k4() {
        if !Path::new("../Assets/rl_models/archipelago_v5.v5bin").exists() {
            return;
        }
        let (batches, dt, _gain) = run_turn_planner_smoke(4, 2, false);
        assert!(batches >= 2);
        assert!(dt < 60.0);
        // Also verify Fog ON smoke test
        let (batches_f, _dt_f, _gf) = run_turn_planner_smoke(4, 1, true);
        assert!(batches_f >= 2);
    }

    #[test]
    #[ignore]
    fn bench_policy_v5_k24() {
        let (batches, dt, gain) = run_turn_planner_smoke(24, 10, false);
        println!(
            "BENCH pure-Rust K=24 depth=10 turn: {batches} eval batches in {dt:.2}s (val_gain={gain:+.4})"
        );
    }
}
