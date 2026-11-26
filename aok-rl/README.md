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
python -m aokrl.ppo --init runs/bc.pt --opponent ai:ave:easy --critic-warmup 30 --target-kl 0.02 --lr 1e-4 --out runs/ppo
```

Each update collects `--steps` decisions in each of `--envs` games (16 × 128 = 2,048 by default) and then trains on them. It prints the win rate over the last 200 episodes, entropy, value loss and KL. Everything is also written to `runs/ppo/log.jsonl`.

- `--critic-warmup N` trains only the value head for the first N updates, with the policy frozen. A value head from behaviour cloning predicts outcomes, not PPO's returns, and without the warmup its noisy advantages wreck the cloned policy in the first updates.
- `--target-kl 0.02` stops an update's epochs early once their mean KL passes it.
- `--expert-coef 0.5` adds a pull toward the scripted expert's choice, which decays by `--expert-decay` (0.999) per update. **Leave it at 0 for now:** its labels go wrong once the policy deviates (see [The expert](#the-expert)), and with it on, PPO collapsed every time.
- `--shaping 0.001` adds a small reward each step for improving the hand-written evaluation (army, economy, territory). It is potential-based, so it speeds learning without changing what the best policy is. Wins and losses are worth ±1.
- `--draw-score-weight 0.5` makes round-limit draws worth up to ±0.5, by score share.
- Checkpoints are written to `runs/ppo/policy-NNNNN.pt` every `--save-every` updates. `runs/ppo/last.pt` holds the optimiser too: continue with `--resume`.

Once it beats Ave Hard, train against the other personalities too, to avoid over-specialising. Run with `--opponent ai:attila:hard`, then `ai:turtle:hard`, each time `--init` from the last checkpoint.

### 5. Self-play

```
python -m aokrl.ppo --init runs/ppo/last.pt --opponent self --out runs/selfplay
```

Both seats are the network. The other seat is the current policy half the time (`--latest-prob`), and otherwise a snapshot from the pool. Against the current policy both seats learn; against a snapshot, only the learning seat, which is random each game. A snapshot is added every `--snapshot-every` updates and up to `--pool-size` are kept. The pool always keeps the starting policy. Measure progress with `aokrl.evaluate` against the scripted AIs: self-play win rates hover around 50% by design.

**Playing while learning (`--actors N`, `aokrl/actors.py`).** Normally one loop plays `--steps` decisions per environment and then learns. With `--actors N`:
- N actors (threads of the same process, sharing the one GPU) play the games with their own copies of the policy, critic and pool, and send the learner compressed chunks of decisions.
- They play the next chunk while the learner trains on the last one. A chunk from weights more than `--max-lag` updates old is dropped.
- `--actor-processes` makes the actors separate processes, for machines with several GPUs (`--actor-devices cuda:0,cuda:1`). Not on the AMD desktop: several GPU processes crashed its driver (LEARNINGS.md).

Limits for running on a shared PC:
- `--duty 0.5`: each loop works at most half the time.
- `--env-threads 2`: Rust threads per actor.
- `--min-free-gb 3`: actors pause while less memory is available.

### 6. Mixed opponents, maps and settings

`--opponent` takes a comma-separated list, and the environments are split evenly between its entries. The log then also shows the win rate against each. Maps, ages, victory conditions, fog of war and the blackmap can be mixed per episode too:

```
python -m aokrl.ppo --opponent ai:ave:easy,ai:attila:hard,self \
    --maps agincourt@imperial,hastings@imperial,random:continental:30 \
    --age dark,feudal --victory conquest,time_limit --fog random --blackmap random \
    --score-reward 0.25 --out runs/general
