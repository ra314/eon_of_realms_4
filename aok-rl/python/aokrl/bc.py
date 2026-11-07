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


def shard_boards(z) -> tuple[list, list]:
    """Each decision's `cat` and `num` boards of a shard (stacked, or flattened with `hw`)."""
    if "cat" in z:
        return list(z["cat"]), list(z["num"])
    hw, cf, nf = z["hw"], z["cat_flat"], z["num_flat"]
    area = hw[:, 0] * hw[:, 1]
    nc, nn_ = len(cf) // area.sum(), len(nf) // area.sum()
    co = np.concatenate([[0], np.cumsum(area * nc)])
    no = np.concatenate([[0], np.cumsum(area * nn_)])
    cats = [cf[co[i]:co[i + 1]].reshape(nc, *hw[i]) for i in range(len(hw))]
    nums = [nf[no[i]:no[i + 1]].reshape(nn_, *hw[i]) for i in range(len(hw))]
    return cats, nums


def shard_batches(path: str, batch_size: int, rng: random.Random, max_tiles: int = 0):
    """Minibatches of one shard, shuffled, as lists of observation dicts plus targets. Boards of
    several sizes are grouped by size, so a minibatch pads little. With `max_tiles`, a minibatch of
    large maps is cut short so that its padded board area stays under it."""
    z = np.load(path)
    off = z["action_offsets"]
    idx = list(range(len(z["expert"])))
    rng.shuffle(idx)
    cat, num = shard_boards(z)
    glob_, ai, af = z["globals"], z["action_ints"], z["action_floats"]
    area = lambda i: cat[i].shape[1] * cat[i].shape[2]
    idx.sort(key=area)
    parts, cur = [], []
    for i in idx:
        # Sorted by area, so the newest board is the batch's largest.
        if cur and (len(cur) >= batch_size or (max_tiles and (len(cur) + 1) * area(i) > max_tiles)):
            parts.append(cur)
            cur = []
        cur.append(i)
    if cur:
        parts.append(cur)
    rng.shuffle(parts)
    for part in parts:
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
    p.add_argument("--max-tiles", type=int, default=150_000,
                   help="cap on a minibatch's padded board area (batch × height × width); 0 for none")
    p.add_argument("--lr", type=float, default=3e-4)
    p.add_argument("--value-coef", type=float, default=0.5)
    p.add_argument("--z-coef", type=float, default=1e-4,
                   help="weight of logsumexp(logits)², which keeps the action scores near zero")
    p.add_argument("--holdout", type=int, default=1, help="shards kept for validation")
    p.add_argument("--holdout-shards", default=None,
                   help="comma-separated shard file names kept for validation, in place of --holdout")
    p.add_argument("--channels", type=int, default=64)
    p.add_argument("--blocks", type=int, default=None, help="default: 8 for version 2, 4 for version 1")
    p.add_argument("--amp", action=argparse.BooleanOptionalAction, default=True, help="fp16 autocast on a GPU")
    p.add_argument("--device", default=None)
    p.add_argument("--seed", type=int, default=0)
    args = p.parse_args(argv)

    shards = sorted(glob.glob(os.path.join(args.data, "shard-*.npz")))
    if not shards:
        raise SystemExit(f"no shards in {args.data}: run python -m aokrl.collect first")
    rng = random.Random(args.seed)
    torch.manual_seed(args.seed)
    if args.holdout_shards:
        held = [s for s in shards if os.path.basename(s) in args.holdout_shards.split(",")]
        if len(held) != len(args.holdout_shards.split(",")):
            raise SystemExit(f"--holdout-shards: not all of {args.holdout_shards} are in {args.data}")
    else:
        held = shards[:args.holdout] if len(shards) > args.holdout else []
    train = [s for s in shards if s not in held]
    device = M.pick_device(args.device)

    if args.init:
        net, _ = M.load(args.init, device)
    else:
        from .env import VecEnv
        z = np.load(shards[0])
        version = 1 if "cat" in z and z["cat"].shape[1] == 6 else 2
        g = z["globals"].shape[1]
        extras = {"score_globals": version >= 2, "mode_globals": version >= 2}
        spec = VecEnv({"obs_version": version, **extras}, num_envs=1).spec
        if spec["globals"] != g:  # shards with the match-option features (collect --option-globals)
            spec = VecEnv({"obs_version": version, **extras, "option_globals": True}, num_envs=1).spec
        if spec["globals"] != g:
            raise SystemExit(f"the shards have {g} globals, the environment {spec['globals']}")
        blocks = args.blocks or (8 if version >= 2 else 4)
        net = M.build(spec, channels=args.channels, blocks=blocks).to(device)
    opt = torch.optim.Adam(net.parameters(), lr=args.lr)
    amp = args.amp and device.type == "cuda"
    scaler = torch.amp.GradScaler("cuda", enabled=amp)
    os.makedirs(os.path.dirname(args.out) or ".", exist_ok=True)

    skipped = 0

    def run(paths, training: bool):
        net.train(training)
        nonlocal skipped
        tot = n = correct = 0
        vloss = 0.0
        for path in paths:
            for obs, expert, ret in shard_batches(path, args.batch_size, rng, args.max_tiles):
                batch = M.collate(obs, device)
                target = torch.from_numpy(expert).to(device)
                with torch.set_grad_enabled(training):
                    with M.autocast(device) if amp else torch.autocast("cpu", enabled=False):
                        logits, value = net(batch)
                    logits, value = logits.float(), value.float()
                    pl = F.cross_entropy(logits, target)
                    vl = F.mse_loss(value, torch.from_numpy(ret).to(device))
                    loss = pl + args.value_coef * vl + args.z_coef * logits.logsumexp(-1).square().mean()
                if training and not torch.isfinite(loss):
                    skipped += 1
                    continue
                if training:
                    opt.zero_grad()
                    scaler.scale(loss).backward()
                    scaler.unscale_(opt)
                    torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
                    scaler.step(opt)
                    scaler.update()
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
        if skipped:
            line += f" ({skipped} non-finite minibatches skipped)"
        if held:
            hl, hv, hacc = run(held, False)
            line += f" | held-out loss {hl:.3f}, value {hv:.3f}, expert match {hacc:.1%}"
        print(f"{line} ({time.time() - t:.0f} s)", flush=True)
        M.save(args.out, net, {"kind": "bc", "epoch": epoch})
    print(f"written: {args.out}")


if __name__ == "__main__":
    main()
