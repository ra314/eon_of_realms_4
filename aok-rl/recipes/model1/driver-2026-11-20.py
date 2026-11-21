"""PPO in OUT/train, rated on a benchmark suite between segments, until a target Elo or a deadline.

    driver.py HOURS OUT

OUT holds driver.json (below), train_args.json (the ppo flags), references.json and the logs.
The GPU runs one job at a time (aok-rl/NETWORK.md "Hardware"): PPO trains for `eval_every`
updates and exits, then the checkpoint plays the suite against the nine scripted AIs and the
reference checkpoints (`seeds` seeds, mirrored), then PPO resumes. Its rating is fitted against
the scripted AIs' ratings on the suite (from `scripted`, their own games) and the references,
each fixed at the rating it was saved with. A reading `save_step` above the bar is confirmed on
`seeds` more seeds, then saved to runs/saved/ and made a reference; a confirmed reading at or
above `target` ends the run.

With `adaptive`, each segment draws opponents and scenarios in proportion to how often the agent
lost against each (draws count half) over the last `window` updates of training games (OUT/train/
episodes.jsonl), at least `floor`: --opponent-weights and --map-weights for ppo.

driver.json:
    start       the checkpoint PPO starts from
    name        saved checkpoints are NAME-uUPDATES-eloELO
    suite       "holdout" (the holdout maps) or "setpiece" (aokrl.benchmark's set pieces)
                or "setpiece:MAP" (one set piece's scenarios) or "legacy" (model 1: each
                rating plays `sample` scenarios drawn at random from its whole grid, its own draw for
                each checkpoint and seed block; the scripted AIs are fixed by all their legacy games)
    scripted    the scripted AIs' games on the suite, relative to the repository
    seeds, eval_every, save_step, target, adaptive, floor, window
    sample      optional, suite "legacy": scenarios per rating (default 96)
    maps        optional, suite "legacy": draw only these maps' scenarios, and fix the scripted AIs'
                ratings from their games on these maps alone (a single-map specialist)
    fog         optional, suite "legacy": "nofog" or "fog", draw only scenarios with fog of war and
                blackmap both off (or both on), and fix the scripted AIs' ratings from those games alone
    patience    optional: stop after this many ratings in a row without a save or a new best reading
    sampling    optional: each environment draws its opponent from the weights (ppo
                --opponent-sampling), and no `floor`; each opponent's and scenario's loss estimate
                carries over from earlier segments until it has games in the window again
    side        optional (1 or 2): a side's own model (Hannibal's Crossing, `fixed_positions`):
                rated on that side's games against the scripted AIs only, with no reference
                checkpoints (they are the same side's models and never learned the other)
    power       optional: weights are the loss estimates to this power (AlphaStar's prioritised
                fictitious self-play), so hard opponents count more than linearly; default 1
    table_end   optional: a marker in aok-rl/README.md that saved checkpoints' rows go above
    strat       optional, suite "legacy": stratified draws (the same number of scenarios per map,
                benchmark `:strat`), and every quick reading of the run uses one shared draw (seeded by
                the run's name), so readings within a run differ by the checkpoint, not the scenarios;
                full ratings and confirmations still draw their own (2026-11-12 diagnostics)
    quick       optional, {"sample": N}: the readings every `eval_every` updates (and the baseline)
                are a quick heuristic instead: one seed, N scenarios of the suite's own random draw
                (suite "legacy"), the scripted AIs only (no network-against-network games), or with
                {"sample": N, "refs": K} also the K highest-rated reference checkpoints (other than the
                one rated) on the same scenarios, fixed at their ratings, so a reading can tell
                checkpoints apart once they beat the scripted AIs nearly every game. Patience
                counts them. A quick reading `save_step` above the bar earns the full rating above
                (`sample` scenarios, the references), and only that full rating and its confirmation
                decide a save.

Games at a round limit since raised (aokrl.benchmark.current) are left out of every rating.
"""
import json, os, shutil, subprocess, sys, time, zlib
from collections import defaultdict

ROOT = "/home/ra141/All/Creative Work/Programming/Godot Games/Eon of Realms/Eon of Realms 4"
PY = f"{ROOT}/.venv/bin/python"
sys.path.insert(0, f"{ROOT}/aok-rl/python")
from aokrl import benchmark as B  # noqa: E402

DEADLINE = time.time() + float(sys.argv[1]) * 3600
OUT = os.path.abspath(sys.argv[2])
C = {"quick": None, "seeds": 4, "eval_every": 50, "save_step": 50.0, "target": None, "adaptive": False, "floor": 0.05,
     "window": 50, "strat": False, "table_end": None, "patience": None, "sampling": False, "power": 1.0, "side": 0, "sample": 96, "maps": None, "fog": None, **json.load(open(f"{OUT}/driver.json"))}
