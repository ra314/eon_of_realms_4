"""Parallel game playing for `aokrl.ppo --actors N` (the Polytopia bot's actors and learner).

Each actor is a thread of the learner's process (the default: on this AMD desktop several GPU
processes crashed the driver, aok-rl/LEARNINGS.md "One process on the GPU") or, with
`--actor-processes`, its own process (for machines with several GPUs; not this one), with its own environments, a copy of the policy, the separate
critic and the snapshot pool, on its own device (`--actor-devices`). It plays `--steps`
decisions per environment, computes the advantages with its critic, and sends the chunk to
the learner, then starts the next chunk straight away with the weights it has. So games are
played while the learner trains, and a chunk may come from weights an update or two old
(PPO's ratio is against the policy that played; chunks older than `--max-lag` are dropped).

Decisions travel and wait compressed (zlib level 1: about 4 KB instead of 105 KB each), so
an update in flight next to one in training costs a few hundred MB, not 7 GB.

Limits for a shared machine: `--env-threads` (Rust threads per actor), `--duty` (each process
works at most this share of the time and sleeps the rest), `--min-free-gb` (an actor waits
before a chunk while the machine has less memory available).
"""

from __future__ import annotations

import json
import os
import queue as Q
import random
import signal
import threading
import time
import zlib

import numpy as np
import torch
import torch.multiprocessing as mp

from . import model as M
from .env import MultiEnv
from .memory import TurnMemoryBank

PACK_KEYS = ("cat", "num", "globals", "action_ints", "action_floats")
FULL_KEYS = ("full_cat", "full_num", "full_globals")
STAT_KEYS = ("hidden_refusals", "forced_end_turns", "ai_failures", "agent_commands")
CANCEL_RESEARCH = 13  # aokrl.ppo.CANCEL_RESEARCH
TRADE = 14  # aokrl.ppo.TRADE
END_TURN = 20  # aokrl.ppo.END_TURN
# Item indices for key economy/tech units & buildings (UNIT_ITEMS = 1, BUILDING_ITEMS = 71 in aok-rl/src/action.rs)
_VILLAGER_ITEM = 68
_BLD_TRACK = {76: "frm", 77: "min", 80: "bs", 83: "sw", 85: "uni"}
_RUSH_MIL_BLD_ITEMS = frozenset({72, 73, 79})  # Barracks, Stable, ArcheryRange
_RUSH_ANTI_BOOM_ITEMS = frozenset({84, 86})    # Castle, Wonder
# Macro/Age/Combined-Arms exploiter-only shaping IDs (from encoder)
_MACRO_BLD_ITEMS = frozenset({72, 79, 81})     # Barracks, ArcheryRange, Market
_MACRO_MINE_ITEM = 77                          # Mine
_MACRO_COUNTER_UNITS = frozenset({2, 62})      # Archers, Spearmen
_MACRO_DARK_TECHS = frozenset({117, 118, 139}) # LeatherSoles, Loom, TownScouts
_MACRO_ECO_TECHS = frozenset({87, 100, 112, 142, 145})  # AdvMining, Coinage, HorseCollar, Trading, Wheelbarrow


