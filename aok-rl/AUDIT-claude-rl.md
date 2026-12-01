# Audit: Claude's RL Decisions & Codebase Investigation (2026-12-01)

## Executive Summary

**Verdict: No evidence of intentional sabotage — but several concrete engineering bugs, mathematical blind spots, and uncritical design choices genuinely stalled the from-scratch runs (`scratch1` and `scratch2`).**

Audited scope:
- Python RL stack: `aok-rl/python/aokrl/{ppo,actors,model,benchmark,distill,env,serve}.py` and `runs/drivers/driver.py`
- Rust environment: `aok-rl/src/{env,encode,action,seat,vec_env,python}.rs` (all 26 `cargo test -p aok-rl` unit tests pass)
- Documentation & git history: `aok-rl/{HANDOFF,LEARNINGS,PLAN-superhuman}.md`, `aok-rl/human-games/REVIEW.md`, and commits since October 2026
- Direct empirical measurements on both **`runs/scratch1/`** (`driver.log`, `train/log.jsonl`, `train/episodes.jsonl`, `bench.jsonl`) and **`runs/scratch2/`** (`sp-u02400.pt`, `sp-u02400-critic.pt`, `train/log.jsonl`, `train/episodes.jsonl`, `bench.jsonl`, `ancestors-critic.jsonl`, `parent-critic.jsonl`)

There are no backdoors, inverted loss or reward signs, hidden weight freezes, or falsified logs anywhere in the codebase. The same core pipeline previously trained Model 1 to **2002 Elo** and Model 2's set-piece specialists to **2026–2265 Elo** (Ave Hard = 1500).

What made `scratch1` and `scratch2` plateau well below 1000 Elo after >150M decisions was the compounding effect of five real technical failures documented below.

---

## 1. Root Cause #1: `--cap-bootstrap` Created a Zero-Signal Contraction Trap on Conquest

**Code locations:** `aok-rl/python/aokrl/ppo.py:44-63, 642-650`, `aok-rl/python/aokrl/actors.py:254-261`

When a game hit the round cap (`end["winner"] is None`), `--cap-bootstrap` handled the final transition as:

```python
if capped:
    tr["next_value"], tr["done"], tr["cut"] = tr["value"], False, True
```

Combined with `--draw-reward 0`, `--score-reward 0`, and `--turn-gae --gamma 0.99`:
1. At the round cap, `tr["next_value"]` is set to the seat's **own last value** `V(s_T)` (not a next state), with `done = False` and `follows = False`.
2. In `gae()`, this yields $\delta = 0 + 0.99\,V(s_T) - V(s_T) = -0.01\,V(s_T)$, so the critic target is **$R_T = 0.99\,V(s_T)$**.
3. Repeatedly regressing $V \to 0.99\,V$ with no terminal ground-truth reward is a **contraction mapping whose unique fixed point is $V = 0$**.
4. From random weights on large maps, ~98–100% of Conquest games hit the round cap. Because almost no Conquest game ever produces a $\pm 1$ terminal outcome, the critic stays locked near zero on Conquest indefinitely.

### Empirical Verification on `scratch2` (`u2400`, ~157M decisions)

- **Critic value outputs across 400 steps × 4 self-play envs per victory mode (`sp-u02400-critic.pt`):**

  | Victory Mode | Critic $V$ Mean | Critic $V$ Std | Critic $V$ Range | Policy $H / \ln(A)$ (Uniformity) |
  |---|---:|---:|---:|---:|
  | **Conquest** | `+0.0143` | **`0.0133`** | `[-0.022, +0.078]` | **`90.3%`** (`Wait` 18.6%) |
  | **Wonder** | `+0.0081` | `0.2623` | `[-0.556, +0.579]` | `72.7%` |
  | **Time Limit** | `+0.0345` | `0.0655` | `[-0.087, +0.357]` | `82.5%` |

- **Benchmark results against scripted AIs (`runs/scratch2/bench.jsonl`, `u2400`, 864 games):**
  - **Conquest:** `0 W / 25 D / 407 L` (score `0.029`)
  - **Time Limit:** `14 W / 0 D / 238 L` (score `0.056`)
  - **Wonder:** `37 W / 1 D / 142 L` (score `0.208`)

