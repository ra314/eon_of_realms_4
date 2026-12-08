"""PPO for the whole policy: every command of a turn, against the scripted AI or by self-play.

    # against the scripted AI, starting from behaviour cloning
    python -m aokrl.ppo --init runs/bc.pt --opponent ai:ave:hard --out runs/ppo
    # self-play against a pool of the policy's past snapshots
    python -m aokrl.ppo --init runs/bc.pt --opponent self --out runs/selfplay
    # self-play from scratch on the game's score: Time Limit rules, zero-sum score reward
    python -m aokrl.ppo --opponent self --victory time_limit --score-reward 1 --out runs/score
    # a mix of opponents: the environments are split evenly between them
    python -m aokrl.ppo --init runs/score/last.pt --opponent ai:ave:hard,ai:attila:hard,self --out runs/mix

Turns are many decisions long and several seats may be agents, so transitions are kept per
environment and learning seat: a transition's reward is what the seat earned until its next
decision, and its bootstrap value is the value at that decision (GAE over each seat's own
decisions). In self-play against the current policy both seats learn; against a snapshot, only
the learner's. See aok-rl/README.md.
"""

from __future__ import annotations

import argparse
import copy
import json
import os
import random
import signal
import time
from collections import deque
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import torch
import torch.nn.functional as F

from . import model as M
from .actors import Actors, Duty, is_packed, unpack
from .env import MultiEnv, VecEnv
from .lr_bandit import LrBandit


CANCEL_RESEARCH = 13  # the CancelResearch command's type in action_ints[:, 0] (aok-rl/src/action.rs)
END_TURN = 20  # the EndTurn command's type in action_ints[:, 0] (aok-rl/src/action.rs)


def gae(transitions: list[dict], gamma: float, lam: float, per_turn: bool = False):
    """Fills `adv` and `ret` in one environment's complete learner transitions, in order.

    With `per_turn`, `gamma` and `lam` apply once per game turn, at the agent's EndTurn, and not
    between the decisions inside a turn (one turn holds tens to hundreds of decisions; the
    Polytopia self-play bot's "turn clock", aok-rl/PLAN-superhuman.md Phase 1)."""
    adv = 0.0
    for t in reversed(range(len(transitions))):
        tr = transitions[t]
        g, l = gamma, lam
        et = tr["et"] if "et" in tr else tr["obs"]["action_ints"][tr["action"], 0] == END_TURN
        if per_turn and not et:
            g, l = 1.0, 1.0
        live = 0.0 if tr["done"] else 1.0
        # A game cut at its round limit (`--cap-bootstrap`) ends without `done`: its last step
        # bootstraps from the critic, and no advantage carries into the next game in the list.
        follows = t + 1 < len(transitions) and not tr["done"] and not tr.get("cut")
        delta = tr["reward"] + g * tr["next_value"] * live - tr["value"]
        adv = delta + g * l * live * (adv if follows else 0.0)
        tr["adv"], tr["ret"] = adv, adv + tr["value"]


def size_buckets(batch: list[dict], minibatch: int, rng: random.Random) -> list[list[dict]]:
    """Minibatches of similar map sizes (version 2 boards are padded to the largest in a
    minibatch): shuffled, sorted by area, cut, and the minibatches shuffled."""
    batch = batch[:]
    rng.shuffle(batch)
    batch.sort(key=lambda tr: tr["area"] if "area" in tr else tr["obs"]["cat"].shape[1] * tr["obs"]["cat"].shape[2])
    mbs = [batch[s:s + minibatch] for s in range(0, len(batch), minibatch)]
    rng.shuffle(mbs)
    return mbs


def size_class(o: dict) -> int:
    """Rollout batches group boards by size, since a version 2 batch is padded to its largest
    board: the training maps' longer side runs 16-26 (about half of them), 29-36, then 38-44.
    One mixed batch padded to 44x38 does about 1.6x the work of the three classes."""
    side = max(o["cat"].shape[-2:])
    return 0 if side <= 26 else 1 if side <= 36 else 2


def by_size(obs: list[dict]) -> list[list[int]]:
    groups: dict[int, list[int]] = {}
    for j, o in enumerate(obs):
        groups.setdefault(size_class(o), []).append(j)
    return list(groups.values())


def act_sized(model, obs: list[dict], device):
    """`M.act` over `obs`, one call per board-size class."""
    a, lp, v = np.zeros(len(obs), np.int64), np.zeros(len(obs), np.float32), np.zeros(len(obs), np.float32)
    for idx in by_size(obs):
        a[idx], lp[idx], v[idx] = M.act(model, [obs[j] for j in idx], device)
    return a, lp, v


def anchor_kl(anchor_logits: torch.Tensor, logits: torch.Tensor) -> torch.Tensor:
    """Mean KL(anchor || policy) over a minibatch; -inf logits (no action) count as 0."""
    pa = F.log_softmax(anchor_logits, -1)
    lp = F.log_softmax(logits, -1)
    valid = torch.isfinite(anchor_logits) & torch.isfinite(logits)
    terms = torch.where(valid, pa.exp() * (pa - lp), torch.zeros_like(lp))
    return terms.sum(-1).mean()


