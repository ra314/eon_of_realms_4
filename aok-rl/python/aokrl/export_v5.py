"""Export a trained PolicyV5 checkpoint to:
  1. `.v5bin` — compact fp16/fp32 binary for zero-dependency pure-Rust inference (Desktop)
  2. `.onnx`  — scatter-free opset-17 ONNX graph for `onnxruntime-web` WebGPU (Browser)

Both formats pre-fold static embeddings (`kinds`, `cat` embedding -> tile.0 slice, and
`item_embed + item_unit(kinds)`) so runtime inference is leaner and uses zero scatter ops.

Usage:
  .venv/bin/python -m aokrl.export_v5 \\
      --ckpt runs/polytopia-v5-arch/train/policy-01800.pt \\
      --v5bin Assets/rl_models/archipelago_v5.v5bin \\
      --onnx Assets/rl_models/archipelago_v5.onnx \\
      --verify
"""

from __future__ import annotations

import argparse
import json
import struct
from pathlib import Path
from typing import Any

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

from . import model as M


def extract_folded_weights(net) -> tuple[dict[str, Any], dict[str, torch.Tensor]]:
    """Extract canonical, pre-folded float32 weights from a PolicyV5 network."""
    net.eval()
    spec = net.spec
    hp = net.hparams
    assert hp.get("arch") == "v5", f"expected PolicyV5, got arch={hp.get('arch')}"

    with torch.no_grad():
        # 1. Pre-fold tile categorical embeddings directly through tile[0].weight[:, :36]
        kinds = net.kind_vectors().float().cpu()  # [71, 16]
        lin0 = net.tile[0]
        w0 = lin0.weight.float().cpu()  # [2c, in_ch]
        b0 = lin0.bias.float().cpu()    # [2c]
        tabs = [
            net.terrain.weight.float().cpu(),
            kinds,
            net.building_kind.weight.float().cpu(),
            net.map_object.weight.float().cpu(),
        ]
        parts, col = [], 0
        for tb in tabs:
            parts.append(tb @ w0[:, col:col + tb.shape[1]].t())
            col += tb.shape[1]
        folded_cat = torch.cat(parts, dim=0).contiguous()  # [sum_vocabs, 2c]
        n_num = len(spec["num_planes"])
        w_num = w0[:, col:col + n_num].contiguous()        # [2c, n_num]
        w_y = w0[:, col + n_num].contiguous()              # [2c]
        w_x = w0[:, col + n_num + 1].contiguous()          # [2c]

        # 2. Pre-fold item_embed + item_unit(kinds) for unit items
        folded_item = net.item_embed.weight.float().cpu().clone()  # [action_items, h]
        first = int(spec["unit_items"])
        n_u = kinds.shape[0] - 1
        unit_proj_all = net.item_unit(kinds[1:].to(net.item_unit.weight.device)).float().cpu()  # [n_u, h]
        end = min(first + n_u, folded_item.shape[0])
        folded_item[first:end] += unit_proj_all[:end - first]

        # 3. Collect all remaining weights in canonical names
        tensors: dict[str, torch.Tensor] = {
            "folded_cat": folded_cat,
            "tile0_w_num": w_num,
            "tile0_w_y": w_y,
            "tile0_w_x": w_x,
            "tile0_b": b0,
            "tile2_w": net.tile[2].weight.float().cpu(),
            "tile2_b": net.tile[2].bias.float().cpu(),
            "glob0_w": net.glob[0].weight.float().cpu(),
            "glob0_b": net.glob[0].bias.float().cpu(),
            "glob2_w": net.glob[2].weight.float().cpu(),
            "glob2_b": net.glob[2].bias.float().cpu(),
            "glob_bias_w": net.glob_bias.weight.float().cpu(),
            "glob_bias_b": net.glob_bias.bias.float().cpu(),
            "final_norm_w": net.final_norm.weight.float().cpu(),
            "state0_w": net.state[0].weight.float().cpu(),
            "state0_b": net.state[0].bias.float().cpu(),
            "value0_w": net.value[0].weight.float().cpu(),
            "value0_b": net.value[0].bias.float().cpu(),
            "value2_w": net.value[2].weight.float().cpu(),
            "value2_b": net.value[2].bias.float().cpu(),
            "actor_tile_w": net.actor_tile.weight.float().cpu(),
            "actor_tile_b": net.actor_tile.bias.float().cpu(),
            "target_tile_w": net.target_tile.weight.float().cpu(),
            "target_tile_b": net.target_tile.bias.float().cpu(),
            "pair_proj_w": net.pair_proj.weight.float().cpu(),
            "pair_proj_b": net.pair_proj.bias.float().cpu(),
            "no_actor": net.no_actor.float().cpu(),
            "no_target": net.no_target.float().cpu(),
            "type_embed_w": net.type_embed.weight.float().cpu(),
            "folded_item_w": folded_item,
            "action_floats_w": net.action_floats.weight.float().cpu(),
            "action_floats_b": net.action_floats.bias.float().cpu(),
            "action_state_w": net.action_state.weight.float().cpu(),
            "action_state_b": net.action_state.bias.float().cpu(),
            "act1_w": net.act[1].weight.float().cpu(),
            "act1_b": net.act[1].bias.float().cpu(),
            "act3_w": net.act[3].weight.float().cpu(),
            "act3_b": net.act[3].bias.float().cpu(),
            "state_type_w": net.state_type.weight.float().cpu(),
            "state_type_b": net.state_type.bias.float().cpu(),
        }
        gpool_blocks = []
        for k, blk in enumerate(net.blocks):
            tensors[f"b{k}_na_w"] = blk.na.weight.float().cpu()
            tensors[f"b{k}_a_w"] = blk.a.weight.float().cpu()
            tensors[f"b{k}_a_b"] = blk.a.bias.float().cpu()
            tensors[f"b{k}_nb_w"] = blk.nb.weight.float().cpu()
            tensors[f"b{k}_b_w"] = blk.b.weight.float().cpu()
            tensors[f"b{k}_b_b"] = blk.b.bias.float().cpu()
            if blk.gp is not None:
                gpool_blocks.append(k)
                tensors[f"b{k}_gp_w"] = blk.gp.weight.float().cpu()
                tensors[f"b{k}_gp_b"] = blk.gp.bias.float().cpu()

    meta = {
        "channels": int(hp["channels"]),
        "blocks": int(hp["blocks"]),
        "hidden": int(hp["hidden"]),
        "action_hidden": int(hp["action_hidden"]),
        "gpool_blocks": gpool_blocks,
        "cat_vocabs": [int(v) for _, v in spec["cat_planes"]],
        "num_planes": int(len(spec["num_planes"])),
        "globals": int(spec["globals"]),
        "action_types": int(spec["action_types"]),
        "action_items": int(spec["action_items"]),
        "action_ints": int(spec["action_ints"]),
        "action_floats": int(spec["action_floats"]),
        "score_globals": bool(spec.get("score_globals", True)),
        "mode_globals": bool(spec.get("mode_globals", True)),
        "option_globals": bool(spec.get("option_globals", True)),
    }
    return meta, tensors


