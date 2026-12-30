"""Fog-honest turn-level episodic memory ring buffer for PolicyV4.

Once per turn (at EndTurn, with a forced-end-turn fallback on round advance), extracts a fixed
256-float fog-honest summary of the player's current observation (globals + on-map spatial means
and maxes + 2x2 quadrant breakdowns + visible enemy/own macro counts) and pushes it into a
right-aligned 32-turn ring buffer (`[32, 256]` float16 = 16 KB/seat).

Properties:
- Strictly fog-honest: reads ONLY `obs["cat"]`, `obs["num"]`, and `obs["globals"]`.
- Architecture-independent & stationary: can be recorded during `model1-elo2002` K=8 warm-start
  games and replayed across PPO minibatches without representation drift as CNN weights evolve.
- Cheap: extracted once per turn (~0.04 ms), cached across all decisions within a turn, and
  shares a single compressed tuple across all decisions of a turn in `actors.py`.
"""
from __future__ import annotations

import zlib
from typing import Any

import numpy as np

MEM_LEN = 32
MEM_DIM = 256
END_TURN = 20

# Version 2 num_planes indices (aok-rl/src/encode.rs, 38 planes)
_V2_ON_MAP = 0
_V2_VISIBLE = 1
_V2_UNIT_OWN = 7
_V2_UNIT_ENEMY = 9
_V2_UNIT_HP = 10
_V2_UNIT_ATK = 16
_V2_UNIT_RANGE = 18
_V2_UNIT_POWER = 21
_V2_UNIT_REMEMBERED = 24
_V2_BLD_OWN = 26
_V2_BLD_ENEMY = 28
_V2_THREAT_TO_ME = 36
_V2_THREAT_FROM_ME = 37

# BuildingKind 1-based vocabulary in cat[2]
_BLD_TC = 1
_BLD_CASTLE = 14
_BLD_WONDER = 16


def obs_round(obs: dict[str, Any]) -> int:
    """Round number decoded from `obs["globals"][9]` (`round / 100.0`)."""
    g = obs["globals"]
    return int(round(float(g[9]) * 100.0)) if len(g) > 9 else 0


