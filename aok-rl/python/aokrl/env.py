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

    def describe(self, env: int, action: int) -> str:
        """The command behind an action of an environment's current decision."""
        return self._inner.describe(env, action)


class MultiEnv:
    """Several `VecEnv`s with different configs (e.g. opponents) stepped as one: environment
    `i` of the whole is environment `i - offset` of its part. Every part must give the same
    observations (`spec`)."""

    def __init__(self, parts: list[tuple[dict[str, Any], int]], seed: int = 0):
        self.parts = [VecEnv(c, n, seed + 7919 * k) for k, (c, n) in enumerate(parts) if n > 0]
        self.spec = self.parts[0].spec
        if any(p.spec != self.spec for p in self.parts):
            raise ValueError("the parts give different observations")
        self.num_envs = sum(p.num_envs for p in self.parts)
        # The part and local index of each environment.
        self.index = [(k, i) for k, p in enumerate(self.parts) for i in range(p.num_envs)]

    def reset(self) -> list[dict[str, Any]]:
        return [o for p in self.parts for o in p.reset()]

    def step(self, actions) -> list[dict[str, Any]]:
        out, at = [], 0
        for p in self.parts:
            out.extend(p.step(actions[at:at + p.num_envs]))
            at += p.num_envs
        return out

    def describe(self, env: int, action: int) -> str:
        k, i = self.index[env]
        return self.parts[k].describe(i, action)
