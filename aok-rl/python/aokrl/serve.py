"""Plays the game's RL seats (ARCHITECTURE.md §14.14): the game starts this sidecar, connects,
and sends one decision at a time; the answer is the action the checkpoint samples, as in the
benchmark (so a seat plays at the rating it was given).

    python -m aokrl.serve --port PORT [--device cuda] [--search-k 1] [--critic PATH]

Wire format (aok-gdext/src/rl.rs): a JSON header line `{"model", "cat": [C, H, W], "num":
[N, H, W], "globals": G, "actions": A, "ints": I, "floats": F}`, then the arrays back to back
(`cat` and `num` as uint8, `globals` and `action_floats` as little-endian float32,
`action_ints` as little-endian int16). When live turn search is enabled (`search_k > 1`), the
header also includes `"seat"`, `"search_k"`, optional `"critic"`, and `"search_state_bytes": N`,
followed immediately by `N` bytes of `PolicySeat::export_search_state` (strictly fog-honest).
The answer is `{"action": k, "seconds": s, "plan": null}` or `{"error": "..."}`; while a turn
search runs, lines of `{"progress": 0..1}` come before it. `seconds` is the time spent on this
decision, without loading checkpoints. `plan` is set when the turn was searched for it:
`{"reason", "seconds"}`, `reason` being "turn start", "surprise" (with `new_units` and
`new_buildings`, the [x, y] tiles of the enemies that came into sight), "illegal" (the next
planned order was no longer possible) or "plan used up".
The sidecar serves one game and exits when it disconnects.
"""
from __future__ import annotations

import argparse
import json
import os
import socket
import time
from typing import Any, Callable

import numpy as np
import torch

from . import model as M
from . import search as S
from .memory import TurnMemory


def read_decision(f, h: dict[str, Any]) -> tuple[dict[str, Any], bytes | None]:
    """The observation dict `model.collate` takes, plus optional fog-honest search state bytes."""
    sizes = {
        "cat": (np.dtype(np.uint8), h["cat"]),
        "num": (np.dtype(np.uint8), h["num"]),
        "globals": (np.dtype("<f4"), [h["globals"]]),
        "action_ints": (np.dtype("<i2"), [h["actions"], h["ints"]]),
        "action_floats": (np.dtype("<f4"), [h["actions"], h["floats"]]),
    }
    obs: dict[str, Any] = {}
    for name, (dtype, shape) in sizes.items():
        n = int(np.prod(shape)) * dtype.itemsize
        buf = f.read(n)
        if len(buf) != n:
            raise EOFError("the game disconnected mid-decision")
        obs[name] = np.frombuffer(buf, dtype).reshape(shape).astype(dtype.newbyteorder("="))
    if "seat" in h:
        obs["seat"] = int(h["seat"])
    state_bytes: bytes | None = None
    n_state = int(h.get("search_state_bytes", 0) or 0)
    if n_state > 0:
        buf = f.read(n_state)
        if len(buf) != n_state:
            raise EOFError("the game disconnected mid-search-state")
        state_bytes = buf
    return obs, state_bytes


def _discover_critic(model_path: str, explicit_critic: str | None) -> str | None:
    if explicit_critic:
        return explicit_critic if os.path.isfile(explicit_critic) else None
    stem, ext = os.path.splitext(model_path)
    for cand in (f"{stem}-critic{ext}", os.path.join(os.path.dirname(model_path), "best-critic.pt")):
        if os.path.isfile(cand):
            return cand
    return None


def _new_tiles(now: np.ndarray, before: np.ndarray) -> list[list[int]]:
    """The [x, y] tiles set in `now` but not in `before` (both `[H, W]`)."""
    return [[int(x), int(y)] for y, x in np.argwhere(now & ~before)]


