"""A learning rate chosen by a bandit: LRRL (Donâncio, Barrier, South, Forbes 2024, "Dynamic
Learning Rate for Deep Reinforcement Learning: A Bandit Approach", arXiv:2410.12598).

Each candidate rate is an arm of a discounted Exp3 bandit. Every `every` PPO updates the bandit
draws an arm from p = softmax(w); after the round, the arm is paid by how much better the agent
did than before, and every weight is discounted by `decay`, so old evidence fades:

    w(k) <- decay * w(k) + step * f(k)    (f(k) = 0 for an arm that earned no credit)

Two changes from the paper, both for long, few games against a changing set of opponents:

- **Feedback is per opponent.** The paper's signal is the latest mean reward minus the mean of
  the previous ones. Here the opponent sampler changes the mix every segment, so a game's
  feedback is its score (win 1, draw 0.5, loss 0) minus that opponent's running mean score
  (`baseline`, the last ~`1 / ema` games against it) before the game. Self-play is left out (it
  scores 0.5 whatever the rate).
- **Credit is shared across the updates a game spanned.** A game lasts many updates, so its
  feedback goes to the arms in use while it was played, in proportion to how many of its updates
  each was used for. An arm's f is the z-score of its credited feedback (the credited sum over
  0.5 x sqrt(credited games)), so it is on one scale whatever the arm's share of play.
"""

from __future__ import annotations

import math
import random


class LrBandit:
    def __init__(self, arms: list[float], every: int = 5, step: float = 0.2, decay: float = 0.9,
                 ema: float = 0.1, seed: int = 0):
        if not arms or any(a <= 0 for a in arms):
            raise ValueError("lr arms: at least one positive rate")
        self.arms = list(arms)
        self.every, self.step, self.decay, self.ema = every, step, decay, ema
        self.w = [0.0] * len(arms)
        self.baseline: dict[str, float] = {}
        self.rng = random.Random(seed)
        self.arm: int | None = None  # the arm of the current round (None before the first)
        self.used: dict[int, int] = {}  # update -> arm, for the updates still in open games
        self.credit = [[0.0, 0.0] for _ in arms]  # per arm: feedback sum, games credited
        self.rounds = 0

    def probs(self) -> list[float]:
        top = max(self.w)
        e = [math.exp(x - top) for x in self.w]
        s = sum(e)
        return [x / s for x in e]

    def lr(self, update: int) -> float:
        """The rate for `update`; a new round draws a new arm (after paying the last one)."""
        if self.arm is None or update % self.every == 1 or self.every == 1:
            if self.arm is not None:
                self._pay()
            self.arm = self.rng.choices(range(len(self.arms)), weights=self.probs())[0]
        self.used[update] = self.arm
        return self.arms[self.arm]

    def game(self, opponent: str, score: float, start: int, end: int) -> None:
        """A finished game against `opponent`, played over updates start..end (inclusive)."""
        if opponent == "self":
            return
        base = self.baseline.get(opponent)
        self.baseline[opponent] = score if base is None else base + self.ema * (score - base)
        if base is None:
            return
        span = [self.used[u] for u in range(start, end + 1) if u in self.used]
        for k in set(span):
            share = span.count(k) / len(span)
            self.credit[k][0] += share * (score - base)
            self.credit[k][1] += share

    def _pay(self) -> None:
        for k in range(len(self.arms)):
            total, n = self.credit[k]
            f = total / (0.5 * math.sqrt(n)) if n > 0 else 0.0
            self.w[k] = self.decay * self.w[k] + self.step * f
        self.credit = [[0.0, 0.0] for _ in self.arms]
        self.rounds += 1

    def forget_before(self, update: int) -> None:
        """Drops the arms of updates before `update` (no open game started before it)."""
        self.used = {u: k for u, k in self.used.items() if u >= update}

    def state_dict(self) -> dict:
        return {"arms": self.arms, "w": self.w, "baseline": self.baseline, "arm": self.arm,
                "credit": self.credit, "rounds": self.rounds, "rng": self.rng.getstate()}

    def load_state_dict(self, s: dict) -> None:
        if s["arms"] != self.arms:
            return  # other arms: start the bandit afresh, keep nothing
        self.w, self.baseline, self.arm = list(s["w"]), dict(s["baseline"]), s["arm"]
        self.credit, self.rounds = [list(c) for c in s["credit"]], s["rounds"]
        self.rng.setstate(s["rng"])
