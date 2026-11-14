"""Critic experiments on recorded games: can a value network predict model 1's long full games?

    python -m aokrl.value_lab baseline --games DIR
    python -m aokrl.value_lab train --games DIR --init CKPT [--freeze-trunk] [--fresh-head]
    python -m aokrl.value_lab train --games DIR --spec-from CKPT --channels 32 --blocks 4

DIR holds one .npz per finished game, written by `ppo --dump-values F --dump-obs DIR` with the
policy frozen (lr 0): every k-th learner observation (boards, globals), the value the policy's
critic gave at every decision and the rewards. The target is the Monte Carlo return with PPO's
gamma, the quantity GAE's targets estimate. Games are split into train and validation by a hash
of the file name, so no game's positions are on both sides. Reports the validation explained
variance (1 = perfect, 0 = a constant) overall, on the four long maps, on the others and by game
phase, and the correlation of the value with the game's result. Results go to --out (JSONL).
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import random
import time
import zlib
from collections import defaultdict

import numpy as np
import torch
import torch.nn.functional as F

from . import model as M
from .benchmark import LONG_MAPS


def returns(vr: np.ndarray, gamma: float) -> np.ndarray:
    g, out = 0.0, np.zeros(len(vr), np.float32)
    for t in range(len(vr) - 1, -1, -1):
        g = vr[t, 1] + gamma * g
        out[t] = g
    return out


def is_val(path: str, frac: float) -> bool:
    return zlib.crc32(os.path.basename(path).encode()) % 1000 < frac * 1000


def load(dir_: str, gamma: float, per_game: int, val_frac: float, seed: int, limit: int = 0):
    """Samples grouped by board size: {(H, W): dict of arrays}, for train and for validation."""
    rng = random.Random(seed)
    files = sorted(glob.glob(os.path.join(dir_, "*.npz")))
    if limit:
        files = files[:limit]
    parts = {"train": defaultdict(lambda: defaultdict(list)), "val": defaultdict(lambda: defaultdict(list))}
    games = {"train": 0, "val": 0}
    for f in files:
        z = np.load(f)
        vr = z["vr"]
        if len(vr) < 8:
            continue
        G = returns(vr, gamma)
        t = z["t"]
        keep = np.arange(len(t))
        if per_game and len(keep) > per_game:
            keep = np.array(sorted(rng.sample(range(len(t)), per_game)))
        side = "val" if is_val(f, val_frac) else "train"
        games[side] += 1
        hw = tuple(z["cat"].shape[2:])
        d = parts[side][hw]
        d["cat"].append(z["cat"][keep])
        d["num"].append(z["num"][keep])
        d["globals"].append(z["globals"][keep])
        d["G"].append(G[t[keep]])
        d["v0"].append(vr[t[keep], 0])
        d["phase"].append(t[keep] / len(vr))
        n = len(keep)
        d["result"].append(np.full(n, int(z["result"]), np.int8))
        d["long"].append(np.full(n, str(z["map"]) in LONG_MAPS))
        d["game"].append(np.full(n, zlib.crc32(f.encode()) & 0x7FFFFFFF))
    out = {}
    for side, by in parts.items():
        out[side] = {hw: {k: np.concatenate(v) for k, v in d.items()} for hw, d in by.items()}
    return out, games


def metrics(G, V, res, phase, long_) -> dict:
    def ev(m):
        return float(1 - np.var(G[m] - V[m]) / max(np.var(G[m]), 1e-12)) if m.sum() > 10 else None

    def corr(m):
        a, b = V[m], res[m].astype(float)
        return float(np.corrcoef(a, b)[0, 1]) if m.sum() > 10 and a.std() > 0 and b.std() > 0 else None

    every = np.ones_like(long_, bool)
    mid = (phase >= 0.25) & (phase < 0.75)
    out = {"ev": ev(every), "ev_long": ev(long_), "ev_other": ev(~long_),
           "ev_long_mid": ev(long_ & mid), "ev_other_mid": ev(~long_ & mid),
           "corr_long_mid": corr(long_ & mid), "corr_other_mid": corr(~long_ & mid),
           "corr_long_late": corr(long_ & (phase >= 0.8)), "corr_other_late": corr(~long_ & (phase >= 0.8))}
    return {k: (round(v, 3) if v is not None else None) for k, v in out.items()}


def flat(groups, key):
    return np.concatenate([d[key] for d in groups.values()])


def batches(groups, size: int, rng: random.Random, shuffle: bool):
    out = []
    for hw, d in groups.items():
        idx = np.arange(len(d["G"]))
        if shuffle:
            rng.shuffle(idx)
        out += [(hw, idx[i:i + size]) for i in range(0, len(idx), size)]
    if shuffle:
        rng.shuffle(out)
    return out


def to_batch(d, idx, device):
    t = lambda x: torch.from_numpy(np.ascontiguousarray(x)).to(device, non_blocking=True)
    H, W = d["cat"].shape[2:]
    return {"cat": t(d["cat"][idx]), "num": t(d["num"][idx]), "globals": t(d["globals"][idx]),
            "hw": t(np.tile(np.array([H, W], np.int64), (len(idx), 1)))}


@torch.no_grad()
def predict(net, groups, device, size=256):
    net.eval()
    preds = {hw: np.zeros(len(d["G"]), np.float32) for hw, d in groups.items()}
    for hw, idx in batches(groups, size, random.Random(0), False):
        with M.autocast(device):
            preds[hw][idx] = net.state_value(to_batch(groups[hw], idx, device)).float().cpu().numpy()
    return np.concatenate([preds[hw] for hw in groups])


def evaluate(groups, V):
    return metrics(flat(groups, "G"), V, flat(groups, "result"), flat(groups, "phase"), flat(groups, "long"))


def main(argv=None):
    p = argparse.ArgumentParser()
    p.add_argument("cmd", choices=["baseline", "train"])
    p.add_argument("--games", required=True)
    p.add_argument("--out", default=None, help="append a JSON line of results here")
    p.add_argument("--name", default="")
    p.add_argument("--gamma", type=float, default=0.999)
    p.add_argument("--per-game", type=int, default=48, help="positions kept per game (0: all)")
    p.add_argument("--val-frac", type=float, default=0.15)
    p.add_argument("--limit", type=int, default=0, help="first N games only")
    p.add_argument("--seed", type=int, default=0)
    p.add_argument("--init", default=None, help="a checkpoint: its trunk and value head as the start")
    p.add_argument("--fresh-head", action="store_true", help="with --init: a new value head")
    p.add_argument("--freeze-trunk", action="store_true", help="with --init: train the value head only")
    p.add_argument("--spec-from", default=None, help="a checkpoint whose observation spec a fresh network uses")
    p.add_argument("--channels", type=int, default=64)
    p.add_argument("--blocks", type=int, default=8)
    p.add_argument("--hidden", type=int, default=256)
    p.add_argument("--epochs", type=int, default=12)
    p.add_argument("--batch", type=int, default=128)
    p.add_argument("--lr", type=float, default=3e-4)
    p.add_argument("--weight-decay", type=float, default=1e-4)
    p.add_argument("--save", default=None, help="write the best epoch's network here (ppo --critic)")
    p.add_argument("--target", choices=["mc", "result"], default="mc",
                   help="mc: the discounted return; result: the game's result (+1/0/-1), undiscounted")
    args = p.parse_args(argv)
    t0 = time.time()
    data, games = load(args.games, args.gamma, args.per_game, args.val_frac, args.seed, args.limit)
    ntr, nva = (sum(len(d["G"]) for d in data[s].values()) for s in ("train", "val"))
    print(f"{games['train']} train games ({ntr} positions), {games['val']} validation games ({nva}); "
          f"loaded in {time.time() - t0:.0f} s", flush=True)
    val = data["val"]
    row = {"name": args.name or args.cmd, "games": games, "positions": [ntr, nva]}
    if args.cmd == "baseline":
        row["val"] = evaluate(val, flat(val, "v0"))
        row["train"] = evaluate(data["train"], flat(data["train"], "v0"))
        print(json.dumps(row), flush=True)
        if args.out:
            open(args.out, "a").write(json.dumps(row) + "\n")
        return

    device = M.pick_device()
    if args.init:
        net, _ = M.load(args.init, device)
        if args.fresh_head:
            h = net.value[0].in_features
            net.value = torch.nn.Sequential(torch.nn.Linear(h, h), torch.nn.ReLU(), torch.nn.Linear(h, 1)).to(device)
    else:
        spec = torch.load(args.spec_from, map_location="cpu", weights_only=False)["spec"]
        net = M.build(spec, channels=args.channels, blocks=args.blocks, hidden=args.hidden).to(device)
    params = list(net.value.parameters()) if args.freeze_trunk else [
        q for n_, q in net.named_parameters() if not n_.startswith(("actor_", "target_", "no_", "type_embed",
                                                                    "item_", "action_", "act."))]
    npar = sum(q.numel() for q in params)
    opt = torch.optim.AdamW(params, lr=args.lr, weight_decay=args.weight_decay)
    scaler = torch.amp.GradScaler("cuda", enabled=device.type == "cuda")
    rng = random.Random(args.seed)
    tr = data["train"]
    for hw, d in tr.items():
        d["y"] = d["G"] if args.target == "mc" else d["result"].astype(np.float32)
    row.update({k: getattr(args, k) for k in ("init", "fresh_head", "freeze_trunk", "channels", "blocks", "hidden",
                                               "lr", "epochs", "target", "per_game")})
    row["trained_params"] = npar
    row["val_start"] = evaluate(val, predict(net, val, device))
    print(f"trained parameters {npar}; validation at the start {json.dumps(row['val_start'])}", flush=True)
    best, hist = None, []
    steps = args.epochs * len(batches(tr, args.batch, rng, True))
    sched = torch.optim.lr_scheduler.OneCycleLR(opt, max_lr=args.lr, total_steps=steps, pct_start=0.1)
    for ep in range(1, args.epochs + 1):
        net.train()
        tot = n = 0
        for hw, idx in batches(tr, args.batch, rng, True):
            b = to_batch(tr[hw], idx, device)
            y = torch.from_numpy(tr[hw]["y"][idx]).to(device)
            with M.autocast(device):
                v = net.state_value(b)
            loss = F.mse_loss(v.float(), y)
            opt.zero_grad(set_to_none=True)
            scaler.scale(loss).backward()
            scaler.unscale_(opt)
            torch.nn.utils.clip_grad_norm_(params, 1.0)
            scaler.step(opt)
            scaler.update()
            sched.step()
            tot += loss.item() * len(idx)
            n += len(idx)
        m = evaluate(val, predict(net, val, device))
        hist.append({"epoch": ep, "train_mse": round(tot / n, 4), **m})
        print(f"epoch {ep}: train mse {tot / n:.4f}; validation {json.dumps(m)} ({time.time() - t0:.0f} s)", flush=True)
        if best is None or (m["ev"] or -9) > (best["ev"] or -9):
            best = {"epoch": ep, **m}
            if args.save:
                M.save(args.save, net, {"kind": "critic", "value_lab": {k: v for k, v in row.items()
                                                                       if k not in ("val_start",)}, "best": best})
    row["best"], row["history"], row["seconds"] = best, hist, round(time.time() - t0)
    if args.out:
        open(args.out, "a").write(json.dumps(row) + "\n")
    print("BEST " + json.dumps(best), flush=True)


if __name__ == "__main__":
    main()
