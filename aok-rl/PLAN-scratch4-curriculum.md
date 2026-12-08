# Plan: `scratch4` 8-Stage One-Axis-at-a-Time Curriculum (2026-12-03)

Fresh from-scratch pure RL on **`PolicyV3`** (Multi-Scale U-Net Pyramid + Quarter-Res Global Spatial Transformer + TileRMSNorm + Hierarchical Action-Type Pointer Head with productive-only balanced entropy).

**Design principles:**
- **One new axis per stage:** Never change map size, victory mode, fog, ages, and player count simultaneously.
- **Fixed observation spec across all 8 stages:** `--obs-version 2 --score-globals --mode-globals --option-globals --critic-full` from Stage 1, so checkpoints transfer seamlessly with zero architecture surgery.
- **Zero-shock transitions:** Each stage loads the best checkpoint + critic from the previous stage, runs a 10-update critic warmup on the new distribution before updating the policy, and keeps a moderate LR.
- **No step penalty, no no-op loops:** `--step-penalty 0`; reversible/no-op action types (`Demolish`, `CancelResearch`, `Trade`, `Wait`) are excluded from `PolicyV3._balanced_ent`, plus `--cancel-research-penalty 0.01` on `CancelResearch` (type `13`) only so zero-cost `StartResearch ↔ CancelResearch` loops are strictly unprofitable.
- **Future roadmap item (faster finishing):** Once strategic repertoire (Imperial Age / Siege / tech tree) is established, add a stronger incentive to finish Conquest games faster (e.g. steeper `--speed-reward` or lower `--gamma` / turn-based decay).
- **Stage-matched evaluation + parent checks:** Every stage evaluates on its exact rule set (win rates vs scripted AIs, economy at days 10/20, action-type breakdown) plus parent checks every 100 updates, automatically monitored.

---

## Stages & Exit Gates