START, NAME, SUITE = os.path.abspath(C["start"]), C["name"], C["suite"]
SEEDS, EVAL_EVERY, SAVE_STEP, FIRST_SEED, WORKERS = C["seeds"], C["eval_every"], C["save_step"], 1000, 8
BENCH = f"{OUT}/bench.jsonl"
TRAIN = json.load(open(f"{OUT}/train_args.json"))
REFS = f"{OUT}/references.json"  # [{"path", "rating"}], the reference checkpoints
SUITE_ARGS = ["--holdout-only"] if SUITE == "holdout" else ["--scenarios", SUITE]


def draw(path, first, quick=False):
    """Suite "legacy": a random draw of the grid, the same for a checkpoint and seed block on a
    restart (a quick rating draws its own)."""
    tag = f"{B.policy_name(path)}:quick:{first}" if quick else f"{B.policy_name(path)}:{first}"
    if quick and C["strat"]:
        tag = f"{NAME}:quick-shared"
    only = f":{'+'.join(C['maps'])}" if C["maps"] else ""
    only += f":{C['fog']}" if C["fog"] else ""
    only += ":strat" if C["strat"] else ""
    return f"legacy:{C['quick']['sample'] if quick else C['sample']}:{zlib.crc32(tag.encode())}{only}"


def suite_args(path, first, quick=False):
    return ["--scenarios", draw(path, first, quick)] if SUITE == "legacy" else SUITE_ARGS


def in_suite(g):
    if not B.current(g):
        return False
    if SUITE == "holdout":
        return g["map"] in B.HOLDOUT
    category, _, map_name = SUITE.partition(":")
    if C["maps"] and g["map"] not in C["maps"]:
        return False
    if C["fog"] and g["category"] == "legacy" and g["scenario"].split("/")[1] != C["fog"]:
        return False
    return g["category"] == category and (not map_name or g["map"] == map_name)


def say(msg):
    print(time.strftime("%H:%M ") + msg, flush=True)


