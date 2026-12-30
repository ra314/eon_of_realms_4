"""The policy/value network.

The board goes through a small residual CNN; the player's globals through an MLP; together they
make a state vector, from which the value head predicts the outcome. Each legal action is scored
from what the CNN computed at its actor's and its target's tiles, embeddings of its type and item,
its own numbers, and the state vector. A softmax over the scores is the policy, so the network
handles any number of actions (a pointer network over the legal commands).
"""

from __future__ import annotations

import math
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


def symlog(x: torch.Tensor) -> torch.Tensor:
    return torch.sign(x) * torch.log1p(x.abs())


def masked_pool(h: torch.Tensor, mask: torch.Tensor, area: torch.Tensor) -> torch.Tensor:
    """Pools [B, C, H, W] over the on-map tiles only: mean, mean scaled by map size (KataGo),
    max. `area` [B] is the number of on-map tiles. Computed in float32."""
    h = h.float()
    mean = (h * mask).sum((2, 3)) / area[:, None]
    scaled = mean * ((area.sqrt() - 30.0) / 10.0)[:, None]
    big = torch.finfo(h.dtype).max
    mx = torch.where(mask > 0, h, -big).amax((2, 3))
    return torch.cat([mean, scaled, mx], dim=1)


class TileNorm(nn.LayerNorm):
    """LayerNorm over the channels of each tile of [B, C, H, W]: no batch statistics, so padding
    and train/eval modes don't matter. Off-map tiles stay zero."""

    def forward(self, x, mask):
        return super().forward(x.permute(0, 2, 3, 1)).permute(0, 3, 1, 2) * mask


class ResBlockV2(nn.Module):
    """Pre-activation residual block (norm, ReLU, conv, twice); with `gpool`, a bias from the
    pooled input after the first convolution (KataGo's global pooling). The last convolution
    starts at zero, so the block starts as the identity. Without the norms, 8 blocks diverged
    in the third epoch of behaviour cloning."""

    def __init__(self, c: int, gpool: bool, norms: bool = True):
        super().__init__()
        # Without norms (`PolicyV2(lean=True)`): a quarter less learning time for a 2-block
        # trunk, whose zero-initialised last convolutions still start each block as the identity.
        self.na, self.nb = (TileNorm(c), TileNorm(c)) if norms else (None, None)
        self.a = nn.Conv2d(c, c, 3, padding=1)
        self.b = nn.Conv2d(c, c, 3, padding=1)
        nn.init.zeros_(self.b.weight)
        nn.init.zeros_(self.b.bias)
        self.gp = nn.Linear(3 * c, c) if gpool else None

    def forward(self, x, mask, area):
        u = F.relu(self.na(x, mask) if self.na is not None else x)
        y = self.a(u)
        if self.gp is not None:
            y = y + self.gp(masked_pool(u, mask, area)).to(y.dtype)[:, :, None, None]
        return (x + self.b(F.relu(self.nb(y, mask) if self.nb is not None else y))) * mask


class PolicyV2(nn.Module):
    """The network of aok-rl/NETWORK.md, for version 2 observations.

    Per tile: embeddings (a unit kind is a learned vector plus a projection of its record in the
    unit table), the numeric planes and coordinates go through a per-tile MLP; the globals,
    symlog-scaled, through an MLP whose output also biases every tile. A residual trunk with
    global-pooling blocks follows, masked to the map. The value and the action scorer are as in
    `Policy`, with the actions' outcome floats and the actor-to-target offset.
    1×1 layers are `nn.Linear` on channels-last tensors (GEMMs, not MIOpen convolutions)."""

    fp16_score = False  # see `_score`

    def action_context(self, ai, owner, slot, B, max_actions, H, W, flat):
        """Extra per-action features (`PolicyET`'s attention from the action's tile); none here."""
        return None

    def __init__(self, spec: dict[str, Any], channels: int = 64, blocks: int = 8, hidden: int = 256,
                 action_hidden: int = 128, gpool_blocks: tuple[int, ...] = (2, 5), lean: bool = False):
        super().__init__()
        self.spec = spec
        self.hparams = dict(arch="v2", channels=channels, blocks=blocks, hidden=hidden,
                            action_hidden=action_hidden, gpool_blocks=tuple(gpool_blocks), lean=lean)
        # lean (new networks only; older checkpoints keep the exact path they trained with): no
        # norms inside the residual blocks, and the tile embeddings folded into one one-hot GEMM.
        self.lean = lean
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
        self.tile = nn.Sequential(nn.Linear(in_ch, 2 * c), nn.ReLU(), nn.Linear(2 * c, c))
        g = spec["globals"]
        self.glob = nn.Sequential(nn.Linear(g, hidden), nn.ReLU(), nn.Linear(hidden, hidden), nn.ReLU())
        self.glob_bias = nn.Linear(hidden, c)
        self.blocks = nn.ModuleList(ResBlockV2(c, k in gpool_blocks, norms=not lean) for k in range(blocks))
        self.final_norm = TileNorm(c)
        self.state = nn.Sequential(nn.Linear(3 * c + hidden, hidden), nn.ReLU())
        self.value = nn.Sequential(nn.Linear(hidden, hidden), nn.ReLU(), nn.Linear(hidden, 1))
        h = action_hidden
        self.actor_tile = nn.Linear(c, h)
        self.target_tile = nn.Linear(c, h)
        self.no_actor = nn.Parameter(torch.zeros(h))
        self.no_target = nn.Parameter(torch.zeros(h))
        self.type_embed = nn.Embedding(spec["action_types"], h)
        self.item_embed = nn.Embedding(spec["action_items"], h)
        self.item_unit = nn.Linear(16, h)
        self.action_floats = nn.Linear(spec["action_floats"] + 3, h)
        self.action_state = nn.Linear(hidden, h)
        self.act = nn.Sequential(nn.ReLU(), nn.Linear(h, h), nn.ReLU(), nn.Linear(h, 1))

    def kind_vectors(self) -> torch.Tensor:
        """[unit kinds + 1, 16]: each kind's learned vector plus its record's projection."""
        return self.unit_kind.weight + self.unit_proj(self.unit_table)

    def forward(self, batch: dict[str, torch.Tensor]):
        """Returns (logits [B, A] float32 with -inf past each observation's actions, value [B])."""
        h, s, kinds, B, H, W = self.trunk(batch)
        value = self.value(s).squeeze(-1).float()

        # The action scorer runs in float32: softmax ignores a shift shared by all scores, so
        # nothing stops them drifting, and in behaviour cloning they passed fp16's 65,504.
        return self._score(batch, h.float(), s.float(), kinds.float(), B, H, W), value

    def state_value(self, batch: dict[str, torch.Tensor]) -> torch.Tensor:
        """The value alone (no actions needed in `batch`): critic experiments, aokrl.value_lab."""
        return self.value(self.trunk(batch)[1]).squeeze(-1).float()

    def _lean_input(self, batch, kinds):
        """The first tile layer's pre-activation [B, H, W, 2c], the same function as the
        embeddings + concatenation + Linear of `trunk`: each embedding table times its slice of
        the layer's weight is one table of 2c-wide rows, so the four lookups become one one-hot
        GEMM (the embeddings' sorting backward was a ninth of the learning pass)."""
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
        dt = torch.float16 if num.is_cuda else torch.float32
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
        """The board and globals -> (tile features h [B, C, H, W], state s [B, hidden], kinds, B, H, W)."""
        if self.lean:
            return self._lean_trunk(batch)
        cat, num = batch["cat"].long(), batch["num"].float() / 255.0
        B, _, H, W = num.shape
        mask = num[:, :1]  # on_map
        area = mask.sum((1, 2, 3)).clamp(min=1.0)
        hw = batch["hw"].float()  # [B, 2]: each map's height and width
        ys = (torch.arange(H, device=num.device).float() + 0.5)[None, :, None] / hw[:, 0, None, None]
        xs = (torch.arange(W, device=num.device).float() + 0.5)[None, None, :] / hw[:, 1, None, None]
        kinds = self.kind_vectors()
        x = torch.cat([
            self.terrain(cat[:, 0]), F.embedding(cat[:, 1], kinds), self.building_kind(cat[:, 2]),
            self.map_object(cat[:, 3]), num.permute(0, 2, 3, 1),
            ys.expand(B, H, W)[..., None], xs.expand(B, H, W)[..., None],
        ], dim=-1)  # [B, H, W, in]
        g = self.glob(symlog(batch["globals"]))
        x = (self.tile(x) + self.glob_bias(g)[:, None, None, :]).permute(0, 3, 1, 2) * mask
        for blk in self.blocks:
            x = blk(x, mask, area)
        h = F.relu(self.final_norm(x, mask))  # [B, C, H, W], zero off the map
        s = self.state(torch.cat([masked_pool(h, mask, area).to(g.dtype), g], dim=1))
        return h, s, kinds, B, H, W

    def _lean_trunk(self, batch):
        num = batch["num"]
        B, _, H, W = num.shape
        mask = num[:, :1].float() / 255.0  # on_map
        area = mask.sum((1, 2, 3)).clamp(min=1.0)
        kinds = self.kind_vectors()
        g = self.glob(symlog(batch["globals"]))
        y = F.relu(self._lean_input(batch, kinds))
        x = (self.tile[2](y) + self.glob_bias(g)[:, None, None, :]).permute(0, 3, 1, 2) * mask
        for blk in self.blocks:
            x = blk(x, mask, area)
        h = F.relu(self.final_norm(x, mask))
        s = self.state(torch.cat([masked_pool(h, mask, area).to(g.dtype), g], dim=1))
        return h, s, kinds, B, H, W

    @torch.autocast("cuda", enabled=False)
    def _score(self, batch, h, s, kinds, B, H, W):
        ai, owner, slot = batch["action_ints"].long(), batch["action_owner"], batch["action_slot"]
        grid = h.permute(0, 2, 3, 1).reshape(B, H * W, -1)

        flat = grid.reshape(B * H * W, -1)

        def tile(lin, missing, x, y):
            idx = (y.clamp(min=0) * W + x.clamp(min=0)).clamp(max=H * W - 1)
            # index_select, not grid[owner, idx]: the same rows, but its backward is an
            # index_add, where advanced indexing's sorts made it a sixth of the learning pass.
            rows = flat.index_select(0, owner * (H * W) + idx)
            # The entity transformer projects in fp16 (fp32 GEMMs were a fifth of its learning
            # pass); the CNN keeps fp32, so its trained checkpoints play exactly as before.
            with torch.autocast("cuda", dtype=torch.float16, enabled=self.fp16_score and rows.is_cuda):
                f = lin(rows).float()
            return torch.where((x < 0).unsqueeze(-1), missing.to(f.dtype).expand_as(f), f)

        both = ((ai[:, 2] >= 0) & (ai[:, 4] >= 0)).float()
        dx, dy = (ai[:, 4] - ai[:, 2]).float() * both, (ai[:, 5] - ai[:, 3]).float() * both
        offset = torch.stack([dx / 16, dy / 16, (dx.abs() + dy.abs()) / 16], dim=1)
        item = ai[:, 1]
        first = self.spec["unit_items"]
        is_unit = (item >= first) & (item < first + kinds.shape[0] - 1)
        unit_vec = self.item_unit(kinds.index_select(0, (item - first + 1).clamp(0, kinds.shape[0] - 1)))
        z = (tile(self.actor_tile, self.no_actor, ai[:, 2], ai[:, 3])
             + tile(self.target_tile, self.no_target, ai[:, 4], ai[:, 5])
             + self.type_embed(ai[:, 0]) + self.item_embed(item)
             + unit_vec * is_unit.unsqueeze(-1).to(unit_vec.dtype)
             + self.action_floats(torch.cat([batch["action_floats"].float(), offset], dim=1))
             + self.action_state(s).index_select(0, owner))
        ctx = self.action_context(ai, owner, slot, B, batch["max_actions"], H, W, flat)
        if ctx is not None:
            z = z + ctx
        scores = self.act(z).squeeze(-1)
        logits = torch.full((B, batch["max_actions"]), float("-inf"), device=s.device)
        logits[owner, slot] = scores
        return logits


