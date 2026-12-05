# aok-sim: headless matches and AI tuning

`aok-sim` plays AI-vs-AI matches with no Godot and no network. It has two commands:

- `play` plays a batch of matches and prints who won. Use it for regression checks, map fairness and A/B tests (ARCHITECTURE.md §14.9).
- `tune` improves one AI personality's weights by self-play (ARCHITECTURE.md §14.10). The rest of this file is about `tune`.

## What `tune` does

`play` seats are `PERSONALITY[:DIFFICULTY[:CIV]]`. This game's AIs are `attila`, `turtle`, `ave` (also written `attila-eon`, ...) and `boomer`; the original DS AIs ported from the ROM are `attila-ds`, `turtle-ds` and `ave-ds` (`aok-engine/src/ai/ds`, `Design Docs/ROM Findings/AI.md`). `tune` does not apply to the DS ports: they have no weights file.

The AI's behaviour is set by hand-written numbers in `aok-engine/data/ai/personalities.ron`. For each personality (Attila, Turtle, Ave) there are:

- `eval`: 25 feature weights the tactics use to score a position (own army, enemy army, income, danger, scouting, ...).
- `strategy`: villagers per town, the army's share of spending, the ratio at which it attacks, Tower, Castle and Wonder priorities, and so on.
- `ability_worth`: how much each unit ability counts when choosing what to train.

`tune` searches these numbers (55 per personality) with **CMA-ES**, a standard black-box optimiser, in its separable (diagonal) form. Each generation:

1. It samples a population of candidate weight sets around the current best guess (16 by default).
2. Each candidate plays matches against the **baseline**: the shipped weights, or the file you give with `--personalities`. It plays every opponent personality, several seeds and maps, and every seed from both sides. All candidates play the same seeds, maps and civilizations, so they are compared fairly.
3. Each candidate's **fitness** is its points per game: 1 for a win, 0 for a loss, and its share of the total score for a draw at the round limit.
4. The search distribution moves toward the better candidates and narrows as it settles.

