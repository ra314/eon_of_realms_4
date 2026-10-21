# aok-rl: training a policy for the whole game

`aok-rl` turns the game into a reinforcement-learning environment and trains a neural network that plays every command of a turn. It doesn't use the hand-written AI's rules. It has two halves:

- **A Rust crate** (`src/`): the environment. It runs matches with the engine. Each time a learning seat must act, it returns that seat's view of the board and the list of legal commands. With the `python` feature, it compiles into the Python module `aokrl._env`.
- **A Python package** (`python/aokrl/`): PyTorch scripts for imitation learning, PPO, self-play and evaluation.

The intended pipeline is:

1. **Collect** games of the scripted AI (`aokrl.collect`).
2. **Behaviour cloning:** train the network to copy them (`aokrl.bc`). This gives a policy that already plays sensibly. A network starting from random has to discover that buildings, villagers and armies matter from wins and losses alone, which takes far longer.
3. **PPO against the scripted AI** (`aokrl.ppo --opponent ai:ave:hard`), until it beats it.
4. **Self-play PPO** (`aokrl.ppo --opponent self`) against a pool of its own past snapshots, to keep improving past the scripted AI.
5. **Evaluate** at every stage (`aokrl.evaluate`).

## Setup on your PC

You need:

- Rust 1.94 or later (<https://rustup.rs>).
- Python 3.9 or later.
- PyTorch: <https://pytorch.org/get-started/locally/> (pick CUDA if you have an NVIDIA GPU, otherwise CPU).

Windows, macOS and Linux all work. Run everything from the repository root.

```
python -m venv .venv
# Linux/macOS:
source .venv/bin/activate
# Windows (PowerShell):
.venv\Scripts\Activate.ps1

pip install maturin numpy
pip install torch            # or the CUDA build, as pytorch.org says for your machine

cd aok-rl
maturin develop --release    # builds the Rust environment into the aokrl package
cd ..

python -m unittest discover -s aok-rl/python/tests -v
```

The last command is a smoke test of the whole pipeline on tiny settings. It takes a few seconds. **After pulling engine changes, run `maturin develop --release` again:** the Python package uses the engine compiled into it.

## Step by step

The defaults are 1v1 matches on five generated map styles at 30×30, starting in the Dark Age, with an 80-round limit. Every script takes `--help`.

### 1. Collect demonstrations

```
python -m aokrl.collect --episodes 300 --out demos
```

The scripted AI (`--expert ave:hard`) plays both seats, and every decision is saved with the command it chose and the final result of that seat. A game is about 300 to 1,000 decisions per seat, and a decision compresses to about 0.5 KB, so 300 games make roughly 300k decisions in about 150 MB. Collection runs about 1,000 decisions per second on 4 cores.

To get more variety, collect again with other experts into the same directory, using a different `--seed` each time:

```
python -m aokrl.collect --episodes 150 --expert attila:hard --seed 2 --out demos
```

### 2. Behaviour cloning

```
python -m aokrl.bc --data demos --epochs 5 --out runs/bc.pt
```

Each epoch prints the training loss and **expert match**, the share of decisions where the network's top choice is the expert's. One shard is held out for validation. Watch the held-out match rise. When it stops rising, more epochs only memorise.

### 3. Evaluate

```
python -m aokrl.evaluate runs/bc.pt --opponent ai:ave:easy --episodes 100
python -m aokrl.evaluate --expert ave:hard --opponent ai:ave:easy --episodes 100   # the scripted AI, as a reference
```

The script prints wins, losses, draws and points (win 1, draw ½) with a 95% margin. It also prints stats, of which `forced_end_turns` is worth watching. That count goes up when a policy fails to end its turn, and the environment ends it after `max_commands_per_turn` (200) commands. A healthy policy has almost none. Add `--greedy` to always take the top action instead of sampling.

### 4. PPO against the scripted AI

```
python -m aokrl.ppo --init runs/bc.pt --opponent ai:ave:hard --expert-coef 0.5 --out runs/ppo
```

Each update collects `--steps` decisions in each of `--envs` games (16 × 128 = 2,048 by default) and then trains on them. It prints the win rate over the last 200 episodes, entropy, value loss and KL. Everything is also written to `runs/ppo/log.jsonl`.

- `--expert-coef 0.5` adds a pull toward the scripted expert's choice, which decays by `--expert-decay` (0.999) per update. This keeps the cloned behaviour from falling apart early in PPO. Set it to 0 to let PPO roam free from the start.
- `--shaping 0.001` adds a small reward each step for improving the hand-written evaluation (army, economy, territory). It is potential-based, so it speeds learning without changing what the best policy is. Wins and losses are worth ±1.
- `--draw-score-weight 0.5` makes round-limit draws worth up to ±0.5, by score share.
- Checkpoints are written to `runs/ppo/policy-NNNNN.pt` every `--save-every` updates. `runs/ppo/last.pt` holds the optimiser too: continue with `--resume`.

Once it beats Ave Hard, train against the other personalities too, to avoid over-specialising. Run with `--opponent ai:attila:hard`, then `ai:turtle:hard`, each time `--init` from the last checkpoint.

### 5. Self-play

```
python -m aokrl.ppo --init runs/ppo/last.pt --opponent self --out runs/selfplay
```

Both seats are the network. The learning seat is random each game. The other seat is the current policy half the time (`--latest-prob`), and otherwise a snapshot from the pool. A snapshot is added every `--snapshot-every` updates and up to `--pool-size` are kept. The pool always keeps the starting policy. Measure progress with `aokrl.evaluate` against the scripted AIs: self-play win rates hover around 50% by design.

### Hardware and time

| Measured on 4 CPU cores | Default network (64 ch × 4 blocks) | `--channels 32 --blocks 2` |
|---|---|---|
| PPO update (2,048 decisions) | 8 s collect + 100 s training | 4 s collect + 32 s training |

On a CPU, training dominates, so use `--channels 32 --blocks 2` for `bc` and for a fresh `ppo`. A checkpoint carries its own network size, so `--init` and `--resume` ignore these flags. A GPU makes training fast and leaves collection, which runs one game per CPU core, as the limit. In that case raise `--envs` to your core count or a bit more.

Expect to need on the order of millions of decisions (thousands of PPO updates) before PPO clearly beats a behaviour-cloned start. Plan for days on a desktop, not hours. It is fine to stop and `--resume`.

### What has been measured so far

When this was set up, only a small trial was run, on a 4-core CPU:

- **30 games collected:** 40,441 decisions, with the expert's choice among the legal actions every time.
- **Behaviour cloning** (`--channels 32 --blocks 2`, 4 epochs of about 3.5 minutes): held-out expert match rose from 20% to 30%, and loss was still falling. The value head overfits with this few games: train error 0.05 against 0.86 held out.
- **That clone against Ave Easy:** 0 wins, 15 losses and 1 draw out of 16, both sampled and greedy. Played greedily, it issued only about 2 commands per turn. Every turn in the data ends with `EndTurn`, so a weak clone learns to end turns too soon.

So the pipeline runs end to end, but a useful policy needs far more data and training than this trial. To start, aim for hundreds of games, more epochs, and a held-out expert match well above 50% before moving to PPO. Keep `--expert-coef` on early in PPO. If clones keep ending turns too soon, weigh the `EndTurn` samples down in `bc.py`.

## The environment

### Seats and turns

The config's `seats` list has one entry per player:

- `"agent"`: the Python side chooses every command.
- `"ai:attila:hard"`: the scripted AI plays its whole turn inside the environment.

Each observation says whose decision it is (`seat`). With several agent seats (self-play), they take turns, AEC style. An agent's turn is a sequence of decisions, one command each, ending when it chooses `EndTurn` (always the last action). `shuffle_seats` (on by default) rotates the seats each episode, so an agent doesn't always move first.

### Observations

Every observation is built from that seat's **belief state**, the same honest view the scripted AI uses (ARCHITECTURE.md §14.3). Enemy units out of sight are absent. Enemy buildings are the ones in sight, plus remembered ones. Never-seen tiles have unknown terrain.

| Array | Shape | Contents |
|---|---|---|
| `cat` | uint8 [6, S, S] | Categorical planes: terrain, unit kind, unit owner (own / ally / enemy), building kind, building owner, map object (wheat, gold, fish, goat, coin). 0 means nothing or unknown. |
| `num` | uint8 [22, S, S] | 0–255 for 0–1: on map, visible, fog, unit HP / moved / acted / newly trained / move points / relic, building HP / complete / active / relic / fired / placed this turn / walls, relic, Ruin, white and mill flags, threat to me, threat I pose. |
| `globals` | float32 [110] | Food, gold, income, unit cap, units, score, Ruins, pending research and age-up, round, enemies left, own age, own techs, own and enemy civilization, and the 25 features of the hand-written evaluation (§14.7). |

`S` is `obs_size` (32), and the map sits in the top-left corner. Maps larger than `obs_size` are refused: raise it for bigger maps.

### Actions

The actions are every command `legal_commands` allows in the seat's belief state, so nothing is out of reach and nothing illegal is offered. Moves are one per reachable tile. Each action is described by:

- `action_ints` [A, 6]: command type, item (unit kind, building kind, tech, hero power, resource or relic source), the actor's tile (x, y) and the target's tile (x, y), with −1 for none.
- `action_floats` [A, 4]: path length, food cost, gold cost, target HP.

A decision typically has 50 to 400 actions, sometimes about 1,000.

Rarely, an action the seat's view allows is refused because of something unseen, for example a hidden unit on the path. The environment then asks the same seat again, without that action, and counts a `hidden_refusal`. A human is treated the same way.

### Rewards

- A win is worth +1 and a loss −1, delivered to each agent seat when the match ends (`ended.rewards`). A draw at the round limit is worth 0, or `draw_score_weight × (2 × score share − 1)`.
- With `shaping` > 0, each observation's `reward` carries `shaping × (Φ(now) − Φ(previous decision))`, where Φ is the hand-written evaluation of `shaping_personality`.

### The expert

With `expert: "ave:hard"`, a scripted AI shadows each agent seat. Each observation's `expert` field is the index of the action it would choose (in practice it is always found). `step(-1)` plays that action. The collection script uses it to record demonstrations, and PPO uses it for `--expert-coef`. When the agent plays differently, the shadow AI keeps advising from the real state, but it was built for its own plans, so its advice is a rough guide.

### Config keys

All keys are optional. They are passed as a dict to `aokrl.VecEnv(config, num_envs, seed)`.

| Key | Default | Meaning |
|---|---|---|
| `seats` | `["agent", "ai:ave:hard"]` | One entry per player. |
| `maps` | five `random:STYLE:30` maps | One per episode in turn: `random:STYLE[:SIDE]` or a map file name. |
| `maps_dir` | the repository's `Maps/` | Where named maps are. |
| `obs_size` | 32 | The observation grid. |
| `max_rounds` | 80 | Then the match is a draw. |
| `age`, `victory`, `options` | `dark`, `conquest`, none | As for `aok-sim`. |
| `civs` | random | One civilization per seat, such as `["FRANKS", "MONGOLS"]`. |
| `expert` | none | `PERSONALITY:DIFFICULTY` of the shadowing scripted AI. |
| `max_commands_per_turn` | 200 | Agent commands per turn before the turn is ended for it. |
| `shaping`, `shaping_personality` | 0, `ave` | Shaping reward weight, and whose evaluation. |
| `draw_score_weight` | 0 | Reward of a draw by score share. |
| `shuffle_seats` | true | Rotate seats each episode. |

## The network (`aokrl/model.py`)

- **Board:** each categorical plane is embedded, then joined with the numeric planes and passed through a residual CNN (64 channels, 4 blocks by default).
- **State:** the board pooled (mean and max), joined with the globals through an MLP.
- **Value head:** an MLP from the state vector.
- **Policy:** each legal action is scored from the CNN's features at its actor's tile and its target's tile, embeddings of its type and item, its numbers, and the state vector. The softmax over the scores is the policy. This pointer-style design works for any number of actions, and spatial reasoning (where to move, whom to attack) comes from the CNN at the actual tiles.

Checkpoints (`.pt`) hold the observation spec, the network's size and its weights.

## Using a trained policy in the game

Not wired up yet. The steps would be:

1. Export the network with `torch.onnx.export`.
2. Run it in Rust, for example with the `tract` crate (pure Rust; works in the web build).
3. Add a `PolicyPlayer` beside `AiPlayer` that calls `aok_rl::encode`, the same encoder, for the observation, and `legal_commands` for the actions.

The encoder already lives in the Rust crate for this reason.

## Files

| Path | What |
|---|---|
| `src/env.rs` | One match as an environment: seats, turns, rewards, expert, honesty. |
| `src/encode.rs` | Observations. |
| `src/action.rs` | Actions. |
| `src/vec_env.rs` | Parallel environments with auto-reset. |
| `src/python.rs` | The Python module (feature `python`). |
| `tests/env.rs` | Rust tests: random and expert episodes, self-play determinism, shaping, auto-reset. |
| `examples/episode_stats.rs` | Decisions per game, actions per decision, expert coverage and speed: `cargo run --release -p aok-rl --example episode_stats`. |
| `python/aokrl/` | `env.py`, `model.py`, `collect.py`, `bc.py`, `ppo.py`, `evaluate.py`. |
| `python/tests/test_smoke.py` | The end-to-end smoke test. |
