"""Play-Time Turn-Level Search (aok-rl/PLAN-superhuman.md Phase 3).

At the start of an agent's turn, forks the live environment in memory (`VecEnv.fork_for_search`)
into K candidate branches (1 greedy + K-1 sampled / macro-diverse full turns), plays the
opponent's reply turn fairly with our own policy, evaluates every resulting board in one batched
GPU pass of the separate critic, and executes the highest-value turn's action sequence.
"""
from __future__ import annotations

from typing import Any

import numpy as np
import torch

from . import model as M

END_TURN = 20
# Productive macro action types eligible for gentle root exploration in diverse candidates:
# BuildBuilding=5, TrainUnit=9, StartResearch=12, BeginAgeAdvance=15
MACRO_TYPES = (5, 9, 12, 15)
# Infrastructure/tech/age types for prior-free AlphaZero root exploration (revives collapsed ~0% priors)
EXPLORE_INFRA_TYPES = (5, 12, 15)
EXPLORE_MACRO_TYPES = (5, 9, 12, 15)


def _make_cand_modes(
    k: int,
    temp: float,
    diverse_macro: bool,
    root_explore: int,
) -> list[tuple[str, float]]:
    """Assign candidate rollout modes across `K` search branches.

    - `c = 0`: pure greedy baseline
    - last `n_exp` branches (up to `root_explore`): prior-free uniform item probe over
      Build/Research/AgeAdvance (and TrainUnit on alternating probe branches), followed by
      greedy completion for the rest of the turn — exact counterfactual A/B test of under-explored
      buildings/techs/units regardless of collapsed policy priors.
    - remaining middle branches: split between standard policy sampling and macro-diverse sampling.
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
            modes.append(("explore_infra" if exp_idx % 2 == 0 else "explore_macro", temp))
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


def _cobs(o: dict[str, Any]) -> dict[str, Any]:
    if "full_cat" in o:
        return {
            "cat": o["full_cat"], "num": o["full_num"], "globals": o["full_globals"],
            "action_ints": o["action_ints"], "action_floats": o["action_floats"],
        }
    return o


@torch.no_grad()
def _pick_actions(
    net,
    obs_list: list[dict[str, Any]],
    modes: list[tuple[str, float]],
    device: torch.device,
    macro_temp: float = 1.6,
    macro_boost: float = 0.6,
) -> tuple[list[int], list[bool]]:
    """Batched policy forward returning `(action_indices, probed_flags)` according to `modes`.

    Each mode is `(kind, temp)` where kind in `{"greedy", "sample", "diverse", "explore_infra", "explore_macro"}`.
    - In `"diverse"` mode, Build/Train/Research/AgeAdvance logits get flatter temperature + small boost.
    - In `"explore_infra"` / `"explore_macro"` mode, if any allowed macro type is legal, samples
      uniformly over distinct legal `(type, item)` pairs (completely ignoring collapsed ~0% priors),
      picks the highest-policy-logit placement/actor for that item, and flags `probed=True` so the
      caller switches that branch to `"greedy"` for the remainder of the turn.
    """
    b = M.collate(obs_list, device)
    with M.autocast(device):
        logits, _ = net(b)
    logits = logits.float()
    out: list[int] = []
    probed: list[bool] = []
    for i, (kind, temp) in enumerate(modes):
        n_act = len(obs_list[i]["action_ints"])
        row = logits[i, :n_act]
        if kind == "greedy" or n_act <= 1:
            out.append(int(row.argmax().item()))
            probed.append(False)
            continue
        if kind in ("explore_infra", "explore_macro"):
            ai = obs_list[i]["action_ints"]
            types = ai[:, 0]
            items = ai[:, 1]
            allowed = EXPLORE_INFRA_TYPES if kind == "explore_infra" else EXPLORE_MACRO_TYPES
            idxs = np.flatnonzero(np.isin(types, allowed))
            if len(idxs) > 0:
                by_type: dict[int, dict[int, list[int]]] = {}
                for a_i in idxs:
                    t_i, it_i = int(types[a_i]), int(items[a_i])
                    by_type.setdefault(t_i, {}).setdefault(it_i, []).append(int(a_i))
                # Two-level uniform: pick legal macro type uniformly, then legal item uniformly
                # so 30+ techs or 15+ units never drown out Build or AgeAdvance.
                legal_types = list(by_type.keys())
                chosen_type = legal_types[int(np.random.randint(len(legal_types)))]
                items_map = by_type[chosen_type]
                legal_items = list(items_map.keys())
                chosen_item = legal_items[int(np.random.randint(len(legal_items)))]
                cands = items_map[chosen_item]
                if len(cands) == 1:
                    best_a = cands[0]
                else:
                    best_a = cands[int(row[cands].argmax().item())]
                out.append(best_a)
                probed.append(True)
                continue
            # No allowed macro action legal yet on this step; sample normally so villager moves can unlock builds
            probs = torch.softmax(row / max(temp, 1e-3), dim=-1)
            if not torch.isfinite(probs).all() or probs.sum() <= 0:
                out.append(int(row.argmax().item()))
            else:
                out.append(int(torch.multinomial(probs, 1).item()))
            probed.append(False)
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
            out.append(int(row.argmax().item()))
        else:
            out.append(int(torch.multinomial(probs, 1).item()))
        probed.append(False)
    return out, probed


def _terminal_score(ended: dict[str, Any] | None, me: int) -> float:
    if ended is None:
        return 0.0
    w = ended.get("winner")
    if w is None:
        return -0.90
    return 2.0 if int(w) == me else -2.0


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
) -> tuple[list[list[int]], dict[str, float]]:
    """Run batched play-time turn search for `indices` and return the chosen full-turn action
    sequence for each index, plus light diagnostics (how often search beat greedy, value gain)."""
    m = len(indices)
    if m == 0:
        return [], {"non_greedy_rate": 0.0, "explore_chosen_rate": 0.0, "val_gain": 0.0}
    k = max(int(k), 1)
    senv = env.fork_for_search(indices, k, threads=threads)
    total = m * k

    base_modes = _make_cand_modes(k, temp, diverse_macro, root_explore)
    is_explore_cand = [mode[0].startswith("explore_") for mode in base_modes]
    cand_modes: list[tuple[str, float]] = [mode for _ in range(m) for mode in base_modes]

    me_per = [int(obs_list[j]["seat"]) for j in range(m) for _ in range(k)]
    cur_obs: list[dict[str, Any] | None] = [obs_list[j] for j in range(m) for _ in range(k)]
    # status: "ours" | "reply" | "eval" | "term"
    status = ["ours"] * total
    seqs: list[list[int]] = [[] for _ in range(total)]
    scores = [0.0] * total
    eval_sign = [1.0] * total  # +1 if eval_obs is from `me`'s perspective, -1 if opponent's

    # Phase A: roll out our candidate turns until EndTurn (or match end)
    for _ in range(max_turn_steps):
        active = [b for b in range(total) if status[b] == "ours"]
        if not active:
            break
        acts, probed = _pick_actions(
            net,
            [cur_obs[b] for b in active],
            [cand_modes[b] for b in active],
            device,
        )
        step_acts: list[int | None] = [None] * total
        for b, a, did_probe in zip(active, acts, probed):
            step_acts[b] = a
            seqs[b].append(a)
            if did_probe:
                cand_modes[b] = ("greedy", 1.0)
        res_list = senv.step_active(step_acts)
        for b in active:
            res = res_list[b]
            if res is None:
                status[b] = "term"
                continue
            if res.get("done") or res.get("ended") is not None:
                status[b] = "term"
                scores[b] = _terminal_score(res.get("ended"), me_per[b])
                cur_obs[b] = None
            elif int(res["seat"]) != me_per[b]:
                cur_obs[b] = res
                if reply_turns > 0:
                    status[b] = "reply"
                else:
                    status[b] = "eval"
                    eval_sign[b] = -1.0  # opponent's perspective
            else:
                cur_obs[b] = res

    # Any branch still in "ours" after max_turn_steps gets evaluated as-is from our perspective
    for b in range(total):
        if status[b] == "ours":
            status[b] = "eval"
            eval_sign[b] = 1.0

    # Phase B: roll out opponent's reply turn(s) fairly using our own policy (greedy)
    for _rt in range(reply_turns):
        for _ in range(max_turn_steps):
            active = [b for b in range(total) if status[b] == "reply"]
            if not active:
                break
            acts, _ = _pick_actions(
                net,
                [cur_obs[b] for b in active],
                [("greedy", 1.0)] * len(active),
                device,
            )
            step_acts = [None] * total
            for b, a in zip(active, acts):
                step_acts[b] = a
            res_list = senv.step_active(step_acts)
            for b in active:
                res = res_list[b]
                if res is None:
                    status[b] = "term"
                    continue
                if res.get("done") or res.get("ended") is not None:
                    status[b] = "term"
                    scores[b] = _terminal_score(res.get("ended"), me_per[b])
                    cur_obs[b] = None
                elif int(res["seat"]) == me_per[b]:
                    cur_obs[b] = res
                    status[b] = "eval"
                    eval_sign[b] = 1.0
                else:
                    cur_obs[b] = res
        # Any branch still in "reply" after max_turn_steps evaluates from opponent's perspective
        for b in range(total):
            if status[b] == "reply":
                status[b] = "eval"
                eval_sign[b] = -1.0 if int(cur_obs[b]["seat"]) != me_per[b] else 1.0

    # Phase C: batched critic evaluation across all non-terminal branches
    eval_idx = [b for b in range(total) if status[b] == "eval" and cur_obs[b] is not None]
    if eval_idx:
        # Chunk to keep VRAM tiny even for huge M*K
        chunk = 128
        for s in range(0, len(eval_idx), chunk):
            sub = eval_idx[s:s + chunk]
            cb = M.collate([_cobs(cur_obs[b]) for b in sub], device)
            with M.autocast(device):
                vals = critic.state_value(cb)
            vals_np = vals.float().cpu().numpy()
            for b, v in zip(sub, vals_np):
                scores[b] = float(v) * eval_sign[b]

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
        seq = seqs[base + best_c]
        if not seq:
            # Safety fallback: greedy single action
            seq, _ = _pick_actions(net, [obs_list[j]], [("greedy", 1.0)], device)
        chosen.append(seq)

    stats = {
        "non_greedy_rate": non_greedy / max(m, 1),
        "explore_chosen_rate": explore_chosen / max(m, 1),
        "val_gain": float(np.mean(gains)) if gains else 0.0,
    }
    return chosen, stats


class TurnSearchPolicy:
    """Stateful wrapper that plans one full turn at a time per environment in a `VecEnv`."""

    def __init__(
        self,
        net,
        critic,
        device: torch.device,
        k: int = 12,
        reply_turns: int = 1,
        temp: float = 1.0,
        diverse_macro: bool = True,
        root_explore: int = 2,
        select_temp: float = 0.0,
    ):
        self.net = net
        self.critic = critic
        self.device = device
        self.k = k
        self.reply_turns = reply_turns
        self.temp = temp
        self.diverse_macro = diverse_macro
        self.root_explore = root_explore
        self.select_temp = select_temp
        self._queues: dict[tuple[int, int], list[int]] = {}
        self.turns_planned = 0
        self.non_greedy_turns = 0
        self.explore_chosen_turns = 0
        self.val_gain_sum = 0.0

    def reset_env(self, env_id: int, slot_idx: int):
        self._queues.pop((env_id, slot_idx), None)

    def clear(self):
        self._queues.clear()

    @torch.no_grad()
    def act_multi(self, items: list[tuple[Any, int, dict[str, Any]]]) -> list[int]:
        """Batched play-time turn search across multiple `(env, slot_idx, obs)` pairs at once.
        Turns that need a fresh plan across *all* envs share single GPU forward passes."""
        need: list[tuple[int, Any, int, dict[str, Any]]] = []
        for pos, (env, idx, obs) in enumerate(items):
            q = self._queues.get((id(env), idx))
            if not q or q[0] >= len(obs["action_ints"]):
                need.append((pos, env, idx, obs))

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
            base_modes = _make_cand_modes(k, self.temp, self.diverse_macro, self.root_explore)
            is_explore_cand = [mode[0].startswith("explore_") for mode in base_modes]
            cand_modes: list[tuple[str, float]] = []
            meta: list[tuple[int, int]] = []  # (eid, slot_idx) per planned game

            for eid, (env, entries) in by_env.items():
                idxs = [idx for _, idx, _ in entries]
                senv = env.fork_for_search(idxs, k, threads=4)
                off = len(me_per)
                fork_groups.append((senv, off, len(entries) * k))
                for _, idx, obs in entries:
                    meta.append((eid, idx))
                    for c in range(k):
                        me_per.append(int(obs["seat"]))
                        cur_obs.append(obs)
                        cand_modes.append(base_modes[c])

            total = len(me_per)
            status = ["ours"] * total
            seqs: list[list[int]] = [[] for _ in range(total)]
            scores = [0.0] * total
            eval_sign = [1.0] * total

            # Phase A: our turn (chunk GPU forwards at 128 to keep peak VRAM small & throughput high)
            for _ in range(64):
                active = [b for b in range(total) if status[b] == "ours"]
                if not active:
                    break
                acts: list[int] = []
                probed: list[bool] = []
                for s in range(0, len(active), 128):
                    sub = active[s:s + 128]
                    a_sub, p_sub = _pick_actions(self.net, [cur_obs[b] for b in sub], [cand_modes[b] for b in sub], self.device)
                    acts.extend(a_sub)
                    probed.extend(p_sub)
                act_by_b = dict(zip(active, acts))
                for b, a, did_probe in zip(active, acts, probed):
                    seqs[b].append(a)
                    if did_probe:
                        cand_modes[b] = ("greedy", 1.0)
                for senv, off, sz in fork_groups:
                    sub_acts = [act_by_b.get(off + r) for r in range(sz)]
                    if not any(x is not None for x in sub_acts):
                        continue
                    res_list = senv.step_active(sub_acts)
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
                            cur_obs[b] = res
                            if self.reply_turns > 0:
                                status[b] = "reply"
                            else:
                                status[b] = "eval"
                                eval_sign[b] = -1.0
                        else:
                            cur_obs[b] = res

            for b in range(total):
                if status[b] == "ours":
                    status[b] = "eval"
                    eval_sign[b] = 1.0

            # Phase B: opponent reply turn(s)
            for _rt in range(self.reply_turns):
                for _ in range(64):
                    active = [b for b in range(total) if status[b] == "reply"]
                    if not active:
                        break
                    acts = []
                    for s in range(0, len(active), 128):
                        sub = active[s:s + 128]
                        a_sub, _ = _pick_actions(self.net, [cur_obs[b] for b in sub], [("greedy", 1.0)] * len(sub), self.device)
                        acts.extend(a_sub)
                    act_by_b = dict(zip(active, acts))
                    for senv, off, sz in fork_groups:
                        sub_acts = [act_by_b.get(off + r) for r in range(sz)]
                        if not any(x is not None for x in sub_acts):
                            continue
                        res_list = senv.step_active(sub_acts)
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
                                cur_obs[b] = res
                                status[b] = "eval"
                                eval_sign[b] = 1.0
                            else:
                                cur_obs[b] = res
                for b in range(total):
                    if status[b] == "reply":
                        status[b] = "eval"
                        eval_sign[b] = -1.0 if int(cur_obs[b]["seat"]) != me_per[b] else 1.0

            # Phase C: batched critic scoring
            eval_idx = [b for b in range(total) if status[b] == "eval" and cur_obs[b] is not None]
            if eval_idx:
                for s in range(0, len(eval_idx), 128):
                    sub = eval_idx[s:s + 128]
                    cb = M.collate([_cobs(cur_obs[b]) for b in sub], self.device)
                    with M.autocast(self.device):
                        vals = self.critic.state_value(cb)
                    for b, v in zip(sub, vals.float().cpu().numpy()):
                        scores[b] = float(v) * eval_sign[b]

            for j, (eid, idx) in enumerate(meta):
                base = j * k
                cand_scores = scores[base:base + k]
                best_c = _select_best_candidate(cand_scores, self.select_temp)
                self.turns_planned += 1
                if best_c != 0:
                    self.non_greedy_turns += 1
                if is_explore_cand[best_c]:
                    self.explore_chosen_turns += 1
                self.val_gain_sum += float(cand_scores[best_c] - cand_scores[0])
                seq = seqs[base + best_c]
                self._queues[(eid, idx)] = list(seq) if seq else [0]

        out: list[int] = []
        for env, idx, obs in items:
            eid = id(env)
            q = self._queues[(eid, idx)]
            act = q.pop(0)
            if not q or int(obs["action_ints"][act, 0]) == END_TURN:
                self._queues.pop((eid, idx), None)
            out.append(act)
        return out

    def plan_multi(self, items: list[tuple[Any, int, dict[str, Any]]]) -> list[list[int]]:
        """Plan one full turn for EVERY `(env, slot_idx, obs)` in `items` simultaneously in
        synchronized GPU batches, returning the chosen action sequence for each item."""
        self.clear()
        if not items:
            return []
        # Reuse act_multi's batched planning by calling internal plan step
        first_acts = self.act_multi(items)
        seqs: list[list[int]] = []
        for (env, idx, obs), a0 in zip(items, first_acts):
            rest = self._queues.pop((id(env), idx), [])
            seqs.append([a0] + rest)
        return seqs

    def act_vec(self, env, obs_list: list[dict[str, Any]], active_indices: list[int]) -> dict[int, int]:
        """Return `{slot_idx: action_idx}` for every `slot_idx` in `active_indices` of `env`."""
        eid = id(env)
        need_plan: list[int] = []
        need_obs: list[dict[str, Any]] = []
        for idx in active_indices:
            q = self._queues.get((eid, idx))
            if not q or q[0] >= len(obs_list[idx]["action_ints"]):
                need_plan.append(idx)
                need_obs.append(obs_list[idx])

        if need_plan:
            seqs, st = search_turns(
                env, need_plan, need_obs, self.net, self.critic, self.device,
                k=self.k, reply_turns=self.reply_turns, temp=self.temp,
                diverse_macro=self.diverse_macro, root_explore=self.root_explore,
                select_temp=self.select_temp,
            )
            self.turns_planned += len(need_plan)
            self.non_greedy_turns += int(round(st["non_greedy_rate"] * len(need_plan)))
            self.explore_chosen_turns += int(round(st["explore_chosen_rate"] * len(need_plan)))
            self.val_gain_sum += st["val_gain"] * len(need_plan)
            for idx, seq in zip(need_plan, seqs):
                self._queues[(eid, idx)] = list(seq)

        out: dict[int, int] = {}
        for idx in active_indices:
            q = self._queues[(eid, idx)]
            act = q.pop(0)
            if not q:
                self._queues.pop((eid, idx), None)
            # Clear queue if EndTurn was just played
            if int(obs_list[idx]["action_ints"][act, 0]) == END_TURN:
                self._queues.pop((eid, idx), None)
            out[idx] = act
        return out
