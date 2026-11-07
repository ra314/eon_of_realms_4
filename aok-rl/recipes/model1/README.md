# Model 1: how the 1718 checkpoint was made

Model 1 plays 1v1 full games on the 24 original maps other than the set pieces. Its best checkpoint is
`runs/saved/model1-league3-u00125-elo1718.pt`, shipped to the game as `Assets/rl_models/model1-1718.pt`
(sha256 `681d4075…62a65`, the same file). This folder holds everything needed to train it again:
the scripts and settings, copied from `runs/` (which git ignores), and the history below.

It is a fresh network. No battle map, set piece or earlier trial (the `germania_battle` stages,
`selfplay`, `selfplay2`) is in its history.

## Lineage

| Step | Run (`runs/…`) | Starts from | What changes | Result | Checkpoint |
|---|---|---|---|---|---|
| 0 | `model1/demos` | — | 600 scripted games (`collect.sh`) | 44 shards, 829k decisions | — |
| 1 | `model1/bc.pt` | a random network (64 channels, 8 blocks: the `bc.py` defaults) | behaviour clone, 8 epochs | held-out expert match 50.6%; **1139** | `bc.pt` (sha256 `e1d8cd13…`) |
| 2 | `model1` | `bc.pt` | PPO, lr 1e-4, entropy 0.003, 24 envs | u25 1184, **u50 1405**, u75 1308 (slide; stopped by hand) | `saved/model1-u00050-elo1405.pt` (`e1e448d2…`) |
| 3 | `model1-fine` | 1405 | lr 3e-5, entropy 0.001, critic warm-up 5 | u25 1486, **u50 1600**, u75 1590, u100 1572 (stopped by hand) | `saved/model1-fine-u00050-elo1600.pt` (`8bd853b3…`) |
| 4 | `model1-league3` | 1600 | 96 envs, lr 1e-5, train fraction 0.5, critic warm-up 25, opponent sampling (power 1), the three saved checkpoints in the self-play pool, round limit 250 on the four long maps | quick readings 1583, 1597, 1646, 1676, 1683; u125 full 1697, **confirmed 1718 ± 10** | `saved/model1-league3-u00125-elo1718.pt` (`681d4075…`) |

Dates: demos and BC 2026-10-30 morning; step 2 2026-10-30 13:03–17:03; step 3 2026-10-30 17:59 to 10-31 02:07;
step 4 2026-11-02 19:51 to 11-03 04:59 (the save). Ratings are legacy Elo with Ave Hard fixed at 1500. Each
rating is on its own random draw of 96 scenarios from the grid, so the same checkpoint re-rates 20–25
points off (1405 was 1385 as step 3's start, 1600 was 1612 as step 4's).

Every later run from 1718 (`model1-league4` … `league10`, `model1-ck`) did worse and saved nothing:
see `aok-rl/HANDOFF.md`. league3 itself went on to u275 and slid (u250 1531), so **u125 is the one to keep**.

## Settings shared by every step

- Maps: the 24 `is_legacy` maps other than Agincourt, Hastings and Hannibal's Crossing (`benchmark.legacy_maps()`).
- Every setting drawn per game: ages dark/feudal/castle/imperial; victory conquest/wonder/time limit; fog and
  blackmap random; options `heroes,specials,garrison,fire,walls,wrap,convert` each on or off, shown to the network
  (`--option-globals`). 150 rounds (step 4: 250 on archipelago_large, bridges_large, corner_kingdoms, desertstrife).
- Opponents: self-play and the nine scripted AIs (Attila, Ave, Turtle at Easy/Medium/Hard).
- Rewards: `--score-reward 0.25 --survival-reward 0.5 --speed-reward 0.5 --score-potential`, per-map paces
  `--map-reward-rounds` (from the scripted games' lengths); gamma and the other PPO flags are `ppo.py` defaults.
- Driver: adaptive opponent and map weights from the last 25 updates' losses (floor 0.05), a rating every 25
  updates, a save 50 above the bar after a confirmation on a second draw, 1 seed per draw.

The exact flags are in each phase folder: `driver.json`, `train_args.json` (the PPO flags) and
`references.json` (the reference checkpoints at the start; the driver adds each save).

## Steps to reproduce

From the repository root, with the venv and the Python package built
(`cd aok-rl && ../.venv/bin/maturin develop --release`). The scripts use this machine's absolute paths.

1. **Scripted ratings** (CPU, hours): `bash aok-rl/recipes/model1/legacy_rate.sh` plays the nine AIs on
   `legacy:384:1` into `runs/benchmark/legacy_games.jsonl`. Run it again after step 4's long-map limits are in
   (`benchmark.LONG_MAPS`): only those scenarios are new (`runs/benchmark/legacy_rate_long.sh` did this on 2026-11-02).
2. **Demos** (CPU): `bash aok-rl/recipes/model1/collect.sh` (Attila Hard, Ave Hard, Attila Medium; seeds 11–13).
3. **Clone** (GPU), from `aok-rl/python`:
   `../../.venv/bin/python -m aokrl.bc --data ../../runs/model1/demos --out ../../runs/model1/bc.pt --epochs 8 --holdout-shards shard-11-0005.npz,shard-12-0005.npz,shard-13-0005.npz`
4. **Each PPO phase** (GPU): copy a phase folder to `runs/<run>/`, set `start` in `driver.json` to the previous
   step's checkpoint, then from `runs/`:
   `nohup ../.venv/bin/python -u ../aok-rl/recipes/model1/driver.py 30 "$PWD/<run>" >> <run>/driver.log 2>&1 &`
   (the first argument is a deadline in hours). Stop phases 2 and 3 by hand at the first reading well below the
   last (as was done at u75 and u100); keep the checkpoint the driver saved.

## What will differ

- **Not bit-identical.** GPU training is not deterministic, and the adaptive weights follow the training games,
  so a rerun gives a similar model, not the same file. The 1718 file itself is the record.
- **Code version.** Model 1's code was uncommitted while it trained. The first commit with all of it is
  `ad107fb` (2026-11-07), which also adds things step 4 did not use (games carried across PPO restarts, used only
  from league10). Engine rule changes after 2026-11-03 change the games slightly.
- **Driver.** `driver.py` here is the 2026-11-04 version: it adds the optional `maps` key (for `model1-ck`),
  which these phases don't set. Step 4 ran the version with quick readings; steps 2 and 3 ran before quick
  readings existed (`runs/drivers/driver.before-quick.py`), which these phases' `driver.json` files don't use.
