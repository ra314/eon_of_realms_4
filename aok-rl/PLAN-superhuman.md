# Plan: a superhuman Eon of Realms model (2026-11-23)

The goal: an RL model that beats strong humans at Eon of Realms. It does not have to be today's network. This plan follows the three-model work in `HANDOFF.md` (model 1 done at 2002, model 2 at Agincourt 2026 / Hastings 2265 / Hannibal camp 2125 on the joint scale) and uses lessons from other strategy-game RL, listed at the end.

**Status: not started.** Nothing below has been run yet. Each phase has an exit test; record results under it as they come in.

## Where we stand

| Fact | Number | Source |
|---|---|---|
| Policy size | 1.03M params (64 channels × 8 residual blocks, global pooling in blocks 2 and 5; conv trunk is 60% of it) | `runs/saved/model1-lowlr2-u00075-elo2002.pt` |
| Separate critic | 0.44M params (32 × 4) | `runs/model1-gamma/train/critic-last.pt` |
| Throughput | ~540 decisions/s (12.2k per 22.5 s update at 96 envs), ~47M/day; learning is ~80% of the cost | `HANDOFF.md`, speed notes 2026-11-02 |
| Critic quality | explains 2–4% of mid-game outcomes on long maps (before the separate critic) | `HANDOFF.md`, model 1 diagnostics |
| What gained Elo | separate critic, gamma 0.9999, less score shaping, low lr league | `HANDOFF.md` |
| Engine support | `env.snapshot()` / `restore()` exist (`aok-rl/src/env.rs`, `vec_env.rs`, `python.rs`) | code |

For comparison, the Polytopia self-play champion (0.52M params) trained on 7.7B samples at ~120k samples/s: roughly 200× our data rate.

The three problems:

1. **Weak learning signal.** The critic knows little about long games, so the advantages are mostly noise and short-term shaping.
2. **Little data.** Per-decision cost is dominated by the conv trunk's learning pass on ROCm (MIOpen im2col fallback).
3. **No search, no human measure.** Strong game AIs search at play time, and our Elo is measured only against scripted AIs (Ave Hard = 1500).

## Phase 0: define "superhuman" (1–2 days, alongside Phase 1)

### First step: three observed games (agreed 2026-11-23)

The user has already beaten the in-game model once (Arabia) and expects to win, so no counted test yet: counting games starts once the model is competitive. Instead, the user plays **3 games** against the strongest shipped model 1 checkpoint, and Claude reviews them and writes its own conclusions.

1. **Settings:** 1v1 full games on legacy maps (model 1's domain). Suggested: one short map (Arabia or Germania), one mid-size and one long map (e.g. Corner Kingdoms), so the review covers the short-map and long-map behaviour the diagnostics flagged. Note the age, victory, fog and other options of each.
2. **Files:** each match autosaves its whole action log every turn to `user://autosaves/<map>_<date-time>.aok` (`frontend/session.gd`), with a `.claude.json` beside it. That folder is outside the repository, so the user copies the three `.aok` files (and their `.claude.json`) into `aok-rl/human-games/`. Claude does not read outside the repository.
3. **The user's notes (optional, short):** per game, how it was won and anything the model did that looked wrong.
4. **Claude's review tool (to build):** a replay summariser that decodes the `.aok` (`aok_engine::serial::decode` of the `ActionLog`), replays it and writes, per round and per side: units by kind, buildings, food / gold / income, score categories, techs and age, battles (attacker, defender, result, preview vs outcome), and the RL seat's own value estimate (win probability) and top action probabilities at its decisions. Plus a few screenshots of key rounds through the game's Watch Replay (Godot binary, see memory).
5. **Write-up:** `aok-rl/human-games/REVIEW.md`: per game, when the result was decided and why; the model's mistakes, grouped (economy, army composition, attacks it took or refused, defence, finishing a won game, fog / scouting); where its value estimate was wrong (it thought it was winning while losing, or the reverse). Then **which phases and items they point to**, re-ranking Phase 1 if needed (for example, undefended rushes → mid-game starts from rush positions; can't finish → reward; wrong value → critic).

Exit: `REVIEW.md` written, and Phase 1's order confirmed or changed from it.

Progress: game 1 (Germania, 2026-11-23) reviewed in `aok-rl/human-games/REVIEW.md`: the user won easily. The model fed villagers to a militia camped by its Town Center, opened weakly, and hid its last unit (survival bonus). The replay tool is `aok-rl/examples/replay_dump.rs`. The user judged economy the main cause and called one game sufficient (2026-11-23): Phase 0 is closed; counted human games resume once the model is competitive.

