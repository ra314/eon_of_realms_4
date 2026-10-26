"""PPO in stages, one after another, each stopped once its checkpoint passes an evaluation.

    python -m aokrl.stages --init runs/saved/start.pt --saved runs/saved \\
        --stage germania-stage1-vs-attila:germania_attila:ai:attila:hard \\
        --stage germania-stage2-vs-ave:germania_ave:ai:ave:hard \\
        -- --maps germania_battle --age castle --fog off --blackmap off --max-rounds 300 ...

Each `--stage NAME:RUN:OPPONENTS` trains `runs/RUN` against OPPONENTS (comma-separated, as for
`ppo --opponent`), starting from the previous stage's saved checkpoint (the first from
`--init`). Arguments after `--` go to every `aokrl.ppo` run, and those `evaluate` also takes
(maps, age, fog, blackmap, victory, max rounds) to the evaluations.

The stop: when a checkpoint's window (each opponent's last 100 training games) is above
`--target` for every opponent, that checkpoint plays `--eval-games` separate games against each
opponent, sides and turn order random. Only if every evaluation is above `--target` too is it
saved as `SAVED/NAME.pt` and the stage ends; otherwise training goes on and a later checkpoint
is tried. A window crosses the target by luck long before the policy does (about ±8 points
over 100 games), which is why the evaluation decides. Training keeps running during an
evaluation; one evaluation at a time.

A stage already saved is skipped; a stage stopped part-way resumes from `runs/RUN/last.pt`. A
stage that reaches `ppo --updates` without passing ends the run. Each saved checkpoint gets a
row in `SAVED/README.md`.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time

# The `ppo` options `evaluate` takes too, and whether each has a value.
SHARED = {"--maps": True, "--age": True, "--fog": True, "--blackmap": True, "--victory": True,
          "--max-rounds": True}


def say(msg: str) -> None:
    print(time.strftime("%H:%M ") + msg, flush=True)


def rows_of(path: str) -> dict:
    rows = {}
    if os.path.exists(path):
        for line in open(path):
            if line.strip():
                x = json.loads(line)
                rows[x["update"]] = x
    return rows


def summary(x: dict) -> str:
    w, d = x["win_rate"], x["draw_rate"]
    window = ", ".join(f"{k} {v:.2f} ({x['episodes_by_opponent'][k]})"
                       for k, v in x["win_rate_by_opponent"].items() if v is not None)
    return (f"W {w:.0%} L {1 - w - d:.0%} D {d:.0%} over the last {x['episodes']}; window {window};"
            f" {x['mean_rounds']:.0f} rounds, margin {x['mean_margin']:+.0f}, entropy {x['entropy']:.2f},"
            f" kl {x['kl']:.4f}, anchor {x['anchor']:.3f}")


def eval_result(text: str) -> tuple[float, str, list[str]]:
    """Win rate, a summary and the per-case lines of `evaluate`'s output."""
    m = re.search(r"(\d+) episodes vs \S+: (\d+) wins, (\d+) losses, (\d+) draws", text)
    if m is None:
        raise ValueError("no result line")
    n, w, l, d = map(int, m.groups())
    cases = [s.strip() for s in text.splitlines() if s.startswith("  ")]
    return w / n, f"W {w / n:.0%} L {l / n:.0%} D {d / n:.0%} over {n} games", cases


def shared_args(ppo_args: list[str]) -> list[str]:
    out, i = [], 0
    while i < len(ppo_args):
        a = ppo_args[i]
        if a in SHARED:
            out += ppo_args[i:i + 2]
            i += 2
        else:
            i += 1
    return out


