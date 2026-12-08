# Handoff: Stage 2.6 `K=8` ExIt Findings & Next Experiment (2026-12-08)

Use this document to resume cleanly after clearing the context window.

---

## 1. Current State (Clean & Idle)
- **GPU:** 100% idle, **0 GPU page faults** this boot (AMD RX 7800 XT ROCm + 12 CPU threads).
- **Training:** `runs/scratch4-s2_6k8` paused cleanly at `u60` (no active background tasks or crons).
- **Workspace:** `/home/ra141/All/Creative Work/Programming/Godot Games/Eon of Realms/Eon of Realms 4` (venv: `.venv/bin/python`; system `/usr/bin/python3` has `matplotlib 3.10.7`).
- **Pure RL Constraint:** Strictly 100% pure RL — no scripted-expert imitation loss, no hardcoded building/unit reward shaping.
- **Uncommitted git edits exist** in `aok-rl/src/{env,vec_env,python}.rs`, `aok-rl/python/aokrl/{env,model,search,actors,benchmark,ppo}.py`, `runs/trainctl.sh`, `aok-rl/PLAN-scratch4-curriculum.md` (ask user before committing).

### Banked Checkpoints (`runs/scratch4-s2_6k8/`)
| Checkpoint | Files | Raw `K=1` Dark `gate` | `d20` Eco | Raw `K=1` Scenarios (`24g`) | `K=16` Search (Dark / Scen) |
|---|---|---:|---:|---:|---:|
| **`s2_5 u100`** (prior best) | `runs/scratch4-s2_5/best.pt` + `best-critic.pt` | 68.8% | 1,597 | 6.2% (`1-6-9` in 16g sweep) | 87.9% / 37.5% (`K=64`: 92.5% / 43.8%) |
| **`u30` (`best.pt`)** | `runs/scratch4-s2_6k8/best.pt` + `best-critic.pt` | **69.2%** *(all-time high)* | 1,429 | 16.7% (`4-5-15`) | — |
| **`u40`** | `runs/scratch4-s2_6k8/train/policy-00040.pt` | 63.3% | 1,473 | **25.0%** (`6-10-8`, 1st `SW` builds) | **92.1%** (`22-1-1`, 45.7 rds) / 43.8% |
| **`u60`** *(latest)* | `runs/scratch4-s2_6k8/train/policy-00060.pt` + `train/critic-last.pt` | 55.4% | 1,141 | 16.7% (`4-4-16`, 1st `BS` build) | **91.7%** (`22-0-2`, 46.9 rds) / **50.0%** (`8-2-6`) |

---

## 2. What Was Built & Measured Before/During `scratch4-s2_6k8`

### A. Rust-Accelerated Play-Time Turn Search (`aokrl/search.py`)
- Added fast in-memory state cloning & active-only stepping to Rust (`Env::clone_for_search`, `VecEnv::fork_for_search`, `VecEnv::step_active`) and compiled editable with `maturin develop --release`.
- `TurnSearchPolicy` forks live envs in memory into `K` candidate turns (`c=0` greedy, half policy-sampled, half macro-diverse over `Build`/`Train`/`Research`/`AgeAdvance`), plays 1 fair opponent reply turn with our policy, evaluates all post-reply boards in batched GPU passes (chunked at 128) with the separate critic, and executes the highest-value turn.
- **Hardened `M.save` (`aokrl/model.py`):** Fixed a critical bug where `**extra` unpacked after `"state"` could overwrite trained weights; always pass `{"update": u}` and save atomically.

### B. Controlled Experiments Leading to `scratch4-s2_6k8`
1. **Play-Time `K` Sweep on `s2_5 u100` (`runs/scratch4-s2_6/k_sweep.jsonl`):** Monotonic scaling with zero Goodharting on a trained critic (`ev ~0.97`): `K=1` Dark `75.8%` / Scen `6.2%` → `K=16` `87.9%` / `37.5%` → `K=64` **`92.5%` (`22-2-0` undefeated)** / **`43.8%`**.
2. **From-Scratch `K` Benchmark (`runs/k-scratch-bench/`):** Running `K=16` from scratch on a **cold critic (`ev = 0.06`)** Goodharted critic noise (`d20` collapsed `382 → 195–261` vs `K=1` reaching `495`). **Takeaway for from-scratch formula:** Only turn on `K > 1` ExIt once the critic is warm (e.g., `ev >= 0.5`).
3. **30-Min Stage 2.6 Training-`K` Comparison (`runs/s2_6-k-exp/`):** Seeded from `s2_5 u100` with large-batch anti-regression fixes (`accum=16` → `4,096` eff batch, masked KL `0.5`, early stop `0.015`). **`K=8`** won cleanly (`79.6%` Dark `24g` Conquest, `12-0-0` vs `ave:hard`, `d20 1,617`, `20.8%` Scen, `kl 0.0042–0.0067`).

