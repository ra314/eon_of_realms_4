"""The policy/value network.

The board goes through a small residual CNN; the player's globals through an MLP; together they
make a state vector, from which the value head predicts the outcome. Each legal action is scored
from what the CNN computed at its actor's and its target's tiles, embeddings of its type and item,
its own numbers, and the state vector. A softmax over the scores is the policy, so the network
handles any number of actions (a pointer network over the legal commands).
"""

from __future__ import annotations

from typing import Any

import numpy as np
import torch
from torch import nn
import torch.nn.functional as F


class ResBlock(nn.Module):
    def __init__(self, c: int):
        super().__init__()
        self.a = nn.Conv2d(c, c, 3, padding=1)
        self.b = nn.Conv2d(c, c, 3, padding=1)

    def forward(self, x):
        return F.relu(x + self.b(F.relu(self.a(x))))


class Policy(nn.Module):
    def __init__(self, spec: dict[str, Any], channels: int = 64, blocks: int = 4, embed: int = 8,
                 hidden: int = 256, action_hidden: int = 128):
        super().__init__()
        self.spec = spec
        self.hparams = dict(channels=channels, blocks=blocks, embed=embed, hidden=hidden,
                            action_hidden=action_hidden)
        self.size = spec["size"]
        self.cat_embed = nn.ModuleList(nn.Embedding(v, embed) for _, v in spec["cat_planes"])
        in_ch = embed * len(spec["cat_planes"]) + len(spec["num_planes"])
        self.stem = nn.Conv2d(in_ch, channels, 3, padding=1)
        self.blocks = nn.Sequential(*[ResBlock(channels) for _ in range(blocks)])
        self.glob = nn.Sequential(nn.Linear(spec["globals"], hidden), nn.ReLU())
        self.state = nn.Sequential(nn.Linear(2 * channels + hidden, hidden), nn.ReLU())
        self.value = nn.Sequential(nn.Linear(hidden, hidden), nn.ReLU(), nn.Linear(hidden, 1))
        # The action scorer's first layer, split by input: the board at the actor's tile and at
        # the target's tile (1×1 convolutions, gathered per action), the action's type and item,
        # its numbers, and the state. Summing the parts equals one linear layer over their
        # concatenation, without building it for every action.
        h = action_hidden
        self.actor_tile = nn.Conv2d(channels, h, 1)
        self.target_tile = nn.Conv2d(channels, h, 1)
        self.no_actor = nn.Parameter(torch.zeros(h))
        self.no_target = nn.Parameter(torch.zeros(h))
        self.type_embed = nn.Embedding(spec["action_types"], h)
        self.item_embed = nn.Embedding(spec["action_items"], h)
        self.action_floats = nn.Linear(spec["action_floats"], h)
        self.action_state = nn.Linear(hidden, h)
        self.act = nn.Sequential(nn.ReLU(), nn.Linear(h, h), nn.ReLU(), nn.Linear(h, 1))

    def forward(self, batch: dict[str, torch.Tensor]):
        """Returns (logits [B, A] with -inf past each observation's actions, value [B])."""
        cat, num = batch["cat"].long(), batch["num"].float() / 255.0
        x = torch.cat([e(cat[:, k]).permute(0, 3, 1, 2) for k, e in enumerate(self.cat_embed)]
                      + [num], dim=1)
        h = self.blocks(F.relu(self.stem(x)))  # [B, C, S, S]
        pooled = torch.cat([h.mean((2, 3)), h.amax((2, 3))], dim=1)
        s = self.state(torch.cat([pooled, self.glob(batch["globals"])], dim=1))
        value = self.value(s).squeeze(-1)

        # Actions of the whole batch, one row each; `owner` is the observation they belong to.
        ai, owner, slot = batch["action_ints"].long(), batch["action_owner"], batch["action_slot"]

        def tile(conv, missing, x, y):
            grid = conv(h).flatten(2).transpose(1, 2)  # [B, S*S, H]
            idx = (y.clamp(min=0) * self.size + x.clamp(min=0)).clamp(max=self.size ** 2 - 1)
            f = grid[owner, idx]
            return torch.where((x < 0).unsqueeze(-1), missing.expand_as(f), f)

        z = (tile(self.actor_tile, self.no_actor, ai[:, 2], ai[:, 3])
             + tile(self.target_tile, self.no_target, ai[:, 4], ai[:, 5])
             + self.type_embed(ai[:, 0]) + self.item_embed(ai[:, 1])
             + self.action_floats(batch["action_floats"])
             + self.action_state(s)[owner])
        scores = self.act(z).squeeze(-1)
        logits = torch.full((s.shape[0], batch["max_actions"]), float("-inf"), device=s.device,
                            dtype=scores.dtype)
        logits[owner, slot] = scores
        return logits, value


def collate(obs: list[dict[str, Any]], device) -> dict[str, torch.Tensor]:
    """Stacks observation dicts into a batch; the actions of all observations go in one list."""
    counts = [o["action_ints"].shape[0] for o in obs]
    owner = np.repeat(np.arange(len(obs)), counts)
    slot = np.concatenate([np.arange(c) for c in counts])
    t = lambda x: torch.from_numpy(np.ascontiguousarray(x)).to(device)
    return {
        "cat": t(np.stack([o["cat"] for o in obs])),
        "num": t(np.stack([o["num"] for o in obs])),
        "globals": t(np.stack([o["globals"] for o in obs])),
        "action_ints": t(np.concatenate([o["action_ints"] for o in obs])),
        "action_floats": t(np.concatenate([o["action_floats"] for o in obs])),
        "action_owner": t(owner),
        "action_slot": t(slot),
        "max_actions": max(counts),
    }


def save(path: str, model: Policy, extra: dict[str, Any] | None = None):
    torch.save({"spec": model.spec, "hparams": model.hparams, "state": model.state_dict(),
                **(extra or {})}, path)


def load(path: str, device="cpu") -> tuple[Policy, dict[str, Any]]:
    ckpt = torch.load(path, map_location=device, weights_only=False)
    model = Policy(ckpt["spec"], **ckpt["hparams"]).to(device)
    model.load_state_dict(ckpt["state"])
    return model, ckpt


def pick_device(name: str | None = None) -> torch.device:
    if name:
        return torch.device(name)
    if torch.cuda.is_available():
        return torch.device("cuda")
    if getattr(torch.backends, "mps", None) and torch.backends.mps.is_available():
        return torch.device("mps")
    return torch.device("cpu")


@torch.no_grad()
def act(model: Policy, obs: list[dict[str, Any]], device, greedy: bool = False):
    """Samples (or takes the best) action for each observation; returns actions, log-probs,
    values (numpy)."""
    logits, value = model(collate(obs, device))
    dist = torch.distributions.Categorical(logits=logits)
    action = logits.argmax(-1) if greedy else dist.sample()
    return (action.cpu().numpy(), dist.log_prob(action).cpu().numpy(), value.cpu().numpy())