### Economy measurement (2026-11-24)

`python -m aokrl.economy` (the env's per-round trace, `Outcome.trace`): Dark Age conquest, fog off, all 24 model 1 maps, 96 games each, means at the start of each day. Raw: `runs/economy/`.

| Income at day | 5 | 10 | 15 | 20 | Villagers at day 10 / 20 |
|---|---|---|---|---|---|
| The user (Germania, game 1) | 350 | 1,250 | 1,850 | 2,100 | 4 / 4 |
| Model 2002 vs Ave Hard | 258 | 771 | 1,533 | 2,530 | 5.0 / 9.4 |
| Model 2002 vs Attila Hard, Turtle Hard | ~240 | ~730 | ~1,480 | ~2,500 | ~4.9 / ~9.2 |
| Ave Hard vs Ave Hard (scripted) | 141 | 289 | 456 | 687 | 2.1 / 2.3 |
| The scripted AIs as the model's opponents | ~120 | ~240 | ~330–490 | ~430–650 | 1.8 / 1.7 |

Findings:
- **The scripted AIs barely build an economy:** about 2 Villagers all game (`villagers_per_town: 2`, and the unit-cap rule `min(unit_cap / 3, 3)`), income a quarter of the model's by day 20. The model out-builds every scripted opponent 3–5×, so nothing in training ever punished its slow start: it wins 85–93% of these games anyway.
- **The model opens slower than the user** (day 5: ~250 vs 350; day 10: ~750 vs 1,250; the user's figures corrected 2026-11-24, see below), then grows well (day 20 above the user's flat 2,100, which the user stopped growing once winning).
- A booming scripted variant (villagers_per_town 6, max_villagers 20, towns_wanted 4) reached only 3 Villagers and the same income: the scripted AI's economy is capped by its unit-cap rule and build priorities too. Making a strong economic opponent means reworking the shipped AI (`aok-engine/src/ai/strategy.rs`, `economy.rs`), a game change left for the user to decide; reverted.
- So economic pressure in training can only come from self-play and the snapshot pool today. A league exploiter (Phase 4) or a reworked scripted AI is the way to add it.

**Boomer, a fourth scripted personality (2026-11-24, the user's go-ahead).** `AiPersonality::Boomer` (`ai:boomer:hard` in the env and aok-sim, "Boomer (economic)" in the game menu): Ave's weights plus a new `strategy.expansion` block (`aok-engine/src/ai/weights.rs` `ExpansionWeights`), whose defaults are the old hard-coded values, so Attila, Turtle and Ave play exactly as before (checked: 48 aok-sim games on 3 maps identical, old and new builds) and the rating scale (Ave Hard = 1500) stands. Boomer's settings: resources up to 12 tiles from a Town Center (was 7), Villagers up to half the unit cap with at least 5 (was a third, at least 3), 6 per town and 20 in all, 4 towns, army share 35%, research only with 800 left over (was 300), eco buildings above the Barracks, town buildings only after 6 Mills / Mines / Farms, trades at a 200 gap (was 800), and **`assign_builders`**: every build task goes to the best-placed Villager at once. Before it, the Villager moved first claimed a site even when another stood next to it, and the near one walked off to a far site: in a traced Germania game the Mill next to the Town Center waited four days. Measured as above (96 games against Ave Hard, fog off):

| Income at day | 5 | 10 | 15 | 20 | Result vs Ave Hard |
|---|---|---|---|---|---|
| Ave Hard | 141 | 290 | 460 | 697 | 16 W, 22 L, 58 D |
| Boomer Hard, first settings | 171 | 523 | 928 | 1,269 | 44 W, 6 L, 46 D |
| + `assign_builders` | 212 | 602 | 1,076 | 1,587 | 63 W, 3 L, 30 D |
| + town buildings after 6 eco (shipped) | 217 | 681 | 1,146 | 1,695 | 72 W, 3 L, 21 D |
| Model 2002 vs Ave Hard (for comparison) | 258 | 771 | 1,533 | 2,530 | |

**Boomer's spending planner (2026-11-24, the user's request: "it should be able to do much better").** Compared with the user's game 1 opening, Boomer left 300–800 unspent each turn, ranked builds by fixed priorities, and its Villagers waited instead of walking to the next sites. New `expansion.planner` (Boomer only; `economy::budget`): each turn it buys the build tasks the free Villagers can reach this turn, best payback first (income per food and gold spent: Farm 0.33, Mine 0.25, Mill 0.25 plus 50 per free tile beside it for its future Farms; a Town Center by the free wheat and gold it brings into reach no own TC reaches yet, at a fifth; any other building after every income building), each by the nearest Villager that reaches it, trading the spare resource for the short one when that pays for an income building. Villagers with nothing to build head for the best untaken site, for the next turn. No research below 900 income except toward an Age Up. Villagers up to half the unit cap (at least 4, 4 per town, 12 in all); town buildings after 10 eco buildings. Attila, Turtle and Ave unchanged (the same 48-game check, identical).

| Income at day | 5 | 10 | 15 | 20 | vs Ave Hard (96) |
|---|---|---|---|---|---|
| Boomer, priorities (1e078fc) | 217 | 681 | 1,146 | 1,695 | 72 W, 3 L, 21 D |
| + planner | 281 | 881 | 1,384 | 1,900 | 83 W, 1 L, 12 D |
| + Town Centers valued by new reach (shipped) | 279 | 886 | 1,474 | 2,129 | 78 W, 0 L, 18 D |
| Model 2002 | 258 | 771 | 1,533 | 2,530 | |
| The user, game 1 | 350 | 1,250 | 1,850 | 2,100 | |

**Measurement fix (2026-11-24).** The user's figures above were first read one turn late (550 / 1,300 / 2,100 at days 5 / 10 / 15 were their incomes at the start of days 6 / 11 / 16); corrected to the start of their own turn 5 / 10 / 15 / 20: 350 / 1,250 / 1,850 / 2,100. The env trace has the same skew for the second mover (a row is taken when the round number changes, before the second mover's turn start), so every economy table before this one reads the second mover a turn late; `economy.py` now reads each player at the start of its own turn. The model's figures, measured the old way, are therefore about one turn low for half their games.

