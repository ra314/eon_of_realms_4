"""Records the scripted AI playing, as imitation-learning data.

Every agent seat is played by the scripted expert (`step(-1)`); each decision is saved with the
expert's choice and the seat's final reward (the value target). Shards are compressed .npz files
of `--shard-size` decisions.

    python -m aokrl.collect --episodes 200 --out demos
"""

from __future__ import annotations

import argparse
import os
import time
from collections import defaultdict

import numpy as np

from .env import VecEnv


def save_shard(path: str, samples: list[tuple[dict, int, float]]):
    """Boards of one size are stacked (`cat`, `num`); boards of several sizes (version 2) are
    flattened one after another (`cat_flat`, `num_flat`), with each one's `hw`."""
    obs = [s[0] for s in samples]
    counts = np.array([o["action_ints"].shape[0] for o in obs], np.int64)
    hw = np.array([o["cat"].shape[1:] for o in obs], np.int64)
    if (hw == hw[0]).all():
        boards = {"cat": np.stack([o["cat"] for o in obs]), "num": np.stack([o["num"] for o in obs])}
    else:
        boards = {"cat_flat": np.concatenate([o["cat"].ravel() for o in obs]),
                  "num_flat": np.concatenate([o["num"].ravel() for o in obs]), "hw": hw}
    np.savez_compressed(
        path,
        **boards,
        globals=np.stack([o["globals"] for o in obs]),
        action_ints=np.concatenate([o["action_ints"] for o in obs]),
        action_floats=np.concatenate([o["action_floats"] for o in obs]),
        action_offsets=np.concatenate([[0], np.cumsum(counts)]),
        expert=np.array([s[1] for s in samples], np.int64),
        ret=np.array([s[2] for s in samples], np.float32),
    )


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--episodes", type=int, default=100)
    p.add_argument("--out", default="demos")
    p.add_argument("--expert", default="ave:hard", help="PERSONALITY:DIFFICULTY of the scripted expert")
    p.add_argument("--opponent", default="self",
                   help="'self' (both seats are the expert, both recorded) or ai:PERSONALITY:DIFFICULTY")
    p.add_argument("--maps", default=None, help="comma-separated maps (default: the env's five generated styles)")
    p.add_argument("--obs-version", type=int, default=2)
    p.add_argument("--age", default="dark", help="starting ages, comma-separated, one per episode")
    p.add_argument("--victory", default="conquest", help="conquest, wonder, time_limit; comma-separated")
    p.add_argument("--fog", default="on", help="on, off or random")
    p.add_argument("--blackmap", default="on", help="on, off or random")
    p.add_argument("--random-options", default="",
                   help="settings drawn on or off each episode: heroes,specials,garrison,fire,walls,wrap,convert")
    p.add_argument("--option-globals", action="store_true", help="record the match-option features")
    p.add_argument("--max-rounds", type=int, default=80)
    p.add_argument("--envs", type=int, default=os.cpu_count() or 4)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--shard-size", type=int, default=20000)
    args = p.parse_args(argv)

    seats = ["agent", "agent"] if args.opponent == "self" else ["agent", args.opponent]
    config = {"seats": seats, "expert": args.expert, "max_rounds": args.max_rounds,
              "obs_version": args.obs_version, "age": args.age, "victory": args.victory,
              "fog_of_war": args.fog, "blackmap": args.blackmap,
              "score_globals": args.obs_version >= 2, "mode_globals": args.obs_version >= 2,
              "option_globals": args.option_globals, "random_options": args.random_options}
    if args.maps:
        config["maps"] = args.maps.split(",")
    env = VecEnv(config, num_envs=args.envs, seed=args.seed)
    os.makedirs(args.out, exist_ok=True)

    # Decisions of the episodes under way, per env, until their outcome is known.
    pending: dict[int, list[tuple[dict, int, int]]] = defaultdict(list)
    ready: list[tuple[dict, int, float]] = []
    shards = episodes = saved = skipped = 0
    started = time.time()
    obs = env.reset()
    while episodes < args.episodes:
        for i, o in enumerate(obs):
            if o["ended"] is not None:
                rewards = o["ended"]["rewards"]
                ready.extend((x, e, rewards[seat]) for x, e, seat in pending.pop(i, []))
                episodes += 1
                print(f"episode {episodes}: winner {o['ended']['winner']}, {o['ended']['rounds']} rounds, "
                      f"{time.time() - started:.0f} s", flush=True)
            if o["expert"] >= 0:
                pending[i].append((o, o["expert"], o["seat"]))
            else:
                skipped += 1
        while len(ready) >= args.shard_size:
            save_shard(os.path.join(args.out, f"shard-{args.seed}-{shards:04d}.npz"), ready[:args.shard_size])
            ready = ready[args.shard_size:]
            saved += args.shard_size
            shards += 1
        obs = env.step([-1] * env.num_envs)
    if ready:
        save_shard(os.path.join(args.out, f"shard-{args.seed}-{shards:04d}.npz"), ready)
        shards += 1
        saved += len(ready)
    print(f"{episodes} episodes: {saved} decisions in {shards} shards "
          f"({skipped} decisions without an expert match left out)")


if __name__ == "__main__":
    main()
