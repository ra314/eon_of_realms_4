# Handoff: RL training state (2026-10-28 14:40 AEDT)

For the next session continuing the RL work. Read this, then aok-rl/LEARNINGS.md (lessons from every run) and aok-rl/README.md "Plan (2026-10-28): three models". Everything below runs on the user's desktop (RX 7800 XT, 12 cores) from the repository root:

    /home/ra141/All/Creative Work/Programming/Godot Games/Eon of Realms/Eon of Realms 4

The path has spaces: quote it. Python is `.venv/bin/python` (no need to activate). After any Rust change under `aok-engine/` or `aok-rl/`, rebuild the Python package: `cd aok-rl && ../.venv/bin/maturin develop --release`.

## The goal

Three specialist models, each trained until it reaches its target on its own benchmark (confirmed over 8 seeds): **2000 Elo** (raised from 1900 on 2026-10-28 22:57); model 2 must reach it on each set piece separately. Overfitting does not matter for models 1 and 2.

| Model | Maps | Status |
|---|---|---|
| 2 | The original set pieces, as placed: Agincourt, Hastings, Hannibal's Crossing; every starting age; fog on and off | **In progress: one model per set piece, below** |
| 1 | Every other original map (`is_legacy`), as battle maps and full games; every starting age and victory condition | Not started |
| 3 | Generated maps; River Valleys seed 27102 (`Maps/holdout_full.txt`, `Maps/holdout_battle.txt`) is the holdout and never trained on | Not started |

## Model 2: where it stands

- Rules changed today, so model 2 started over from a fresh network:
  - **Resting** (REQUIREMENTS.md §7.10): a unit on a working building regains 20 HP at its owner's turn start.
  - **Hannibal's Crossing** (DIVERGENCE §18 #33): the defender's Tower is now a half-built Town Center, and its Barracks, Stable and Blacksmith are idle (they heal and fortify, but cannot train or research).
  - The scripted AIs learned to rest (a `RESTING` evaluation feature; `aok-sim/examples/rest_usage.rs` measures it).
- The scripted AIs were re-rated on the 24 set-piece scenarios: `runs/benchmark/setpiece_games.jsonl` (Attila Medium 1532 … Turtle Easy 1400, Ave Hard fixed at 1500).
- `runs/model2c/demos`: 1,200 scripted games (Attila, Ave, Turtle Hard, both seats), 352k decisions.
- `runs/model2c/bc.pt`: behaviour clone, 8 epochs, held-out expert match 81.4% (`bc.log`).
- `runs/model2c/driver.json` and `train_args.json`: PPO from `bc.pt`, adaptive sampling (opponents and scenarios in proportion to recent losses), self-play plus all nine scripted AIs, random civilizations, anchor 0, `--score-potential`, reward pace per set piece (`--map-reward-rounds`: Agincourt 14, Hastings 22, Hannibal 28), rated every 25 updates on 2 seeds, save at +50 over the best saved, stop at 1900.
- The driver was stopped at 14:40 while rating `bc.pt` (the baseline), before any PPO update. Games already played are in `runs/model2c/bench.jsonl` and are skipped on restart.

## 2026-10-30: where model 2 stands

