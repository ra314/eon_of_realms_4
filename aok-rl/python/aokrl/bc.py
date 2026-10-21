"""Behaviour cloning: trains the policy to pick the scripted expert's action, and the value head
to predict the outcome, from `aokrl.collect` shards. The result is a starting point for PPO.

    python -m aokrl.bc --data demos --epochs 5 --out runs/bc.pt
"""

from __future__ import annotations

import argparse
import glob
import os
import random
import time

import numpy as np
import torch
import torch.nn.functional as F

from . import model as M


def shard_batches(path: str, batch_size: int, rng: random.Random):
    """Minibatches of one shard, shuffled, as lists of observation dicts plus targets."""
    z = np.load(path)
    off = z["action_offsets"]
    idx = list(range(len(z["expert"])))
    rng.shuffle(idx)
    cat, num, glob_, ai, af = z["cat"], z["num"], z["globals"], z["action_ints"], z["action_floats"]
    for s in range(0, len(idx), batch_size):
        part = idx[s:s + batch_size]
        obs = [{"cat": cat[i], "num": num[i], "globals": glob_[i],
                "action_ints": ai[off[i]:off[i + 1]], "action_floats": af[off[i]:off[i + 1]]} for i in part]
        yield obs, z["expert"][part], z["ret"][part]


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--data", default="demos", help="directory of shard-*.npz")
    p.add_argument("--out", default="runs/bc.pt")
    p.add_argument("--init", default=None, help="checkpoint to continue from")
    p.add_argument("--epochs", type=int, default=5)
    p.add_argument("--batch-size", type=int, default=128)
    p.add_argument("--lr", type=float, default=3e-4)
    p.add_argument("--value-coef", type=float, default=0.5)
    p.add_argument("--holdout", type=int, default=1, help="shards kept for validation")
    p.add_argument("--channels", type=int, default=64)
    p.add_argument("--blocks", type=int, default=4)
    p.add_argument("--device", default=None)
    p.add_argument("--seed", type=int, default=0)
    args = p.parse_args(argv)

    shards = sorted(glob.glob(os.path.join(args.data, "shard-*.npz")))
    if not shards:
        raise SystemExit(f"no shards in {args.data}: run python -m aokrl.collect first")
    rng = random.Random(args.seed)
    torch.manual_seed(args.seed)
    held = shards[:args.holdout] if len(shards) > args.holdout else []
    train = [s for s in shards if s not in held]
    device = M.pick_device(args.device)

    if args.init:
        net, _ = M.load(args.init, device)
    else:
        from .env import VecEnv
        spec = VecEnv({}, num_envs=1).spec
        net = M.Policy(spec, channels=args.channels, blocks=args.blocks).to(device)
    opt = torch.optim.Adam(net.parameters(), lr=args.lr)
    os.makedirs(os.path.dirname(args.out) or ".", exist_ok=True)

    def run(paths, training: bool):
        net.train(training)
        tot = n = correct = 0
        vloss = 0.0
        for path in paths:
            for obs, expert, ret in shard_batches(path, args.batch_size, rng):
                batch = M.collate(obs, device)
                target = torch.from_numpy(expert).to(device)
                with torch.set_grad_enabled(training):
                    logits, value = net(batch)
                    pl = F.cross_entropy(logits, target)
                    vl = F.mse_loss(value, torch.from_numpy(ret).to(device))
                    loss = pl + args.value_coef * vl
                if training:
                    opt.zero_grad()
                    loss.backward()
                    torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
                    opt.step()
                tot += pl.item() * len(obs)
                vloss += vl.item() * len(obs)
                correct += (logits.argmax(-1) == target).sum().item()
                n += len(obs)
        return tot / max(n, 1), vloss / max(n, 1), correct / max(n, 1)

    for epoch in range(1, args.epochs + 1):
        t = time.time()
        rng.shuffle(train)
        loss, vl, acc = run(train, True)
        line = f"epoch {epoch}: train loss {loss:.3f}, value {vl:.3f}, expert match {acc:.1%}"
        if held:
            hl, hv, hacc = run(held, False)
            line += f" | held-out loss {hl:.3f}, value {hv:.3f}, expert match {hacc:.1%}"
        print(f"{line} ({time.time() - t:.0f} s)", flush=True)
        M.save(args.out, net, {"kind": "bc", "epoch": epoch})
    print(f"written: {args.out}")


if __name__ == "__main__":
    main()
