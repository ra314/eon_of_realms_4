"""Distils a trained network into a new one (aok-rl/PLAN-superhuman.md, Phase 2: bootstrap the
entity transformer from the best CNN model, then PPO).

The teacher plays (both seats in self-play, the agent seat against scripted AIs); every decision
is labelled with the teacher's action probabilities and a value target from a critic (with
`--critic-full` the separate full-state critic of the teacher's run). The student learns
KL(teacher || student) plus `--value-coef` × the value error, one pass over each batch of fresh
decisions. With `--student-share`, a growing share of games (up to that share by the last
iteration) is played by the student instead, still labelled by the teacher (DAgger), so the
student also learns in the positions its own mistakes lead to.

    python -m aokrl.distill --teacher runs/saved/model1-lowlr2-u00075-elo2002.pt \\
        --critic runs/model1-result/critic-start.pt --critic-full --out runs/et-distill \\
        --opponent self,ai:ave:hard,ai:boomer:hard --maps arabia,germania --iters 200

Writes OUT/last.pt (and OUT/student-NNNNN.pt every --save-every) and OUT/log.jsonl.
"""

from __future__ import annotations

import argparse
import json
import os
import random
import time

import numpy as np
import torch
import torch.nn.functional as F

from . import model as M
from .env import MultiEnv
from .ppo import size_buckets


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--teacher", required=True)
    p.add_argument("--critic", default=None, help="value targets from this network; default the teacher's own head")
    p.add_argument("--critic-full", action="store_true", help="the critic sees the true state")
    p.add_argument("--out", required=True)
    p.add_argument("--init", default=None, help="continue this student")
    p.add_argument("--arch", default="et")
    p.add_argument("--d", type=int, default=128)
    p.add_argument("--layers", type=int, default=4)
    p.add_argument("--heads", type=int, default=4)
    p.add_argument("--ff", type=int, default=256)
    p.add_argument("--patch", type=int, default=4)
    p.add_argument("--action-attn", action="store_true", help="ET: each action's tile attends over the board's tokens")
    p.add_argument("--stem-blocks", type=int, default=0, help="ET: residual 3x3 conv blocks on the tiles first")
    p.add_argument("--opponent", default="self,ai:ave:hard")
    p.add_argument("--maps", default=None)
    p.add_argument("--age", default="dark")
    p.add_argument("--victory", default="conquest")
    p.add_argument("--fog", default="off")
    p.add_argument("--blackmap", default="off")
    p.add_argument("--random-options", default="")
    p.add_argument("--max-rounds", type=int, default=60)
    p.add_argument("--map-max-rounds", type=lambda s: [int(x) for x in s.split(",")], default=[])
    p.add_argument("--envs", type=int, default=96)
    p.add_argument("--steps", type=int, default=8192, help="decisions collected per iteration")
    p.add_argument("--iters", type=int, default=200)
    p.add_argument("--lr", type=float, default=3e-4)
    p.add_argument("--minibatch", type=int, default=256)
    p.add_argument("--epochs", type=int, default=1)
    p.add_argument("--value-coef", type=float, default=0.5)
    p.add_argument("--student-share", type=float, default=0.0)
    p.add_argument("--save-every", type=int, default=25)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--device", default=None)
    args = p.parse_args(argv)

    os.makedirs(args.out, exist_ok=True)
    device = M.pick_device(args.device)
    teacher, _ = M.load(args.teacher, device)
    teacher.eval()
    critic = M.load(args.critic, device)[0].eval() if args.critic else None
    spec = teacher.spec
    start = 0
    if args.init:
        student, ck = M.load(args.init, device)
        start = ck.get("update", 0)
    elif args.arch == "et":
        student = M.build(spec, arch="et", d=args.d, layers=args.layers, heads=args.heads, ff=args.ff,
                          patch=args.patch, action_attn=args.action_attn,
                          stem_blocks=args.stem_blocks).to(device)
    else:
        student = M.build(spec, arch=args.arch).to(device)
    opt = torch.optim.AdamW(student.parameters(), lr=args.lr, weight_decay=1e-4)
    scaler = torch.amp.GradScaler("cuda", enabled=device.type == "cuda")
    print(f"student {student.hparams}: {sum(x.numel() for x in student.parameters()):,} parameters", flush=True)

    config = {"max_rounds": args.max_rounds, "victory": args.victory, "age": args.age, "fog_of_war": args.fog,
              "blackmap": args.blackmap, "random_options": args.random_options,
              "critic_full": bool(args.critic_full),
              "score_globals": bool(spec.get("score_globals")), "mode_globals": bool(spec.get("mode_globals")),
              "option_globals": bool(spec.get("option_globals")), "obs_size": spec["size"],
              "obs_version": spec.get("version", 2)}
    if args.maps:
        config["maps"] = args.maps.split(",")
    if args.map_max_rounds:
        config["map_max_rounds"] = args.map_max_rounds
    opponents = args.opponent.split(",")
    counts = [args.envs // len(opponents) + (k < args.envs % len(opponents)) for k in range(len(opponents))]
    env = MultiEnv([({**config, "seats": ["agent", "agent"] if o == "self" else ["agent", o]}, c)
                    for o, c in zip(opponents, counts)], seed=args.seed * 7919 + start)
    rng = random.Random(args.seed + start)
    obs = env.reset()
    n = len(obs)
    by_student = [False] * n
    log = open(os.path.join(args.out, "log.jsonl"), "a")

    def cobs(o):
        if not args.critic_full:
            return o
        return {"cat": o["full_cat"], "num": o["full_num"], "globals": o["full_globals"],
                "action_ints": o["action_ints"], "action_floats": o["action_floats"]}

    for it in range(start + 1, args.iters + 1):
        t0 = time.time()
        share = args.student_share * it / args.iters
        data = []
        while len(data) < args.steps:
            # Every observation is a decision; `ended` marks the first of a new game.
            live = list(range(n))
            for i in range(n):
                if obs[i]["ended"] is not None:
                    by_student[i] = rng.random() < share
            batch = M.collate([obs[i] for i in live], device)
            with torch.no_grad(), M.autocast(device):
                t_logits, t_value = teacher(batch)
                if critic is not None:
                    v = critic.state_value(M.collate([cobs(obs[i]) for i in live], device) if args.critic_full
                                           else batch)
                else:
                    v = t_value
                s_idx = [j for j, i in enumerate(live) if by_student[i]]
                if s_idx:
                    s_logits, _ = student(M.collate([obs[live[j]] for j in s_idx], device))
            t_logits, v = t_logits.float(), v.float().cpu().numpy()
            acts = torch.distributions.Categorical(logits=t_logits).sample()
            if s_idx:
                s_act = torch.distributions.Categorical(logits=s_logits.float()).sample()
                acts[s_idx] = s_act
            t_logp = F.log_softmax(t_logits, -1).cpu().numpy()
            actions = np.zeros(n, np.int64)
            for j, i in enumerate(live):
                o = obs[i]
                k = o["action_ints"].shape[0]
                keep = {key: o[key] for key in ("cat", "num", "globals", "action_ints", "action_floats")}
                data.append({"obs": keep, "logp": t_logp[j, :k].copy(), "value": float(v[j])})
                actions[i] = int(acts[j])
            obs = env.step(actions)
        collect_s = time.time() - t0

        student.train()
        sums = {"kl": 0.0, "value": 0.0, "agree": 0.0}
        count = 0
        for _ in range(args.epochs):
            for mb in size_buckets(data, args.minibatch, rng):
                b = M.collate([d["obs"] for d in mb], device)
                with M.autocast(device):
                    logits, value = student(b)
                logits, value = logits.float(), value.float()
                tl = torch.full_like(logits, float("-inf"))
                for r, d in enumerate(mb):
                    tl[r, :len(d["logp"])] = torch.from_numpy(d["logp"]).to(device)
                pt = tl.exp()
                ls = F.log_softmax(logits, -1)
                valid = torch.isfinite(tl)
                kl = torch.where(valid, pt * (tl - ls), torch.zeros_like(ls)).sum(-1).mean()
                target = torch.tensor([d["value"] for d in mb], device=device)
                vl = F.mse_loss(value, target)
                loss = kl + args.value_coef * vl
                if not torch.isfinite(loss):
                    continue
                opt.zero_grad()
                scaler.scale(loss).backward()
                scaler.unscale_(opt)
                torch.nn.utils.clip_grad_norm_(student.parameters(), 1.0)
                scaler.step(opt)
                scaler.update()
                sums["kl"] += float(kl.detach())
                sums["value"] += float(vl.detach())
                sums["agree"] += float((logits.argmax(-1) == tl.argmax(-1)).float().mean())
                count += 1
        train_s = time.time() - t0 - collect_s
        row = {"update": it, "decisions": len(data), "student_share": round(share, 3),
               **{k: v / max(count, 1) for k, v in sums.items()}, "collect_s": round(collect_s, 1),
               "train_s": round(train_s, 1)}
        print(f"iter {it}: {len(data)} decisions, kl {row['kl']:.4f}, agree {row['agree']:.3f}, "
              f"value mse {row['value']:.4f}, share {share:.2f}, {collect_s:.1f} + {train_s:.1f} s", flush=True)
        log.write(json.dumps(row) + "\n")
        log.flush()
        if it % args.save_every == 0 or it == args.iters:
            M.save(os.path.join(args.out, f"student-{it:05d}.pt"), student, {"update": it})
        M.save(os.path.join(args.out, "last.pt"), student, {"update": it})


if __name__ == "__main__":
    main()