```

- `MAP@AGE` always starts that map in that age; other maps draw one from `--age`. Repeat a map in the list to play it more often.
- `log.jsonl` also records how many games each opponent's win rate covers (`episodes_by_opponent`) and wins, losses and draws over the last 60 games of each opponent, map, starting side and turn order (`wld_by_case`).
- `--victory time_limit` ends the match after `--max-rounds`; the players left are ranked by score (REQUIREMENTS.md §13.6), so there are no draws.
- `--score-reward W` pays, each decision, `W ×` the change of (own score − the best enemy score) / 1000. Over a match these add up to the final margin, so it is zero-sum: a score both players gain pays nothing.
- New networks see both players' scores and the match's settings (`--score-globals`, `--mode-globals`, on by default) and use a `--obs-size` grid. `--init` fits an older checkpoint to these: the new inputs get zero weights, so it plays exactly as before until it learns to use them, and the CNN runs on any grid size.

### 7. Stages, each stopped by an evaluation

`aokrl.stages` runs `ppo` stages one after another, each from the previous stage's checkpoint. A stage stops when a checkpoint whose window (each opponent's last 100 training games) is above `--target` also wins more than `--target` of `--eval-games` separate games against each opponent (`evaluate`, sides and turn order random). The window alone crosses the target by luck long before the policy does: it moves about ±8 points over 100 games. Passed checkpoints go to `--saved` with a row in its `README.md`; a saved stage is skipped and a stopped one resumes. This is how the Germania checkpoints below were trained:

```
python -m aokrl.stages --init runs/saved/arch-feudal-fog-vs-3hard.pt \
    --stage germania-castle-stage1-vs-attila-hard:germania_attila:ai:attila:hard \
    --stage germania-castle-stage2-vs-ave-hard:germania_ave:ai:ave:hard \
    --stage germania-castle-stage3-vs-turtle-hard:germania_turtle:ai:turtle:hard \
    -- --maps germania_battle --age castle --fog off --blackmap off --victory conquest \
    --max-rounds 300 --envs 24 --updates 1000 --lr 1e-4 --critic-warmup 20 --target-kl 0.02 \
    --ent-coef 0.003 --anchor-coef 0.05 --anchor-decay 1.0 --score-reward 0.25 \
    --survival-reward 0.5 --speed-reward 0.5 --reward-rounds 60
