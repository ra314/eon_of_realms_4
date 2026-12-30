"""Play-Time Turn-Level Search (aok-rl/PLAN-superhuman.md Phase 3).

At the start of an agent's turn, forks the live environment in memory (`VecEnv.fork_for_search`)
into K candidate branches (1 greedy + K-1 sampled / macro-diverse full turns), plays the
opponent's reply turn fairly with our own policy, evaluates every resulting board in one batched
GPU pass of the critic (or policy value head), and executes the highest-value turn's action
sequence.

Under Fog of War (`fog_honest=True`, default):
- Forks clone strictly sanitized belief states (`critic_full = False`, hidden enemy entities,
  resources, techs, pending research, wonder timers, and enemy visibility stripped; PRNG reseeded).
- Planned steps are stored as canonical `action_ints` signatures rather than brittle raw indices.
- Mid-turn fog surprises (newly revealed live enemy units or enemy buildings) or invalidated
  planned signatures immediately trigger re-planning from the updated real belief state, capped
  by `max_replans_per_turn`.
"""
from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from typing import Any, Callable

import numpy as np
import torch

from . import model as M
from .memory import TurnMemory, TurnMemoryBank, extract_turn_summary

END_TURN = 20
# Productive macro action types eligible for gentle root exploration in diverse candidates:
# BuildBuilding=5, TrainUnit=9, StartResearch=12, BeginAgeAdvance=15
MACRO_TYPES = (5, 9, 12, 15)
# Infrastructure/tech/age types for prior-free AlphaZero root exploration (revives collapsed ~0% priors)
EXPLORE_INFRA_TYPES = (5, 12, 15)
EXPLORE_MACRO_TYPES = (5, 9, 12, 15)

# Exact observation plane indices from aok-rl/src/encode.rs for mid-turn fog surprise detection.
# Version 2 (NUM_PLANES_V2, 38 planes; CAT_PLANES_V2, 4 planes):
_V2_NUM_VISIBLE = 1
_V2_NUM_UNIT_ENEMY = 9        # n2::UNIT_OWNER (7) + ENEMY (3) - 1
_V2_NUM_UNIT_REMEMBERED = 24  # n2::UNIT_REMEMBERED
_V2_NUM_BUILDING_ENEMY = 28   # n2::BUILDING_OWNER (26) + ENEMY (3) - 1
# Version 1 (NUM_PLANES, 22 planes; CAT_PLANES, 6 planes):
_V1_NUM_VISIBLE = 1
_V1_CAT_UNIT_OWNER = 2        # ENEMY == 3
_V1_CAT_BUILDING_OWNER = 4    # ENEMY == 3
_OWNER_ENEMY = 3

ActionSig = tuple[int, int, int, int, int, int]
PlannedStep = tuple[ActionSig, int]


def action_signature(action_ints: np.ndarray, idx: int) -> ActionSig:
    """Canonical 6-int signature `(type, item, ax, ay, tx, ty)` for action row `idx`."""
    row = action_ints[idx]
    return (int(row[0]), int(row[1]), int(row[2]), int(row[3]), int(row[4]), int(row[5]))


def match_action_signature(
    action_ints: np.ndarray,
    sig: ActionSig,
    idx_hint: int | None = None,
) -> int | None:
    """Look up canonical action signature `sig` in `action_ints`, checking `idx_hint` first."""
    n = len(action_ints)
    if n == 0:
        return None
    if idx_hint is not None and 0 <= idx_hint < n:
        row = action_ints[idx_hint]
        if (
            int(row[0]) == sig[0]
            and int(row[1]) == sig[1]
            and int(row[2]) == sig[2]
            and int(row[3]) == sig[3]
            and int(row[4]) == sig[4]
            and int(row[5]) == sig[5]
        ):
            return idx_hint
    sig_arr = np.asarray(sig, dtype=action_ints.dtype)
    matches = np.flatnonzero(np.all(action_ints == sig_arr, axis=1))
    return int(matches[0]) if len(matches) > 0 else None