After every generation it writes the current best guess (the distribution's mean, not the luckiest candidate) as a complete `personalities.ron`. Every few generations it **validates** that guess on seeds tuning never used. A validation fitness above 0.5 means the tuned weights beat the baseline.

The baseline does not change while a run lasts. The other two personalities keep their shipped weights in the output file.

## Running it on your PC

### 1. Install Rust

Install Rust 1.94 or later from <https://rustup.rs> (Windows, macOS or Linux). Godot isn't needed.

### 2. Get the code and check it builds

```
git clone https://github.com/ra314/eon_of_realms_4.git
cd eon_of_realms_4
cargo test -p aok-sim --release
```

Run every command from the repository root: the default `--maps-dir Maps` is relative to it.

### 3. A quick trial (a few minutes)

```
cargo run --release -p aok-sim -- tune --personality ave --generations 2 --seeds 2 --out tune-trial
```

It prints one line per generation and a validation line at the end. If those appear, everything works.

### 4. A real run

```
cargo run --release -p aok-sim -- tune --personality ave --generations 40 --out tune-ave
```

It uses every CPU core. Each generation plays 16 candidates × 3 opponents × 6 seeds × 2 sides = 576 matches, and each validation plays 120 more. The run on a 4-core container took roughly 3 to 4 minutes per generation, so 40 generations take about 2.5 hours. Time scales with core count: a 16-core desktop is about four times faster.

**Stopping and resuming:** stop with Ctrl+C at any time. Everything is saved after each generation. To continue, run the same command with `--resume on`:

```
cargo run --release -p aok-sim -- tune --personality ave --generations 40 --out tune-ave --resume on
```

To go further than planned, resume with a larger `--generations`.

Tune one personality per run. Different `--out` directories let you run them one after another, or at the same time with `--threads` splitting the cores between them.

### 5. Read the results

Output in the `--out` directory:

| File | What it holds |
|---|---|
| `personalities.ron` | All three personalities, the tuned one at its current best guess. The other two stay as in the baseline. |
| `log.jsonl` | One line per generation: best, median and worst candidate fitness, the step size `sigma`, failures, seconds, and every tuned value. |
| `validation.jsonl` | One line per validation: wins, losses, draws, fitness and its 95% margin. |
| `state.json` | The optimiser's state, for `--resume on`. |

What to look for:

- **Validation fitness** is the result that matters. For example, `0.580 ± 0.088` means the tuned weights scored 58% against the baseline, and the true value is very likely between 49% and 67%. A result is only convincing when the whole interval is above 0.5. Use `--validate-seeds 50` or more for a tighter interval.
- **Training fitness** (the per-generation lines) is noisy and too optimistic, because the best candidate of 16 is partly lucky. Don't judge by it.
- **`sigma`** should slowly shrink. If it grows for many generations, the fitness signal is mostly noise: raise `--seeds`.
- **Failures** are AI bugs (a refused command or a stalled turn), not the weights' fault. A few are tolerated and scored as a draw. Many of them are worth reporting.

At the end, `tune` prints every value that changed from the baseline.

### 6. Confirm and ship

The validation lines already are a head-to-head against the baseline on fresh seeds. For an extra check, play the tuned file and the shipped one against the other personalities on new seeds and compare the win counts:

```
cargo run --release -p aok-sim -- play --map random:continental:30 --players ave:hard,attila:hard --seeds 5000..5100 --max-rounds 80 --personalities tune-ave/personalities.ron
cargo run --release -p aok-sim -- play --map random:continental:30 --players ave:hard,attila:hard --seeds 5000..5100 --max-rounds 80
```

To ship, copy the file over the game's weights and run the tests:

```
cp tune-ave/personalities.ron aok-engine/data/ai/personalities.ron
cargo test
```

The game reads the weights at build time, so rebuild the extension (`cargo build -p aok-gdext --release`) before playing in Godot.

**Iterating:** once a tuned file ships, the next run's baseline is the shipped file, so each round must beat the last. To run against a file that hasn't shipped yet, pass it as `--personalities FILE`.

## Options

| Option | Default | Meaning |
|---|---|---|
| `--personality` | `ave` | The personality to tune: `attila`, `turtle` or `ave`. |
| `--difficulty` | `hard` | The difficulty both sides play at. Hard has no random noise, which makes fitness least noisy. |
| `--opponents` | `attila,turtle,ave` | The baseline personalities to play against, all of them each generation. Its own personality means a copy of its baseline self. |
| `--maps` | five generated styles at 30×30 | Comma-separated maps, as for `play`: `arabia` (a file in `Maps/`) or `random:STYLE[:SIDE]` (`continental`, `rivervalleys`, `highlands`, `lakelands`, `desert`). Seeds cycle through them. |
| `--seeds` | `6` | Seeds per opponent per generation; each is played from both sides. More seeds mean slower, less noisy generations. |
| `--generations` | `40` | When to stop (counting from the start, also when resuming). |
| `--lambda` | 4 + 3 ln(parameters) = 16 | Candidates per generation. |
| `--sigma` | `0.3` | The initial step size, in units of each parameter's scale. At 0.3, a weight of 4.0 starts by moving about ±0.6. |
| `--params` | `eval,strategy,abilities` | Which groups to tune. `--params eval` tunes the 25 feature weights only: fewer parameters, faster convergence. |
| `--max-rounds` | `80` | Round limit per match. The match is a draw after it. |
| `--age` | `dark` | The starting age. |
| `--victory` | `conquest` | `conquest` or `wonder`. |
| `--options` | none | Optional rules, as for `play`: any of `garrison,fire,walls,wrap`. Tune with the rules the game will be played with. |
| `--threads` | all cores | Matches played in parallel. |
| `--out` | `tune-out` | The output directory. |
| `--resume` | off | `on` continues from `OUT/state.json`. The parameter set, population and seed come from the state file. Match options come from the command line, so keep them the same. |
| `--validate-every` | `5` | Generations between validations (0: only at the end). |
| `--validate-seeds` | `20` | Seeds per opponent for validation, on seeds tuning never uses. |
| `--rng-seed` | `1` | Seeds the optimiser and the match seeds. The same seed and options reproduce a run exactly. |
| `--personalities`, `--difficulties` | the shipped files | The baseline weights. |
| `--maps-dir` | `Maps` | Where named maps are. |

## How parameters move

Each parameter moves as `base + x × scale` and is then clamped to its bounds, so the optimiser treats all parameters alike:

- **Feature weights:** scale is half the starting value (at least 0.5). A weight never changes sign, because own army should always count for and enemy army against.
- **Strategy fields:** each has a hand-set scale and bounds, for example villagers per town 1 to 6 in steps of about 1, and attack ratio 0.1 to 5 in steps of about 0.3. Integer fields are rounded.
- **Ability worths:** scale 10, bounds -100 to 200.

All of this lives in `fields()` in `src/tune.rs`, in one place.

## Pitfalls

- **Overfitting:** tuning on one map or against one opponent learns that map or opponent. Keep several map styles and all three opponents.
- **Noise:** a match is a coin flip with a bias. With 36 matches per candidate, two candidates' fitnesses differ by ±0.1 by luck alone. CMA-ES copes with this by averaging over the population, but signal improves only slowly with `--seeds`.
- **Personality drift:** tuning maximises wins, so Turtle may stop turtling. If its character matters more than its strength, tune fewer groups (`--params eval`) or a smaller `--sigma`.
- **Easy and Medium** use the same personality weights with noise and lower diligence (`difficulties.ron`), so tuned weights make every difficulty stronger. Re-check the difficulty table in ARCHITECTURE.md §14.8 after shipping.
