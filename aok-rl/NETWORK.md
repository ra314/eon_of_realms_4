# Network design (proposal, 2026-10-23)

Replaces the network in `python/aokrl/model.py` and the observation in `src/encode.rs` and `src/action.rs`. Old checkpoints stay loadable; new runs start fresh, from new demos.

## What is wrong with the current network

Measured on the demos (`demos/`, about 220k decisions sampled) and on `runs/general_v1/policy-00525.pt`.

| # | Problem | Evidence |
|---|---|---|
| 1 | Threat planes are almost binary. `byte(threat / 100)` saturates at one full-HP Militia (ATK 100), since threat sums ATK × HP / 100 over enemies in reach. | 79% (`threat_to_me`) and 81% (`threat_from_me`) of tiles with any threat are at 255. |
| 2 | Globals are unbounded. Food, gold and income dominate the first layer. | Food / 1000 reaches 67, gold 68, income / 100 48. The mean of all columns' maxima is 2.5. |
| 3 | A unit is an 8-number embedding of its kind, with no stats. The network must learn ATK, DEF, range, speed, type and abilities of 70 kinds from experience. Techs, civ bonuses, veteran ribbons and hero powers, which change the stats, are not visible per unit at all. | 21 kinds make 90% of unit sightings; 25 of 70 kinds appear in under 0.1% of sightings or never (Imperial units, mercenaries, heroes). `battles_entered` and `stat_mod` are not encoded. |
| 4 | Kind and owner are separate embeddings summed by a linear 3×3 stem, so "enemy Knight" is "Knight" plus "enemy", with no per-tile nonlinearity before spatial mixing. | `model.py`: `stem` is the first layer after the embeddings. |
| 5 | The board trunk never sees the globals. Techs, age, resources, round, fog and victory mode join only after pooling. | `model.py`: `glob` enters at `state`. |
| 6 | Attack actions don't carry their outcome. The engine computes it exactly (`preview_battle`, the in-game preview of REQUIREMENTS.md §9.2), but the network must infer it from the two tiles' features. | Third trial: attack probability fell from 5.8% to 0.004% when an attack was legal. A likely cause: without the outcome, the policy can't tell a good attack from a bad one, so the losses of bad attacks push all attacks down together. |
| 7 | Enemy units out of sight vanish. No memory, no recurrence. | `belief_state` removes them; the encoder has no last-seen plane. |
| 8 | Receptive field 19×19 (9 convolutions), on maps up to 51×57. Cavalry reach 10–12 tiles plus range. | Maps: 16×20 to 51×57 (`Maps/`). |
| 9 | Padding leaks into pooling. The map sits in the top-left of the grid; mean pooling counts off-map tiles, and biases make off-map activations non-zero, which then leak into edge tiles. A 22×16 map is 34% of a 32×32 grid. `fit_to_spec` changes `size` and with it the pooled means. | `h.mean((2, 3))` in `model.py`. Bastion (51×57) doesn't fit `obs_size` 32 at all. |
| 10 | Training is slow for the network's size: 0.31 s per 256-decision minibatch for 0.62M parameters. 78% of GPU time is convolution backward, in MIOpen's im2col fallback. | `torch.profiler`, see [Hardware](#hardware). |

## Prior work

| System | Input representation | Trunk | Relevance here |
|---|---|---|---|
| AlphaStar (Vinyals 2019), AlphaStar Unplugged (2023) | Per-unit property vectors (43 features) through a transformer, scattered back onto the map; minimap planes; scalar MLP | ResNet with strided convolutions; LSTM | Entity features plus scatter. Unplugged: no memory beat an LSTM for behaviour cloning (84% vs 70%). |
| OpenAI Five (2019) | Per-unit properties, embedding plus stats through FC-ReLU-FC-ReLU, max-pooled; running mean/std normalization clipped to ±5 | LSTM | Unit stats as inputs; bounded inputs. |
| KataGo (Wu 2019) | 18 binary planes incl. "on board" and hand-made tactical features; globals through a linear layer added channelwise after the first convolution | ResNet with global pooling bias (mean, width-scaled mean, max) in 2–3 blocks and the policy head; boards 9–19 | Removing global pooling cost 1.6× training time; removing game-specific features 1.55×. Multi-size boards. |
| microRTS winner (Goodfriend 2024) | Planes | DoubleCone(4, 6, 4) / U-Net with squeeze-excitation; adaptive pooling for map sizes | Downsampling for 32–64 maps; one network per map size. |
| Generals.io (Straka 2025; 2026) | Planes plus memory planes: seen, last enemy army seen, log age since seen; broadcast scalars; coordinates | U-Net (2025); 7-layer transformer over 3×3 patches, 15M params (2026) | Memory planes for fog. The 2025 paper blames failures on "the inability of the convolutional network to calculate distances". |
| DeepNash (Stratego, 2022) | 82 planes incl. move history | U-Net | Partial information on a grid. |
| DouZero (2021) | Each legal action as a feature vector, scored with the state | MLP over (state, action) | Our action scorer has the same design; it generalizes over actions only as far as their features describe them. |
| Transformer policy on microRTS (2023) | One token per entity | 5-layer transformer | 16×16 win rate 0.76 vs 0.89–0.91 for CNN baselines; not a controlled comparison. |

The common pattern in the strong agents: rich, bounded per-entity features; a cheap path for global context (pooling, attention or downsampling); explicit memory planes under fog; handcrafted features where the game has an exact tactical computation (KataGo's ladders, our battle preview).

## The design

### Board input, per tile

All values are bounded, mostly in [0, 1]. Off-map tiles are all zero.

**Categorical, embedded:**

| Plane | Vocabulary | Embedding |
|---|---|---|
| terrain | 18 | 8 |
| unit kind | 71 | 16, plus a projection of the kind's record (below) |
| building kind | 17 | 8 |
| map object | 6 | 4 |

**Unit kind table.** The spec carries a static table `unit_table` [71, 52], one row per kind: base ATK / 400, DEF / 400, range / 4, speed / 12, sight / 10, food and gold cost / 300, combat type one-hot (4), category one-hot (7), abilities (28 bits), hero, mercenary, unconvertible, combat unit, convert rate / 40, heal amount / 30. The network embeds a kind as

```
kind_vec[k] = Embedding(71, 16)[k] + Linear(52, 16)(unit_table[k])
```

The linear part is shared across kinds, so a kind seen 100 times starts from its stats, not from noise. The same `kind_vec` describes `TrainUnit` items in the action scorer.

**Numeric planes:**

| Group | Planes |
|---|---|
| Map | on map, visible, fog, relic, Ruin, white flag, mill flag |
| Unit | owner one-hot (own, ally, enemy); HP / 100; moved; acted; newly trained; move points / 16; carries relic |
| Unit, effective | ATK / 400 and DEF / 400 (`effective_atk`, `effective_def` with no particular opponent); `effective_range` / 4; `effective_speed` / 12; ribbons / 3; hero power active, its ATK % / 100 and DEF % / 100 |
| Unit, memory | remembered (a ghost, below); ln(1 + rounds since seen) / ln(21) |
| Building | owner one-hot; HP / 100; complete; active; has relic; fired; placed this turn; wall level / 4 |
| Threat | `threat_to_me`, `threat_from_me`, each `ln(1 + t / 100) / ln(21)`: saturates at 2,000, about ten full-HP Knights |

Effective stats come from the belief state, the same numbers the in-game preview shows a human (REQUIREMENTS.md §9.2). Hero records store ATK and DEF 0 (§8.2); the effective planes carry their real stats.

**Enemy memory (ghosts).** `env.rs` keeps, per agent seat, the enemy units seen at its previous decisions. An enemy unit that leaves sight stays as a ghost on its last tile: its kind, owner, HP and effective stats, with `remembered` set. A ghost is dropped when its tile is visible again. Ghosts sit only on tiles out of sight, so they never overlap a live unit. A human remembers the same.

**Coordinates.** The network adds x / W and y / H planes itself (no encoder change).

### Global input

The current globals, each passed through `symlog(x) = sign(x) · ln(1 + |x|)` after their present scaling. Food / 1000 at 67 becomes 4.2; values below 1 barely change. Symlog is fixed, so unlike running mean/std normalization it needs no statistics in the checkpoint and doesn't drift as the policy changes.

### Action input

The present `action_ints` and `action_floats`, plus:

| Feature | For | Source |
|---|---|---|
| Attacker HP after / 100, defender HP after / 100, defender destroyed, attacker destroyed | `Attack` | `preview_battle` on the belief state |
| Worth destroyed and worth lost: cost × HP lost / 100, / 300 | `Attack` | same |
| Conversion chance | `Convert` | REQUIREMENTS.md §10.3 |
| HP restored / 100 | `Heal` | §10.1 |
| dx / 16, dy / 16, Manhattan distance / 16 from actor to target | all with both tiles | computed in `model.py` from `action_ints` |
| `kind_vec` of the unit trained | `TrainUnit` | unit table |

Battles are deterministic (§9.4), so the preview is exact against every visible target.

### Network

```
tile features   concat(embeddings, kind_vec, numeric planes, coordinates)     76 channels
tile MLP        1×1 conv 128 → ReLU → 1×1 conv 64                              (AlphaStar's entity MLP;
                                                                                 one unit and one building
                                                                                 per tile, so the scatter
                                                                                 is the identity)
global MLP      symlog(globals) → Linear 256 → ReLU → Linear 256 → ReLU = g
input bias      x = tile MLP + Linear(256, 64)(g), channelwise                  (KataGo)
trunk           8 residual blocks, 64 channels, 3×3, no batch norm
                blocks 3 and 6: + Linear(pool(x)) as a channelwise bias after the first conv
                every block's output × on-map mask
                every block's last conv zero-initialized (Fixup)
pool(x)         over on-map tiles only: mean, mean × (√area − 30) / 10, max    3 × 64
state           MLP(pool(trunk) ‖ g) → 256
value head      Linear 256 → ReLU → Linear 1                                   (as now)
action scorer   as now: actor tile, target tile, type, item, floats, state;
                with the new floats, and item += kind_vec for TrainUnit
```

Receptive field: 33×33 from the trunk, plus whole-map context from the two pooling blocks and the input bias.

**Variable map sizes.** The encoder emits each observation at its map's size. `collate` pads the batch to its largest map, and the on-map plane is the mask. Agincourt (22×16) then costs 352 tiles instead of 1,024, and Bastion (51×57) fits. The tile index of an action uses the batch's padded width.

**Compute.** fp16 autocast with a `GradScaler`. Measured trunk cost per 256-decision training step: 64 channels × 4 blocks 55 ms in fp16 against 175 ms in fp32; 6 blocks 79 ms. Eight blocks should cost about 105 ms, less than the current 4-block fp32 trunk. To be confirmed on the full network.

### Rejected alternatives

| Alternative | Why not |
|---|---|
| Entity transformer (AlphaStar) | The tile MLP is its entity MLP plus scatter connection, minus attention. Pooling blocks give the global interaction cheaply, and terrain, paths and tile-addressed actions need the grid anyway. |
| Patch transformer (Generals.io 2026) | 15M parameters, trained with a 50M-frames-per-second JAX environment on an H200. Ours runs about 3,000 decisions per second. |
| U-Net / DoubleCone | Right for 64×64 maps. At ≤ 57 tiles, the 33×33 receptive field plus pooling covers the map. If larger maps become common, add one stride-2 stage in the middle of the trunk. |
| LSTM core | AlphaStar Unplugged: memory-less beat LSTM for behaviour cloning. Ghost planes carry the memory that matters under fog. |
| Batch norm | Rollouts run in eval mode and updates in train mode, and batch statistics would include padding. Eight blocks train without it given zero-initialized residual branches. |
| Running mean/std input normalization (OpenAI Five) | Needs statistics in the checkpoint and shifts inputs as play changes. Symlog plus fixed scales is enough here. |
| Wider trunk (96–128 channels) | Crashes on this machine (see [Hardware](#hardware)). |

## Implementation order

| # | Change | Files | Size |
|---|---|---|---|
| 1 | Attack, Convert and Heal outcome features | `src/action.rs` | small |
| 2 | Threat log scale; symlog globals | `src/encode.rs`, `model.py` | tiny |
| 3 | fp16 autocast and `GradScaler` | `ppo.py`, `bc.py` | small |
| 4 | Unit table, effective-stat planes, owner one-hot, tile MLP | `src/encode.rs`, `model.py` | medium |
| 5 | Global input bias, masked pooling, mask after blocks, pooling blocks, 8 blocks, coordinates | `model.py` | small |
| 6 | Enemy ghosts | `src/env.rs`, `src/encode.rs` | medium |
| 7 | Observations at map size, padded per batch | `src/encode.rs`, `src/env.rs`, `model.py` | medium |

The spec changes, so the new network is a new class chosen from the checkpoint's `hparams`. `Policy` stays for the checkpoints in `runs/`.

## Validation

1. Collect new demos with the new encoder: about 600k decisions, a few minutes on 12 cores.
2. Behaviour-clone the current network and the new one on the same demos, same epochs. Compare held-out expert match overall (the current network plateaued at 51.5%) and on decisions where the expert attacked.
3. PPO from the better clone, against Ave, Attila and Turtle. Watch the attack probability when an attack is legal, which collapsed in the third trial.

## Hardware

RX 7800 XT (gfx1101), ROCm 7.2, PyTorch 2.14.1+rocm7.2, measured 2026-10-23:

- The current network's training step: 0.31 s per 256 decisions. Convolution backward is 78% of GPU time, mostly 8,466 small im2col GEMM kernels per 3 steps.
- fp16 autocast: the 64-channel trunk trains 3.2× faster (175 → 55 ms per step).
- bf16 autocast: segfault.
- Trunks wider than 64 channels (80, 96, 128) segfault in fp32 and fp16, although a single convolution of those widths runs forward and backward. This is a software fault in the ROCm stack, not a hardware limit: the card's specification allows these shapes. No matching report was found in ROCm's trackers or release notes (closest: [rocm-libraries #1571](https://github.com/ROCm/rocm-libraries/issues/1571), [TheRock #4214](https://github.com/ROCm/TheRock/issues/4214), [rocBLAS #1339](https://github.com/ROCm/rocBLAS/issues/1339)). Retest after a ROCm update.
- Several processes on the GPU at once reset it (2026-10-27, twice): `benchmark play` with 4–8 checkpoint worker processes made the firmware fault (`[gfxhub] page fault … vmid:0 pasid:0`, client CPC, in the kernel log), and when the workers exited together the scheduler firmware hung (`MES failed to respond to msg=REMOVE_QUEUE`). The GPU reset that followed killed the desktop session. Neither boot before these benchmarks logged a fault, through days of single-process PPO. `benchmark play` now plays checkpoints on threads in one process (the env steps without the GIL), and a test benchmark logged no fault. Keep one process on the GPU; `runs/selfplay/driver_holdout.py` logs the boot's fault count.

## Sources

- KataGo: Wu, *Accelerating Self-Play Learning in Go*, <https://arxiv.org/abs/1902.10565> (global pooling, global input bias, ablations: Table 2, Appendix A).
- AlphaStar Unplugged, <https://arxiv.org/abs/2308.03526> (entity, spatial and scalar encoders; memory ablation).
- OpenAI Five: *Dota 2 with Large Scale Deep RL*, <https://arxiv.org/abs/1912.06680> (Appendix E: unit-centred observations, normalization).
- Goodfriend, *A Competition Winning Deep RL Agent in microRTS*, <https://arxiv.org/abs/2402.08112> (DoubleCone, squnet).
- Straka and Schmid, *Artificial Generals Intelligence*, <https://arxiv.org/abs/2507.06825> (memory stack; CNN distance failures).
- *Superhuman AI for Generals.io Using Self-Play RL*, <https://arxiv.org/abs/2606.23348> (patch transformer; memory channels).
- DeepNash: *Mastering Stratego*, <https://arxiv.org/abs/2206.15378>.
- DouZero, <https://arxiv.org/abs/2106.06135> (legal actions as network input).
- *Transformers as Policies for Variable Action Environments*, <https://arxiv.org/abs/2301.03679>.
- Zhang, Dauphin and Ma, *Fixup Initialization: Residual Learning Without Normalization*, <https://arxiv.org/abs/1901.09321>.
- DreamerV3 (symlog): Hafner et al., <https://arxiv.org/abs/2301.04104>.
