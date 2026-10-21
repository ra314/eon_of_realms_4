"""Policy training for eon_of_realms_4 (aok-rl/README.md).

- `aokrl.env`: the game as a vectorised, multi-agent environment (Rust, through `aokrl._env`).
- `aokrl.model`: the policy/value network and checkpoints.
- `aokrl.collect`, `aokrl.bc`: imitation of the scripted AI.
- `aokrl.ppo`: reinforcement learning against the scripted AI or by self-play.
- `aokrl.evaluate`: win rate of a checkpoint against the scripted AI.
"""

from .env import VecEnv

__all__ = ["VecEnv"]
