"""PPO for the whole policy: every command of a turn, against the scripted AI or by self-play.

    # against the scripted AI, starting from behaviour cloning
    python -m aokrl.ppo --init runs/bc.pt --opponent ai:ave:hard --out runs/ppo
    # self-play against a pool of the policy's past snapshots
    python -m aokrl.ppo --init runs/bc.pt --opponent self --out runs/selfplay

Turns are many decisions long and several seats may be agents, so transitions are kept per
environment for the learner's seat: a transition's reward is what the seat earned until its next
decision, and its bootstrap value is the value at that decision (GAE over each seat's own
decisions). See aok-rl/README.md.
"""

from __future__ import annotations

import argparse
import copy
import json
import os
import random
import time
from collections import deque

import numpy as np
import torch
import torch.nn.functional as F

from . import model as M
from .env import VecEnv


def gae(transitions: list[dict], gamma: float, lam: float):
    """Fills `adv` and `ret` in one environment's complete learner transitions, in order."""
    adv = 0.0
    for t in reversed(range(len(transitions))):
        tr = transitions[t]
        live = 0.0 if tr["done"] else 1.0
        follows = t + 1 < len(transitions) and not tr["done"]
        delta = tr["reward"] + gamma * tr["next_value"] * live - tr["value"]
        adv = delta + gamma * lam * live * (adv if follows else 0.0)
        tr["adv"], tr["ret"] = adv, adv + tr["value"]


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--init", default=None, help="checkpoint to start from (e.g. behaviour cloning)")
    p.add_argument("--resume", action="store_true", help="continue OUT/last.pt")
    p.add_argument("--out", default="runs/ppo")
    p.add_argument("--opponent", default="ai:ave:hard", help="ai:PERSONALITY:DIFFICULTY or self")
    p.add_argument("--envs", type=int, default=16)
    p.add_argument("--steps", type=int, default=128, help="decisions per environment per update")
    p.add_argument("--updates", type=int, default=2000)
    p.add_argument("--lr", type=float, default=2.5e-4)
    p.add_argument("--gamma", type=float, default=0.999)
    p.add_argument("--lam", type=float, default=0.95)
    p.add_argument("--clip", type=float, default=0.2)
    p.add_argument("--epochs", type=int, default=3)
    p.add_argument("--minibatch", type=int, default=256)
    p.add_argument("--ent-coef", type=float, default=0.01)
    p.add_argument("--vf-coef", type=float, default=0.5)
    p.add_argument("--critic-warmup", type=int, default=0,
                   help="first updates that train only the value head (calibrates it for --init)")
    p.add_argument("--target-kl", type=float, default=None,
                   help="stop an update's epochs early once their mean KL exceeds this")
    p.add_argument("--expert-coef", type=float, default=0.0,
                   help="weight of a cross-entropy pull toward the scripted expert's choice")
    p.add_argument("--expert-decay", type=float, default=0.999, help="per update")
    p.add_argument("--expert", default="ave:hard")
    p.add_argument("--shaping", type=float, default=0.0)
    p.add_argument("--draw-score-weight", type=float, default=0.0)
    p.add_argument("--max-rounds", type=int, default=80)
    p.add_argument("--max-commands-per-turn", type=int, default=200)
    p.add_argument("--maps", default=None)
    p.add_argument("--save-every", type=int, default=10)
    p.add_argument("--snapshot-every", type=int, default=25, help="self-play: updates between snapshots")
    p.add_argument("--pool-size", type=int, default=10)
    p.add_argument("--latest-prob", type=float, default=0.5,
                   help="self-play: chance an episode is against the current policy, not a snapshot")
    p.add_argument("--channels", type=int, default=64)
    p.add_argument("--blocks", type=int, default=4)
    p.add_argument("--device", default=None)
    p.add_argument("--seed", type=int, default=0)
    args = p.parse_args(argv)

    selfplay = args.opponent == "self"
    config = {
        "seats": ["agent", "agent"] if selfplay else ["agent", args.opponent],
        "max_rounds": args.max_rounds,
        "max_commands_per_turn": args.max_commands_per_turn,
        "shaping": args.shaping,
        "draw_score_weight": args.draw_score_weight,
    }
    if args.expert_coef > 0:
        config["expert"] = args.expert
    if args.maps:
        config["maps"] = args.maps.split(",")
    os.makedirs(args.out, exist_ok=True)
    device = M.pick_device(args.device)
    rng = random.Random(args.seed)
    torch.manual_seed(args.seed)
    env = VecEnv(config, num_envs=args.envs, seed=args.seed * 1_000_003 + 17)

    last = os.path.join(args.out, "last.pt")
    start, pool_states = 0, []
    if args.resume:
        net, ckpt = M.load(last, device)
        start, pool_states = ckpt["update"], ckpt.get("pool", [])
        args.expert_coef = ckpt.get("expert_coef", args.expert_coef)
    elif args.init:
        net, _ = M.load(args.init, device)
    else:
        net = M.Policy(env.spec, channels=args.channels, blocks=args.blocks).to(device)
    opt = torch.optim.Adam(net.parameters(), lr=args.lr, eps=1e-5)
    if args.resume:
        opt.load_state_dict(ckpt["opt"])
    critic_opt = torch.optim.Adam(net.value.parameters(), lr=args.lr, eps=1e-5)
    if selfplay and not pool_states:
        pool_states.append(copy.deepcopy(net.state_dict()))

    def pool_model(k: int) -> M.Policy:
        m = M.Policy(net.spec, **net.hparams).to(device)
        m.load_state_dict(pool_states[k])
        m.eval()
        return m

    pool = [pool_model(k) for k in range(len(pool_states))]
    n = env.num_envs
    learner_seat = [0] * n
    opponent = [None] * n  # self-play: None for the live policy, else a pool index
    open_tr: list[dict | None] = [None] * n
    complete: list[list[dict]] = [[] for _ in range(n)]
    results = deque(maxlen=200)  # 1 win, 0 draw, -1 loss, for the learner
    lengths = deque(maxlen=200)
    stats_sum = {"hidden_refusals": 0, "forced_end_turns": 0, "ai_failures": 0, "agent_commands": 0}
    log = open(os.path.join(args.out, "log.jsonl"), "a")

    def new_episode(i: int, o: dict):
        learner_seat[i] = rng.randrange(2) if selfplay else o["seat"]
        if selfplay:
            opponent[i] = None if rng.random() < args.latest_prob else rng.randrange(len(pool))

    obs = env.reset()
    for i, o in enumerate(obs):
        new_episode(i, o)

    for update in range(start + 1, args.updates + 1):
        t0 = time.time()
        collected = 0
        net.eval()
        while collected < args.steps * n:
            for i, o in enumerate(obs):
                end = o["ended"]
                if end is None:
                    continue
                me = learner_seat[i]
                if open_tr[i] is not None:
                    tr = open_tr[i]
                    tr["reward"] += end["rewards"][me]
                    tr["next_value"], tr["done"] = 0.0, True
                    complete[i].append(tr)
                    open_tr[i] = None
                w = end["winner"]
                results.append(0 if w is None else (1 if w == me else -1))
                lengths.append(end["rounds"])
                for k in stats_sum:
                    stats_sum[k] += end["stats"][k]
                new_episode(i, o)

            actions = np.zeros(n, np.int64)
            mine = [i for i in range(n) if obs[i]["seat"] == learner_seat[i]]
            if mine:
                a, logp, v = M.act(net, [obs[i] for i in mine], device)
                for j, i in enumerate(mine):
                    o = obs[i]
                    if open_tr[i] is not None:
                        tr = open_tr[i]
                        tr["reward"] += o["reward"]
                        tr["next_value"], tr["done"] = float(v[j]), False
                        complete[i].append(tr)
                    open_tr[i] = {"obs": o, "action": int(a[j]), "logp": float(logp[j]),
                                  "value": float(v[j]), "reward": 0.0, "expert": int(o["expert"])}
                    actions[i] = a[j]
                collected += len(mine)
            others = [i for i in range(n) if obs[i]["seat"] != learner_seat[i]]
            groups: dict = {}
            for i in others:
                groups.setdefault(opponent[i], []).append(i)
            for k, idx in groups.items():
                m = net if k is None else pool[k]
                a, _, _ = M.act(m, [obs[i] for i in idx], device)
                actions[idx] = a
            obs = env.step(actions)

        batch = []
        for i in range(n):
            gae(complete[i], args.gamma, args.lam)
            batch.extend(complete[i])
            complete[i] = []
        collect_s = time.time() - t0
        if not batch:
            continue
        adv = np.array([tr["adv"] for tr in batch], np.float32)
        adv = (adv - adv.mean()) / (adv.std() + 1e-8)
        for tr, a_ in zip(batch, adv):
            tr["adv_n"] = float(a_)

        net.train()
        sums = {"policy": 0.0, "value": 0.0, "entropy": 0.0, "expert": 0.0, "kl": 0.0, "clipfrac": 0.0}
        count = 0
        warmup = update <= args.critic_warmup
        for _ in range(args.epochs):
            if args.target_kl is not None and count and sums["kl"] / count > args.target_kl:
                break
            rng.shuffle(batch)
            for s in range(0, len(batch), args.minibatch):
                mb = batch[s:s + args.minibatch]
                b = M.collate([tr["obs"] for tr in mb], device)
                logits, value = net(b)
                dist = torch.distributions.Categorical(logits=logits)
                act_t = torch.tensor([tr["action"] for tr in mb], device=device)
                old = torch.tensor([tr["logp"] for tr in mb], device=device)
                adv_t = torch.tensor([tr["adv_n"] for tr in mb], device=device)
                ret = torch.tensor([tr["ret"] for tr in mb], device=device)
                logp = dist.log_prob(act_t)
                ratio = torch.exp(logp - old)
                pl = -torch.min(ratio * adv_t, ratio.clamp(1 - args.clip, 1 + args.clip) * adv_t).mean()
                vl = F.mse_loss(value, ret)
                ent = dist.entropy().mean()
                loss = pl + args.vf_coef * vl - args.ent_coef * ent
                exp_t = torch.tensor([tr["expert"] for tr in mb], device=device)
                has = exp_t >= 0
                el = torch.zeros((), device=device)
                if args.expert_coef > 0 and has.any():
                    el = F.cross_entropy(logits[has], exp_t[has])
                    loss = loss + args.expert_coef * el
                if warmup:
                    # Only the value head learns, so the policy keeps its starting behaviour.
                    critic_opt.zero_grad()
                    vl.backward()
                    torch.nn.utils.clip_grad_norm_(net.value.parameters(), 0.5)
                    critic_opt.step()
                else:
                    opt.zero_grad()
                    loss.backward()
                    torch.nn.utils.clip_grad_norm_(net.parameters(), 0.5)
                    opt.step()
                with torch.no_grad():
                    sums["kl"] += (old - logp).mean().item()
                    sums["clipfrac"] += ((ratio - 1).abs() > args.clip).float().mean().item()
                sums["policy"] += pl.item()
                sums["value"] += vl.item()
                sums["entropy"] += ent.item()
                sums["expert"] += el.item()
                count += 1
        args.expert_coef *= args.expert_decay

        r = list(results)
        row = {
            "update": update,
            "decisions": len(batch),
            "episodes": len(r),
            "win_rate": (sum(x == 1 for x in r) / len(r)) if r else None,
            "draw_rate": (sum(x == 0 for x in r) / len(r)) if r else None,
            "mean_rounds": float(np.mean(lengths)) if lengths else None,
            **{k: v / max(count, 1) for k, v in sums.items()},
            "expert_coef": args.expert_coef,
            **stats_sum,
            "collect_s": round(collect_s, 1),
            "update_s": round(time.time() - t0 - collect_s, 1),
        }
        log.write(json.dumps(row) + "\n")
        log.flush()
        wr = "-" if row["win_rate"] is None else f"{row['win_rate']:.2f}"
        print(f"update {update}: {len(batch)} decisions, win rate {wr} over the last {len(r)} episodes, "
              f"entropy {row['entropy']:.2f}, value loss {row['value']:.3f}, kl {row['kl']:.4f}, "
              f"{row['collect_s']} + {row['update_s']} s", flush=True)

        if selfplay and update % args.snapshot_every == 0:
            pool_states.append(copy.deepcopy(net.state_dict()))
            if len(pool_states) > args.pool_size:
                pool_states.pop(1)  # keep the first (the starting policy) for variety
            pool[:] = [pool_model(k) for k in range(len(pool_states))]
            for i in range(n):
                if opponent[i] is not None and opponent[i] >= len(pool):
                    opponent[i] = None
        if update % args.save_every == 0 or update == args.updates:
            extra = {"kind": "ppo", "update": update, "opt": opt.state_dict(),
                     "expert_coef": args.expert_coef, "config": config}
            if selfplay:
                extra["pool"] = pool_states
            M.save(last, net, extra)
            M.save(os.path.join(args.out, f"policy-{update:05d}.pt"), net, {"kind": "ppo", "update": update})
    print(f"written: {last}")


if __name__ == "__main__":
    main()