def write_v5bin(path: Path, meta: dict[str, Any], tensors: dict[str, torch.Tensor], fp16_weights: bool = True) -> None:
    """Write `.v5bin`: magic (8B) + version (u32) + header_len (u32) + JSON header + raw data."""
    payload = bytearray()
    t_entries = []
    for name, t in tensors.items():
        arr = t.detach().contiguous().numpy()
        # Quantize >=2D weight matrices to fp16; keep 1D biases/norms in exact fp32.
        use_f16 = fp16_weights and arr.ndim >= 2
        raw = arr.astype(np.float16).tobytes() if use_f16 else arr.astype(np.float32).tobytes()
        t_entries.append({
            "name": name,
            "shape": list(arr.shape),
            "dtype": "f16" if use_f16 else "f32",
            "offset": len(payload),
            "nbytes": len(raw),
        })
        payload.extend(raw)

    header = {**meta, "tensors": t_entries}
    hdr_bytes = json.dumps(header, separators=(",", ":")).encode("utf-8")
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("wb") as f:
        f.write(b"AOKV5BIN")
        f.write(struct.pack("<II", 1, len(hdr_bytes)))
        f.write(hdr_bytes)
        f.write(payload)


class PolicyV5OnnxWrapper(nn.Module):
    """Scatter-free padded-action wrapper around PolicyV5 for WebGPU ONNX export.

    Inputs:
      - cat:           [B, 4, H, W]     int32
      - num:           [B, 38, H, W]    float32 (0..255 raw byte values as float32)
      - globals:       [B, G]           float32
      - action_ints:   [B, A, 6]        int32   (padded with 0 past each obs's actions)
      - action_floats: [B, A, 12]       float32 (padded with 0)
      - action_mask:   [B, A]           float32 (1.0 for real actions, 0.0 for padding)

    Outputs:
      - logits: [B, A] float32 (-1e9 on padded slots)
      - value:  [B]    float32
    """

    def __init__(self, meta: dict[str, Any], tensors: dict[str, torch.Tensor]):
        super().__init__()
        self.c = meta["channels"]
        self.n_blocks = meta["blocks"]
        self.gpool_blocks = set(meta["gpool_blocks"])
        self.n_types = meta["action_types"]
        vocabs = meta["cat_vocabs"]
        offs = np.cumsum([0] + vocabs[:-1]).astype(np.int64)
        self.register_buffer("cat_offs", torch.tensor(offs, dtype=torch.int64).view(1, 4, 1, 1))
        self.register_buffer("type_ids", torch.arange(self.n_types, dtype=torch.int64).view(1, 1, self.n_types))

        for name, t in tensors.items():
            self.register_buffer(name, t.detach().clone())

    def _rms_norm(self, x: torch.Tensor, w: torch.Tensor, mask: torch.Tensor) -> torch.Tensor:
        rms = torch.rsqrt((x * x).mean(dim=1, keepdim=True) + 1e-6)
        return (x * rms * w.view(1, -1, 1, 1)) * mask

    def _masked_pool(self, h: torch.Tensor, mask: torch.Tensor, area: torch.Tensor) -> torch.Tensor:
        mean = (h * mask).sum(dim=(2, 3)) / area.unsqueeze(1)
        scaled = mean * ((torch.sqrt(area) - 30.0) / 10.0).unsqueeze(1)
        neg_big = torch.full_like(h, -1e9)
        mx = torch.where(mask > 0.5, h, neg_big).amax(dim=(2, 3))
        return torch.cat([mean, scaled, mx], dim=1)

    def forward(
        self,
        cat: torch.Tensor,
        num: torch.Tensor,
        globals_in: torch.Tensor,
        action_ints: torch.Tensor,
        action_floats: torch.Tensor,
        action_mask: torch.Tensor,
    ) -> tuple[torch.Tensor, torch.Tensor]:
        B = num.shape[0]
        H = num.shape[2]
        W = num.shape[3]
        HW = H * W
        mask = num[:, :1, :, :] / 255.0  # [B, 1, H, W]
        area = torch.clamp(mask.sum(dim=(1, 2, 3)), min=1.0)  # [B]

        # Global MLP: symlog(globals)
        g = torch.sign(globals_in) * torch.log1p(torch.abs(globals_in))
        g = F.silu(F.linear(g, self.glob0_w, self.glob0_b))
        g = F.silu(F.linear(g, self.glob2_w, self.glob2_b))

        # Tile folded embedding + numeric planes + normalized (y, x) coordinates
        cat_idx = cat.to(torch.int64) + self.cat_offs  # [B, 4, H, W]
        e0 = F.embedding(cat_idx[:, 0], self.folded_cat)
        e1 = F.embedding(cat_idx[:, 1], self.folded_cat)
        e2 = F.embedding(cat_idx[:, 2], self.folded_cat)
        e3 = F.embedding(cat_idx[:, 3], self.folded_cat)
        num_f = (num / 255.0).permute(0, 2, 3, 1)  # [B, H, W, 38]
        y_num = F.linear(num_f, self.tile0_w_num)  # [B, H, W, 2c]

        h_f = torch.ones_like(num[0, 0, :, 0]).sum()
        w_f = torch.ones_like(num[0, 0, 0, :]).sum()
        ys = (torch.arange(H, device=num.device, dtype=torch.float32) + 0.5) / h_f
        xs = (torch.arange(W, device=num.device, dtype=torch.float32) + 0.5) / w_f
        # Note: in PolicyV5 training, all obs in a batch share (H, W) with hw = [H, W]
        y_coord = ys.view(1, H, 1, 1) * self.tile0_w_y.view(1, 1, 1, -1)
        x_coord = xs.view(1, 1, W, 1) * self.tile0_w_x.view(1, 1, 1, -1)

        y = F.silu(e0 + e1 + e2 + e3 + y_num + y_coord + x_coord + self.tile0_b.view(1, 1, 1, -1))
        gb = F.linear(g, self.glob_bias_w, self.glob_bias_b).view(B, 1, 1, -1)
        x = (F.linear(y, self.tile2_w, self.tile2_b) + gb).permute(0, 3, 1, 2) * mask

        # Residual CNN trunk
        for k in range(self.n_blocks):
            na_w = getattr(self, f"b{k}_na_w")
            a_w, a_b = getattr(self, f"b{k}_a_w"), getattr(self, f"b{k}_a_b")
            nb_w = getattr(self, f"b{k}_nb_w")
            b_w, b_b = getattr(self, f"b{k}_b_w"), getattr(self, f"b{k}_b_b")
            u = F.silu(self._rms_norm(x, na_w, mask))
            z = F.conv2d(u, a_w, a_b, padding=1)
            if k in self.gpool_blocks:
                gp_w, gp_b = getattr(self, f"b{k}_gp_w"), getattr(self, f"b{k}_gp_b")
                gp = F.linear(self._masked_pool(u, mask, area), gp_w, gp_b).unsqueeze(-1).unsqueeze(-1)
                z = z + gp
            x = (x + F.conv2d(F.silu(self._rms_norm(z, nb_w, mask)), b_w, b_b, padding=1)) * mask

        h = F.silu(self._rms_norm(x, self.final_norm_w, mask))  # [B, C, H, W]
        pooled = self._masked_pool(h, mask, area)
        s = F.silu(F.linear(torch.cat([pooled, g], dim=1), self.state0_w, self.state0_b))  # [B, hidden]
        v = F.linear(F.silu(F.linear(s, self.value0_w, self.value0_b)), self.value2_w, self.value2_b).squeeze(-1)

        # Action scorer (padded [B, A], scatter-free)
        A = action_ints.shape[1]
        h_flat = h.permute(0, 2, 3, 1).reshape(B * HW, self.c)  # [B*HW, C]
        batch_off = (torch.arange(B, device=num.device, dtype=torch.int64) * HW).view(B, 1)

        ai = action_ints.to(torch.int64)
        ax, ay = ai[:, :, 2], ai[:, :, 3]
        tx, ty = ai[:, :, 4], ai[:, :, 5]

        def gather_tile(x_c: torch.Tensor, y_c: torch.Tensor, w: torch.Tensor, b: torch.Tensor, missing: torch.Tensor):
            cx = torch.clamp(x_c, min=0)
            cy = torch.clamp(y_c, min=0)
            flat_idx = batch_off + torch.clamp(cy * W + cx, max=HW - 1)
            feats = F.embedding(flat_idx, h_flat)  # [B, A, C]
            proj = F.linear(feats, w, b)           # [B, A, H_a]
            has_pos = (x_c >= 0).unsqueeze(-1)
            return torch.where(has_pos, proj, missing.view(1, 1, -1))

        af = gather_tile(ax, ay, self.actor_tile_w, self.actor_tile_b, self.no_actor)
        tf = gather_tile(tx, ty, self.target_tile_w, self.target_tile_b, self.no_target)
        both = ((ax >= 0) & (tx >= 0)).to(torch.float32)  # [B, A]
        dx = (tx - ax).to(torch.float32) * both
        dy = (ty - ay).to(torch.float32) * both
        offset = torch.stack([dx / 16.0, dy / 16.0, (torch.abs(dx) + torch.abs(dy)) / 16.0], dim=-1)

        atype = torch.clamp(ai[:, :, 0], min=0, max=self.n_types - 1)  # [B, A]
        item = torch.clamp(ai[:, :, 1], min=0, max=self.folded_item_w.shape[0] - 1)  # [B, A]
        af_in = torch.cat([action_floats, offset], dim=-1)  # [B, A, 15]
        s_act = F.linear(s, self.action_state_w, self.action_state_b).unsqueeze(1)  # [B, 1, H_a]

        z_act = (
            af
            + tf
            + F.linear(af * tf, self.pair_proj_w, self.pair_proj_b) * both.unsqueeze(-1)
            + F.embedding(atype, self.type_embed_w)
            + F.embedding(item, self.folded_item_w)
            + F.linear(af_in, self.action_floats_w, self.action_floats_b)
            + s_act
        )
        out2 = F.linear(F.silu(F.linear(F.silu(z_act), self.act1_w, self.act1_b)), self.act3_w, self.act3_b)
        within_s = out2[:, :, 0]  # [B, A]
        type_q = out2[:, :, 1]    # [B, A]

        # Scatter-free grouped log-softmax & max over T=21 action types via [B, A, T] indicator
        valid = action_mask > 0.5  # [B, A]
        in_type = (atype.unsqueeze(-1) == self.type_ids) & valid.unsqueeze(-1)  # [B, A, T]
        present = in_type.any(dim=1)  # [B, T]
        neg_inf = torch.full((1,), -1e9, device=num.device, dtype=torch.float32)

        # Within-type log-sum-exp: [B, T]
        ws_mat = torch.where(in_type, within_s.unsqueeze(-1), neg_inf)
        gmax = ws_mat.amax(dim=1)  # [B, T]
        gmax_safe = torch.where(present, gmax, torch.zeros_like(gmax))
        ex = torch.where(in_type, torch.exp(within_s.unsqueeze(-1) - gmax_safe.unsqueeze(1)), torch.zeros_like(ws_mat))
        gsum = ex.sum(dim=1)  # [B, T]
        glse = gmax_safe + torch.log(torch.clamp(gsum, min=1e-30))  # [B, T]
        glse_per_a = torch.gather(glse, 1, atype)  # [B, A]
        log_p_within = within_s - glse_per_a

        # Type-level log-softmax: [B, T]
        tq_mat = torch.where(in_type, type_q.unsqueeze(-1), neg_inf)
        qmax = tq_mat.amax(dim=1)  # [B, T]
        qmax_safe = torch.where(present, qmax, torch.zeros_like(qmax))
        t_raw = F.linear(s, self.state_type_w, self.state_type_b) + qmax_safe
        t_logits = torch.where(present, t_raw, neg_inf)
        log_p_type = F.log_softmax(t_logits, dim=-1)  # [B, T]
        log_p_type_per_a = torch.gather(log_p_type, 1, atype)  # [B, A]

        logits = torch.where(valid, log_p_type_per_a + log_p_within, neg_inf)
        return logits, v