```

`--agent-side N` and `--no-shuffle-seats` train one case only: the agent always starting on side N, and always moving first.

### Hardware and time

| Measured on 4 CPU cores | Default network (64 ch × 4 blocks) | `--channels 32 --blocks 2` |
|---|---|---|
| PPO update (2,048 decisions) | 8 s collect + 100 s training | 4 s collect + 32 s training |

On a CPU, training dominates, so use `--channels 32 --blocks 2` for `bc` and for a fresh `ppo`. A checkpoint carries its own network size, so `--init` and `--resume` ignore these flags. On an RX 7800 XT (ROCm) with 12 cores and `--envs 24`, an update of about 3,000 decisions takes about 2 s to collect and 11 s to train, with the GPU at 99% while training. Training still dominates there, so more `--envs` does not help. A BC epoch over 30 shards takes about 10 minutes, and evaluating 100 games takes 1 to 10 minutes (longer when games run to the round limit).

Expect to need on the order of millions of decisions (thousands of PPO updates) before PPO clearly beats a behaviour-cloned start. Plan for days on a desktop, not hours. It is fine to stop and `--resume`.

### What has been measured so far

When this was set up, only a small trial was run, on a 4-core CPU:

- **30 games collected:** 40,441 decisions, with the expert's choice among the legal actions every time.
- **Behaviour cloning** (`--channels 32 --blocks 2`, 4 epochs of about 3.5 minutes): held-out expert match rose from 20% to 30%, and loss was still falling. The value head overfits with this few games: train error 0.05 against 0.86 held out.
- **That clone against Ave Easy:** 0 wins, 15 losses and 1 draw out of 16, both sampled and greedy. Played greedily, it issued only about 2 commands per turn. Every turn in the data ends with `EndTurn`, so a weak clone learns to end turns too soon.

So the pipeline runs end to end, but a useful policy needs far more data and training than this trial. To start, aim for hundreds of games, more epochs, and a held-out expert match well above 50% before moving to PPO. If clones keep ending turns too soon, weigh the `EndTurn` samples down in `bc.py`.

### Second trial (2026-10-22/23, RX 7800 XT)

All results are 100 games against Ave Easy, scored as points (win 1, draw ½). For reference, the scripted expert (`--expert ave:hard`) scores **0.650** (57 W / 27 L / 16 D).

**Behaviour cloning** on 31 shards (about 600,000 decisions; the first shard held out):

| Run | Held-out expert match | vs Ave Easy |
|---|---|---|
| `runs/bc.pt`, 4 epochs at lr 3e-4 | 41.5% → 49.2% | 0.195 (1 / 62 / 37) |
| `runs/bc_ft.pt`, 3 more epochs at lr 1e-4 | 51.3% → 51.8% → 51.3% | 0.225 (5 / 60 / 35) |

Held-out match stalled at about 51.5%, while train match kept rising to 57%. So more epochs on this data overfit. A decision has about 300 legal actions (mean 335, median 259), so chance is 1.2%. The early-`EndTurn` problem is gone: `forced_end_turns` was 0.

**PPO**, all from `bc_ft.pt`, `--envs 24`:

| Run (`runs/…`) | Settings | Result |
|---|---|---|
| `ppo_hard_v1` | vs Ave Hard, `--expert-coef 0.5` | 0 wins in 200 games by update 74. Nothing to learn from, and KL about 0.07 per update. |
| `ppo_easy_v1` | vs Ave Easy, `--expert-coef 0.5 --lr 1e-4 --shaping 0.001 --draw-score-weight 0.5` | Collapsed by update 10 (0.010), and only 0.055 by update 160. |
| `ppo_easy_v2` | as v1, plus `--critic-warmup 30 --target-kl 0.02` | 0.345 while frozen (update 30), then collapsed once the policy trained (0.030 at update 60). |
| `ppo_easy_v3` | as v2, but `--expert-coef 0`; `--ent-coef 0.001` from update 150 | 0.28 (update 60) → 0.425 (120) → **0.475** (250 and 500) → 0.47 (1,500) → 0.32 (2,000). |
| `ppo_easy_nodraw` | from v3's update 500, `--draw-score-weight 0` | Stopped at update 43, too early to judge. |

What these runs taught:

1. **The expert's labels are only valid on its own trajectory.** The shadow AI plans a turn and works through that plan, assuming its suggestions are played. Once the policy plays something else, the suggestions drift. With the clone playing, the env's labels were `EndTurn` 20% and `StartResearch` 19% of the time (8% and under 4% in the demos), with almost no `Attack`. The clone agreed with them only 25.7% of the time, against 51% on the demos, and the expert loss in PPO was 4–7.7 nats. `--expert-coef` pulled every run toward passive play. **Fix, not yet made:** in `src/env.rs`, when the agent plays a non-expert action, reset the shadow AI's turn plan so it re-plans from the real state. Then try `--expert-coef` again.
2. **Warm the value head up before PPO moves the policy** (`--critic-warmup`). Without it, update 1 had KL 0.46.
3. **`--ent-coef 0.01` is too strong for about 300 actions.** Entropy climbed from 1.8 to 3.6 and play got more random. At 0.001 it fell instead, to about 0.8 by update 2,000.
4. **Without the expert, PPO found a local optimum: don't lose.** With `--draw-score-weight 0.5`, draws pay, and the policy learned to reach the round limit (about 90% draws, almost 0 wins). Its points rose from about 0.22 to 0.475, but it never learned to win, and late in training (from about update 1,600) it got worse. The best checkpoint is `runs/ppo_easy_v3/policy-00500.pt`.

Next steps, in order: make draws not pay (`--draw-score-weight 0`, or a draw penalty, which needs a code change), fix the expert's labels (1. above), and only then move up to Ave Hard. Cap runs with `--updates` and evaluate checkpoints along the way, because later is not always better.

### Third trial (2026-10-23): the score as the reward

All runs `--envs 24 --target-kl 0.02`, Time Limit rules and `--score-reward 0.25`, about 12 s per update.

| Run (`runs/…`) | Settings | Result |
|---|---|---|
| `score_scratch` | fresh network, self-play, the five random 30×30 maps, Dark Age | Stopped at update 435. Learned a big peaceful economy (score about 7,700 in self-play, Economy near its cap), but neither side ever eliminated the other. Against Ave Easy at update 250: 1 win in 48, usually eliminated. |
| `battle` | from `score_scratch` 425; self-play on Agincourt, Hastings and Hannibal's Crossing in the Imperial Age, 40 rounds | Every game ran to the round limit. Stopped at update 199. |
| `battle_nofog` | from `battle` 175; as `battle` with fog of war and blackmap off | The same: 0% `Attack` commands although an attack was legal in 83% of decisions (the scripted AI attacks with 30% of its commands and ends Agincourt in 10–13 rounds). |
| `battle_vs_ave` | from `battle_nofog` 25; against Ave Hard | Win rate 0 → 43% by update 343, then 27% at 418, all by holding position: Ave loses units attacking into it and the time limit decides on score. Still no attacks. |
| `battle_mix_v2` | from `battle_vs_ave` 400; against Ave, Attila and Turtle Hard | Update 257: Ave 44%, Turtle 41%, **Attila 0%**. Still no attacks. |
| `general_v1` | fresh network; Ave, Attila and Turtle at Easy and Hard; battle maps 3 : 1 normal maps; mixed ages, victory, fog and blackmap; 60 rounds; `--ent-coef 0.003` | Running. |

What these runs taught:

1. **The score is a fair stand-in for winning from mid-game on.** In 60 scripted games, the score leader at round 10 won 54% of conquest games, at round 30 84%, at round 40 91%.
2. **Pure self-play never discovered fighting.** In a symmetric game, attacking first costs the attacker (counterattacks, 75 points per unit lost) and both copies settle on not attacking.
3. **An action the policy stops trying cannot come back.** The probability of choosing an attack when one was legal: a fresh network 5.8%, `score_scratch` at update 25 8%, at update 425 1.4%, `battle_mix_v2` at update 200 0.004%. Early clumsy attacks lost units and were punished, which pushed the probability down 300-fold, until PPO saw about one attack every 15–20 updates: too rare to learn when one pays. Hence the fresh restart against varied, attacking opponents from the start.

### Fourth trial (2026-10-25/26): one opponent at a time on `germania_battle`

`Maps/germania_battle.txt` (`tools/make_germania_battle.py`) is Germania's terrain with the same 17-unit Castle Age army for each side, in formation on open ground across the middle: no villagers, heroes, buildings or resources. In hard-AI mirror matches the sides split about evenly (Ave 53/47, Attila 44/54 of 100); turn order decides far more (Ave wins 97% moving second, Attila 93% moving first). From `arch-feudal-fog-vs-3hard`, `aokrl.stages` trained against Attila, then Ave, then Turtle (hard), with fog of war and blackmap off, then the same three with them on; each stage stopped on a 400-game evaluation above 90%.

| Stage (`runs/saved/germania-castle-…`) | Updates | Evaluation |
|---|---|---|
| `stage1-vs-attila-hard` | 348 (98 of them north and first to move only) | 91% |
| `stage2-vs-ave-hard` | 50 | 93% |
| `stage3-vs-turtle-hard` | 80 | 92% |
| `fog-stage4-vs-attila-hard` | 50 | 93% |
| `fog-stage5-vs-ave-hard` | 30 | 90.3% |
| `fog-stage6-vs-turtle-hard` | 60 | 92% |

The last, 400 games per row (win / loss / draw, %):

| | Attila hard | Ave hard | Turtle hard |
|---|---|---|---|
| fog and blackmap on | 95 / 5 / 0 | 94 / 6 / 0 | 92 / 7 / 2 |
| off | 98 / 2 / 0 | 99 / 1 / 0 | 94 / 5 / 1 |

What it taught:

1. **One opponent at a time, then the next, does not forget.** Training against Turtle last left the policy better against Attila and Ave than their own stages had.
2. **The training window overstates.** Stopping at the first window above 90% kept a lucky stretch: one checkpoint showed 94% in its window and won 77% of the same case over 113 evaluation games. Hence the evaluation gate.
3. **Its weak case is moving first from the north with fog on**, 81–86% against all three; every other case is 92–100%.
4. **Checkpoints from before the seat fix of 2026-10-25** trained almost only from start position 0 (see the fix in `src/env.rs`, `shuffled_seats_vary_the_side_and_the_turn_order`); the Germania runs are after it.

### Fifth trial (2026-10-27): self-play, rated on the holdout maps

The fifth and sixth trials' ratings are on the first holdout maps (a 26 × 24 Continental battle and a 30 × 26 Lakelands full game). On 2026-10-28 these were replaced by one 36 × 36 River Valleys map (seed 27102) used for both, which starts a new rating scale; the old maps and their games are in `runs/benchmark/old_holdouts_2026-10-28/`.

`runs/selfplay/driver_holdout.py` continues PPO from `fog-stage6-vs-turtle-hard` against itself and Attila, Ave and Turtle (hard) on the battle and full-game maps, never the holdout maps (`holdout_battle`, `holdout_full`). Every 50 updates the checkpoint plays the benchmark's holdout scenarios against the nine scripted AIs and the saved checkpoints, and gets an Elo rating (`aokrl.benchmark`, Ave Hard fixed at 1500). A checkpoint 50 or more above the best saved one, confirmed over 8 seeds, is saved to `runs/saved/` and added below by the driver. Every rating is in `runs/selfplay/driver_holdout.log`.

Scripted AIs on the holdout maps: Attila 1461 / 1522 / 1518 (easy / medium / hard), Ave 1444 / 1484 / 1500, Turtle 1411 / 1464 / 1479.

| Checkpoint (`runs/saved/`) | Updates | Holdout Elo (95%) | Saved |
|---|---|---|---|
| `germania-castle-fog-stage6-vs-turtle-hard` (the start) | 0 | 1571 ± 21 | 2026-10-27 |
| `selfplay-stage7-u00200-holdout1622` | 200 | 1622 ± 21 | 2026-10-27 21:33 |
<!-- holdout ratings: driver_holdout.py adds rows above this line -->

Stopped at update 350, overfitting: the holdout rating went 1612, 1622, 1652, then 1568 at update 300 (below stage 6), while the training win rate kept rising (70%, 71%, 73%, 76% at 350) and the anchor KL jumped from 0.25 to 0.34. The best checkpoint stays `selfplay-stage7-u00200-holdout1622`; update 250 (1652 ± 28, not confirmed) is `runs/selfplay/train/policy-00250.pt`.

### Sixth trial (2026-10-27): every original map

Against the overfitting, `runs/selfplay2` trains on every map of the original game (`is_legacy`): the three set pieces (Agincourt, Hastings, Hannibal's Crossing) as they are in the Imperial Age, and every other one both as a battle map in the Castle Age (24) and as a full game from the Dark Age (24), still never a holdout map. Each new battle map (`tools/make_battle_map.py --spawns`) places the armies at the base map's two spawn positions furthest apart, as players start; `germania_battle` keeps its armies in the middle. (Those 23 new battle maps were deleted on 2026-11-07: no current model descends from `selfplay2`.) It starts from `selfplay-stage7-u00200-holdout1622` with the fifth trial's other settings; `driver_holdout.py` adds its saved checkpoints to the table above (updates counted from stage 6).

Stopped at update 150: the holdout rating fell from the start's 1617 ± 21 to 1587 ± 27 at update 50 and 1572 ± 27 at update 100, while the training win rate rose from 60% to 70% and the anchor KL reached 0.19. More maps alone did not stop the drift.

## Plan (2026-10-28): three models

The lessons of every run so far, for models 1 and 3, are collected in LEARNINGS.md.

Decided with the user on 2026-10-28, after the fifth to seventh trials (one general model drifted on unseen maps):

| Model | Maps | Settings to cover | Overfitting |
|---|---|---|---|
| 1 | Every original map (`is_legacy`) except the set pieces | Every starting age, every victory condition (conquest, wonder, time limit), fog of war and blackmap on and off | Not a concern: these are its maps |
| 2 | The original set pieces: Agincourt, Hastings, Hannibal's Crossing (armies as placed) | Every starting age, fog of war and blackmap on and off; the user expects no other setting to matter | Not a concern |
| 3 | Generated maps (`random:STYLE[:SIDE]`) | To be settled; River Valleys seed 27102 (`holdout_full`, `holdout_battle`) stays out of training | The holdout measures it |

- Order: model 2 first (its games are short, so it trains fastest), then 1, then 3.
- Benchmark: the same Elo system (`aokrl.benchmark`, Bradley-Terry, Ave Hard fixed at 1500, mirrored games, the nine scripted AIs and saved checkpoints as references), on each model's own maps and settings.
- Stop when a model reaches 2000 Elo on its benchmark (confirmed over 8 seeds; raised from 1900 on 2026-10-28). Model 2 is one model per set piece, each to 2000 on its own map.
- One GPU job at a time (aok-rl/NETWORK.md "Hardware").
- Training draws opponents and scenarios in proportion to how often the agent lost against each in the last 25 updates (draws half, at least 5%): `runs/drivers/driver.py` with `adaptive`, through ppo's `--opponent-weights` and `--map-weights`. Self-play loses about half its games by construction, so it takes over as the scripted AIs get easy.
- Model 2: `runs/model2`, from experiment A's `runs/selfplay3/sp-u00150.pt` (1386 ± 17 on the holdout), random civilizations, against self-play and all nine scripted AIs; speed and survival rewards paced per set piece at the round by which 90% of its decisive scripted games ended (`--map-reward-rounds`: Agincourt 14, Hastings 22, Hannibal's Crossing 60), so a faster win earns more; the 24 scenarios are each set piece in each age with fog on and off (`aokrl.benchmark --scenarios setpiece`); rated every 25 updates on 2 seeds.

On 2026-10-28 Hannibal's Crossing's buildings became inactive (`inactive_buildings`: the defender can no longer train), so `runs/model2b` restarts from `model2-setpieces-u00200-elo1740` with the scripted AIs re-rated on the new Hannibal scenarios (the elephant side now wins 94% of decisive scripted games); ratings before and after are on slightly different scales.

Then units started resting on buildings (REQUIREMENTS.md §7.10) and Hannibal's Crossing's camp became a half-built Town Center with idle buildings (DIVERGENCE §18 #33), so on the user's call model 2 starts over as `runs/model2c`: a fresh network cloned from 1,200 scripted set-piece games (Attila, Ave and Turtle Hard, both seats, `runs/model2c/demos`), then PPO as before, Hannibal's pace now 28 rounds. The scripted AIs were re-rated (`runs/benchmark/setpiece_games.jsonl`; the earlier games are in `runs/benchmark/old_setpiece_2026-10-28_prerest/`).

Model 2 (set pieces) saved checkpoints:

| Checkpoint (`runs/saved/`) | Updates | Set-piece Elo (95%) | Saved |
|---|---|---|---|
| `model2-setpieces-u00200-elo1740` | 200 | 1740 ± 14 | 2026-10-28 10:40 |
| `model2-agincourt-u00050-elo1549` | 50 | 1549 ± 14 | 2026-10-28 22:04 |
| `model2-agincourt-u00100-elo1659` | 100 | 1659 ± 15 | 2026-10-28 22:16 |
| `model2-agincourt-u00125-elo1717` | 125 | 1717 ± 15 | 2026-10-28 22:26 |
| `model2-hastings-u00100-elo1515` | 100 | 1515 ± 14 | 2026-10-28 23:44 |
| `model2-hastings-u00150-elo1571` | 150 | 1571 ± 14 | 2026-10-29 00:16 |
| `model2-hastings-u00225-elo1643` | 225 | 1643 ± 14 | 2026-10-29 00:59 |
| `model2-hastings-u00325-elo1701` | 325 | 1701 ± 14 | 2026-10-29 01:55 |
| `model2-hastings-u00550-elo1754` | 550 | 1754 ± 15 | 2026-10-29 09:47 |
<!-- model 2 ratings: runs/drivers/driver.py adds rows above this line -->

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
| `globals` | float32 [110, +10, +7] | Food, gold, income, unit cap, units, score, Ruins, pending research and age-up, round, enemies left, own age, own techs, own and enemy civilization, and the 25 features of the hand-written evaluation (§14.7). With `score_globals`, then the four score categories and the total, own and the leading enemy's (the game shows every score). With `mode_globals`, then the match's settings: conquest / wonder / time limit, fog of war, blackmap, and the map's width and height. |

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
- With `score_reward` > 0, it also carries `score_reward ×` the change of the seat's score margin (own total minus the best enemy's, in thousands) since its previous decision, starting from 0. The last change is paid with the match's end. With `score_potential`, the final margin is also taken back then, so the score only guides (potential-based shaping) and an episode's return is its result alone.

### The expert

With `expert: "ave:hard"`, a scripted AI shadows each agent seat. Each observation's `expert` field is the index of the action it would choose (in practice it is always found). `step(-1)` plays that action. The collection script uses it to record demonstrations, and PPO uses it for `--expert-coef`. When the agent plays differently, the shadow AI still assumes its own suggestion was played and moves on through its turn plan. Off its own trajectory, its labels drift toward `EndTurn` and research, so they are not usable as PPO targets yet (see the second trial).

### Config keys

All keys are optional. They are passed as a dict to `aokrl.VecEnv(config, num_envs, seed)`.

| Key | Default | Meaning |
|---|---|---|
| `seats` | `["agent", "ai:ave:hard"]` | One entry per player. |
| `maps` | five `random:STYLE:30` maps | One per episode in turn: `random:STYLE[:SIDE]` or a map file name. `MAP@AGE` fixes that map's starting age. |
| `maps_dir` | the repository's `Maps/` | Where named maps are. |
| `obs_size` | 32 | The observation grid. |
| `max_rounds` | 80 | Then the match is a draw (under `time_limit`, ranked by score). |
| `age`, `victory` | `dark`, `conquest` | As for `aok-sim`, plus `time_limit`. Several, comma-separated, for one per episode at random. |
| `fog_of_war`, `blackmap` | `on`, `on` | `on`, `off` or `random` (per episode). |
| `options` | none | Optional rules, as for `aok-sim`. |
| `heroes`, `civ_specials` | true, true | Heroes, and civilization bonuses (`--no-heroes`, `--no-civ-specials`). With both off the civilizations play alike. |
| `civs` | random | One civilization per seat, such as `["FRANKS", "MONGOLS"]`. |
| `expert` | none | `PERSONALITY:DIFFICULTY` of the shadowing scripted AI. |
| `max_commands_per_turn` | 200 | Agent commands per turn before the turn is ended for it. |
| `shaping`, `shaping_personality` | 0, `ave` | Shaping reward weight, and whose evaluation. |
| `draw_score_weight` | 0 | Reward of a draw by score share. |
| `survival_reward` | 0 | A loss pays −1 + this × min(rounds, T) / T, so holding out longer earns more (`--survival-reward`). |
| `speed_reward` | 0 | A win pays 1 + this × (1 − min(rounds, T) / T), so winning sooner earns more (`--speed-reward`). |
| `reward_rounds` | 0 (`max_rounds`) | T, the pace of the two above in rounds; set it near a match's usual length when the round limit is far longer (`--reward-rounds`). |
| `score_reward` | 0 | Weight of the zero-sum score reward. |
| `score_potential` | false | Take the score reward back at the match's end (`--score-potential`). |
| `score_globals`, `mode_globals` | false, false | Append the score and match-settings features to the globals. |
| `shuffle_seats` | true | Rotate seats each episode, so the agent moves first or second and starts on either side, independently. |
| `agent_position` | none | Start the first agent seat in this position (0-based): `reset` redraws the match until it does (`--agent-side N`, 1-based). With `shuffle_seats` off the agent also always moves first (`--no-shuffle-seats`). |

## The network (`aokrl/model.py`)

- **Board:** each categorical plane is embedded, then joined with the numeric planes and passed through a residual CNN (64 channels, 4 blocks by default).
- **State:** the board pooled (mean and max), joined with the globals through an MLP.
- **Value head:** an MLP from the state vector.
- **Policy:** each legal action is scored from the CNN's features at its actor's tile and its target's tile, embeddings of its type and item, its numbers, and the state vector. The softmax over the scores is the policy. This pointer-style design works for any number of actions, and spatial reasoning (where to move, whom to attack) comes from the CNN at the actual tiles.

Checkpoints (`.pt`) hold the observation spec, the network's size and its weights. `fit_to_spec` adapts a checkpoint to an environment with more optional globals (zero weights for the new ones) or another grid size.

[NETWORK.md](NETWORK.md) proposes a replacement for this network and its observations: what is wrong with the current ones (measured), prior work, the chosen design and the order to implement it.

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
| `tests/env.rs` | Rust tests: random and expert episodes, self-play determinism, shaping, the score reward, mixed settings and per-map ages, auto-reset. |
| `examples/episode_stats.rs` | Decisions per game, actions per decision, expert coverage and speed: `cargo run --release -p aok-rl --example episode_stats`. |
| `python/aokrl/` | `env.py`, `model.py`, `collect.py`, `bc.py`, `ppo.py`, `evaluate.py` (with results per map, side and turn order), `stages.py`. |
| `python/tests/test_smoke.py` | The end-to-end smoke test. |
| `NETWORK.md` | The proposed network redesign. |