All three set pieces have fixed seats (seat 1 = first position's army) with a random first mover; Hannibal's Crossing adds the 100-day hold-out rule and has one model per side. Best confirmed (target 2000): **Agincourt 2015, Hastings 2027, Hannibal camp 2024, Hannibal elephants 1380**. The elephants are the open problem: the adaptive opponent sampler (loss estimate squared) breaks them — they lose almost every game against the opponents it picks — so train them with opponents split evenly (driver `adaptive: false`), lr 1e-4 then 3e-5. Log: runs/drivers/NIGHT_NOTES.md "Night 2".

## Overnight 2026-10-29: where model 2 stands

Full log: `runs/drivers/NIGHT_NOTES.md` (untracked). Best confirmed (target 2000 each): **Agincourt 2015, target reached** (`runs/saved/model2-agincourt-X2_fine-u00375-elo2015.pt`; fine-tuned from u200 with lr 3e-5, entropy 0.001: `runs/m2x-X2_fine`), **Hastings 1754** (`runs/saved/model2-hastings-u00550-elo1754.pt`, `runs/m2-hastings` at lr 1e-4; it then sat at ~1790 at lr 3e-5 in `runs/m2x-HS_fixed`, which was resumed on 2026-10-29 12:50 for up to 4 h), **Hannibal's Crossing 1502** (draw reward −0.3, survival 0: `runs/m2x-H_draw`). Lessons: fine-tune once the fast phase stalls; on Hannibal's Crossing a draw must cost (new `--draw-reward`), and it still drifts toward draws after ~75 updates. `driver.py` has `patience` (stop after N ratings without a save or a new best). The `m2x-*` runs are experiments from these checkpoints; `runs/drivers/night_queue2.sh` was the last queue. Learning rate: a fixed drop to 3e-5 beat `--kl-adaptive-lr 0.01` on Hastings (LEARNINGS.md); use the drop. Hannibal's Crossing is on hold while the user checks its balance by playing it. RL seats in the game (ARCHITECTURE.md §14.14): `cargo run --release -p aok-gdext --example rl_match -- MODEL MAP AI SEED` plays a whole match through the game's code and the sidecar.

## Model 2 per set piece (2026-10-28 21:53): running

On the user's call, model 2 is now **three models, one per set piece, each to 2000 Elo on its own map** (8 scenarios: 4 ages × fog on/off). The reason: each map trained alone improved, and every mix stalled or collapsed (LEARNINGS.md "One long, drawish map can wreck a mix"). The game knows which set piece is loaded and picks that map's model.

- `runs/m2-agincourt`, `runs/m2-hastings`, `runs/m2-hannibals_crossing`: model 2c's settings restricted to one map. PPO from `model2c/bc.pt`, self-play plus the nine scripted AIs, adaptive sampler, map paces 14 / 22 / 28. Driver suite `setpiece:MAP`, 4 seeds per rating (one map has a third of the scenarios), save at +50, stop at 2000 (raised from 1900 at 22:57: the chain was stopped and restarted, and Agincourt resumed from update 225).
- The scripted AIs' ratings differ per map: on Agincourt, Attila Medium and Hard are about 1660.
- `runs/drivers/model2_chain.sh 10` runs the three in turn, each until 2000 or 10 hours; it logs to `runs/drivers/model2_chain.log`. A 10-minute session cron posts progress.
- Stopping: kill the chain first (`pgrep -f '^bash drivers/model2_chain\.sh'`), or it starts the next map; then stop the driver and its child as below.
- Code: `benchmark play --scenarios setpiece:agincourt` plays one map's scenarios; `driver.py` takes suite `setpiece:MAP`.

## Model 2d (2026-10-28 evening): stopped at update 150

`runs/model2c`'s PPO collapsed (rating 1387 → 1292 by update 200; Agincourt 0.30 → 0.08). The diagnosis (`runs/m2diag`, LEARNINGS.md "One long, drawish map can wreck a mix") found that training on Hannibal's Crossing together with the other two set pieces causes it. Each map trained alone improves, and so do Agincourt and Hastings together. The speed reward, learning rate and entropy were not the cause.

`runs/model2d` (on the user's go-ahead) is model 2c's setup with Hannibal's Crossing left out of **training** (16 scenarios, paces 14/22). It is still **rated** on all 24 set-piece scenarios. It started from `model2c/bc.pt` at 20:56 and was stopped at 21:50 (user's call) at update 150, with `train/last.pt` saved; restarting with the command below resumes it. Ratings: bc.pt 1387, then 1417, 1412, 1387, 1369, 1407 at updates 25–125 (all within noise; no save). Training wins dipped at updates 76–100 with longer games and more draws, then recovered; update 150's partial Agincourt score was 0.38 (bc.pt 0.31). Unlike `m2diag/E4_agin_hast` (same maps, no self-play, uniform sampler, one uninterrupted process), it did not climb steadily; self-play, the sampler, the driver's restarts and single-seed luck are untested explanations.

    cd "/home/ra141/All/Creative Work/Programming/Godot Games/Eon of Realms/Eon of Realms 4/runs"
    nohup ../.venv/bin/python -u drivers/driver.py 24 "$PWD/model2d" >> model2d/driver.log 2>&1 &

Hannibal's Crossing alone, 100 updates from `bc.pt`: training wins 0.14 → 0.32 with model 2's rewards (`m2diag/H1_hann`), 0.14 → 0.24 without speed and survival (`H3_hann_noshape`). **Open question:** how to bring Hannibal's Crossing back without the interference. Options to test once model 2d plateaus: add it at a low fixed map weight; train it as a separate stage after the other two (LEARNINGS: stages in turn did not forget); or fine-tune model 2d's best checkpoint on it with an anchor.

Per-update numbers: `runs/model2d/train.log` (text) or `runs/model2d/train/log.jsonl`.

Reading progress:

    grep -E '^[0-9]{2}:[0-9]{2} (BASELINE|REFERENCES|TRAINING|WEIGHTS|ELO|CONFIRM|SAVED|TARGET|ERROR)|Traceback' runs/model2d/driver.log | tail
    tail -1 runs/model2d/train/log.jsonl

- `ELO update N: setpiece R ± E (bar B, start S)`: the rating of checkpoint N (± is a 95% interval; 2 seeds give about ±18, so differences under about 40 are noise).
- `SAVED name`: confirmed at least 50 over the bar; copied to `runs/saved/` and added to the README "Model 2" table.
- `WEIGHTS`: what the sampler is emphasising. The training win rate falling when hard cases are weighted up is expected.
- Per-set-piece scores from the benchmark games (useful to find the bottleneck):

      python3 - <<'EOF'
      import json
      g=[json.loads(l) for l in open("runs/model2d/bench.jsonl")]
      who="rl:sp-u00100"   # the checkpoint to inspect
      for m in ("agincourt","hastings","hannibals_crossing"):
          v=[x for x in g if x["a"]==who and x["b"].startswith("ai:") and x["map"]==m]
          w=sum(x["a_score"]==1 for x in v); d=sum(x["a_score"]==.5 for x in v)
          print(m, round(sum(x["a_score"] for x in v)/max(len(v),1),2), "W",w,"D",d,"L",len(v)-w-d)
      EOF

What to watch for (from the previous model 2 attempts, before resting existed): the rating rose about 70 points and then plateaued around 1690–1740; Hannibal's Crossing was the bottleneck (many draws at the 100-round limit from the elephant side). If it plateaus, look at the per-set-piece scores before changing anything, and tell the user what you see and what you propose. The user makes the call on rule and map changes.

## Rules you must follow

- **One process on the GPU at a time.** Several GPU processes crashed the machine twice (amdgpu firmware hang). The driver runs PPO and benchmarks in turn; never start a second training, benchmark of checkpoints, cloning or evaluation while a driver runs. The driver logs the kernel's GPU page-fault count; anything above 0 is a warning sign: stop and tell the user. Scripted-only benchmarks (no `--policies`) and Godot screenshots use no compute and are fine.
- **No CPU inference** for checkpoints: the user wants the GPU used.
- **Stopping a driver** (kill the driver first, then its child, or the child keeps running as a second GPU process later):

      D=$(pgrep -f '^\.\./\.venv/bin/python -u drivers/driver\.py'); [ -n "$D" ] && kill $D
      for p in $(pgrep -f '^/home/\S* \S* \S* \S* \S* \S* \S* \S*\.venv/bin/python -m aokrl\.'); do kill $p; done

  Always anchor `pgrep -f` patterns with `^`: an unanchored pattern matches your own shell and kills it.
- **Changing a running run's settings** (`train_args.json`, `driver.json`): stop the driver, edit, restart it with the same command. The driver reads them only at start, re-rates the starting checkpoint on each start (cached games make that quick), and resumes PPO from `train/last.pt`. A resumed PPO reads the anchor coefficient from `last.pt`, not the command line.
- **Never train on the holdout maps** (`holdout_battle`, `holdout_full`).
- **Battle maps** (if you make any): armies at the base map's two spawn positions furthest apart (`tools/make_battle_map.py --spawns`). Never make battle maps of the set pieces.
- **Ask before** installing anything, downloading, or web lookups; before committing or pushing; before deleting files you did not create in the session; before changing game rules, maps or the scripted AI.
- Refer to the user as they/them. Keep updates short: rating table, what it means, next step.

## After model 2

- **Model 1:** needs its own benchmark suite of original non-set-piece maps (every age and victory condition), the scripted AIs rated on it first (CPU, beside nothing on the GPU), reward paces from their game lengths, then BC from scripted games on those maps and PPO with `runs/drivers/driver.py`. `driver.py` supports the suites `holdout` and `setpiece`; model 1 needs a new suite in `aokrl/benchmark.py` (`scenarios()`) and in `driver.py` (`SUITE_ARGS`, `in_suite`). Discuss the suite with the user first: it will be large (27 maps × 4 ages × 3 victories × fog).
- **Model 3:** the holdout's scripted ratings in `runs/benchmark/games.jsonl` predate resting; re-rate them (`python -m aokrl.benchmark play --out ../../runs/benchmark/games.jsonl --seeds 12 --holdout-only`, after moving the old holdout games aside) before using that suite.

## Uncommitted work

Nothing from 2026-10-27/28 is committed. It includes: the threaded benchmark (GPU crash fix), weighted sampling and per-map fog, reward pace and weights in the env and `ppo.py`, the battle-map generator's `--spawns`, 24 new battle maps and the new holdouts, resting (§7.10), idle and unfinished pre-placed buildings and the Hannibal's Crossing change (§18 #33), the AI's `RESTING` feature and home fallback, `aok-sim/examples/rest_usage.rs`, `bc.py --holdout-shards`, and docs (REQUIREMENTS, ROM Findings, README, LEARNINGS, NETWORK). Tests, clippy and the formatter were clean when last run. Ask the user before committing. `runs/` (checkpoints, logs, drivers) is not tracked.

## Other notes

- The reverse-engineering workspace (decompiled ROM, Ghidra project) is in the user's Trash: `~/.local/share/Trash/files/Decomp`. The user may want it restored.
- Godot 4.7.2 for screenshots: `"../../Godot_v4.7.2-stable_linux.x86_64" --path "<repo>" -- --autoplay --map=NAME --age=Castle --reveal --overview --shot=FILE.png` (after `cargo build -p aok-gdext`). This session cannot attach files; give the user the absolute path.