class RushShaper:
    """Optional exploiter-only early spawn-rush reward shaper (strictly OFF when weight == 0).

    Tracks non-farmable monotonic potentials per (env, seat) from ground-truth v2 observations:
      - Enemy starting TC HP reduction (r <= 28): up to +0.60
      - Closest non-Villager military distance to enemy TC (r <= 18): up to +0.15
      - First Barracks/Stable/ArcheryRange (r <= 12): +0.12 (+0.06 if forward proxy)
      - Early non-Villager military training (r <= 16, cap 6): +0.035 each (+0.21 max)
      - Early non-Villager military attacks within dTC <= 5 (r <= 22, cap 15): +0.020 (+0.015 direct TC)
      - Castle/Wonder anti-boom penalty: -0.25 each
    Paired with --result-scale 2.0 (+2..+4 win vs -2 loss/draw), winning via a fast rush always
    dominates suicidal losses and late Castle booms.
    """

    def __init__(self, n_envs: int):
        self.states: list[dict[int, dict]] = [{} for _ in range(n_envs)]

    def reset_env(self, i: int):
        self.states[i].clear()

    def _init_seat(self, o: dict) -> dict | None:
        cat = o.get("full_cat", o["cat"])
        num = o.get("full_num", o["num"])
        if cat.shape[0] < 3 or num.shape[0] < 30:
            return None
        own_ys, own_xs = np.where((cat[2] == 1) & (num[26] > 0))
        ene_ys, ene_xs = np.where((cat[2] == 1) & (num[28] > 0) & (num[30] > 0))
        tc_locked = len(ene_xs) > 0
        if len(own_xs) == 0:
            own_ys, own_xs = np.where(num[7] > 0)
        if len(ene_xs) == 0:
            ene_ys, ene_xs = np.where(num[9] > 0)
        if len(own_xs) == 0 or len(ene_xs) == 0:
            return None
        ox, oy = int(round(float(own_xs.mean()))), int(round(float(own_ys.mean())))
        ex, ey = int(round(float(ene_xs.mean()))), int(round(float(ene_ys.mean())))
        sdist = max(abs(ox - ex) + abs(oy - ey), 1)
        ene_tiles = frozenset(zip(ene_ys.tolist(), ene_xs.tolist())) if tc_locked else frozenset()
        return {
            "own_tc": (ox, oy),
            "ene_tc": (ex, ey),
            "ene_tc_tiles": ene_tiles,
            "tc_locked": tc_locked,
            "spawn_dist": sdist,
            "min_tc_hp": 1.0,
            "min_mil_dist": sdist,
            "mil_bld_done": False,
            "mil_trn_n": 0,
            "spawn_atk_n": 0,
        }

    def _maybe_lock_tc(self, st: dict, cat: np.ndarray, num: np.ndarray):
        if st["tc_locked"]:
            return
        ene_ys, ene_xs = np.where((cat[2] == 1) & (num[28] > 0) & (num[30] > 0))
        if len(ene_xs) > 0:
            ex, ey = int(round(float(ene_xs.mean()))), int(round(float(ene_ys.mean())))
            ox, oy = st["own_tc"]
            own_ys, own_xs = np.where((cat[2] == 1) & (num[26] > 0))
            if len(own_xs) > 0:
                ox, oy = int(round(float(own_xs.mean()))), int(round(float(own_ys.mean())))
                st["own_tc"] = (ox, oy)
            st["ene_tc"] = (ex, ey)
            st["ene_tc_tiles"] = frozenset(zip(ene_ys.tolist(), ene_xs.tolist()))
            st["tc_locked"] = True
            st["spawn_dist"] = max(abs(ox - ex) + abs(oy - ey), 1)
            st["min_mil_dist"] = min(st["min_mil_dist"], st["spawn_dist"])

    def state_delta(self, i: int, seat: int, o: dict, weight: float) -> float:
        """Non-farmable state-progress shaping (enemy TC HP drop + army march toward enemy TC)."""
        if weight <= 0.0:
            return 0.0
        st = self.states[i].get(seat)
        if st is None:
            st = self._init_seat(o)
            if st is None:
                return 0.0
            self.states[i][seat] = st
            return 0.0
        rnd = int(round(float(o["globals"][9]) * 100.0)) if len(o["globals"]) > 9 else 0
        cat = o.get("full_cat", o["cat"])
        num = o.get("full_num", o["num"])
        self._maybe_lock_tc(st, cat, num)
        bonus = 0.0
        if st["tc_locked"] and rnd <= 28 and st["min_tc_hp"] > 0.0:
            cur_hp = 0.0
            for ty, tx in st["ene_tc_tiles"]:
                if cat[2, ty, tx] == 1 and num[28, ty, tx] > 0:
                    hp = float(num[29, ty, tx]) / 255.0
                    if hp > cur_hp:
                        cur_hp = hp
            if cur_hp < st["min_tc_hp"]:
                bonus += 0.60 * (st["min_tc_hp"] - cur_hp)
                st["min_tc_hp"] = cur_hp
        if rnd <= 18 and st["min_mil_dist"] > 1:
            ys, xs = np.where((num[7] > 0) & (cat[1] > 0) & (cat[1] != _VILLAGER_ITEM))
            if len(xs) > 0:
                ex, ey = st["ene_tc"]
                cur_d = int(np.min(np.abs(xs - ex) + np.abs(ys - ey)))
                if cur_d < st["min_mil_dist"]:
                    bonus += 0.15 * float(st["min_mil_dist"] - cur_d) / float(st["spawn_dist"])
                    st["min_mil_dist"] = cur_d
        return weight * bonus

    def on_win(self, i: int, seat: int, rounds: int, weight: float) -> float:
        """Award remaining enemy-TC destruction bonus on the killing blow if won by r <= 28."""
        if weight <= 0.0 or rounds > 28:
            return 0.0
        st = self.states[i].get(seat)
        if st is None or st["min_tc_hp"] <= 0.0:
            return 0.0
        rem = st["min_tc_hp"]
        st["min_tc_hp"] = 0.0
        return weight * 0.60 * rem

    def action_bonus(self, i: int, seat: int, o: dict, action_idx: int, weight: float) -> float:
        """Capped action shaping: early mil building/training, military spawn raids, Castle/Wonder penalty."""
        if weight <= 0.0:
            return 0.0
        st = self.states[i].get(seat)
        if st is None:
            st = self._init_seat(o)
            if st is None:
                return 0.0
            self.states[i][seat] = st
        ai = o["action_ints"][action_idx]
        act_t, item = int(ai[0]), int(ai[1])
        rnd = int(round(float(o["globals"][9]) * 100.0)) if len(o["globals"]) > 9 else 0
        bonus = 0.0
        if act_t == 5:  # BuildBuilding
            if item in _RUSH_MIL_BLD_ITEMS and rnd <= 12 and not st["mil_bld_done"]:
                bx, by = int(ai[4]), int(ai[5])
                ox, oy = st["own_tc"]
                ex, ey = st["ene_tc"]
                fwd = (abs(bx - ex) + abs(by - ey)) < (abs(bx - ox) + abs(by - oy))
                bonus += 0.18 if fwd else 0.12
                st["mil_bld_done"] = True
            elif item in _RUSH_ANTI_BOOM_ITEMS:
                bonus -= 0.25
        elif act_t == 9:  # TrainUnit
            if item != _VILLAGER_ITEM and rnd <= 16 and st["mil_trn_n"] < 6:
                bonus += 0.035
                st["mil_trn_n"] += 1
        elif act_t == 1:  # Attack
            if rnd <= 22 and st["spawn_atk_n"] < 15:
                ax, ay, tx, ty = int(ai[2]), int(ai[3]), int(ai[4]), int(ai[5])
                cat = o.get("full_cat", o["cat"])
                if 0 <= ay < cat.shape[1] and 0 <= ax < cat.shape[2] and int(cat[1, ay, ax]) != _VILLAGER_ITEM:
                    ex, ey = st["ene_tc"]
                    if (ty, tx) in st["ene_tc_tiles"]:
                        bonus += 0.035
                        st["spawn_atk_n"] += 1
                    elif abs(tx - ex) + abs(ty - ey) <= 5:
                        bonus += 0.020
                        st["spawn_atk_n"] += 1
        return weight * bonus


