"""Behaviour cloning & KL-regularized offline K=8 distillation.

Supports both legacy `aokrl.collect` shards and `aokrl.collect_k8` shards (with 32-turn memory
histories `mem_hist`/`mem_len`), `PolicyV4`, soft BC (`--temperature 1.2 --label-smoothing 0.05`),
exact `(H, W)` batching, gradient accumulation (`--accum`), and KL-regularized distillation
against an anchor policy (`--kl-anchor PATH --kl-coef 0.1`).

    python -m aokrl.bc --data runs/scratch7-v4/warmstart_data --arch v4 \\
        --epochs 3 --temperature 1.2 --label-smoothing 0.05 \\
        --batch-size 128 --accum 4 --out runs/scratch7-v4/start.pt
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


def shard_batches(
    path: str,
    batch_size: int,
    rng: random.Random,
    max_tiles: int = 0,
    exact_hw: bool = False,
    min_val_gain: float | None = None,
    winners_only: bool = False,
    split: str = "all",
    val_frac: float = 0.0,
):
    """Minibatches of one shard, shuffled, as lists of observation dicts plus targets.

    When `exact_hw=True` (required for PolicyV3/PolicyV4 bilinear pyramid upsampling), every
    minibatch contains boards of one exact `(H, W)` resolution.
    """
    z = np.load(path)
    off = z["action_offsets"]
    n_items = len(z["expert"])
    cat, num = shard_boards(z)
    glob_, ai, af = z["globals"], z["action_ints"], z["action_floats"]
    has_mem = "mem_hist" in z and "mem_len" in z
    mem_hist = z["mem_hist"] if has_mem else None
    mem_len = z["mem_len"] if has_mem else None
    vg = z["val_gain"] if "val_gain" in z else np.ones(n_items, dtype=np.float32)
    ret_arr = z["ret"]

    # Deterministic per-shard contiguous-block train/val split (avoids leaking adjacent steps of a game)
    keep = np.ones(n_items, dtype=bool)
    if val_frac > 0.0 and split in ("train", "val"):
        val_n = max(1, int(round(n_items * val_frac)))
        if split == "val":
            keep[:n_items - val_n] = False
        else:
            keep[n_items - val_n:] = False
    if min_val_gain is not None:
        keep &= vg > float(min_val_gain)
    if winners_only:
        keep &= ret_arr > 0.0
    valid_idxs = [int(i) for i in np.flatnonzero(keep)]
    if not valid_idxs:
        return

    parts: list[list[int]] = []
    if exact_hw:
        by_hw: dict[tuple[int, int], list[int]] = {}
        for i in valid_idxs:
            hw_key = (int(cat[i].shape[1]), int(cat[i].shape[2]))
            by_hw.setdefault(hw_key, []).append(i)
        for hw_key, idxs in by_hw.items():
            rng.shuffle(idxs)
            area = hw_key[0] * hw_key[1]
            eff_bs = min(batch_size, max(1, max_tiles // max(area, 1))) if max_tiles else batch_size
            for s in range(0, len(idxs), eff_bs):
                parts.append(idxs[s:s + eff_bs])
    else:
        idx = list(valid_idxs)
        rng.shuffle(idx)
        area_fn = lambda i: cat[i].shape[1] * cat[i].shape[2]
        idx.sort(key=area_fn)
        cur: list[int] = []
        for i in idx:
            if cur and (len(cur) >= batch_size or (max_tiles and (len(cur) + 1) * area_fn(i) > max_tiles)):
                parts.append(cur)
                cur = []
            cur.append(i)
        if cur:
            parts.append(cur)
    rng.shuffle(parts)

    for part in parts:
        obs = []
        for i in part:
            o = {
                "cat": cat[i],
                "num": num[i],
                "globals": glob_[i],
                "action_ints": ai[off[i]:off[i + 1]],
                "action_floats": af[off[i]:off[i + 1]],
            }
            if has_mem:
                o["mem_hist"] = mem_hist[i]
                o["mem_len"] = int(mem_len[i])
            obs.append(o)
        yield obs, z["expert"][part], ret_arr[part], vg[part]


def masked_soft_ce(
    logits: torch.Tensor,
    target: torch.Tensor,
    temperature: float = 1.0,
    label_smoothing: float = 0.0,
    weights: torch.Tensor | None = None,
) -> torch.Tensor:
    """Cross-entropy over legal (finite) actions only, with soft temperature & legal label smoothing.

    Multiplying logits by `temperature` (e.g. `1.2`) shrinks optimal raw logits by `1 / T` so the
    trained policy's softmax at inference (`T=1.0`) stays soft and plastic for downstream RL.
    """
    scaled = logits * float(temperature)
    log_p = F.log_softmax(scaled, dim=-1)
    nll = -log_p.gather(1, target.unsqueeze(1)).squeeze(1)
    if label_smoothing > 0.0:
        legal = torch.isfinite(logits)
        n_legal = legal.sum(dim=-1).clamp(min=1).float()
        smooth = -(torch.where(legal, log_p, torch.zeros_like(log_p)).sum(dim=-1) / n_legal)
        per_sample = (1.0 - label_smoothing) * nll + label_smoothing * smooth
    else:
        per_sample = nll
    if weights is not None:
        w = weights / weights.mean().clamp(min=1e-6)
        return (per_sample * w).mean()
    return per_sample.mean()


def masked_anchor_kl(
    anchor_logits: torch.Tensor,
    logits: torch.Tensor,
    mode: str = "forward",
) -> torch.Tensor:
    """Mean KL divergence between anchor and student over legal (finite) actions.

    - `forward`: KL(anchor || student)
    - `reverse`: KL(student || anchor) (mode-seeking; preserves sharpness)
    - `sym`:     0.5 * (KL(anchor || student) + KL(student || anchor))
    """
    valid = torch.isfinite(anchor_logits) & torch.isfinite(logits)
    pa = F.log_softmax(anchor_logits, dim=-1)
    lp = F.log_softmax(logits, dim=-1)
    # Replace -inf with 0 BEFORE arithmetic so reverse-mode autograd never computes 0 * (inf - inf) = NaN.
    pa_s = torch.where(valid, pa, torch.zeros_like(pa))
    lp_s = torch.where(valid, lp, torch.zeros_like(lp))
    if mode == "reverse":
        terms = torch.where(valid, lp_s.exp() * (lp_s - pa_s), torch.zeros_like(lp_s))
        return terms.sum(dim=-1).mean()
    fwd = torch.where(valid, pa_s.exp() * (pa_s - lp_s), torch.zeros_like(lp_s)).sum(dim=-1).mean()
    if mode == "sym":
        rev = torch.where(valid, lp_s.exp() * (lp_s - pa_s), torch.zeros_like(lp_s)).sum(dim=-1).mean()
        return 0.5 * (fwd + rev)
    return fwd


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--data", default="demos", help="directory of shard-*.npz")
    p.add_argument("--out", default="runs/bc.pt")
    p.add_argument("--init", default=None, help="checkpoint to continue from")
    p.add_argument("--arch", default=None, choices=("v1", "v2", "et", "v3", "v4", "v5"),
                   help="architecture for a fresh model (default: v2 for obs v2, else v1)")
    p.add_argument("--epochs", type=int, default=5)
    p.add_argument("--batch-size", type=int, default=128)
    p.add_argument("--accum", type=int, default=1, help="gradient accumulation minibatches per optimizer step")
    p.add_argument("--max-tiles", type=int, default=150_000,
                   help="cap on a minibatch's padded board area (batch × height × width); 0 for none")
    p.add_argument("--lr", type=float, default=3e-4)
    p.add_argument("--weight-decay", type=float, default=1e-4)
    p.add_argument("--value-coef", type=float, default=0.5)
    p.add_argument("--z-coef", type=float, default=1e-4,
                   help="weight of logsumexp(logits)², which keeps the action scores near zero")
    p.add_argument("--temperature", type=float, default=1.0,
                   help="soft BC logit scale T (e.g. 1.2 keeps inference logits 1/1.2 softer)")
    p.add_argument("--label-smoothing", type=float, default=0.0,
                   help="legal-action label smoothing in [0, 1) (e.g. 0.05 for soft warm-start)")
    p.add_argument("--ent-coef", type=float, default=0.0,
                   help="optional entropy bonus during BC / distillation")
    p.add_argument("--kl-anchor", default=None,
                   help="optional frozen anchor checkpoint for KL-regularized K=8 distillation")
    p.add_argument("--kl-coef", type=float, default=0.0,
                   help="weight of KL penalty against --kl-anchor")
    p.add_argument("--kl-mode", default="forward", choices=("forward", "reverse", "sym"),
                   help="KL direction: forward KL(anchor||student), reverse KL(student||anchor), or sym")
    p.add_argument("--min-val-gain", type=float, default=None,
                   help="filter K=8 shards to decisions with val_gain > threshold")
    p.add_argument("--winners-only", action=argparse.BooleanOptionalAction, default=False,
                   help="filter shards to winning-side decisions (ret > 0)")
    p.add_argument("--gain-weight", action=argparse.BooleanOptionalAction, default=False,
                   help="weight per-sample CE loss by clamp(val_gain / --gain-scale, 0, --gain-cap)")
    p.add_argument("--gain-scale", type=float, default=0.05)
    p.add_argument("--gain-cap", type=float, default=4.0)
    p.add_argument("--val-frac", type=float, default=0.0,
                   help="optional tail fraction of every shard held out for stratified validation (overrides --holdout)")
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
        raise SystemExit(f"no shards in {args.data}: run python -m aokrl.collect or aokrl.collect_k8 first")
    rng = random.Random(args.seed)
    torch.manual_seed(args.seed)
    if args.val_frac > 0.0:
        train = list(shards)
        held = list(shards)
    elif args.holdout_shards:
        held = [s for s in shards if os.path.basename(s) in args.holdout_shards.split(",")]
        if len(held) != len(args.holdout_shards.split(",")):
            raise SystemExit(f"--holdout-shards: not all of {args.holdout_shards} are in {args.data}")
        train = [s for s in shards if s not in held]
    else:
        held = shards[:args.holdout] if len(shards) > args.holdout and args.holdout > 0 else []
        train = [s for s in shards if s not in held]
    device = M.pick_device(args.device)

    if args.init:
        net, _ = M.load(args.init, device)
    else:
        from .env import VecEnv
        z = np.load(shards[0])
        if "cat" in z:
            version = 1 if z["cat"].shape[1] == 6 else 2
        else:
            version = 2
        g = z["globals"].shape[1]
        extras = {"score_globals": version >= 2, "mode_globals": version >= 2}
        spec = VecEnv({"obs_version": version, **extras}, num_envs=1).spec
        if spec["globals"] != g:
            spec = VecEnv({"obs_version": version, **extras, "option_globals": True}, num_envs=1).spec
        if spec["globals"] != g:
            raise SystemExit(f"the shards have {g} globals, the environment {spec['globals']}")
        arch = args.arch or ("v2" if version >= 2 else "v1")
        if arch == "v5":
            net = M.build(spec, arch="v5", channels=args.channels, blocks=args.blocks or 4).to(device)
        elif arch == "v4":
            net = M.build(spec, arch="v4").to(device)
        elif arch == "v3":
            net = M.build(spec, arch="v3", channels=args.channels).to(device)
        elif arch == "et":
            net = M.build(spec, arch="et").to(device)
        else:
            blocks = args.blocks or (8 if version >= 2 else 4)
            net = M.build(spec, arch=arch, channels=args.channels, blocks=blocks).to(device)

    anchor = None
    if args.kl_anchor and args.kl_coef > 0.0:
        anchor, _ = M.load(args.kl_anchor, device)
        anchor.eval()
        for p_ in anchor.parameters():
            p_.requires_grad_(False)

    arch_name = net.hparams.get("arch", "v1")
    exact_hw = arch_name in ("v3", "v4")
    n_params = sum(x.numel() for x in net.parameters())
    print(
        f"bc: arch={arch_name} params={n_params:,} shards={len(train)} train + {len(held)} held "
        f"val_frac={args.val_frac:.2f} T={args.temperature} ls={args.label_smoothing} "
        f"kl={args.kl_coef}({args.kl_mode}) min_vg={args.min_val_gain} win_only={args.winners_only} "
        f"gain_w={args.gain_weight} vc={args.value_coef} lr={args.lr:.1e} bs={args.batch_size}x{args.accum} "
        f"exact_hw={exact_hw} device={device}",
        flush=True,
    )

    opt = torch.optim.AdamW(net.parameters(), lr=args.lr, weight_decay=args.weight_decay)
    amp = args.amp and device.type == "cuda"
    scaler = torch.amp.GradScaler("cuda", enabled=amp)
    os.makedirs(os.path.dirname(args.out) or ".", exist_ok=True)

    skipped = 0
    accum = max(int(args.accum), 1)

    def run(paths, training: bool):
        net.train(training)
        nonlocal skipped
        tot = n = correct = 0
        vloss = klloss = ent_sum = 0.0
        step_in_accum = 0
        split_name = "train" if (training and args.val_frac > 0.0) else ("val" if (not training and args.val_frac > 0.0) else "all")
        if training:
            opt.zero_grad()
        for path in paths:
            for obs, expert, ret, vg in shard_batches(
                path, args.batch_size, rng, args.max_tiles, exact_hw=exact_hw,
                min_val_gain=args.min_val_gain, winners_only=args.winners_only,
                split=split_name, val_frac=args.val_frac,
            ):
                batch = M.collate(obs, device)
                target = torch.from_numpy(expert).to(device)
                ret_t = torch.from_numpy(ret).to(device)
                w_t = None
                if args.gain_weight:
                    vg_t = torch.from_numpy(vg).to(device).float()
                    w_t = (vg_t / max(args.gain_scale, 1e-6)).clamp(min=0.0, max=args.gain_cap)
                with torch.set_grad_enabled(training):
                    with M.autocast(device) if amp else torch.autocast("cpu", enabled=False):
                        logits, value = net(batch)
                    logits, value = logits.float(), value.float()
                    pl = masked_soft_ce(logits, target, temperature=args.temperature,
                                        label_smoothing=args.label_smoothing, weights=w_t)
                    vl = F.mse_loss(value, ret_t)
                    z_reg = logits.logsumexp(-1).square().mean()
                    loss = pl + args.value_coef * vl + args.z_coef * z_reg
                    kl = torch.zeros((), device=device)
                    if anchor is not None and args.kl_coef > 0.0:
                        with torch.no_grad(), (M.autocast(device) if amp else torch.autocast("cpu", enabled=False)):
                            a_logits, _ = anchor(batch)
                        kl = masked_anchor_kl(a_logits.float(), logits, mode=args.kl_mode)
                        loss = loss + args.kl_coef * kl
                    dist = torch.distributions.Categorical(logits=logits)
                    ent = dist.entropy().mean()
                    if args.ent_coef > 0.0:
                        bent = net._balanced_ent.mean() if getattr(net, "_balanced_ent", None) is not None else ent
                        loss = loss - args.ent_coef * bent
                if training and not torch.isfinite(loss):
                    skipped += 1
                    continue
                if training:
                    scaler.scale(loss / accum).backward()
                    step_in_accum += 1
                    if step_in_accum >= accum:
                        scaler.unscale_(opt)
                        torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
                        scaler.step(opt)
                        scaler.update()
                        opt.zero_grad()
                        step_in_accum = 0
                bs = len(obs)
                tot += pl.item() * bs
                vloss += vl.item() * bs
                klloss += kl.item() * bs
                ent_sum += ent.item() * bs
                correct += (logits.argmax(-1) == target).sum().item()
                n += bs
        if training and step_in_accum > 0:
            scaler.unscale_(opt)
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
            scaler.step(opt)
            scaler.update()
            opt.zero_grad()
        denom = max(n, 1)
        return tot / denom, vloss / denom, correct / denom, ent_sum / denom, klloss / denom, n

    if args.init and held:
        t0 = time.time()
        hl0, hv0, hacc0, hent0, _, hn0 = run(held, False)
        print(
            f"epoch 0 (init baseline, val n={hn0:,}): val loss {hl0:.3f}, value {hv0:.3f}, "
            f"match {hacc0:.1%}, ent {hent0:.2f} ({time.time() - t0:.0f} s)",
            flush=True,
        )

    for epoch in range(1, args.epochs + 1):
        t = time.time()
        rng.shuffle(train)
        loss, vl, acc, ent, kl, tn = run(train, True)
        line = (
            f"epoch {epoch} (n={tn:,}): train loss {loss:.3f}, value {vl:.3f}, match {acc:.1%}, ent {ent:.2f}"
            + (f", kl {kl:.4f}" if anchor is not None else "")
        )
        if skipped:
            line += f" ({skipped} non-finite skipped)"
        if held:
            hl, hv, hacc, hent, hkl, hn = run(held, False)
            line += (
                f" | val loss {hl:.3f}, value {hv:.3f}, match {hacc:.1%}, ent {hent:.2f}"
                + (f", kl {hkl:.4f}" if anchor is not None else "")
            )
        print(f"{line} ({time.time() - t:.0f} s)", flush=True)
        M.save(args.out, net, {"kind": "bc", "epoch": epoch, "temperature": args.temperature,
                               "label_smoothing": args.label_smoothing})
    print(f"written: {args.out}")


if __name__ == "__main__":
    main()
