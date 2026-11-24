"""Policy training for eon_of_realms_4 (aok-rl/README.md).

- `aokrl.env`: the game as a vectorised, multi-agent environment (Rust, through `aokrl._env`).
- `aokrl.model`: the policy/value network and checkpoints.
- `aokrl.collect`, `aokrl.bc`: imitation of the scripted AI.
- `aokrl.ppo`: reinforcement learning against the scripted AI or by self-play.
- `aokrl.evaluate`: win rate of a checkpoint against the scripted AI.
- `aokrl.distill`: a new network learns a trained one's play (Phase 2 of PLAN-superhuman.md).
"""

import os

# The memory-efficient attention kernel for the entity transformer (aokrl.model.PolicyET):
# ROCm marks it experimental and otherwise falls back to plain attention, 2× slower on the
# RX 7800 XT. Before torch is imported, so the first attention call sees it.
os.environ.setdefault("TORCH_ROCM_AOTRITON_ENABLE_EXPERIMENTAL", "1")

from .env import VecEnv  # noqa: E402

__all__ = ["VecEnv"]
