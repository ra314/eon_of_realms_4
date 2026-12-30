#!/usr/bin/env python3
"""Proxy ELO Ladder Benchmark against the 13-rung `model1` lineage (1369 -> 2002 ELO).

Protocol (PLAN-scratch7-policyv4.md §6):
- Match Rules: `black_forest`, `time_limit`, `max_rounds=200`, `dark` start, Fog of War ON
  (`blackmap=off`), Heroes ON, Civ Specials ON, no experimental options.
- Format: 20 games (10 mirrored seat-swapped pairs, fixed seeds `88000 + p*101 + 7`),
  BOTH sides using Fog-Honest `K=8` (`root_explore=2`, `reply_turns=1`, `fog_honest=True`).
- Surpass Rule: scoring `> 10.0 / 20` (`W > L`) beats that rung.
- Modes:
  * `--climb` (default): starts at `--start-rung` (or next unbeaten rung from `--jsonl`) and
    climbs rung-by-rung until a rung is not beaten or Rung 13 (`2002 ELO`) is surpassed.
  * `--rung N`: evaluates a single specific rung (1..13).
  * Auto-logs every rung result to `--jsonl` and `--progress-md`.

Example:
    .venv/bin/python aok-rl/tools/elo_ladder.py \\
        --policy runs/scratch7-v4/start.pt --update 0 \\
        --climb --jsonl runs/scratch7-v4/elo_ladder.jsonl \\
        --progress-md runs/scratch7-v4/progress.md
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from typing import Any

import numpy as np
import torch

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "aok-rl", "python"))

from aokrl import model as M
from aokrl.env import VecEnv
from aokrl.search import TurnSearchPolicy

# Full 13-Rung `model1` Proxy ELO Ladder (PLAN-scratch7-policyv4.md §6)
LADDER_RUNGS: list[dict[str, Any]] = [
    {"rung": 1,  "elo": 1369, "policy": "runs/saved/model1-u00050-elo1369.pt",        "critic": None,                                        "fvs": "policy"},
    {"rung": 2,  "elo": 1486, "policy": "runs/saved/model1-fine-u00025-elo1486.pt",   "critic": None,                                        "fvs": "policy"},
    {"rung": 3,  "elo": 1600, "policy": "runs/saved/model1-fine-u00050-elo1600.pt",   "critic": None,                                        "fvs": "policy"},
    {"rung": 4,  "elo": 1665, "policy": "runs/saved/model1-league3-u00125-elo1665.pt","critic": None,                                        "fvs": "policy"},
    {"rung": 5,  "elo": 1737, "policy": "runs/saved/model1-critic-u00125-elo1737.pt", "critic": "runs/model1-critic/train/critic-last.pt",   "fvs": "critic"},
    {"rung": 6,  "elo": 1789, "policy": "runs/saved/model1-critic2-u00175-elo1789.pt","critic": "runs/model1-critic2/train/critic-last.pt",  "fvs": "critic"},
    {"rung": 7,  "elo": 1828, "policy": "runs/saved/model1-reward-u00225-elo1828.pt", "critic": "runs/model1-reward/train/critic-last.pt",   "fvs": "critic"},
    {"rung": 8,  "elo": 1853, "policy": "runs/saved/model1-reward-u00325-elo1853.pt", "critic": "runs/model1-reward/train/critic-last.pt",   "fvs": "critic"},
    {"rung": 9,  "elo": 1892, "policy": "runs/saved/model1-replay-u00050-elo1892.pt", "critic": "runs/model1-replay/train/critic-last.pt",   "fvs": "critic"},
    {"rung": 10, "elo": 1935, "policy": "runs/saved/model1-gamma-u00250-elo1935.pt",  "critic": "runs/model1-gamma/train/critic-last.pt",    "fvs": "critic"},
    {"rung": 11, "elo": 1959, "policy": "runs/saved/model1-gamma-u00300-elo1959.pt",  "critic": "runs/model1-gamma/train/critic-last.pt",    "fvs": "critic"},
    {"rung": 12, "elo": 1987, "policy": "runs/saved/model1-lowlr-u00200-elo1987.pt",  "critic": "runs/model1-lowlr/train/critic-last.pt",    "fvs": "critic"},
    {"rung": 13, "elo": 2002, "policy": "runs/saved/model1-lowlr2-u00075-elo2002.pt", "critic": "runs/model1-lowlr2/train/critic-last.pt",   "fvs": "critic"},
]


def _gpu_faults() -> int:
    try:
        r = subprocess.run(
            ["journalctl", "-k", "-b", "--no-pager", "-g", "amdgpu.*page fault"],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, timeout=5,
        )
        return sum("page fault" in l for l in r.stdout.splitlines())
    except Exception:
        return -1


def _abs(rel_or_abs: str | None) -> str | None:
    if rel_or_abs is None:
        return None
    return rel_or_abs if os.path.isabs(rel_or_abs) else os.path.join(ROOT, rel_or_abs)


@torch.no_grad()
def play_rung_match(
    cand_net,
    cand_critic,
    cand_fvs: str,
    rung_spec: dict[str, Any],
    device: torch.device,
    pairs: int = 10,
    k: int = 8,
    root_explore: int = 2,
    reply_turns: int = 1,
) -> dict[str, Any]:
    """Run 2*pairs (default 20) mirrored black_forest Fog-ON K=8 games against one ladder rung."""
    t0 = time.time()
    opp_net, _ = M.load(_abs(rung_spec["policy"]), device)
    opp_net.eval()
    opp_critic = M.load(_abs(rung_spec["critic"]), device)[0].eval() if rung_spec["critic"] else None

    cand_searcher = TurnSearchPolicy(
        cand_net, cand_critic, device,
        k=k, reply_turns=reply_turns, temp=1.0, diverse_macro=True,
        root_explore=root_explore, select_temp=0.0,
        fog_honest=True, max_replans_per_turn=3, fog_value_source=cand_fvs,
    )
    opp_searcher = TurnSearchPolicy(
        opp_net, opp_critic, device,
        k=k, reply_turns=reply_turns, temp=1.0, diverse_macro=True,
        root_explore=root_explore, select_temp=0.0,
        fog_honest=True, max_replans_per_turn=3, fog_value_source=rung_spec["fvs"],
    )

    slots: list[dict[str, Any]] = []
    for p in range(pairs):
        seed = 88000 + p * 101 + 7
        for cand_seat in (0, 1):
            cfg = {
                "seats": ["agent", "agent"],
                "maps": ["black_forest"],
                "victory": "time_limit",
                "max_rounds": 200,
                "age": "dark",
                "fog_of_war": "on",
                "blackmap": "off",
                "heroes": True,
                "civ_specials": True,
                "options": "",
                "shuffle_seats": False,
                "obs_version": 2,
                "score_globals": True,
                "mode_globals": True,
                "option_globals": True,
                "critic_full": False,
            }
            env = VecEnv(cfg, num_envs=1, seed=seed, threads=1)
            obs = env.reset()
            slots.append({
                "seed": seed,
                "cand_seat": cand_seat,
                "env": env,
                "obs": obs,
                "done": False,
                "ended": None,
                "cand_blds": 0,
                "opp_blds": 0,
            })

    while any(not sl["done"] for sl in slots):
        # Drain all cached mid-turn steps first so every GPU search wave is 100% synchronized!
        progressed = True
        while progressed:
            progressed = False
            for si, sl in enumerate(slots):
                if sl["done"]:
                    continue
                o = sl["obs"][0]
                is_cand = int(o["seat"]) == sl["cand_seat"]
                srch = cand_searcher if is_cand else opp_searcher
                a = srch.try_cached_action(sl["env"], 0, o)
                if a is not None:
                    if int(o["action_ints"][a, 0]) == 5:
                        if is_cand:
                            sl["cand_blds"] += 1
                        else:
                            sl["opp_blds"] += 1
                    obs = sl["env"].step([a])
                    sl["obs"] = obs
                    if obs[0]["ended"] is not None:
                        sl["done"] = True
                        sl["ended"] = obs[0]["ended"]
                        cand_searcher.reset_env(id(sl["env"]), 0)
                        opp_searcher.reset_env(id(sl["env"]), 0)
                    progressed = True

        cand_items: list[tuple[Any, int, dict[str, Any]]] = []
        cand_sidxs: list[int] = []
        opp_items: list[tuple[Any, int, dict[str, Any]]] = []
        opp_sidxs: list[int] = []
        for si, sl in enumerate(slots):
            if sl["done"]:
                continue
            o = sl["obs"][0]
            if int(o["seat"]) == sl["cand_seat"]:
                cand_items.append((sl["env"], 0, o))
                cand_sidxs.append(si)
            else:
                opp_items.append((sl["env"], 0, o))
                opp_sidxs.append(si)

        acts: dict[int, int] = {}
        if cand_items:
            c_acts = cand_searcher.act_multi(cand_items)
            for si, a in zip(cand_sidxs, c_acts):
                acts[si] = int(a)
                if int(slots[si]["obs"][0]["action_ints"][a, 0]) == 5:
                    slots[si]["cand_blds"] += 1
        if opp_items:
            o_acts = opp_searcher.act_multi(opp_items)
            for si, a in zip(opp_sidxs, o_acts):
                acts[si] = int(a)
                if int(slots[si]["obs"][0]["action_ints"][a, 0]) == 5:
                    slots[si]["opp_blds"] += 1

        for si, a in acts.items():
            sl = slots[si]
            obs = sl["env"].step([a])
            sl["obs"] = obs
            if obs[0]["ended"] is not None:
                sl["done"] = True
                sl["ended"] = obs[0]["ended"]
                cand_searcher.reset_env(id(sl["env"]), 0)
                opp_searcher.reset_env(id(sl["env"]), 0)

    w = d = l = 0
    cand_scores, opp_scores, margins, rds = [], [], [], []
    cand_blds, opp_blds = [], []
    for sl in slots:
        end = sl["ended"]
        cs = sl["cand_seat"]
        win = end["winner"]
        sc = end.get("scores", [0, 0])
        c_sc, o_sc = int(sc[cs]), int(sc[1 - cs])
        cand_scores.append(c_sc)
        opp_scores.append(o_sc)
        margins.append(c_sc - o_sc)
        rds.append(int(end["rounds"]))
        cand_blds.append(sl["cand_blds"])
        opp_blds.append(sl["opp_blds"])
        if win is None:
            d += 1
        elif int(win) == cs:
            w += 1
        else:
            l += 1

    total_g = w + d + l
    pts = w + 0.5 * d
    surpassed = pts > (total_g / 2.0)  # strictly > 10.0 / 20 (W > L)
    elapsed = time.time() - t0
    return {
        "rung": rung_spec["rung"],
        "rung_elo": rung_spec["elo"],
        "rung_policy": os.path.basename(rung_spec["policy"]),
        "games": total_g,
        "wdl": [w, d, l],
        "score": round(pts, 1),
        "win_rate": round(pts / max(total_g, 1), 4),
        "surpassed": surpassed,
        "mean_cand_score": round(float(np.mean(cand_scores)), 1),
        "mean_opp_score": round(float(np.mean(opp_scores)), 1),
        "mean_margin": round(float(np.mean(margins)), 1),
        "mean_rounds": round(float(np.mean(rds)), 1),
        "mean_cand_blds": round(float(np.mean(cand_blds)), 1),
        "mean_opp_blds": round(float(np.mean(opp_blds)), 1),
        "elapsed_s": round(elapsed, 1),
        "gpu_faults": _gpu_faults(),
    }


def _next_unbeaten_rung(jsonl_path: str | None) -> int:
    if not jsonl_path or not os.path.exists(jsonl_path):
        return 1
    best_rung = 0
    with open(jsonl_path) as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                rec = json.loads(line)
                if rec.get("surpassed"):
                    best_rung = max(best_rung, int(rec["rung"]))
            except Exception:
                continue
    return min(best_rung + 1, len(LADDER_RUNGS))


def _append_progress_md(md_path: str, update: int, policy_name: str, res: dict[str, Any]) -> None:
    os.makedirs(os.path.dirname(md_path) or ".", exist_ok=True)
    header_needed = not os.path.exists(md_path) or os.path.getsize(md_path) == 0
    section_marker = "## Proxy ELO Ladder (`model1` Lineage, Best-of-20 `black_forest` Fog-ON `K=8`)"
    existing = open(md_path).read() if os.path.exists(md_path) else ""
    w, d, l = res["wdl"]
    verdict = "**SURPASSED**" if res["surpassed"] else "not yet"
    ts = time.strftime("%Y-%m-%d %H:%M")
    row = (
        f"| {ts} | `u{update}` | Rung {res['rung']} (**{res['rung_elo']} ELO**) | "
        f"`{w}-{d}-{l}` ({res['score']:.1f}/{res['games']}) | "
        f"`{res['mean_cand_score']:.0f}` vs `{res['mean_opp_score']:.0f}` (`{res['mean_margin']:+.0f}`) | "
        f"`{res['mean_cand_blds']:.1f}` vs `{res['mean_opp_blds']:.1f}` | "
        f"{res['elapsed_s']/60:.1f}m | {verdict} |\n"
    )
    with open(md_path, "a") as f:
        if header_needed:
            f.write("# `scratch7` (`PolicyV4`) Training & ELO Ladder Progress\n\n")
        if section_marker not in existing:
            f.write(f"\n{section_marker}\n\n")
            f.write("| Time | Update | Target Rung | W-D-L (Score) | Mean Score (Margin) | Blds/Game | Time | Result |\n")
            f.write("|---|---|---|---|---|---|---|---|\n")
        f.write(row)


def main(argv=None) -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--policy", required=True, help="candidate policy checkpoint (e.g. PolicyV4)")
    p.add_argument("--critic", default=None, help="optional candidate critic (default: None -> PolicyV4 fog value head)")
    p.add_argument("--fog-value-source", default="auto", choices=("auto", "policy", "critic", "blend"))
    p.add_argument("--update", type=int, default=0, help="training update number for logging")
    p.add_argument("--rung", type=int, default=None, help="evaluate only this specific rung (1..13)")
    p.add_argument("--start-rung", type=int, default=None,
                   help="starting rung for --climb (default: auto from --jsonl, else 1)")
    p.add_argument("--climb", action=argparse.BooleanOptionalAction, default=True,
                   help="climb rung-by-rung while surpassing each rung")
    p.add_argument("--pairs", type=int, default=10, help="mirrored pairs (10 = 20 games)")
    p.add_argument("--k", type=int, default=8)
    p.add_argument("--root-explore", type=int, default=2)
    p.add_argument("--jsonl", default=None, help="optional JSONL log path")
    p.add_argument("--progress-md", default=None, help="optional Markdown progress file to append milestone table")
    p.add_argument("--device", default=None)
    args = p.parse_args(argv)

    device = M.pick_device(args.device)
    cand_net, _ = M.load(_abs(args.policy), device)
    cand_net.eval()
    cand_critic = M.load(_abs(args.critic), device)[0].eval() if args.critic else None
    if args.fog_value_source == "auto":
        cand_fvs = "policy" if (getattr(cand_net, "hparams", {}).get("arch") == "v4" or cand_critic is None) else "critic"
    else:
        cand_fvs = args.fog_value_source

    if args.rung is not None:
        rungs_to_run = [LADDER_RUNGS[args.rung - 1]]
        climb = False
    else:
        start_r = args.start_rung if args.start_rung is not None else _next_unbeaten_rung(args.jsonl)
        start_r = max(1, min(start_r, len(LADDER_RUNGS)))
        rungs_to_run = LADDER_RUNGS[start_r - 1:]
        climb = args.climb

    print(
        f"elo_ladder: candidate={os.path.basename(args.policy)} u{args.update} fvs={cand_fvs} "
        f"K={args.k} pairs={args.pairs} ({2*args.pairs}g/rung) start_rung={rungs_to_run[0]['rung']} "
        f"(ELO {rungs_to_run[0]['elo']}) device={device}",
        flush=True,
    )

    highest_surpassed_elo = None
    results = []
    for rspec in rungs_to_run:
        res = play_rung_match(
            cand_net, cand_critic, cand_fvs, rspec, device,
            pairs=args.pairs, k=args.k, root_explore=args.root_explore,
        )
        res["update"] = args.update
        res["candidate"] = os.path.basename(args.policy)
        res["timestamp"] = time.strftime("%Y-%m-%d %H:%M:%S")
        results.append(res)

        w, d, l = res["wdl"]
        tag = "SURPASSED" if res["surpassed"] else "STOP"
        print(
            f"  Rung {res['rung']:2d} (ELO {res['rung_elo']}): {w}-{d}-{l} "
            f"({res['score']:.1f}/{res['games']}, {res['win_rate']:.1%}) | "
            f"score {res['mean_cand_score']:.0f} vs {res['mean_opp_score']:.0f} ({res['mean_margin']:+.0f}) | "
            f"blds {res['mean_cand_blds']:.1f} vs {res['mean_opp_blds']:.1f} | "
            f"{res['elapsed_s']/60:.1f}m | {res['gpu_faults']} GPU faults [{tag}]",
            flush=True,
        )
        if args.jsonl:
            os.makedirs(os.path.dirname(args.jsonl) or ".", exist_ok=True)
            with open(args.jsonl, "a") as f:
                f.write(json.dumps(res) + "\n")
        if args.progress_md:
            _append_progress_md(args.progress_md, args.update, os.path.basename(args.policy), res)

        if res["surpassed"]:
            highest_surpassed_elo = res["rung_elo"]
            if not climb:
                break
        else:
            break

    print("LADDER_JSON " + json.dumps({
        "update": args.update,
        "highest_surpassed_elo": highest_surpassed_elo,
        "results": results,
    }), flush=True)


if __name__ == "__main__":
    main()