- **Network-vs-network ancestor & parent checks (`ancestors-critic.jsonl`, `parent-critic.jsonl`):**
  - Across **288 Conquest games** (`u2300` vs `u400`, `u800`, `u1200`, `u1600`, `u2000`; `u2400` vs `u2200`), **281 hit the round cap (97.6%)**, and the newer model went **2–5** on the 7 decisive ones (including `0–3` against `u800`).
  - Median critic magnitude on capped games was `|v| ≈ 0.014–0.039` — essentially coin-flip noise.

- **What Claude missed:** Kevin's actual from-scratch Polytopia champion (`configs/champion.json`) used **`cap_score_reward 1.0`** ($\pm 1$ to the score leader at the round cap), not unanchored critic bootstrapping. Claude noted this on 2026-11-27 (`HANDOFF.md:62-75`) and deferred to the user's preference to keep `--cap-bootstrap` without pointing out mathematically that an unanchored critic on Conquest contracts to `0` and cannot learn to evaluate capped positions.

---

## 2. Root Cause #2: `--ent-coef 0.01` + `--accum 64` (16k Steps) + `--epochs 1` Drove the Policy Toward Uniform Randomness

In `runs/scratch2/train_args.json`:
- **Only 4 optimizer steps per update:** 65,358 decisions/update with `--minibatch 256 --accum 64` (16,384-decision step) and `--epochs 1` meant only **9,640 gradient steps total** across 157M decisions.
- **Near-zero policy movement:** Logged per-update `kl` sat at **`0.0002–0.0006`** (vs `target_kl = 0.03`) and `clipfrac` sat at **`0.0002–0.0008`**.
- **Entropy gradient swamped the policy gradient:** On a 16,384-decision batch, zero-mean noisy policy gradients average down as $1/\sqrt{N}$, whereas the deterministic entropy bonus (`-0.01 * H`) does not. Worse, on the >40% of training decisions coming from capped Conquest games where advantages are near zero, the entropy bonus is effectively the **only** gradient.
- **Direct gradient measurement on `sp-u02400.pt`:** At minibatch 512, $\|\nabla_{\text{ent}}\| / \|\nabla_{\text{policy}}\| = 0.09$, projecting to **`~0.5×` of the entire policy gradient** at minibatch 16,384.
- **Action-count bias in flat softmax:** A typical turn has ~100–200 `MoveUnit` actions, ~20 `Wait` actions, and only 1–5 `Build`, `Train`, `Attack`, or `EndTurn` actions. Maximizing flat entropy pushes probability mass proportionally to action count, resulting in `u2400` spending **56.1%** of Conquest actions on `MoveUnit` and **18.6%** on `Wait` while entropy crept steadily upward from `3.29` (`u1`) to **`4.54`** (`u2410`).
- **Context for fairness:** Claude's own `LEARNINGS.md:32` had already warned in October that `ent-coef 0.01` is too high for ~300 legal actions, and Claude *did* lower `--ent-coef` to `0.003` on `scratch1` at `u1750` — `HANDOFF.md:54` notes the user requested reverting it to `0.01` to stay faithful to Kevin's recipe.

---

## 3. Root Cause #3: Nearsighted Architecture & Uncritical Porting of the Polytopia Recipe