class MacroShaper:
    """Optional exploiter-only Fast-Age + Eco + Combined-Arms reward shaper (strictly OFF when weight == 0).

    Designed for Cycle 2 Macro Exploiter only (Main Generalist always stays 100% pure RL):
      - One-shot age-up tempo bonuses (only when advancing above episode's starting age):
          * Feudal: +0.35 * max(0.25, 1 - max(0, r - 11) / 14)
          * Castle: +0.45 * max(0.25, 1 - max(0, r - 21) / 18)
          * Imperial: +0.25
      - Strictly one-shot (non-farmable) building/unit/tech discovery bonuses:
          * First Barracks / ArcheryRange / Market: +0.06 each
          * Up to 5 Mines by r <= 16: +0.03 each (+0.15 cap)
          * First Spearmen / Archers trained: +0.05 each
          * Dark techs by r <= 10 (Loom/TownScouts/LeatherSoles): +0.04 each (+0.12 cap)
          * Feudal eco techs by r <= 22 (Wheelbarrow/AdvMining/HorseCollar/Trading/Coinage, cap 4): +0.04 each (+0.16 cap)
    """

    def __init__(self, n_envs: int):
        self.states: list[dict[int, dict]] = [{} for _ in range(n_envs)]

    def reset_env(self, i: int):
        self.states[i].clear()

    @staticmethod
    def _age_of(o: dict) -> int:
        g = o["globals"]
        return int(np.argmax(g[12:16])) if len(g) >= 16 else 0

    def _get_or_init(self, i: int, seat: int, o: dict) -> dict:
        st = self.states[i].get(seat)
        if st is None:
            st = {
                "max_age": self._age_of(o),
                "blds": set(),
                "mines": 0,
                "units": set(),
                "dark_techs": set(),
                "eco_techs": set(),
            }
            self.states[i][seat] = st
        return st

    def state_delta(self, i: int, seat: int, o: dict, weight: float) -> float:
        if weight <= 0.0:
            return 0.0
        st = self._get_or_init(i, seat, o)
        cur_age = self._age_of(o)
        if cur_age <= st["max_age"]:
            return 0.0
        rnd = int(round(float(o["globals"][9]) * 100.0)) if len(o["globals"]) > 9 else 0
        bonus = 0.0
        for a in range(st["max_age"] + 1, cur_age + 1):
            if a == 1:
                bonus += 0.35 * max(0.25, 1.0 - max(0, rnd - 11) / 14.0)
            elif a == 2:
                bonus += 0.45 * max(0.25, 1.0 - max(0, rnd - 21) / 18.0)
            elif a == 3:
                bonus += 0.25
        st["max_age"] = cur_age
        return weight * bonus

    def action_bonus(self, i: int, seat: int, o: dict, action_idx: int, weight: float) -> float:
        if weight <= 0.0:
            return 0.0
        st = self._get_or_init(i, seat, o)
        ai = o["action_ints"][action_idx]
        act_t, item = int(ai[0]), int(ai[1])
        rnd = int(round(float(o["globals"][9]) * 100.0)) if len(o["globals"]) > 9 else 0
        bonus = 0.0
        if act_t == 5:  # BuildBuilding
            if item in _MACRO_BLD_ITEMS and item not in st["blds"]:
                st["blds"].add(item)
                bonus += 0.06
            elif item == _MACRO_MINE_ITEM and rnd <= 16 and st["mines"] < 5:
                st["mines"] += 1
                bonus += 0.03
        elif act_t == 9:  # TrainUnit
            if item in _MACRO_COUNTER_UNITS and item not in st["units"]:
                st["units"].add(item)
                bonus += 0.05
        elif act_t == 12:  # StartResearch
            if item in _MACRO_DARK_TECHS and rnd <= 10 and item not in st["dark_techs"]:
                st["dark_techs"].add(item)
                bonus += 0.04
            elif item in _MACRO_ECO_TECHS and rnd <= 22 and item not in st["eco_techs"] and len(st["eco_techs"]) < 4:
                st["eco_techs"].add(item)
                bonus += 0.04
        return weight * bonus


def linear_schedule(update: int, start: float, end: float | None, end_u: int, start_u: int = 1) -> float:
    """Linearly interpolates `start -> end` over `[start_u, end_u]`, clamped to `end` past `end_u`."""
    if end is None or end_u <= start_u:
        return float(start)
    if update <= start_u:
        return float(start)
    if update >= end_u:
        return float(end)
    frac = (update - start_u) / float(end_u - start_u)
    return float(start + frac * (end - start))