### C. Full `scratch4-s2_6k8` Trajectory (`u0 → u60`, 0 GPU faults)
| Eval | Raw `K=1` Dark `gate` | `d10` / `d20` Eco | `d60+` Atk | Dark Imp | Raw `K=1` Scenarios (`24g`) | `PARENT` (36g H2H) | `K=16` Search (Dark / Scen) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `u0` | 64.6% | 619 / 1,577 | 83.9% | 1/96 | 4.2% (`1-9-14`) | — | — |
| `u10` | 68.8% | 549 / 1,452 | 82.5% | 4/96 | 8.3% (`2-11-11`) | — | — |
| `u20` | 59.6% | 515 / 1,399 | 83.9% | 5/96 | **25.0%** (`6-7-11`) | 50.0% (`vs u0`) | 83.8% / **50.0%** (`8-0-8`) |
| **`u30`** | **69.2%** | 503 / 1,429 | 84.9% | 1/96 | 16.7% (`4-5-15`) | — | — |
| **`u40`** | 63.3% | 504 / 1,473 | 85.7% | 3/96 | **25.0%** (`6-10-8`, 67% unb) | **34.7%** (`vs u20`) | **92.1%** (`22-1-1`) / 43.8% |
| `u50` | 63.3% | 448 / 1,211 | 92.8% | 2/96 | 20.8% (`5-4-15`) | — | — |
| **`u60`** | **55.4%** | 458 / **1,141** | **93.9%** | 5/96 | 16.7% (`4-4-16`) | **36.1%** (`vs u40`) | **91.7%** (`22-0-2`) / **50.0%** (`8-2-6`) |

- **Siege units vs. building Siege Workshop from scratch:**
  - When a Siege Workshop is pre-built (`siege_breach_ready`, `imperial_arms_race`), the policy trains **85–97 Trebuchets**, **5–10 Onagers**, **2–9 Bombard Cannons**, and **134–164 Scorpions** per 24g eval, going **60+ straight wins** on `siege_breach_ready` under `K=8` search.
  - When it must **build from scratch** (`siege_breach_build`, `castle_to_imperial`, Dark Age), it still almost never builds them: Dark Age `SW 0.00–0.04/g`, `BS 0.01–0.08/g`, `Uni 0.00/g`; Scenarios `SW = 0` on every eval except `u40` (`2` in 24g), `BS = 0` except `u60` (`1`), **`Uni = 0` everywhere**.

---

## 3. Diagnosis of the Two Core Problems

### Problem 1 — Raw `K=1` Dark-Age Drift (`u30` 69.2% → `u60` 55.4%, `PARENT` 34.7% & 36.1%)
1. **Asymmetric ExIt:** `K=8` ExIt was applied **only** to Imperial/Castle-start Scenarios (where economy is already pre-built), while Dark-Age Anchor games ran plain `K=1` PPO. Every iter, ExIt distilled ~8k–12k Imperial-start fighting decisions into the raw policy, shifting it to skip early Dark-Age farms/mines (`d20: 1,577 → 1,141`, `d60+ atk → 93.9%`).
2. **`kl_ex` logging bug pinned LR at `2×` (`3.0e-5`):** In `runs/scratch4-s2_6k8/driver_stage.py` (`exit_update`, lines 654–684), `old_logits` was recomputed before each microbatch, so on 15 of 16 gradient-accumulation microbatches `opt.step()` hadn't run yet (`step_kl == 0.0`). That made `kl_ex ≈ 0.0`, halving `mean_kl = 0.5*(kl_ex + kl_an)` and tricking adaptive LR to stay pinned at `LR_MAX = 3.0e-5` from `u12`–`u60`.

### Problem 2 — Collapsed Priors From Narrow Early Stages (`Build(SW/BS/Uni) ≈ 0%`)
1. **Narrow early stages drove unused action logits to ~0:** Stage 1 (800u, 40d Time Limit, tiny Dark-Age maps) and Stage 1.5 (1,977u, tiny Dark-Age maps) made `University`, `Blacksmith`, `SiegeWorkshop`, and `Imperial Age` unreachable or strictly suboptimal for ~2,800 updates, crushing their logits to near-zero probability.
2. **Entropy bonus didn't protect specific buildings:** `PolicyV3._balanced_ent` balances entropy across *action types* (`Build`, `Train`, `Research`), not across *individual build items*. `Build` kept high entropy via `Farm`/`Mine`/`Market`/`Castle` while `SW`/`Uni` silently collapsed to `~0%`.
3. **1-turn `K=8` search can't revive a `~0%` prior:** Even our macro-diverse search branches sample from the policy's softmax — if `p(Build SW) ≈ 0`, search never proposes it; and because building `SW`/`Uni` pays off 5–10 turns later, 1-turn lookahead needs root exploration + critic credit to discover and reinforce it.

