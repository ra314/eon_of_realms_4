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
    p.add_argument("--victory", default="conquest", help="conquest, wonder or time_limit")
    p.add_argument("--age", default="dark", help="starting age: dark, feudal, castle or imperial")
    p.add_argument("--fog", default="on", help="fog of war: on, off or random (per episode)")
    p.add_argument("--blackmap", default="on", help="blackmap: on, off or random (per episode)")
    p.add_argument("--maps", default=None)
    p.add_argument("--seed", type=int, default=12345)
    p.add_argument("--device", default=None)
    args = p.parse_args(argv)
    if args.checkpoint is None and args.expert is None:
        raise SystemExit("give a checkpoint, or --expert to measure the scripted AI")

    device = M.pick_device(args.device)
    net = None
    if args.checkpoint:
        net, _ = M.load(args.checkpoint, device)
        net.eval()
    # The environment gives the checkpoint the observations it was trained on.
    spec = net.spec if net else {}
    config = {"seats": ["agent", args.opponent], "max_rounds": args.max_rounds,
              "victory": args.victory, "age": args.age, "fog_of_war": args.fog, "blackmap": args.blackmap,
              "score_globals": bool(spec.get("score_globals")), "mode_globals": bool(spec.get("mode_globals")),
              "option_globals": bool(spec.get("option_globals")),
              "obs_size": spec.get("size", 32), "obs_version": spec.get("version", 1 if net else 2)}
    if args.expert:
        config["expert"] = args.expert
    if args.maps:
        config["maps"] = args.maps.split(",")
    env = VecEnv(config, num_envs=args.envs, seed=args.seed)

    wins = losses = draws = 0
    rounds, margins, stats = [], [], {}
    by_case = {}  # (map, starting side, turn order) -> [wins, losses, draws]
    obs = env.reset()
    seat = [o["seat"] for o in obs]
    while wins + losses + draws < args.episodes:
        for i, o in enumerate(obs):
            end = o["ended"]
            if end is not None:
                w = end["winner"]
                r = 2 if w is None else (0 if w == seat[i] else 1)
                wins, losses, draws = wins + (r == 0), losses + (r == 1), draws + (r == 2)
                order = "first" if seat[i] == 0 else "second"  # seat 0 moves first
                case = (end["map"], f"side {end['positions'][seat[i]] + 1}", order)
                by_case.setdefault(case, [0, 0, 0])[r] += 1
                rounds.append(end["rounds"])
                sc = end["scores"]
                margins.append(sc[seat[i]] - max(x for k, x in enumerate(sc) if k != seat[i]))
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
          f"points {points:.3f} ± {margin:.3f}; mean {np.mean(rounds):.1f} rounds; "
          f"mean score margin {np.mean(margins):+.0f}")
    for case, (cw, cl, cd) in sorted(by_case.items()):
        k = cw + cl + cd
        print(f"  {' '.join(case)}: W {cw / k:.0%} L {cl / k:.0%} D {cd / k:.0%} ({k} games)")
    print("stats:", stats)


if __name__ == "__main__":
    main()