| Stage | Single New Axis | Players | Maps | Victory & Cap | Age | Fog / Blackmap | Options | Exit Gate (to advance) |
|---|---|---|---|---|---|---|---|---|
| **1. Macro & Skirmish** *(DONE — `u775` best)* | Fresh `PolicyV3`, pure self-play (+ late Boomer sparring) | **2 (1v1)** | **3 tiny (`16×20–18×18`):** `oasis`, `archipelago_small`, `high_pass` | `time_limit`, **40d** | `dark` | `off` / `off` | default | **PASSED:** `ave:hard 96%` (≥70%), `boomer:hard 54%` (≥50%), `attila:hard 92%`, `d20 inc = 1,935` |
| **1.5. Conquest Backplay** *(DONE — `u1977`, all 3 maps mastered)* | **+ Reverse Conquest curriculum (`N-1 → 1`)** | 2 (1v1) | Same 3 tiny maps | **`conquest`**, **`N + 20`d** (from recorded Hard-AI wins) | `dark` | `off` / `off` | default | **PASSED:** All 3 maps mastered to Day 1 (`≥75%` WR); best `u1900` (`ave:hard 8-3-1`, `gate = 70.3%`); `u1977` beat Stage 1 `58.3%` (`5-11-2`) on 150d Conquest |
| **2. Conquest Finishing** *(PASSED — `s2-v5 u150` best)* | **+ Full Conquest victory (`150d` permanent cap)** | 2 (1v1) | Same 3 tiny maps | **`conquest, time_limit`**, **150d** | `dark` (+ 25% `castle` in train) | `off` / `off` | default | **PASSED:** `ave:hard` `71%` Conquest (`17-2-5`, `8.3%` draws across 2 evals), `boomer:hard C: 50–67%`, `d20 inc 1,454–1,493` |
| **2.5. Imperial & Siege Backplay** *(DONE — `u100` best, paused `u210`)* | **+ Reverse Conquest curriculum (`N-1 → 1`) + persistent Day-1 anchors** | 2 (1v1) | Same 3 tiny maps | **`conquest`**, **`N + 25`d** (72 backplay) + **150d** `conquest, time_limit` (24 anchors) | `dark` | `off` / `off` | default | **DONE:** `u100 best.pt` jumped `gate 60.0% → 68.8%` (Conquest `75% W`, Time Limit `88% W`, `d20 inc 1,597`, `PARENT u100 vs u0` `14-2-2` Conquest) |
| **2.6. Hand-Designed Siege & Imperial Scenarios** *(ACTIVE — `runs/scratch4-s2_6k8`)* | **+ 4 hand-crafted Siege/Imperial scenarios (`@imperial` & `@castle`) + `K=8` ExIt + Large-Batch Anchor/Pool PPO** | 2 (1v1) | 4 custom scenarios + 3 tiny maps | **`conquest`** (16 `K=8` scen) + **150d** `conquest, time_limit` (12 AI anchors + 6 snapshot-pool SP) | `imperial`, `castle`, `dark` | `off` / `off` | default | Master Siege breach + Imperial tech tree (`Blacksmith`/`University`/`SiegeWorkshop`, Imperial techs, anti-building Siege) while pushing Dark-Age `gate ≥ 75%+` |
| **3. Fog & Scouting** | **+ Fog & Blackmap** | 2 (1v1) | Same 3 tiny maps | `conquest, time_limit`, **150d** | `dark` | **`random` / `random`** | default | Beats `ave:hard` ≥ 60% on Conquest **with fog + blackmap on** |
| **4. Compact Maps (12)** | **+ 9 small maps (`20×20–26×26`)** | 2 (1v1) | 12 maps (`+ bridge, moats, castles, scar, bridges, crossroads, ring, twin_peaks, archipelago`) | `conquest, time_limit`, **150d** | `dark` | `random` / `random` | default | Beats `ave:hard` ≥ 65% across all 12 maps (Conquest & Time Limit) |
| **5. All Ages & Wonder** | **+ 3 Ages + Wonder** | 2 (1v1) | Same 12 maps | **`conquest, wonder, time_limit`**, **150d** | **all 4 ages** | `random` / `random` | default | Beats `ave:hard` ≥ 65% across all 3 victories & all 4 ages |
| **6. Full 24 Maps** | **+ 12 medium/huge maps (`28×29–38×38`)** | 2 (1v1) | **All 24 legacy maps** (`+ desertstrife, germania, mongol_steppes, black_forest, riverlands, brittania, arabia, corner_kingdoms, archipelago_large, bridges_large, asia_major, nippon`) | `conquest, wonder, time_limit`, **150d / 250d** | all 4 ages | `random` / `random` | default | Legacy Elo ≥ **1650+** across all 24 maps (strong Conquest win rate, low draws) |
| **7. Options & League** | **+ 7 random options + league** | 2 (1v1) | All 24 legacy maps | `conquest, wonder, time_limit`, 150d / 250d | all 4 ages | `random` / `random` | **all 7 random** | Legacy Elo **2000+**, beats `boomer:hard` + league snapshots |
| **8. Multiplayer (2/3/4p)** | **+ 3-player & 4-player modes (FFA & teams)** | **2, 3 & 4** | 24 legacy maps (4-spawn maps for 3p/4p) | `conquest, wonder, time_limit`, 150d / 250d | all 4 ages | `random` / `random` | all 7 random | Strong win rate vs Hard/Boomer AIs in 2p, 3p, and 4p without regressing 1v1 |

---

## Stage 1 Run Details (`runs/scratch4-s1` — Completed at `u800`)

- **Network:** Random-init `PolicyV3` (`channels=64, enc0_blocks=1, d_coarse=128, coarse_layers=2, heads=4`, 1.15M params) + separate random-init `PolicyV3` critic.
- **Rewards:** Pure terminal `+1 / -1` (`--score-reward 0 --survival-reward 0 --speed-reward 0 --draw-reward 0 --step-penalty 0`, plus `--cancel-research-penalty 0.01` added at `u500`).
- **Progression:** Pure self-play `u0 → u600` (`lr 3e-4 → 1.5e-4`), then `75% self / 15% boomer:medium / 10% boomer:hard` with `lr 5e-5` from `u600 → u800`.
- **Result:** Best checkpoint `u775` (`best.pt`, `gate = 75.0%`): `ave:easy 100%`, `ave:hard 96%`, `attila:hard 92%`, `boomer:hard 54%`, `d10 = 753`, `d20 = 1,935` (`1,990` peak at `u750`).

## Stage 1.5 Run Details (`runs/scratch4-s1_5` — Completed at `u1977`)