---

## 4. Agreed Next Experiment (Goal: Validate a Formula That Works From Scratch)
User wants to keep the **staged learning** approach, test the new pure-RL formula first on our strong **`u30` (`best.pt` + `best-critic.pt`, `69.2%` Dark)** checkpoint to verify it fixes both drift and collapsed building priors, and then use the validated formula for a clean from-scratch training run.

### Concrete Changes to Implement & Test Next
1. **Use `K=8` Turn Search + ExIt on ALL training games (symmetric ExIt):**
   - Run `K=8` search + ExIt on **Dark-Age games AND Scenario/Castle/Imperial games** (plus snapshot-pool self-play) so search strengthens Dark-Age macro & `d20` eco instead of letting Scenarios overwrite Dark Age.
2. **AlphaZero-style root exploration in `TurnSearchPolicy` (`aokrl/search.py`):**
   - Dedicate 1–2 of the `K=8` candidate turns to sampling **uniformly over legal `Build`/`Research` items** (or Dirichlet-mixed `0.75*p + 0.25*Uniform` over legal item types) — completely ignoring collapsed `~0%` priors!
   - Zero harm when a bad building loses (critic rejects it), immediate ExIt revival into the raw policy whenever `Build(SW/BS/Uni)` wins!
3. **Broaden the training mix (keeping staged structure):**
   - Mix **all 4 starting ages** (`Dark`, `Feudal`, `Castle`, `Imperial`) + **compact/fortified maps & Siege Scenarios** + **snapshot pool** so `SiegeWorkshop`, `Blacksmith`, `University`, and `Imperial Age` genuinely win games on the training distribution.
   - *(Note for eventual from-scratch run: start Stage 1 with `K=1` PPO on a broad multi-age / multi-map mix until critic `ev >= 0.5`, then enable symmetric `K=8` ExIt + root exploration so no building prior ever collapses to `0%`.)*
4. **Fix two bugs from `runs/scratch4-s2_6k8/driver_stage.py`:**
   - **Fix `kl_ex` & LR:** Snapshot frozen `old_policy` logits **once before** the ExIt epoch (or measure true pre-update vs post-update KL), and cap `lr <= 1.5e-5` (start `1.0e-5–1.5e-5`) with `accum = 16` (`4,096` eff batch).
   - **Fix minor reporting bug in `eval_stage2` (line 246):** `SIEGE_ITEMS` keys are `item` (`int(act_row[1])`), not `uk` (`item - UNIT_ITEMS`) — only affected `siege_by_unit_total` in `eval.jsonl` (`units_total` was already accurate).

---

## 5. Operational & Reporting Rules
- **GPU / Sandbox:**
  - Strictly **1 GPU compute process at a time** on RX 7800 XT.
  - Sandboxed GPU commands need `MIOPEN_USER_DB_PATH="$PWD/runs/.miopen_cache" MIOPEN_CUSTOM_CACHE_DIR="$PWD/runs/.miopen_cache"`.
  - `./runs/trainctl.sh status`, `resume <stage>`, and `pause` **must** run with `BypassSandbox: true` (sandbox PID namespace hides/kills host daemons).
- **User's Exact 20-Minute Progress Format:**
  - Summary line always.
  - On every **new eval checkpoint**, always show **4 Standard Dark-Age tables** (latest vs previous eval):
    1. **Win Rates:** `ave:hard`, `boomer:hard`, `attila:hard`, `ave:medium`, **Overall** — Conquest & Time Limit W-D-L.
    2. **Buildings (avg/g):** **ONLY** `Siege Workshop`, `Blacksmith`, `University` (no Castle/Barracks/Stable/ArcheryRange).
    3. **Siege Units (avg/g):** `Scorpions`, `Onagers`, `Trebuchet`, `Battering Rams`, `Siege Rams`, `Bombard Cannons`.
    4. **Research (avg techs/g):** `Dark (/4)`, `Feudal (/13)`, `Castle (/20)`, `Imperial (/22)`.
  - Plus **5. Compact `24g` Scenarios table** (`siege_breach_ready`, `siege_breach_build`, `imperial_arms_race`, `castle_to_imperial`: W-D-L, Imp Techs/g, Anti-Bld Siege/g, SW/BS/Uni built/g).
  - Between evals: brief summary line + live training metrics + ETA.