def export_onnx(path: Path, meta: dict[str, Any], tensors: dict[str, torch.Tensor], fp16: bool = True) -> None:
    """Export scatter-free PolicyV5OnnxWrapper to ONNX opset 17 (optionally fp16-quantized weights)."""
    import onnx
    from onnx import TensorProto, numpy_helper

    wrapper = PolicyV5OnnxWrapper(meta, tensors).eval()
    B, H, W, A = 2, 18, 18, 16
    dummy = (
        torch.zeros(B, 4, H, W, dtype=torch.int32),
        torch.full((B, meta["num_planes"], H, W), 255.0, dtype=torch.float32),
        torch.zeros(B, meta["globals"], dtype=torch.float32),
        torch.zeros(B, A, meta["action_ints"], dtype=torch.int32),
        torch.zeros(B, A, meta["action_floats"], dtype=torch.float32),
        torch.ones(B, A, dtype=torch.float32),
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".fp32.onnx") if fp16 else path
    torch.onnx.export(
        wrapper,
        dummy,
        str(tmp),
        input_names=["cat", "num", "globals", "action_ints", "action_floats", "action_mask"],
        output_names=["logits", "value"],
        dynamic_axes={
            "cat": {0: "B", 2: "H", 3: "W"},
            "num": {0: "B", 2: "H", 3: "W"},
            "globals": {0: "B"},
            "action_ints": {0: "B", 1: "A"},
            "action_floats": {0: "B", 1: "A"},
            "action_mask": {0: "B", 1: "A"},
            "logits": {0: "B", 1: "A"},
            "value": {0: "B"},
        },
        opset_version=17,
        do_constant_folding=True,
        dynamo=False,
    )
    if fp16:
        # Store large >=2D weight initializers in fp16 + Cast->fp32 so the file is ~1.5 MB while
        # keeping all runtime norms/softmax/WebGPU execution in clean fp32 with zero overflow risk!
        model = onnx.load(str(tmp))
        graph = model.graph
        new_nodes = []
        converted = 0
        for init in graph.initializer:
            arr = numpy_helper.to_array(init)
            if init.data_type == TensorProto.FLOAT and arr.ndim >= 2 and arr.size >= 256:
                orig_name = init.name
                f16_name = orig_name + "_f16"
                f16_t = numpy_helper.from_array(arr.astype(np.float16), name=f16_name)
                init.CopyFrom(f16_t)
                new_nodes.append(onnx.helper.make_node("Cast", [f16_name], [orig_name], to=TensorProto.FLOAT))
                converted += 1
        # Prepend Cast nodes before all existing nodes
        all_nodes = new_nodes + list(graph.node)
        del graph.node[:]
        graph.node.extend(all_nodes)
        onnx.checker.check_model(model)
        onnx.save(model, str(path))
        tmp.unlink(missing_ok=True)
        print(f"ONNX fp16-storage export: {path} ({path.stat().st_size / 1e6:.2f} MB, {converted} fp16 tensors)")
    else:
        print(f"ONNX fp32 export: {path} ({path.stat().st_size / 1e6:.2f} MB)")