def score_shaping_weight(update: int, start: float, end_u: int) -> float:
    """Linearly decays dense score-potential shaping from `start` at u1 to strictly 0.0 at u >= end_u."""
    if start <= 0.0 or end_u <= 0 or update >= end_u:
        return 0.0
    if end_u <= 1:
        return 0.0
    return float(start * (end_u - max(update, 1)) / float(end_u - 1))


def score_globals_base(spec: dict) -> int | None:
    """Index where the 10 score globals begin (`[own 5, enemy 5] / 1000.0`), or None if absent."""
    if not spec.get("score_globals"):
        return None
    tail = 10 + (7 if spec.get("mode_globals") else 0) + (7 if spec.get("option_globals") else 0)
    base = int(spec["globals"]) - tail
    return base if base >= 0 else None


def obs_score_margin(obs: dict, score_base: int | None) -> float:
    """Own minus leading enemy total score in thousands, from `obs['globals']`."""
    if score_base is None:
        return 0.0
    g = obs["globals"]
    return float(g[score_base + 4] - g[score_base + 9])


def pack(o: dict, full: bool, mem_packed: tuple | None = None) -> dict:
    """The arrays the learner needs, zlib-compressed: {key: (dtype, shape, bytes)}."""
    out = {k: (o[k].dtype.str, o[k].shape, zlib.compress(np.ascontiguousarray(o[k]).tobytes(), 1))
           for k in PACK_KEYS + (FULL_KEYS if full else ())}
    if "mem_hist" in o:
        if mem_packed is not None:
            out["mem_hist"] = mem_packed
        else:
            mh = np.ascontiguousarray(o["mem_hist"])
            out["mem_hist"] = (mh.dtype.str, mh.shape, zlib.compress(mh.tobytes(), 1))
        out["mem_len"] = int(o.get("mem_len", 0))
    return out


def pack_critic_obs(obs_packed_or_raw: dict, critic_full: bool) -> dict:
    """Minimal observation dict kept in `--critic-replay` (drops actions and turn memory)."""
    if critic_full:
        return {k: obs_packed_or_raw[k] for k in FULL_KEYS if k in obs_packed_or_raw}
    return {k: obs_packed_or_raw[k] for k in ("cat", "num", "globals") if k in obs_packed_or_raw}


def unpack(p: dict) -> dict:
    return {k: np.frombuffer(zlib.decompress(v[2]), v[0]).reshape(v[1]) if isinstance(v, tuple) else v
            for k, v in p.items()}


def is_packed(o: dict) -> bool:
    return isinstance(o.get("cat", o.get("full_cat")), tuple)


def mem_available_gb() -> float:
    with open("/proc/meminfo") as f:
        for line in f:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) / 2**20
    return float("inf")


class Duty:
    """Keeps a process busy at most `share` of the time: after each slice of work, sleeps in
    proportion (`--duty`; 1 never sleeps)."""

    def __init__(self, share: float):
        self.share = share
        self.t = time.perf_counter()
        self.slept = 0.0

    def rest(self):
        now = time.perf_counter()
        if self.share < 1:
            s = (now - self.t) * (1 - self.share) / self.share
            time.sleep(s)
            self.slept += s
            now = time.perf_counter()
        self.t = now


def split_envs(parts: list[tuple[str, int]], n: int) -> list[list[tuple[str, int]]]:
    """Each opponent's environments dealt out across `n` actors, round robin."""
    out = [[] for _ in range(n)]
    k = 0
    for o, c in parts:
        share = [0] * n
        for _ in range(c):
            share[k % n] += 1
            k += 1
        for r in range(n):
            if share[r]:
                out[r].append((o, share[r]))
    if any(not p for p in out):
        raise SystemExit(f"--actors {n}: more actors than environments")
    return out


def _state(shared: dict, lock) -> tuple[dict, dict | None]:
    with lock:
        return ({k: v.clone() for k, v in shared["net"].items()},
                None if shared["critic"] is None else {k: v.clone() for k, v in shared["critic"].items()})


def _cpu(state: dict) -> dict:
    if "__state__" in state:
        return {**state, "__state__": {k: v.detach().cpu() for k, v in state["__state__"].items()}}
    return {k: v.detach().cpu() for k, v in state.items()}


