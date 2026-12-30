"""PolicyV5: lean, high-throughput residual CNN + hierarchical action-type pointer head.

Designed for fast pure-RL self-play from random weights (Polytopia-style) on version 2
observations:
- Folded one-hot GEMM tile input (`_lean_input`): avoids embedding sorting backward and works
  identically under fp16 autocast and fp32.
- Compact 4×64 residual CNN trunk (`LeanResBlock`) with `TileRMSNorm` (zero permutes, fp16-safe
  on long runs) and KataGo-style global pooling (`gpool_blocks`) so every tile sees sharp local
  tactics (17×17 receptive field at 4 blocks) plus global board state — 100% board-size agnostic
  and without heavy spatial/temporal Transformers.
- Hierarchical action scorer (`PolicyV3._score`: `log P(type) + log P(a | type)` with bilinear
  actor-target gating) so macro action types (Build, Train, Research, AgeUp, Attack) explore
  cleanly from random weights instead of being drowned by MoveUnit.
"""

from __future__ import annotations

from typing import Any

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

from .model import PolicyV2, PolicyV3, TileRMSNorm, masked_pool, symlog


class LeanResBlock(nn.Module):
    """Pre-norm residual 3×3 block with TileRMSNorm (zero permutes, fp16-safe), SiLU, and
    optional KataGo-style global pooling (`gpool`). Second conv starts at zero (identity init)."""

    def __init__(self, c: int, gpool: bool = False):
        super().__init__()
        self.na = TileRMSNorm(c)
        self.a = nn.Conv2d(c, c, 3, padding=1)
        self.nb = TileRMSNorm(c)
        self.b = nn.Conv2d(c, c, 3, padding=1)
        nn.init.zeros_(self.b.weight)
        nn.init.zeros_(self.b.bias)
        self.gp = nn.Linear(3 * c, c) if gpool else None

    def forward(self, x: torch.Tensor, mask: torch.Tensor, area: torch.Tensor) -> torch.Tensor:
        u = F.silu(self.na(x, mask))
        y = self.a(u)
        if self.gp is not None:
            y = y + self.gp(masked_pool(u, mask, area)).to(y.dtype)[:, :, None, None]
        return (x + self.b(F.silu(self.nb(y, mask)))) * mask


