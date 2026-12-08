"""A benchmark that rates players on an Elo scale from fixed, mirrored games.

    python -m aokrl.benchmark play --out runs/benchmark/games.jsonl
    python -m aokrl.benchmark rate --games runs/benchmark/games.jsonl

Players are scripted AIs, `ai:PERSONALITY:DIFFICULTY` (all nine by default), and checkpoints
(`--policies PATH,...`, named `rl:FILE`), which play every scripted AI, and every reference
checkpoint of `--rl-opponents PATH,...`, but not each other.
Every pair of players meets in every scenario below, on `--seeds` seeds, each seed as a mirrored set of four
games: each player starting on each side, and moving first and second. A side or turn order
that favours one player (as White in chess) so counts for both alike. Both players are Franks,
so both have the same hero (Joan of Arc).

Scenarios, in four categories, each with a holdout map no policy trains on. Since 2026-10-28 the
holdouts are one generated River Valleys map, 36 x 36 (seed 27102): holdout_full with its standard
starts, holdout_battle with the armies at those starts.

| Category | Maps (holdout last) | Start |
|---|---|---|
| combat | germania_battle, holdout_battle | Castle, armies with a hero and a Monk, 300 rounds |
| combat_fog | the same, fog of war and blackmap on | |
| full | arabia, archipelago, holdout_full | Dark, standard starts, conquest, 150 rounds |
| full_fog | the same, fog of war and blackmap on | |

`play` appends one JSON line per game to `--out` and skips games already there, so adding a
player plays only that player's games. `rate` fits a Bradley-Terry model (the model behind Elo)
to all games at once, a draw counting half, with Ave Hard fixed at 1500: overall, per
category, and on the holdout maps alone, each with a 95% interval from resampling the games.
"""

from __future__ import annotations

import argparse
import functools
import itertools
import json
import math
import os
import random
from collections import defaultdict
from multiprocessing import Pool
from multiprocessing.pool import ThreadPool

import numpy as np

from .env import VecEnv, default_maps_dir

ANCHOR, ANCHOR_RATING = "ai:ave:hard", 1500.0
DEFAULT_PLAYERS = [f"ai:{p}:{d}" for p in ("attila", "ave", "turtle") for d in ("easy", "medium", "hard")]
HOLDOUT = {"holdout_battle", "holdout_full"}
# The original game's set pieces: armies already placed, played as they are (`--scenarios setpiece`).
SET_PIECES = ("agincourt", "hastings", "hannibals_crossing")
AGES = ("dark", "feudal", "castle", "imperial")
VICTORIES = ("conquest", "wonder", "time_limit")


@functools.cache
def legacy_maps() -> tuple[str, ...]:
    """Model 1's maps: the original game's (`is_legacy`) other than the set pieces, as full games."""
    d = default_maps_dir()
    names = sorted(f[:-4] for f in os.listdir(d) if f.endswith(".txt"))
    return tuple(n for n in names if n not in SET_PIECES
                 and json.load(open(os.path.join(d, f"{n}.txt"))).get("is_legacy"))


# Model 1's round limit: 150, and longer on the maps where games often reach it (raised on
# 2026-11-02 from 150; their scenario names end `/rROUNDS`, so games at the old limit stay apart).
LEGACY_ROUNDS = 150
LONG_MAPS = {"archipelago_large": 250, "bridges_large": 250, "corner_kingdoms": 250, "desertstrife": 250}


def legacy_rounds(map_name: str) -> int:
    return LONG_MAPS.get(map_name, LEGACY_ROUNDS)


# The match settings model 1 trains with each drawn per episode (env `random_options`).
OPTIONS = ("heroes", "specials", "garrison", "fire", "walls", "wrap", "convert")


