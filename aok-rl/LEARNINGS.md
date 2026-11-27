# What the RL experiments taught (2026-10-22 to 2026-10-28)

Lessons from every local run so far, for the next sessions on model 1 (original non-set-piece maps) and model 3 (generated maps). The run-by-run records are in README.md ("Second trial" to "Sixth trial", "Plan (2026-10-28): three models"); the network's design is in NETWORK.md. Each lesson names the run that showed it.

## Hardware and running jobs

- **One process on the GPU, ever.** Several processes with GPU contexts (4–8 benchmark workers) made the amdgpu scheduler firmware fault and hang when they exited together; the GPU reset killed the desktop and the Claude session (2026-10-27, twice). `benchmark play` now plays checkpoints on threads in one process. Drivers log the kernel's page-fault count (`journalctl -k -b -g 'amdgpu.*page fault'`); a non-zero count is the warning sign. NETWORK.md "Hardware".
- **PPO and benchmarks take turns.** A driver trains a segment, exits PPO, rates the checkpoint, and resumes (`runs/drivers/driver.py`). Benchmarks are CPU-bound (GPU about 1% busy); scripted-only benchmarks (`--no-scripted` absent, no `--policies`) use no GPU and can run beside PPO, at the cost of CPU contention.
- **Check a recipe against the source's config files, not the write-up alone (2026-11-27).** Kevin's write-up said "80% current, 20% snapshots"; his champion config is 90/10, snapshots every 250 updates of 262k (65M decisions), advantage floor 0.05, target KL 0.03, and a score tiebreak at the round cap where the write-up says critic bootstrap. A count "every N updates" must be converted by batch size: our 200 updates of 65k were 5× his snapshot rate per decision. Some keys are dead under other settings (his `gamma 0.995` is per decision, unused with `turn_gamma`).
- **The frozen-parent check catches what the scripted-AI Elo only hints at (2026-11-27).** On scratch1, u2700 scored 40% head-to-head against u2650 (and u2400 71% against u2350): the late fall in quick Elo was a real regression, not drift. It costs ~2.5 network games a minute on this PC, so the driver runs it every 100 updates (`driver.json` `"parent": 100`).
- **A no-norm (`lean`) trunk grows without bound under a final norm (2026-11-27, scratch1).** The final TileNorm makes the policy blind to the trunk's scale, so PPO let it drift: the largest block-1 activation went 131 (u1000) → 3,100 (u1850) → 59,000 (u2700), past fp16's 65,504 on one decision, and the actor crashed on NaN logits. The rating fell over the same stretch (933 → 635). Use norms in the blocks for long runs (Kevin's `normalized-v2`); `model.act` now reruns overflowing rows in fp32. Check activation scale on a saved batch across checkpoints when a long run degrades.
- **Where self-play time goes (2026-11-26, scratch1, 192 envs).** One collection loop is bound by one Python thread and many small GPU calls, not by CPU cores: 1.5 of 12 threads busy and the GPU 60–65% busy. Half the play time went to 20 snapshot opponents, one call each, so keep the pool small (Kevin kept 8). Stored decisions are about 105 KB each (7 GB per 65k-decision batch); zlib level 1 cuts them 27×. Overlapping play with learning is `ppo --actors N` (threads, one GPU process).
- **This ROCm build:** fp16 autocast works and trains 3.2× faster; bf16 and trunks wider than 64 channels segfault.
- **Timings (RX 7800 XT, 12 cores, 24 envs):** a PPO update of about 3,000 decisions takes about 13 s. Training dominates, so more envs don't help. A rating takes 3–4 minutes on the set pieces and 35–45 minutes on the 36×36 holdout (long full games).
- **Process hygiene.** In wait loops and kills, match `pgrep -f` anchored to the start of the command line (`'^\.\./\.venv/bin/python -u drivers/driver\.py'`); an unanchored pattern matches the shell running it, which then kills itself. Kill the driver first, then its PPO or benchmark child: killing only the driver orphans the child, and a new driver then starts a second GPU process.

## Rewards

- **Never let draws pay.** With `--draw-score-weight 0.5` the policy learned to reach the round limit (90% draws, almost no wins) and never learned to win (second trial).
- **The score is a fair stand-in for winning from mid-game on** (the leader at round 30 won 84% of conquest games), so `--score-reward` helps credit assignment (third trial). **Always pair it with `--score-potential`**, which takes it back at the end, so only winning counts. Without it a draw with a score lead pays: model 2 drew 53% of its Hannibal's Crossing games from the elephant side at the round limit instead of finishing them (2026-10-28).
- **Speed and survival rewards need a pace that matches the games.** The bonus is `0.5 × (1 − rounds / pace)`; with a pace far longer than the games, every win earns almost the full bonus and speed teaches nothing. Set the pace near where 90% of decisive games end, per map when lengths differ (`--map-reward-rounds`; set pieces: Agincourt 14, Hastings 22, Hannibal's Crossing 28 since the 2026-10-28 rule changes, 60 before). Measure game lengths with a scripted benchmark first.

## Imitation and the expert

- **Behaviour cloning plateaus near 51% expert match** on 600,000 decisions (chance is 1.2%); more epochs overfit (second trial).
- **The expert's labels are only valid on its own trajectory.** The shadow AI plans a turn assuming its suggestions are played; once the policy plays otherwise, its labels drift (`EndTurn` 20%, almost no `Attack`). `--expert-coef` pulled every run toward passive play. Keep it at 0.

## PPO settings

- **`--critic-warmup`** (20–30 updates training only the value head) before moving a loaded policy: without it, update 1 had KL 0.46.
- **`--target-kl 0.02`** stops runaway updates.
- **`--ent-coef`:** 0.01 is too strong for about 300 legal actions (entropy climbed, play got random); 0.001–0.003 works.
- **Lower the learning rate once progress stalls.** At lr 1e-4 a typical update moved the policy by a KL of 0.024–0.032, above `--target-kl 0.02`, so most updates were cut short. Agincourt stalled at ~1720 there; from u200 at lr 3e-5 and entropy 0.001 it climbed to 2015 (2026-10-29, `runs/m2x-X2_fine`). Hastings stalled at ~1700–1755; lr 3e-5 from u550 held ~1790 (`runs/m2x-HS_fixed`). `--kl-adaptive-lr 0.01` (the rate ÷1.5 above twice the target, ×1.5 below half, rsl_rl style) found the same rate by itself (3–4.4e-5 within 10 updates) but rated ~30 lower than the fixed arm over 125 updates from the same checkpoint (`runs/m2x-HS_adapt`): no gain over a manual drop. A resumed run now takes `--lr` from the command line (it used to keep the checkpoint's rate silently) unless the rate is adaptive.
- **The anchor** (`--anchor-coef`, KL to the starting policy) trades specialization for stability:
  - At 0.05 with lr 1e-4, general self-play drifted off unseen maps (fifth and sixth trials).
  - At 0.2 with lr 5e-5 against scripted AIs only, the drift was smaller and slower but still came (seventh: `runs/selfplay3`, peak at update 150).
  - For a specialist, where overfitting is the goal, 0 is right: model 2 plateaued at about 1690 with 0.05 and climbed to 1740 within 15 updates of setting it to 0.
  - A resumed run reads the anchor from `last.pt`, not the command line: change both (`ckpt["anchor_coef"]`).
- **An action the policy stops trying never comes back.** Attack probability fell from 5.8% to 0.004% when early clumsy attacks were punished (third trial). Version 2 observations give each attack its exact predicted outcome (NETWORK.md), which fixed it; keep an eye on the logged attack rate.
- **Later is not better.** Ratings peak and fall; rate often and keep the best, not the last.

## Opponents and sampling

- **Pure self-play never discovered fighting.** In a symmetric game the first attacker loses, and both copies settle on not attacking (third trial).
- **One opponent at a time, then the next, does not forget** (fourth trial: each Germania stage left the earlier opponents better, not worse).
- **Self-play mixed in at 25% still drifted** off unseen maps while training wins rose; scripted opponents alone (all nine) drifted less (fifth to seventh trials).
- **Sample what the agent loses.** `runs/drivers/driver.py` with `adaptive` draws opponents and scenarios in proportion to their recent loss rate (draws half, floor 5%). Self-play loses about half its games by construction, so it takes over as the scripted AIs get easy, which is when the agent needs a stronger opponent. A training win rate that falls when this starts is the sampler working, not the policy getting worse.
- **Once the scripted AIs are mostly beaten, train against your own best checkpoints** (2026-10-29, Hastings, `runs/m2x-HS_league`). Near 95% against the scripted AIs, little is left to learn from them, and the rating then rests on games against the saved checkpoints. A league run took Hastings from 1869 to 1989 saved (2024 reading) in 175 updates, where the same learning rate against mostly scripted opponents had taken ~425 updates for 1751 → 1870. The league: each environment draws its opponent from weights (`ppo --opponent-sampling`, no one-each minimum), the weights are each opponent's loss estimate squared (prioritised fictitious self-play, driver `power: 2`; estimates carry over between segments, driver `sampling`), and the best saved checkpoints sit in the self-play pool for good (`ppo --pool-add`). Self-play rose to 70–85% of games and the rest went to the scripted AIs it still lost to (Turtle). Not teaching to the test: against the scripted AIs, ~15% of its games, it also improved (score 0.954 → 0.973; Turtle 0.908 → 0.947; side 2 0.915 → 0.957), as well as against the saved checkpoints (0.705 → 0.803).
- **The order that worked: fast phase, learning-rate drop, league.** lr 1e-4 against the scripted AIs until it stalls; lr 3e-5 until that stalls; then the league at lr 3e-5. Agincourt reached 2015 with the first two (its scripted AIs, Attila at ~1660, still had something to teach); Hastings (top scripted AI 1500) needed the third.
- **One long, drawish map can wreck a mix** (2026-10-28, `runs/m2diag`, 100 updates from `model2c/bc.pt`, model 2's settings). Agincourt alone improved (training wins 0.27 → 0.42), and Agincourt with Hastings improved both (0.27 → 0.56, 0.40 → 0.62; benchmark 0.56 / 0.58 / 0.46 on Agincourt / Hastings / Hannibal's Crossing, against `bc.pt`'s 0.30 / 0.45 / 0.40). Adding Hannibal's Crossing (100-round games, half of them draws) collapsed Agincourt to 0.02 and Hastings to 0.14, with no self-play and a uniform sampler; games grew longer and drew more. Without speed and survival rewards the stalling went away but Agincourt still fell (0.26 → 0.09). The adaptive sampler weighting Agincourt up did not save it (`runs/model2c`). When a run regresses, train the maps alone and in pairs before blaming settings: rising entropy and the speed reward were both red herrings here.

## Evaluation

- **The training window overstates.** A checkpoint at 94% in its last 100 training games won 77% of the same case in 113 evaluation games (fourth trial). Gate saves on a separate evaluation, and confirm a high reading on more seeds before saving.
- **Elo benchmark** (`aokrl.benchmark`): Bradley–Terry with Ave Hard fixed at 1500; mirrored games (each seed played from both sides, moving first and second), so side and turn-order advantages cancel; the nine scripted AIs, rated once on the suite, are fixed reference points, and every saved checkpoint joins as a reference so the scale extends above the AIs.
- **Rate each model on its own suite.** Ratings on different suites are different scales (the old holdouts, the new holdout and the set pieces disagree by hundreds of points for the same checkpoint).
- **Noise:** 4 seeds on the holdout give about ±26; 2 seeds on 24 set-piece scenarios about ±18; 12 seeds ±17. Differences under about 40 points from one reading are noise.
- **Small holdouts flatter.** On the old 26×24 and 30×26 holdouts the checkpoints rated 1570–1650, above every scripted AI; on the 36×36 River Valleys holdout the same checkpoints rated 1328–1345, below every Medium and Hard AI. Large maps with long full games are where the policy is weakest.
- **Save rule:** +50 Elo over the best saved, confirmed on twice the seeds. The bar then moves up.

## Maps

- **Version 2 observations are the map's own size,** so maps larger than 32×32 are seen whole.
- **Battle maps:** armies at the base map's two spawn positions furthest apart (`tools/make_battle_map.py --spawns`); side fairness is not required. Set pieces (Agincourt, Hastings, Hannibal's Crossing) are used as they are, with their own armies; never make battle maps of them.
- **Set pieces vary by age:** placed armies stay as they are, but the starting age grants every earlier age's technologies, which changes their stats.
- **Civilizations** change the hero, the unique unit, some costs and a 5% income or research bonus, not unit stats. Train on random civilizations.
- **Game length and draws grow with map size.** On the 36×36 holdout, scripted games drew 21–36% of the time (full games 84–89 rounds on average; 150-round limit). Hannibal's Crossing drew 32% at 100 rounds. Draws score half and blur ratings; give large maps enough rounds.
- **Generated maps:** the environment takes `random:STYLE[:SIDE]` entries. Keep River Valleys seed 27102 (the holdout) out of training.

## Model 1 (2026-10-30/31: `runs/model1`, `model1-fine`, `model1-league`)

- **The three-phase recipe carried over to full games.** Clone 1139 → lr 1e-4 to 1405 by update 50, then the slide (u75 1308; entropy 1.70 → 2.01, attack rate 0.25 → 0.17) → lr 3e-5 from the 1405 checkpoint to 1600 by its update 50 → league from 1600: 1609, 1623, 1628, 1618, 1637 over 125 updates. Drop the learning rate at the first sign of the slide, not after `patience`: a reading 100 below the last is not noise.
- **The league is slow on long games.** On Hastings it added ~120 in 175 updates; here ~60 in 125. Each update finishes only ~2 games of 50–150 rounds, so the opponent sampler's estimates rest on ~50 games per segment.
- **Telling the network the match options costs nothing.** With 7 option globals and every option drawn per game, no victory, age, fog or option scored more than ±0.04 from the mean (0.69–0.77 against the scripted AIs).
- **Long maps are the weakness:** Corner Kingdoms 0.48, Bridge 0.52 and Bridges Large 0.58 against the scripted AIs (others ≥ 0.67); on Corner Kingdoms and Archipelago Large a fifth to a quarter of games even against Easy AIs reach the 150-round limit undecided. A model above every scripted AI still lost 16–18% to the Easy ones, mostly there.
- **Random rating samples:** a fresh 96-scenario draw re-rates a checkpoint 20–25 below its saved reading (scenario variance on top of the ±14 game noise); confirm on a second draw before saving, as the driver does.
- **Rating cost grows with the references:** network-against-network games make the GPU the limit, so each saved checkpoint lengthens every later rating (18 → 80 minutes); cap the reference opponents if ratings start to dominate.

## Model 1, 2026-11-02/03 (`runs/model1-league2` … `model1-league9`)

- **Games longer than a driver segment never end in training.** The driver restarts PPO every `eval_every` updates and `ppo.py` begins with `env.reset()`, so games in progress are dropped. At 128 decisions per environment per update, 25 updates give a game ~3,200 decisions; a 250-round long-map game needs ~2,500–5,000. Symptom: rating draws (all conquest games at round 250) rose from 4% to 22–29% on the long maps within 50 updates, while training logged 0% draws and no long-map game past 122 rounds. Four pivots that did not touch this (entropy bonus, full batch, harder opponents, gamma 0.9997, draw reward −0.5) all failed the same way. Check the longest training game against the round limit whenever a map's limit goes up.
- **lr 3e-5 was too high from a 1600 checkpoint; 1e-5 with a 25-update critic warm-up and 96 envs at `--train-fraction 0.5` climbed 1600 → 1718 confirmed in 125 updates** (`model1-league3`), then entropy slid (1.75 → 0.93) and it collapsed (u250 1531). `--ent-coef` 0.003 held entropy at ~1.6 (`model1-league4`).
- **Quick readings** (48 scenarios, scripted AIs only, one seed) took 7–35 minutes against 1.5–2 h for a full one and tracked it within ~±35 (u100: quick 1676, full 1645; u125: quick 1683, full 1697, confirmed 1718). An unchanged policy re-read 1583 and 1714 against baselines of 1612 and 1713: the draw alone moves a reading ~30.
- **Speed:** learning is ~80% of a game's cost (0.70 ms per decision per epoch; minibatch 512 needs 12 GB). Stepping `MultiEnv`'s parts at once halved the game step; `--train-fraction 0.5` with twice the envs doubles games per update for +30% time.

## For models 1 and 3

- Start from the best checkpoint for the suite; measure the scripted AIs on the suite first (CPU, beside nothing else on the GPU), including game lengths, draws and side balance.
- Set the reward pace per scenario from those lengths, and give big maps a round limit well above their typical length.
- Use the adaptive driver with self-play and all nine AIs, anchor 0 for model 1 (a specialist), and a small anchor for model 3, whose holdout tests generalization.
- Rate every 25 updates on enough seeds that the error is under about ±20.
- Model 1 covers every starting age and victory condition, so its suite will be large; consider fewer seeds per scenario but more scenarios, and expect long full games on the large original maps (Asia Major 32×44, Nippon 38×38).