class PolicyET(nn.Module):
    """The entity transformer (aok-rl/PLAN-superhuman.md, Phase 2), on version 2 observations.

    Every tile gets the per-tile embedding of `PolicyV2` (no convolution). Tokens: one per tile
    holding a unit, a building (each footprint tile), a map object, a relic or a Ruin; one per
    `patch`×`patch` block of the map (the masked mean of its tiles: terrain and empty ground);
    one for the globals. A pre-norm transformer runs over them. Each tile's output is its
    embedding plus its entity token's output (if any) plus its patch token's output, so the
    action scorer of `PolicyV2` (actor and target tiles) works unchanged; the state is the global
    token's output with the mean over the other tokens."""

    def __init__(self, spec: dict[str, Any], d: int = 128, layers: int = 4, heads: int = 4, ff: int = 256,
                 patch: int = 4, hidden: int = 256, action_hidden: int = 128, freqs: int = 4,
                 tile_layers: int = 1, action_attn: bool = False, stem_blocks: int = 0,
                 stem_channels: int = 64):
        super().__init__()
        self.spec = spec
        self.fp16_score = True
        self.hparams = dict(arch="et", d=d, layers=layers, heads=heads, ff=ff, patch=patch, hidden=hidden,
                            action_hidden=action_hidden, freqs=freqs, tile_layers=tile_layers,
                            action_attn=action_attn, stem_blocks=stem_blocks, stem_channels=stem_channels)
        vocab = dict(spec["cat_planes"])
        names = list(spec["num_planes"])
        self.relic, self.ruin = names.index("relic"), names.index("ruin")
        table = torch.tensor(spec["unit_table"], dtype=torch.float32)
        self.register_buffer("unit_table", table, persistent=False)
        self.terrain = nn.Embedding(vocab["terrain"], 8)
        self.unit_kind = nn.Embedding(vocab["unit_kind"], 16)
        self.unit_proj = nn.Linear(table.shape[1], 16)
        self.building_kind = nn.Embedding(vocab["building_kind"], 8)
        self.map_object = nn.Embedding(vocab["map_object"], 4)
        self.freqs = freqs
        in_ch = 8 + 16 + 8 + 4 + len(names) + 2 + 4 * freqs
        # One layer by default: it runs on every tile (most of them empty ground), and the
        # transformer does the rest; two layers cost a third of the learning pass.
        t_out = stem_channels if stem_blocks else d
        self.tile = (nn.Linear(in_ch, t_out) if tile_layers == 1 else
                     nn.Sequential(nn.Linear(in_ch, 2 * t_out), nn.ReLU(), nn.Linear(2 * t_out, t_out)))
        g = spec["globals"]
        self.glob = nn.Sequential(nn.Linear(g, hidden), nn.ReLU(), nn.Linear(hidden, hidden), nn.ReLU())
        self.glob_bias = nn.Linear(hidden, d)
        self.glob_token = nn.Linear(hidden, d)
        self.kind_token = nn.Embedding(3, d)  # entity, patch, global
        # `stem_blocks` residual 3×3 conv blocks on the tiles first (local context: 2 blocks see
        # 9×9 around a tile), at `stem_channels`, then a projection to d. 128 channels cost 2×.
        self.stem = nn.ModuleList(ResBlockV2(stem_channels, False) for _ in range(stem_blocks))
        self.stem_proj = nn.Linear(stem_channels, d) if stem_blocks else None
        self.patch = patch
        layer = nn.TransformerEncoderLayer(d, heads, ff, dropout=0.0, activation="gelu", batch_first=True,
                                           norm_first=True)
        self.encoder = nn.TransformerEncoder(layer, layers, norm=nn.LayerNorm(d), enable_nested_tensor=False)
        self.out_norm = nn.LayerNorm(d)
        self.state = nn.Sequential(nn.Linear(2 * d + hidden, hidden), nn.ReLU())
        self.value = nn.Sequential(nn.Linear(hidden, hidden), nn.ReLU(), nn.Linear(hidden, 1))
        h = action_hidden
        self.actor_tile = nn.Linear(d, h)
        self.target_tile = nn.Linear(d, h)
        self.no_actor = nn.Parameter(torch.zeros(h))
        self.no_target = nn.Parameter(torch.zeros(h))
        self.type_embed = nn.Embedding(spec["action_types"], h)
        self.item_embed = nn.Embedding(spec["action_items"], h)
        self.item_unit = nn.Linear(16, h)
        self.action_floats = nn.Linear(spec["action_floats"] + 3, h)
        self.action_state = nn.Linear(hidden, h)
        self.act = nn.Sequential(nn.ReLU(), nn.Linear(h, h), nn.ReLU(), nn.Linear(h, 1))
        # With `action_attn`: each action's target tile (else its actor's) attends over its
        # board's tokens, so a move to empty ground sees what is near it (the CNN's tiles see
        # ~17 tiles around; an ET tile only itself and its patch).
        self.action_attn = action_attn
        if action_attn:
            self.heads = heads
            self.ctx_q = nn.Linear(d, d)
            self.ctx_type = nn.Embedding(spec["action_types"], d)
            self.ctx_kv = nn.Linear(d, 2 * d)
            self.ctx_out = nn.Linear(d, h)
            nn.init.zeros_(self.ctx_out.weight)
            nn.init.zeros_(self.ctx_out.bias)

    kind_vectors = PolicyV2.kind_vectors
    _score = PolicyV2._score

    def action_context(self, ai, owner, slot, B, max_actions, H, W, flat):
        if not self.action_attn:
            return None
        y, valid = self._tokens
        use_t = ai[:, 4] >= 0
        x = torch.where(use_t, ai[:, 4], ai[:, 2]).clamp(min=0)
        yy = torch.where(use_t, ai[:, 5], ai[:, 3]).clamp(min=0)
        idx = (yy * W + x).clamp(max=H * W - 1)
        with torch.autocast("cuda", dtype=torch.float16, enabled=flat.is_cuda):
            rows = flat.index_select(0, owner * (H * W) + idx)
            q = self.ctx_q(rows) + self.ctx_type(ai[:, 0])
            d = q.shape[-1]
            A = max_actions
            at = owner * A + slot
            Q = q.new_zeros(B * A, d).index_copy(0, at, q).view(B, A, self.heads, d // self.heads).transpose(1, 2)
            k, v = self.ctx_kv(y).chunk(2, dim=-1)
            T = y.shape[1]
            k = k.view(B, T, self.heads, d // self.heads).transpose(1, 2)
            v = v.view(B, T, self.heads, d // self.heads).transpose(1, 2)
            o = F.scaled_dot_product_attention(Q, k.to(Q.dtype), v.to(Q.dtype), attn_mask=valid[:, None, None, :])
            o = o.transpose(1, 2).reshape(B * A, d).index_select(0, at)
            out = self.ctx_out(o)
        return out.float()

    def forward(self, batch: dict[str, torch.Tensor]):
        """Returns (logits [B, A] float32 with -inf past each observation's actions, value [B])."""
        h, s, kinds, B, H, W = self.trunk(batch)
        value = self.value(s).squeeze(-1).float()
        return self._score(batch, h.float(), s.float(), kinds.float(), B, H, W), value

    def state_value(self, batch: dict[str, torch.Tensor]) -> torch.Tensor:
        return self.value(self.trunk(batch)[1]).squeeze(-1).float()

    def trunk(self, batch: dict[str, torch.Tensor]):
        """-> (tile features [B, d, H, W], state [B, hidden], kinds, B, H, W)."""
        cat, num = batch["cat"].long(), batch["num"].float() / 255.0
        B, _, H, W = num.shape
        dev = num.device
        mask = num[:, 0]  # [B, H, W] on_map
        hw = batch["hw"].float()
        yi = torch.arange(H, device=dev).float()[None, :, None].expand(B, H, W)
        xi = torch.arange(W, device=dev).float()[None, None, :].expand(B, H, W)
        ys = (yi + 0.5) / hw[:, 0, None, None]
        xs = (xi + 0.5) / hw[:, 1, None, None]
        # Absolute tile position in sines and cosines (periods 64, 32, 16, 8 tiles): distances
        # between tokens matter (ranges, walks) and attention has no grid of its own.
        f = (2 ** torch.arange(self.freqs, device=dev).float()) * (2 * math.pi / 64)
        ang = torch.cat([yi[..., None] * f, xi[..., None] * f], dim=-1)
        kinds = self.kind_vectors()
        x = torch.cat([
            self.terrain(cat[:, 0]), F.embedding(cat[:, 1], kinds), self.building_kind(cat[:, 2]),
            self.map_object(cat[:, 3]), num.permute(0, 2, 3, 1), ys[..., None], xs[..., None],
            torch.sin(ang), torch.cos(ang),
        ], dim=-1)  # [B, H, W, in]
        g = self.glob(symlog(batch["globals"]))
        x = self.tile(x)
        if len(self.stem):
            m4, area = mask[:, None], mask.sum((1, 2)).clamp(min=1.0)
            xc = x.permute(0, 3, 1, 2) * m4
            for blk in self.stem:
                xc = blk(xc, m4, area)
            x = self.stem_proj(xc.permute(0, 2, 3, 1))
        x = (x + self.glob_bias(g)[:, None, None, :]) * mask[..., None]  # [B, H, W, d]
        d = x.shape[-1]
        flat = x.reshape(B, H * W, d)

        # Entity tokens: the tiles with something on them, gathered to the front.
        ent = ((cat[:, 1] > 0) | (cat[:, 2] > 0) | (cat[:, 3] > 0) | (num[:, self.relic] > 0)
               | (num[:, self.ruin] > 0)).reshape(B, H * W) & (mask.reshape(B, H * W) > 0)
        counts = ent.sum(1)
        K = max(int(counts.max()), 1)
        order = torch.argsort((~ent).to(torch.int8), dim=1, stable=True)[:, :K]  # [B, K]
        ent_valid = torch.arange(K, device=dev)[None, :] < counts[:, None]
        ent_tok = torch.gather(flat, 1, order[..., None].expand(B, K, d))

        # Patch tokens: the masked mean of each patch×patch block.
        P = self.patch
        Hp, Wp = -(-H // P), -(-W // P)
        xp = F.pad(x.permute(0, 3, 1, 2), (0, Wp * P - W, 0, Hp * P - H))
        mp = F.pad(mask[:, None], (0, Wp * P - W, 0, Hp * P - H))
        area = F.avg_pool2d(mp, P) * P * P  # [B, 1, Hp, Wp] on-map tiles per patch
        patch_tok = (F.avg_pool2d(xp, P) * P * P / area.clamp(min=1)).flatten(2).transpose(1, 2)
        patch_valid = area.flatten(1) > 0  # [B, Hp*Wp]

        tok = torch.cat([
            ent_tok + self.kind_token.weight[0],
            patch_tok.to(ent_tok.dtype) + self.kind_token.weight[1],
            (self.glob_token(g) + self.kind_token.weight[2])[:, None, :].to(ent_tok.dtype),
        ], dim=1)
        valid = torch.cat([ent_valid, patch_valid, torch.ones(B, 1, dtype=torch.bool, device=dev)], dim=1)
        y = self.encoder(tok, src_key_padding_mask=~valid)  # [B, K + Hp*Wp + 1, d]
        y = y * valid[..., None]
        y_ent, y_patch, y_glob = y[:, :K], y[:, K:K + Hp * Wp], y[:, -1]

        # Back onto the tiles: embedding + entity output + patch output.
        grid = flat + torch.zeros_like(flat).scatter_add(
            1, order[..., None].expand(B, K, d), y_ent * ent_valid[..., None])
        pg = y_patch.transpose(1, 2).reshape(B, d, Hp, Wp)
        pg = pg.repeat_interleave(P, 2).repeat_interleave(P, 3)[:, :, :H, :W]
        h = F.relu(self.out_norm(grid.reshape(B, H, W, d) + pg.permute(0, 2, 3, 1)))
        h = (h * mask[..., None]).permute(0, 3, 1, 2)  # [B, d, H, W]
        self._tokens = (y, valid)  # for `action_context`
        pooled = (y.float().sum(1) - y_glob.float()) / (valid.sum(1, keepdim=True) - 1).clamp(min=1)
        s = self.state(torch.cat([y_glob.to(g.dtype), pooled.to(g.dtype), g], dim=1))
        return h, s, kinds, B, H, W


class TileRMSNorm(nn.Module):
    """Per-tile RMSNorm directly on NCHW tensors: no permute copies, strictly padding-invariant
    (off-map zeros never affect on-map tiles), and bounds activations cleanly under fp16."""

    def __init__(self, c: int, eps: float = 1e-6):
        super().__init__()
        self.weight = nn.Parameter(torch.ones(c))
        self.eps = eps

    def forward(self, x: torch.Tensor, mask: torch.Tensor) -> torch.Tensor:
        rms = (x.float().pow(2).mean(dim=1, keepdim=True) + self.eps).rsqrt().to(x.dtype)
        return (x * rms * self.weight[None, :, None, None]) * mask


class PyramidBlock(nn.Module):
    """Pre-norm residual 3×3 block with TileRMSNorm and SiLU; last conv starts at zero."""

    def __init__(self, c: int):
        super().__init__()
        self.na = TileRMSNorm(c)
        self.a = nn.Conv2d(c, c, 3, padding=1)
        self.nb = TileRMSNorm(c)
        self.b = nn.Conv2d(c, c, 3, padding=1)
        nn.init.zeros_(self.b.weight)
        nn.init.zeros_(self.b.bias)

    def forward(self, x: torch.Tensor, mask: torch.Tensor) -> torch.Tensor:
        y = self.a(F.silu(self.na(x, mask)))
        return (x + self.b(F.silu(self.nb(y, mask)))) * mask


class PolicyV3(nn.Module):
    """Multi-scale U-Net pyramid + quarter-resolution global spatial Transformer + hierarchical
    action-type pointer head (scratch3, version 2 observations).

    - Full-res (1×) and half-res (1/2×) residual blocks preserve sharp 1-tile tactics (terrain,
      adjacency, threats, mill/farm layouts) while staying ≤64 Conv2d channels for ROCm stability.
    - Quarter-res (1/4×) 2D-positional Pre-Norm Transformer gives every tile a 100% full-map
      receptive field with exact spatial geometry at negligible cost (~36–110 tokens).
    - Hierarchical action scorer factors log P(a) = log P(type(a)) + log P(a | type(a)), so all
      legal action types (Attack, Build, Train, Research, Move, EndTurn) explore cleanly from
      update 1 instead of being drowned 200:1 by MoveUnit. Exact normalized log-probs, drop-in
      compatible with Categorical, benchmark.py and serve.py.
    """

    def __init__(self, spec: dict[str, Any], channels: int = 64, enc0_blocks: int = 1,
                 d_coarse: int = 128, coarse_layers: int = 2, heads: int = 4,
                 hidden: int = 256, action_hidden: int = 128):
        super().__init__()
        self.spec = spec
        self.hparams = dict(arch="v3", channels=channels, enc0_blocks=enc0_blocks,
                            d_coarse=d_coarse, coarse_layers=coarse_layers, heads=heads,
                            hidden=hidden, action_hidden=action_hidden)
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
        g = spec["globals"]
        self.glob = nn.Sequential(nn.Linear(g, hidden), nn.SiLU(), nn.Linear(hidden, hidden), nn.SiLU())
        self.glob_bias = nn.Linear(hidden, c)

        # Pyramid encoder: 1× -> 1/2× -> 1/4×
        self.enc0 = nn.ModuleList(PyramidBlock(c) for _ in range(enc0_blocks))
        self.down1 = nn.Conv2d(c, c, 3, stride=2, padding=1)
        self.enc1 = PyramidBlock(c)
        self.down2 = nn.Conv2d(c, c, 3, stride=2, padding=1)

        # Quarter-res global spatial Transformer
        self.to_coarse = nn.Linear(c, d_coarse)
        self.glob_token = nn.Linear(hidden, d_coarse)
        self.pos_proj = nn.Linear(16, d_coarse)
        layer = nn.TransformerEncoderLayer(
            d_coarse, heads, 2 * d_coarse, dropout=0.0, activation="gelu",
            batch_first=True, norm_first=True,
        )
        self.coarse_tf = nn.TransformerEncoder(
            layer, coarse_layers, norm=nn.LayerNorm(d_coarse), enable_nested_tensor=False
        )
        self.from_coarse = nn.Linear(d_coarse, c)

        # Pyramid decoder: 1/4× -> 1/2× -> 1×
        self.dec1 = PyramidBlock(c)
        self.dec0 = PyramidBlock(c)
        self.final_norm = TileRMSNorm(c)

        # State & Value
        self.state = nn.Sequential(nn.Linear(3 * c + d_coarse + hidden, hidden), nn.SiLU())
        self.value = nn.Sequential(nn.Linear(hidden, hidden), nn.SiLU(), nn.Linear(hidden, 1))

        # Hierarchical action scorer with bilinear actor-target gating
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

    def trunk(self, batch: dict[str, torch.Tensor]):
        cat, num = batch["cat"].long(), batch["num"].float() / 255.0
        B, _, H, W = num.shape
        dev = num.device
        mask0 = num[:, :1]  # on_map
        area0 = mask0.sum((1, 2, 3)).clamp(min=1.0)
        hw = batch["hw"].float()
        ys = (torch.arange(H, device=dev).float() + 0.5)[None, :, None] / hw[:, 0, None, None]
        xs = (torch.arange(W, device=dev).float() + 0.5)[None, None, :] / hw[:, 1, None, None]
        kinds = self.kind_vectors()
        x = torch.cat([
            self.terrain(cat[:, 0]), F.embedding(cat[:, 1], kinds), self.building_kind(cat[:, 2]),
            self.map_object(cat[:, 3]), num.permute(0, 2, 3, 1),
            ys.expand(B, H, W)[..., None], xs.expand(B, H, W)[..., None],
        ], dim=-1)
        g = self.glob(symlog(batch["globals"]))
        x0 = (self.tile(x) + self.glob_bias(g)[:, None, None, :]).permute(0, 3, 1, 2) * mask0
        for blk in self.enc0:
            x0 = blk(x0, mask0)

        mask1 = F.max_pool2d(mask0, 2, ceil_mode=True)
        x1 = self.enc1(self.down1(x0) * mask1, mask1)

        mask2 = F.max_pool2d(mask1, 2, ceil_mode=True)
        x2 = self.down2(x1) * mask2
        _, C, H2, W2 = x2.shape
        yi = torch.arange(H2, device=dev).float()[None, :, None].expand(B, H2, W2)
        xi = torch.arange(W2, device=dev).float()[None, None, :].expand(B, H2, W2)
        freqs = (2 ** torch.arange(4, device=dev).float()) * (2 * math.pi / 16.0)
        ang = torch.cat([yi[..., None] * freqs, xi[..., None] * freqs], dim=-1)
        pos = torch.cat([torch.sin(ang), torch.cos(ang)], dim=-1).reshape(B, H2 * W2, 16)

        tok = self.to_coarse(x2.permute(0, 2, 3, 1).reshape(B, H2 * W2, C)) + self.pos_proj(pos)
        gtok = self.glob_token(g)[:, None, :].to(tok.dtype)
        tokens = torch.cat([gtok, tok], dim=1)
        valid = torch.cat([torch.ones(B, 1, dtype=torch.bool, device=dev), mask2.flatten(1) > 0], dim=1)
        # Quarter-res grid has only ~26–110 tokens: math SDPA is fast and avoids ROCm AOTriton
        # crashes/segfaults on Navi32 (gfx1101 / RX 7800 XT) under multi-threaded actors/benchmarks.
        with torch.nn.attention.sdpa_kernel(torch.nn.attention.SDPBackend.MATH):
            y = self.coarse_tf(tokens, src_key_padding_mask=~valid)
        y_glob = y[:, 0]
        y_map = self.from_coarse(y[:, 1:]).transpose(1, 2).reshape(B, C, H2, W2) * mask2

        u1 = F.interpolate(y_map, size=x1.shape[-2:], mode="bilinear", align_corners=False)
        d1 = self.dec1((x1 + u1) * mask1, mask1)
        u0 = F.interpolate(d1, size=(H, W), mode="bilinear", align_corners=False)
        d0 = self.dec0((x0 + u0) * mask0, mask0)
        h = F.silu(self.final_norm(d0, mask0))

        pooled = masked_pool(h, mask0, area0).to(g.dtype)
        s = self.state(torch.cat([pooled, y_glob.to(g.dtype), g], dim=1))
        return h, s, kinds, B, H, W

    @torch.autocast("cuda", enabled=False)
    def _score(self, batch: dict[str, torch.Tensor], h, s, kinds, B: int, H: int, W: int):
        ai, owner, slot = batch["action_ints"].long(), batch["action_owner"], batch["action_slot"]
        flat = h.permute(0, 2, 3, 1).reshape(B * H * W, -1)

        def tile(lin, missing, x, y):
            idx = (y.clamp(min=0) * W + x.clamp(min=0)).clamp(max=H * W - 1)
            f = lin(flat.index_select(0, owner * (H * W) + idx))
            return torch.where((x < 0).unsqueeze(-1), missing.expand_as(f), f)

        af = tile(self.actor_tile, self.no_actor, ai[:, 2], ai[:, 3])
        tf = tile(self.target_tile, self.no_target, ai[:, 4], ai[:, 5])
        both = ((ai[:, 2] >= 0) & (ai[:, 4] >= 0)).float()
        dx, dy = (ai[:, 4] - ai[:, 2]).float() * both, (ai[:, 5] - ai[:, 3]).float() * both
        offset = torch.stack([dx / 16, dy / 16, (dx.abs() + dy.abs()) / 16], dim=1)
        item = ai[:, 1]
        first = self.spec["unit_items"]
        is_unit = (item >= first) & (item < first + kinds.shape[0] - 1)
        unit_vec = self.item_unit(kinds.index_select(0, (item - first + 1).clamp(0, kinds.shape[0] - 1)))
        atype = ai[:, 0]
        z = (af + tf + self.pair_proj(af * tf) * both.unsqueeze(-1)
             + self.type_embed(atype) + self.item_embed(item)
             + unit_vec * is_unit.unsqueeze(-1)
             + self.action_floats(torch.cat([batch["action_floats"].float(), offset], dim=1))
             + self.action_state(s).index_select(0, owner))
        out = self.act(z)  # [N, 2]: within-type score, type quality bonus
        within_s, type_q = out[:, 0], out[:, 1]

        T = self.n_types
        group = owner * T + atype  # [N] in 0..B*T-1
        BT = B * T
        neg_inf = torch.full((BT,), float("-inf"), device=s.device)
        gmax = neg_inf.clone().scatter_reduce_(0, group, within_s, reduce="amax", include_self=True)
        gmax_safe = torch.where(torch.isfinite(gmax), gmax, torch.zeros_like(gmax))
        ex = torch.exp(within_s - gmax_safe.index_select(0, group))
        gsum = torch.zeros(BT, device=s.device).scatter_add_(0, group, ex)
        glse = gmax_safe + torch.log(gsum.clamp(min=1e-30))
        log_p_within = within_s - glse.index_select(0, group)

        qmax = neg_inf.clone().scatter_reduce_(0, group, type_q, reduce="amax", include_self=True)
        present = torch.isfinite(qmax).view(B, T)
        qmax_safe = torch.where(present, qmax.view(B, T), torch.zeros(B, T, device=s.device))
        t_logits = torch.where(present, self.state_type(s) + qmax_safe,
                               torch.full((B, T), float("-inf"), device=s.device))
        log_p_type = F.log_softmax(t_logits, dim=-1)  # [B, T]
        scores = log_p_type[owner, atype] + log_p_within

        # Action-type-balanced entropy: H(type) + 0.25 * E_t[H(a|t) / ln(count_t)], invariant
        # to how many MoveUnit tiles exist so entropy never biases toward MoveUnit spam.
        # Exclude reversible/no-op action types (7=Demolish, 13=CancelResearch, 14=Trade, 19=Wait)
        # from the type-entropy bonus so PPO never pays the policy to loop them.
        p_type = torch.where(present, log_p_type.exp(), torch.zeros_like(log_p_type))
        prod = torch.ones(T, device=s.device, dtype=p_type.dtype)
        for noop_t in (7, 13, 14, 19):
            if noop_t < T:
                prod[noop_t] = 0.0
        p_prod = p_type * prod[None, :]
        h_type = -(p_prod * torch.where(present, log_p_type, torch.zeros_like(log_p_type))).sum(-1)
        p_w = log_p_within.exp()
        h_w = torch.zeros(BT, device=s.device).scatter_add_(0, group, -(p_w * log_p_within))
        cnt = torch.zeros(BT, device=s.device).scatter_add_(0, group, torch.ones_like(log_p_within))
        norm_hw = torch.where(cnt > 1.5, h_w / torch.log(cnt.clamp(min=2.0)), torch.zeros_like(h_w)).view(B, T)
        self._balanced_ent = h_type + 0.25 * (p_prod * norm_hw).sum(-1)

        # Strategic item-level entropy for Build (5), Train (9), Research (12):
        # aggregates P(action | type) across tiles per distinct item, so entropy directly
        # explores distinct buildings/units/techs without randomizing Move/Attack or biasing
        # toward whichever building has the most legal placement tiles.
        I = self.spec["action_items"]
        ie_sum = torch.zeros(B, device=s.device, dtype=p_w.dtype)
        ie_cnt = torch.zeros(B, device=s.device, dtype=p_w.dtype)
        ie_by_type: dict[int, tuple[torch.Tensor, torch.Tensor]] = {}
        for st in (5, 9, 12):
            if st >= T:
                continue
            m_st = atype == st
            if m_st.any():
                idx_st = owner[m_st] * I + item[m_st]
                p_it = torch.zeros(B * I, device=s.device, dtype=p_w.dtype)
                p_it.scatter_add_(0, idx_st, p_w[m_st])
                p_it = p_it.view(B, I)
                has_it = torch.zeros(B * I, device=s.device, dtype=torch.bool)
                has_it.scatter_(0, idx_st, torch.ones_like(idx_st, dtype=torch.bool))
                n_it = has_it.view(B, I).sum(-1).float()
                valid = n_it > 1.5
                h_it = torch.where(
                    p_it > 1e-30, -p_it * torch.log(p_it.clamp(min=1e-30)), torch.zeros_like(p_it)
                ).sum(-1)
                norm_it = torch.where(valid, h_it / torch.log(n_it.clamp(min=2.0)), torch.zeros_like(h_it))
                ie_sum = ie_sum + norm_it
                ie_cnt = ie_cnt + valid.float()
                ie_by_type[st] = (norm_it.detach(), valid)
            else:
                z_b = torch.zeros(B, device=s.device, dtype=p_w.dtype)
                ie_by_type[st] = (z_b, torch.zeros(B, device=s.device, dtype=torch.bool))
        self._item_ent_mask = ie_cnt > 0.5
        self._item_ent = torch.where(self._item_ent_mask, ie_sum / ie_cnt.clamp(min=1.0), torch.zeros_like(ie_sum))
        self._item_ent_by_type = ie_by_type

        logits = torch.full((B, batch["max_actions"]), float("-inf"), device=s.device)
        logits[owner, slot] = scores
        return logits

    def forward(self, batch: dict[str, torch.Tensor]):
        """Returns (logits [B, A] float32 with -inf past each observation's actions, value [B])."""
        h, s, kinds, B, H, W = self.trunk(batch)
        value = self.value(s).squeeze(-1).float()
        return self._score(batch, h.float(), s.float(), kinds.float(), B, H, W), value

    def state_value(self, batch: dict[str, torch.Tensor]) -> torch.Tensor:
        return self.value(self.trunk(batch)[1]).squeeze(-1).float()


class CausalMemoryBlock(nn.Module):
    """Pre-Norm causal Transformer block for turn-level episodic memory (ROCm MATH SDPA safe)."""

    def __init__(self, d: int = 256, heads: int = 4, ff: int = 512):
        super().__init__()
        self.heads = heads
        self.d_head = d // heads
        self.norm1 = nn.LayerNorm(d)
        self.qkv = nn.Linear(d, 3 * d)
        self.proj = nn.Linear(d, d)
        self.norm2 = nn.LayerNorm(d)
        self.ff = nn.Sequential(nn.Linear(d, ff), nn.GELU(), nn.Linear(ff, d))

    def forward(self, x: torch.Tensor, allow: torch.Tensor) -> torch.Tensor:
        # x: [B, S, D], allow: [B, 1, S, S] bool (True = attend)
        B, S, D = x.shape
        u = self.norm1(x)
        qkv = self.qkv(u).view(B, S, 3, self.heads, self.d_head)
        q, k, v = qkv[:, :, 0].transpose(1, 2), qkv[:, :, 1].transpose(1, 2), qkv[:, :, 2].transpose(1, 2)
        with torch.nn.attention.sdpa_kernel(torch.nn.attention.SDPBackend.MATH):
            attn = F.scaled_dot_product_attention(q, k, v, attn_mask=allow)
        attn = attn.transpose(1, 2).reshape(B, S, D)
        x = x + self.proj(attn)
        x = x + self.ff(self.norm2(x))
        return x


class PolicyV4(nn.Module):
    """Wider multi-scale U-Net pyramid + global spatial Transformer + 2-layer Turn-Level Causal
    Memory Transformer + hierarchical action-type pointer head (~4.08M params, scratch7).

    - Spatial CNN pyramid (`channels=96`) + quarter-res spatial Transformer (`d=192, 3L, 6H`)
      + state/action heads (`hidden=384, action_hidden=192`).
    - Turn-Level Memory (`2L, 4H, d=256, M=32` turns): every decision attends causally over
      the last `M=32` fog-honest turn summaries (`batch["mem_hist"]`, `batch["mem_len"]`) and
      fuses the readout residually into `state`.
    - Supports actively training its own fog-honest `value` head alongside a separate omniscient
      critic (`--critic-full --critic-replay 4`) for calibrated Fog-On K=8 search.
    """

    def __init__(
        self,
        spec: dict[str, Any],
        channels: int = 96,
        enc0_blocks: int = 1,
        d_coarse: int = 192,
        coarse_layers: int = 3,
        heads: int = 6,
        hidden: int = 384,
        action_hidden: int = 192,
        mem_dim: int = 256,
        mem_layers: int = 2,
        mem_heads: int = 4,
        mem_len: int = 32,
        mem_in_dim: int = 256,
    ):
        super().__init__()
        self.spec = spec
        self.hparams = dict(
            arch="v4",
            channels=channels,
            enc0_blocks=enc0_blocks,
            d_coarse=d_coarse,
            coarse_layers=coarse_layers,
            heads=heads,
            hidden=hidden,
            action_hidden=action_hidden,
            mem_dim=mem_dim,
            mem_layers=mem_layers,
            mem_heads=mem_heads,
            mem_len=mem_len,
            mem_in_dim=mem_in_dim,
        )
        self.mem_dim = mem_dim
        self.mem_len = mem_len
        self.mem_in_dim = mem_in_dim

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
        g = spec["globals"]
        self.glob = nn.Sequential(nn.Linear(g, hidden), nn.SiLU(), nn.Linear(hidden, hidden), nn.SiLU())
        self.glob_bias = nn.Linear(hidden, c)

        # Pyramid encoder: 1× -> 1/2× -> 1/4×
        self.enc0 = nn.ModuleList(PyramidBlock(c) for _ in range(enc0_blocks))
        self.down1 = nn.Conv2d(c, c, 3, stride=2, padding=1)
        self.enc1 = PyramidBlock(c)
        self.down2 = nn.Conv2d(c, c, 3, stride=2, padding=1)

        # Quarter-res global spatial Transformer
        self.to_coarse = nn.Linear(c, d_coarse)
        self.glob_token = nn.Linear(hidden, d_coarse)
        self.pos_proj = nn.Linear(16, d_coarse)
        layer = nn.TransformerEncoderLayer(
            d_coarse, heads, 2 * d_coarse, dropout=0.0, activation="gelu",
            batch_first=True, norm_first=True,
        )
        self.coarse_tf = nn.TransformerEncoder(
            layer, coarse_layers, norm=nn.LayerNorm(d_coarse), enable_nested_tensor=False,
        )
        self.from_coarse = nn.Linear(d_coarse, c)

        # Pyramid decoder: 1/4× -> 1/2× -> 1×
        self.dec1 = PyramidBlock(c)
        self.dec0 = PyramidBlock(c)
        self.final_norm = TileRMSNorm(c)

        # Base state + Turn-Level Causal Memory Transformer
        self.state = nn.Sequential(nn.Linear(3 * c + d_coarse + hidden, hidden), nn.SiLU())
        self.mem_in = nn.Sequential(nn.Linear(mem_in_dim, mem_dim), nn.LayerNorm(mem_dim))
        self.mem_cur = nn.Sequential(nn.Linear(hidden, mem_dim), nn.LayerNorm(mem_dim))
        self.mem_pos = nn.Parameter(torch.randn(mem_len + 1, mem_dim) * 0.02)
        self.mem_blocks = nn.ModuleList(
            CausalMemoryBlock(mem_dim, mem_heads, 2 * mem_dim) for _ in range(mem_layers)
        )
        self.mem_norm = nn.LayerNorm(mem_dim)
        self.mem_fuse = nn.Linear(mem_dim, hidden)
        nn.init.normal_(self.mem_fuse.weight, std=0.02)
        nn.init.zeros_(self.mem_fuse.bias)
        self.register_buffer(
            "_mem_causal",
            torch.tril(torch.ones(mem_len + 1, mem_len + 1, dtype=torch.bool)),
            persistent=False,
        )
        self.register_buffer(
            "_mem_eye",
            torch.eye(mem_len + 1, dtype=torch.bool).unsqueeze(0),
            persistent=False,
        )

        # Fog-honest value head
        self.value = nn.Sequential(nn.Linear(hidden, hidden), nn.SiLU(), nn.Linear(hidden, 1))

        # Hierarchical action scorer with bilinear actor-target gating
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

    def _attend_memory(self, s_base: torch.Tensor, batch: dict[str, torch.Tensor]) -> torch.Tensor:
        B = s_base.shape[0]
        dev = s_base.device
        M = self.mem_len
        mem_hist = batch.get("mem_hist")
        mem_len = batch.get("mem_len")
        if mem_hist is None or mem_len is None:
            hist_tok = torch.zeros(B, M, self.mem_dim, device=dev, dtype=s_base.dtype)
            hist_valid = torch.zeros(B, M, device=dev, dtype=torch.bool)
        else:
            mh = mem_hist.to(device=dev, dtype=s_base.dtype)
            if mh.shape[1] != M:
                if mh.shape[1] > M:
                    mh = mh[:, -M:, :]
                else:
                    pad = torch.zeros(B, M - mh.shape[1], mh.shape[2], device=dev, dtype=s_base.dtype)
                    mh = torch.cat([pad, mh], dim=1)
            hist_tok = self.mem_in(mh)
            ml = mem_len.to(device=dev).long().clamp(0, M)
            idx = torch.arange(M, device=dev)[None, :]
            hist_valid = idx >= (M - ml[:, None])
        cur_tok = self.mem_cur(s_base).unsqueeze(1)  # [B, 1, mem_dim]
        tok = torch.cat([hist_tok, cur_tok], dim=1) + self.mem_pos.to(s_base.dtype).unsqueeze(0)
        valid = torch.cat([hist_valid, torch.ones(B, 1, device=dev, dtype=torch.bool)], dim=1)  # [B, M+1]
        allow = (self._mem_causal.unsqueeze(0) & valid.unsqueeze(1)) | ((~valid).unsqueeze(2) & self._mem_eye)
        allow_4d = allow.unsqueeze(1)  # [B, 1, S, S]
        for blk in self.mem_blocks:
            tok = blk(tok, allow_4d)
        readout = self.mem_norm(tok[:, -1])
        return s_base + self.mem_fuse(readout).to(s_base.dtype)

    def trunk(self, batch: dict[str, torch.Tensor]):
        cat, num = batch["cat"].long(), batch["num"].float() / 255.0
        B, _, H, W = num.shape
        dev = num.device
        mask0 = num[:, :1]  # on_map
        area0 = mask0.sum((1, 2, 3)).clamp(min=1.0)
        hw = batch["hw"].float()
        ys = (torch.arange(H, device=dev).float() + 0.5)[None, :, None] / hw[:, 0, None, None]
        xs = (torch.arange(W, device=dev).float() + 0.5)[None, None, :] / hw[:, 1, None, None]
        kinds = self.kind_vectors()
        x = torch.cat([
            self.terrain(cat[:, 0]), F.embedding(cat[:, 1], kinds), self.building_kind(cat[:, 2]),
            self.map_object(cat[:, 3]), num.permute(0, 2, 3, 1),
            ys.expand(B, H, W)[..., None], xs.expand(B, H, W)[..., None],
        ], dim=-1)
        g = self.glob(symlog(batch["globals"]))
        x0 = (self.tile(x) + self.glob_bias(g)[:, None, None, :]).permute(0, 3, 1, 2) * mask0
        for blk in self.enc0:
            x0 = blk(x0, mask0)

        mask1 = F.max_pool2d(mask0, 2, ceil_mode=True)
        x1 = self.enc1(self.down1(x0) * mask1, mask1)

        mask2 = F.max_pool2d(mask1, 2, ceil_mode=True)
        x2 = self.down2(x1) * mask2
        _, C, H2, W2 = x2.shape
        yi = torch.arange(H2, device=dev).float()[None, :, None].expand(B, H2, W2)
        xi = torch.arange(W2, device=dev).float()[None, None, :].expand(B, H2, W2)
        freqs = (2 ** torch.arange(4, device=dev).float()) * (2 * math.pi / 16.0)
        ang = torch.cat([yi[..., None] * freqs, xi[..., None] * freqs], dim=-1)
        pos = torch.cat([torch.sin(ang), torch.cos(ang)], dim=-1).reshape(B, H2 * W2, 16)

        tok = self.to_coarse(x2.permute(0, 2, 3, 1).reshape(B, H2 * W2, C)) + self.pos_proj(pos)
        gtok = self.glob_token(g)[:, None, :].to(tok.dtype)
        tokens = torch.cat([gtok, tok], dim=1)
        valid = torch.cat([torch.ones(B, 1, dtype=torch.bool, device=dev), mask2.flatten(1) > 0], dim=1)
        with torch.nn.attention.sdpa_kernel(torch.nn.attention.SDPBackend.MATH):
            y = self.coarse_tf(tokens, src_key_padding_mask=~valid)
        y_glob = y[:, 0]
        y_map = self.from_coarse(y[:, 1:]).transpose(1, 2).reshape(B, C, H2, W2) * mask2

        u1 = F.interpolate(y_map, size=x1.shape[-2:], mode="bilinear", align_corners=False)
        d1 = self.dec1((x1 + u1) * mask1, mask1)
        u0 = F.interpolate(d1, size=(H, W), mode="bilinear", align_corners=False)
        d0 = self.dec0((x0 + u0) * mask0, mask0)
        h = F.silu(self.final_norm(d0, mask0))

        pooled = masked_pool(h, mask0, area0).to(g.dtype)
        s_base = self.state(torch.cat([pooled, y_glob.to(g.dtype), g], dim=1))
        s = self._attend_memory(s_base, batch)
        return h, s, kinds, B, H, W

    def forward(self, batch: dict[str, torch.Tensor]):
        """Returns (logits [B, A] float32 with -inf past each observation's actions, value [B])."""
        h, s, kinds, B, H, W = self.trunk(batch)
        value = self.value(s).squeeze(-1).float()
        return self._score(batch, h.float(), s.float(), kinds.float(), B, H, W), value

    def state_value(self, batch: dict[str, torch.Tensor]) -> torch.Tensor:
        return self.value(self.trunk(batch)[1]).squeeze(-1).float()


def collate(obs: list[dict[str, Any]], device) -> dict[str, torch.Tensor]:
    """Stacks observation dicts into a batch; the actions of all observations go in one list.
    Boards of different sizes (version 2) are padded to the largest, with zeros (off the map)."""
    counts = [o["action_ints"].shape[0] for o in obs]
    owner = np.repeat(np.arange(len(obs)), counts)
    slot = np.concatenate([np.arange(c) for c in counts])
    t = lambda x: torch.from_numpy(np.ascontiguousarray(x)).to(device, non_blocking=True)
    hw = np.array([o["cat"].shape[1:] for o in obs], np.int64)
    H, W = hw.max(0)
    if (hw == (H, W)).all():
        cat, num = np.stack([o["cat"] for o in obs]), np.stack([o["num"] for o in obs])
    else:
        cat = np.zeros((len(obs), obs[0]["cat"].shape[0], H, W), np.uint8)
        num = np.zeros((len(obs), obs[0]["num"].shape[0], H, W), np.uint8)
        for k, o in enumerate(obs):
            h, w = o["cat"].shape[1:]
            cat[k, :, :h, :w] = o["cat"]
            num[k, :, :h, :w] = o["num"]
    out = {
        "cat": t(cat),
        "num": t(num),
        "hw": t(hw),
        "globals": t(np.stack([o["globals"] for o in obs])),
        "action_ints": t(np.concatenate([o["action_ints"] for o in obs])),
        "action_floats": t(np.concatenate([o["action_floats"] for o in obs])),
        "action_owner": t(owner),
        "action_slot": t(slot),
        "max_actions": max(counts),
    }
    if any("mem_hist" in o for o in obs):
        ref = next(o["mem_hist"] for o in obs if "mem_hist" in o)
        m_shape = ref.shape
        mh = np.zeros((len(obs), *m_shape), dtype=np.float16)
        ml = np.zeros(len(obs), dtype=np.int64)
        for k, o in enumerate(obs):
            if "mem_hist" in o:
                mh[k] = o["mem_hist"]
                ml[k] = int(o.get("mem_len", 0))
        out["mem_hist"] = t(mh)
        out["mem_len"] = t(ml)
    return out


def collate_state(obs: list[dict[str, Any]], device) -> dict[str, torch.Tensor]:
    """Like `collate`, but omits action tensors (for `state_value` / critic replay)."""
    t = lambda x: torch.from_numpy(np.ascontiguousarray(x)).to(device, non_blocking=True)
    hw = np.array([o["cat"].shape[1:] for o in obs], np.int64)
    H, W = hw.max(0)
    if (hw == (H, W)).all():
        cat, num = np.stack([o["cat"] for o in obs]), np.stack([o["num"] for o in obs])
    else:
        cat = np.zeros((len(obs), obs[0]["cat"].shape[0], H, W), np.uint8)
        num = np.zeros((len(obs), obs[0]["num"].shape[0], H, W), np.uint8)
        for k, o in enumerate(obs):
            h, w = o["cat"].shape[1:]
            cat[k, :, :h, :w] = o["cat"]
            num[k, :, :h, :w] = o["num"]
    out = {
        "cat": t(cat),
        "num": t(num),
        "hw": t(hw),
        "globals": t(np.stack([o["globals"] for o in obs])),
    }
    if any("mem_hist" in o for o in obs):
        ref = next(o["mem_hist"] for o in obs if "mem_hist" in o)
        m_shape = ref.shape
        mh = np.zeros((len(obs), *m_shape), dtype=np.float16)
        ml = np.zeros(len(obs), dtype=np.int64)
        for k, o in enumerate(obs):
            if "mem_hist" in o:
                mh[k] = o["mem_hist"]
                ml[k] = int(o.get("mem_len", 0))
        out["mem_hist"] = t(mh)
        out["mem_len"] = t(ml)
    return out


def build(spec: dict[str, Any], **hparams) -> nn.Module:
    """The network for `spec`'s observation version: `PolicyV2` for version 2, else `Policy`;
    `arch="et"` the entity transformer `PolicyET`; `arch="v3"` the pyramid transformer `PolicyV3`;
    `arch="v4"` the wider + turn-memory pyramid transformer `PolicyV4`;
    `arch="v5"` the lean residual CNN + hierarchical head `PolicyV5`."""
    arch = hparams.pop("arch", "v2" if spec.get("version", 1) >= 2 else "v1")
    if arch == "v5":
        from .policy_v5 import PolicyV5
        return PolicyV5(spec, **hparams)
    if arch == "v4":
        return PolicyV4(spec, **hparams)
    if arch == "v3":
        return PolicyV3(spec, **hparams)
    if arch == "et":
        return PolicyET(spec, **hparams)
    if arch == "v2":
        return PolicyV2(spec, **hparams)
    return Policy(spec, **hparams)


def save(path: str, model: nn.Module, extra: dict[str, Any] | None = None):
    torch.save({**(extra or {}), "spec": model.spec, "hparams": model.hparams, "state": model.state_dict()}, path)


def load(path: str, device="cpu") -> tuple[nn.Module, dict[str, Any]]:
    ckpt = torch.load(path, map_location=device, weights_only=False)
    model = build(ckpt["spec"], **ckpt["hparams"]).to(device)
    model.load_state_dict(ckpt["state"])
    return model, ckpt


# The optional global features, in the order they are appended (aok-rl/src/encode.rs).
EXTRAS = ("score_globals", "mode_globals", "option_globals")


def fit_to_spec(model: Policy, spec: dict[str, Any]) -> Policy:
    """Fits a checkpoint to an environment with more optional global features or another grid
    size. New globals (appended last) get zero weights, so the network plays exactly as before
    until it learns to use them. The CNN works on any grid, so a new size needs no new weights."""
    old_flags = [bool(model.spec.get(k)) for k in EXTRAS]
    new_flags = [bool(spec.get(k)) for k in EXTRAS]
    old, new = model.spec["globals"], spec["globals"]
    # The old features must be a prefix of the new ones: every extra the network has, the
    # environment has, and none it lacks comes before one it has.
    keeps = all(n or not o for o, n in zip(old_flags, new_flags))
    prefix = all(o or not any(old_flags[k + 1:]) for k, o in enumerate(old_flags))
    if not (keeps and prefix and old <= new):
        raise ValueError(f"cannot fit a network with {dict(zip(EXTRAS, old_flags))} to "
                         f"{dict(zip(EXTRAS, new_flags))}")
    if new > old:
        lin = model.glob[0]
        wide = nn.Linear(new, lin.out_features).to(lin.weight.device)
        with torch.no_grad():
            wide.weight.zero_()
            wide.weight[:, :old] = lin.weight
            wide.bias.copy_(lin.bias)
        model.glob[0] = wide
    model.size = spec["size"]
    model.spec = {**model.spec, "globals": new, "size": spec["size"],
                  **{k: f for k, f in zip(EXTRAS, new_flags)}}
    return model


def pick_device(name: str | None = None) -> torch.device:
    if name:
        return torch.device(name)
    if torch.cuda.is_available():
        return torch.device("cuda")
    if getattr(torch.backends, "mps", None) and torch.backends.mps.is_available():
        return torch.device("mps")
    return torch.device("cpu")


def autocast(device) -> torch.autocast:
    """fp16 autocast on a GPU (3× faster convolutions on ROCm; bf16 crashes there,
    aok-rl/NETWORK.md "Hardware"); a no-op elsewhere."""
    return torch.autocast(device_type="cuda", dtype=torch.float16,
                          enabled=torch.device(device).type == "cuda")


@torch.no_grad()
def act(model: nn.Module, obs: list[dict[str, Any]], device, greedy: bool = False,
        item_prior_floor: float = 0.0):
    """Samples (or takes the best) action for each observation; returns actions, log-probs,
    values (numpy). When `item_prior_floor > 0` and not greedy, mixes that fraction of uniform
    probability over distinct legal items *within* Build(5), Train(9), and Research(12) while
    preserving P(type) exactly so no building/unit/tech prior collapses to 0 during rollouts."""
    batch = collate(obs, device)
    with autocast(device):
        logits, value = model(batch)
    logits, value = logits.float(), value.float()
    # A row whose fp16 trunk overflowed (NaN scores; scratch1 u2690, a no-norm trunk whose
    # activations reached 65,504) is recomputed in float32.
    bad = (torch.isnan(logits).any(-1) | ~torch.isfinite(value)).nonzero().flatten().tolist()
    if bad:
        l32, v32 = model(collate([obs[j] for j in bad], device))
        logits[bad] = float("-inf")
        logits[bad, :l32.shape[1]], value[bad] = l32.float(), v32.float()
        act.fp32_rows = getattr(act, "fp32_rows", 0) + len(bad)
    dist = torch.distributions.Categorical(logits=logits)
    if item_prior_floor > 0.0 and not greedy:
        probs = torch.softmax(logits, dim=-1)
        ai = batch["action_ints"].long()
        owner, slot = batch["action_owner"], batch["action_slot"]
        atype, item = ai[:, 0], ai[:, 1]
        B = probs.shape[0]
        I = model.spec["action_items"]
        p_flat = probs[owner, slot]
        q_flat = p_flat.clone()
        for t in (5, 9, 12):  # BuildBuilding, TrainUnit, StartResearch
            m = atype == t
            if not m.any():
                continue
            ow, it, pf = owner[m], item[m], p_flat[m]
            p_type = torch.zeros(B, device=logits.device).scatter_add_(0, ow, pf)
            key = ow * I + it
            cnt_item = torch.zeros(B * I, device=logits.device).scatter_add_(0, key, torch.ones_like(pf))
            p_item = torch.zeros(B * I, device=logits.device).scatter_add_(0, key, pf)
            n_items = (cnt_item.view(B, I) > 0).sum(dim=-1).float()
            p_it_val = p_item[key]
            c_it_val = cnt_item[key].clamp(min=1.0)
            within = torch.where(p_it_val > 1e-12, pf / p_it_val.clamp(min=1e-12), 1.0 / c_it_val)
            u_act = (p_type[ow] / n_items[ow].clamp(min=1.0)) * within
            has_multi = n_items[ow] > 1.5
            q_flat[m] = torch.where(has_multi, (1.0 - item_prior_floor) * pf + item_prior_floor * u_act, pf)
        q_probs = torch.zeros_like(probs)
        q_probs[owner, slot] = q_flat.clamp(min=0.0)
        q_probs = q_probs / q_probs.sum(dim=-1, keepdim=True).clamp(min=1e-12)
        action = torch.multinomial(q_probs, 1).squeeze(-1)
    else:
        action = logits.argmax(-1) if greedy else dist.sample()
    return (action.cpu().numpy(), dist.log_prob(action).cpu().numpy(), value.cpu().numpy())