def legacy_scenario(name: str) -> dict:
    """The settings of a model 1 scenario, from its name:
    `legacy:MAP@AGE/fog|nofog/VICTORY/OPTION+OPTION...` (or `none`), then `/rROUNDS` for a
    round limit other than 150."""
    m, rest = name.removeprefix("legacy:").split("@")
    age, fog, victory, opts, *limit = rest.split("/")
    on = set() if opts == "none" else set(opts.split("+"))
    rounds = int(limit[0].removeprefix("r")) if limit else LEGACY_ROUNDS
    return {"category": "legacy", "map": m, "age": age, "max_rounds": rounds,
            "fog": "on" if fog == "fog" else "off", "victory": victory, "civs": [],
            "heroes": "heroes" in on, "civ_specials": "specials" in on,
            "options": ",".join(o for o in OPTIONS[2:] if o in on)}


def legacy_random(n: int, seed: int, maps: list[str] | None = None, fog: str | None = None,
                  strat: bool = False) -> list[str]:
    """`n` model 1 scenarios drawn uniformly at random from every legacy map (or only `maps`),
    age, fog setting (or only `fog`: "fog" or "nofog"), victory and match option
    (`--scenarios legacy:N:SEED[:MAP+MAP...][:fog|:nofog]`); each rating draws its own, so the
    model is never tuned to a fixed set. `strat` (`:strat`): the maps in turn from a shuffled order,
    so each map gets n/len(maps) scenarios (±1) and map luck stays out of comparisons."""
    rng = random.Random(seed)
    pool = tuple(maps) if maps else legacy_maps()
    fogs = (fog,) if fog else ("fog", "nofog")
    out = []
    while len(out) < n:
        opts = "+".join(o for o in OPTIONS if rng.random() < 0.5) or "none"
        m = rng.choice(pool)
        if strat:
            if len(out) % len(pool) == 0:
                order = rng.sample(pool, len(pool))
            m = order[len(out) % len(pool)]
        f = rng.choice(fogs)
        name = (f"legacy:{m}@{rng.choice(AGES)}/{f}"
                f"/{rng.choice(VICTORIES)}/{opts}")
        if legacy_rounds(m) != LEGACY_ROUNDS:
            name += f"/r{legacy_rounds(m)}"
        if name not in out:
            out.append(name)
    return out


def parse_draw(spec: str) -> tuple[int, int, list[str] | None, str | None, bool]:
    """`legacy:N:SEED[:MAP+MAP...][:fog|:nofog][:strat]` -> legacy_random's arguments."""
    _, n, seed, *rest = spec.split(":")
    strat = bool(rest) and rest[-1] == "strat"
    if strat:
        rest.pop()
    fog = rest.pop() if rest and rest[-1] in ("fog", "nofog") else None
    return int(n), int(seed), rest[0].split("+") if rest else None, fog, strat


def current(g: dict) -> bool:
    """A game played at its map's round limit now (legacy games at a limit since raised are not)."""
    return g.get("category") != "legacy" or (
        legacy_scenario(g["scenario"])["max_rounds"] == legacy_rounds(g["map"]))


def scenario(name: str) -> dict:
    return legacy_scenario(name) if name.startswith("legacy:") else scenarios()[name]


@functools.cache
def scenarios() -> dict[str, dict]:
    """Name -> settings. Each has `category`, `map` and the env config."""
    out = {}
    for fog in ("off", "on"):
        suffix = "" if fog == "off" else "_fog"
        for m in ("germania_battle", "holdout_battle"):
            out[f"combat{suffix}:{m}"] = {"category": f"combat{suffix}", "map": m, "age": "castle",
                                           "max_rounds": 300, "fog": fog}
        for m in ("arabia", "archipelago", "holdout_full"):
            out[f"full{suffix}:{m}"] = {"category": f"full{suffix}", "map": m, "age": "dark",
                                         "max_rounds": 150, "fog": fog}
    # Not in the default run: every age, fog on and off, random civilizations.
    for m in SET_PIECES:
        for age in AGES:
            for fog in ("off", "on"):
                out[f"setpiece:{m}@{age}/{'fog' if fog == 'on' else 'nofog'}"] = {
                    "category": "setpiece", "map": m, "age": age, "max_rounds": 100, "fog": fog, "civs": []}
    return out