def extract_enemy_visibility(obs: dict[str, Any]) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Return `(live_enemy_units, visible_enemy_buildings, known_enemy_buildings)` bool `[H, W]`
    masks for mid-turn fog surprise detection (exact channel layout from `aok-rl/src/encode.rs`)."""
    num = obs["num"]
    if num.shape[0] >= 38:
        vis = num[_V2_NUM_VISIBLE] > 0
        live_units = vis & (num[_V2_NUM_UNIT_ENEMY] > 0) & (num[_V2_NUM_UNIT_REMEMBERED] == 0)
        known_blds = num[_V2_NUM_BUILDING_ENEMY] > 0
        vis_blds = vis & known_blds
        return live_units, vis_blds, known_blds
    cat = obs["cat"]
    vis = num[_V1_NUM_VISIBLE] > 0
    live_units = vis & (cat[_V1_CAT_UNIT_OWNER] == _OWNER_ENEMY)
    known_blds = cat[_V1_CAT_BUILDING_OWNER] == _OWNER_ENEMY
    vis_blds = vis & known_blds
    return live_units, vis_blds, known_blds


def has_fog_surprise(
    prev_seen: tuple[np.ndarray, np.ndarray] | None,
    cur_vis: tuple[np.ndarray, np.ndarray, np.ndarray],
) -> bool:
    """True if `cur_vis` reveals any live enemy unit or previously unknown enemy building that
    was not already seen earlier in this turn (`prev_seen = (seen_live_units, seen_known_blds)`)."""
    if prev_seen is None:
        return False
    prev_units, prev_blds = prev_seen
    cur_live_units, cur_vis_blds, _ = cur_vis
    if prev_units.shape != cur_live_units.shape:
        return False
    if bool(np.any(cur_live_units & ~prev_units)):
        return True
    if bool(np.any(cur_vis_blds & ~prev_blds)):
        return True
    return False


def _obs_turn_key(obs: dict[str, Any]) -> tuple[int, int]:
    """Identify `(seat, round_number)` from an observation (`globals[9] == round / 100.0`)."""
    seat = int(obs.get("seat", 0))
    g = obs["globals"]
    rnd = int(round(float(g[9]) * 100.0)) if len(g) > 9 else 0
    return (seat, rnd)


def _make_cand_modes(
    k: int,
    temp: float,
    diverse_macro: bool,
    root_explore: int,
    counterfactual: bool = False,
) -> list[tuple[str, float]]:
    """Assign candidate rollout modes across `K` search branches.

    - `c = 0`: pure greedy baseline
    - last `n_exp` branches (up to `root_explore`): prior-free uniform item probe over
      Build/Research/AgeAdvance (and TrainUnit on alternating probe branches), followed by
      greedy completion for the rest of the turn — exact counterfactual A/B test of under-explored
      buildings/techs/units regardless of collapsed policy priors.
    - remaining middle branches:
      * standard (`counterfactual=False`): split between standard policy sampling and macro-diverse sampling.
      * distillation (`counterfactual=True`): `"sample_once"` (samples at `temp` until 1 non-greedy
        deviation occurs, then completes the rest of the turn greedily) + clean greedy-until-macro
        `explore_*_clean` probes so winning turns contain ZERO trailing `temp=1.0` jitter.
    """
    n_exp = min(max(int(root_explore), 0), max(0, k - 2)) if k >= 3 else 0
    mid_end = k - n_exp
    half = max(1, (mid_end - 1) // 2)
    modes: list[tuple[str, float]] = []
    for c in range(k):
        if c == 0:
            modes.append(("greedy", 1.0))
        elif c >= mid_end:
            exp_idx = c - mid_end
            if counterfactual:
                modes.append(("explore_infra_clean" if exp_idx % 2 == 0 else "explore_macro_clean", 1.0))
            else:
                modes.append(("explore_infra" if exp_idx % 2 == 0 else "explore_macro", temp))
        elif counterfactual:
            modes.append(("sample_once", temp))
        elif diverse_macro and c > half:
            modes.append(("diverse", temp * 1.15))
        else:
            modes.append(("sample", temp))
    return modes


def _select_best_candidate(cand_scores: list[float], select_temp: float = 0.0) -> int:
    if select_temp <= 0.0 or len(cand_scores) <= 1:
        return int(np.argmax(cand_scores))
    arr = np.asarray(cand_scores, dtype=np.float64)
    z = (arr - arr.max()) / max(select_temp, 1e-6)
    p = np.exp(np.clip(z, -60.0, 0.0))
    s = p.sum()
    if not np.isfinite(s) or s <= 0.0:
        return int(np.argmax(cand_scores))
    p /= s
    return int(np.random.choice(len(cand_scores), p=p))


def _needs_mem(net, critic=None) -> bool:
    return int(getattr(net, "mem_len", 0)) > 0 or int(getattr(critic, "mem_len", 0)) > 0


def _cobs(o: dict[str, Any]) -> dict[str, Any]:
    if "full_cat" in o:
        out = {
            "cat": o["full_cat"], "num": o["full_num"], "globals": o["full_globals"],
            "action_ints": o["action_ints"], "action_floats": o["action_floats"],
        }
        if "mem_hist" in o:
            out["mem_hist"] = o["mem_hist"]
            out["mem_len"] = o.get("mem_len", 0)
        return out
    return o


def _obs_hw(o: dict[str, Any]) -> tuple[int, int]:
    sh = o["cat"].shape
    return (int(sh[-2]), int(sh[-1]))


def _group_by_hw(obs_list: list[dict[str, Any]]) -> list[list[int]]:
    groups: dict[tuple[int, int], list[int]] = {}
    for j, o in enumerate(obs_list):
        groups.setdefault(_obs_hw(o), []).append(j)
    return list(groups.values())


@torch.no_grad()
def _eval_values(
    net,
    critic,
    obs_list: list[dict[str, Any]],
    device: torch.device,
    fog_value_source: str = "critic",
    chunk: int = 128,
) -> list[float]:
    """Batched exact-HW-grouped value scoring across `obs_list`.

    - When an observation has `"full_cat"` (Clear Fog / `critic_full=True`), scores `_cobs(o)`
      with `critic` (falling back to `net` if `critic is None`).
    - When an observation has no `"full_cat"` (Fog-On honest belief state, `critic_full=False`),
      selects value network according to `fog_value_source`:
      - `"critic"` (default): `critic.state_value` on the fog-filtered belief observation `o`
        (falls back to `net` if `critic is None`).
      - `"policy"`: `net.state_value` on the fog-filtered belief observation `o`.
      - `"blend"`: `0.5 * critic.state_value + 0.5 * net.state_value` on `o`.
    """
    n = len(obs_list)
    if n == 0:
        return []
    out = [0.0] * n
    full_pos = [p for p, o in enumerate(obs_list) if "full_cat" in o]
    belief_pos = [p for p, o in enumerate(obs_list) if "full_cat" not in o]

    def _run_model(model, positions: list[int], use_cobs: bool) -> list[float]:
        sub_obs = [_cobs(obs_list[p]) if use_cobs else obs_list[p] for p in positions]
        vals = [0.0] * len(positions)
        for g_pos in _group_by_hw(sub_obs):
            for s in range(0, len(g_pos), chunk):
                slice_pos = g_pos[s:s + chunk]
                cb = M.collate([sub_obs[i] for i in slice_pos], device)
                with M.autocast(device):
                    v = model.state_value(cb)
                for i, val in zip(slice_pos, v.float().cpu().numpy()):
                    vals[i] = float(val)
        return vals

    if full_pos:
        scorer = critic if critic is not None else net
        for p, val in zip(full_pos, _run_model(scorer, full_pos, use_cobs=True)):
            out[p] = val

    if belief_pos:
        if fog_value_source == "policy" or critic is None:
            for p, val in zip(belief_pos, _run_model(net, belief_pos, use_cobs=False)):
                out[p] = val
        elif fog_value_source == "blend":
            vc = _run_model(critic, belief_pos, use_cobs=False)
            vp = _run_model(net, belief_pos, use_cobs=False)
            for p, a, b in zip(belief_pos, vc, vp):
                out[p] = 0.5 * (a + b)
        else:
            for p, val in zip(belief_pos, _run_model(critic, belief_pos, use_cobs=False)):
                out[p] = val

    return out


@torch.no_grad()
def _pick_actions(
    net,
    obs_list: list[dict[str, Any]],
    modes: list[tuple[str, float]],
    device: torch.device,
    macro_temp: float = 1.6,
    macro_boost: float = 0.6,
    low_prior_thr: float = 0.05,
) -> tuple[list[int], list[bool]]:
    """Batched policy forward returning `(action_indices, probed_flags)` according to `modes`.

    Groups observations by exact board `(H, W)` before calling `net` so PolicyV3 bilinear
    upsampling never mixes padded dimensions across maps.

    Each mode is `(kind, temp)` where kind in `{"greedy", "sample", "diverse", "explore_infra", "explore_macro"}`.
    - In `"diverse"` mode, Build/Train/Research/AgeAdvance logits get flatter temperature + small boost.
    - In `"explore_infra"` / `"explore_macro"` mode, samples uniformly over legal macro types, then
      uniformly over distinct legal items with raw policy prior `< low_prior_thr` (falling back to
      all legal items if none qualify), picks the highest-policy-logit placement/actor for that
      item, and flags `probed=True` so the caller switches that branch to `"greedy"` for the rest
      of the turn.
    """
    n_obs = len(obs_list)
    out: list[int] = [0] * n_obs
    probed: list[bool] = [False] * n_obs
    for g_idx in _group_by_hw(obs_list):
        b = M.collate([obs_list[j] for j in g_idx], device)
        with M.autocast(device):
            logits, _ = net(b)
        logits = logits.float()
        for local_i, i in enumerate(g_idx):
            kind, temp = modes[i]
            n_act = len(obs_list[i]["action_ints"])
            row = logits[local_i, :n_act]
            if kind == "greedy" or n_act <= 1:
                out[i] = int(row.argmax().item())
                probed[i] = False
                continue
            if kind in ("explore_infra", "explore_macro", "explore_infra_clean", "explore_macro_clean"):
                ai = obs_list[i]["action_ints"]
                types = ai[:, 0]
                items = ai[:, 1]
                is_infra = kind in ("explore_infra", "explore_infra_clean")
                is_clean = kind.endswith("_clean")
                allowed = EXPLORE_INFRA_TYPES if is_infra else EXPLORE_MACRO_TYPES
                idxs = np.flatnonzero(np.isin(types, allowed))
                if len(idxs) > 0:
                    by_type: dict[int, dict[int, list[int]]] = {}
                    for a_i in idxs:
                        t_i, it_i = int(types[a_i]), int(items[a_i])
                        by_type.setdefault(t_i, {}).setdefault(it_i, []).append(int(a_i))
                    # Two-level uniform: pick legal macro type uniformly, then low-prior legal item
                    # (p_item < low_prior_thr, fallback to all legal items) so probes focus on
                    # under-explored buildings/units/techs rather than re-probing Farm/Mine/Villager.
                    legal_types = list(by_type.keys())
                    chosen_type = legal_types[int(np.random.randint(len(legal_types)))]
                    items_map = by_type[chosen_type]
                    legal_items = list(items_map.keys())
                    if low_prior_thr > 0.0 and len(legal_items) > 1:
                        raw_p = torch.softmax(row, dim=-1).cpu().numpy()
                        low_items = [
                            it for it in legal_items
                            if float(raw_p[items_map[it]].sum()) < low_prior_thr
                        ]
                        pool_items = low_items if low_items else legal_items
                    else:
                        pool_items = legal_items
                    chosen_item = pool_items[int(np.random.randint(len(pool_items)))]
                    cands = items_map[chosen_item]
                    if len(cands) == 1:
                        best_a = cands[0]
                    else:
                        best_a = cands[int(row[cands].argmax().item())]
                    out[i] = best_a
                    probed[i] = True
                    continue
                if is_clean:
                    out[i] = int(row.argmax().item())
                    probed[i] = False
                    continue
                # No allowed macro action legal yet on this step; sample normally so villager moves can unlock builds
                probs = torch.softmax(row / max(temp, 1e-3), dim=-1)
                if not torch.isfinite(probs).all() or probs.sum() <= 0:
                    out[i] = int(row.argmax().item())
                else:
                    out[i] = int(torch.multinomial(probs, 1).item())
                probed[i] = False
                continue
            if kind == "sample_once":
                greedy_a = int(row.argmax().item())
                probs = torch.softmax(row / max(temp, 1e-3), dim=-1)
                if not torch.isfinite(probs).all() or probs.sum() <= 0:
                    a = greedy_a
                else:
                    a = int(torch.multinomial(probs, 1).item())
                out[i] = a
                probed[i] = (a != greedy_a)
                continue
            if kind == "diverse":
                types = obs_list[i]["action_ints"][:, 0]
                r = row.clone()
                # Boost & flatten macro choices (Build/Train/Research/Age) so rare items get tried
                mask = np.isin(types, MACRO_TYPES)
                if mask.any():
                    m_t = torch.from_numpy(mask).to(device)
                    # Flatten within-macro logits toward mean + small boost
                    m_vals = r[m_t]
                    m_mean = m_vals.mean()
                    r[m_t] = m_mean + (m_vals - m_mean) / macro_temp + macro_boost
                probs = torch.softmax(r / max(temp, 1e-3), dim=-1)
            else:
                probs = torch.softmax(row / max(temp, 1e-3), dim=-1)
            if not torch.isfinite(probs).all() or probs.sum() <= 0:
                out[i] = int(row.argmax().item())
            else:
                out[i] = int(torch.multinomial(probs, 1).item())
            probed[i] = False
    return out, probed


def _terminal_score(ended: dict[str, Any] | None, me: int) -> float:
    if ended is None:
        return 0.0
    w = ended.get("winner")
    if w is None:
        return -0.90
    return 2.0 if int(w) == me else -2.0


@torch.no_grad()
def _run_search_branches(
    fork_groups: list[tuple[Any, int, int]],
    me_per: list[int],
    cur_obs: list[dict[str, Any] | None],
    cand_modes: list[tuple[str, float]],
    net,
    critic,
    device: torch.device,
    reply_turns: int = 1,
    lookahead_rounds: int = 1,
    max_turn_steps: int = 64,
    fog_value_source: str = "critic",
    chunk: int = 128,
    branch_memories: list[TurnMemory] | None = None,
    step_pool: ThreadPoolExecutor | None = None,
    progress: Callable[[float], None] | None = None,
) -> tuple[list[list[PlannedStep]], list[float]]:
    """Shared batched search rollout across forked search `VecEnv` groups.

    Returns `(planned_steps_per_branch, scores_per_branch)` where each planned step is a
    `(canonical_action_sig, raw_action_idx)` pair. `progress` is told how much of the rollout
    is done, 0 to 1 and never less than before.
    """
    total = len(me_per)
    # Turns each branch plays: ours and the replies, in every round.
    rollout_turns = 1 + reply_turns + (max(int(lookahead_rounds), 1) - 1) * (2 if reply_turns > 0 else 1)

    def _report(turn: int, step: int, playing: int) -> None:
        """`playing` branches are at `step` of the rollout's `turn`; the rest are through it. A
        turn's length is not known ahead, so its own share closes in on the whole."""
        if progress is not None:
            through = total - playing + playing * step / (step + 12.0)
            progress((turn + through / total) / rollout_turns)

    status = ["ours"] * total
    seqs: list[list[PlannedStep]] = [[] for _ in range(total)]
    scores = [0.0] * total
    eval_sign = [1.0] * total  # +1 if eval_obs is from `me`'s perspective, -1 if opponent's

    def _attach_mem(obs_d: dict[str, Any], mem: TurnMemory) -> dict[str, Any]:
        out = dict(obs_d)
        out["mem_hist"] = mem.snapshot_hist()
        out["mem_len"] = mem.length
        return out

    if branch_memories is not None:
        cur_obs = [
            None if cur_obs[b] is None else _attach_mem(cur_obs[b], branch_memories[b])
            for b in range(total)
        ]

    # Phase A: roll out our candidate turns until EndTurn (or match end)
    for step in range(max_turn_steps):
        active = [b for b in range(total) if status[b] == "ours"]
        if not active:
            break
        _report(0, step, len(active))
        acts: list[int] = []
        probed: list[bool] = []
        for s in range(0, len(active), chunk):
            sub = active[s:s + chunk]
            a_sub, p_sub = _pick_actions(
                net,
                [cur_obs[b] for b in sub],
                [cand_modes[b] for b in sub],
                device,
            )
            acts.extend(a_sub)
            probed.extend(p_sub)
        act_by_b = dict(zip(active, acts))
        prev_our_obs = {b: cur_obs[b] for b in active}
        for b, a, did_probe in zip(active, acts, probed):
            sig = action_signature(cur_obs[b]["action_ints"], a)
            seqs[b].append((sig, a))
            if did_probe:
                cand_modes[b] = ("greedy", 1.0)
        def _step_groups(act_map: dict[int, int]):
            jobs = []
            for senv, off, sz in fork_groups:
                sub_acts = [act_map.get(off + r) for r in range(sz)]
                if any(x is not None for x in sub_acts):
                    jobs.append((senv, off, sub_acts))
            if not jobs:
                return []
            if step_pool is not None and len(jobs) > 1:
                futs = [step_pool.submit(se.step_active, sa) for se, _, sa in jobs]
                return [(off, sa, fut.result()) for (_, off, sa), fut in zip(jobs, futs)]
            return [(off, sa, se.step_active(sa)) for se, off, sa in jobs]

        for off, sub_acts, res_list in _step_groups(act_by_b):
            for r, res in enumerate(res_list):
                b = off + r
                if sub_acts[r] is None:
                    continue
                if res is None:
                    status[b] = "term"
                elif res.get("done") or res.get("ended") is not None:
                    status[b] = "term"
                    scores[b] = _terminal_score(res.get("ended"), me_per[b])
                    cur_obs[b] = None
                elif int(res["seat"]) != me_per[b]:
                    if branch_memories is not None and prev_our_obs.get(b) is not None:
                        branch_memories[b].push_summary(extract_turn_summary(prev_our_obs[b]))
                    cur_obs[b] = res
                    if reply_turns > 0:
                        status[b] = "reply"
                    else:
                        status[b] = "eval"
                        eval_sign[b] = -1.0
                else:
                    cur_obs[b] = _attach_mem(res, branch_memories[b]) if branch_memories is not None else res

    # Any branch still in "ours" after max_turn_steps gets evaluated as-is from our perspective
    for b in range(total):
        if status[b] == "ours":
            status[b] = "eval"
            eval_sign[b] = 1.0

    # Phase B: roll out opponent's reply turn(s) fairly using our own policy (greedy)
    for _rt in range(reply_turns):
        for step in range(max_turn_steps):
            active = [b for b in range(total) if status[b] == "reply"]
            if not active:
                break
            _report(1 + _rt, step, len(active))
            acts = []
            for s in range(0, len(active), chunk):
                sub = active[s:s + chunk]
                a_sub, _ = _pick_actions(
                    net,
                    [cur_obs[b] for b in sub],
                    [("greedy", 1.0)] * len(sub),
                    device,
                )
                acts.extend(a_sub)
            act_by_b = dict(zip(active, acts))
            jobs_r = []
            for senv, off, sz in fork_groups:
                sub_acts = [act_by_b.get(off + r) for r in range(sz)]
                if any(x is not None for x in sub_acts):
                    jobs_r.append((senv, off, sub_acts))
            if step_pool is not None and len(jobs_r) > 1:
                futs_r = [step_pool.submit(se.step_active, sa) for se, _, sa in jobs_r]
                res_groups = [(off, sa, fut.result()) for (_, off, sa), fut in zip(jobs_r, futs_r)]
            else:
                res_groups = [(off, sa, se.step_active(sa)) for se, off, sa in jobs_r]
            for off, sub_acts, res_list in res_groups:
                for r, res in enumerate(res_list):
                    b = off + r
                    if sub_acts[r] is None:
                        continue
                    if res is None:
                        status[b] = "term"
                    elif res.get("done") or res.get("ended") is not None:
                        status[b] = "term"
                        scores[b] = _terminal_score(res.get("ended"), me_per[b])
                        cur_obs[b] = None
                    elif int(res["seat"]) == me_per[b]:
                        cur_obs[b] = _attach_mem(res, branch_memories[b]) if branch_memories is not None else res
                        status[b] = "eval"
                        eval_sign[b] = 1.0
                    else:
                        cur_obs[b] = res
        # Any branch still in "reply" after max_turn_steps evaluates from opponent's perspective
        for b in range(total):
            if status[b] == "reply":
                status[b] = "eval"
                eval_sign[b] = -1.0 if int(cur_obs[b]["seat"]) != me_per[b] else 1.0

    # Extra greedy lookahead rounds (`lookahead_rounds > 1`): roll out additional full rounds
    # (our greedy turn -> opponent greedy reply) without appending to `seqs[b]`.
    extra_rounds = max(int(lookahead_rounds), 1) - 1
    for rd in range(1, extra_rounds + 1):
        decay = 0.995 ** rd
        extra_turn = 1 + reply_turns + (rd - 1) * (2 if reply_turns > 0 else 1)
        has_any = False
        for b in range(total):
            if status[b] == "eval" and cur_obs[b] is not None and int(cur_obs[b]["seat"]) == me_per[b]:
                status[b] = "ours_extra"
                has_any = True
        if not has_any:
            break
        # Our extra greedy turn
        for step in range(max_turn_steps):
            active = [b for b in range(total) if status[b] == "ours_extra"]
            if not active:
                break
            _report(extra_turn, step, len(active))
            acts = []
            for s in range(0, len(active), chunk):
                sub = active[s:s + chunk]
                a_sub, _ = _pick_actions(
                    net,
                    [cur_obs[b] for b in sub],
                    [("greedy", 1.0)] * len(sub),
                    device,
                )
                acts.extend(a_sub)
            act_by_b = dict(zip(active, acts))
            prev_our_obs = {b: cur_obs[b] for b in active}
            for off, sub_acts, res_list in _step_groups(act_by_b):
                for r, res in enumerate(res_list):
                    b = off + r
                    if sub_acts[r] is None:
                        continue
                    if res is None:
                        status[b] = "term"
                    elif res.get("done") or res.get("ended") is not None:
                        status[b] = "term"
                        scores[b] = _terminal_score(res.get("ended"), me_per[b]) * decay
                        cur_obs[b] = None
                    elif int(res["seat"]) != me_per[b]:
                        if branch_memories is not None and prev_our_obs.get(b) is not None:
                            branch_memories[b].push_summary(extract_turn_summary(prev_our_obs[b]))
                        cur_obs[b] = res
                        if reply_turns > 0:
                            status[b] = "reply"
                        else:
                            status[b] = "eval"
                            eval_sign[b] = -1.0
                    else:
                        cur_obs[b] = _attach_mem(res, branch_memories[b]) if branch_memories is not None else res
        for b in range(total):
            if status[b] == "ours_extra":
                status[b] = "eval"
                eval_sign[b] = 1.0
        # Opponent extra greedy reply turn
        if reply_turns > 0:
            for step in range(max_turn_steps):
                active = [b for b in range(total) if status[b] == "reply"]
                if not active:
                    break
                _report(extra_turn + 1, step, len(active))
                acts = []
                for s in range(0, len(active), chunk):
                    sub = active[s:s + chunk]
                    a_sub, _ = _pick_actions(
                        net,
                        [cur_obs[b] for b in sub],
                        [("greedy", 1.0)] * len(sub),
                        device,
                    )
                    acts.extend(a_sub)
                act_by_b = dict(zip(active, acts))
                for off, sub_acts, res_list in _step_groups(act_by_b):
                    for r, res in enumerate(res_list):
                        b = off + r
                        if sub_acts[r] is None:
                            continue
                        if res is None:
                            status[b] = "term"
                        elif res.get("done") or res.get("ended") is not None:
                            status[b] = "term"
                            scores[b] = _terminal_score(res.get("ended"), me_per[b]) * decay
                            cur_obs[b] = None
                        elif int(res["seat"]) == me_per[b]:
                            cur_obs[b] = _attach_mem(res, branch_memories[b]) if branch_memories is not None else res
                            status[b] = "eval"
                            eval_sign[b] = 1.0
                        else:
                            cur_obs[b] = res
            for b in range(total):
                if status[b] == "reply":
                    status[b] = "eval"
                    eval_sign[b] = -1.0 if int(cur_obs[b]["seat"]) != me_per[b] else 1.0

    # Phase C: batched value evaluation across all non-terminal branches (exact-HW grouped)
    eval_idx = [b for b in range(total) if status[b] == "eval" and cur_obs[b] is not None]
    if eval_idx:
        vals = _eval_values(
            net,
            critic,
            [cur_obs[b] for b in eval_idx],
            device,
            fog_value_source=fog_value_source,
            chunk=chunk,
        )
        for b, v in zip(eval_idx, vals):
            scores[b] = float(v) * eval_sign[b]

    return seqs, scores