def actor_main(rank: int, a, config: dict, parts: list[tuple[str, int]], seed: int, shared: dict, lock,
               version, out_q, ctrl_q, pool_states: list, games: list | None, parent: int):
    """One actor's loop (see the module docstring); `a` is aokrl.ppo's arguments."""
    from .ppo import act_sized, by_size, gae  # here: ppo imports this module

    if parent is not None:  # a process (--actor-processes); threads share the learner's settings
        signal.signal(signal.SIGINT, signal.SIG_IGN)  # the learner stops the actors
        torch.set_num_threads(1)
    devs = a.actor_devices.split(",") if a.actor_devices else [a.device]
    device = M.pick_device(devs[rank % len(devs)])
    rng = random.Random(seed)
    torch.manual_seed(seed)
    env = MultiEnv([({**config, "seats": ["agent", "agent"] if o == "self" else ["agent", o]}, c) for o, c in parts],
                   seed=seed, threads=a.env_threads or None)
    n = env.num_envs
    opp_of = [o for o, c in parts for _ in range(c)]
    is_self = [o == "self" for o in opp_of]
    net = M.build(shared["spec"], **shared["hparams"]).to(device).eval()
    critic = None
    if shared["critic"] is not None:
        critic = M.build(shared["cspec"], **shared["chparams"]).to(device).eval()
    have = -1

    def load_weights():
        nonlocal have
        v = version.value
        if v != have:
            ns, cs = _state(shared, lock)
            net.load_state_dict(ns)
            if critic is not None:
                critic.load_state_dict(cs)
            have = v

    def pool_model(e):
        if "__state__" in e:
            m = M.build(e["__spec__"], **e["__hparams__"]).to(device)
            m.load_state_dict(e["__state__"])
        else:
            m = M.build(shared["spec"], **shared["hparams"]).to(device)
            m.load_state_dict(e)
        return m.eval()

    pool = [pool_model(e) for e in pool_states]
    mem_len = int(getattr(net, "mem_len", 0) or max((int(getattr(m, "mem_len", 0)) for m in pool), default=0))
    use_mem = mem_len > 0
    mem_bank = TurnMemoryBank(mem_len=mem_len or 32)
    score_base = score_globals_base(shared["spec"])
    shaping_state: list[dict[int, list[float]]] = [{} for _ in range(n)]
    terr_state: list[dict[int, list[float]]] = [{} for _ in range(n)]
    rush_shaper = RushShaper(n)
    macro_shaper = MacroShaper(n)
    learner_seat = [0] * n
    opponent = [None] * n
    open_tr = [{} for _ in range(n)]
    complete = [{} for _ in range(n)]
    replay_starts = []
    replay_share = float(getattr(a, "replay_start_share", 0.0) or 0.0)
    if getattr(a, "replay_starts", None) and replay_share > 0.0:
        with open(a.replay_starts) as rf:
            replay_starts = json.load(rf)
        if rank == 0:
            print(f"actor 0: loaded {len(replay_starts)} replay start states (share={replay_share:.2f})", flush=True)

    def learning(i, seat):
        return seat == learner_seat[i] or (is_self[i] and opponent[i] is None)

    def new_episode(i, o):
        mem_bank.reset_env(i)
        shaping_state[i].clear()
        terr_state[i].clear()
        rush_shaper.reset_env(i)
        macro_shaper.reset_env(i)
        if is_self[i]:
            learner_seat[i] = a.agent_side - 1 if a.agent_side > 0 else rng.randrange(2)
            opponent[i] = None if rng.random() < a.latest_prob else rng.randrange(len(pool))
        else:
            learner_seat[i] = o["seat"]

    def cobs(o):
        if not a.critic_full:
            return o
        return {"cat": o["full_cat"], "num": o["full_num"], "globals": o["full_globals"]}

    # Games a save left under way: each to an environment with the same opponent.
    snaps, keep = [None] * n, {}
    if games:
        queue = {}
        for g in games:
            queue.setdefault(g["opponent"], []).append(g)
        for i in range(n):
            if queue.get(opp_of[i]):
                g = queue[opp_of[i]].pop()
                if g["pool"] is None or g["pool"] < len(pool):
                    snaps[i], keep[i] = g["snapshot"], g
    if any(s is not None for s in snaps):
        obs, errors = env.restore(snaps)
    elif replay_starts and replay_share > 0.0:
        init_snaps = [rng.choice(replay_starts) if (not opp_of[i].startswith("hybrid:") and rng.random() < replay_share) else None for i in range(n)]
        if any(s is not None for s in init_snaps):
            obs, errors = env.restore(init_snaps)
        else:
            obs, errors = env.reset(), [None] * n
    else:
        obs, errors = env.reset(), [None] * n
    for i, o in enumerate(obs):
        if i in keep and not errors[i]:
            learner_seat[i], opponent[i] = keep[i]["learner_seat"], keep[i]["pool"]
            if use_mem:
                mem_bank.restore_env(i, keep[i].get("memory"))
            if keep[i].get("shaping"):
                shaping_state[i] = {int(s_): list(v_) for s_, v_ in keep[i]["shaping"].items()}
            if keep[i].get("terr_shaping"):
                terr_state[i] = {int(s_): list(v_) for s_, v_ in keep[i]["terr_shaping"].items()}
        else:
            new_episode(i, o)
    if replay_starts and replay_share > 0.0:
        q0 = [(i, rng.choice(replay_starts)) for i in range(n)
              if not opp_of[i].startswith("hybrid:") and rng.random() < replay_share]
        if q0:
            env.queue_starts(q0)
    resumed = sum(1 for i in keep if not errors[i])
    games_path = os.path.join(a.out, f"actor{rank}-games.pt")

    def save_games():
        gs = []
        for i, s in enumerate(env.snapshot()):
            if s is not None:
                entry = {"opponent": opp_of[i], "learner_seat": learner_seat[i], "pool": opponent[i], "snapshot": s}
                if use_mem:
                    entry["memory"] = mem_bank.export_env(i)
                if shaping_state[i]:
                    entry["shaping"] = {int(st_): list(v_) for st_, v_ in shaping_state[i].items()}
                if terr_state[i]:
                    entry["terr_shaping"] = {int(st_): list(v_) for st_, v_ in terr_state[i].items()}
                gs.append(entry)
        torch.save({"update": have, "games": gs}, games_path + ".tmp")
        os.replace(games_path + ".tmp", games_path)

    def control() -> bool:
        """Handles the learner's messages; False to stop."""
        nonlocal pool, use_mem
        while True:
            try:
                msg = ctrl_q.get_nowait()
            except Q.Empty:
                return parent is None or os.getppid() == parent
            if msg[0] == "pool":
                pool = [pool_model(e) for e in msg[1]]
                if not use_mem and any(getattr(m, "mem_len", 0) > 0 for m in pool):
                    use_mem = True
                for i in range(n):
                    if opponent[i] is not None and opponent[i] >= len(pool):
                        opponent[i] = None
            elif msg[0] == "save":
                save_games()
            elif msg[0] == "stop":
                save_games()
                return False

    duty = Duty(a.duty)
    first = True
    while control():
        waited = time.perf_counter()
        warned = False
        while mem_available_gb() < a.min_free_gb:
            if not warned:
                print(f"actor {rank}: {mem_available_gb():.1f} GB available, below --min-free-gb "
                      f"{a.min_free_gb}; waiting", flush=True)
                warned = True
            time.sleep(5)
            if not control():
                return
        ram_wait = time.perf_counter() - waited
        load_weights()
        cur_u = max(int(have) + 1, 1)
        cur_ipf = linear_schedule(
            cur_u,
            getattr(a, "item_prior_floor", 0.0),
            getattr(a, "item_prior_floor_end", None),
            getattr(a, "item_prior_floor_end_u", 0),
        )
        cur_shaping_w = score_shaping_weight(
            cur_u,
            getattr(a, "score_shaping_start", 0.0),
            getattr(a, "score_shaping_end_u", 0),
        )
        cur_terr_w = linear_schedule(
            cur_u,
            getattr(a, "territory_shaping_start", 0.0),
            getattr(a, "territory_shaping_end", 0.0),
            getattr(a, "territory_shaping_end_u", 0),
        )
        cur_terr_hold_w = linear_schedule(
            cur_u,
            getattr(a, "territory_hold_start", 0.0),
            getattr(a, "territory_hold_end", 0.0),
            getattr(a, "territory_hold_end_u", 0),
        )
        cur_rush_w = linear_schedule(
            cur_u,
            getattr(a, "rush_shaping", 0.0),
            getattr(a, "rush_shaping_end", None),
            getattr(a, "rush_shaping_end_u", 0),
        )
        cur_macro_w = linear_schedule(
            cur_u,
            getattr(a, "macro_shaping", 0.0),
            getattr(a, "macro_shaping_end", None),
            getattr(a, "macro_shaping_end_u", 0),
        )
        t0 = time.perf_counter()
        tm = dict.fromkeys(("policy", "critic", "pool", "env"), 0.0)
        episodes, attack = [], []
        eco_d10, eco_d20, eco_end = [], [], []
        macro = {"trn": 0, "vil": 0, "mil": 0, "bld": 0, "res": 0, "age": 0,
                 "frm": 0, "min": 0, "sw": 0, "bs": 0, "uni": 0}
        stats = dict.fromkeys(STAT_KEYS, 0)
        collected = steps = 0
        duty.slept, duty.t = 0.0, time.perf_counter()
        while collected < a.steps * n:
            steps += 1
            replay_q = []
            for i, o in enumerate(obs):
                end = o["ended"]
                if end is None:
                    continue
                me = learner_seat[i]
                capped = end["winner"] is None and a.cap_bootstrap
                for seat, tr in open_tr[i].items():
                    tr["reward"] += end["rewards"][seat]
                    if cur_rush_w > 0.0 and end["winner"] == seat:
                        tr["reward"] += rush_shaper.on_win(i, seat, int(end["rounds"]), cur_rush_w)
                    if seat in shaping_state[i]:
                        tr["reward"] -= shaping_state[i][seat][1]
                    if seat in terr_state[i] and not getattr(a, "territory_no_takeback", False):
                        tr["reward"] -= terr_state[i][seat][1]
                    if capped:
                        tr["next_value"], tr["done"], tr["cut"] = tr["value"], False, True
                    else:
                        tr["next_value"], tr["done"] = 0.0, True
                    complete[i].setdefault(seat, []).append(tr)
                open_tr[i] = {}
                w = end["winner"]
                result = 0 if w is None else (1 if w == me else -1)
                order = "first" if end.get("first", 0) == me else "second"
                sc = end["scores"]
                episodes.append({
                    "opponent": opp_of[i], "scenario": end["scenario"], "result": result, "rounds": end["rounds"],
                    "case": f"{opp_of[i]}|{end['map']}|side {end['positions'][me] + 1}|{order}",
                    "margin": sc[me] - max(x for k, x in enumerate(sc) if k != me)})
                tr_str = end.get("trace")
                if tr_str:
                    try:
                        me_rows = [r_ for r_ in json.loads(tr_str) if r_["player"] == me]
                        if me_rows:
                            eco_end.append(float(me_rows[-1]["income"]))
                            for rt, dst in ((10, eco_d10), (20, eco_d20)):
                                rr = next((r_ for r_ in me_rows if r_["round"] == rt), None)
                                if rr is not None:
                                    dst.append(float(rr["income"]))
                    except Exception:
                        pass
                for k in STAT_KEYS:
                    stats[k] += end["stats"][k]
                new_episode(i, o)
                if replay_starts and replay_share > 0.0 and not opp_of[i].startswith("hybrid:") and rng.random() < replay_share:
                    replay_q.append((i, rng.choice(replay_starts)))
            if replay_q:
                env.queue_starts(replay_q)

            if use_mem:
                for i, o in enumerate(obs):
                    mem_bank.attach(i, o)

            actions = np.zeros(n, np.int64)
            mine = [i for i in range(n) if learning(i, obs[i]["seat"])]
            if mine:
                tq = time.perf_counter()
                act, logp, pv = act_sized(net, [obs[i] for i in mine], device, item_prior_floor=cur_ipf)
                tm["policy"] += time.perf_counter() - tq
                v = pv
                if critic is not None:
                    tq = time.perf_counter()
                    co = [cobs(obs[i]) for i in mine]
                    v = np.zeros(len(mine), np.float32)
                    with torch.no_grad(), M.autocast(device):
                        for idx in by_size(co):
                            v[idx] = critic.state_value(M.collate_state([co[j] for j in idx], device)).float().cpu().numpy()
                    tm["critic"] += time.perf_counter() - tq
                for j, i in enumerate(mine):
                    o = obs[i]
                    seat = o["seat"]
                    if cur_shaping_w > 0.0 or seat in shaping_state[i]:
                        m_sc = obs_score_margin(o, score_base)
                        if seat in shaping_state[i]:
                            delta_sc = cur_shaping_w * (m_sc - shaping_state[i][seat][0])
                            shaping_state[i][seat][0] = m_sc
                            shaping_state[i][seat][1] += delta_sc
                        else:
                            delta_sc = 0.0
                            shaping_state[i][seat] = [m_sc, 0.0]
                    else:
                        delta_sc = 0.0
                    if cur_terr_w > 0.0 or seat in terr_state[i]:
                        phi_t = float(o.get("territory_phi", 0.0))
                        if seat in terr_state[i]:
                            delta_t = cur_terr_w * (phi_t - terr_state[i][seat][0])
                            terr_state[i][seat][0] = phi_t
                            terr_state[i][seat][1] += delta_t
                        else:
                            delta_t = 0.0
                            terr_state[i][seat] = [phi_t, 0.0]
                    else:
                        delta_t = 0.0
                    if seat in open_tr[i]:
                        tr = open_tr[i][seat]
                        delta_rush = rush_shaper.state_delta(i, seat, o, cur_rush_w) if cur_rush_w > 0.0 else 0.0
                        delta_macro = macro_shaper.state_delta(i, seat, o, cur_macro_w) if cur_macro_w > 0.0 else 0.0
                        tr["reward"] += o["reward"] + delta_sc + delta_t + delta_rush + delta_macro
                        tr["next_value"], tr["done"] = float(v[j]), False
                        complete[i].setdefault(seat, []).append(tr)
                    else:
                        if cur_rush_w > 0.0:
                            rush_shaper.state_delta(i, seat, o, cur_rush_w)
                        if cur_macro_w > 0.0:
                            macro_shaper.state_delta(i, seat, o, cur_macro_w)
                    types = o["action_ints"][:, 0]
                    act_t = int(types[act[j]])
                    if act_t == 9:
                        macro["trn"] += 1
                        if int(o["action_ints"][act[j], 1]) == _VILLAGER_ITEM:
                            macro["vil"] += 1
                        else:
                            macro["mil"] += 1
                    elif act_t == 5:
                        macro["bld"] += 1
                        bk = _BLD_TRACK.get(int(o["action_ints"][act[j], 1]))
                        if bk is not None:
                            macro[bk] += 1
                    elif act_t == 12:
                        macro["res"] += 1
                    elif act_t == 15:
                        macro["age"] += 1
                    is_et = act_t == END_TURN
                    step_r = 0.0 if is_et else -getattr(a, "step_penalty", 0.0)
                    if is_et and cur_terr_hold_w > 0.0:
                        step_r += cur_terr_hold_w * float(o.get("territory_phi", 0.0))
                    if act_t == CANCEL_RESEARCH:
                        step_r -= getattr(a, "cancel_research_penalty", 0.0)
                    elif act_t == TRADE:
                        step_r -= getattr(a, "trade_penalty", 0.0)
                    if cur_rush_w > 0.0:
                        step_r += rush_shaper.action_bonus(i, seat, o, int(act[j]), cur_rush_w)
                    if cur_macro_w > 0.0:
                        step_r += macro_shaper.action_bonus(i, seat, o, int(act[j]), cur_macro_w)
                    mem_packed = mem_bank.get(i, seat).packed_hist() if use_mem else None
                    open_tr[i][seat] = {"obs": pack(o, a.critic_full, mem_packed=mem_packed), "action": int(act[j]), "logp": float(logp[j]),
                                        "value": float(v[j]),
                                        "policy_value": float(pv[j]),
                                        "reward": step_r,
                                        "expert": int(o["expert"]),
                                        "et": is_et,
                                        "area": int(o["cat"].shape[1] * o["cat"].shape[2])}
                    if (types == 1).any():
                        attack.append(int(types[act[j]] == 1))
                    actions[i] = act[j]
                collected += len(mine)
            others = [i for i in range(n) if not learning(i, obs[i]["seat"])]
            groups: dict = {}
            for i in others:
                groups.setdefault(opponent[i], []).append(i)
            tq = time.perf_counter()
            for k, idx in groups.items():
                m = net if k is None else pool[k]
                act_o, _, _ = act_sized(m, [obs[i] for i in idx], device)
                actions[idx] = act_o
            tm["pool"] += time.perf_counter() - tq
            if use_mem:
                for i in range(n):
                    mem_bank.on_action(i, obs[i], int(actions[i]))
            tq = time.perf_counter()
            obs = env.step(actions)
            tm["env"] += time.perf_counter() - tq
            duty.rest()

        batch = []
        for i in range(n):
            for trs in complete[i].values():
                gae(trs, a.gamma, a.lam, a.turn_gae)
                batch.extend(trs)
            complete[i] = {}
        info = {"rank": rank, "episodes": episodes, "attack": attack, "stats": stats, "steps": steps,
                "eco_d10": eco_d10, "eco_d20": eco_d20, "eco_end": eco_end, "macro": macro,
                "collect_s": time.perf_counter() - t0, "slept_s": duty.slept, "ram_wait_s": ram_wait,
                **{f"collect_{k}_s": v_ for k, v_ in tm.items()}}
        if first:
            info["resumed_games"], first = resumed, False
        stopping = False
        while True:
            try:
                out_q.put((rank, have, batch, info), timeout=5)
                break
            except Q.Full:
                if not control():
                    stopping = True
                    break
        if stopping:
            break
    if hasattr(out_q, "cancel_join_thread"):
        out_q.cancel_join_thread()


