"""Plays a checkpoint against the scripted AI and reports its results.

    python -m aokrl.evaluate runs/ppo/last.pt --opponent ai:ave:hard --episodes 100

`--opponent expert` instead plays the scripted AI in the agent's seat too, which measures the
expert itself as a reference.
"""

from __future__ import annotations

import argparse
import math
import os

import numpy as np

from . import model as M
from .env import VecEnv


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("checkpoint", nargs="?", default=None)
    p.add_argument("--opponent", default="ai:ave:hard")
    p.add_argument("--episodes", type=int, default=100)
    p.add_argument("--envs", type=int, default=os.cpu_count() or 4)
    p.add_argument("--greedy", action="store_true", help="always take the most likely action")
    p.add_argument("--expert", default=None,
                   help="PERSONALITY:DIFFICULTY: play the scripted AI as the agent (a reference)")
    p.add_argument("--max-rounds", type=int, default=80)
    p.add_argument("--maps", default=None)
    p.add_argument("--seed", type=int, default=12345)
    p.add_argument("--device", default=None)
    args = p.parse_args(argv)
    if args.checkpoint is None and args.expert is None:
        raise SystemExit("give a checkpoint, or --expert to measure the scripted AI")

    config = {"seats": ["agent", args.opponent], "max_rounds": args.max_rounds}
    if args.expert:
        config["expert"] = args.expert
    if args.maps:
        config["maps"] = args.maps.split(",")
    env = VecEnv(config, num_envs=args.envs, seed=args.seed)
    device = M.pick_device(args.device)
    net = None
    if args.checkpoint:
        net, _ = M.load(args.checkpoint, device)
        net.eval()

    wins = losses = draws = 0
    rounds, stats = [], {}
    obs = env.reset()
    seat = [o["seat"] for o in obs]
    while wins + losses + draws < args.episodes:
        for i, o in enumerate(obs):
            end = o["ended"]
            if end is not None:
                w = end["winner"]
                if w is None:
                    draws += 1
                elif w == seat[i]:
                    wins += 1
                else:
                    losses += 1
                rounds.append(end["rounds"])
                for k, v in end["stats"].items():
                    stats[k] = stats.get(k, 0) + v
                seat[i] = o["seat"]
        if net is None:
            actions = [-1] * env.num_envs
        else:
            actions, _, _ = M.act(net, obs, device, greedy=args.greedy)
        obs = env.step(actions)

    n = wins + losses + draws
    points = (wins + 0.5 * draws) / n
    margin = 1.96 * math.sqrt(points * (1 - points) / n)
    print(f"{n} episodes vs {args.opponent}: {wins} wins, {losses} losses, {draws} draws; "
          f"points {points:.3f} ± {margin:.3f}; mean {np.mean(rounds):.1f} rounds")
    print("stats:", stats)


if __name__ == "__main__":
    main()