class PolicyV5(nn.Module):
    """Lean residual CNN + hierarchical action-type pointer head (`arch="v5"`)."""

    def __init__(self, spec: dict[str, Any], channels: int = 64, blocks: int = 4,
                 hidden: int = 256, action_hidden: int = 128,
                 gpool_blocks: tuple[int, ...] | None = None):
        super().__init__()
        if gpool_blocks is None:
            gpool_blocks = tuple(i for i in range(1, blocks, 2)) or (blocks - 1,)
        self.spec = spec
        self.hparams = dict(
            arch="v5",
            channels=channels,
            blocks=blocks,
            hidden=hidden,
            action_hidden=action_hidden,
            gpool_blocks=tuple(gpool_blocks),
        )

        # Per-tile embeddings + numeric planes + normalized (y, x) coordinates
        vocab = dict(spec["cat_planes"])
        table = torch.tensor(spec["unit_table"], dtype=torch.float32)
        self.register_buffer("unit_table", table, persistent=False)
        self.terrain = nn.Embedding(vocab["terrain"], 8)
        self.unit_kind = nn.Embedding(vocab["unit_kind"], 16)
        self.unit_proj = nn.Linear(table.shape[1], 16)
        self.building_kind = nn.Embedding(vocab["building_kind"], 8)
        self.map_object = nn.Embedding(vocab["map_object"], 4)
        in_ch = 8 + 16 + 8 + 4 + len(spec["num_planes"]) + 2
        c = channels
        self.tile = nn.Sequential(nn.Linear(in_ch, 2 * c), nn.SiLU(), nn.Linear(2 * c, c))

        # Global player/economy features -> hidden state + per-tile bias
        g = spec["globals"]
        self.glob = nn.Sequential(nn.Linear(g, hidden), nn.SiLU(), nn.Linear(hidden, hidden), nn.SiLU())
        self.glob_bias = nn.Linear(hidden, c)

        # Residual CNN trunk with KataGo global-pooling blocks
        self.blocks = nn.ModuleList(LeanResBlock(c, k in gpool_blocks) for k in range(blocks))
        self.final_norm = TileRMSNorm(c)
        self.state = nn.Sequential(nn.Linear(3 * c + hidden, hidden), nn.SiLU())
        self.value = nn.Sequential(nn.Linear(hidden, hidden), nn.SiLU(), nn.Linear(hidden, 1))

        # Hierarchical action scorer (reuses PolicyV3._score: log P(type) + log P(a | type))
        h = action_hidden
        self.n_types = spec["action_types"]
        self.actor_tile = nn.Linear(c, h)
        self.target_tile = nn.Linear(c, h)
        self.pair_proj = nn.Linear(h, h)
        self.no_actor = nn.Parameter(torch.zeros(h))
        self.no_target = nn.Parameter(torch.zeros(h))
        self.type_embed = nn.Embedding(self.n_types, h)
        self.item_embed = nn.Embedding(spec["action_items"], h)
        self.item_unit = nn.Linear(16, h)
        self.action_floats = nn.Linear(spec["action_floats"] + 3, h)
        self.action_state = nn.Linear(hidden, h)
        self.act = nn.Sequential(nn.SiLU(), nn.Linear(h, h), nn.SiLU(), nn.Linear(h, 2))
        self.state_type = nn.Linear(hidden, self.n_types)
        self._balanced_ent: torch.Tensor | None = None
        self._item_ent: torch.Tensor | None = None
        self._item_ent_mask: torch.Tensor | None = None
        self._item_ent_by_type: dict[int, tuple[torch.Tensor, torch.Tensor]] | None = None

    kind_vectors = PolicyV2.kind_vectors
    _score = PolicyV3._score

    def _lean_input(self, batch: dict[str, torch.Tensor], kinds: torch.Tensor) -> torch.Tensor:
        """Folded one-hot GEMM for the 4 tile embeddings + numeric planes + (y, x) coords."""
        cat, num = batch["cat"].long(), batch["num"]
        B, _, H, W = num.shape
        lin = self.tile[0]
        wt = lin.weight
        tabs = [self.terrain.weight, kinds, self.building_kind.weight, self.map_object.weight]
        parts, col = [], 0
        for tb in tabs:
            parts.append(tb @ wt[:, col:col + tb.shape[1]].t())
            col += tb.shape[1]
        table = torch.cat(parts, 0)  # [sum of vocabularies, 2c]
        offs = torch.tensor(np.cumsum([0] + [tb.shape[0] for tb in tabs[:-1]]), device=num.device)
        idx = (cat + offs[None, :, None, None]).permute(0, 2, 3, 1).reshape(-1, len(tabs))
        dt = torch.float16 if (num.is_cuda and torch.is_autocast_enabled()) else torch.float32
        onehot = torch.zeros(idx.shape[0], table.shape[0], device=num.device, dtype=dt).scatter_(1, idx, 1.0)
        n_num = len(self.spec["num_planes"])
        w_num, w_y, w_x = wt[:, col:col + n_num], wt[:, col + n_num], wt[:, col + n_num + 1]
        hw = batch["hw"].float()
        ys = (torch.arange(H, device=num.device).float() + 0.5)[None, :, None] / hw[:, 0, None, None]
        xs = (torch.arange(W, device=num.device).float() + 0.5)[None, None, :] / hw[:, 1, None, None]
        numf = num.permute(0, 2, 3, 1).reshape(-1, n_num).to(dt) / 255.0
        y = onehot @ table.to(dt) + numf @ w_num.t().to(dt)
        return y.view(B, H, W, -1) + ys[..., None] * w_y + xs[..., None] * w_x + lin.bias

    def trunk(self, batch: dict[str, torch.Tensor]):
        """Board + globals -> (tile features [B, C, H, W], state [B, hidden], kinds, B, H, W)."""
        num = batch["num"]
        B, _, H, W = num.shape
        mask = num[:, :1].float() / 255.0  # on_map
        area = mask.sum((1, 2, 3)).clamp(min=1.0)
        kinds = self.kind_vectors()
        g = self.glob(symlog(batch["globals"]))
        y = F.silu(self._lean_input(batch, kinds))
        x = (self.tile[2](y) + self.glob_bias(g)[:, None, None, :]).permute(0, 3, 1, 2) * mask
        for blk in self.blocks:
            x = blk(x, mask, area)
        h = F.silu(self.final_norm(x, mask))
        s = self.state(torch.cat([masked_pool(h, mask, area).to(g.dtype), g], dim=1))
        return h, s, kinds, B, H, W

    def forward(self, batch: dict[str, torch.Tensor]):
        """Returns (logits [B, A] float32 with -inf past each observation's actions, value [B])."""
        h, s, kinds, B, H, W = self.trunk(batch)
        value = self.value(s).squeeze(-1).float()
        return self._score(batch, h.float(), s.float(), kinds.float(), B, H, W), value

    def state_value(self, batch: dict[str, torch.Tensor]) -> torch.Tensor:
        """Value head alone (skips action scorer; used when running PolicyV5 as a separate critic)."""
        return self.value(self.trunk(batch)[1]).squeeze(-1).float()
