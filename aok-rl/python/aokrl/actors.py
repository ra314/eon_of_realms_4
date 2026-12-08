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

PACK_KEYS = ("cat", "num", "globals", "action_ints", "action_floats")
FULL_KEYS = ("full_cat", "full_num", "full_globals")
STAT_KEYS = ("hidden_refusals", "forced_end_turns", "ai_failures", "agent_commands")
CANCEL_RESEARCH = 13  # aokrl.ppo.CANCEL_RESEARCH
END_TURN = 20  # aokrl.ppo.END_TURN


def pack(o: dict, full: bool) -> dict:
    """The arrays the learner needs, zlib-compressed: {key: (dtype, shape, bytes)}."""
    return {k: (o[k].dtype.str, o[k].shape, zlib.compress(np.ascontiguousarray(o[k]).tobytes(), 1))
            for k in PACK_KEYS + (FULL_KEYS if full else ())}


def unpack(p: dict) -> dict:
    return {k: np.frombuffer(zlib.decompress(v[2]), v[0]).reshape(v[1]) if isinstance(v, tuple) else v
            for k, v in p.items()}


def is_packed(o: dict) -> bool:
    return isinstance(o.get("cat"), tuple)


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
    learner_seat = [0] * n
    opponent = [None] * n
    open_tr = [{} for _ in range(n)]
    complete = [{} for _ in range(n)]

    def learning(i, seat):
        return seat == learner_seat[i] or (is_self[i] and opponent[i] is None)

    def new_episode(i, o):
        if is_self[i]:
            learner_seat[i] = a.agent_side - 1 if a.agent_side > 0 else rng.randrange(2)
            opponent[i] = None if rng.random() < a.latest_prob else rng.randrange(len(pool))
        else:
            learner_seat[i] = o["seat"]

    def cobs(o):
        if not a.critic_full:
            return o
        return {"cat": o["full_cat"], "num": o["full_num"], "globals": o["full_globals"],
                "action_ints": o["action_ints"], "action_floats": o["action_floats"]}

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
    else:
        obs, errors = env.reset(), [None] * n
    for i, o in enumerate(obs):
        if i in keep and not errors[i]:
            learner_seat[i], opponent[i] = keep[i]["learner_seat"], keep[i]["pool"]
        else:
            new_episode(i, o)
    resumed = sum(1 for i in keep if not errors[i])
    games_path = os.path.join(a.out, f"actor{rank}-games.pt")

    def save_games():
        gs = [{"opponent": opp_of[i], "learner_seat": learner_seat[i], "pool": opponent[i], "snapshot": s}
              for i, s in enumerate(env.snapshot()) if s is not None]
        torch.save({"update": have, "games": gs}, games_path + ".tmp")
        os.replace(games_path + ".tmp", games_path)

    def control() -> bool:
        """Handles the learner's messages; False to stop."""
        nonlocal pool
        while True:
            try:
                msg = ctrl_q.get_nowait()
            except Q.Empty:
                return parent is None or os.getppid() == parent
            if msg[0] == "pool":
                pool = [pool_model(e) for e in msg[1]]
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
        t0 = time.perf_counter()
        tm = dict.fromkeys(("policy", "critic", "pool", "env"), 0.0)
        episodes, attack = [], []
        stats = dict.fromkeys(STAT_KEYS, 0)
        collected = steps = 0
        duty.slept, duty.t = 0.0, time.perf_counter()
        while collected < a.steps * n:
            steps += 1
            for i, o in enumerate(obs):
                end = o["ended"]
                if end is None:
                    continue
                me = learner_seat[i]
                capped = end["winner"] is None and a.cap_bootstrap
                for seat, tr in open_tr[i].items():
                    tr["reward"] += end["rewards"][seat]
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
                for k in STAT_KEYS:
                    stats[k] += end["stats"][k]
                new_episode(i, o)

            actions = np.zeros(n, np.int64)
            mine = [i for i in range(n) if learning(i, obs[i]["seat"])]
            if mine:
                tq = time.perf_counter()
                act, logp, v = act_sized(net, [obs[i] for i in mine], device)
                tm["policy"] += time.perf_counter() - tq
                if critic is not None:
                    tq = time.perf_counter()
                    co = [cobs(obs[i]) for i in mine]
                    v = np.zeros(len(mine), np.float32)
                    with torch.no_grad(), M.autocast(device):
                        for idx in by_size(co):
                            v[idx] = critic.state_value(M.collate([co[j] for j in idx], device)).float().cpu().numpy()
                    tm["critic"] += time.perf_counter() - tq
                for j, i in enumerate(mine):
                    o = obs[i]
                    seat = o["seat"]
                    if seat in open_tr[i]:
                        tr = open_tr[i][seat]
                        tr["reward"] += o["reward"]
                        tr["next_value"], tr["done"] = float(v[j]), False
                        complete[i].setdefault(seat, []).append(tr)
                    types = o["action_ints"][:, 0]
                    act_t = int(types[act[j]])
                    is_et = act_t == END_TURN
                    step_r = 0.0 if is_et else -getattr(a, "step_penalty", 0.0)
                    if act_t == CANCEL_RESEARCH:
                        step_r -= getattr(a, "cancel_research_penalty", 0.0)
                    open_tr[i][seat] = {"obs": pack(o, a.critic_full), "action": int(act[j]), "logp": float(logp[j]),
                                        "value": float(v[j]),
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