- **Recorded games (`games.json`):** One decisive `boomer:hard` vs `ai:ave:hard` Dark Age Conquest win per map (`oasis N=59`, `archipelago_small N=53`, `high_pass N=25`), with deterministic `VecEnv.snapshot()` states recorded for every day `1 .. N`.
- **Backplay loop (`driver_stage.py`):** Started from `scratch4-s1/best.pt` + `best-critic.pt` (`critic_warmup = 5`), with `max_rounds = N + 20` (`79 / 73 / 45`), `draw_reward = -0.50`, `speed_reward = 0.25`, `cancel_research_penalty = 0.01`, `LR = 1.5e-4`, `CRITIC_LR = 3e-4`.
- **Result:** Mastered all 3 maps back to Day 1 (`high_pass` at `u818`, `archipelago_small` at `u1284` with `100%` Day-1 WR, `oasis` at `u1977` with `75%` Day-1 WR). Best eval checkpoint `u1900` (`gate = 70.3%`, `ave:hard 8-3-1`, `boomer:hard 3-3-6`, `d20 inc = 1,528`, `rds = 69.9`). Head-to-head `u1977` vs Stage 1 `best.pt`: `58.3%` (`5-11-2`) on 150d Conquest, `38.9%` (`7-0-11`) on 40d Time Limit.

## Stage 2 (`runs/scratch4-s2-v5` best at `u150`; `v6` stopped at `u105`)

- **History:** Pre-backplay archived to `runs/scratch4-s2-pre-backplay`; earlier mid-backplay attempts archived to `runs/scratch4-s2-v1`, `v2`, `v3`; post-backplay `v4` (`runs/scratch4-s2-v4`) hit `gate 55.8%` before KL cascades; `v5` (`runs/scratch4-s2-v5`) eliminated KL spikes (`kl ~0.012`, `atk ~0.79`) and produced **`best.pt` (`u150`)** clearing the Stage 2 exit gate (`ave:hard` Conquest `9-1-2` + `8-1-3` = `17-2-5` / `71%` W, `8.3%` D across two evals; `boomer:hard C: 50–67%`, `d20 inc 1,454–1,493`), but plateaued without Imperial Age (`4.2%`) or Siege tech (Blacksmith `0.10`, Siege Workshop `0.11`, University `0.01`, spamming Markets + units-only Scorpions `11.7`/game).
- **v6 Experiment (`runs/scratch4-s2`, paused at `u105`):** Tested `--item-ent-coef 0.03` on distinct `Build`/`Train`/`Research` items; doubled `item_entropy` (`0.085 → 0.170`) but degraded early eco (`d20 inc 1,398 → 1,042`) and dropped `PARENT u100 vs u0` to `38.9%` without completing the 4-step delayed chain (`University → 4+ Castle techs → Imperial Age → Siege`). Abandoned in favor of Stage 2.5 Backplay.

## Stage 2.5 Run Details (`runs/scratch4-s2_5` — Completed at `u210`, best `u100`)

- **Recorded games (`games.json`):** Three Dark-Age Imperial+Siege Conquest wins with `Blacksmith/University/SiegeWorkshop = 1/1/1` (`oasis N=45` `boomer:hard` vs `turtle:hard`, `archipelago_small N=46` `boomer:hard` vs `turtle:hard`, `high_pass N=39` `boomer:hard` vs `ave:hard`).
- **Backplay + Anchor loop (`driver_stage.py`):** Seeded from `runs/scratch4-s2-v5/best.pt` + `best-critic.pt` (`critic_warmup = 5`), **72 Backplay envs** (`max_rounds = N + 25`, `draw_reward = -0.90`, `speed_reward = 0.25`) + **24 persistent Day-1 Anchor envs**.
- **Result:** Massive overall strength jump at **`u100 best.pt`** (`gate 60.0% → 68.8%`, Overall Conquest `58% → 75%` in `66.6 rds`, Time Limit `67% → 88%`, `d20 inc 1,454 → 1,597`, `PARENT u100 vs u0 = 61.1%` / **`14-2-2` Conquest**). By `u200` (`gate 67.9%`, `PARENT u200 vs u100 = 54.2%` overall but `u100` won Conquest `10-1-7`), Siege Workshop rose to `1.15`/game, but Blacksmith (`0.01`), University (`0.00`), and Imperial techs (`0.10`) never emerged on tiny maps where Castle Age already wins `75%` by Day 66. Picked `u100 best.pt` and pivoted to Stage 2.6.

## Stage 2.6 `K`-Experiment & Active Run (`runs/scratch4-s2_6k8` — `K=8` ExIt + Large-Batch Anchor/Pool PPO)

