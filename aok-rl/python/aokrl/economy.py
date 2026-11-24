"""Measures how fast each side builds its economy: a checkpoint (or a scripted AI as the agent)
against a scripted AI, on model 1's maps, Dark Age conquest games.

    python -m aokrl.economy runs/saved/model1-lowlr2-u00075-elo2002.pt --opponent ai:ave:hard --episodes 48
    python -m aokrl.economy --expert ave:hard --opponent ai:ave:hard --episodes 48   # the scripted AI as reference

Prints, for the agent and the opponent, means at the start of their own turns 5, 10, 15 and 20 of: income, villagers,
farms + mills + mines, buildings 6+ tiles from home, the farthest building, techs; and the
agent's results. `--out FILE` also writes every game's trace (JSON lines). Uses the environment's
per-round trace (`Outcome::trace`, aok-rl/PLAN-superhuman.md Phase 0 follow-up).
"""

from __future__ import annotations

import argparse
import json
import os

import numpy as np

from . import model as M
from .benchmark import legacy_maps
from .env import VecEnv

ROUNDS = (5, 10, 15, 20)
FIELDS = ("income", "villagers", "eco", "far_buildings", "max_building_distance", "techs", "military")


def row_values(r: dict) -> dict:
    v = {k: r[k] for k in FIELDS if k in r}
    v["eco"] = r["farms"] + r["mills"] + r["mines"]
    return v


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("checkpoint", nargs="?", default=None)
    p.add_argument("--expert", default=None, help="PERSONALITY:DIFFICULTY: the scripted AI plays the agent seat")
    p.add_argument("--opponent", default="ai:ave:hard")
    p.add_argument("--episodes", type=int, default=48)
    p.add_argument("--envs", type=int, default=os.cpu_count() or 4)
    p.add_argument("--maps", default=None, help="comma-separated; default: model 1's maps")
    p.add_argument("--fog", default="off")
    p.add_argument("--max-rounds", type=int, default=60)
    p.add_argument("--seed", type=int, default=777)
    p.add_argument("--device", default=None)
    p.add_argument("--out", default=None)
    args = p.parse_args(argv)
    if args.checkpoint is None and args.expert is None:
        raise SystemExit("give a checkpoint, or --expert")

    device = M.pick_device(args.device)
    net = None
    if args.checkpoint:
        net, _ = M.load(args.checkpoint, device)
        net.eval()
    spec = net.spec if net else {}
    maps = args.maps.split(",") if args.maps else list(legacy_maps())
    config = {"seats": ["agent", args.opponent], "max_rounds": args.max_rounds, "victory": "conquest",
              "age": "dark", "fog_of_war": args.fog, "blackmap": args.fog, "maps": [f"{m}@dark" for m in maps],
              "score_globals": bool(spec.get("score_globals")), "mode_globals": bool(spec.get("mode_globals")),
              "option_globals": bool(spec.get("option_globals")),
              "obs_size": spec.get("size", 32), "obs_version": spec.get("version", 2)}
    if args.expert:
        config["expert"] = args.expert
    env = VecEnv(config, num_envs=args.envs, seed=args.seed)

    games = []
    obs = env.reset()
    seat = [o["seat"] for o in obs]
    out = open(args.out, "w") if args.out else None
    while len(games) < args.episodes:
        for i, o in enumerate(obs):
            end = o["ended"]
            if end is None:
                continue
            me = seat[i]
            trace = json.loads(end["trace"])
            w = end["winner"]
            g = {"map": end["map"], "rounds": end["rounds"], "agent": me, "first": end.get("first", 0),
                 "result": "draw" if w is None else ("win" if w == me else "loss"), "trace": trace}
            games.append(g)
            if out:
                out.write(json.dumps(g) + "\n")
            seat[i] = o["seat"]
        if net is None:
            actions = [-1] * env.num_envs
        else:
            actions, _, _ = M.act(net, obs, device)
        obs = env.step(actions)

    who = args.checkpoint or f"expert {args.expert}"
    res = {k: sum(g["result"] == k for g in games) for k in ("win", "loss", "draw")}
    print(f"{who} vs {args.opponent}, {len(games)} games, fog {args.fog}: "
          f"{res['win']} wins, {res['loss']} losses, {res['draw']} draws; "
          f"mean {np.mean([g['rounds'] for g in games]):.1f} rounds")
    for side, label in ((True, "agent"), (False, "opponent")):
        print(f"  {label}:")
        for r in ROUNDS:
            # A row is taken when the round number changes, after the first mover's turn start
            # and before the second's: the second mover's own turn-r state is in row r + 1.
            vals = [row_values(t) for g in games for t in g["trace"]
                    if (t["player"] == g["agent"]) == side
                    and t["round"] == r + (t["player"] != g.get("first", 0))]
            if not vals:
                continue
            means = "  ".join(f"{k} {np.mean([v[k] for v in vals]):6.1f}" for k in FIELDS)
            print(f"    round {r:>2} ({len(vals):>3} games): {means}")


if __name__ == "__main__":
    main()