@torch.no_grad()
def search_turns(
    env,
    indices: list[int],
    obs_list: list[dict[str, Any]],
    net,
    critic,
    device: torch.device,
    k: int = 12,
    reply_turns: int = 1,
    temp: float = 1.0,
    diverse_macro: bool = True,
    root_explore: int = 2,
    select_temp: float = 0.0,
    max_turn_steps: int = 64,
    threads: int | None = None,
    fog_honest: bool = True,
    fog_value_source: str = "critic",
) -> tuple[list[list[int]], dict[str, float]]:
    """Run batched play-time turn search for `indices` and return the chosen full-turn action
    sequence for each index, plus light diagnostics (how often search beat greedy, value gain)."""
    m = len(indices)
    if m == 0:
        return [], {"non_greedy_rate": 0.0, "explore_chosen_rate": 0.0, "val_gain": 0.0}
    k = max(int(k), 1)
    senv = env.fork_for_search(indices, k, threads=threads, fog_honest=fog_honest)
    total = m * k

    base_modes = _make_cand_modes(k, temp, diverse_macro, root_explore)
    is_explore_cand = [mode[0].startswith("explore_") for mode in base_modes]
    cand_modes: list[tuple[str, float]] = [mode for _ in range(m) for mode in base_modes]

    me_per = [int(obs_list[j]["seat"]) for j in range(m) for _ in range(k)]
    cur_obs: list[dict[str, Any] | None] = [obs_list[j] for j in range(m) for _ in range(k)]

    seqs, scores = _run_search_branches(
        [(senv, 0, total)],
        me_per,
        cur_obs,
        cand_modes,
        net,
        critic,
        device,
        reply_turns=reply_turns,
        max_turn_steps=max_turn_steps,
        fog_value_source=fog_value_source,
    )

    chosen: list[list[int]] = []
    non_greedy = 0
    explore_chosen = 0
    gains = []
    for j in range(m):
        base = j * k
        cand_scores = scores[base:base + k]
        best_c = _select_best_candidate(cand_scores, select_temp)
        if best_c != 0:
            non_greedy += 1
        if is_explore_cand[best_c]:
            explore_chosen += 1
        gains.append(float(cand_scores[best_c] - cand_scores[0]))
        seq = [raw_idx for _, raw_idx in seqs[base + best_c]]
        if not seq:
            seq, _ = _pick_actions(net, [obs_list[j]], [("greedy", 1.0)], device)
        chosen.append(seq)

    stats = {
        "non_greedy_rate": non_greedy / max(m, 1),
        "explore_chosen_rate": explore_chosen / max(m, 1),
        "val_gain": float(np.mean(gains)) if gains else 0.0,
    }
    return chosen, stats


