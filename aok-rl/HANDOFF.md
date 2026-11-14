# Handoff: RL training state (2026-10-31 15:00 AEDT)

For the next session continuing the RL work. Read this, then aok-rl/LEARNINGS.md (lessons from every run) and aok-rl/README.md "Plan (2026-10-28): three models". Everything below runs on the user's desktop (RX 7800 XT, 12 cores) from the repository root:

    /home/ra141/All/Creative Work/Programming/Godot Games/Eon of Realms/Eon of Realms 4

The path has spaces: quote it. Python is `.venv/bin/python` (no need to activate). After any Rust change under `aok-engine/` or `aok-rl/`, rebuild the Python package: `cd aok-rl && ../.venv/bin/maturin develop --release`.

## The goal

Three specialist models, each trained until it reaches its target on its own benchmark (confirmed over 8 seeds): **2000 Elo** (raised from 1900 on 2026-10-28 22:57); model 2 must reach it on each set piece separately. Overfitting does not matter for models 1 and 2.

| Model | Maps | Status |
|---|---|---|
| 2 | The original set pieces, as placed: Agincourt, Hastings, Hannibal's Crossing; every starting age; fog on and off | Trained to a plateau (2026-11-10): Agincourt 2015, Hastings 2317, Hannibal camp 2125; Hannibal elephants 1380 on hold |
| 1 | Every other original map (`is_legacy`), **full games only (no battle maps)**, 1v1; every age, victory, fog and match option | **Stopped 2026-10-31 15:00 at 1637 (best reading), 1600 confirmed; below** |
| 3 | Generated maps; River Valleys seed 27102 (`Maps/holdout_full.txt`, `Maps/holdout_battle.txt`) is the holdout and never trained on | Not started |

Model 1's best checkpoint (1718) and how to train it again: `aok-rl/recipes/model1/README.md`.

## Model 1 diagnostics, 2026-11-12 (the user's request: test why model 1 plateaus)

- **Rating noise.** The ± on a reading is game noise only. A fresh uniform draw of 48 adds as much again from which scenarios are drawn (~±45 per quick reading at 95%). **Stratified draws** (`legacy:N:SEED:strat`, new in `benchmark.py`: the same number of scenarios per map) remove nearly all of it: two fresh 96-scenario stratified draws gave 1703/1701, 1658/1661, 1510/1512, 1579/1576 for four checkpoints. Use `:strat`, and the same draw for checkpoints being compared.
- **The slides are real and broad** (paired, both draws, vs 1718 = 1702): league3 u75 −42, league10 u250 −124, league3 u250 −191 (95% ranges ±20). league10 lost most on short maps (Arabia 0.67 → 0.44, Brittania 0.85 → 0.64, Germania 0.80 → 0.61), not the long ones.
- **The critic carries almost no information on long games.** Frozen 1718 (lr 0, 120 updates, 927 games; new `ppo --dump-values`; `ppo` now logs `explained_variance` against its GAE targets, which flatters: 0.8). Against the real discounted returns: explained variance 0.09 overall, −0.24 on the four long maps (Corner Kingdoms −0.61). After the best linear rescaling, mid-game it explains 2–4% on long maps and 7–22% on others; correlation of the value with the game's result in the last fifth of the game is 0.13 on Corner Kingdoms (0.9 on Arabia, Brittania). It is also over-optimistic everywhere (mean value 0.15–0.3 above the mean return on long maps). With GAE λ 0.95 (~20 decisions of look-ahead) and games of 1,000–4,000 decisions, the advantages are mostly short-term shaped reward plus critic noise: a likely cause of the plateau and the broad drift. Not yet tested: fixes (higher λ, a separate or larger value network, critic-only training on carried-over games, outcome targets).
- Files: scratchpad only (`exp1/`, `exp2/` of session 3186c6e2), analysis scripts there.
- **Critic lab (`runs/critic-lab/`, `aokrl/value_lab.py`).** Dataset: frozen 1718 (lr 0, `ppo --dump-values --dump-obs`), 360 updates, long maps weighted 3×: 2,050 games, every 8th position (`games/*.npz`, 659 MB). 1,735 train / 315 validation games (split by game). Validation, explained variance of the Monte Carlo return (all / long maps / long mid-game) and correlation with the result (long mid / short mid):

  | Critic | EV | long | long mid | corr long mid | corr short mid |
  |---|---|---|---|---|---|
  | 1718 as is | 0.22 | 0.07 | 0.08 | 0.28 | 0.80 |
  | 1718 trunk frozen, new head | 0.41 | 0.19 | 0.25 | 0.21 | 0.59 |
  | 1718 fine-tuned (best epoch 2) | 0.46 | 0.27 | 0.34 | 0.32 | 0.60 |
  | fresh 32×4 (best epoch 6) | 0.50 | 0.31 | 0.37 | 0.44 | 0.58 |
  | fresh 64×8 (epoch 3) | 0.46 | 0.26 | 0.37 | 0.41 | 0.56 |
  | fresh 64×16 (epoch 4) | 0.45 | 0.24 | 0.27 | 0.36 | 0.57 |
  | 1718 fine-tuned on the result (±1) | — | — | — | 0.43 | 0.83 |

  Findings: (1) **size does not matter** (32×4 ≈ 64×8 ≈ 64×16); all overfit after 2–6 epochs, so the critic is short of games, not capacity. (2) A separate critic doubles-to-quadruples what the shared head explains on long maps. (3) **The return is mostly shaped score, not the result:** in won games the earlier rewards sum to +0.9–1.1 and the final reward is only +0.26 (short) / +0.49 (long), since the score potential is taken back; with gamma 0.999 a long game's result is ~5% of the return at the start. Critics trained on the return predict the winner worse (short mid 0.80 → ~0.58) than the policy's own head; one trained on the result predicts it best (0.43 / 0.83). Draws net about +0.12–0.15 and losses −0.47 (survival bonus). Possible next lever: reward design (less shaping, or gamma nearer 1), not tried.