def starts(map_name: str) -> int:
    with open(os.path.join(default_maps_dir(), f"{map_name}.txt")) as f:
        return len(json.load(f)["spawn_positions"])


def mirrors(map_name: str, side: int = 0) -> list[tuple[int, bool]]:
    """The (side, moves first) games of each seed: each side moving first and second; `side`
    (1 or 2) keeps that side's."""
    out = list(itertools.product((0, 1), (True, False)))
    return [m for m in out if not side or m[0] == side - 1]


def policy_name(path: str) -> str:
    return "rl:" + os.path.splitext(os.path.basename(path))[0]


def fixed_positions(map_name: str) -> bool:
    with open(os.path.join(default_maps_dir(), f"{map_name}.txt")) as f:
        return json.load(f).get("fixed_positions", False)


def seat_of(s: dict, side: int, first: bool) -> int:
    """The seat player `a` takes: on a map with `fixed_positions` its side's (seat i starts at
    position i), else seat 0 to move first."""
    return side if fixed_positions(s["map"]) else (0 if first else 1)


def config(s: dict, a: str, b: str, side: int, first: bool, spec: dict | None = None,
           critic_full: bool = False) -> dict:
    """The env config of a game: player `a` (played by the agent seat, as its expert) starts
    on `side` (0 or 1) and moves first or second; `b` is the scripted seat. On a map with more
    than two starts the engine pairs opposite corners, so the side is left to the seed. On a
    map with fixed positions the seat sets the side and `first_seat` the turn order."""
    rl = b.startswith("rl:")  # a checkpoint opponent: both seats are agents
    me = seat_of(s, side, first)
    seats = ["agent", "agent"] if rl else ["agent", b] if me == 0 else [b, "agent"]
    two = starts(s["map"]) == 2
    fixed = fixed_positions(s["map"])
    # The first agent seat's start: `a`'s side, or with `b` in seat 0, the other one.
    pos = side if me == 0 or not rl else 1 - side
    c = {"seats": seats, "maps": [s["map"]], "age": s["age"], "victory": s.get("victory", "conquest"),
         "max_rounds": s["max_rounds"], "fog_of_war": s["fog"], "blackmap": s["fog"],
         "civs": s.get("civs", ["FRANKS", "FRANKS"]), "shuffle_seats": False,
         "heroes": s.get("heroes", True), "civ_specials": s.get("civ_specials", True),
         "options": s.get("options", ""),
         "agent_position": pos if two and not fixed else None}
    if fixed:
        c["first_seat"] = me if first else 1 - me
    if spec is None:  # a scripted player, as the agent seat's expert
        c.update(expert=a.removeprefix("ai:"), obs_version=2, score_globals=True, mode_globals=True,
                 option_globals=True)
    else:  # a checkpoint: the observations it was trained on
        c.update(obs_version=spec.get("version", 1), obs_size=spec.get("size", 32),
                 score_globals=bool(spec.get("score_globals")), mode_globals=bool(spec.get("mode_globals")),
                 option_globals=bool(spec.get("option_globals")))
        if critic_full:  # the true state alongside, for a critic judging capped games
            c["critic_full"] = True
    return c


def play_item(item) -> list[dict]:
    """All games of one scenario and pair: seeds × sides × turn orders."""
    name, a, b, seeds, base = item
    s = scenario(name)
    games = []
    for side, first in mirrors(s["map"]):
        # Two-start maps fix the side; on others the side's games take other seeds.
        offset = 0 if starts(s["map"]) == 2 else 100_000 * side
        env = VecEnv(config(s, a, b, side, first), num_envs=len(seeds), seed=base + offset, threads=1)
        obs = env.reset()
        done = [None] * env.num_envs
        while any(d is None for d in done):
            for i, o in enumerate(obs):
                end = o["ended"]
                if end is not None and done[i] is None:
                    me = seat_of(s, side, first)
                    w = end["winner"]
                    result = 0.5 if w is None else (1.0 if w == me else 0.0)
                    done[i] = {"scenario": name, "category": s["category"], "map": s["map"],
                               "a": a, "b": b, "seed": base + i, "a_side": side + 1,
                               "a_start": end["positions"][me], "a_first": first,
                               "a_score": result, "rounds": end["rounds"]}
            if all(d is not None for d in done):
                break
            obs = env.step([-1] * env.num_envs)
        games += done
    return games