def split(n: int, weights: list[float]) -> list[int]:
    """`n` environments in proportion to `weights`, at least one each (largest remainders)."""
    if len(weights) > n:
        raise ValueError(f"{len(weights)} opponents for {n} environments")
    extra = n - len(weights)
    shares = [extra * w / sum(weights) for w in weights]
    counts = [1 + int(x) for x in shares]
    for k in sorted(range(len(weights)), key=lambda k: int(shares[k]) - shares[k])[:n - sum(counts)]:
        counts[k] += 1
    return counts


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--init", default=None, help="checkpoint to start from (e.g. behaviour cloning)")
    p.add_argument("--resume", action="store_true", help="continue OUT/last.pt (and the games it left under way)")
    p.add_argument("--fresh-games", action="store_true", help="--resume: start new games instead")
    p.add_argument("--out", default="runs/ppo")
    p.add_argument("--dump-values", default=None,
                   help="a JSONL file: each finished game's learner values and rewards per decision (critic diagnostics)")
    p.add_argument("--dump-obs", default=None,
                   help="with --dump-values: a directory; each finished game's every --dump-obs-every-th learner "
                        "observation (boards and globals) goes to one .npz there (critic datasets, aokrl.value_lab)")
    p.add_argument("--dump-obs-every", type=int, default=8)
    p.add_argument("--critic", default=None,
                   help="a separate value network (e.g. from aokrl.value_lab --save) for the advantages, with "
                        "its own optimizer; the policy's own value head is then unused. Saved as OUT/critic-last.pt")
    p.add_argument("--critic-lr", type=float, default=1e-4)
    p.add_argument("--critic-full", action="store_true",
                   help="with --critic: the critic sees the true state, nothing hidden (the policy still sees "
                        "only its own view); training only (aok-rl/PLAN-superhuman.md, Phase 1)")
    p.add_argument("--critic-replay", type=int, default=0, metavar="K",
                   help="with --critic: the critic learns, after each update's policy epochs, in one pass over every "
                        "decision of the last K updates (all of them, not the --train-fraction share) instead of "
                        "alongside the policy: more games per critic step (aokrl.value_lab: it is short of games)")
    p.add_argument("--opponent", default="ai:ave:hard",
                   help="ai:PERSONALITY:DIFFICULTY, self, or hybrid:PERSONALITY:DIFFICULTY:ROUNDS (the scripted AI "
                        "up to ROUNDS, then the live policy); several, comma-separated, split the environments")
    p.add_argument("--envs", type=int, default=16)
    p.add_argument("--steps", type=int, default=128, help="decisions per environment per update")
    p.add_argument("--updates", type=int, default=2000)
    p.add_argument("--lr", type=float, default=2.5e-4)
    p.add_argument("--gamma", type=float, default=0.999)
    p.add_argument("--lam", type=float, default=0.95)
    p.add_argument("--turn-gae", action="store_true",
                   help="--gamma and --lam apply per game turn (at the agent's EndTurn), not per decision")
    p.add_argument("--clip", type=float, default=0.2)
    p.add_argument("--epochs", type=int, default=3)
    p.add_argument("--profile-learn", action="store_true",
                   help="time the learning pass's parts (synchronises the GPU between them; slower)")
    p.add_argument("--train-fraction", type=float, default=1.0,
                   help="learn from this random share of each update's decisions (more games per update "
                        "for the same learning cost: e.g. twice the --envs at 0.5)")
    p.add_argument("--minibatch", type=int, default=256)
    p.add_argument("--adv-floor", type=float, default=0.0,
                   help="advantages are divided by max(std, this) (the Polytopia bot used 0.01)")
    p.add_argument("--accum", type=int, default=1,
                   help="minibatches whose gradients add up before each optimizer step (the policy's and the "
                        "separate critic's): a step of --minibatch × --accum decisions in GPU memory for one "
                        "--minibatch (the Polytopia bot's lesson: more, smaller steps were noisier and worse)")
    p.add_argument("--ent-coef", type=float, default=0.01)
    p.add_argument("--balanced-ent", action="store_true",
                   help="with PolicyV3: regularise action-type-balanced entropy instead of flat entropy, "
                        "so high-count action types (MoveUnit) are never favoured over Build/Train/Attack")
    p.add_argument("--item-ent-coef", type=float, default=0.0,
                   help="with PolicyV3: bonus on normalized item-level entropy over distinct Build/Train/Research items")
    p.add_argument("--vf-coef", type=float, default=0.5)
    p.add_argument("--critic-warmup", type=int, default=0,
                   help="first updates that train only the value head (calibrates it for --init)")
    p.add_argument("--target-kl", type=float, default=None,
                   help="stop an update's epochs early once their mean KL exceeds this")
    p.add_argument("--kl-adaptive-lr", type=float, default=None, metavar="KL",
                   help="adapt the learning rate to keep each update's mean KL near KL: divide it "
                        "by 1.5 above 2 KL, multiply by 1.5 below KL / 2 (as rsl_rl); --lr starts it")
    p.add_argument("--lr-arms", type=lambda s: [float(x) for x in s.split(",")], default=None,
                   help="candidate learning rates, chosen by a bandit (LRRL, aokrl.lr_bandit) in place of --lr")
    p.add_argument("--lr-bandit-every", type=int, default=5, help="--lr-arms: updates per bandit round")
    p.add_argument("--lr-bandit-step", type=float, default=0.2, help="--lr-arms: the bandit's step size")
    p.add_argument("--lr-bandit-decay", type=float, default=0.9,
                   help="--lr-arms: each round's discount of the bandit's weights")
    p.add_argument("--lr-min", type=float, default=1e-5, help="--kl-adaptive-lr: the lowest rate")
    p.add_argument("--lr-max", type=float, default=1e-3, help="--kl-adaptive-lr: the highest rate")
    p.add_argument("--expert-coef", type=float, default=0.0,
                   help="weight of a cross-entropy pull toward the scripted expert's choice")
    p.add_argument("--expert-decay", type=float, default=0.999, help="per update")
    p.add_argument("--expert", default="ave:hard")
    p.add_argument("--shaping", type=float, default=0.0)
    p.add_argument("--draw-score-weight", type=float, default=0.0)
    p.add_argument("--cap-bootstrap", action="store_true",
                   help="a game stopped at its round limit is not scored: its last step bootstraps from "
                        "the critic (the Polytopia bot's capped games; use with --draw-reward 0)")
    p.add_argument("--draw-reward", type=float, default=0.0,
                   help="a draw's fixed reward; below 0, holding out for the round limit costs")
    p.add_argument("--step-penalty", type=float, default=0.0,
                   help="small cost subtracted from every non-EndTurn decision's reward to discourage "
                        "reversible no-op command loops (CancelResearch, Trade, Wait) inside a turn")
    p.add_argument("--cancel-research-penalty", type=float, default=0.0,
                   help="small reward penalty on CancelResearch (type 13) only, stopping zero-cost "
                        "StartResearch<->CancelResearch loops without penalizing real actions")
    p.add_argument("--income-reward", type=float, default=0.0,
                   help="economy agent: each turn the agent earns this x its income / 1000 (env income_reward)")
    p.add_argument("--result-scale", type=float, default=1.0,
                   help="multiplies the win / draw / loss reward (env result_scale; 0: income and shaping only)")
    p.add_argument("--survival-reward", type=float, default=0.0,
                   help="a loss earns -1 + this x rounds survived / pace (--reward-rounds), so lasting longer pays")
    p.add_argument("--speed-reward", type=float, default=0.0,
                   help="a win earns 1 + this x (1 - rounds taken / pace), so winning sooner pays")
    p.add_argument("--reward-rounds", type=int, default=0,
                   help="the pace of --survival-reward and --speed-reward in rounds, in place of --max-rounds")
    p.add_argument("--score-reward", type=float, default=0.0,
                   help="weight of the zero-sum score reward (change of own minus enemy score, in thousands)")
    p.add_argument("--score-potential", action="store_true",
                   help="take the score reward back at the match's end, so it only guides and the "
                        "return is the result alone (a lead never turned into a win earns nothing)")
    p.add_argument("--victory", default="conquest",
                   help="conquest, wonder or time_limit; several, comma-separated, for one per episode")
    p.add_argument("--age", default="dark",
                   help="starting age: dark, feudal, castle or imperial; several, comma-separated, for one per episode")
    p.add_argument("--fog", default="on", help="fog of war: on, off or random (per episode)")
    p.add_argument("--blackmap", default="on", help="blackmap: on, off or random (per episode)")
    p.add_argument("--heroes", action=argparse.BooleanOptionalAction, default=True)
    p.add_argument("--civs", default="", help="one civilization per seat, e.g. FRANKS,FRANKS; default random")
    p.add_argument("--shuffle-seats", action=argparse.BooleanOptionalAction, default=True,
                   help="rotate seats each episode; --no-shuffle-seats keeps the agent first to move")
    p.add_argument("--agent-side", type=int, default=0,
                   help="start the agent on this side (1-based starting position); 0: any")
    p.add_argument("--civ-specials", action=argparse.BooleanOptionalAction, default=True,
                   help="civilization bonuses; with --no-heroes too, the civilizations play alike")
    p.add_argument("--obs-size", type=int, default=32, help="version 1: observation grid; maps must fit in it")
    p.add_argument("--obs-version", type=int, default=2,
                   help="observations of a fresh network: 2 (aok-rl/NETWORK.md) or 1")
    p.add_argument("--score-globals", action=argparse.BooleanOptionalAction, default=True,
                   help="show the network both players' scores (an --init checkpoint without them is widened)")
    p.add_argument("--mode-globals", action=argparse.BooleanOptionalAction, default=True,
                   help="show the network the match's settings: victory, fog, blackmap, map size")
    p.add_argument("--option-globals", action=argparse.BooleanOptionalAction, default=False,
                   help="show the network the match options: heroes, civilization specials, garrison, "
                        "building attacks, TC walls, wrapping map, Joan's conversion")
    p.add_argument("--random-options", default="",
                   help="settings drawn on or off each episode: heroes,specials,garrison,fire,walls,wrap,convert")
    p.add_argument("--max-rounds", type=int, default=80)
    p.add_argument("--max-commands-per-turn", type=int, default=200)
    p.add_argument("--maps", default=None)
    p.add_argument("--save-every", type=int, default=10)
    p.add_argument("--snapshot-every", type=int, default=25, help="self-play: updates between snapshots")
    p.add_argument("--pool-size", type=int, default=10)
    p.add_argument("--pool-add", type=lambda s: s.split(","), default=[],
                   help="self-play: checkpoints in the pool from the start, never dropped (e.g. the best saved)")
    p.add_argument("--midgame-share", type=float, default=0.0,
                   help="mid-game starts (PLAN-superhuman.md Phase 1 item 4): the share of new games that replay a "
                        "stored position of an earlier game against the same opponent instead of a new match")
    p.add_argument("--midgame-buffer", type=int, default=2000, help="stored positions per opponent")
    p.add_argument("--midgame-every", type=int, default=64,
                   help="collection steps between storing positions (a few games each time) and queueing starts")
    p.add_argument("--latest-prob", type=float, default=0.5,
                   help="self-play: chance an episode is against the current policy, not a snapshot")
    p.add_argument("--channels", type=int, default=64)
    p.add_argument("--blocks", type=int, default=None, help="default: 8 for version 2, 4 for version 1")
    p.add_argument("--amp", action=argparse.BooleanOptionalAction, default=True,
                   help="fp16 autocast on a GPU")
    p.add_argument("--anchor-coef", type=float, default=0.0,
                   help="weight of KL(starting policy || policy): keeps --init's behaviour (AlphaStar)")
    p.add_argument("--anchor-decay", type=float, default=0.999, help="per update")
    p.add_argument("--device", default=None)
    p.add_argument("--seed", type=int, default=0)
    p.add_argument("--map-weights", type=lambda s: [float(x) for x in s.split(",")], default=None,
                   help="one weight per --maps entry: each episode draws its entry in proportion")
    p.add_argument("--map-max-rounds", type=lambda s: [int(x) for x in s.split(",")], default=None,
                   help="the round limit per --maps entry (0: --max-rounds), for maps whose games run longer")
    p.add_argument("--map-reward-rounds", type=lambda s: [int(x) for x in s.split(",")], default=None,
                   help="one --reward-rounds per --maps entry, for maps whose matches differ in length")
    p.add_argument("--opponent-weights", type=lambda s: [float(x) for x in s.split(",")], default=None,
                   help="one weight per --opponent: the environments split in proportion (at least one each)")
    p.add_argument("--opponent-sampling", action="store_true",
                   help="each environment draws its opponent from --opponent-weights, instead of a "
                        "share of the environments in proportion to them, at least one each")
    p.add_argument("--actors", type=int, default=0,
                   help="play the games in this many processes while the learner trains (aokrl.actors); 0: "
                        "one process that plays, then learns. Self-play, scripted and hybrid opponents; not "
                        "--dump-values, --midgame-share, --lr-arms or --critic-replay")
    p.add_argument("--actor-processes", action="store_true",
                   help="--actors: one process per actor instead of threads of this one. Only on a machine whose "
                        "GPUs take several processes (several GPUs, or NVIDIA); never on the AMD desktop "
                        "(aok-rl/LEARNINGS.md: several GPU processes crashed its driver)")
    p.add_argument("--actor-devices", default=None,
                   help="--actors: comma-separated devices dealt to the actors in turn (e.g. cuda:0,cuda:1); default --device")
    p.add_argument("--max-lag", type=int, default=2,
                   help="--actors: a chunk played with weights more than this many updates old is dropped")
    p.add_argument("--env-threads", type=int, default=0,
                   help="Rust threads per environment group (per actor with --actors); 0: one per CPU")
    p.add_argument("--duty", type=float, default=1.0,
                   help="each process works at most this share of the time and sleeps the rest (a cap on CPU "
                        "and GPU use on a shared machine; 1: no cap)")
    p.add_argument("--min-free-gb", type=float, default=0.0,
                   help="--actors: an actor waits before each chunk while the machine has less memory available")
    args = p.parse_args(argv)
    if args.actors:
        bad = [f for f, on in (("--dump-values", args.dump_values), ("--midgame-share", args.midgame_share > 0),
                               ("--lr-arms", args.lr_arms), ("--critic-replay", args.critic_replay)) if on]
        if bad:
            raise SystemExit(f"--actors does not support {', '.join(bad)}")
    if not 0 < args.duty <= 1:
        raise SystemExit("--duty must be in (0, 1]")

    opponents = args.opponent.split(",")
    selfplay = "self" in opponents
    os.makedirs(args.out, exist_ok=True)
    device = M.pick_device(args.device)
    last = os.path.join(args.out, "last.pt")
    net = ckpt = None
    if args.resume:
        net, ckpt = M.load(last, device)
    elif args.init:
        net, _ = M.load(args.init, device)
    # A resumed run, or a version 2 network, keeps the observations it was trained on.
    if args.resume or (net is not None and net.spec.get("version", 1) >= 2):
        score_globals = net.spec.get("score_globals", False)
        mode_globals = net.spec.get("mode_globals", False)
        option_globals = net.spec.get("option_globals", False)
        obs_size = net.spec["size"]
        version = net.spec.get("version", 1)
    else:
        score_globals, mode_globals, obs_size = args.score_globals, args.mode_globals, args.obs_size
        option_globals = args.option_globals
        version = net.spec.get("version", 1) if net is not None else args.obs_version
    config = {
        "max_rounds": args.max_rounds,
        "max_commands_per_turn": args.max_commands_per_turn,
        "shaping": args.shaping,
        "draw_score_weight": args.draw_score_weight,
        "draw_reward": args.draw_reward,
        "survival_reward": args.survival_reward,
        "speed_reward": args.speed_reward,
        "reward_rounds": args.reward_rounds,
        "score_reward": args.score_reward,
        "score_potential": args.score_potential,
        "critic_full": bool(args.critic_full),
        # Only when set: an env built before these keys existed still accepts the config.
        **({"income_reward": args.income_reward} if args.income_reward else {}),
        **({"result_scale": args.result_scale} if args.result_scale != 1.0 else {}),
        "score_globals": score_globals,
        "mode_globals": mode_globals,
        "option_globals": option_globals,
        "obs_size": obs_size,
        "obs_version": version,
        "victory": args.victory,
        "age": args.age,
        "fog_of_war": args.fog,
        "blackmap": args.blackmap,
        "heroes": args.heroes,
        "civs": [c for c in args.civs.split(",") if c],
        "shuffle_seats": args.shuffle_seats,
        "agent_position": args.agent_side - 1 if args.agent_side > 0 else None,
        "civ_specials": args.civ_specials,
        "random_options": args.random_options,
    }
    if args.expert_coef > 0:
        config["expert"] = args.expert
    if args.maps:
        config["maps"] = args.maps.split(",")
    if args.map_weights:
        config["map_weights"] = args.map_weights
    if args.map_reward_rounds:
        config["map_reward_rounds"] = args.map_reward_rounds
    if args.map_max_rounds:
        config["map_max_rounds"] = args.map_max_rounds
    # New games after a resume get new seeds (they used to repeat the first segment's games).
    resumed_at = ckpt["update"] if args.resume else 0
    rng = random.Random(args.seed * 1_000_003 + resumed_at)
    torch.manual_seed(args.seed)
    # The environments split evenly between the opponents (the first ones get any remainder),
    # or in proportion to --opponent-weights, or each draws its opponent from them
    # (--opponent-sampling: an opponent may get none).
    if args.opponent_weights:
        if len(args.opponent_weights) != len(opponents):
            raise SystemExit("--opponent-weights: one per --opponent")
        if args.opponent_sampling:
            draw = random.Random(f"{args.seed}:{args.opponent_weights}")
            picks = draw.choices(range(len(opponents)), weights=args.opponent_weights, k=args.envs)
            counts = [picks.count(k) for k in range(len(opponents))]
        else:
            counts = split(args.envs, args.opponent_weights)
    else:
        counts = [args.envs // len(opponents) + (k < args.envs % len(opponents)) for k in range(len(opponents))]
    env_parts = [(o, c) for o, c in zip(opponents, counts) if c > 0]
    env_seed = args.seed * 1_000_003 + 17 + resumed_at * 104_729
    if args.actors:
        # The actors hold the games; one environment here gives the observation spec.
        env = VecEnv({**config, "seats": ["agent", "agent"] if env_parts[0][0] == "self" else ["agent", env_parts[0][0]]},
                     1, env_seed, 1)
    else:
        env = MultiEnv([({**config, "seats": ["agent", "agent"] if o == "self" else ["agent", o]}, c)
                        for o, c in env_parts], seed=env_seed, threads=args.env_threads or None)
    # Each environment's opponent, and whether it is self-play.
    opp_of = [o for o, c in zip(opponents, counts) for _ in range(c)]
    is_self = [o == "self" for o in opp_of]

    start, pool_states = 0, []
    if args.resume:
        start, pool_states = ckpt["update"], ckpt.get("pool", [])
        # A smaller --pool-size takes effect now: the oldest snapshots after the first and --pool-add go.
        while len(pool_states) > args.pool_size:
            pool_states.pop(1 + len(args.pool_add))
        args.expert_coef = ckpt.get("expert_coef", args.expert_coef)
    elif args.init:
        if version < 2:
            M.fit_to_spec(net, env.spec)
    else:
        blocks = args.blocks or (8 if version >= 2 else 4)
        net = M.build(env.spec, channels=args.channels, blocks=blocks).to(device)
    opt = torch.optim.Adam(net.parameters(), lr=args.lr, eps=1e-5)
    if args.resume:
        opt.load_state_dict(ckpt["opt"])
        args.anchor_coef = ckpt.get("anchor_coef", args.anchor_coef)
    # The optimizer's state carries the rate it was saved with: an adapted rate continues across
    # resumes; otherwise --lr applies, so a resumed run can change it.
    lr = ckpt["lr"] if args.resume and args.kl_adaptive_lr and "lr" in ckpt else args.lr
    for g in opt.param_groups:
        g["lr"] = lr
    critic_opt = torch.optim.Adam(net.value.parameters(), lr=args.lr, eps=1e-5)
    # --critic: a separate value network; a resume continues the one it saved.
    critic = None
    if args.critic:
        cpath = os.path.join(args.out, "critic-last.pt")
        cpath = cpath if args.resume and os.path.exists(cpath) else args.critic
        critic, cck = M.load(cpath, device)
        sep_opt = torch.optim.Adam(critic.parameters(), lr=args.critic_lr, eps=1e-5)
        if cck.get("critic_opt") is not None and cpath != args.critic:
            sep_opt.load_state_dict(cck["critic_opt"])
        for g in sep_opt.param_groups:
            g["lr"] = args.critic_lr
        sep_scaler = torch.amp.GradScaler("cuda", enabled=args.amp and device.type == "cuda")
        print(f"separate critic from {cpath}", flush=True)
    if args.critic_full and critic is None:
        raise SystemExit("--critic-full needs --critic")

    def cobs(o):
        """The critic's input: with --critic-full the true state, otherwise the policy's own view."""
        if not args.critic_full:
            return o
        return {"cat": o["full_cat"], "num": o["full_num"], "globals": o["full_globals"],
                "action_ints": o["action_ints"], "action_floats": o["action_floats"]}

    if args.critic_replay and critic is None:
        raise SystemExit("--critic-replay needs --critic")
    replay = deque(maxlen=args.critic_replay) if args.critic_replay else None
    bandit = None
    if args.lr_arms:
        if args.kl_adaptive_lr:
            raise SystemExit("--lr-arms and --kl-adaptive-lr both set the learning rate")
        bandit = LrBandit(args.lr_arms, every=args.lr_bandit_every, step=args.lr_bandit_step,
                          decay=args.lr_bandit_decay, seed=args.seed)
        if args.resume and "lr_bandit" in ckpt:
            bandit.load_state_dict(ckpt["lr_bandit"])
    amp = args.amp and device.type == "cuda"
    scaler = torch.amp.GradScaler("cuda", enabled=amp)
    # The policy to stay near (--anchor-coef): the starting checkpoint, frozen.
    anchor = None
    if args.anchor_coef > 0:
        src = ckpt.get("anchor") if args.resume else None
        if src is None and args.init:
            src = M.load(args.init, device)[0].state_dict()
        if src is not None:
            anchor = M.build(net.spec, **net.hparams).to(device)
            anchor.load_state_dict(src)
            anchor.eval()
    if args.pool_size <= 1 + len(args.pool_add):
        raise SystemExit("--pool-size must leave room for snapshots beside the first and --pool-add")
    if selfplay and not pool_states:
        pool_states.append(copy.deepcopy(net.state_dict()))
        # Past checkpoints to play from the start (e.g. the best saved ones), kept like the first.
        for path in args.pool_add:
            m, _ = M.load(path, device)
            # Another architecture (a CNN checkpoint against the entity transformer) keeps its own.
            pool_states.append(m.state_dict() if m.hparams == net.hparams else
                               {"__hparams__": m.hparams, "__spec__": m.spec, "__state__": m.state_dict()})

    def pool_model(k: int):
        e = pool_states[k]
        if "__state__" in e:
            m = M.build(e["__spec__"], **e["__hparams__"]).to(device)
            m.load_state_dict(e["__state__"])
        else:
            m = M.build(net.spec, **net.hparams).to(device)
            m.load_state_dict(e)
        m.eval()
        return m

    pool = [] if args.actors else [pool_model(k) for k in range(len(pool_states))]
    n = env.num_envs
    learner_seat = [0] * n
    opponent = [None] * n  # self-play: None for the live policy, else a pool index
    # Per environment and seat: the transition awaiting its reward, and the complete ones.
    open_tr: list[dict[int, dict]] = [{} for _ in range(n)]
    complete: list[dict[int, list[dict]]] = [{} for _ in range(n)]
    results = deque(maxlen=200)  # 1 win, 0 draw, -1 loss, for the learner
    lengths = deque(maxlen=200)
    margins = deque(maxlen=200)  # the learner's final score minus the opponent's
    by_opponent = {o: deque(maxlen=100) for o in opponents}  # results per opponent
    by_case = {}  # results per opponent, map, the learner's starting position and turn order

    def learning(i: int, seat: int) -> bool:
        return seat == learner_seat[i] or (is_self[i] and opponent[i] is None)
    stats_sum = {"hidden_refusals": 0, "forced_end_turns": 0, "ai_failures": 0, "agent_commands": 0}
    # Learner decisions where an attack was legal, and how many of them attacked.
    attack_legal = deque(maxlen=20000)
    log = open(os.path.join(args.out, "log.jsonl"), "a")
    episodes = open(os.path.join(args.out, "episodes.jsonl"), "a")  # one line per finished episode
    dump = open(args.dump_values, "a") if args.dump_values else None
    trace: dict = {}  # (env, seat) -> [[value, reward], ...] of the game under way (--dump-values)
    shots: dict = {}  # (env, seat) -> [(decision index, cat, num, globals), ...] (--dump-obs)
    if args.dump_obs:
        os.makedirs(args.dump_obs, exist_ok=True)

    def remember(i: int, seat: int, tr: dict):
        t_ = trace.setdefault((i, seat), [])
        if args.dump_obs and len(t_) % args.dump_obs_every == 0:
            o_ = tr["obs"]
            shots.setdefault((i, seat), []).append((len(t_), o_["cat"], o_["num"], o_["globals"]))
        t_.append([tr["value"], tr["reward"]])

    def new_episode(i: int, o: dict):
        # In self-play the learner takes a random seat, or with --agent-side that side's seat (a map
        # with fixed positions: seat i starts at position i).
        if is_self[i]:
            learner_seat[i] = args.agent_side - 1 if args.agent_side > 0 else rng.randrange(2)
        else:
            learner_seat[i] = o["seat"]
        if is_self[i]:
            opponent[i] = None if rng.random() < args.latest_prob else rng.randrange(len(pool))

    # A resumed run continues the games its last save left under way (`--resume`): each saved
    # game goes to an environment with the same opponent (the split may have changed), replays
    # there and keeps its learner seat and pool opponent; the others start new games.
    saved = ckpt.get("games") if args.resume and ckpt is not None and not args.fresh_games else None
    snaps = [None] * n
    keep = {}
    if saved:
        queue = {}
        for g in saved:
            queue.setdefault(g["opponent"], []).append(g)
        for i in range(n):
            if queue.get(opp_of[i]):
                g = queue[opp_of[i]].pop()
                if g["pool"] is None or g["pool"] < len(pool):
                    snaps[i], keep[i] = g["snapshot"], g
    if args.actors:
        obs = []
    elif any(s is not None for s in snaps):
        obs, errors = env.restore(snaps)
        failed = [e for i, e in enumerate(errors) if snaps[i] is not None and e]
        print(f"resumed {sum(s is not None for s in snaps) - len(failed)} of {len(saved)} saved games"
              + (f"; {len(failed)} replays failed, e.g. {failed[0]}" if failed else ""), flush=True)
    else:
        obs, errors = env.reset(), [None] * n
    for i, o in enumerate(obs):  # (none with --actors)
        if i in keep and not errors[i]:
            learner_seat[i], opponent[i] = keep[i]["learner_seat"], keep[i]["pool"]
        else:
            new_episode(i, o)
    ep_start = [start + 1] * n  # the update each environment's game began in (--lr-arms credit)

    # Mid-game starts: positions by opponent; an environment decides once per game whether its
    # next game is one. Not for hybrid opponents: a stored position may be the hybrid seat's
    # decision, and the learner's seat is taken from a game's first decision.
    mid_buf: dict[str, list] = {o: [] for o in opponents}
    mid_ok = [args.midgame_share > 0 and not o.startswith("hybrid:") for o in opp_of]
    mid_decided = [False] * n
    mid_steps = 0

    def midgame(obs_):
        nonlocal mid_steps
        for i, o_ in enumerate(obs_):
            if o_["ended"] is not None:
                mid_decided[i] = False
        mid_steps += 1
        if mid_steps % args.midgame_every:
            return
        snaps = env.snapshot()
        live = [i for i in range(n) if mid_ok[i] and snaps[i] is not None]
        for i in rng.sample(live, min(4, len(live))):
            buf = mid_buf[opp_of[i]]
            if len(buf) < args.midgame_buffer:
                buf.append(snaps[i])
            else:
                buf[rng.randrange(len(buf))] = snaps[i]
        queue = []
        for i in range(n):
            if mid_ok[i] and not mid_decided[i]:
                mid_decided[i] = True
                buf = mid_buf[opp_of[i]]
                if buf and rng.random() < args.midgame_share:
                    queue.append((i, rng.choice(buf)))
        if queue:
            env.queue_starts(queue)

    actors = None
    if args.actors:
        signal.signal(signal.SIGTERM, lambda *_: (_ for _ in ()).throw(SystemExit("SIGTERM")))
        games_in_actors = bool(args.resume and ckpt.get("games_in") == "actors")
        actors = Actors(args, config, env_parts, net, critic, pool_states,
                        None if games_in_actors or args.fresh_games or not args.resume else ckpt.get("games"),
                        games_in_actors, start, env_seed)
    duty = Duty(args.duty)
    prefetch = ThreadPoolExecutor(2)
    pin = device.type == "cuda"

    def host_inputs(mb):
        """A minibatch's network inputs on the host: the policy's, and the critic's with --critic-full."""
        obs_ = [unpack(tr["obs"]) if is_packed(tr["obs"]) else tr["obs"] for tr in mb]
        hb = M.collate(obs_, "cpu")
        hcb = M.collate([cobs(o_) for o_ in obs_], "cpu") if critic is not None and args.critic_full else None
        if pin:
            hb = {k: v.pin_memory() if torch.is_tensor(v) else v for k, v in hb.items()}
            if hcb is not None:
                hcb = {k: v.pin_memory() if torch.is_tensor(v) else v for k, v in hcb.items()}
        return hb, hcb

    def to_device(h):
        return {k: v.to(device, non_blocking=True) if torch.is_tensor(v) else v for k, v in h.items()}
    try:
        for update in range(start + 1, args.updates + 1):
            t0 = time.time()
            if bandit is not None and update > args.critic_warmup:
                lr = bandit.lr(update)
                for g in opt.param_groups:
                    g["lr"] = lr
            dropped, lags, actor_info = 0, [], {}
            if actors is None:
                collected = 0
                net.eval()
                # Where collection time goes (each part ends in a device sync: .cpu() or the env).
                tm = dict.fromkeys(("policy", "critic", "pool", "env", "midgame"), 0.0)
                steps_taken = 0
                while collected < args.steps * n:
                    steps_taken += 1
                    for i, o in enumerate(obs):
                        end = o["ended"]
                        if end is None:
                            continue
                        me = learner_seat[i]
                        capped = end["winner"] is None and args.cap_bootstrap
                        for seat, tr in open_tr[i].items():
                            tr["reward"] += end["rewards"][seat]
                            if capped:
                                # No observation follows the round limit: the critic's value of this
                                # seat's last decision stands in for the cut-off rest of the game.
                                tr["next_value"], tr["done"], tr["cut"] = tr["value"], False, True
                            else:
                                tr["next_value"], tr["done"] = 0.0, True
                            complete[i].setdefault(seat, []).append(tr)
                            if dump:
                                remember(i, seat, tr)
                        open_tr[i] = {}
                        w = end["winner"]
                        result = 0 if w is None else (1 if w == me else -1)
                        results.append(result)
                        by_opponent[opp_of[i]].append(result)
                        if dump:
                            for seat in [s_ for (j_, s_) in trace if j_ == i]:
                                w_ = end["winner"]
                                partial_ = ep_start[i] == start + 1 and start > 0
                                sh = shots.pop((i, seat), [])
                                if args.dump_obs and sh and not partial_:
                                    vr_ = np.array(trace[(i, seat)], np.float32)
                                    np.savez_compressed(
                                        os.path.join(args.dump_obs, f"u{update:05d}-e{i:03d}-s{seat}.npz"),
                                        t=np.array([x[0] for x in sh]), cat=np.stack([x[1] for x in sh]),
                                        num=np.stack([x[2] for x in sh]), globals=np.stack([x[3] for x in sh]),
                                        vr=vr_, result=0 if w_ is None else (1 if w_ == seat else -1),
                                        map=end["map"], opponent=opp_of[i], scenario=end["scenario"], rounds=end["rounds"])
                                dump.write(json.dumps({
                                    "update": update, "opponent": opp_of[i], "map": end["map"], "scenario": end["scenario"],
                                    "rounds": end["rounds"], "result": 0 if w_ is None else (1 if w_ == seat else -1),
                                    "partial": partial_,
                                    "vr": [[round(v_, 4), round(r_, 4)] for v_, r_ in trace.pop((i, seat))]}) + "\n")
                        if bandit is not None:
                            bandit.game(opp_of[i], (result + 1) / 2, ep_start[i], update)
                        ep_start[i] = update
                        episodes.write(json.dumps({"update": update, "opponent": opp_of[i], "scenario": end["scenario"],
                                                   "result": result, "rounds": end["rounds"]}) + "\n")
                        order = "first" if end.get("first", 0) == me else "second"
                        case = f"{opp_of[i]}|{end['map']}|side {end['positions'][me] + 1}|{order}"
                        by_case.setdefault(case, deque(maxlen=60)).append(result)
                        lengths.append(end["rounds"])
                        sc = end["scores"]
                        margins.append(sc[me] - max(x for k, x in enumerate(sc) if k != me))
                        for k in stats_sum:
                            stats_sum[k] += end["stats"][k]
                        new_episode(i, o)

                    actions = np.zeros(n, np.int64)
                    mine = [i for i in range(n) if learning(i, obs[i]["seat"])]
                    if mine:
                        tq = time.perf_counter()
                        a, logp, v = act_sized(net, [obs[i] for i in mine], device)
                        tm["policy"] += time.perf_counter() - tq
                        if critic is not None:
                            tq = time.perf_counter()
                            critic.eval()
                            co = [cobs(obs[i]) for i in mine]
                            v = np.zeros(len(mine), np.float32)
                            with torch.no_grad(), M.autocast(device):
                                for idx in by_size(co):
                                    v[idx] = critic.state_value(M.collate([co[j] for j in idx], device)).float().cpu().numpy()
                            tm["critic"] += time.perf_counter() - tq
                        for j, i in enumerate(mine):
                            o = obs[i]
                            seat = o["seat"]
                            if seat in open_tr[i]:
                                tr = open_tr[i][seat]
                                tr["reward"] += o["reward"]
                                tr["next_value"], tr["done"] = float(v[j]), False
                                complete[i].setdefault(seat, []).append(tr)
                                if dump:
                                    remember(i, seat, tr)
                            types = o["action_ints"][:, 0]
                            act_t = int(types[a[j]])
                            is_et = act_t == END_TURN
                            step_r = 0.0 if is_et else -args.step_penalty
                            if act_t == CANCEL_RESEARCH:
                                step_r -= args.cancel_research_penalty
                            open_tr[i][seat] = {"obs": o, "action": int(a[j]), "logp": float(logp[j]),
                                                "value": float(v[j]),
                                                "reward": step_r,
                                                "expert": int(o["expert"])}
                            if (types == 1).any():
                                attack_legal.append(int(types[a[j]] == 1))
                            actions[i] = a[j]
                        collected += len(mine)
                    others = [i for i in range(n) if not learning(i, obs[i]["seat"])]
                    groups: dict = {}
                    for i in others:
                        groups.setdefault(opponent[i], []).append(i)
                    tq = time.perf_counter()
                    for k, idx in groups.items():
                        m = net if k is None else pool[k]
                        a, _, _ = act_sized(m, [obs[i] for i in idx], device)
                        actions[idx] = a
                    tm["pool"] += time.perf_counter() - tq
                    tq = time.perf_counter()
                    obs = env.step(actions)
                    tm["env"] += time.perf_counter() - tq
                    if args.midgame_share > 0:
                        tq = time.perf_counter()
                        midgame(obs)
                        tm["midgame"] += time.perf_counter() - tq

                batch = []
                for i in range(n):
                    for trs in complete[i].values():
                        gae(trs, args.gamma, args.lam, args.turn_gae)
                        batch.extend(trs)
                    complete[i] = {}
                collect_s = time.time() - t0
            else:
                # The actors played these while the last update trained (aokrl.actors).
                # 0.98 slack: on update 1/resume, open_tr holds ~2*envs pending transitions so 2 chunks
                # land ~1% below steps*envs; without slack gather waits for an unnecessary extra chunk.
                batch, infos, dropped, collect_s = actors.gather(int(args.steps * args.envs * 0.98), update)
                tm = {}
                steps_taken = sum(x["steps"] for x in infos)
                for x in infos:
                    lags.append(x["lag"])
                    for k in ("policy", "critic", "pool", "env"):
                        tm[k] = tm.get(k, 0.0) + x[f"collect_{k}_s"] / len(infos)
                    if "resumed_games" in x:
                        actor_info.setdefault("resumed_games", 0)
                        actor_info["resumed_games"] += x["resumed_games"]
                    for e in x["episodes"]:
                        results.append(e["result"])
                        by_opponent[e["opponent"]].append(e["result"])
                        by_case.setdefault(e["case"], deque(maxlen=60)).append(e["result"])
                        lengths.append(e["rounds"])
                        margins.append(e["margin"])
                        episodes.write(json.dumps({"update": update, "opponent": e["opponent"], "scenario": e["scenario"],
                                                   "result": e["result"], "rounds": e["rounds"]}) + "\n")
                    attack_legal.extend(x["attack"])
                    for k in stats_sum:
                        stats_sum[k] += x["stats"][k]
                actor_info.update({"actor_chunks": len(infos), "actor_lag_max": max(lags) if lags else None,
                                   "actor_dropped": dropped,
                                   "actor_play_s": round(float(np.mean([x["collect_s"] for x in infos])), 1),
                                   "actor_slept_s": round(float(np.mean([x["slept_s"] for x in infos])), 1),
                                   "actor_ram_wait_s": round(float(np.mean([x["ram_wait_s"] for x in infos])), 1)})
            if not batch:
                continue
            adv = np.array([tr["adv"] for tr in batch], np.float32)
            # How much of the GAE return the critic explains (1 perfect, 0 a constant, below 0 worse).
            ret_ = np.array([tr["ret"] for tr in batch], np.float32)
            ev = float(1 - np.var(ret_ - np.array([tr["value"] for tr in batch], np.float32)) / (np.var(ret_) + 1e-12))
            adv_std = float(adv.std())
            # --adv-floor: a batch whose raw advantages barely vary is not blown up to unit scale (the
            # Polytopia bot: below the floor the step size silently changes, and it fed an entropy runaway).
            adv = (adv - adv.mean()) / (max(adv_std, args.adv_floor) + 1e-8)
            for tr, a_ in zip(batch, adv):
                tr["adv_n"] = float(a_)
            collected_decisions = len(batch)
            if replay is not None:
                replay.append([{"obs": tr["obs"], "ret": tr["ret"]} for tr in batch])
            if args.train_fraction < 1:
                # More games per update than the network learns from: a random share of the decisions,
                # their advantages computed (and normalised) over every complete game segment.
                batch = rng.sample(batch, max(1, round(len(batch) * args.train_fraction)))

            net.train()
            sums = {"policy": 0.0, "value": 0.0, "entropy": 0.0, "balanced_entropy": 0.0,
                    "expert": 0.0, "anchor": 0.0, "kl": 0.0, "clipfrac": 0.0}
            ie_sums = {"item_entropy": 0.0, "build_item_entropy": 0.0, "train_item_entropy": 0.0, "research_item_entropy": 0.0}
            ie_cnts = {k: 0 for k in ie_sums}
            count = nonfinite = 0
            warmup = update <= args.critic_warmup
            lt = dict.fromkeys(("collate", "policy_fwd", "critic", "policy_bwd", "stats"), 0.0)

            def mark(k, t_):
                if not args.profile_learn:
                    return t_
                if device.type == "cuda":
                    torch.cuda.synchronize()
                now = time.perf_counter()
                lt[k] += now - t_
                return now
            duty.slept, duty.t = 0.0, time.perf_counter()  # --duty counts only the learning
            for _ in range(args.epochs):
                if args.target_kl is not None and count and sums["kl"] / count > args.target_kl:
                    break
                mbs = size_buckets(batch, args.minibatch, rng)
                # The next minibatches' inputs are built (decompressed, stacked, pinned) on other threads
                # while this one is on the GPU.
                ahead = deque(prefetch.submit(host_inputs, mbs[k]) for k in range(min(2, len(mbs))))
                for j, mb in enumerate(mbs):
                    duty.rest()
                    # --accum: gradients of a group of minibatches add up (each loss over the group's size);
                    # the step comes at its last.
                    g0 = j - j % args.accum
                    group = min(args.accum, len(mbs) - g0)
                    g_first, g_last = j == g0, j == g0 + group - 1
                    tl_ = mark("stats", time.perf_counter())
                    hb, hcb = ahead.popleft().result()
                    if j + 2 < len(mbs):
                        ahead.append(prefetch.submit(host_inputs, mbs[j + 2]))
                    b = to_device(hb)
                    cb = b if hcb is None else to_device(hcb)
                    tl_ = mark("collate", tl_)
                    with M.autocast(device) if amp else torch.autocast("cpu", enabled=False):
                        logits, value = net(b)
                    logits, value = logits.float(), value.float()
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
                    bent = net._balanced_ent.mean() if getattr(net, "_balanced_ent", None) is not None else ent
                    ent_for_loss = bent if args.balanced_ent else ent
                    ie_t = getattr(net, "_item_ent", None)
                    ie_m = getattr(net, "_item_ent_mask", None)
                    ient = ie_t[ie_m].mean() if (ie_t is not None and ie_m is not None and ie_m.any()) else torch.zeros((), device=device)
                    if critic is not None and replay is None:
                        # The separate critic learns the same returns; the policy's own value head is out of the loss.
                        critic.train()
                        tl_ = mark("policy_fwd", tl_)
                        with M.autocast(device) if amp else torch.autocast("cpu", enabled=False):
                            cv = critic.state_value(cb)
                        cvl = F.mse_loss(cv.float(), ret)
                        if g_first:
                            sep_opt.zero_grad()
                        if torch.isfinite(cvl):
                            sep_scaler.scale(cvl / group).backward()
                        if g_last:
                            sep_scaler.unscale_(sep_opt)
                            torch.nn.utils.clip_grad_norm_(critic.parameters(), 0.5)
                            sep_scaler.step(sep_opt)
                            sep_scaler.update()
                        vl = cvl.detach()
                        tl_ = mark("critic", tl_)
                    loss = pl + (0.0 if critic is not None else args.vf_coef * vl) - args.ent_coef * ent_for_loss - args.item_ent_coef * ient
                    exp_t = torch.tensor([tr["expert"] for tr in mb], device=device)
                    has = exp_t >= 0
                    el = torch.zeros((), device=device)
                    if args.expert_coef > 0 and has.any():
                        el = F.cross_entropy(logits[has], exp_t[has])
                        loss = loss + args.expert_coef * el
                    al = torch.zeros((), device=device)
                    if anchor is not None and args.anchor_coef > 0:
                        with torch.no_grad(), (M.autocast(device) if amp else torch.autocast("cpu", enabled=False)):
                            anchor_logits = anchor(b)[0].float()
                        al = anchor_kl(anchor_logits, logits)
                        loss = loss + args.anchor_coef * al
                    if g_first and not warmup:
                        opt.zero_grad()
                    if not torch.isfinite(loss):
                        nonfinite += 1
                        if not (g_last and not warmup):
                            continue
                    if warmup and critic is not None:
                        pass  # only the separate critic learned (above)
                    elif warmup:
                        # Only the value head learns, so the policy keeps its starting behaviour.
                        critic_opt.zero_grad()
                        scaler.scale(vl).backward()
                        scaler.unscale_(critic_opt)
                        torch.nn.utils.clip_grad_norm_(net.value.parameters(), 0.5)
                        scaler.step(critic_opt)
                    else:
                        if torch.isfinite(loss):
                            scaler.scale(loss / group).backward()
                        if g_last:
                            scaler.unscale_(opt)
                            torch.nn.utils.clip_grad_norm_(net.parameters(), 0.5)
                            scaler.step(opt)
                    if not (warmup and critic is not None) and (warmup or g_last):
                        scaler.update()
                    if not torch.isfinite(loss):
                        continue
                    tl_ = mark("policy_bwd", tl_)
                    with torch.no_grad():
                        sums["kl"] += (old - logp).mean().item()
                        sums["clipfrac"] += ((ratio - 1).abs() > args.clip).float().mean().item()
                    sums["policy"] += pl.item()
                    sums["value"] += vl.item()
                    sums["entropy"] += ent.item()
                    sums["balanced_entropy"] += bent.item()
                    if ie_t is not None and ie_m is not None and ie_m.any():
                        ie_sums["item_entropy"] += float(ie_t[ie_m].sum().item())
                        ie_cnts["item_entropy"] += int(ie_m.sum().item())
                    ie_bt = getattr(net, "_item_ent_by_type", None) or {}
                    for st_id, key_name in ((5, "build_item_entropy"), (9, "train_item_entropy"), (12, "research_item_entropy")):
                        if st_id in ie_bt:
                            v_st, m_st = ie_bt[st_id]
                            if m_st.any():
                                ie_sums[key_name] += float(v_st[m_st].sum().item())
                                ie_cnts[key_name] += int(m_st.sum().item())
                    sums["expert"] += el.item()
                    sums["anchor"] += al.item()
                    count += 1
            if replay is not None:
                # --critic-replay: one pass over the last K updates' decisions; the logged value loss is this pass's.
                critic.train()
                closs = cn = 0
                for mb in size_buckets([x for part in replay for x in part], args.minibatch, rng):
                    b = M.collate([cobs(x["obs"]) for x in mb], device)
                    ret = torch.tensor([x["ret"] for x in mb], device=device)
                    with M.autocast(device) if amp else torch.autocast("cpu", enabled=False):
                        cv = critic.state_value(b)
                    cvl = F.mse_loss(cv.float(), ret)
                    if not torch.isfinite(cvl):
                        continue
                    sep_opt.zero_grad()
                    sep_scaler.scale(cvl).backward()
                    sep_scaler.unscale_(sep_opt)
                    torch.nn.utils.clip_grad_norm_(critic.parameters(), 0.5)
                    sep_scaler.step(sep_opt)
                    sep_scaler.update()
                    closs += cvl.item() * len(mb)
                    cn += len(mb)
                sums["value"] = closs / max(cn, 1) * max(count, 1)
            if actors is not None:
                actors.publish(net, critic, update)  # the actors' next chunks use these weights
            args.expert_coef *= args.expert_decay
            args.anchor_coef *= args.anchor_decay
            if args.kl_adaptive_lr and count and not warmup:
                kl = sums["kl"] / count
                if kl > 2 * args.kl_adaptive_lr:
                    lr = max(lr / 1.5, args.lr_min)
                elif kl < args.kl_adaptive_lr / 2:
                    lr = min(lr * 1.5, args.lr_max)
                for g in opt.param_groups:
                    g["lr"] = lr

            if bandit is not None:
                bandit.forget_before(min(ep_start))
            r = list(results)
            row = {
                "update": update,
                "decisions": collected_decisions,
                "trained_decisions": len(batch),
                "episodes": len(r),
                "win_rate": (sum(x == 1 for x in r) / len(r)) if r else None,
                "draw_rate": (sum(x == 0 for x in r) / len(r)) if r else None,
                "mean_rounds": float(np.mean(lengths)) if lengths else None,
                "mean_margin": float(np.mean(margins)) if margins else None,
                "win_rate_by_opponent": {o: (sum(x == 1 for x in d) / len(d)) if d else None
                                         for o, d in by_opponent.items()},
                "episodes_by_opponent": {o: len(d) for o, d in by_opponent.items()},
                # [wins, losses, draws] over each case's last 60 games
                "wld_by_case": {c: [sum(x == 1 for x in d), sum(x == -1 for x in d), sum(x == 0 for x in d)]
                                for c, d in sorted(by_case.items())},
                **{k: v / max(count, 1) for k, v in sums.items()},
                **{k: (ie_sums[k] / ie_cnts[k]) if ie_cnts[k] > 0 else None for k in ie_sums},
                "expert_coef": args.expert_coef,
                "anchor_coef": args.anchor_coef,
                "lr": lr,
                **({"lr_probs": [round(x, 3) for x in bandit.probs()]} if bandit is not None else {}),
                "nonfinite_minibatches": nonfinite,
                "explained_variance": ev, "adv_std": adv_std,
                "return_std": float(ret_.std()),
                "attack_rate": (sum(attack_legal) / len(attack_legal)) if attack_legal else None,
                **stats_sum,
                **({"midgame_positions": sum(len(b_) for b_ in mid_buf.values()),
                    "midgame_failures": env.start_failures} if args.midgame_share > 0 else {}),
                "collect_s": round(collect_s, 1),
                "collect_steps": steps_taken,
                **({f"learn_{k}_s": round(v_, 2) for k, v_ in lt.items()} if args.profile_learn else {}),
                **{f"collect_{k}_s": round(v_, 2) for k, v_ in tm.items()},
                "update_s": round(time.time() - t0 - collect_s, 1),
                **actor_info, "learner_slept_s": round(duty.slept, 1),
            }
            log.write(json.dumps(row) + "\n")
            log.flush()
            episodes.flush()
            wr = "-" if row["win_rate"] is None else f"{row['win_rate']:.2f}"
            mg = "-" if row["mean_margin"] is None else f"{row['mean_margin']:+.0f}"
            print(f"update {update}: {len(batch)} decisions, win rate {wr} over the last {len(r)} episodes, "
                  f"score margin {mg}, "
                  + ("" if len(opponents) == 1 else "by opponent " + ", ".join(
                      f"{o} {'-' if v is None else f'{v:.2f}'}" for o, v in row["win_rate_by_opponent"].items()) + ", ")
                  + f"entropy {row['entropy']:.2f}, value loss {row['value']:.3f}, explained variance {ev:.2f}, kl {row['kl']:.4f}, "
                  + ("" if row["attack_rate"] is None else f"attack rate {row['attack_rate']:.3f}, ")
                  + ("" if anchor is None else f"anchor kl {row['anchor']:.3f}, ")
                  + f"{row['collect_s']} + {row['update_s']} s", flush=True)

            if selfplay and update % args.snapshot_every == 0:
                pool_states.append(copy.deepcopy(net.state_dict()))
                while len(pool_states) > args.pool_size:  # while: a smaller --pool-size on resume shrinks the pool
                    pool_states.pop(1 + len(args.pool_add))  # keep the first and --pool-add for variety
                if actors is not None:
                    actors.set_pool(pool_states)
                else:
                    pool[:] = [pool_model(k) for k in range(len(pool_states))]
                for i in range(n if actors is None else 0):
                    if opponent[i] is not None and opponent[i] >= len(pool):
                        opponent[i] = None
            if update % args.save_every == 0 or update == args.updates:
                extra = {"kind": "ppo", "update": update, "opt": opt.state_dict(), "lr": lr,
                         "expert_coef": args.expert_coef, "anchor_coef": args.anchor_coef, "config": config}
                if anchor is not None:
                    extra["anchor"] = anchor.state_dict()
                if bandit is not None:
                    extra["lr_bandit"] = bandit.state_dict()
                # The games under way, so a resume continues them instead of starting over.
                if actors is not None:
                    # Each actor saves its own games (OUT/actorN-games.pt) at its next chunk.
                    extra["games"], extra["games_in"] = [], "actors"
                    actors.send(("save",))
                else:
                    extra["games"] = [{"opponent": opp_of[i], "learner_seat": learner_seat[i], "pool": opponent[i],
                                       "snapshot": s} for i, s in enumerate(env.snapshot()) if s is not None]
                if selfplay:
                    extra["pool"] = pool_states
                M.save(last, net, extra)
                if critic is not None:
                    M.save(os.path.join(args.out, "critic-last.pt"), critic,
                           {"kind": "critic", "update": update, "critic_opt": sep_opt.state_dict()})
                M.save(os.path.join(args.out, f"policy-{update:05d}.pt"), net, {"kind": "ppo", "update": update})
    finally:
        if actors is not None:
            actors.stop()
    print(f"written: {last}")


if __name__ == "__main__":
    main()