class Actors:
    """The learner's side: starts the actors, shares the weights, gathers their chunks."""

    def __init__(self, a, config: dict, parts: list[tuple[str, int]], net, critic, pool_states: list,
                 games: list | None, games_in_actors: bool, start: int, seed: int):
        self.a, self.n = a, a.actors
        procs = a.actor_processes
        ctx = mp.get_context("spawn") if procs else None
        self.shared = {
            "spec": net.spec, "hparams": net.hparams,
            "net": {k: v.detach().cpu().clone().share_memory_() for k, v in net.state_dict().items()},
            "critic": None if critic is None else
            {k: v.detach().cpu().clone().share_memory_() for k, v in critic.state_dict().items()},
            "cspec": None if critic is None else critic.spec, "chparams": None if critic is None else critic.hparams}
        self.lock = ctx.Lock() if procs else threading.Lock()
        self.version = ctx.Value("q", start) if procs else _Value(start)
        self.out = ctx.Queue(maxsize=self.n) if procs else Q.Queue(maxsize=self.n)
        self.ctrl = [ctx.Queue() if procs else Q.Queue() for _ in range(self.n)]
        split = split_envs(parts, self.n)
        pool_cpu = [_cpu(e) for e in pool_states]
        self.procs = []
        for r in range(self.n):
            g = None
            if games_in_actors:
                path = os.path.join(a.out, f"actor{r}-games.pt")
                if os.path.exists(path) and not a.fresh_games:
                    g = torch.load(path, weights_only=False)["games"]
            elif games:
                g = games[r::self.n]
            args = (r, a, config, split[r], seed + 7_777_777 * (r + 1), self.shared, self.lock,
                    self.version, self.out, self.ctrl[r], pool_cpu, g, os.getpid() if procs else None)
            p = (ctx.Process if procs else threading.Thread)(target=actor_main, daemon=True,
                                                             name=f"aokrl-actor{r}", args=args)
            p.start()
            self.procs.append(p)
        print(f"{self.n} actor {'processes' if procs else 'threads'}: " + "; ".join(f"{r} {sum(c for _, c in s)} envs" for r, s in enumerate(split)),
              flush=True)

    def check(self):
        dead = [r for r, p in enumerate(self.procs) if not p.is_alive()]
        if dead:
            raise SystemExit(f"actor {dead[0]} died (exit code {getattr(self.procs[dead[0]], 'exitcode', '-')})")

    def gather(self, need: int, update: int):
        """Chunks until `need` decisions: (batch, infos, decisions dropped as too old, seconds waited)."""
        t0 = time.perf_counter()
        batch, infos, dropped = [], [], 0
        while len(batch) < need:
            try:
                r, ver, trs, info = self.out.get(timeout=30)
            except Q.Empty:
                self.check()
                continue
            info["lag"] = update - 1 - ver
            if info["lag"] > self.a.max_lag:
                dropped += len(trs)
                continue
            batch.extend(trs)
            infos.append(info)
        return batch, infos, dropped, time.perf_counter() - t0

    def publish(self, net, critic, update: int):
        with self.lock:
            for k, v in net.state_dict().items():
                self.shared["net"][k].copy_(v.detach())
            if critic is not None:
                for k, v in critic.state_dict().items():
                    self.shared["critic"][k].copy_(v.detach())
            self.version.value = update

    def send(self, msg):
        for q in self.ctrl:
            q.put(msg)

    def set_pool(self, pool_states: list):
        self.send(("pool", [_cpu(e) for e in pool_states]))

    def stop(self, timeout: float = 600):
        """Asks the actors to save their games and stop; waits (draining their chunks), then ends any left."""
        self.send(("stop",))
        end = time.time() + timeout
        while any(p.is_alive() for p in self.procs) and time.time() < end:
            try:
                self.out.get(timeout=1)
            except Q.Empty:
                pass
        for p in self.procs:
            if p.is_alive() and hasattr(p, "terminate"):
                p.terminate()
            p.join(5)


class _Value:
    """`multiprocessing.Value`'s `.value` for actor threads."""

    def __init__(self, v):
        self.value = v