@torch.no_grad()
def search_from_state(
    state_bytes: bytes,
    obs: dict[str, Any],
    net,
    critic,
    device: torch.device,
    k: int = 8,
    reply_turns: int = 1,
    lookahead_rounds: int = 1,
    temp: float = 1.0,
    diverse_macro: bool = True,
    root_explore: int = 2,
    select_temp: float = 0.0,
    max_turn_steps: int = 64,
    threads: int = 4,
    fog_honest: bool = True,
    fog_value_source: str = "critic",
    memory: TurnMemory | None = None,
    progress: Callable[[float], None] | None = None,
) -> tuple[list[PlannedStep], float]:
    """Run single-game play-time turn search directly from a `PolicySeat.export_search_state`
    bincode payload (used by `aokrl.serve` for live Godot play)."""
    from .env import VecEnv

    k = max(int(k), 1)
    senv = VecEnv.from_search_state(state_bytes, k, threads=threads, fog_honest=fog_honest)
    seat = int(obs.get("seat", 0))
    base_modes = _make_cand_modes(k, temp, diverse_macro, root_explore)
    branch_memories = None
    if memory is not None or _needs_mem(net, critic):
        base_mem = memory if memory is not None else TurnMemory(mem_len=int(getattr(net, "mem_len", 32)))
        branch_memories = [base_mem.clone() for _ in range(k)]
    seqs, scores = _run_search_branches(
        [(senv, 0, k)],
        [seat] * k,
        [obs] * k,
        list(base_modes),
        net,
        critic,
        device,
        reply_turns=reply_turns,
        lookahead_rounds=lookahead_rounds,
        max_turn_steps=max_turn_steps,
        fog_value_source=fog_value_source,
        branch_memories=branch_memories,
        progress=progress,
    )
    best_c = _select_best_candidate(scores, select_temp)
    gain = float(scores[best_c] - scores[0])
    seq = seqs[best_c]
    if not seq:
        a0, _ = _pick_actions(net, [obs], [("greedy", 1.0)], device)
        seq = [(action_signature(obs["action_ints"], a0[0]), a0[0])]
    return seq, gain


