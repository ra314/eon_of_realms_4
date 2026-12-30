"""Offline Fog-Honest K=8 self-play trace collector with 32-turn memory recording.

Used for:
1. Step A (`scratch7` warm-start): generate ~250-300 self-play games across all 8 maps × 3 modes ×
   4 ages using `model1-lowlr2-u00075-elo2002.pt` + its critic under Fog-Honest K=8, recording
   32-turn fog-honest memory histories and filtering to high-value turns (`V(K=8) > V(greedy)` or
   winning side) for soft BC initialization of `PolicyV4`.
2. Periodic big-batch offline K=8 distillation (`100-200` self-play K=8 games of `PolicyV4` using
   its fog-honest value head, filtering `V(K=8) > V(greedy)` for KL-regularized distillation).

By default (`--per-map`), runs each map in its own homogeneous single-shape `VecEnv` so every GPU
forward pass batches all `envs * K` branches at one exact `(H, W)` with exact map stratification.

    python -m aokrl.collect_k8 \\
        --policy runs/saved/model1-lowlr2-u00075-elo2002.pt \\
        --critic runs/model1-lowlr2/train/critic-last.pt \\
        --episodes 280 --out runs/scratch7-v4/warmstart_data
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import time
from typing import Any

import numpy as np
import torch

from . import model as M
from .actors import is_packed, pack, unpack
from .env import VecEnv
from .memory import MEM_DIM, MEM_LEN, TurnMemoryBank, obs_round
from .search import TurnSearchPolicy

DEFAULT_MAPS = (
    "archipelago_small,high_pass,bridge,germania,black_forest,arabia,bridges_large,asia_major"
)
DEFAULT_MAP_MAX_ROUNDS = "150,150,150,180,180,200,200,200"


def save_k8_shard(path: str, samples: list[dict[str, Any]]) -> None:
    """Save K=8 decision samples with 32-turn memory histories into a compressed .npz.

    Accepts either raw or zlib-packed observation dicts (`aokrl.actors.pack`).
    """
    obs = [unpack(s["obs"]) if is_packed(s["obs"]) else s["obs"] for s in samples]
    counts = np.array([o["action_ints"].shape[0] for o in obs], np.int64)
    hw = np.array([o["cat"].shape[1:] for o in obs], np.int64)
    if (hw == hw[0]).all():
        boards = {
            "cat": np.stack([o["cat"] for o in obs]),
            "num": np.stack([o["num"] for o in obs]),
        }
    else:
        boards = {
            "cat_flat": np.concatenate([o["cat"].ravel() for o in obs]),
            "num_flat": np.concatenate([o["num"].ravel() for o in obs]),
            "hw": hw,
        }
    mem_hists = [
        o["mem_hist"] if "mem_hist" in o else s["mem_hist"]
        for s, o in zip(samples, obs)
    ]
    mem_lens = [
        int(o["mem_len"]) if "mem_len" in o else int(s["mem_len"])
        for s, o in zip(samples, obs)
    ]
    np.savez_compressed(
        path,
        **boards,
        globals=np.stack([o["globals"] for o in obs]),
        mem_hist=np.stack(mem_hists).astype(np.float16),
        mem_len=np.array(mem_lens, np.int16),
        action_ints=np.concatenate([o["action_ints"] for o in obs]),
        action_floats=np.concatenate([o["action_floats"] for o in obs]),
        action_offsets=np.concatenate([[0], np.cumsum(counts)]),
        expert=np.array([s["action"] for s in samples], np.int64),
        ret=np.array([s["ret"] for s in samples], np.float32),
        val_gain=np.array([s["val_gain"] for s in samples], np.float32),
    )


def main(argv=None) -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--policy", required=True, help="checkpoint used to generate K=8 self-play games")
    p.add_argument("--critic", default=None, help="optional critic checkpoint for K=8 value evaluation")
    p.add_argument("--fog-value-source", default="auto", choices=("auto", "critic", "policy", "blend"))
    p.add_argument("--out", required=True, help="output directory for shard-*.npz files")
    p.add_argument("--episodes", type=int, default=280)
    p.add_argument("--envs", type=int, default=36)
    p.add_argument("--k", type=int, default=8)
    p.add_argument("--reply-turns", type=int, default=1)
    p.add_argument("--temp", type=float, default=1.0)
    p.add_argument("--root-explore", type=int, default=2)
    p.add_argument("--counterfactual", action=argparse.BooleanOptionalAction, default=False,
                   help="1-deviation + greedy-completion counterfactual K=8 branches for noise-free distillation")
    p.add_argument("--max-replans-per-turn", type=int, default=1)
    p.add_argument("--maps", default=DEFAULT_MAPS)
    p.add_argument("--map-max-rounds", default=DEFAULT_MAP_MAX_ROUNDS)
    p.add_argument("--victory", default="conquest,wonder,time_limit")
    p.add_argument("--age", default="dark,feudal,castle,imperial")
    p.add_argument("--fog", default="random", choices=("on", "off", "random"))
    p.add_argument("--blackmap", default="off", choices=("on", "off", "random"))
    p.add_argument("--random-options", default="heroes,specials")
    p.add_argument("--max-rounds", type=int, default=150)
    p.add_argument("--uncapped-modes", action=argparse.BooleanOptionalAction, default=False)
    p.add_argument("--deadlock-rounds", type=int, default=60)
    p.add_argument("--draw-reward", type=float, default=-0.60)
    p.add_argument("--speed-reward", type=float, default=0.25)
    p.add_argument("--filter-mode", default="high_value", choices=("high_value", "gain_only", "all"),
                   help="high_value: V(K=8)>V(greedy) or winning side; gain_only: V(K=8)>min_gain; all: keep all")
    p.add_argument("--min-val-gain", type=float, default=0.0)
    p.add_argument("--per-map", action=argparse.BooleanOptionalAction, default=True,
                   help="run one homogeneous map batch at a time for 100%% single-shape GPU batching")
    p.add_argument("--shard-size", type=int, default=16000)
    p.add_argument("--env-threads", type=int, default=8)
    p.add_argument("--chunk", type=int, default=256)
    p.add_argument("--seed", type=int, default=7001)
    p.add_argument("--device", default=None)
    args = p.parse_args(argv)

    os.makedirs(args.out, exist_ok=True)
    device = M.pick_device(args.device)
    net, _ = M.load(args.policy, device)
    net.eval()
    critic = M.load(args.critic, device)[0].eval() if args.critic else None
    if args.fog_value_source == "auto":
        fvs = "policy" if (getattr(net, "hparams", {}).get("arch") == "v4" or critic is None) else "critic"
    else:
        fvs = args.fog_value_source

    maps = [m.strip() for m in args.maps.split(",") if m.strip()]
    map_max_rounds = [int(x) for x in args.map_max_rounds.split(",") if x.strip()]
    if len(map_max_rounds) < len(maps):
        map_max_rounds = map_max_rounds + [args.max_rounds] * (len(maps) - len(map_max_rounds))

    if args.per_map and len(maps) > 1:
        base_n = args.episodes // len(maps)
        rem = args.episodes % len(maps)
        groups = [
            ([m], [mr], base_n + (1 if idx < rem else 0), args.seed + idx * 997)
            for idx, (m, mr) in enumerate(zip(maps, map_max_rounds))
            if base_n + (1 if idx < rem else 0) > 0
        ]
    else:
        groups = [(maps, map_max_rounds, args.episodes, args.seed)]

    searcher = TurnSearchPolicy(
        net,
        critic,
        device,
        k=args.k,
        reply_turns=args.reply_turns,
        temp=args.temp,
        diverse_macro=True,
        root_explore=args.root_explore,
        select_temp=0.0,
        fog_honest=True,
        max_replans_per_turn=args.max_replans_per_turn,
        fog_value_source=fvs,
        search_threads=args.env_threads,
        chunk=args.chunk,
        counterfactual=args.counterfactual,
    )

    print(
        f"collect_k8: policy={os.path.basename(args.policy)} critic={os.path.basename(args.critic) if args.critic else 'none'} "
        f"fvs={fvs} K={args.k} envs={args.envs} target={args.episodes} groups={len(groups)} "
        f"filter={args.filter_mode} cf={args.counterfactual} root_exp={args.root_explore} "
        f"replans={args.max_replans_per_turn} uncapped={args.uncapped_modes} device={device}",
        flush=True,
    )

    ready: list[dict[str, Any]] = []
    episodes = 0
    shards = 0
    saved_total = 0
    raw_total = 0
    wins = draws = 0
    rounds_list: list[int] = []
    blds_list: list[int] = []
    map_counts = collections.Counter()
    t0 = time.time()

    def flush_ready(force: bool = False):
        nonlocal ready, shards, saved_total
        while len(ready) >= args.shard_size or (force and ready):
            take = min(len(ready), args.shard_size)
            sp = os.path.join(args.out, f"shard-{args.seed}-{shards:04d}.npz")
            save_k8_shard(sp, ready[:take])
            ready = ready[take:]
            saved_total += take
            shards += 1

    with torch.no_grad():
        for g_idx, (g_maps, g_max_r, g_target, g_seed) in enumerate(groups):
            g_label = g_maps[0] if len(g_maps) == 1 else f"mixed({len(g_maps)})"
            n_envs = max(1, min(args.envs, g_target))
            cfg: dict[str, Any] = {
                "seats": ["agent", "agent"],
                "maps": g_maps,
                "map_max_rounds": g_max_r,
                "victory": args.victory,
                "age": args.age,
                "fog_of_war": args.fog,
                "blackmap": args.blackmap,
                "random_options": args.random_options,
                "max_rounds": g_max_r[0],
                "uncapped_modes": bool(args.uncapped_modes),
                "deadlock_rounds": args.deadlock_rounds,
                "draw_reward": args.draw_reward,
                "speed_reward": args.speed_reward,
                "shuffle_seats": True,
                "obs_version": 2,
                "score_globals": True,
                "mode_globals": True,
                "option_globals": True,
                "critic_full": bool(critic is not None),
            }
            envs = [
                VecEnv(cfg, num_envs=1, seed=g_seed + i * 1009, threads=1)
                for i in range(n_envs)
            ]
            searcher.clear()
            mem_bank = TurnMemoryBank(mem_len=MEM_LEN, mem_dim=MEM_DIM)
            pending: list[list[dict[str, Any]]] = [[] for _ in range(n_envs)]
            bld_per_env: list[int] = [0] * n_envs
            g_done = 0
            last_hb = time.time()
            gt0 = time.time()

            print(
                f"  [group {g_idx+1}/{len(groups)}] map={g_label} max_r={g_max_r[0]} envs={n_envs} target={g_target}...",
                flush=True,
            )

            obs = [e.reset()[0] for e in envs]

            def _record_and_step(i: int, a: int) -> bool:
                nonlocal g_done, episodes, wins, draws, raw_total
                o = obs[i]
                seat = int(o["seat"])
                ai = o["action_ints"]
                if int(ai[a, 0]) == 5:
                    bld_per_env[i] += 1
                mem_obj = mem_bank.get(i, seat)
                h_snap, m_len = mem_obj.observe(o)
                gain = searcher.last_gain(envs[i], 0)
                obs_packed = pack(
                    {
                        "cat": o["cat"],
                        "num": o["num"],
                        "globals": o["globals"],
                        "action_ints": ai,
                        "action_floats": o["action_floats"],
                        "mem_hist": h_snap,
                        "mem_len": m_len,
                    },
                    full=False,
                    mem_packed=mem_obj.packed_hist(),
                )
                pending[i].append({
                    "obs": obs_packed,
                    "action": int(a),
                    "seat": seat,
                    "val_gain": float(gain),
                })
                mem_bank.on_action(i, o, int(a))
                nxt = envs[i].step([int(a)])[0]
                obs[i] = nxt
                end = nxt["ended"]
                if end is not None:
                    g_done += 1
                    episodes += 1
                    winner = end["winner"]
                    rewards = end["rewards"]
                    if winner is None:
                        draws += 1
                    else:
                        wins += 1
                    rounds_list.append(int(end["rounds"]))
                    blds_list.append(bld_per_env[i])
                    map_counts[end["map"]] += 1

                    ep_tr = pending[i]
                    pending[i] = []
                    bld_per_env[i] = 0
                    mem_bank.reset_env(i)
                    searcher.reset_env(id(envs[i]), 0)

                    for rec in ep_tr:
                        raw_total += 1
                        s_i = rec["seat"]
                        g_i = rec["val_gain"]
                        is_win = winner is not None and int(winner) == s_i
                        if args.filter_mode == "all":
                            keep = True
                        elif args.filter_mode == "gain_only":
                            keep = g_i > args.min_val_gain
                        else:
                            keep = (g_i > args.min_val_gain) or is_win
                        if keep:
                            rec["ret"] = float(rewards[s_i])
                            ready.append(rec)

                    flush_ready(force=False)
                    return True
                return False

            while g_done < g_target:
                # Phase 1 (ZERO GPU): drain ALL cached mid-turn actions across every env until
                # all `n_envs` slots are parked at turn boundaries (or fog-surprise replans).
                progressed = True
                while progressed and g_done < g_target:
                    progressed = False
                    for i in range(n_envs):
                        if g_done >= g_target:
                            break
                        a_cached = searcher.try_cached_action(envs[i], 0, obs[i])
                        if a_cached is not None:
                            _record_and_step(i, a_cached)
                            progressed = True

                if g_done >= g_target:
                    break

                now = time.time()
                if now - last_hb >= 30.0:
                    last_hb = now
                    cur_rds = [obs_round(o) for o in obs]
                    mr = float(np.mean(rounds_list)) if rounds_list else 0.0
                    mb = float(np.mean(blds_list)) if blds_list else 0.0
                    st = searcher.stats
                    print(
                        f"  [hb {g_label}] ep {episodes}/{args.episodes} (grp {g_done}/{g_target}) | "
                        f"live_r={np.mean(cur_rds):.1f} (max {max(cur_rds)}) | "
                        f"done_r={mr:.1f} blds={mb:.1f} kept={saved_total + len(ready):,} "
                        f"turns={st['turns_planned']} gain={st['mean_val_gain']:+.4f} "
                        f"({(now - t0)/60:.1f}m)",
                        flush=True,
                    )

                # Phase 2 (100% SYNCHRONIZED FULL-BATCH GPU SEARCH across all `n_envs` slots!)
                items = [(envs[i], 0, obs[i]) for i in range(n_envs)]
                acts = searcher.act_multi(items)
                for i, a in enumerate(acts):
                    if g_done >= g_target:
                        break
                    _record_and_step(i, int(a))

            flush_ready(force=False)
            mr = float(np.mean(rounds_list)) if rounds_list else 0.0
            mb = float(np.mean(blds_list)) if blds_list else 0.0
            keep_pct = (saved_total + len(ready)) / max(raw_total, 1)
            print(
                f"  [done {g_label}] ep {episodes}/{args.episodes} ({(time.time()-gt0)/60:.1f}m grp, {(time.time()-t0)/60:.1f}m tot): "
                f"W={wins} D={draws} mean_rds={mr:.1f} blds/game={mb:.1f} "
                f"kept={saved_total + len(ready):,} ({keep_pct:.1%}) shards={shards}",
                flush=True,
            )

    flush_ready(force=True)
    elapsed = time.time() - t0
    summary = {
        "policy": args.policy,
        "critic": args.critic,
        "fog_value_source": fvs,
        "k": args.k,
        "counterfactual": bool(args.counterfactual),
        "root_explore": int(args.root_explore),
        "episodes": episodes,
        "wins": wins,
        "draws": draws,
        "mean_rounds": round(float(np.mean(rounds_list)), 2) if rounds_list else 0.0,
        "mean_buildings_per_game": round(float(np.mean(blds_list)), 2) if blds_list else 0.0,
        "raw_decisions": raw_total,
        "kept_decisions": saved_total,
        "keep_rate": round(saved_total / max(raw_total, 1), 4),
        "shards": shards,
        "maps": dict(map_counts),
        "search_stats": searcher.stats,
        "elapsed_s": round(elapsed, 1),
    }
    with open(os.path.join(args.out, "summary.json"), "w") as fp:
        json.dump(summary, fp, indent=2)
    print(
        f"DONE collect_k8: {episodes} episodes, {saved_total:,} kept / {raw_total:,} raw decisions "
        f"in {shards} shards, mean_blds/game={summary['mean_buildings_per_game']:.1f}, "
        f"elapsed={elapsed/60:.1f}m",
        flush=True,
    )


if __name__ == "__main__":
    main()