- **`runs/model1-critic` (2026-11-12 22:39, the user's go-ahead): PPO with the separate critic.** league4's settings (from 1718, 96 envs, lr 1e-5, entropy 0.003, train fraction 0.5, 1718 in the pool and the references) plus `--critic critic-start-32x4.pt --critic-lr 1e-4 --lam 0.99`, critic warm-up 10 (the separate critic alone learns), driver `strat: true` (every quick reading on one shared stratified draw of 48, so readings in the run are paired with the baseline). Started with `nohup ../.venv/bin/python -u drivers/driver.py 24 "$PWD/model1-critic" >> model1-critic/driver.log 2>&1 &` from `runs/`. New code: `ppo --critic/--critic-lr` (saved as `train/critic-last.pt`, resumed with it), `driver.py` `strat` (old: `drivers/driver.before-strat.py`), `model.PolicyV2.trunk/state_value`. **Result: new best, `runs/saved/model1-critic-u00125-elo1792.pt` (1792, +74 on 1718).** Quick readings on the shared draw (baseline 1688): u25 1679, u50 1715, u75 1723, u100 1742, u125 1769; FULL 1789 ± 14, CONFIRM 1792 ± 11 over 2 seeds. Entropy rose 1.66 → 2.01 by u125 (watch it: a rise toward 2 preceded the old lr 1e-4 slide). After it: u150 1722, u175 1722 on the same draw (−47 on u125), entropy 2.04 → 2.17, so Claude stopped it at 09:05 (2026-11-13). **`runs/model1-critic2` (09:06): restart from 1792** with ent-coef 0.001 (was 0.003), critic warm-up 5, the critic as it was at u150 (`model1-critic/critic-u00150.pt`, copied as `critic-start.pt`), 1792 added to the pool; otherwise model1-critic's settings. Same launch line with `model1-critic2`. Result (paused 11:28–14:47 for the user; the baseline re-read 1749 against 1744): quick u25 1730, u50 1747, u75 1792, u100 1779, u125 1797, u150 1788, u175 1794, u200 1758 on the shared draw (start 1749); entropy 1.71 → 1.52, falling. **The lower entropy stopped the slide but not the plateau**: flat ~+40 from u75, never the +50 for a save. Claude stopped it at 19:00 and rated u125 and u175 paired with 1792 on two fresh stratified draws of 96 (`scratchpad/exp3`). **Paired result: u125 +59 [+40, +80], u175 +72 [+51, +96] on 1792** (192 scenarios; 1792 1758, u125 1816, u175 1829 there; better or level on 21 of 24 maps). The run's quick draw undersold it. Saved as **`runs/saved/model1-critic2-u00175-elo1864.pt` (the new best, 1792 + 72)**. **`runs/model1-reward` (22:51): the reward change from 1864**: `--score-reward 0.05` (was 0.25), `--speed-reward 0.25`, `--survival-reward 0.25` (were 0.5), critic warm-up 10 with model1-critic2's last critic (`critic-start.pt`), 1864 in the pool and the references; otherwise model1-critic2's settings. Quick readings (start 1797): u25 1748, u50 1767, u75 1813, u100 1820, u125 1819, u150 1844, u175 1817, u200 1830, u225 1824; entropy 1.42–1.65, no drift. Flat from u75; Claude stopped it at 04:47 (2026-11-14) and rated u150 and u225 paired with 1864 on two fresh stratified draws (`scratchpad/exp4`). **Paired: u150 +19 [+0, +37], u225 +32 [+9, +57] on 1864** (191 scenarios; 1864 1826, u150 1845, u225 1858 there). Saved **`runs/saved/model1-reward-u00225-elo1896.pt` (the new best, 1864 + 32)**, added to the run's references and pool, and the run resumed at 08:30. Note: against the scripted AIs the top checkpoints now score 0.9+ on most maps, so the legacy rating is near its ceiling; the quick reading's +50 save mark is rarely reached, and paired checks against the last best are how these gains were found. **Quick readings with references (2026-11-14 09:57, the user's request):** `driver.json` `quick: {"sample": 48, "refs": K}` adds the K highest-rated references (other than the checkpoint rated) to every quick reading, on the same shared scenarios, fixed at their ratings (old driver: `drivers/driver.before-quickrefs.py`). model1-reward restarted with `refs: 3` (1896, 1864, 1792; its baseline 1864 plays 1896, 1792, 1718). Readings from 09:57 on are not comparable with the earlier scripted-only ones; the baseline is re-read the same way. **Benchmark bug fixed (2026-11-14 13:40):** `benchmark.play_policy_item` reused the name `side` (the `--policy-side` argument) as its mirror loop variable, so after each opponent `side` was left at 1 and every second opponent was played on side 1 only (the alternating ones: attila:medium, ave:easy, ave:hard, turtle:medium, and every second reference). With `--policy-side` set (Hannibal's side models) every second opponent played the wrong side, and the driver dropped those games. Since d9c3a25 (2026-10-29): every checkpoint rating since then (model 1 and model 2) used about 70% of its intended games, with a side-1 lean. Scripted-only games (`play_item`) were not affected. model1-reward restarted at 13:40 so its baseline plays its missing games; u300 and earlier readings lack them. **Next (the user's go-ahead, 2026-11-13): reward redesign after model1-critic2.** Once model1-critic2 settles (or slides again), try making the result dominate the return: today a win's earlier shaped rewards sum to about +1 against +0.26 (short) / +0.49 (long) for the win itself, a draw nets about +0.13 and a loss about −0.47. Start from the best checkpoint with the separate critic; the critic must relearn the new returns (warm-up, or refit it in value_lab on re-dumped games first).

## Model 2, 2026-11-09: past 2000 until a plateau (the user's call)

The user asked to keep training the three set-piece models that reached 2000 and stop each one when it plateaus instead. Each run's `driver.json` now has `target: null` and `patience: 6` (stop after 6 ratings = 150 updates without a save or a new best reading); the old files are `driver.before-plateau.json`. `runs/drivers/model2_plateau.sh 24` runs them in turn, each for at most 24 h: `m2x-X2_fine` (Agincourt, from u375), `m2x-HS_league` (Hastings, from u175), `m2-hannibal-camp-fine` (Hannibal camp, side 2, from u225). Log: `runs/drivers/model2_plateau.log`. The Hannibal elephants (1380) stay on hold. Stopping: kill the chain first (`pgrep -f '^bash drivers/model2_plateau\.sh'`), then the driver and its child as in "Rules".
- **Agincourt: plateaued, stopped 22:36.** u400 1946, u425 1948, u450 1932, u475 1953, u500 1982, u525 1964, u550 1949, u575 1964, u600 1929, u625 1956, u650 1937 (±26 each). Nothing saved; best stays `model2-agincourt-X2_fine-u00375-elo2015`. (The driver's "best" starts from the session baseline, 1794, not the bar.)
- **Hastings: plateaued, stopped 2026-11-10 19:26 at u1025.** Saved 2108 (u425), 2165 (u525), 2224 (u775), **2317 (u875, `model2-hastings-league-u00875-elo2317`)**. Peak reading 2324 (u875), then 2302, 2289, 2249, 2176, 2165, 2180: a slide after the peak, with training draws up to 13–17% (were ~5%) and self-play ~85–93% of training games. Near misses (confirmed but under the +50 mark): u325 2075, u350 2073, u650 2204, u800 2269.
- **Hannibal camp: plateaued, stopped 2026-11-10 20:26 at u400.** saved 2125 ± 99 (u250, `model2-hannibal-camp-fine-u00250-elo2125`); then 2033, 1986, 2052, 1972, 1986, 2097 (±95–130). The rating is near its ceiling: side 2 only, scripted AIs only, u250 won 628 of 640 games (u225: 619), so differences under ~100 mean nothing.
- **To do (the user, 2026-11-10): push the Agincourt model further later.** What is known: the map is balanced (scripted AIs: seat 1 scores 53%; Hastings by contrast 74% for the Normans, which cancels in mirrored ratings anyway). The 2015 checkpoint scores 95% / 97% (seat 1 cavalry / seat 2 longbows) against the scripted AIs, but against the reference checkpoints only **51% as the cavalry side** against 81% as the longbow side: its weak spot is the cavalry army against strong play. Above ~2000 the rating comes mostly from games against the references (fixed at their saved ratings), since the scripted AIs are near-saturated. Untested ideas: weight training toward seat 1 (cavalry), or toward self-play / the references when the model is on seat 1; the Hastings recipe (`m2x-HS_league`: league with saved checkpoints in the pool, `sampling`, `power` 2), which kept climbing to 2317 while Agincourt's `m2x-X2_fine` (no `--pool-add`, no `sampling`) stalled at ~1950–1980.
- **`runs/m2x-AG_league` (2026-11-10 22:24, the user's go-ahead): Agincourt with the Hastings recipe.** From a copy of the 2015 checkpoint (`start-ag2015.pt`), `m2x-X2_fine`'s PPO settings plus `--pool-add` of the saved 1892, 1953 and 2015 checkpoints, driver `sampling` and `power` 2 (as `m2x-HS_league`), references as `m2x-X2_fine`, no target, patience 6. Started by hand (not the chain): `nohup ../.venv/bin/python -u drivers/driver.py 24 "$PWD/m2x-AG_league" >> m2x-AG_league/driver.log 2>&1 &` from `runs/`.
  League readings (±27): start 1978 (fresh seeds; saved as 2015), u25 1995, u50 1999, u75 1974, u100 1985, u125 1980, u150 1989, u175 1976. Per seat against the reference checkpoints: longbow side 0.80 → 0.88, **cavalry side stuck at 0.45–0.49**; against the scripted AIs 0.94–0.98 on both.
- **`runs/m2x-AG_cav` (my call, queued 2026-11-10 23:30): cavalry-only phase.** `runs/drivers/agincourt_cav_next.sh` waits for the `m2x-AG_league` driver to exit, copies its `train/policy-00200.pt` to `start-agl-u200.pt` and runs the league settings with **`--agent-side 1`** (the learner always leads the cavalry; self-play and pool opponents take the longbows), patience 4. Rated on both seats as usual: watch the longbow side for forgetting.
  League stopped by hand 2026-11-10 23:39 after u200 (2007): flat 1974–2007 for 200 updates, nothing saved.
  **Cavalry phase result (stopped 2026-11-11 00:06 after u50):** baseline 1989, u25 1997, u50 1937. Against the references the longbow side fell 0.82 → 0.65 (scripted AIs 0.95 → 0.89) while the cavalry side stayed ~0.50: training one seat alone makes the model forget the other. **Finding:** in the cavalry phase's self-play (the model on cavalry against its own copy on longbows) the cavalry won only 37–43%: at equal, high skill Agincourt favours the longbows, though the scripted AIs (53% seat 1) are too weak to show it. That is why the model scores ~0.5 as cavalry and ~0.8 as longbows against its own references, and likely why Agincourt plateaus at ~2000 with these methods. Nothing saved; best stays 2015. GPU left idle.

Fixed on the way: `benchmark.scenario()` called itself for any non-`legacy:` name (from the model 1 work), so every set-piece rating crashed.

## Model 1, 2026-11-02: longer games on four maps, quick readings (the user's call)

The user chose option (b) below and asked for a cheaper benchmark between saves:
- **Round limit 250** (was 150) on Corner Kingdoms, Bridges Large, Archipelago Large and Desertstrife (the maps whose games reached the limit most: 22–47% of the model's rating games). Env `map_max_rounds` (one limit per `maps` entry, 0 = `max_rounds`; a time limit is decided at that round too), ppo `--map-max-rounds`, test `each_map_can_have_its_own_round_limit`. Benchmark: `benchmark.LONG_MAPS`; those maps' legacy scenario names end `/r250`, so cached 150-round games never mix in, and `benchmark.current(g)` drops the old ones from every rating in the driver. Reward paces unchanged.
- **Scripted AIs re-rated** on those maps' scenarios of `legacy:384:1` (`runs/benchmark/legacy_rate_long.sh`, CPU, ~1 h, `legacy_rate_long.log`); the file before is `legacy_games.before-r250.jsonl`.
- **Quick readings** (driver.json `"quick": {"sample": 48}`): the baseline and every 25-update reading play one seed of 48 freshly drawn scenarios against the nine scripted AIs only (no reference checkpoints). Only a quick reading at the save mark (bar + 50) earns the full rating (96 scenarios with the references, line `FULL update`) and its confirmation, and only those decide a save. Patience counts quick readings. The old driver is `runs/drivers/driver.before-quick.py`.
- The references (1405, 1486, 1600) keep their ratings from the 150-round benchmark: slightly off scale on the long maps.
- Started by `runs/drivers/model1_r250_start.sh` (waits for the scripted re-rating, then resumes the league from update 150).
- **Result: collapsed; stopped 2026-11-02 15:47.** Quick readings: start 1612, u150 1625, u175 1588, u200 1566, u225 1596, u250 1551, u275 1498 (±21 each). Quick readings took 14–35 min (full ones 1.5–2 h). Entropy fell 1.43 → 0.91; training win rate 73% → 49% while the sampler (power 2) put ~60% of the weight on Ave Hard and Attila Hard; the 250-round games left ~1.4 finished games per update. Nothing saved; best checkpoints unchanged. Proposed next (not yet agreed): restart from `model1-fine-u00050-elo1600` with more games per update (48 envs or longer updates) and `power` 1.
- **`runs/model1-league2`** (user's go-ahead): from `model1-fine-u00050-elo1600`, 48 envs, `power` 1, otherwise as above. Started 16:06, stopped 18:20 at update 100 (u100 never rated): quick readings start 1611, u25 1555, u50 1547, u75 1513. Entropy held (1.50 → 1.43; 1.15 at u100), ~5 finished games per update, losses spread over every opponent and map type from the first 25 updates. Suspected: lr 3e-5 too high from this checkpoint; also possible, the round feature (round / limit) on the long maps changed under the network. Proposed next (asked, not answered): same from 1600 at lr 1e-5.
- **`runs/model1-league3` (2026-11-02 19:51, running): the fix.** From `model1-fine-u00050-elo1600`, 96 envs, `--train-fraction 0.5`, lr 1e-5, `--critic-warmup 25`, `power` 1. Quick readings: start 1612, u25 1583 (policy unchanged), u50 1597, u75 1646, u100 1676 (full 1645 ± 12, no save), u125 1683 (full 1697 ± 13, confirmed **1718 ± 10**: saved `runs/saved/model1-league3-u00125-elo1718.pt`, 2026-11-03 04:59; bar now 1718). KL per update ~0.001–0.003 (was ~0.008 at lr 3e-5), entropy 1.55–1.74. A full rating plus confirmation took ~4 h of the GPU (games against the reference checkpoints dominate).
  Then: u150 1681, u175 1712, u200 1685, u225 1671, **u250 1531**; entropy slid 1.75 (u150) → 1.03 (u250) → 0.93 (u275), training win rate 82% → 59%. Stopped 2026-11-03 09:12 at update ~275. Then restarted (user's go-ahead; the user also said not to wait for approval before pivoting during training):
- **`runs/model1-league4`** (2026-11-03 09:39): from `runs/saved/model1-league3-u00125-elo1718.pt`, `--ent-coef` 0.003, `--critic-warmup` 10, the 1718 checkpoint added to `--pool-add` and to the references (bar 1718); otherwise as league3.
  Quick readings: start 1710, u25 1687, u50 1688, u75 1672, u100 1648; entropy held 1.55–1.67 throughout (the higher bonus stopped the narrowing) but the rating drifted down slowly. Stopped 12:45 at u~100.
- **`runs/model1-league5`** (2026-11-03 12:45, my call): as league4 with `--train-fraction 1.0` (learn from all ~12k decisions per update: less gradient noise, ~1.5× time per update). No anchor (LEARNINGS: an anchor held model 2 back).
  Quick readings: start 1717, u25 1694, u50 1663; entropy rose 1.69 → 1.85; ~50 s per update. Training games after u25: 76–96% won against every scripted AI, 52% in self-play (only 9% of finished games). Stopped 14:47.
- **`runs/model1-league6`** (2026-11-03 14:47, my call): as league5 but training opponents only `self,ai:attila:medium,ai:attila:hard,ai:ave:hard,ai:turtle:hard` (ratings still against all nine) and `--ent-coef` 0.002. Reason: from 1718, games the model wins 80–95% of teach little; self-play and the Hard AIs carry the signal.
  Quick readings: start 1717, u25 1689, u50 1666. Stopped 16:40.
- **Diagnosis across league4–6** (all from the 1718 checkpoint, games against the scripted AIs): on the four long maps the start won 85% / drew 4% / lost 12%; checkpoints from u50 on won 65% / **drew 22%** / lost 13%. Other maps barely moved (0.843 → 0.829). Training turns long-map wins into round-limit draws. Likely cause: `--gamma 0.999` over ~2,500 decisions per long game discounts the final result to ~8% at the start, while the score reward (taken back only at the end, equally discounted) is collected along the way, so holding a score lead counts about as much as winning.
- **`runs/model1-league7`** (2026-11-03 16:41, my call): league4's settings (all nine opponents, `--train-fraction 0.5`, `--ent-coef` 0.003, lr 1e-5) with **`--gamma 0.9997`** (horizon ~3,300 decisions) and `--critic-warmup` 25 (new gamma, new value scale).
  Result: u25 (policy unchanged) 1714, long-map draws 4%; **u50 1645, long-map draws 28%**, other maps 0.86 → 0.81. Gamma was not the cause. Stopped 18:13.
- **`runs/model1-league8`** (2026-11-03 18:13, my call): league4's settings (gamma back to 0.999) with **`--draw-reward -0.5`** (a draw now costs as much as the latest loss; it was 0 against −1…−0.5 for losses, so stalling to the limit was the safe choice) and `--critic-warmup` 25 (the value scale changes).
  Result: u25 (unchanged) 1692, **u50 1659, long-map draws 29%, losses 18%**. The draw penalty did not stop it either. Stopped 19:45.
- **Root cause (2026-11-03 19:45):** every rating draw was a conquest game at round 250, but no training game on a long map ever reached 250 rounds or drew (league8: mean 56 rounds, longest 122; league3: longest 250, no draws). The driver restarts the PPO process every `eval_every` updates and `ppo.py` starts from `env.reset()`, so games still in progress are dropped; with 128 decisions per environment per update a 25-update segment gives a game at most ~3,200 decisions, while a long-map game takes ~2,500–5,000. Training never sees how long games end, so long-map play drifts unchecked (the value of late positions is only ever bootstrapped).
- **`runs/model1-league9`** (2026-11-03 19:46, my call): league4's settings (draw reward 0, gamma 0.999) with **`--envs 48 --steps 256`** (same 12,288 decisions per update) and driver **`eval_every` 50** (`window` 50): ~12,800 decisions per game per segment, 4× more. Proper fix still to do: carry games across PPO restarts, or run PPO as one process with ratings in between.
  Result: long-map training games now reach 250 rounds (11 of 56 ≥ 200, 5 draws), but **u50 1633**, long-map draws 27%, other maps 0.85 → 0.80. Stopped 20:48. Re-reading league3's checkpoints: their long-map draw share swung 0–23% while climbing, so the draws are noisy and not the main cause; the drop from 1718 is broad. Conclusion: this PPO recipe plateaus at ~1700 (league3 u125–u225 quick 1670–1712); restarts from 1718 lose ~50–80 within 50 updates whatever the setting.
- **`runs/model1-league10`** (2026-11-03 20:49, my call): league9 with lr **5e-6**, the last cheap lever. Bigger options were put to the user.
- **Games carried over PPO restarts (2026-11-03 21:40, user's go-ahead), in use from the next PPO start.** `Env` records each episode's seed, map entry and actions; `Env::snapshot`/`replay` (as the game's own saves replay their action log; the entry is pinned so new map weights do not change the game; a hash of the whole `GameState` checks the replay), `VecEnv::snapshot`/`restore`, Python `VecEnv`/`MultiEnv` `snapshot()`/`restore()`. `ppo.py` saves the games under way in `last.pt` (`games`) and `--resume` continues them in environments with the same opponent, keeping learner seat and pool opponent (`--fresh-games` to start over). Also fixed: every restart used the same environment seed and Python RNG, so each segment began with the same games; seeds now include the resumed update. Test `an_episode_replays_from_its_snapshot` (scripted and self-play, random options, long-map limit, map weights changed); Python round trip: 12 of 12 games restored in 0.3 s, observations identical.
- **league10 result** (stopped 2026-11-04 01:50, GPU left idle): quick readings start 1713, u50 1689, u100 1662, u150 1693, u200 1673, **u250 1606**. Games carried over from u100 on (resumed 38, 36, 34, 30 of 48; no replay failed). Long maps recovered (0.73 → 0.85 by u200, draws 25% → 1–15%) but the other maps eased 0.85 → 0.81 and then fell (u250 0.76) as entropy dropped 1.85 → 1.38. **Conclusion: with this network, PPO from 1718 holds at best ~1680 and then slides; the cheap settings are exhausted.** Options put to the user: (1) a larger network distilled from the 1718 model, then fine-tuned with lr 5e-6 and carried-over games; (2) park model 1 at 1718 and move to model 3 or the Hannibal elephants. Waiting for their pick.
- **`runs/model1-ck` (2026-11-04, user's request): Corner Kingdoms only.** From a copy of the 1718 checkpoint (`runs/model1-ck/start-elo1718.pt`), league10's settings with `--maps corner_kingdoms` (round limit 250). Rated on Corner Kingdoms draws only (driver `maps`; `legacy:N:SEED:MAP+MAP` in benchmark), scripted AIs fixed from their Corner Kingdoms games (Attila Hard 1493 … Turtle Easy 1306). Quick readings: start 1566, u50 1569, u100 1546; training draws 16% → 28%, entropy ~2.0. Stopped 2026-11-04 ~12:40 by the user before u150. One map alone did not lift the model on that map within 100 updates.
- **`runs/model1-nofog` (2026-11-09 01:06, user's request): full games, fog of war and blackmap always off.** From the 1718 checkpoint, league3's settings (96 envs, lr 1e-5, entropy 0.001, train fraction 0.5, critic warm-up 25, power 1, eval every 25) with `--fog off --blackmap off`, 1718 added to the pool and the references; games carried over PPO restarts (the default now). New: driver key `fog` ("nofog"): rating draws are `legacy:N:SEED[:MAPS]:nofog` (`benchmark.legacy_random(..., fog=)`, `parse_draw`), and the scripted AIs' fixed ratings come from their no-fog games only (Attila Medium 1529, Attila Hard 1523, Ave Hard 1500, Ave Medium 1490, Turtle Hard 1437, Turtle Medium 1415, Attila Easy 1363, Ave Easy 1328, Turtle Easy 1275). The references keep their mixed-fog ratings. Three orphaned `aokrl.serve` game sidecars (from 2026-11-07, holding GPU contexts) were stopped before it started.
  The no-fog quick baseline of 1718 is **1764–1768**, so that reference's rating in `references.json` was set to 1768 (bar 1768). Quick readings: u25 1715, **u50 1754**, u75 1694, u100 1679, u125 1636, u150 1610, u175 1543 (patience stop 06:33); entropy 1.64 → 1.21, game length 48 → 69 rounds. The same slide as every run from 1718.
- **`runs/model1-nofog2`** (2026-11-08 09:45, my call): from 1718, league10's gentler settings (lr 5e-6, entropy 0.003, 48 envs × 256 steps, critic warm-up 10) plus **`--anchor-coef 0.1 --anchor-decay 1.0`** (KL to the 1718 policy; never tried on model 1, and every run from 1718 slid), fog and blackmap off, readings every 25. `bench.jsonl` copied from model1-nofog so the baseline reuses its games.
- **Speed (2026-11-02 evening).** Measured at model 1's settings (scratchpad benchmarks): learning is ~80% of the cost of a game (0.70 ms per decision per epoch at minibatch 256, 3 epochs; minibatch 512 needs 12 GB, 1024 runs out of memory; padding boards to repeat shapes, `cudnn.benchmark` and channels_last gave nothing), network inference 0.41 ms per decision (linear in batch size from 48), game step 0.26 ms per decision. Changes: `MultiEnv` steps its parts (one per opponent) on threads at once (game step 2× faster); ppo `--train-fraction F` learns from a random share F of each update's decisions (advantages over all of them). Timed: 96 envs at F 0.5 = 22.5 s per update (12.2k decisions played, 6.1k learned) against ~17.5 s for 48 envs at F 1, so twice the games per update for +30% time. `aokrl/lr_bandit.py` (`--lr-arms`, LRRL, arXiv:2410.12598) is in ppo but unused: a simulation at our effect sizes showed it cannot tell the rates apart from ~25 game results per round.

## Model 1: where it stands (2026-10-31 15:00, stopped at the user's request)

Nothing is running; the GPU is free. Training was stopped during league update 125 → 150 (`runs/model1-league/train/last.pt` is update 150, trained but never rated).

### Progress (legacy Elo, Ave Hard fixed at 1500; target 2000)

| Phase (run) | Settings | Readings (25-update steps) | Best confirmed / saved |
|---|---|---|---|
| Behaviour clone (`runs/model1/bc.pt`) | 829k decisions, 8 epochs, held-out expert match 50.6% | 1139 | — |
| Fast phase (`runs/model1`) | lr 1e-4, entropy 0.003, adaptive sampler | 1198, 1409, 1308 | `model1-u00050-elo1405` |
| Fine-tune (`runs/model1-fine`) | from 1405; lr 3e-5, entropy 0.001 | 1488, 1607, 1590, 1572 | `model1-fine-u00025-elo1486`, **`model1-fine-u00050-elo1600`** |
| League (`runs/model1-league`) | from 1600; lr 3e-5, entropy 0.001, `sampling`, `power` 2, the three saved checkpoints in the pool (`--pool-add`) | baseline 1576, then 1609, 1623, 1628, 1618, **1637** (u125) | none (save mark 1650); u125 copied by hand to `runs/saved/model1-league-u00125-elo1637-unconfirmed.pt` |

Scripted AIs on this suite: Attila Hard 1515, Ave Hard 1500, Attila Medium 1486, Ave Medium 1462, Turtle Hard 1397, Turtle Medium 1356, Attila Easy 1317, Ave Easy 1296, Turtle Easy 1222. So the model is ~120 above the best scripted AI and ~360 short of 2000.

### To resume

From `runs/`: `nohup ../.venv/bin/python -u drivers/driver.py 30 "$PWD/model1-league" >> model1-league/driver.log 2>&1 &` resumes the league from `train/last.pt` (update 150), after re-rating its start (cached games make that quicker; budget ~1–3 h for a baseline, since ratings with reference checkpoints are slow). Stop as in "Rules you must follow". Progress: `grep -E '^[0-9]{2}:[0-9]{2} (BASELINE|ELO|CONFIRM|SAVED|WEIGHTS)' runs/model1-league/driver.log | tail`.

### Open decision for the user (asked 2026-10-31 12:06, not answered)

The league climbs slowly (+60 in 125 updates). Rating games of the recent checkpoints against the scripted AIs (30.7k games, score 0.73) show the weakness is the long maps, not the settings:
- Victory, age, fog and every option score 0.69–0.77 (options within ±0.02 of off).
- Worst maps: Corner Kingdoms 0.48, Bridge 0.52, Bridges Large 0.58 (others ≥ 0.67). They are 13% of games but 29% of the points lost to the Easy AIs; the model still loses 16–18% to Easy AIs overall.
- Draws at the 150-round limit: a quarter of Corner Kingdoms and a fifth of Archipelago Large games against Easy AIs. Bridge is outright losses (choke points), not draws.
- Moving first 0.77, second 0.68.

Options offered: (a) keep the league running to its patience stop; (b) raise the round limit on the largest maps (e.g. 250 for Corner Kingdoms, Archipelago Large, Bridges Large, Desertstrife), which changes the benchmark and needs those scripted ratings redone (CPU); (c) more games per update (more envs or a bigger update): each update now finishes only ~2 games, so the sampler and value function see little of the long maps.

### Design (decided with the user, 2026-10-30)

- **Full games only, 1v1**, on the 24 `is_legacy` maps other than the set pieces (`benchmark.legacy_maps()`); **no battle maps** (battles are model 2's). Multiplayer (3–4 players) discussed: later, as a fine-tune after 1v1 reaches 2000, with its own measure (Elo is two-player).
- **Every setting, sampled:** 4 ages × fog on/off × conquest/wonder/time limit × heroes, civilization specials and the five match options (garrison, building attacks, TC walls, wrap, Joan's conversion) on/off: 73,728 combinations, so the env draws them per episode. Random events always on, bonus units off, random civilizations, 150 rounds.
- **Rating on random samples (the user insists, against overfitting):** each rating draws its own 96 scenarios uniformly from the grid; never a fixed set.

### Code (all uncommitted)

- `aok-rl/src/env.rs`: `random_options` (comma list of `heroes,specials,garrison,fire,walls,wrap,convert`, each drawn on/off per episode; drawn only when listed, so fixed settings replay as before) and `option_globals`.
- `aok-rl/src/encode.rs`: `OPTION_GLOBALS` = 7 globals (the options above), after the mode globals, when `Extras::option_globals`; `globals_len` now takes `Extras`. Off by default: older checkpoints see exactly what they did.
- `aok-rl/src/python.rs`, `aok-gdext/src/rl.rs` (`RlSeatSpec.option_globals`, default false), `frontend.rs` test and `examples/rl_match.rs`: the new field.
- Python: `model.EXTRAS` has `option_globals` (`fit_to_spec` widens with zero weights); `ppo.py` `--option-globals`, `--random-options`; `collect.py` the same; `bc.py` detects option globals from the shards; `evaluate.py` passes it through.
- `aokrl/benchmark.py`: `legacy_maps()`, `OPTIONS`, `VICTORIES`, `legacy_scenario(name)` (names `legacy:MAP@AGE/fog|nofog/VICTORY/OPT+OPT|none` parse back), `legacy_random(n, seed)`, `scenario(name)` (any legacy name is valid), `--scenarios legacy:N:SEED`; `config()` passes victory, heroes, specials and options; `scenarios()` is cached.
- `runs/drivers/driver.py`: suite `legacy` with `sample` (default 96): each `bench` call draws its own sample, seeded by crc32 of the checkpoint name and first seed (restarts reuse cached games); a confirmation adds a second draw; the scripted AIs' fixed ratings come from all their legacy games.
- Checks run: cargo build, clippy (clean), `cargo test -p aok-rl` (21 pass), `tests/test_smoke.py`. `cargo fmt --check` flags code that was already there before these sessions (`env.rs`, `action.rs`, `tests/env.rs`, `aok-engine/tests/endgame.rs`), not the new code.

### Data and files

- Scripted ratings: `runs/benchmark/legacy_games.jsonl` (55,296 games on `legacy:384:1`, all 36 pairs, 1 seed; `legacy_rate.sh`, `legacy_rate.log`), `legacy_ratings.json`. Draws 3%; 90% of decisive games end by round 51 (Mongol Steppes) to 150 (Corner Kingdoms); age barely matters (92–103).
- Reward paces per map (`--map-reward-rounds`, in `legacy_maps()` order, from those games): arabia 68, archipelago 110, archipelago_large 140, archipelago_small 98, asia_major 67, black_forest 121, bridge 121, bridges 130, bridges_large 141, brittania 70, castles 62, corner_kingdoms 150, crossroads 68, desertstrife 122, germania 61, high_pass 103, moats 96, mongol_steppes 51, nippon 68, oasis 97, ring 122, riverlands 92, scar 72, twin_peaks 95.
- Demos: `runs/model1/demos` (44 shards; Attila Hard, Ave Hard, Attila Medium self-play, 200 games each, seeds 11–13; `runs/model1/collect.sh`). BC: `runs/model1/bc.pt` (= epoch 8), `bc-e4…e8.pt`, `bc.log`.
- Runs: `runs/model1`, `runs/model1-fine`, `runs/model1-league`, each with `driver.json`, `train_args.json`, `references.json`, `driver.log`, `train.log`, `bench.jsonl`, `train/`.
- Saved: `runs/saved/model1-u00050-elo1405.pt`, `model1-fine-u00025-elo1486.pt`, `model1-fine-u00050-elo1600.pt`, `model1-league-u00125-elo1637-unconfirmed.pt` (rows in `runs/saved/README.md` for the first three).
- For the game's RL seat, model 1 entries in `Assets/rl_models/models.json` need `option_globals: true`. None added yet.

### Costs on this suite

- PPO: about 1 minute per update (24 envs, ~3,000 decisions, ~2 finished games).
- A rating (96 scenarios, 1 seed, 4 mirrored games each): 18–80 minutes, longer with each reference checkpoint, since network-against-network games are slow and the GPU becomes the limit. A confirmation adds a second draw, and a baseline uses 2 seeds (1–3 h). Capping the reference opponents at the best two would bound this; offered to the user, not done.
- A fresh draw re-rates a checkpoint 20–25 points off its saved rating (1405 → 1385, 1600 → 1576): scenario variance on top of the ±14.

### Lessons (also in LEARNINGS.md "Model 1")

- The recipe held: lr 1e-4 climbed fast then slid within 25 updates (entropy and fewer attacks); lr 3e-5 from the best checkpoint added ~200; the league is slower here than on Hastings.
- Settings the network was told about (option globals) cost nothing: no setting is a weakness.
- Long maps are the bottleneck: draws at the round limit and losses even to Easy AIs.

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

- **Model 1:** see "Model 1: where it stands" at the top.
- **Model 3:** the holdout's scripted ratings in `runs/benchmark/games.jsonl` predate resting; re-rate them (`python -m aokrl.benchmark play --out ../../runs/benchmark/games.jsonl --seeds 12 --holdout-only`, after moving the old holdout games aside) before using that suite.

## Uncommitted work

Only model 1's work (2026-10-30/31) is uncommitted; everything earlier is in the last commit, a492486. Modified: `aok-rl/src/{env,encode,python}.rs`, `aok-gdext/src/{rl,frontend}.rs`, `aok-gdext/examples/rl_match.rs`, `aok-rl/python/aokrl/{benchmark,ppo,collect,bc,evaluate,model}.py`, `aok-rl/HANDOFF.md`, `aok-rl/LEARNINGS.md` (details under "Model 1: Code"). `runs/drivers/driver.py` (suite `legacy`) is in the untracked `runs/`. `aok-rl/tests/tmp_fairness.rs` is untracked and not from these sessions. Ask the user before committing.

## Other notes

- The reverse-engineering workspace (decompiled ROM, Ghidra project) is in the user's Trash: `~/.local/share/Trash/files/Decomp`. The user may want it restored.
- Godot 4.7.2 for screenshots: `"../../Godot_v4.7.2-stable_linux.x86_64" --path "<repo>" -- --autoplay --map=NAME --age=Castle --reveal --overview --shot=FILE.png` (after `cargo build -p aok-gdext`). This session cannot attach files; give the user the absolute path.