def play_policy_item(item) -> list[dict]:
    """All games of one scenario for a checkpoint against every opponent, batched: one network
    call per step for each network. `refs` maps reference checkpoints' names to their paths."""
    name, path, opponents, seeds, base, device, refs, policy_side, critic_path = item
    import torch
    from . import model as M
    device = M.pick_device(device)
    net, _ = M.load(path, device)
    net.eval()
    # --critic: a full-board critic judges games cut at the round limit, as the training's
    # --cap-bootstrap does: its value of each seat's last decision, from `a`'s side.
    critic = None
    if critic_path:
        critic, _ = M.load(critic_path, device)
        critic.eval()
    nets = {None: net}  # the acting network: None for `a`, else the reference's name
    for b in opponents:
        if b.startswith("rl:"):
            nets[b], _ = M.load(refs[b], device)
            nets[b].eval()
            if nets[b].spec != net.spec:
                raise ValueError(f"{b} takes other observations than {policy_name(path)}")
    s = scenario(name)
    a = policy_name(path)
    parts = []  # (env, opponent, side, first, results)
    for b in opponents:
        # `policy_side` apart from the loop's `side`: reusing the name left `side` at the last
        # mirror's, so every second opponent played one side only (2026-10-29 to 2026-11-14).
        for side, first in mirrors(s["map"], policy_side):
            offset = 0 if starts(s["map"]) == 2 else 100_000 * side
            env = VecEnv(config(s, a, b, side, first, net.spec, critic is not None), num_envs=len(seeds),
                         seed=base + offset, threads=2)
            parts.append([env, b, side, first, [None] * env.num_envs, env.reset(),
                          [{} for _ in range(env.num_envs)]])

    def judge(last: dict, me: int) -> float | None:
        """The critic's value of a capped game for seat `me`: the mean of its value of `me`'s
        last decision and minus its value of the other seat's."""
        seats = sorted(last)
        if not seats:
            return None
        co = [{"cat": last[q]["full_cat"], "num": last[q]["full_num"], "globals": last[q]["full_globals"],
               "action_ints": last[q]["action_ints"], "action_floats": last[q]["action_floats"]} for q in seats]
        with torch.no_grad(), M.autocast(device):
            v = critic.state_value(M.collate(co, device)).float().cpu().numpy()
        return float(np.mean([v[j] if q == me else -v[j] for j, q in enumerate(seats)]))
    while True:
        live = [p for p in parts if any(r is None for r in p[4])]
        if not live:
            break
        for p in live:
            env, b, side, first, res, obs, last = p
            for i, o in enumerate(obs):
                end = o["ended"]
                if end is not None and res[i] is None:
                    me = seat_of(s, side, first)
                    w = end["winner"]
                    res[i] = {"scenario": name, "category": s["category"], "map": s["map"],
                              "a": a, "b": b, "seed": base + i, "a_side": side + 1,
                              "a_start": end["positions"][me], "a_first": first,
                              "a_score": 0.5 if w is None else (1.0 if w == me else 0.0),
                              "rounds": end["rounds"]}
                    if critic is not None and w is None:
                        v = judge(last[i], me)
                        res[i].update(capped=True, critic_a=v)
                        if v is not None:
                            res[i]["a_score"] = 1.0 if v > 0 else 0.0 if v < 0 else 0.5
                elif end is None and critic is not None and res[i] is None:
                    last[i][o["seat"]] = o
        live = [p for p in parts if any(r is None for r in p[4])]
        if not live:
            break
        # Who decides each observation: `a`, or a reference checkpoint in the other seat.
        who = [(k, i, None if not p[1].startswith("rl:") or o["seat"] == seat_of(s, p[2], p[3]) else p[1])
               for k, p in enumerate(live) for i, o in enumerate(p[5])]
        acts = [[0] * p[0].num_envs for p in live]
        for w in {w for _, _, w in who}:
            mine = [(k, i) for k, i, x in who if x == w]
            with torch.no_grad():
                actions, _, _ = M.act(nets[w], [live[k][5][i] for k, i in mine], device)
            for (k, i), x in zip(mine, actions):
                acts[k][i] = x
        for p, a_ in zip(live, acts):
            p[5] = p[0].step(a_)
    return [g for p in parts for g in p[4]]