def faults():
    """amdgpu page faults in the kernel log since boot: they preceded both GPU resets."""
    r = subprocess.run(["journalctl", "-k", "-b", "--no-pager", "-g", "amdgpu.*page fault"],
                       stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    return sum("page fault" in l for l in r.stdout.splitlines())


def fixed_ratings():
    games = [json.loads(l) for l in open(f"{ROOT}/{C['scripted']}")]
    games = [g for g in games if in_suite(g) and g["a"].startswith("ai:") and g["b"].startswith("ai:")]
    players = sorted({g["a"] for g in games} | {g["b"] for g in games})
    return dict(zip(players, B.fit(games, players, 1.0)))


def refs():
    return json.load(open(REFS)) if os.path.exists(REFS) else []


def bench(path, first, seeds=SEEDS, quick=False):
    """Plays `seeds` seeds from `first` and rates `path` on seeds FIRST_SEED..first+seeds-1,
    against the scripted AIs and the reference checkpoints; `quick`: one seed of the quick draw,
    against the scripted AIs (and the `quick` `refs` best references) only, rated on those games alone."""
    if quick:
        first, seeds = FIRST_SEED, 1
    ref = [x for x in refs() if os.path.abspath(x["path"]) != os.path.abspath(path) and not C["side"]]
    if quick:
        ref = sorted(ref, key=lambda x: -x["rating"])[:C["quick"].get("refs", 0)]
    opp = ["--rl-opponents", ",".join(x["path"] for x in ref)] if ref else []
    if C["side"]:
        opp += ["--policy-side", str(C["side"])]
    r = subprocess.run([PY, "-m", "aokrl.benchmark", "play", "--out", BENCH, "--seeds", str(seeds),
                        "--seed", str(first), "--no-scripted", "--seeds-per-batch", "1",
                        "--policies", path, "--policy-workers", str(WORKERS)] + suite_args(path, first, quick) + opp,
                       cwd=f"{ROOT}/aok-rl/python", stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if r.returncode != 0:
        say(f"ERROR benchmark of {os.path.basename(path)} exited {r.returncode}: {r.stdout[-1500:]}")
        return None
    games = [json.loads(l) for l in open(BENCH)]
    games = [g for g in games if in_suite(g) and FIRST_SEED <= g["seed"] < first + seeds
             and (not C["side"] or g["a_side"] == C["side"])]
    if quick:
        names = set(B.legacy_random(*B.parse_draw(draw(path, first, True)))) if SUITE == "legacy" else None
        allowed = {B.policy_name(x["path"]) for x in ref}
        games = [g for g in games if (g["b"].startswith("ai:") or {g["a"], g["b"]} & allowed)
                 and (names is None or g["scenario"] in names)]
    fixed = {**FIXED, **{B.policy_name(x["path"]): x["rating"] for x in ref}}
    return B.rate_one(games, B.policy_name(path), fixed)


def flag(name):
    return TRAIN[TRAIN.index(name) + 1].split(",")


def weights(u0):
    """--opponent-weights and --map-weights from the training games of the last `window` updates:
    each opponent's and scenario's chance of a loss (draws half; a Beta(1, 1) prior), at least `floor`."""
    path = f"{run}/episodes.jsonl"
    rows = [json.loads(l) for l in open(path)] if os.path.exists(path) else []
    rows = [x for x in rows if x["update"] > u0 - C["window"]]
    lost = {"opponent": defaultdict(lambda: [1.0, 2.0]), "scenario": defaultdict(lambda: [1.0, 2.0])}
    for x in rows:
        for k in lost:
            lost[k][x[k]][0] += {1: 0.0, 0: 0.5, -1: 1.0}[x["result"]]
            lost[k][x[k]][1] += 1
    est = {k: {name: a / n for name, (a, n) in lost[k].items()} for k in lost}
    if C["sampling"]:
        # Unplayed in the window: the last estimate (0.5, the prior, before any games).
        saved = f"{OUT}/estimates.json"
        prev = json.load(open(saved)) if os.path.exists(saved) else {}
        est = {k: {**prev.get(k, {}), **est[k]} for k in est}
        json.dump(est, open(saved, "w"), indent=1)
    floor = 0.0 if C["sampling"] else C["floor"]
    w = lambda k, name: max(floor, est[k].get(name, 0.5)) ** C["power"]
    opp = [w("opponent", o) for o in flag("--opponent")]
    maps = [w("scenario", m) for m in flag("--maps")]
    return opp, maps, len(rows)


def trained():
    """The last update saved in last.pt (ppo saves every --save-every updates)."""
    if not os.path.exists(f"{run}/log.jsonl"):
        return 0, {}
    rows = [json.loads(l) for l in open(f"{run}/log.jsonl") if l.strip()]
    every = int(flag("--save-every")[0]) if "--save-every" in TRAIN else 10
    return max((x["update"] for x in rows if x["update"] % every == 0), default=0), {x["update"]: x for x in rows}


def train_to(target, u0):
    """Runs PPO from last.pt (or START) up to `target` updates; True on a clean exit."""
    resume = ["--resume"] if os.path.exists(f"{run}/last.pt") else []
    cmd = [PY, "-m", "aokrl.ppo", "--init", START, "--out", run] + resume + TRAIN
    cmd[cmd.index("--updates") + 1] = str(target)
    if C["adaptive"]:
        opp, maps, n = weights(u0)
        cmd += ["--opponent-weights", ",".join(f"{x:.6f}" for x in opp),
                "--map-weights", ",".join(f"{x:.6f}" for x in maps)]
        if C["sampling"]:
            cmd += ["--opponent-sampling"]
        top = sorted(zip(maps, flag("--maps")), reverse=True)[:4]
        say(f"WEIGHTS from {n} games: opponents " + ", ".join(f"{o} {x / sum(opp):.0%}" for o, x in zip(flag("--opponent"), opp))
            + "; hardest scenarios " + ", ".join(f"{m} {x:.2f}" for x, m in top))
    with open(f"{OUT}/train.log", "a") as log:
        return subprocess.run(cmd, cwd=f"{ROOT}/aok-rl/python", stdout=log, stderr=subprocess.STDOUT).returncode == 0


run = f"{OUT}/train"
FIXED = fixed_ratings()
say(f"fixed scripted ratings ({SUITE}): " + ", ".join(f"{p[3:]} {r:.0f}" for p, r in FIXED.items()))
QUICK = bool(C["quick"])
KIND = f"{SUITE} quick" if QUICK else SUITE
r0, se0 = bench(START, FIRST_SEED, 2 * SEEDS, quick=QUICK)
say(f"BASELINE {os.path.basename(START)} on {KIND} over {1 if QUICK else 2 * SEEDS} seeds: {r0:.0f} ± {1.96 * se0:.0f}; "
    f"{faults()} GPU page faults this boot")
if not refs():
    json.dump([{"path": START, "rating": r0}], open(REFS, "w"), indent=1)
bar = max(x["rating"] for x in refs())
say("REFERENCES " + ", ".join(f"{os.path.basename(x['path'])} {x['rating']:.0f}" for x in refs()) + f"; bar {bar:.0f}")

failures = 0
unsaved = 0  # ratings in a row without a save or a new best reading, for `patience`
best = r0
LOG = f"{OUT}/driver.log"  # this driver's stdout: updates with an ELO line are rated
rated = {f"rl:sp-u{int(l.split('ELO update ')[1].split(':')[0]):05d}"
         for l in (open(LOG) if os.path.exists(LOG) else []) if "ELO update " in l}
done = False
while time.time() < DEADLINE and not done:
    u0, _ = trained()
    target = (u0 // EVAL_EVERY + 1) * EVAL_EVERY
    if u0 > 0 and u0 % EVAL_EVERY == 0 and f"rl:sp-u{u0:05d}" not in rated:
        target = u0  # a restart: rate the checkpoint the last driver did not
    else:
        say(f"TRAINING {u0} -> {target}")
    if target != u0 and not train_to(target, u0):
        failures += 1
        say(f"ERROR training failed (failure {failures}); see {OUT}/train.log")
        if failures > 3:
            break
        time.sleep(60)
        continue
    u, rows = trained()
    if u != target:
        say(f"ERROR training ended at {u}, not {target}")
        continue
    x = rows[u]
    copy = f"{OUT}/sp-u{u:05d}.pt"
    shutil.copy(f"{run}/policy-{u:05d}.pt", copy)
    res = bench(copy, FIRST_SEED, quick=QUICK)
    rated.add(B.policy_name(copy))
    if res is None:
        continue
    r, se = res
    w = x["win_rate"] or 0; d = x["draw_rate"] or 0
    by = ", ".join(f"{k} {v:.2f}" for k, v in x["win_rate_by_opponent"].items() if v is not None)
    say(f"ELO update {u}: {KIND} {r:.0f} ± {1.96 * se:.0f} (bar {bar:.0f}, start {r0:.0f}); training W {w:.0%}"
        f" D {d:.0%} [{by}], entropy {x['entropy']:.2f}, anchor {x['anchor']:.3f}; {faults()} GPU page faults")
    unsaved = 0 if r > best else unsaved + 1
    best = max(best, r)
    if QUICK and (r >= bar + SAVE_STEP or (C["target"] and r >= C["target"])):
        res = bench(copy, FIRST_SEED)
        if res is None:
            continue
        r, se = res
        say(f"FULL update {u} on {SUITE}: {r:.0f} ± {1.96 * se:.0f} (bar {bar:.0f})")
    if r >= bar + SAVE_STEP or (C["target"] and r >= C["target"]):
        res = bench(copy, FIRST_SEED + SEEDS)
        if res is None:
            continue
        r, se = res
        say(f"CONFIRM update {u} over {2 * SEEDS} seeds: {r:.0f} ± {1.96 * se:.0f}")
        if r >= bar + SAVE_STEP or (C["target"] and r >= C["target"]):
            name = f"{NAME}-u{u:05d}-elo{r:.0f}"
            shutil.copy(copy, f"{ROOT}/runs/saved/{name}.pt")
            with open(f"{ROOT}/runs/saved/README.md", "a") as f:
                f.write(f"| {name}.pt | {os.path.relpath(run, ROOT)}/policy-{u:05d}.pt | {u} updates from "
                        f"{os.path.basename(START)} ({os.path.relpath(OUT, ROOT)}) | benchmark ({SUITE}, "
                        f"{2 * SEEDS} seeds) {r:.0f} ± {1.96 * se:.0f}; the start was {r0:.0f} |\n")
            json.dump(refs() + [{"path": f"{ROOT}/runs/saved/{name}.pt", "rating": r}], open(REFS, "w"), indent=1)
            if C["table_end"]:
                table = f"{ROOT}/aok-rl/README.md"
                text = open(table).read()
                row = f"| `{name}` | {u} | {r:.0f} ± {1.96 * se:.0f} | {time.strftime('%Y-%m-%d %H:%M')} |\n"
                open(table, "w").write(text.replace(C["table_end"], row + C["table_end"], 1))
            say(f"SAVED {name} ({r:.0f}, {r - bar:+.0f} on the bar); now a reference")
            unsaved = 0
            bar = max(bar, r)
            if C["target"] and r >= C["target"]:
                say(f"TARGET {C['target']} reached by update {u}")
                done = True
    if C["patience"] and unsaved >= C["patience"] and not done:
        say(f"PLATEAU {unsaved} ratings without a save or a new best; stopping")
        break
say("TARGET reached" if done else "DEADLINE reached" if time.time() >= DEADLINE else "stopping")