def verify_and_dump_fixture(
    net,
    onnx_path: Path | None,
    fixture_path: Path | None = None,
) -> None:
    """Verify PyTorch vs ONNX parity across real archipelago_small observations & optionally save Rust test fixture."""
    import onnxruntime as ort
    from .env import VecEnv

    cfg = {
        "seats": ["agent", "agent"],
        "maps": ["archipelago_small"],
        "age": "dark",
        "victory": "conquest",
        "max_rounds": 100,
        "fog_of_war": "off",
        "blackmap": "off",
        "heroes": False,
        "civ_specials": False,
        "options": "",
        "shuffle_seats": False,
        "obs_version": 2,
        "score_globals": True,
        "mode_globals": True,
        "option_globals": True,
    }
    env = VecEnv(cfg, num_envs=4, seed=12345, threads=1)
    obs_samples = []
    obs = env.reset()
    obs_samples.extend(obs)
    dev = torch.device("cpu")
    net = net.to(dev).eval()
    for _ in range(4):
        acts, _, _ = M.act(net, obs, dev, greedy=False)
        obs = env.step(acts)
        obs_samples.extend(obs)

    # Collate for PyTorch reference
    pt_batch = M.collate(obs_samples, dev)
    with torch.no_grad():
        pt_logits, pt_vals = net(pt_batch)
    pt_logits = pt_logits.numpy()
    pt_vals = pt_vals.numpy()

    # Build padded batch for ONNX
    B = len(obs_samples)
    H, W = obs_samples[0]["cat"].shape[1], obs_samples[0]["cat"].shape[2]
    max_a = max(len(o["action_ints"]) for o in obs_samples)
    cat = np.stack([o["cat"].astype(np.int32) for o in obs_samples], axis=0)
    num = np.stack([o["num"].astype(np.float32) for o in obs_samples], axis=0)
    gl = np.stack([o["globals"].astype(np.float32) for o in obs_samples], axis=0)
    ai = np.zeros((B, max_a, 6), dtype=np.int32)
    af = np.zeros((B, max_a, 12), dtype=np.float32)
    am = np.zeros((B, max_a), dtype=np.float32)
    for i, o in enumerate(obs_samples):
        n_a = len(o["action_ints"])
        ai[i, :n_a] = o["action_ints"]
        af[i, :n_a] = o["action_floats"]
        am[i, :n_a] = 1.0

    if onnx_path is not None and onnx_path.exists():
        sess = ort.InferenceSession(str(onnx_path), providers=["CPUExecutionProvider"])
        ort_logits, ort_vals = sess.run(
            ["logits", "value"],
            {
                "cat": cat,
                "num": num,
                "globals": gl,
                "action_ints": ai,
                "action_floats": af,
                "action_mask": am,
            },
        )
        max_l_err = 0.0
        argmax_ok = 0
        for i, o in enumerate(obs_samples):
            n_a = len(o["action_ints"])
            diff = np.abs(pt_logits[i, :n_a] - ort_logits[i, :n_a]).max()
            max_l_err = max(max_l_err, float(diff))
            if int(pt_logits[i, :n_a].argmax()) == int(ort_logits[i, :n_a].argmax()):
                argmax_ok += 1
        max_v_err = float(np.abs(pt_vals - ort_vals).max())
        print(
            f"VERIFY PyTorch vs ONNX ({B} real obs, max_A={max_a}): "
            f"max_logit_err={max_l_err:.5f}, max_val_err={max_v_err:.5f}, argmax_match={argmax_ok}/{B}"
        )
        assert max_l_err < 2.5e-2, f"ONNX logit error too high: {max_l_err}"
        assert max_v_err < 2e-3, f"ONNX value error too high: {max_v_err}"
        assert argmax_ok == B, f"ONNX argmax mismatch: {argmax_ok}/{B}"

        # Also smoke-test dynamic map size (e.g., 24x28) to confirm zero hardcoded H/W constants
        dm_logits, dm_vals = sess.run(
            ["logits", "value"],
            {
                "cat": np.zeros((1, 4, 24, 28), dtype=np.int32),
                "num": np.full((1, 38, 24, 28), 255.0, dtype=np.float32),
                "globals": np.zeros((1, 134), dtype=np.float32),
                "action_ints": np.zeros((1, 5, 6), dtype=np.int32),
                "action_floats": np.zeros((1, 5, 12), dtype=np.float32),
                "action_mask": np.ones((1, 5), dtype=np.float32),
            },
        )
        assert dm_logits.shape == (1, 5) and dm_vals.shape == (1,) and np.isfinite(dm_vals).all()
        print("VERIFY ONNX dynamic map size (24x28): OK")

    if fixture_path is not None:
        # Save 3 compact real observations + exact PyTorch logits/values for Rust unit testing
        cases = []
        for i in (0, 8, 16):
            o = obs_samples[i]
            n_a = len(o["action_ints"])
            cases.append({
                "height": int(H),
                "width": int(W),
                "cat": o["cat"].astype(np.uint8).ravel().tolist(),
                "num": o["num"].astype(np.uint8).ravel().tolist(),
                "globals": o["globals"].astype(np.float32).tolist(),
                "action_ints": o["action_ints"].astype(np.int16).ravel().tolist(),
                "action_floats": o["action_floats"].astype(np.float32).ravel().tolist(),
                "num_actions": int(n_a),
                "expected_logits": pt_logits[i, :n_a].astype(np.float32).tolist(),
                "expected_value": float(pt_vals[i]),
            })
        fixture_path.parent.mkdir(parents=True, exist_ok=True)
        fixture_path.write_text(json.dumps(cases))
        print(f"Wrote Rust parity fixture: {fixture_path} ({len(cases)} cases)")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ckpt", required=True, help="Input PolicyV5 .pt checkpoint")
    ap.add_argument("--v5bin", default=None, help="Output .v5bin path for pure Rust")
    ap.add_argument("--onnx", default=None, help="Output .onnx path for WebGPU")
    ap.add_argument("--fp32", action="store_true", help="Keep weights in fp32 instead of fp16 storage")
    ap.add_argument("--verify", action="store_true", help="Verify numerical parity vs PyTorch")
    ap.add_argument("--fixture", default=None, help="Optional JSON parity fixture path for Rust tests")
    args = ap.parse_args()

    net, ck = M.load(args.ckpt, torch.device("cpu"))
    print(f"Loaded {args.ckpt}: arch={net.hparams.get('arch')}, update={ck.get('update')}, params={sum(p.numel() for p in net.parameters()):,}")
    meta, tensors = extract_folded_weights(net)

    if args.v5bin:
        p = Path(args.v5bin)
        write_v5bin(p, meta, tensors, fp16_weights=not args.fp32)
        print(f"v5bin export: {p} ({p.stat().st_size / 1e6:.2f} MB)")

    onnx_p = Path(args.onnx) if args.onnx else None
    if onnx_p:
        export_onnx(onnx_p, meta, tensors, fp16=not args.fp32)

    if args.verify or args.fixture:
        verify_and_dump_fixture(net, onnx_p, Path(args.fixture) if args.fixture else None)


if __name__ == "__main__":
    main()