def key(g: dict) -> tuple:
    return g["scenario"], g["a"], g["b"], g["seed"], g["a_side"], g["a_first"]


def cmd_play(args) -> None:
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    have = set()
    if os.path.exists(args.out):
        have = {key(json.loads(l)) for l in open(args.out) if l.strip()}
    # An entry is a category ("setpiece") or a category and map ("setpiece:agincourt").
    wanted = args.scenarios.split(",")
    # "legacy:N:SEED[:MAP+MAP...]": N of model 1's scenarios drawn at random (legacy_random).
    drawn = [n for w in wanted if w.startswith("legacy:") for n in legacy_random(*parse_draw(w))]
    names = [n for n in scenarios() if n.split(":")[0] in wanted
             or f"{scenarios()[n]['category']}:{scenarios()[n]['map']}" in wanted
             or not args.scenarios and scenarios()[n]["category"] != "setpiece"] + drawn
    if args.no_holdout:
        names = [n for n in names if scenario(n)["map"] not in HOLDOUT]
    if args.holdout_only:
        names = [n for n in names if scenario(n)["map"] in HOLDOUT]
    items = []
    for name in (names if not args.no_scripted else []):
        for a, b in itertools.combinations(args.players, 2):
            seeds = list(range(args.seeds))
            want = [(name, a, b, args.seed + i, side + 1, first) for i in seeds
                    for side, first in mirrors(scenario(name)["map"])]
            if all(w in have for w in want):
                continue
            items.append((name, a, b, seeds, args.seed))
    pitems = []
    for path in args.policies:
        a = policy_name(path)
        refs = {policy_name(r): r for r in args.rl_opponents if policy_name(r) != a}
        chunk = args.seeds_per_batch or args.seeds
        for name in names:
            for lo in range(0, args.seeds, chunk):
                n = min(chunk, args.seeds - lo)
                opps = [b for b in args.players + list(refs) if not all(
                    (name, a, b, args.seed + lo + i, side + 1, first) in have
                    for i in range(n)
                    for side, first in mirrors(scenario(name)["map"], args.policy_side))]
                if opps:
                    pitems.append((name, path, opps, list(range(n)), args.seed + lo, args.device, refs,
                                   args.policy_side, args.critic))
    print(f"{len(items)} scripted batches, {len(pitems)} checkpoint batches to play", flush=True)
    if pitems:
        # Threads in this one process, not processes: several processes with GPU contexts made
        # the amdgpu firmware (MES) fault and hang as they exited, resetting the GPU (README).
        # The games step in Rust without the GIL.
        import torch
        torch.set_num_threads(1)
        with ThreadPool(args.policy_workers) as pool, open(args.out, "a") as f:
            for k, games in enumerate(pool.imap_unordered(play_policy_item, pitems), 1):
                for g in games:
                    if key(g) not in have:
                        f.write(json.dumps(g) + "\n")
                f.flush()
                print(f"{k}/{len(pitems)} checkpoint batches", flush=True)
    if not items:
        return
    done = 0
    with Pool(args.workers) as pool, open(args.out, "a") as f:
        for games in pool.imap_unordered(play_item, items):
            for g in games:
                if key(g) not in have:
                    f.write(json.dumps(g) + "\n")
            f.flush()
            done += 1
            if done % 20 == 0 or done == len(items):
                print(f"{done}/{len(items)} batches", flush=True)