class _LiveSeatSearcher:
    """Per-seat cached plan + mid-turn fog surprise re-planner for live `aokrl.serve` search."""

    def __init__(self, max_replans_per_turn: int = 3):
        # Negative value (< 0) means unlimited Fog-surprise re-plans per turn.
        self.max_replans_per_turn = int(max_replans_per_turn)
        self.queue: list[S.PlannedStep] = []
        self.turn_key: tuple[int, int] | None = None
        self.seen_vis: tuple[np.ndarray, np.ndarray] | None = None
        self.replans_this_turn = 0
        self.illegal_replans_this_turn = 0
        # The search the last `act` ran, for the game's log; None if it followed the plan.
        self.last_plan: dict[str, Any] | None = None

    def _update_vis(
        self,
        cur_vis: tuple[np.ndarray, np.ndarray, np.ndarray],
        reset: bool = False,
    ) -> None:
        live_u, _, known_b = cur_vis
        if not reset and self.seen_vis is not None and self.seen_vis[0].shape == live_u.shape:
            self.seen_vis = (self.seen_vis[0] | live_u, self.seen_vis[1] | known_b)
        else:
            self.seen_vis = (live_u.copy(), known_b.copy())

    @torch.no_grad()
    def act(
        self,
        obs: dict[str, Any],
        state_bytes: bytes,
        net,
        critic,
        device: torch.device,
        k: int,
        fog_value_source: str,
        memory: TurnMemory | None = None,
        root_explore: int = 2,
        lookahead_rounds: int = 1,
        max_replans_per_turn: int | None = None,
        progress: Callable[[float], None] | None = None,
    ) -> int:
        eff_max_replans = self.max_replans_per_turn if max_replans_per_turn is None else int(max_replans_per_turn)
        tkey = S._obs_turn_key(obs)
        cur_vis = S.extract_enemy_visibility(obs)
        need_plan = False
        self.last_plan = None
        why: dict[str, Any] = {}

        if not self.queue or self.turn_key != tkey:
            why = {"reason": "plan used up" if self.turn_key == tkey else "turn start"}
            self.queue.clear()
            self.turn_key = tkey
            self.replans_this_turn = 0
            self.illegal_replans_this_turn = 0
            self._update_vis(cur_vis, reset=True)
            need_plan = True
        else:
            surprise = S.has_fog_surprise(self.seen_vis, cur_vis)
            seen_before = self.seen_vis
            sig, hint = self.queue[0]
            matched = S.match_action_signature(obs["action_ints"], sig, hint)
            self._update_vis(cur_vis, reset=False)
            can_surprise_replan = (eff_max_replans < 0) or (self.replans_this_turn < eff_max_replans)
            if surprise and can_surprise_replan:
                why = {
                    "reason": "surprise",
                    "new_units": _new_tiles(cur_vis[0], seen_before[0]),
                    "new_buildings": _new_tiles(cur_vis[1], seen_before[1]),
                }
                self.queue.clear()
                self.replans_this_turn += 1
                need_plan = True
            elif matched is None:
                self.queue.clear()
                can_illegal_replan = (
                    self.illegal_replans_this_turn < 3
                    and ((eff_max_replans < 0) or (self.replans_this_turn < eff_max_replans))
                )
                if can_illegal_replan:
                    why = {"reason": "illegal"}
                    self.replans_this_turn += 1
                    self.illegal_replans_this_turn += 1
                    need_plan = True
                else:
                    a0, _ = S._pick_actions(net, [obs], [("greedy", 1.0)], device)
                    return int(a0[0])
            else:
                self.queue.pop(0)
                if int(obs["action_ints"][matched, 0]) == S.END_TURN:
                    self.queue.clear()
                    self.turn_key = None
                    self.seen_vis = None
                return int(matched)

        if need_plan:
            started = time.perf_counter()
            seq, _ = S.search_from_state(
                state_bytes,
                obs,
                net,
                critic,
                device,
                k=k,
                reply_turns=1,
                lookahead_rounds=max(int(lookahead_rounds), 1),
                temp=1.0,
                diverse_macro=True,
                root_explore=max(int(root_explore), 0),
                select_temp=0.0,
                fog_honest=True,
                fog_value_source=fog_value_source,
                memory=memory,
                progress=progress,
            )
            self.queue = list(seq)
            self.last_plan = {**why, "seconds": round(time.perf_counter() - started, 3)}

        sig0, hint0 = self.queue.pop(0)
        act = S.match_action_signature(obs["action_ints"], sig0, hint0)
        if act is None:
            a0, _ = S._pick_actions(net, [obs], [("greedy", 1.0)], device)
            act = int(a0[0])
        if int(obs["action_ints"][act, 0]) == S.END_TURN:
            self.queue.clear()
            self.turn_key = None
            self.seen_vis = None
        return int(act)


def _progress_lines(f, every: float = 0.05) -> Callable[[float], None]:
    """Sends the game how far a search has got, at most once in `every` seconds."""
    last = float("-inf")

    def send(done: float) -> None:
        nonlocal last
        now = time.monotonic()
        if now - last >= every:
            last = now
            f.write(json.dumps({"progress": round(done, 4)}).encode() + b"\n")
            f.flush()

    return send