**More aggressive early economy (the user's request).** Boomer now does no research at all below 900 income (an Age Up's techs included: before, Loom on day 2), wants 5 Villagers per town (was 4), and idle Villagers head for the site with the best payback per turn of walking (was payback minus distance). Measured the new way (start of own turn, 96 games vs Ave Hard): **358 / 970 / 1,644 / 2,274** at days 5 / 10 / 15 / 20, against the user's 350 / 1,250 / 1,850 / 2,100: level with the user at day 5, ~300 behind at days 10–15, ahead at 20. Tried and dropped: the first Town Center placed for resources over nearness (weight 3 instead of 6: day 5 255, worse: the walk costs a turn); Villagers up to the whole unit cap (more Villagers, same eco buildings: from day 6 sites, not builders, bind). Why the gap at day 10: on most maps Boomer banks ~1,000 at day 5 and ~1,500 at day 10 it cannot spend, because every wheat tile its Villagers reach already has a Mill with its four Farms; Mills go only on wheat, Farms only beside Mills. On Germania its corner start has 4 wheat tiles within 12, the user's start 6. Food sits until a new Town Center reaches more wheat.

**Boomer parked (the user, 2026-11-24): an RL economy agent instead.** New env rewards: `income_reward` (each own turn, `income_reward × income / 1000`, so the return is the income summed over the match: fast early growth pays most) and `result_scale` (multiplies the win / draw / loss reward); `ppo --income-reward`, `--result-scale` (sent to the env only when set). Run `runs/econ1` (queued by `runs/drivers/econ_next.sh`, starts when the running driver exits, after `maturin develop`): from the 2002 model, Dark Age conquest on model 1's 24 maps, 40 rounds, against Attila / Ave / Turtle / Boomer Medium and Hard (no self-play), `--income-reward 0.02 --result-scale 0.5` (the result is kept at half so it still converts its economy into wins; without it, an early win would cut its income stream short), no score / speed / survival rewards, per-turn GAE gamma 0.99 λ 0.95, full-state critic (warm-up 20), lr 1e-5, ent 0.003, 150 updates. Then: measure it with `economy.py` against the model and the user, and if it out-builds them, put it in the main model's pool (Phase 4's exploiter idea, aimed at the economy).

**econ1 results (2026-11-24, 150 updates, 15:39–17:17).** `economy.py` against Ave Hard, 96 games, fog off, 40 rounds; income at the start of each side's own turn:

| | day 5 | day 10 | day 15 | day 20 | W / L / D |
|---|---|---|---|---|---|
| model 1 (2002) | 311 | 797 | 1,553 | 2,548 | 67 / 0 / 29 |
| econ1 u75 | 317 | 805 | 1,628 | 2,622 | 58 / 0 / 38 |
| econ1 u150 | 332 | 873 | 1,777 | 2,810 | 54 / 0 / 42 |
| econ1b u75 (225) | 337 | 902 | 1,779 | 2,682 | 46 / 0 / 50 |
| econ1b u150 (300) | 342 | 961 | 1,874 | 2,772 | 44 / 0 / 52 |
| econ1c u150 (450) | 329 | 908 | 1,816 | 2,644 | 32 / 0 / 64 |
| Boomer Hard | 358 | 970 | 1,644 | 2,274 | |
| the user (one game) | 350 | 1,250 | 1,850 | 2,100 | |

Still rising at u150 (+21 / +76 / +224 / +262 over the 2002 model; more Villagers, 11.1 against 9.3 at day 20), but at a cost in results: 13 more draws at the round cap. Early days are still the gap to the user (−377 at day 10). Continued as `runs/econ1b` (from u150 and its critic, warm-up 0, same settings, 150 more updates). econ1b (rows above): early income still rising (day 10 961, level with Boomer; day 15 above the user), day 20 flat, draws up to 52 / 96 (it rarely finishes a game; training win rate 0.57 → 0.41). u300 saved as `runs/saved/econ1-u00300-inc961.pt`. Continued again as `runs/econ1c` (from u300, 150 more). econ1c was worse on every day and drew 64 / 96 (training win rate down to 0.27): **u300 is the peak**. At result scale 0.5 the income sum (~0.02 × 40 turns × ~1.5k / 1000 ≈ 1.2 a game) outweighs the result, and stalling to keep collecting pays. `runs/econ2` (2026-11-24 21:10): from u300 and its critic (warm-up 5), `--result-scale 1.5`, 100 updates, to make it finish games again without losing the economy. **Stopped at u9 (the user, 2026-11-24 21:2x): economy-agent training ends here.** Best: `runs/saved/econ1-u00300-inc961.pt`.

Tried and dropped: research at 600 income with a 300 buffer (it researched Age Up techs early: day-10 income 453); counting a Mill's future Farm sites in full instead of half (no change). What still limits it: the unit cap (7 + 1 per 125 income above 600) holds every player to ~4 Villagers early, so build count per turn is bound by walking: on maps with few wheat tiles (Black Forest) the reachable sites run out and food piles up until a new Town Center opens ground. The user's edge with the same 4 Villagers is Mills placed so the next Farm cluster is always one step away.

The trade gap and the Villager floor changed nothing measurable (food runs out first: the opening is bound by money, not Villagers). Boomer is about the model's pace to day 10 and 2.4× Ave by day 20, but still below the model later and well below the user's opening. Next: put `ai:boomer:hard` in the training opponents (needs `maturin develop` once no training runs: the live Python module must not be replaced under a running PPO) and see whether the model's opening speeds up; the user also suggested an RL "economy" agent trained on an economy reward as a stronger sparring partner.

- **Human games.** The user (and any other strong players) plays fixed checkpoints on standard settings, seats swapped. Use a sequential test, not a fixed count: stop once the result is clear (see "Why human games" below). Record every game: checkpoint, map, settings, seat, result, and anything the model did badly.
- **Exploit probes.** Try to break the model on purpose: stalling, walls, relics, odd openings, rushes. A Claude seat through the eon MCP tools can also probe, playing fair from its own view.
- Keep the current benchmark (stratified, paired, joint-rated) as the fast inner loop.

### Why human games

- The scripted-AI Elo has no anchor to human skill. 2000 means "beats Ave Hard about 95% of the time", which says nothing about a person.
- Humans lose to bots in different ways than scripted AIs do: they find one exploit and repeat it. Elo against a fixed pool hides such holes; human play exposes them.
- The count is about statistics, not ceremony. Win rates over few games are noisy: 7 wins in 10 is consistent with a true rate anywhere from about 35% to 93%. A sequential rule keeps it short: if the model wins the first 6 in a row, that is already strong evidence (p ≈ 0.016 against a coin flip). Closer results need more: telling a 75% model from a 50% one reliably takes 20 to 30 games.
- Qualitative notes from even a few losses are worth more than the count: each loss shows a hole to train against (Phase 4 exploiters, scenario starts).

## Phase 1: fix the learning signal (1–2 weeks, same network)

Start from `runs/saved/model1-lowlr2-u00075-elo2002.pt` on the model 1 benchmark.

Implemented 2026-11-24 (commit 87daa33): item 1 as `ppo --critic-full` (env `critic_full`: the separate critic's input is the true state, every tile visible, every unit in it; the policy's input is unchanged), item 2 as `ppo --turn-gae`. Item 3 partly: `--survival-reward 0`. Runs:

- `runs/model1-fullcritic` (started 2026-11-24 00:01): model 1's last recipe (model1-lowlr2) from 2002 with `--critic-full`, `--survival-reward 0` (was 0.25), lr 5e-6 (was 2.5e-6), critic warm-up 10 from model1-lowlr2's critic, 2002 added to the pool and the references. Results below as they come.
  - Baseline (this run's rating of 2002): 1973 ± 24. Update 25: 2009; update 50: 1982 (± 24 each). Critic explained variance 0.8–0.99 on its own training data from the start; no extra cost per update over the last 200 updates (16.3 + 30.8 s, against model1-lowlr2's 16.6 + 33.7 s; the ~19 s of the first updates was the critic warm-up). Update 75: 1986, update 100: 1986. **Flat: stopped by hand at 08:38 (2026-11-24), nothing saved.** The full-state critic fits well but did not move the policy's rating within 100 updates; whether u100 is better paired with 2002 is not yet checked (quick readings have undersold paired gains before, HANDOFF model1-critic2).
- `runs/model1-turngae` (started 2026-11-24 08:40): from model1-fullcritic u100 (`start-fc-u100.pt`) and its critic, same settings plus `--turn-gae` with **gamma 0.997, λ 0.95 per game turn** (was 0.9999 / 0.99 per decision). Why 0.997: the env's score potential is taken back undiscounted at the end, so the horizon must stay long or the shaped score dominates the return again (the model1-gamma finding); 0.9999 over ~30 decisions a turn is ~0.997 a turn. The real change is the credit structure: no discount inside a turn, and λ 0.95 a turn against an effective ~0.74 a turn before. u100 added to the pool; references and bar unchanged (2002). Quick Elo: u25 1970 ± 24, u50 1989 ± 24 (start 1991): flat so far; value loss 0.002, explained variance 0.97, entropy rising 1.16 → 1.34. u75 1983 ± 24: **flat, stopped by hand 2026-11-24 15:38** (u76). Per-turn GAE alone does not move the 2002 model either; the critic is not the bottleneck at this level.
- `runs/model1-result` (started 2026-11-24 21:13, the user's go-ahead "Continue with phase 1"): item 3. Since model1-gamma the reward was already mostly the result (score reward 0.05 taken back at the end, speed 0.25, draw 0, loss −1), so the change is: **no score reward at all** (`--score-reward 0`, no potential: the scoreboard trap) and **a draw costs 0.25** (`--draw-reward -0.25`). From the 2002 model, with turngae's critic (warm-up 10, it relearns the returns); per-turn GAE 0.997 / 0.95 and the full critic kept. Opponents gain `ai:boomer:medium,hard`; the pool gains the economy agent (`econ1-u00300-inc961.pt`) and drops fc-u100. References and bar unchanged (2002). **Hybrid opponents (the user, 2026-11-24 21:30):** new env seat `hybrid:PERSONALITY:DIFFICULTY:ROUNDS` (`Control::Hybrid`): the scripted AI plays its turns up to ROUNDS, then the seat decides like an agent seat with no reward, and `ppo` plays it with the live policy. So the model meets a Boomer opening followed by its own play: punished for a slow start by an opponent that can then fight. Added `hybrid:boomer:hard:8,hybrid:boomer:hard:12`; the run restarted at 21:40 (the start benchmark was under way, nothing trained yet).

1. **Full-information critic.** The separate critic sees the true state of both players; the policy keeps its fogged belief-state view. The Polytopia self-play bot calls this its largest single gain. Fair, because the critic is not used at play time. Needs a true-state observation from the env alongside the belief one.
2. **Per-game-turn discounting.** GAE over game turns (gamma ~0.99, λ ~0.95 per turn) instead of per decision, since one turn holds tens to hundreds of decisions. Replaces tuning gamma per map length (0.999 vs 0.9999).
3. **Result-dominated reward.** A draw or round-limit game pays 0 or less (today a draw nets about +0.13, a loss −0.47 via the survival bonus). Drop the score potential, or replace it with a learned win-probability potential: the in-game score misleads (Freeciv "scoreboard trap": the higher-score position is the worse one in 26% of pairs).
4. **Mid-game starts.** Use `snapshot()` / `restore()` to start a share of episodes from stored positions of past games, late ones first, then earlier (reverse curriculum). More labelled game endings per hour on long maps, where the critic is weakest.

Exit test: paired +50 or more on the model 1 benchmark, and long-map critic explained variance (against the real return) above 0.3.

## Phase 2: throughput (2–3 weeks, a new network)

**Started 2026-11-25 (the user: "let's just have faith in the findings of these other people, and go full speed ahead"):** Phase 1 closed with the recipe taken on trust (full-state critic, per-turn GAE, result-only reward, Boomer / hybrid / economy-agent opponents; mid-game starts still to build). `runs/model1-result` stopped at u25 (no reading) to free the GPU.

- **`PolicyET`** (`aokrl/model.py`, `arch="et"`): on today's version 2 observations, no env change. One linear per tile (embeddings + planes + position sines); tokens for every tile with a unit, building, map object, relic or Ruin, one per 4×4 patch, one for the globals; a 4-layer pre-norm transformer (d 128, 4 heads, ff 256); each tile's output = its embedding + its entity token + its patch token, so `PolicyV2`'s action scorer is reused. 1.02 M parameters (the 2002 CNN 1.03 M).
- **Speed** (learning pass, fp16, minibatch 256, positions from the 2002 model's games, RX 7800 XT): CNN 1,781 decisions/s learning, 6,080 inference; **ET 3,151 learning (1.8×), 13,278 inference (2.2×)**. Needed: ROCm's memory-efficient attention (`TORCH_ROCM_AOTRITON_ENABLE_EXPERIMENTAL=1`, set in `aokrl/__init__.py`; the fallback was 2× slower), `index_select` instead of advanced indexing in the action scorer (its backward was a sixth of the pass; the CNN gained ~15% too, same outputs), fp16 tile projections in the scorer (ET only). Larger: L6 2,680, d192 2,468. Short of the 5× target, but taken.
- **Distillation** (`aokrl/distill.py`, `runs/et-distill`): the 2002 model plays (self-play and 8 scripted opponents, model 1's full option mix), the student learns KL(teacher ‖ student) + 0.5 × the value error against the full-state critic (`model1-result/critic-start.pt`); DAgger: the student plays a growing share of games, up to 50% by the end. 600 iterations of 8,192 decisions (~2 h). Then: Elo of the student, then PPO from it with the Phase 1 recipe.
- **Mid-game starts built** (Phase 1 item 4): `VecEnv::queue_start` / Python `queue_starts`: an environment's next game replays a queued snapshot (a position of an earlier game, same opponent) instead of a new match; `ppo --midgame-share P` stores a few positions per opponent every `--midgame-every` steps (`--midgame-buffer` per opponent) and makes share P of new games such starts (not for hybrid opponents). Uniform over stored positions, no reverse curriculum yet. Logged as `midgame_positions`, `midgame_failures`.
- **Distillation comparison, 100 iterations each, same schedule (student share to 0.5):** CNN student KL 1.12, top-1 agreement 0.47; ET student (first run, share only 0.08 by then) KL 1.77, 0.37, flat since iteration 50. The ET lacks local detail: an empty tile sees only itself and its 4×4 patch, where a CNN tile sees ~33×33 around it, and most actions are moves to empty tiles. Remedy under test: `action_attn` (each action's target tile, else actor tile, attends over its board's tokens).
- **Remedies, 100 iterations each:** `action_attn`: KL 1.83, agreement 0.39 (little help). **`stem_blocks=2`** (two residual 3×3 conv blocks at 64 channels on the tiles before the tokens, projected to 128; a tile sees 9×9): **KL 1.15, agreement 0.48, level with the CNN (1.12, 0.47)**, at 2,353 learning / 8,967 inference decisions/s (1.35× / 1.5× the CNN; 1.17 M parameters). The stem ET is the Phase 2 network.
- **Queued (`runs/drivers/et_next.sh`, 01:48):** the stem ET distils on to 600 iterations (`runs/et-full`), then `runs/et1` (the PPO driver, 24 h deadline) starts from it with the Phase 1 recipe: model1-result's settings (no score reward, draw −0.25, full-state critic initialised from the student, per-turn GAE 0.997 / 0.95, Boomer and hybrid opponents, the CNN models and the economy agent in the pool), lr 1e-5, `--midgame-share 0.25`. Its baseline benchmark is the student's first Elo.
- **Full distillation (`runs/et-full`, finished 03:54):** KL / agreement 1.03 / 0.49 at iteration 200, 0.95 / 0.53 at 300, 0.87 / 0.55 at 400, 0.84 / 0.56 at 500, 0.83 / 0.55 at 600 (student share ramping to 0.5); value MSE about 0.01. Most of the gain came by iteration 400; it was levelling off. et1 started 03:54. **The student's baseline: 1923 ± 23** (the 2002 model's own baseline in model1-result was 1952 ± 23), so distillation kept nearly all its strength. The first PPO attempt failed: the installed env library predated mid-game starts; the scratch build (same source as 5a5502a) was installed at 05:35, between driver retries, and training resumed. **Update 25: 1919 ± 23** (start 1923; training wins 92%, Boomer hard 73%, hybrids 50%). Paused at update 29 at the user's request (07:35). Resumed 08:41. **Update 50: 1911 ± 23** (training W 70%; the opponent weights had moved to Boomer hard and the pool).
- **Rollout profile (the user: "try 3", 2026-11-25).** CPU only, random moves, et1's settings, 96 envs: `env.step` 15 ms a step for the 14-opponent mix (self-play 4 ms, Boomer hard 31 ms), collation 3 ms. In training (timers now in the log: `collect_policy_s`, `collect_critic_s`, `collect_pool_s`, `collect_env_s`, `collect_midgame_s`), 96 envs, 161 steps an update: policy 4.4-5.2 s, critic 3.8 s, pool opponents 4.1-4.5 s, env 4.8-5.5 s, mid-game 0.03 s; collection 18 s, learning 25 s. Only about 38 of 96 envs need a learner decision at a step. **192 envs, `--steps 64`** (the same 12,288 decisions an update), from update 56: collection 14-15 s (env 2.7-3.2 s, pool 2.6-3.2 s; policy and critic unchanged, since their cost goes with positions, not calls). The policy runs at about 0.4 ms a position against 0.11 ms in the speed test: rollout batches mix boards from 16x20 to 44x32 and are padded to the largest (about 44x38 nearly always), twice the mean area. **Rollout calls now group boards in three size classes** (longer side up to 26, 36, larger: about 38% less padded area; `ppo.size_class`, `act_sized`; outputs match the padded batch to 1e-7), from update 76. Result: policy 3.5 s, critic 2.8 s, pool 3.4-4.7 s, env 3.3-4.1 s; collection about 14 s (18 s before both changes). Learning takes 25 s after each restart and climbs to 35-40 s within a 25-update chunk (same data size): not yet explained.
- **Update 75: 1893 ± 22** (start 1923; 1919, 1911 before): PPO drifts the distilled student down. Stopped at update 83 (last.pt u80) at the user's request, 13:10.
- **Mixed-architecture pool:** a `--pool-add` checkpoint of another architecture keeps its own (the CNN models play the ET learner).

- **Entity transformer** instead of the 32×32 CNN: one token per unit and building plus a few coarse map tokens; keep the pointer-style action scorer. Removes the conv backward pass (78% of GPU time). (The `obs_size` limit was version 1 only: version 2 observations are each map's own size, so Bastion 51×57 already fits.) Target: 5× decisions per second.
- **Cheaper passes:** try bf16 autocast (untested on the RX 7800 XT under ROCm), one epoch over fresh data instead of three.
- **Bootstrap** by distilling the current best model's play into the new network, then PPO. Keeps today's strength.

Exit test: beats 2002 head to head at equal training time, with at least 3× the decisions per hour.

## Phase 3: search at play time (2–4 weeks)

- **Turn-level search:** sample N candidate full turns from the policy (greedy plus N−1 samples), play the opponent's reply with the policy, score with the value head, play the best. Polytopia: +50 Elo from 16 candidates. Our battles are deterministic with an exact preview, so it may pay more here.
- **Fog:** search only on a world built from the seat's belief state (hidden units guessed or left out), never the true state. First check whether the engine can build a game from a belief state (the scripted AI's planner, ARCHITECTURE.md §14.3).
- The game can afford seconds per turn for this.

## From scratch (the user, 2026-11-25)

The user chose the Polytopia write-up's recipe from random weights: pure self-play (80% current policy, 20% older snapshots), PPO, no scripted training opponents, no teacher; their successes kept and their mistakes avoided (Sources). Speed work first. Scripts and test runs: `runs/scratch-speed/` (`bench.sh NAME UPDATES ppo-args`, base settings in `base_args.json`, random-init nets from `mk_init.py BLOCKS CHANNELS [lean]`).

Speed, self-play only, 192 envs, 64 steps (12,300 decisions an update), 3 epochs, minibatch 256, all trained (no `--train-fraction`):

| Network | Samples/s | Collect | Learn | Notes |
|---|---|---|---|---|
| et1's ET (1.17M), 14 opponents, half trained | ~140 trained | 14 s | 25-40 s | before |
| 2x64 CNN (572k, like theirs) | 543 | 4.9 s | 17.9 s | learn: policy fwd 3.7, critic 10.2, policy bwd+step 6.5, collation 1.1 |
| 2x64 CNN, minibatch 512 | 480 | | 20.9 s | bigger buckets mix board sizes; 2,048 runs out of the 16 GB |
| **2x64 lean** | **701** | 4.1 s | 13.5 s | no norms inside the blocks, one-hot input GEMM |

- GPU profile of the 2x64 fwd+bwd (256 Arabia positions, 76 ms): convolutions about 23%, the per-tile LayerNorms 18% (plus permute copies), copies 14%, GEMMs 12%, the embeddings' sorting backward 11%. `torch.compile` (ROCm 7.2, triton 3.8): 269 ms, slower. Channels-last convolutions: slower, and MIOpen returns NCHW anyway.
- `PolicyV2(lean=True)` (new networks only; checkpoints without it keep the exact old path): the four embedding lookups + concatenation + first Linear folded into one one-hot GEMM (matches to 4e-7; -4%), and no TileNorms inside the residual blocks (-25%; the final norm stays; each block's last convolution starts at zero). 76 -> 54 ms. An fp16 action scorer: no gain. Fused Adam: 0.8 vs 1.15 ms a step, about 0.15 s an update, not worth it.
- `ppo --profile-learn`: the learning pass's parts in the log (`learn_*_s`, synchronising).

## Phase 4: search-improved training and robustness (ongoing)

- **Expert iteration:** train the policy toward the moves search chose (AlphaZero-style). More sample-efficient than PPO at our data volume.
- **League with exploiters:** agents trained only to beat the current main model (AlphaStar-style); what they find stays in the pool. Add human-found exploits as scenario starts.
- **One generalist model** over legacy, set-piece and generated maps, River Valleys seed 27102 still held out. A Polytopia model strong on its training boards lost on other map families.

## Decisions still open (the user's)

1. ~~Will the user play rated human games?~~ Decided 2026-11-23: 3 observed games first (Phase 0, first step); counted games only once the model is competitive.
2. Is the new network (Phase 2) on the table now, or only after Phase 1 shows what the current one has left?

## Sources

- Polytopia self-play PPO (full-information critic, per-turn GAE, turn search, round cap = loss): https://github.com/kevinz917/superhuman-polytopia-bot
  - Write-up (https://thekevinz.com/blog/polytopia-bot, read 2026-11-25): final bot trained **from random weights** (a curriculum + scripted-teacher + league bootstrap was passed by pure self-play within hours; "the inherited prior narrowed exploration", since PPO only makes local updates to a confident policy). Opponents **80% current policy, 20% older snapshots**; the game's own AI only for evaluation. 2x64 residual CNN, factored masked action heads; separate full-board critic (+125 Elo in an hour, the biggest win), per-turn discounting, capped games bootstrapped from the critic (not draws), critic and optimizer carried across continuations. **262k samples per update, minibatch 16,384** (sparse rewards: large batches average the noise; a bigger net needs the minibatch scaled with it). LR 3e-4 decayed to 1e-4 over the last quarter: about +40. bf16 trunk with fp32 heads, 1.7-3.3x faster. Values computed on the learner in one batch, not by the actors. Rust engine on CPU actor fleets, policy inference on small GPUs, one H100 learner: 488 to 208k samples/s; ~7B samples; about $7,000 of cloud compute. One-turn search over 16 sampled turns with the opponent's reply and a sampled hidden state: +50 to +100. Dropped: potential shaping, draw for capped games, distilling search into the policy (students within ±3 Elo). Logging the win rate against the frozen parent every 50 updates predicted every collapse. Champion beat the game's hardest AI 48-0.
- Polytopia BC + self-play transformer (seat-swap evaluation bug): https://github.com/bengreff/polytopia
- Freeciv scoreboard trap, reverse curriculum from saved states: https://arxiv.org/html/2610.41264
- CivRealm (PPO on Freeciv: myopic play, shortcut learning): https://arxiv.org/pdf/2401.10568
- Tribes and Stratega: no published RL training results found (search-based work only).