def fit(games: list[dict], players: list[str], prior: float = 0.0) -> np.ndarray:
    """Bradley-Terry ratings on the Elo scale with the anchor fixed. `prior` virtual draws per
    player against the anchor keep a player who never loses (or never wins) finite."""
    idx = {p: i for i, p in enumerate(players)}
    n = len(players)
    A = np.array([idx[g["a"]] for g in games] + [idx[p] for p in players for _ in range(int(prior))])
    B = np.array([idx[g["b"]] for g in games] + [idx[ANCHOR]] * (n * int(prior)))
    S = np.array([g["a_score"] for g in games] + [0.5] * (n * int(prior)))
    r = np.zeros(n)
    k = math.log(10) / 400
    for _ in range(5000):
        p = 1 / (1 + np.exp(-k * (r[A] - r[B])))
        grad = np.zeros(n)
        np.add.at(grad, A, S - p)
        np.add.at(grad, B, p - S)
        w = p * (1 - p)
        h = np.zeros(n)
        np.add.at(h, A, w)
        np.add.at(h, B, w)
        step = grad / (k * np.maximum(h, 1e-9))
        r += step
        r -= r[idx[ANCHOR]] - ANCHOR_RATING
        if np.max(np.abs(step)) < 1e-3:
            break
    return r


def rate_one(games: list[dict], player: str, fixed: dict[str, float]) -> tuple[float, float]:
    """The rating of `player` from its games against players of `fixed` rating, by maximum
    likelihood, and its standard error."""
    k = math.log(10) / 400
    gs = [(fixed[g["b"]], g["a_score"]) for g in games if g["a"] == player and g["b"] in fixed]
    gs += [(fixed[g["a"]], 1 - g["a_score"]) for g in games if g["b"] == player and g["a"] in fixed]
    r = 1500.0
    info = 1e-9
    for _ in range(100):
        p = [1 / (1 + math.exp(-k * (r - o))) for o, _ in gs]
        grad = sum(s - q for (_, s), q in zip(gs, p))
        info = sum(q * (1 - q) for q in p) + 1e-9
        step = grad / (k * info)
        r += max(-200.0, min(200.0, step))
        if abs(step) < 1e-3:
            break
    return r, 1 / (k * math.sqrt(info))