def serve(
    port: int,
    device,
    search_k: int = 1,
    critic_path: str | None = None,
    fog_value_source: str = "auto",
    max_replans_per_turn: int = 3,
) -> None:
    with socket.create_server(("127.0.0.1", port)) as server:
        print(
            f"aokrl.serve: listening on 127.0.0.1:{port} ({device}, default_k={search_k})",
            flush=True,
        )
        conn, _ = server.accept()
    nets: dict[str, Any] = {}
    critics: dict[str, Any] = {}
    searchers: dict[tuple[str, int], _LiveSeatSearcher] = {}
    memories: dict[tuple[str, int], TurnMemory] = {}
    with conn, conn.makefile("rwb") as f:
        while line := f.readline():
            h = json.loads(line)
            try:
                obs, state_bytes = read_decision(f, h)
                started = time.perf_counter()
                plan = None
                model_path = h["model"]
                if model_path not in nets:
                    loading = time.perf_counter()
                    nets[model_path] = M.load(model_path, device)[0].eval()
                    started += time.perf_counter() - loading
                    print(f"aokrl.serve: loaded {model_path}", flush=True)
                net = nets[model_path]
                skey = (model_path, int(obs.get("seat", 0)))
                mem: TurnMemory | None = None
                if int(getattr(net, "mem_len", 0)) > 0:
                    mem = memories.get(skey)
                    if mem is None:
                        mem = TurnMemory(mem_len=int(net.mem_len))
                        memories[skey] = mem
                    mem.attach(obs)
                req_k = int(h.get("search_k", 0) or 0)
                eff_k = req_k if req_k > 0 else int(search_k)
                if eff_k > 1 and state_bytes is not None:
                    cpath = _discover_critic(model_path, h.get("critic") or critic_path)
                    if cpath is not None and cpath not in critics:
                        loading = time.perf_counter()
                        critics[cpath] = M.load(cpath, device)[0].eval()
                        started += time.perf_counter() - loading
                        print(f"aokrl.serve: loaded critic {cpath}", flush=True)
                    critic = critics.get(cpath) if cpath is not None else None
                    if fog_value_source == "auto":
                        eff_fvs = "policy" if (getattr(net, "hparams", {}).get("arch") == "v4" or critic is None) else "critic"
                    else:
                        eff_fvs = fog_value_source
                    if skey not in searchers:
                        searchers[skey] = _LiveSeatSearcher(max_replans_per_turn=max_replans_per_turn)
                    fog_on = bool(h.get("fog_of_war", False))
                    req_re = h.get("root_explore")
                    eff_re = int(req_re) if req_re is not None else 2
                    req_lr = h.get("lookahead_rounds_fog") if fog_on else h.get("lookahead_rounds")
                    if req_lr is None:
                        req_lr = h.get("lookahead_rounds", 1)
                    eff_lr = max(int(req_lr or 1), 1)
                    req_mr = h.get("max_replans_per_turn")
                    eff_mr = int(req_mr) if req_mr is not None else None
                    act = searchers[skey].act(
                        obs,
                        state_bytes,
                        net,
                        critic,
                        device,
                        k=eff_k,
                        fog_value_source=eff_fvs,
                        memory=mem,
                        root_explore=eff_re,
                        lookahead_rounds=eff_lr,
                        max_replans_per_turn=eff_mr,
                        progress=_progress_lines(f),
                    )
                    if mem is not None:
                        mem.on_action(obs, int(act))
                    plan = searchers[skey].last_plan
                else:
                    with torch.no_grad():
                        action, _, _ = M.act(net, [obs], device)
                    act = int(action[0])
                    if mem is not None:
                        mem.on_action(obs, act)
                answer = {
                    "action": int(act),
                    "seconds": round(time.perf_counter() - started, 4),
                    "plan": plan,
                }
            except EOFError:
                break
            except Exception as e:  # the game shows it and plays the seat by hand
                answer = {"error": f"{type(e).__name__}: {e}"}
            f.write(json.dumps(answer).encode() + b"\n")
            f.flush()


def main(argv=None) -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--port", type=int, required=True)
    p.add_argument("--device", default=None, help="e.g. cpu (default: the GPU if any)")
    p.add_argument("--search-k", type=int, default=1, help="default K-branch turn search (1 = off)")
    p.add_argument("--critic", default=None, help="optional critic checkpoint for K>1 turn search")
    p.add_argument(
        "--fog-value-source",
        default="auto",
        choices=("auto", "critic", "policy", "blend"),
        help="value network used under Fog of War when K>1 (auto: policy for PolicyV4, else critic)",
    )
    p.add_argument("--max-replans-per-turn", type=int, default=3)
    args = p.parse_args(argv)
    serve(
        args.port,
        M.pick_device(args.device),
        search_k=args.search_k,
        critic_path=args.critic,
        fog_value_source=args.fog_value_source,
        max_replans_per_turn=args.max_replans_per_turn,
    )


if __name__ == "__main__":
    main()