def extract_turn_summary(obs: dict[str, Any]) -> np.ndarray:
    """Extract a fixed 256-d fog-honest float16 summary vector from a single observation."""
    out = np.zeros(MEM_DIM, dtype=np.float32)

    # [0:134] symlog-scaled player globals (round, economy, techs, civs, AI features, scores, modes, options)
    g = np.asarray(obs["globals"], dtype=np.float32)
    ng = min(len(g), 134)
    out[:ng] = np.sign(g[:ng]) * np.log1p(np.abs(g[:ng]))

    num_u8 = obs["num"]
    c_num, h, w = num_u8.shape
    num = num_u8.astype(np.float32) * (1.0 / 255.0)
    on_map = num[0] > 0.0
    area = float(on_map.sum())
    if area < 1.0:
        return np.nan_to_num(out, nan=0.0, posinf=10.0, neginf=-10.0).astype(np.float16)

    # [134:172] on-map spatial means of up to 38 numeric planes
    # [172:210] on-map spatial maxes of up to 38 numeric planes
    np_use = min(c_num, 38)
    m_f = on_map.astype(np.float32)
    masked = num[:np_use] * m_f[None, :, :]
    out[134:134 + np_use] = masked.sum(axis=(1, 2)) / area
    out[172:172 + np_use] = masked.max(axis=(1, 2))

    # [210:250] 2x2 map-quadrant means over 10 key fog-honest tactical/macro planes (v2)
    if c_num >= 38:
        hm = max(h // 2, 1)
        wm = max(w // 2, 1)
        q_planes = np.stack([
            num[_V2_VISIBLE],
            num[_V2_UNIT_OWN],
            num[_V2_UNIT_ENEMY],
            num[_V2_UNIT_REMEMBERED],
            num[_V2_UNIT_POWER] * num[_V2_UNIT_ENEMY],
            num[_V2_BLD_OWN],
            num[_V2_BLD_ENEMY],
            num[_V2_THREAT_TO_ME],
            num[_V2_THREAT_FROM_ME],
            num[_V2_UNIT_HP] * num[_V2_UNIT_OWN],
        ], axis=0) * m_f[None, :, :]  # [10, H, W]

        quads = (
            (slice(0, hm), slice(0, wm)),
            (slice(0, hm), slice(wm, w)),
            (slice(hm, h), slice(0, wm)),
            (slice(hm, h), slice(wm, w)),
        )
        pos = 210
        for ys, xs in quads:
            qa = float(m_f[ys, xs].sum())
            if qa >= 1.0:
                out[pos:pos + 10] = q_planes[:, ys, xs].sum(axis=(1, 2)) / qa
            pos += 10

        # [250:256] 6 scalar fog-visible macro/combat counts (scaled cleanly to ~[0, 3])
        cat = obs["cat"]
        en_u = num[_V2_UNIT_ENEMY] > 0.0
        en_b = num[_V2_BLD_ENEMY] > 0.0
        own_b = num[_V2_BLD_OWN] > 0.0
        bk = cat[2] if cat.shape[0] >= 3 else None

        out[250] = float((en_u & (num[_V2_UNIT_ATK] > 0.0)).sum()) / 20.0
        out[251] = float((en_u & (num[_V2_UNIT_RANGE] > 0.0)).sum()) / 10.0
        if bk is not None:
            out[252] = float((en_b & (bk == _BLD_WONDER)).sum())
            out[253] = float((own_b & (bk == _BLD_WONDER)).sum())
            out[254] = float((en_b & ((bk == _BLD_TC) | (bk == _BLD_CASTLE))).sum()) / 5.0
        out[255] = float(own_b.sum()) / 30.0

    return np.nan_to_num(out, nan=0.0, posinf=10.0, neginf=-10.0).astype(np.float16)


class TurnMemory:
    """Right-aligned 32-turn summary ring buffer for one seat in one game.

    Slot `M - 1` is always the most recent completed turn (1 turn ago); slot `M - length`
    is the oldest valid turn; slots `0 .. M - length - 1` are zero-padded.
    """

    __slots__ = ("mem_len", "mem_dim", "hist", "length", "last_round", "pushed_round",
                 "turn_summary", "_cached_hist", "_cached_packed")

    def __init__(self, mem_len: int = MEM_LEN, mem_dim: int = MEM_DIM):
        self.mem_len = int(mem_len)
        self.mem_dim = int(mem_dim)
        self.hist = np.zeros((self.mem_len, self.mem_dim), dtype=np.float16)
        self.length = 0
        self.last_round: int | None = None
        self.pushed_round: int | None = None
        self.turn_summary: np.ndarray | None = None
        self._cached_hist: np.ndarray | None = None
        self._cached_packed: tuple[str, tuple[int, int], bytes] | None = None

    def reset(self) -> None:
        self.hist.fill(0)
        self.length = 0
        self.last_round = None
        self.pushed_round = None
        self.turn_summary = None
        self._cached_hist = None
        self._cached_packed = None

    def clone(self) -> "TurnMemory":
        c = TurnMemory(self.mem_len, self.mem_dim)
        c.hist[:] = self.hist
        c.length = self.length
        c.last_round = self.last_round
        c.pushed_round = self.pushed_round
        c.turn_summary = None if self.turn_summary is None else self.turn_summary.copy()
        return c

    def push_summary(self, summary: np.ndarray) -> None:
        if self.mem_len <= 0:
            return
        if self.mem_len > 1:
            self.hist[:-1] = self.hist[1:]
        self.hist[-1] = summary
        if self.length < self.mem_len:
            self.length += 1
        self._cached_hist = None
        self._cached_packed = None

    def snapshot_hist(self) -> np.ndarray:
        """Immutable copy shared by all decisions within the current turn."""
        if self._cached_hist is None:
            h = self.hist.copy()
            h.setflags(write=False)
            self._cached_hist = h
        return self._cached_hist

    def packed_hist(self) -> tuple[str, tuple[int, int], bytes]:
        """Cached zlib-compressed `(dtype, shape, bytes)` shared across all decisions of a turn."""
        if self._cached_packed is None:
            arr = self.snapshot_hist()
            self._cached_packed = (arr.dtype.str, arr.shape, zlib.compress(arr.tobytes(), 1))
        return self._cached_packed

    def observe(self, obs: dict[str, Any]) -> tuple[np.ndarray, int]:
        """Update turn boundary state for `obs` and return `(hist_snapshot, length)`.

        - If `cur_round < last_round`, resets automatically (new episode safety net).
        - If `cur_round > last_round` and the previous round wasn't already pushed on `EndTurn`
          (e.g., forced end-turn), pushes the cached `turn_summary` from that round.
        """
        rnd = obs_round(obs)
        if self.last_round is not None:
            if rnd < self.last_round:
                self.reset()
            elif rnd > self.last_round:
                if self.pushed_round != self.last_round and self.turn_summary is not None:
                    self.push_summary(self.turn_summary)
                    self.pushed_round = self.last_round
                self.turn_summary = None
        if self.last_round != rnd:
            self.last_round = rnd
            self.turn_summary = extract_turn_summary(obs)
        return self.snapshot_hist(), self.length

    def attach(self, obs: dict[str, Any], *, copy: bool = False) -> dict[str, Any]:
        """Attach `"mem_hist"` and `"mem_len"` to `obs` (in-place or shallow copy)."""
        hist, length = self.observe(obs)
        out = dict(obs) if copy else obs
        out["mem_hist"] = hist
        out["mem_len"] = length
        return out

    def on_action(self, obs: dict[str, Any], action_idx: int) -> None:
        """Record end-of-turn summary when `EndTurn` is selected."""
        ai = obs.get("action_ints")
        if ai is None or action_idx < 0 or action_idx >= len(ai):
            return
        if int(ai[action_idx, 0]) == END_TURN:
            rnd = obs_round(obs)
            if self.pushed_round != rnd:
                self.push_summary(extract_turn_summary(obs))
                self.pushed_round = rnd
                self.last_round = rnd
                self.turn_summary = None

    def export_state(self) -> dict[str, Any]:
        return {
            "hist": self.hist.copy(),
            "length": int(self.length),
            "last_round": self.last_round,
            "pushed_round": self.pushed_round,
            "turn_summary": None if self.turn_summary is None else self.turn_summary.copy(),
        }

    @classmethod
    def from_state(cls, state: dict[str, Any], mem_len: int = MEM_LEN, mem_dim: int = MEM_DIM) -> "TurnMemory":
        m = cls(mem_len, mem_dim)
        h = state.get("hist")
        if h is not None and h.shape == (mem_len, mem_dim):
            m.hist[:] = h
            m.length = min(max(int(state.get("length", 0)), 0), mem_len)
            m.last_round = state.get("last_round")
            m.pushed_round = state.get("pushed_round")
            ts = state.get("turn_summary")
            m.turn_summary = None if ts is None else np.asarray(ts, dtype=np.float16).copy()
        return m


class TurnMemoryBank:
    """Manages independent `TurnMemory` ring buffers keyed by `(env_key, seat)`."""

    def __init__(self, mem_len: int = MEM_LEN, mem_dim: int = MEM_DIM):
        self.mem_len = int(mem_len)
        self.mem_dim = int(mem_dim)
        self._bufs: dict[tuple[Any, int], TurnMemory] = {}

    def get(self, env_key: Any, seat: int) -> TurnMemory:
        k = (env_key, int(seat))
        m = self._bufs.get(k)
        if m is None:
            m = TurnMemory(self.mem_len, self.mem_dim)
            self._bufs[k] = m
        return m

    def attach(self, env_key: Any, obs: dict[str, Any], *, copy: bool = False) -> dict[str, Any]:
        seat = int(obs.get("seat", 0))
        return self.get(env_key, seat).attach(obs, copy=copy)

    def on_action(self, env_key: Any, obs: dict[str, Any], action_idx: int) -> None:
        seat = int(obs.get("seat", 0))
        self.get(env_key, seat).on_action(obs, action_idx)

    def reset_env(self, env_key: Any) -> None:
        drop = [k for k in self._bufs if k[0] == env_key]
        for k in drop:
            del self._bufs[k]

    def clear(self) -> None:
        self._bufs.clear()

    def export_env(self, env_key: Any) -> dict[int, dict[str, Any]]:
        return {seat: m.export_state() for (ek, seat), m in self._bufs.items() if ek == env_key}

    def restore_env(self, env_key: Any, env_state: dict[int, dict[str, Any]] | None) -> None:
        self.reset_env(env_key)
        if not env_state:
            return
        for seat, st in env_state.items():
            self._bufs[(env_key, int(seat))] = TurnMemory.from_state(st, self.mem_len, self.mem_dim)