def cmd_rate(args) -> None:
    games = [json.loads(l) for l in open(args.games) if l.strip()]
    players = sorted({g["a"] for g in games} | {g["b"] for g in games})
    if ANCHOR not in players:
        raise SystemExit(f"the anchor {ANCHOR} has no games")
    groups = {"overall": games}
    for c in sorted({g["category"] for g in games}):
        groups[c] = [g for g in games if g["category"] == c]
    groups["holdout"] = [g for g in games if g["map"] in HOLDOUT]
    rng = random.Random(args.seed)
    table = {}
    for name, gs in groups.items():
        ps = sorted({g["a"] for g in gs} | {g["b"] for g in gs})
        if ANCHOR not in ps:
            continue
        r = fit(gs, ps, args.prior)
        boot = np.array([fit([gs[rng.randrange(len(gs))] for _ in gs], ps, args.prior)
                         for _ in range(args.bootstrap)])
        lo, hi = np.percentile(boot, 2.5, axis=0), np.percentile(boot, 97.5, axis=0)
        table[name] = {p: (r[i], lo[i], hi[i]) for i, p in enumerate(ps)}
        print(f"{name}: {len(gs)} games", flush=True)
    cols = list(table)
    order = sorted(players, key=lambda p: -table["overall"][p][0])
    lines = ["| Player | " + " | ".join(cols) + " |", "|---|" + "---|" * len(cols)]
    for p in order:
        cells = [f"{table[c][p][0]:.0f} ({table[c][p][1]:.0f}–{table[c][p][2]:.0f})" if p in table[c] else "–"
                 for c in cols]
        lines.append(f"| {p.removeprefix('ai:')} | " + " | ".join(cells) + " |")
    print("\n".join(lines))
    # Head to head, overall: the row player's score against the column player.
    pair = defaultdict(lambda: [0.0, 0])
    for g in games:
        pair[(g["a"], g["b"])][0] += g["a_score"]; pair[(g["a"], g["b"])][1] += 1
        pair[(g["b"], g["a"])][0] += 1 - g["a_score"]; pair[(g["b"], g["a"])][1] += 1
    print("\nScore of the row player against the column player (all scenarios):\n")
    print("| | " + " | ".join(p.removeprefix("ai:") for p in order) + " |")
    print("|---|" + "---|" * len(order))
    for p in order:
        cells = [f"{pair[(p, q)][0] / pair[(p, q)][1]:.2f}" if pair[(p, q)][1] else "–" for q in order]
        print(f"| {p.removeprefix('ai:')} | " + " | ".join(cells) + " |")
    if args.json:
        json.dump({c: {p: list(v) for p, v in t.items()} for c, t in table.items()}, open(args.json, "w"), indent=1)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    q = sub.add_parser("play", help="play the games not yet in --out")
    q.add_argument("--out", default="runs/benchmark/games.jsonl")
    q.add_argument("--players", type=lambda s: [x for x in s.split(",") if x], default=DEFAULT_PLAYERS,
                   help="scripted players (\"\": none, e.g. checkpoints against --rl-opponents only)")
    q.add_argument("--seeds", type=int, default=6, help="seeds per scenario and pair; 4 games each")
    q.add_argument("--seed", type=int, default=1000, help="the first seed")
    q.add_argument("--scenarios", default="",
                   help="categories to play (default all), e.g. combat,full; or one map's, e.g. setpiece:agincourt; "
                        "or legacy:N:SEED[:MAP+MAP][:fog|:nofog][:strat], N of model 1's scenarios drawn at random "
                        "(:strat: the same number per map)")
    q.add_argument("--workers", type=int, default=os.cpu_count() or 4)
    q.add_argument("--policies", type=lambda s: s.split(","), default=[], help="checkpoint paths")
    q.add_argument("--policy-workers", type=int, default=4, help="threads playing checkpoints (one GPU context)")
    q.add_argument("--seeds-per-batch", type=int, default=0,
                   help="seeds in one checkpoint batch (default all); smaller batches use less GPU memory")
    q.add_argument("--no-scripted", action="store_true", help="play only the checkpoints' games")
    q.add_argument("--rl-opponents", type=lambda s: s.split(","), default=[],
                   help="reference checkpoints the --policies also play")
    q.add_argument("--no-holdout", action="store_true", help="skip the holdout maps")
    q.add_argument("--holdout-only", action="store_true", help="play only the holdout maps")
    q.add_argument("--device", default=None, help="device for the checkpoints, e.g. cpu (default: the GPU if any)")
    q.add_argument("--critic", default=None,
                   help="a full-board critic (e.g. a run's train/critic-last.pt) that judges checkpoint games cut "
                        "at the round limit: the seat it values higher wins (critic_a in the record); keep these "
                        "games in their own --out, apart from games scored as draws")
    q.add_argument("--policy-side", type=int, default=0,
                   help="checkpoints play only this side (1 or 2), e.g. a side's own model; 0: both")
    r = sub.add_parser("rate", help="fit ratings to the games")
    r.add_argument("--games", default="runs/benchmark/games.jsonl")
    r.add_argument("--bootstrap", type=int, default=200)
    r.add_argument("--prior", type=float, default=1.0, help="virtual draws per player against the anchor")
    r.add_argument("--seed", type=int, default=0)
    r.add_argument("--json", default=None, help="also write the ratings here")
    args = p.parse_args(argv)
    {"play": cmd_play, "rate": cmd_rate}[args.cmd](args)


if __name__ == "__main__":
    main()