def run_stage(args, name: str, run: str, opponents: str, init: str, ppo_args: list[str]) -> bool:
    dest = os.path.join(args.saved, f"{name}.pt")
    out, log = os.path.join(args.runs, run), os.path.join(args.runs, f"{run}.log")
    cmd = [sys.executable, "-m", "aokrl.ppo", "--init", init, "--out", out, "--opponent", opponents]
    cmd += ppo_args
    resumed = os.path.exists(os.path.join(out, "last.pt"))
    if resumed:
        cmd.append("--resume")
    # Updates logged before a resume were under other settings: neither reported nor checked.
    old = set(rows_of(os.path.join(out, "log.jsonl")))
    say(f"STAGE {'RESUME' if resumed else 'START'} {name}: vs {opponents}; from "
        f"{'its last.pt' if resumed else os.path.basename(init)}")
    proc = subprocess.Popen(cmd, stdout=open(log, "a"), stderr=subprocess.STDOUT)
    reported, checked = set(old), set(old)
    pending = None  # (update, [(opponent, Popen, output path)]) of the evaluation running
    warned = False
    try:
        while True:
            rows = rows_of(os.path.join(out, "log.jsonl"))
            for u in sorted(rows):
                x = rows[u]
                if x["win_rate"] is None:
                    continue
                if u % args.report_every == 0 and u not in reported:
                    reported.add(u)
                    say(f"{name} update {u}: {summary(x)}")
                    for case, (w, l, d) in x.get("wld_by_case", {}).items():
                        n = w + l + d
                        print(f"      {case}: W {w / n:.0%} L {l / n:.0%} D {d / n:.0%} ({n} games)", flush=True)
                if u % args.save_every == 0 and u not in checked and pending is None:
                    checked.add(u)
                    full = all(n >= 100 for n in x["episodes_by_opponent"].values())
                    if full and all(v is not None and v > args.target for v in x["win_rate_by_opponent"].values()):
                        pending = (u, start_evaluations(args, out, u, opponents, ppo_args))
                        say(f"{name} update {u}: window above {args.target:.0%} ({summary(x)});"
                            f" evaluating {args.eval_games} games per opponent")
            if pending is not None and all(p.poll() is not None for _, p, _ in pending[1]):
                u, evals = pending
                pending = None
                passed, lines = True, []
                for opp, _, path in evals:
                    try:
                        rate, line, cases = eval_result(open(path).read())
                    except ValueError:
                        say(f"{name} EVAL ERROR for update {u} vs {opp}; see {path}")
                        passed = False
                        continue
                    say(f"{name} EVAL update {u} vs {opp}: {line}")
                    for c in cases:
                        print(f"      {c}", flush=True)
                    passed &= rate > args.target
                    lines.append(f"vs {opp} {line} ({'; '.join(cases)})")
                if passed:
                    proc.terminate()
                    proc.wait()
                    shutil.copy(os.path.join(out, f"eval-{u:05d}.pt"), dest)
                    with open(os.path.join(args.saved, "README.md"), "a") as f:
                        f.write(f"| {name}.pt | {out}/policy-{u:05d}.pt | {u} updates from "
                                f"{os.path.basename(init)} vs {opponents}; {' '.join(ppo_args)} | "
                                f"evaluation {'; '.join(lines)}; training {summary(rows[u])} |\n")
                    say(f"TARGET MET {name} at update {u}; saved {dest}")
                    return True
                say(f"{name} update {u}: evaluation not above {args.target:.0%}; training continues")
            if proc.poll() is not None:
                last = max(rows) if rows else 0
                say(f"STAGE FAILED {name}: training exited (code {proc.returncode}) at update {last}"
                    f" without passing an evaluation")
                return False
            tail = open(log, errors="replace").read()[-4000:]
            if "Traceback" in tail and not warned:
                warned = True
                say(f"ERROR in {log}: Traceback; see the log")
            time.sleep(10)
    finally:
        if proc.poll() is None:
            proc.terminate()
        for _, p, _ in (pending[1] if pending else []):
            if p.poll() is None:
                p.terminate()


def start_evaluations(args, out: str, u: int, opponents: str, ppo_args: list[str]):
    ck = os.path.join(out, f"policy-{u:05d}.pt")
    for _ in range(120):
        if os.path.exists(ck):
            break
        time.sleep(1)
    time.sleep(3)
    keep = os.path.join(out, f"eval-{u:05d}.pt")
    shutil.copy(ck, keep)
    evals = []
    for opp in opponents.split(","):
        path = os.path.join(out, f"eval-{u:05d}-{opp.replace(':', '_')}.txt")
        p = subprocess.Popen([sys.executable, "-m", "aokrl.evaluate", keep, "--opponent", opp,
                              "--episodes", str(args.eval_games), "--envs", str(args.eval_envs)]
                             + shared_args(ppo_args), stdout=open(path, "w"), stderr=subprocess.STDOUT)
        evals.append((opp, p, path))
    return evals


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    ppo_args = argv[argv.index("--") + 1:] if "--" in argv else []
    argv = argv[:argv.index("--")] if "--" in argv else argv
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--init", required=True, help="checkpoint the first stage starts from")
    p.add_argument("--stage", action="append", required=True, metavar="NAME:RUN:OPPONENTS")
    p.add_argument("--saved", default="runs/saved", help="where passed checkpoints go")
    p.add_argument("--runs", default="runs", help="where each stage's run directory goes")
    p.add_argument("--target", type=float, default=0.90, help="win rate to beat, window and evaluation")
    p.add_argument("--eval-games", type=int, default=400)
    p.add_argument("--eval-envs", type=int, default=24)
    p.add_argument("--save-every", type=int, default=10, help="must match ppo --save-every")
    p.add_argument("--report-every", type=int, default=50)
    args = p.parse_args(argv)
    os.makedirs(args.saved, exist_ok=True)
    init = args.init
    for spec in args.stage:
        name, run, opponents = spec.split(":", 2)
        dest = os.path.join(args.saved, f"{name}.pt")
        if os.path.exists(dest):
            say(f"STAGE SKIP {name}: already saved")
        elif not run_stage(args, name, run, opponents, init, ppo_args):
            raise SystemExit(1)
        init = dest
    say("ALL STAGES DONE")


if __name__ == "__main__":
    main()