class TurnSearchPolicy:
    """Stateful wrapper that plans one full turn at a time per environment in a `VecEnv`.

    Uses canonical `action_ints` signatures to execute cached plans safely even when action
    indices shift under Fog of War, and detects mid-turn fog surprises (newly revealed live
    enemy units or enemy buildings) or invalidated planned signatures to re-plan immediately
    from the updated real belief state (up to `max_replans_per_turn` times per turn).
    """

    def __init__(
        self,
        net,
        critic,
        device: torch.device,
        k: int = 12,
        reply_turns: int = 1,
        lookahead_rounds: int = 1,
        temp: float = 1.0,
        diverse_macro: bool = True,
        root_explore: int = 2,
        select_temp: float = 0.0,
        fog_honest: bool = True,
        max_replans_per_turn: int = 3,
        fog_value_source: str = "critic",
        search_threads: int = 8,
        chunk: int = 256,
        counterfactual: bool = False,
    ):
        self.net = net
        self.critic = critic
        self.device = device
        self.k = k
        self.reply_turns = reply_turns
        self.lookahead_rounds = max(int(lookahead_rounds), 1)
        self.temp = temp
        self.diverse_macro = diverse_macro
        self.root_explore = root_explore
        self.select_temp = select_temp
        self.fog_honest = bool(fog_honest)
        self.max_replans_per_turn = int(max_replans_per_turn)
        self.fog_value_source = fog_value_source
        self.search_threads = max(int(search_threads), 1)
        self.chunk = max(int(chunk), 32)
        self.counterfactual = bool(counterfactual)
        self._step_pool = ThreadPoolExecutor(max_workers=self.search_threads) if self.search_threads > 1 else None

        self._queues: dict[tuple[int, int], list[PlannedStep]] = {}
        self._last_gains: dict[tuple[int, int], float] = {}
        self._prev_fog_sig: dict[tuple[int, int], tuple[np.ndarray, np.ndarray]] = {}
        self._turn_key: dict[tuple[int, int], tuple[int, int]] = {}
        self._replans_this_turn: dict[tuple[int, int], int] = {}
        self._use_mem = _needs_mem(net, critic)
        mem_len = max(int(getattr(net, "mem_len", 0)), int(getattr(critic, "mem_len", 0)), 32)
        self._mem_bank = TurnMemoryBank(mem_len=mem_len)

        self.turns_planned = 0
        self.non_greedy_turns = 0
        self.explore_chosen_turns = 0
        self.val_gain_sum = 0.0
        self.replans_surprise = 0
        self.replans_illegal = 0

    @property
    def stats(self) -> dict[str, Any]:
        return {
            "turns_planned": self.turns_planned,
            "non_greedy_turns": self.non_greedy_turns,
            "explore_chosen_turns": self.explore_chosen_turns,
            "val_gain_sum": self.val_gain_sum,
            "mean_val_gain": self.val_gain_sum / max(self.turns_planned, 1),
            "replans_surprise": self.replans_surprise,
            "replans_illegal": self.replans_illegal,
        }

    def reset_env(self, env_id: int, slot_idx: int):
        key = (env_id, slot_idx)
        self._queues.pop(key, None)
        self._last_gains.pop(key, None)
        self._prev_fog_sig.pop(key, None)
        self._turn_key.pop(key, None)
        self._replans_this_turn.pop(key, None)
        self._mem_bank.reset_env(key)

    def clear(self):
        self._queues.clear()
        self._last_gains.clear()
        self._prev_fog_sig.clear()
        self._turn_key.clear()
        self._replans_this_turn.clear()
        self._mem_bank.clear()

    def last_gain(self, env, slot_idx: int) -> float:
        """Most recent search value gain `V(chosen) - V(greedy)` for `(env, slot_idx)`."""
        return float(self._last_gains.get((id(env), slot_idx), 0.0))

    def try_cached_action(self, env, slot_idx: int, obs: dict[str, Any]) -> int | None:
        """Consume and return the next cached planned action if valid with no fog surprise, else None.

        Lets callers drain all cached mid-turn steps first (zero GPU cost) so that every GPU search
        batch plans a full synchronized wave of turns simultaneously instead of 1-2 envs at a time.
        """
        key = (id(env), slot_idx)
        q = self._queues.get(key)
        if not q:
            return None
        if self._use_mem and obs.get("ended") is not None:
            self._mem_bank.reset_env(key)
        tkey = _obs_turn_key(obs)
        if self._turn_key.get(key) != tkey:
            return None
        cur_vis = extract_enemy_visibility(obs)
        if has_fog_surprise(self._prev_fog_sig.get(key), cur_vis):
            return None
        sig, idx_hint = q[0]
        matched = match_action_signature(obs["action_ints"], sig, idx_hint)
        if matched is None:
            return None
        self._record_turn_vis(key, cur_vis, reset=False)
        if self._use_mem:
            self._mem_bank.observe(obs) if hasattr(self._mem_bank, "observe") else self._mem_bank.get(key, int(obs.get("seat", 0))).observe(obs)
            self._mem_bank.on_action(key, obs, matched)
        q.pop(0)
        if not q or int(obs["action_ints"][matched, 0]) == END_TURN:
            self._queues.pop(key, None)
            if int(obs["action_ints"][matched, 0]) == END_TURN:
                self._prev_fog_sig.pop(key, None)
                self._turn_key.pop(key, None)
                self._replans_this_turn.pop(key, None)
        return matched

    def _record_turn_vis(
        self,
        key: tuple[int, int],
        cur_vis: tuple[np.ndarray, np.ndarray, np.ndarray],
        reset: bool = False,
    ) -> None:
        live_u, _, known_b = cur_vis
        prev = None if reset else self._prev_fog_sig.get(key)
        if prev is not None and prev[0].shape == live_u.shape:
            self._prev_fog_sig[key] = (prev[0] | live_u, prev[1] | known_b)
        else:
            self._prev_fog_sig[key] = (live_u.copy(), known_b.copy())

    @torch.no_grad()
    def act_multi(self, items: list[tuple[Any, int, dict[str, Any]]]) -> list[int]:
        """Batched play-time turn search across multiple `(env, slot_idx, obs)` pairs at once.
        Turns that need a fresh plan (or mid-turn surprise/illegal re-plan) across *all* envs
        share single GPU forward passes."""
        need: list[tuple[int, Any, int, dict[str, Any]]] = []
        resolved: dict[int, int] = {}
        fallback_greedy: list[tuple[int, dict[str, Any]]] = []
        prepped_obs: list[dict[str, Any]] = []

        for pos, (env, idx, obs) in enumerate(items):
            key = (id(env), idx)
            if self._use_mem:
                if obs.get("ended") is not None:
                    self._mem_bank.reset_env(key)
                obs = self._mem_bank.attach(key, obs, copy=True)
            prepped_obs.append(obs)
            tkey = _obs_turn_key(obs)
            cur_vis = extract_enemy_visibility(obs)
            q = self._queues.get(key)

            # New turn (or no active cached plan): normal start-of-turn plan.
            if not q or self._turn_key.get(key) != tkey:
                self._queues.pop(key, None)
                self._turn_key[key] = tkey
                self._replans_this_turn[key] = 0
                self._record_turn_vis(key, cur_vis, reset=True)
                need.append((pos, env, idx, obs))
                continue

            # Mid-turn with cached plan: check for fog surprise and signature legality.
            surprise = has_fog_surprise(self._prev_fog_sig.get(key), cur_vis)
            sig, idx_hint = q[0]
            matched = match_action_signature(obs["action_ints"], sig, idx_hint)
            self._record_turn_vis(key, cur_vis, reset=False)

            replans_used = self._replans_this_turn.get(key, 0)
            can_replan = (self.max_replans_per_turn < 0) or (replans_used < self.max_replans_per_turn)
            if surprise and can_replan:
                self._queues.pop(key, None)
                self._replans_this_turn[key] = replans_used + 1
                self.replans_surprise += 1
                need.append((pos, env, idx, obs))
            elif matched is None:
                self._queues.pop(key, None)
                if can_replan and replans_used < 16:
                    self._replans_this_turn[key] = replans_used + 1
                    self.replans_illegal += 1
                    need.append((pos, env, idx, obs))
                else:
                    # Replan budget exhausted and planned action is illegal: safe greedy fallback.
                    fallback_greedy.append((pos, obs))
            else:
                resolved[pos] = matched

        if need:
            # Group by env to fork each VecEnv once, then step all forks together in one GPU batch
            by_env: dict[int, tuple[Any, list[tuple[int, int, dict[str, Any]]]]] = {}
            for pos, env, idx, obs in need:
                eid = id(env)
                if eid not in by_env:
                    by_env[eid] = (env, [])
                by_env[eid][1].append((pos, idx, obs))

            k = max(int(self.k), 1)
            fork_groups = []
            me_per: list[int] = []
            cur_obs: list[dict[str, Any] | None] = []
            base_modes = _make_cand_modes(
                k, self.temp, self.diverse_macro, self.root_explore, counterfactual=self.counterfactual
            )
            is_explore_cand = [mode[0].startswith("explore_") for mode in base_modes]
            cand_modes: list[tuple[str, float]] = []
            meta: list[tuple[int, int, int, dict[str, Any]]] = []  # (pos, eid, slot_idx, obs)
            branch_memories: list[TurnMemory] | None = [] if self._use_mem else None

            multi_env_batch = len(by_env) > 1
            per_senv_threads = 1 if multi_env_batch else self.search_threads
            by_env_list = list(by_env.items())
            if multi_env_batch and self._step_pool is not None:
                fork_futs = [
                    self._step_pool.submit(
                        env.fork_for_search,
                        [idx for _, idx, _ in entries],
                        k,
                        per_senv_threads,
                        self.fog_honest,
                    )
                    for _eid, (env, entries) in by_env_list
                ]
                forked_senvs = [f.result() for f in fork_futs]
            else:
                forked_senvs = [
                    env.fork_for_search(
                        [idx for _, idx, _ in entries],
                        k,
                        threads=per_senv_threads,
                        fog_honest=self.fog_honest,
                    )
                    for _eid, (env, entries) in by_env_list
                ]

            for (eid, (_env, entries)), senv in zip(by_env_list, forked_senvs):
                off = len(me_per)
                fork_groups.append((senv, off, len(entries) * k))
                for pos, idx, obs in entries:
                    meta.append((pos, eid, idx, obs))
                    seat = int(obs["seat"])
                    root_mem = self._mem_bank.get((eid, idx), seat) if self._use_mem else None
                    for c in range(k):
                        me_per.append(seat)
                        cur_obs.append(obs)
                        cand_modes.append(base_modes[c])
                        if branch_memories is not None and root_mem is not None:
                            branch_memories.append(root_mem.clone())

            seqs, scores = _run_search_branches(
                fork_groups,
                me_per,
                cur_obs,
                cand_modes,
                self.net,
                self.critic,
                self.device,
                reply_turns=self.reply_turns,
                lookahead_rounds=self.lookahead_rounds,
                max_turn_steps=64,
                fog_value_source=self.fog_value_source,
                chunk=self.chunk,
                branch_memories=branch_memories,
                step_pool=self._step_pool if multi_env_batch else None,
            )

            for j, (pos, eid, idx, obs) in enumerate(meta):
                key = (eid, idx)
                base = j * k
                cand_scores = scores[base:base + k]
                best_c = _select_best_candidate(cand_scores, self.select_temp)
                self.turns_planned += 1
                if best_c != 0:
                    self.non_greedy_turns += 1
                if is_explore_cand[best_c]:
                    self.explore_chosen_turns += 1
                gain = float(cand_scores[best_c] - cand_scores[0])
                self.val_gain_sum += gain
                self._last_gains[key] = gain
                seq = seqs[base + best_c]
                if not seq:
                    a0, _ = _pick_actions(self.net, [obs], [("greedy", 1.0)], self.device)
                    seq = [(action_signature(obs["action_ints"], a0[0]), a0[0])]
                self._queues[key] = list(seq)
                sig0, hint0 = seq[0]
                m0 = match_action_signature(obs["action_ints"], sig0, hint0)
                resolved[pos] = m0 if m0 is not None else hint0

        if fallback_greedy:
            g_acts, _ = _pick_actions(
                self.net,
                [o for _, o in fallback_greedy],
                [("greedy", 1.0)] * len(fallback_greedy),
                self.device,
            )
            for (pos, _), a in zip(fallback_greedy, g_acts):
                resolved[pos] = a

        out: list[int] = []
        for pos, (env, idx, _raw_obs) in enumerate(items):
            obs = prepped_obs[pos]
            key = (id(env), idx)
            act = resolved[pos]
            if self._use_mem:
                self._mem_bank.on_action(key, obs, act)
            q = self._queues.get(key)
            if q:
                q.pop(0)
            if not q or int(obs["action_ints"][act, 0]) == END_TURN:
                self._queues.pop(key, None)
                if int(obs["action_ints"][act, 0]) == END_TURN:
                    self._prev_fog_sig.pop(key, None)
                    self._turn_key.pop(key, None)
                    self._replans_this_turn.pop(key, None)
            out.append(act)
        return out

    def plan_multi(self, items: list[tuple[Any, int, dict[str, Any]]]) -> list[list[int]]:
        """Plan one full turn for EVERY `(env, slot_idx, obs)` in `items` simultaneously in
        synchronized GPU batches, returning the chosen action sequence for each item."""
        seqs, _ = self.plan_multi_with_gains(items)
        return seqs

    def plan_multi_with_gains(
        self, items: list[tuple[Any, int, dict[str, Any]]]
    ) -> tuple[list[list[int]], list[float]]:
        """Like `plan_multi`, also returning per-item search `val_gain = V(chosen) - V(greedy)`."""
        self.clear()
        if not items:
            return [], []
        first_acts = self.act_multi(items)
        seqs: list[list[int]] = []
        gains: list[float] = []
        for (env, idx, obs), a0 in zip(items, first_acts):
            key = (id(env), idx)
            rest = self._queues.pop(key, [])
            self._prev_fog_sig.pop(key, None)
            self._turn_key.pop(key, None)
            self._replans_this_turn.pop(key, None)
            seqs.append([a0] + [raw_idx for _, raw_idx in rest])
            gains.append(float(self._last_gains.pop(key, 0.0)))
        return seqs, gains

    def act_vec(self, env, obs_list: list[dict[str, Any]], active_indices: list[int]) -> dict[int, int]:
        """Return `{slot_idx: action_idx}` for every `slot_idx` in `active_indices` of `env`."""
        if not active_indices:
            return {}
        items = [(env, idx, obs_list[idx]) for idx in active_indices]
        acts = self.act_multi(items)
        return dict(zip(active_indices, acts))