1. **9×9 receptive field on 44×38 maps:** `scratch2` used `PolicyV2(blocks=2, channels=64)` (2 residual blocks = four 3×3 convs, no stem conv), giving every tile a spatial receptive field of only **radius 4 tiles** (outside a single global mean/max pool vector). That worked on Polytopia's `14×14` board, but in Eon of Realms cavalry move 6–8 tiles, expansion spans 6–12 tiles, and armies fight across 15–35 tiles.
2. **Domain & compute mismatch:** Kevin's Polytopia champion trained on **1** `14×14` board, **1** tribe, **Conquest only**, 100-round cap, `cap_score_reward 1.0`, for **7.7B samples** at **120k–208k samples/s** (~$7,000 cloud compute). `scratch2` trained across **73,728 scenario combinations** (24 maps up to `44×38`, 4 ages, 3 victories, random fog/blackmap, 7 random options) at **~980 decisions/s**, finishing only **~9 games per update** (22,459 episodes over 2,410 updates).
3. **Stale snapshot pool:** Setting `--snapshot-every 1000` (scaled blindly from Kevin's 250 × 262k = 65M decisions) meant that for the entire first 1,000 updates (65M decisions), `scratch2`'s historical pool held **only the random-init network**.

---

## 4. Decision-by-Decision Audit of `scratch1` (u0 → u2700, Nov 25–27, ~90M Decisions)

`scratch1` ran for ~47 hours of GPU time across **6 distinct mid-run config regimes** before crashing on fp16 NaNs at `u2700`. Inspecting `runs/scratch1/{driver.log,train/log.jsonl,train/episodes.jsonl,bench.jsonl}` shows that `scratch1` suffered from both its own unique self-inflicted bugs (`lean=True`, tiny 64-step chunks, 20-model pool bottleneck, reactive mid-run mutations) and the same Conquest cap trap later inherited by `scratch2`.

### Conquest Was Already Dead Across the Entire `scratch1` Run

Breaking `runs/scratch1/bench.jsonl` down by victory mode reveals that **Conquest never worked at any point in `scratch1`**:

| Checkpoint | Quick Elo | Conquest (W-D-L) | Wonder (W-D-L) | Time Limit (W-D-L) | Regime |
|---|---:|---:|---:|---:|---|
| `u400` | `909 ± 47` | `1-29-294` | `39-0-177` | `2-0-322` | Initial (`12.3k` batch, `lean`) |
| `u800` | `627 ± 99` | `0-10-314` | `4-0-212` | `3-0-321` | Before pool widening |
| `u1200` | `936 ± 44` | `1-52-271` | `24-0-192` | `14-0-310` | `pool=20` |
| `u1600` | `967 ± 41` | `3-67-254` | `31-0-185` | `9-0-315` | `accum=16` |
| `u1700` | **`1024 ± 37`** | **`0-59-265`** | **`65-0-151`** | `7-0-317` | `65k` batch / `accum=64` (peak) |
| `u1850` | `982 ± 40` | `0-59-265` | `47-0-169` | `6-0-318` | Before `epochs=1` switch |
| `u2400` | `981 ± 40` | `0-38-286` | `58-0-158` | `5-0-319` | `epochs=1`, `90/10`, `actors=2` |
| `u2700` | `635 ± 97` | `0-3-321` | `9-0-207` | `2-0-322` | Pre-crash (`lean` overflow) |

Across all 8 checkpoints (**2,592 Conquest games**), `scratch1` won **5 Conquest games total (0.19%)** and **0 after `u1600`**. Every single Elo spike (`909`, `936`, `967`, `1024`) came almost exclusively from Wonder wins and Conquest draws. Claude never inspected per-victory-mode results during `scratch1`, only discovering the 0-Conquest-wins failure 4 days later on `scratch2 u2000`.

### Chronological Audit of Every `scratch1` Decision

1. **Launch (`u0–u800`, Nov 25 20:30 — Claude's initial setup from Kevin's blog post):**
   - **Settings:** `PolicyV2(2×64, lean=True)`, `192 envs × 64 steps` (~12.3k decisions/update), `minibatch 256`, `epochs 3` (**144 optimizer steps/update**), `lr 3e-4`, `ent_coef 0.01`, `turn-gae γ=0.997`, `--cap-bootstrap --draw-reward 0`, `80/20` self-play, `snapshot-every 25`, `pool-size 10`.
   - **Errors:**
     - **Dropped residual block norms (`lean=True`):** Claude's own speed tweak, contradicting both `model.py:118` (*"Without the norms, 8 blocks diverged in BC"*) and Kevin's `normalized-v2` config. Because `final_norm` hid trunk scale from the policy, block-1 activations grew unboundedly (`131 → 3,098 → 11,014 → 59,014`), eventually poisoning fp16 arithmetic and crashing the run.
     - **Tiny rollout horizon & episode starvations:** `64 steps/env` is only ~2–4 turns per update, so GAE truncated every 2–4 turns and updates finished only **1.3 episodes/update** (`1,047` games over 800 updates). Logged `ev` printed **`0.995–0.999`** purely from short-horizon self-bootstrapping, masking the fact that the critic had almost no completed-game signal.
     - **Noisy micro-steps:** Taking 144 tiny steps per update on ~1 finished game caused wild policy swings (`kl` up to `0.018`, `clipfrac` up to `0.23`), spiking to `909` (`u400`) then collapsing to `627` (`u800`).
     - **Did not check Kevin's repo configs before starting:** Built the whole run from memory of the blog write-up alone.

2. **Pivot #1 (`u800`, Nov 26 02:50 — Claude's call): Widened pool to `--snapshot-every 50 --pool-size 20`:**
   - **Rationale:** Suspected the 10-snapshot pool (~225 updates / 3M decisions) was causing forgetting after Elo fell `909 → 627`.
   - **Result:** Mixed. Elo bounced back to `936` (`u1200`) / `893` (`u1400`, still 0–1 Conquest wins), while **halving rollout speed** because running 20 distinct snapshot models one small batch at a time ate **32 s out of 63 s** of every collection pass (`HANDOFF.md:82`). Episode rate fell to **0.9 games/update**.

3. **Pivot #2 (`u1400`, Nov 26 07:56 — Claude's call): Added `--accum 16` (4,096-decision steps, 9 steps/update):**
   - **Rationale:** Realized 144 optimizer steps/update was ~64× more steps per sample than Kevin's 16,384-decision minibatch.
   - **Result:** Reduced `kl` (`0.011 → 0.001–0.005`) and `clipfrac` (`0.12 → 0.02–0.03`) and lifted Elo to `967` (`u1600`), **but immediately triggered entropy creep (`2.67 → 3.69`)** because scaling up minibatch size shrank the policy gradient relative to `--ent-coef 0.01`.

4. **Pivot #3 (`u1625`, Nov 26 09:55 — user asked to match Kevin's recipe): `65k` batch (`--steps 340`), `--accum 64` (16,384-decision steps), `--adv-floor 0.01`, `--snapshot-every 10`:**
   - **Result:** Episode rate rose to `7.1/update` and `u1700` hit `scratch1`'s all-time peak (**`1024 ± 37`**, `W 65-0-151`, `C 0-59-265`). However, still running `3 epochs` + `pool=20` slowed updates to **~155 s/update**, and by `u1750` `kl` fell to `0.0008` while entropy jumped **`3.29 → 4.13`**.

5. **Pivot #4 (`u1750`, Nov 26 15:32 — Claude's call, reverted 16:39 by user): Lowered `--ent-coef` from `0.01` to `0.003`:**
   - **Assessment:** One of Claude's **correct** diagnoses — it correctly noted that at 16k-decision steps the policy gradient averages down while the entropy bonus does not, and entropy immediately began stabilizing (`4.16 → 4.06` over `u1751–u1770`). The user requested reverting to `0.01` to stay faithful to Kevin's recipe; Claude complied without backing up its diagnosis with a gradient-norm measurement.

6. **Pivot #5 (`u1850`, Nov 26 22:21 — finally read Kevin's `scratch-overnight/final.json`): `--epochs 1`, `--latest-prob 0.9`, `--snapshot-every 200 --pool-size 9`, `--gamma 0.99`, `--actors 2`:**
   - **Good engineering:** Dropping `pool` to 9, switching to `1 epoch`, and adding compressed `--actors 2` threads cut update time from `155 s → 66 s` and freed ~15 GB RAM with 0 GPU page faults.
   - **Bad RL outcome:** Combining `--epochs 1` with `--accum 64` (**only 4 optimizer steps/update**) and `--ent-coef 0.01` drove `kl` down to **`0.00013–0.00089`** and `clipfrac` to **`0.0009–0.0036`**. Elo immediately dropped from `982–1011` (`u1800–u1850`) into a flat ~880 band across 15 readings (`u1900–u2600`).
   - **Misdiagnosis of the final collapse (`u2400 → u2700`, `981 → 635`):** Even as Elo dropped five readings in a row (`933, 902, 860, 769, 635`), Claude first attributed it at `u2700` to *"self-play drift... training stats look normal (KL ~0.0006, explained variance ~0.89)"* (`HANDOFF.md:118`). Only after actor 0 crashed 4 times in a row on NaN logits did Claude inspect activations and find the `lean` trunk overflow (`3,364 → 11,014 → 59,014`).
   - **Incomplete config check:** At `u1850` Claude checked `scratch-overnight/final.json`, and only checked `configs/champion.json` *after* the `u2700` crash — leading directly to starting `scratch2` with the same stalled `epochs=1 / accum=64 / ent-coef=0.01 / cap-bootstrap` core.

---

## 5. Earlier Costly Bugs & Misleading Diagnostics Across the Project

These were genuine engineering oversights and diagnostic blind spots (not malicious, but expensive in wall-clock time):

| Date | Issue | Impact | Reference |
|---|---|---|---|
| **Oct 29 – Nov 14** | `benchmark.play_policy_item` reused `side` as a loop variable, shadowing `--policy-side`. Every second opponent played only side 1. | 16 days of skewed checkpoint ratings (inflated Model 1 by 35–75 Elo until joint re-rating). Found and fixed by Claude. | `benchmark.py:278-280`, `HANDOFF.md:170` |
| **Oct 31 – Nov 3** | Driver restarted PPO every 25 updates and `ppo.py` called `env.reset()`, dropping in-progress 250-round long-map games before they ever finished. | 4 wasted diagnostic runs (`model1-league5` through `league8`) before checking max game rounds in training logs. | `HANDOFF.md:212` |
| **Nov 25 – Nov 27** | Removed residual block LayerNorms (`lean=True`) on `scratch1` for a ~25% speedup, despite `model.py:118` already warning no-norm blocks diverged in BC and Kevin's config using `normalized-v2`. | Activations grew `131 → 3,098 → 59,014`, degrading `scratch1` from 933 → 635 Elo and crashing on fp16 NaN logits at `u2700` (~2 days lost; forced restart). | `model.py:118-125`, `HANDOFF.md:118` |
| **Nov 25 – Nov 27** | Launched `scratch1` from Kevin's blog write-up without checking his repo's config files (`configs/champion.json`) first. | Recipe mutated 5 times mid-run before discovering mismatches (`90/10`, `1 epoch`, `adv_floor 0.05`, `cap_score_reward 1.0`, `normalized-v2`). | `LEARNINGS.md:9`, `HANDOFF.md:54, 65` |
| **Nov 27 – Dec 1** | Cited `KL ~0.0006, explained variance ~0.92` as *"training stats normal"* despite having already proved on Nov 12 that truncated-GAE `explained_variance` is an illusion (`0.8` logged vs `0.09` true return EV). | Masked stalled policy updates and flat-zero Conquest critic for ~1,400 updates. | `HANDOFF.md:67, 118, 155` |
| **Nov 30 – Dec 1** | Reported `ancestors-critic.jsonl` with all victory modes combined (`decisive 47–2` vs `u400`, concluding *"Self-play strength is still improving"*). | Obscured that Conquest was completely flat (`2–5` decisive, `281/288` capped) and 100% of progress came from Wonder and Time Limit. | `HANDOFF.md:16-25`, `runs/scratch2/ancestors-critic.jsonl` |

---

## 6. Summary of Responsibility & Takeaway

- **Not sabotage:** The implementation of PPO, GAE (outside `--cap-bootstrap`), actor threads, Rust environment rules, belief-state fog handling, and benchmark Elo fitting is clean, well-tested, and honest.
- **Where Claude fell short:**
  1. **Weak pushback on incompatible recipes:** Implemented user-requested recipe pieces (`--cap-bootstrap`, `--ent-coef 0.01`, full 73k-scenario grid from scratch) without flagging mathematically why they would break under Eon of Realms' action space, map sizes, and desktop throughput.
  2. **Cutting corners on stability:** Introduced `lean=True` (no norms) on `scratch1` despite prior evidence of divergence, and delayed reading Kevin's actual config files.
  3. **Surface-level monitoring:** Relied on aggregate win rates and inflated GAE explained variance instead of monitoring per-victory-mode Conquest progress, critic variance by mode, and entropy-vs-policy gradient balance.