- **Play-Time Turn Search (`aokrl/search.py` + Rust `VecEnv.fork_for_search`):** Swept `K ∈ {1, 4, 8, 16, 32, 64}` on `s2_5 u100` (`best.pt` + `best-critic.pt`, 24g Dark Conquest + 16g Siege/Imperial Scenarios):
  - `K=1`: Dark `75.8%` (`18-2-4`, `64.4 rds`) | Scenarios `6.2%` (`1-6-9`) | `46 ms/t`
  - `K=4`: Dark `80.0%` (`19-2-3`, `55.5 rds`) | Scenarios `18.8%` (`3-7-6`) | `149 ms/t`
  - `K=8`: Dark `84.6%` (`20-3-1`, `57.0 rds`) | Scenarios `18.8%` (`3-7-6`) | `215 ms/t`
  - `K=16`: Dark `87.9%` (`21-1-2`, `48.9 rds`, `0.67` ImpT, `0.79` anti-bld siege) | Scenarios `37.5%` (`6-2-8`) | `365 ms/t`
  - `K=32`: Dark **`92.5%`** (**`22-2-0` undefeated**, `ave 11-1-0`, `boomer 11-1-0`, `54.7 rds`) | Scenarios `31.2%` (`5-5-6`) | `594 ms/t`
  - `K=64`: Dark **`92.5%`** (**`22-2-0` undefeated**, `ave 12-0-0`, `boomer 10-2-0`, `49.0 rds`, `0.92` ImpT) | Scenarios **`43.8%` (`7-4-5`)** | `1,318 ms/t`
- **Controlled 30-Min Training-`K` Experiment (`runs/s2_6-k-exp`, seeded identically from `s2_5 u100` with `accum=16` large-batch anti-regression fixes, `K=1` raw-policy eval):**
  - `u0` (base): Dark `gate 64.2%` (`15-4-5`, `72.4 rds`, `d20 1,470`) | Scen `25.0%` (`6-6-12`, `impT 8.21`, `sg 4.29`)
  - `K=1` (PPO, `7.4m`, `3` it): Dark `77.1%` (`18-5-1`, `76.0 rds`, `d20 1,446`) | Scen `8.3%` (`2-9-13`)
  - `K=4` (ExIt, `7.6m`, `2` it): Dark `68.3%` (`16-4-4`, `69.4 rds`, `d20 1,520`) | Scen `12.5%` (`3-9-12`)
  - **`K=8` (ExIt, `8.6m`, `2` it) — WINNER:** Dark **`79.6%`** (**`19-1-4`**, **`12-0-0` vs `ave:hard`**, `7-1-4` vs `boomer:hard`, **`60.1 rds`**, **`d20 1,617`**, `BS 0.08`, `ImpT 0.54`) | Scen **`20.8%`** (`5-5-14`, `rdy 3-2-1`, `impT 8.38`, `sg 5.08`) | `kl 0.0042–0.0067`
  - `K=16` (ExIt, `7.2m`, `1` it): Dark `55.8%` (`13-4-7`, `d20 1,291`) | Scen `12.5%` (`3-8-13`, `impT 9.71`, `sg 5.17`)
- **Completed Run (`runs/scratch4-s2_6k8`, paused cleanly at `u60`, 0 GPU faults — full diagnosis in `aok-rl/HANDOFF-s2_6k8.md`):**
  - Peak raw `K=1` Dark **`gate = 69.2%`** at **`u30` (`best.pt`)**; peak raw `K=1` Scenarios **`25.0%`** (`6-10-8`, first `SW` builds) + **`92.1%` Dark `K=16`** at **`u40`**; peak combined **`K=16` Turn Search** at **`u60`** (**`91.7%` Dark `22-0-2` + `50.0%` Scenarios `8-2-6`**).
  - Paused at `u60` after raw `K=1` Dark eroded (`gate 69.2% → 55.4%`, `d20 1,577 → 1,141`, `PARENT 34.7%` & `36.1%`) due to asymmetric ExIt (Imperial-start Scenarios only, not Dark Age) + `kl_ex` accumulation bug pinning `lr = 3.0e-5`, and `SW`/`BS`/`Uni` remaining near-`0%` from collapsed Stage 1/1.5 priors.
  - **Next test (validating from-scratch formula on `u30` first):** Symmetric **`K=8` ExIt across ALL games** + **AlphaZero root exploration** (uniform `Build`/`Research` item branches in `TurnSearchPolicy`) + broadened multi-age/map mix + fixed `kl_ex` & `lr <= 1.5e-5`.
