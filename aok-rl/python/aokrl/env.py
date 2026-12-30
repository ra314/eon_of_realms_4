"""The environment, as Python sees it.

`VecEnv(config, num_envs, seed)` runs `num_envs` matches in parallel (Rust threads). `reset()`
and `step(actions)` return one observation dict per environment:

- `seat`: whose decision it is (several agent seats take turns in self-play).
- `cat` uint8 [6, S, S], `num` uint8 [22, S, S], `globals` float32 [G]: the board and the player,
  as that seat's team can know them (fog of war honoured).
- `action_ints` int16 [A, 6], `action_floats` float32 [A, 4]: every legal command (EndTurn last).
- `reward`: what this seat earned since its previous observation (shaping only).
- `expert`: the index of the scripted expert's choice, or -1 (config `expert`).
- `ended`: None, or the outcome of the episode that ended just before this observation (which
  is then the first of a new episode): `winner`, `rewards` (each seat's final reward),
  `rounds`, `scores`, `stats`.

`step` takes one action index per environment; -1 plays the expert's choice. Config keys are
those of `EnvConfig` in aok-rl/src/env.rs; see aok-rl/README.md.
"""

from __future__ import annotations

import json
import os
from concurrent.futures import ThreadPoolExecutor
from typing import Any

from . import _env


def default_maps_dir() -> str:
    """`Maps/` at the repository root, found from this file (an editable install)."""
    here = os.path.dirname(os.path.abspath(__file__))
    return os.path.normpath(os.path.join(here, "..", "..", "..", "Maps"))


class VecEnv:
    def __init__(self, config: dict[str, Any] | None = None, num_envs: int = 1, seed: int = 0,
                 threads: int | None = None):
        config = dict(config or {})
        config.setdefault("maps_dir", default_maps_dir())
        self.config = config
        self._inner = _env.VecEnv(json.dumps(config), num_envs, seed, threads)
        self.spec = json.loads(self._inner.spec())
        self.num_envs = self._inner.num_envs

    def reset(self) -> list[dict[str, Any]]:
        return self._inner.reset()

    def step(self, actions) -> list[dict[str, Any]]:
        return self._inner.step([int(a) for a in actions])

    def snapshot(self) -> list[dict | None]:
        """Each environment's episode in progress (seed, map entry, actions, a state check), or
        None between episodes: `restore` on a VecEnv with the same config continues them."""
        return json.loads(self._inner.snapshot())

    def restore(self, snapshots: list[dict | None]) -> tuple[list[dict[str, Any]], list[str | None]]:
        """Like `reset`, but an environment given a snapshot replays that episode and continues
        it. Returns the observations and, per environment, None or why its replay failed (it
        then started a new episode)."""
        return self._inner.restore(json.dumps(snapshots))

    def queue_starts(self, starts: list[tuple[int, dict]]):
        """Mid-game starts: each (env, snapshot) makes that environment's next episode replay the
        snapshot (a position of an earlier game, same config) instead of a new match; once."""
        self._inner.queue_starts(json.dumps(starts))

    def has_start(self, env: int) -> bool:
        return self._inner.has_start(env)

    @property
    def start_failures(self) -> int:
        """Queued starts whose replay failed (a new match started instead)."""
        return self._inner.start_failures

    def describe(self, env: int, action: int) -> str:
        """The command behind an action of an environment's current decision."""
        return self._inner.describe(env, action)

    def fork_for_search(
        self,
        indices: list[int],
        k: int,
        threads: int | None = None,
        fog_honest: bool = True,
    ) -> "VecEnv":
        """Fast in-memory clone of `indices` (`k` copies each, all seats Agent) for turn search.
        When `fog_honest=True` (default), Fog-of-War environments clone strictly sanitized belief
        states (`critic_full = False`) so callers cannot accidentally peek."""
        out = VecEnv.__new__(VecEnv)
        out.config = dict(self.config)
        out._inner = self._inner.fork_for_search(
            [int(i) for i in indices], int(k), threads, bool(fog_honest)
        )
        out.spec = self.spec
        out.num_envs = out._inner.num_envs
        return out

    @classmethod
    def from_search_state(
        cls,
        state_bytes: bytes,
        k: int,
        threads: int | None = None,
        fog_honest: bool = True,
    ) -> "VecEnv":
        """Build a `k`-branch search `VecEnv` directly from `PolicySeat.export_search_state` bytes."""
        out = cls.__new__(cls)
        out.config = {}
        out._inner = _env.VecEnv.from_search_state(state_bytes, int(k), threads, bool(fog_honest))
        out.spec = json.loads(out._inner.spec())
        out.num_envs = out._inner.num_envs
        return out

    def step_active(self, actions: list[int | None]) -> list[dict[str, Any] | None]:
        """Steps only non-None branches without auto-resetting terminal search branches."""
        return self._inner.step_active([None if a is None else int(a) for a in actions])


class MultiEnv:
    """Several `VecEnv`s with different configs (e.g. opponents) stepped as one: environment
    `i` of the whole is environment `i - offset` of its part. Every part must give the same
    observations (`spec`)."""

    def __init__(self, parts: list[tuple[dict[str, Any], int]], seed: int = 0, threads: int | None = None):
        self.parts = [VecEnv(c, n, seed + 7919 * k, threads) for k, (c, n) in enumerate(parts) if n > 0]
        self.spec = self.parts[0].spec
        if any(p.spec != self.spec for p in self.parts):
            raise ValueError("the parts give different observations")
        self.num_envs = sum(p.num_envs for p in self.parts)
        # The part and local index of each environment.
        self.index = [(k, i) for k, p in enumerate(self.parts) for i in range(p.num_envs)]
        self._pool = ThreadPoolExecutor(len(self.parts))

    def reset(self) -> list[dict[str, Any]]:
        return [o for j in [self._pool.submit(p.reset) for p in self.parts] for o in j.result()]

    def snapshot(self) -> list[dict | None]:
        return [s for p in self.parts for s in p.snapshot()]

    def restore(self, snapshots: list[dict | None]) -> tuple[list[dict[str, Any]], list[str | None]]:
        jobs, at = [], 0
        for p in self.parts:
            jobs.append(self._pool.submit(p.restore, snapshots[at:at + p.num_envs]))
            at += p.num_envs
        obs, errors = [], []
        for j in jobs:
            o, e = j.result()
            obs += o
            errors += e
        return obs, errors

    def step(self, actions) -> list[dict[str, Any]]:
        """Steps every part at once (the Rust step releases the GIL), so the CPU is not left
        waiting on one opponent's few environments at a time: about twice as fast at model 1's
        48 environments over 10 opponents."""
        jobs, at = [], 0
        for p in self.parts:
            jobs.append(self._pool.submit(p.step, actions[at:at + p.num_envs]))
            at += p.num_envs
        return [o for j in jobs for o in j.result()]

    def queue_starts(self, starts: list[tuple[int, dict]]):
        by_part: dict[int, list] = {}
        for env, snap in starts:
            k, i = self.index[env]
            by_part.setdefault(k, []).append((i, snap))
        for k, lst in by_part.items():
            self.parts[k].queue_starts(lst)

    def has_start(self, env: int) -> bool:
        k, i = self.index[env]
        return self.parts[k].has_start(i)

    @property
    def start_failures(self) -> int:
        return sum(p.start_failures for p in self.parts)

    def describe(self, env: int, action: int) -> str:
        k, i = self.index[env]
        return self.parts[k].describe(i, action)
